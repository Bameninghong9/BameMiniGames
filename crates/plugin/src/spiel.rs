//! Farbrausch auf dem Server: Starten, Stoppen, Takt, Blöcke entfernen und zurücksetzen.
//!
//! Das Spiel gilt für alle, die auf dem Server sind. Ist die Suchzeit um, verschwinden um jeden
//! Spieler herum (2×2 Chunks, von oben bis tief unter die Füße) alle Blöcke, die nicht zur Farbe passen.

use std::collections::{BTreeMap, HashMap, VecDeque};

use bameminigames_kern::farben::Farbe;
use bameminigames_kern::farbrausch::{Ereignis, Farbrausch};
use bameminigames_kern::farbtabelle::passt_zu;
use bameminigames_kern::sicherung::{GesicherterBlock, Sicherung, baue_zustand, zerlege_zustand};
use bameminigames_kern::spielfeld::Bereich;
use bameminigames_kern::zeit::formatiere_dauer;
use bameminigames_kern::zufall::Zufall;
use pumpkin_plugin_api::common::{BlockPos, NamedColor};
use pumpkin_plugin_api::host::sounds::Sound;
use pumpkin_plugin_api::scheduler::{cancel_task, schedule_repeating_task};
use pumpkin_plugin_api::world::{self as welt_api, BlockFlags};
use pumpkin_plugin_api::Server;

use crate::anzeige::{an_alle, benannt, rgb, text, titel, ton};
use crate::speicher;
use crate::zustand::{Animation, LaufendesSpiel, Setzen, mit};

/// Takt der Spielschleife in Ticks.
const SCHRITT_TICKS: u64 = 20;

/// Block-Updates ohne Nachbar-Benachrichtigung, damit Sand/Betonpulver nicht nachrutscht.
fn flags() -> BlockFlags {
    BlockFlags::NOTIFY_LISTENERS | BlockFlags::FORCE_STATE | BlockFlags::SKIP_DROPS
}

pub fn laeuft() -> bool {
    mit(|z| z.spiel.is_some())
}

fn zufalls_startwert() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678)
}

/// Startet Farbrausch. `Ok` = Meldung für den Admin, `Err` = Grund, warum es nicht geht.
pub async fn starte(server: &Server) -> Result<String, String> {
    if laeuft() {
        return Err("Farbrausch läuft bereits.".into());
    }
    // Liegt noch eine alte Sicherung herum, zuerst reparieren
    if mit(|z| z.sicherung.is_some()) && !stelle_wieder_her(server).await {
        return Err("Entfernte Blöcke konnten noch nicht vollständig zurückgesetzt werden. Bitte später erneut versuchen.".into());
    }
    if mit(|z| z.einstellungen.farbrausch.farben.is_empty()) {
        return Err("Es ist keine Farbe eingeschaltet.".into());
    }
    let aufgabe = schedule_repeating_task(SCHRITT_TICKS, SCHRITT_TICKS, |server| async move {
        schritt(&server).await;
    });
    mit(|z| {
        z.spiel = Some(LaufendesSpiel {
            spiel: Farbrausch::neu(),
            zufall: Zufall::neu(zufalls_startwert()),
            aufgabe,
        });
    });
    an_alle(server, "Farbrausch startet in 5 Sekunden! Bleib auf der richtigen Farbe.", NamedColor::Yellow);
    Ok("Farbrausch gestartet.".into())
}

/// Stoppt das Spiel und setzt alle entfernten Blöcke zurück.
pub async fn stoppe(server: &Server, grund: Option<&str>) -> bool {
    let Some(laufend) = mit(|z| z.spiel.take()) else {
        return false;
    };
    cancel_task(laufend.aufgabe);
    stelle_wieder_her(server).await;
    if let Some(grund) = grund {
        an_alle(server, grund, NamedColor::Yellow);
    }
    true
}

/// Wird jede Sekunde aufgerufen.
async fn schritt(server: &Server) {
    let Some(ereignisse) = mit(|z| {
        let einst = z.einstellungen.farbrausch.clone();
        let laufend = z.spiel.as_mut()?;
        Some(laufend.spiel.sekunde(einst.intervall, einst.suchzeit, &einst.farben, &mut laufend.zufall))
    }) else {
        return;
    };
    for ereignis in ereignisse {
        if !laeuft() {
            return;
        }
        verarbeite(server, ereignis).await;
    }
}

async fn verarbeite(server: &Server, ereignis: Ereignis) {
    match ereignis {
        Ereignis::FarbeGerollt { farbe, suchzeit } => {
            for s in server.get_all_players() {
                let oben = rgb(&farbe.titel(), farbe.rgb()).bold(true);
                let unten = text(&format!("Stell dich auf {} – {}!", farbe.name(), formatiere_dauer(suchzeit)));
                titel(&s, oben, unten, (suchzeit.min(5) * 20) as i32);
                ton(&s, Sound::BlockNoteBlockPling, 1.2);
            }
        }
        Ereignis::Countdown { farbe, rest, ton: mit_ton } => {
            for s in server.get_all_players() {
                let zeile = rgb(&format!("{}  ", farbe.titel()), farbe.rgb()).bold(true).add_child(benannt(
                    &format!("noch {rest}s"),
                    if rest <= 3 { NamedColor::Red } else { NamedColor::White },
                ));
                s.show_actionbar(zeile);
                if mit_ton {
                    // Tonhöhe steigt zum Ende hin an
                    ton(&s, Sound::BlockNoteBlockHat, 2.0 - rest as f32 * 0.25);
                }
            }
        }
        Ereignis::BloeckeEntfernen { farbe } => {
            for s in server.get_all_players() {
                s.show_actionbar(benannt("Zeit ist um!", NamedColor::Red));
            }
            entferne_bloecke(server, farbe).await;
        }
        Ereignis::BloeckeWiederherstellen => baue_auf_mit_animation(),
        Ereignis::KeineFarbeErlaubt => {
            stoppe(server, Some("Farbrausch gestoppt: Es ist keine Farbe eingeschaltet.")).await;
        }
    }
}

fn block_pos(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos { x, y, z }
}

/// Blöcke mit Block-Entity (Kisten, Schilder …) gehen über den normalen Welt-Weg, damit das
/// Block-Entity sauber mit entfernt wird. Alles andere wird direkt im Chunk gesetzt – das ist
/// viel schneller, und ohne Nachbar-Updates rutscht auch kein Sand nach.
fn hat_block_entity(name: &str) -> bool {
    const TEILE: &[&str] = &[
        "chest", "barrel", "shulker_box", "furnace", "smoker", "hopper", "dispenser", "dropper", "sign", "banner",
        "_bed", "spawner", "beacon", "lectern", "brewing_stand", "enchanting_table", "jukebox", "crafter",
        "decorated_pot", "chiseled_bookshelf", "command_block", "structure_block", "jigsaw", "head", "skull",
        "campfire", "bell", "conduit", "beehive", "bee_nest", "sculk_sensor", "sculk_shrieker", "sculk_catalyst",
        "vault", "trial_spawner", "creaking_heart", "piston", "end_gateway", "end_portal", "comparator",
        "daylight_detector", "shelf", "copper_golem_statue",
    ];
    let name = ohne_namensraum(name);
    TEILE.iter().any(|t| name.contains(t))
}

/// Was über einen Zustand bekannt ist: Name als Text, ist Luft, passt zur Farbe.
struct Info {
    text: String,
    luft: bool,
    passt: bool,
}

/// Entfernt in den 2×2 Chunks um jeden Spieler alles, was nicht zu `farbe` passt – von ganz oben
/// bis [`bameminigames_kern::spielfeld::TIEFE`] Blöcke unter den Füßen. Sichert vorher in eine Datei.
async fn entferne_bloecke(server: &Server, farbe: Farbe) {
    let luft = welt_api::resolve_block_state("minecraft:air", &[]).unwrap_or(0);

    // 1. Chunks aller Spieler sammeln (jeder Chunk nur einmal, tiefste Grenze gewinnt)
    let mut chunks: BTreeMap<(String, i32, i32), i32> = BTreeMap::new();
    let mut welten = Vec::new();
    for spieler in server.get_all_players() {
        let welt = spieler.get_world();
        let name = welt.get_name();
        let (x, y, z) = spieler.get_position();
        let bereich = Bereich::um_position(x, y, z);
        for (cx, cz) in bereich.chunks() {
            let unten = chunks.entry((name.clone(), cx, cz)).or_insert(bereich.y_unten);
            *unten = (*unten).min(bereich.y_unten);
        }
        if !welten.iter().any(|(n, _)| *n == name) {
            welten.push((name, welt));
        }
    }

    // 2. Lesen und Sicherung bauen
    let mut infos: HashMap<u16, Info> = HashMap::new();
    let mut sicherung = Sicherung::neu();
    for ((name, cx, cz), y_unten) in &chunks {
        let Some((_, welt)) = welten.iter().find(|(n, _)| n == name) else {
            continue;
        };
        let Some(chunk) = welt.get_chunk(*cx, *cz) else {
            continue;
        };
        let y_unten = (*y_unten).max(welt.get_min_y());
        let y_oben = welt.get_max_y() - 1;
        for lx in 0..16 {
            for lz in 0..16 {
                for y in (y_unten..=y_oben).rev() {
                    let rel = block_pos(lx, y, lz);
                    let id = chunk.get_block_state_id(rel);
                    let info = infos.entry(id).or_insert_with(|| {
                        let zustand = chunk.get_block_state(rel);
                        let text = welt_api::block_state_to_info(id)
                            .map(|i| baue_zustand(&i.name, &i.properties))
                            .unwrap_or_else(|| zustand.block_name.clone());
                        Info {
                            luft: zustand.is_air,
                            passt: passt_zu(&zustand.block_name, farbe),
                            text,
                        }
                    });
                    if info.luft || info.passt {
                        continue;
                    }
                    let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                    sicherung.bloecke.push(GesicherterBlock { welt: name.clone(), x, y, z, id, zustand: info.text.clone() });
                }
            }
        }
    }
    if sicherung.ist_leer() {
        return;
    }

    // 3. Erst sichern – klappt das nicht, wird nichts entfernt
    let epoche = mit(|z| {
        let gesamt = match z.sicherung.take() {
            Some(mut alt) => {
                alt.bloecke.extend(sicherung.bloecke.iter().cloned());
                alt
            }
            None => sicherung.clone(),
        };
        let ergebnis = speicher::schreibe_sicherung(&gesamt);
        z.sicherung = Some(gesamt);
        ergebnis.map(|()| z.epoche)
    });
    if let Err(f) = epoche {
        crate::protokoll::warnung(&format!("Sicherung fehlgeschlagen, Blöcke bleiben stehen: {f}"));
        mit(|z| z.sicherung = None);
        return;
    }

    // 4. Entfernen – Schicht für Schicht von oben nach unten
    let mut setzen: Vec<Setzen> = sicherung
        .bloecke
        .iter()
        .map(|b| {
            let (name, _) = zerlege_zustand(&b.zustand);
            Setzen { welt: b.welt.clone(), x: b.x, y: b.y, z: b.z, id: luft, entity: hat_block_entity(&name) }
        })
        .collect();
    setzen.sort_by_key(|s| std::cmp::Reverse(s.y));
    starte_animation(setzen, false);
}

/// So viele Schichten werden pro Tick entfernt bzw. wieder aufgebaut.
const SCHICHTEN_PRO_TICK: usize = 2;

/// Startet eine Animation. `bloecke` muss schon in der richtigen Reihenfolge sortiert sein.
fn starte_animation(bloecke: Vec<Setzen>, aufbau: bool) {
    let mut schichten: VecDeque<Vec<Setzen>> = VecDeque::new();
    for b in bloecke {
        match schichten.back_mut() {
            Some(s) if s[0].y == b.y => s.push(b),
            _ => schichten.push_back(vec![b]),
        }
    }
    // Eine alte Animation endet hier (die neue übernimmt)
    if let Some(alt) = mit(|z| z.animation.take()) {
        cancel_task(alt.aufgabe);
    }
    let aufgabe = schedule_repeating_task(1, 1, |server| async move {
        animations_schritt(&server).await;
    });
    mit(|z| {
        let epoche = z.epoche;
        z.animation = Some(Animation { schichten, aufbau, epoche, aufgabe });
    });
}

async fn animations_schritt(server: &Server) {
    let Some((schichten, fertig, aufbau, aufgabe)) = mit(|z| {
        let epoche = z.epoche;
        let a = z.animation.as_mut()?;
        if a.epoche != epoche {
            // Jemand hat sofort wiederhergestellt (Stopp) – Animation hinfällig
            let a = z.animation.take()?;
            return Some((Vec::new(), true, false, a.aufgabe));
        }
        let mut teil = Vec::new();
        for _ in 0..SCHICHTEN_PRO_TICK {
            if let Some(s) = a.schichten.pop_front() {
                teil.push(s);
            }
        }
        Some((teil, a.schichten.is_empty(), a.aufbau, a.aufgabe))
    }) else {
        return;
    };

    let mut welten: HashMap<String, Option<welt_api::World>> = HashMap::new();
    let mut chunks: HashMap<(String, i32, i32), Option<welt_api::Chunk>> = HashMap::new();
    for schicht in schichten {
        for b in schicht {
            let welt = welten.entry(b.welt.clone()).or_insert_with(|| server.get_world_by_name(&b.welt));
            let Some(welt) = welt.as_ref() else { continue };
            let pos = block_pos(b.x, b.y, b.z);
            if b.entity {
                if aufbau {
                    welt.set_block_state(pos, b.id, flags()).await;
                    continue;
                }
                // Ohne Drops löschen, damit kein Kisteninhalt herumfliegt
                welt.remove_block_entity(pos);
            }
            let (cx, cz) = (b.x.div_euclid(16), b.z.div_euclid(16));
            match chunks.entry((b.welt.clone(), cx, cz)).or_insert_with(|| welt.get_chunk(cx, cz)) {
                Some(chunk) => chunk.set_block_state(block_pos(b.x.rem_euclid(16), b.y, b.z.rem_euclid(16)), b.id),
                None => welt.set_block_state(pos, b.id, flags()).await,
            }
        }
    }

    if fertig {
        let beendet = mit(|z| {
            if z.animation.as_ref().is_some_and(|a| a.aufgabe == aufgabe) {
                z.animation = None;
            }
            true
        });
        cancel_task(aufgabe);
        // Nach dem Wiederaufbau alles prüfen und die Sicherung löschen
        if beendet && aufbau {
            stelle_wieder_her(server).await;
        }
    }
}

/// Baut die entfernten Blöcke Schicht für Schicht von unten nach oben wieder auf.
fn baue_auf_mit_animation() {
    let Some(bloecke) = mit(|z| {
        z.sicherung.as_ref().map(|s| {
            s.bloecke
                .iter()
                .map(|b| {
                    let (name, _) = zerlege_zustand(&b.zustand);
                    Setzen { welt: b.welt.clone(), x: b.x, y: b.y, z: b.z, id: ziel_id(b), entity: hat_block_entity(&name) }
                })
                .collect::<Vec<_>>()
        })
    }) else {
        return;
    };
    let mut bloecke = bloecke;
    bloecke.sort_by_key(|s| s.y);
    starte_animation(bloecke, true);
}

/// Zustands-ID, die zurückgeschrieben wird (Text bevorzugt, ID als Rückfall).
fn ziel_id(block: &GesicherterBlock) -> u16 {
    let (name, eigenschaften) = zerlege_zustand(&block.zustand);
    welt_api::resolve_block_state(&name, &eigenschaften).unwrap_or(block.id)
}

fn ohne_namensraum(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

/// Schreibt alle gesicherten Blöcke zurück. `true` = alles ist repariert.
pub async fn stelle_wieder_her(server: &Server) -> bool {
    let Some(sicherung) = mit(|z| {
        z.epoche += 1;
        z.sicherung.take()
    }) else {
        return true;
    };
    // Rückwärts: untere Schichten zuerst, damit nichts in Löcher fällt
    let mut nicht_geladen = Vec::new();
    let mut ids: HashMap<String, u16> = HashMap::new();
    let mut welten: HashMap<String, Option<welt_api::World>> = HashMap::new();
    let mut chunks: HashMap<(String, i32, i32), Option<welt_api::Chunk>> = HashMap::new();
    for b in sicherung.bloecke.iter().rev() {
        let welt = welten.entry(b.welt.clone()).or_insert_with(|| server.get_world_by_name(&b.welt));
        let Some(welt) = welt.as_ref() else {
            nicht_geladen.push(b.welt.clone());
            continue;
        };
        let id = *ids.entry(b.zustand.clone()).or_insert_with(|| ziel_id(b));
        let (name, _) = zerlege_zustand(&b.zustand);
        let (cx, cz) = (b.x.div_euclid(16), b.z.div_euclid(16));
        let chunk = if hat_block_entity(&name) {
            None
        } else {
            chunks.entry((b.welt.clone(), cx, cz)).or_insert_with(|| welt.get_chunk(cx, cz)).as_ref()
        };
        match chunk {
            Some(chunk) => chunk.set_block_state(block_pos(b.x.rem_euclid(16), b.y, b.z.rem_euclid(16)), id),
            None => welt.set_block_state(block_pos(b.x, b.y, b.z), id, flags()).await,
        }
    }
    // Nachprüfen – nur was wirklich steht, gilt als repariert. Verglichen wird der Blocktyp,
    // nicht die exakte Zustands-ID: Eigenschaften wie Laub-„distance“ dürfen sich danach ändern.
    let fehlend: Vec<GesicherterBlock> = sicherung
        .bloecke
        .iter()
        .filter(|b| match server.get_world_by_name(&b.welt) {
            None => true,
            Some(welt) => {
                let jetzt = welt.get_block_state(block_pos(b.x, b.y, b.z)).block_name;
                let (soll, _) = zerlege_zustand(&b.zustand);
                ohne_namensraum(&jetzt) != ohne_namensraum(&soll)
            }
        })
        .cloned()
        .collect();
    if fehlend.is_empty() {
        if mit(|z| z.sicherung.is_none()) {
            speicher::loesche_sicherung();
        }
        true
    } else {
        crate::protokoll::warnung(&format!(
            "{} Block/Blöcke konnten nicht zurückgesetzt werden, neuer Versuch folgt.",
            fehlend.len()
        ));
        lege_zurueck(Sicherung { bloecke: fehlend });
        false
    }
}

/// Nicht wiederhergestellte Blöcke zurück in den Zustand (und in die Datei).
fn lege_zurueck(rest: Sicherung) {
    mit(|z| {
        let gesamt = match z.sicherung.take() {
            Some(mut neuer) => {
                neuer.bloecke.extend(rest.bloecke);
                neuer
            }
            None => rest,
        };
        let _ = speicher::schreibe_sicherung(&gesamt);
        z.sicherung = Some(gesamt);
    });
}

/// Beim Laden: liegengebliebene Sicherung übernehmen und zurückschreiben.
/// Klappt es nicht sofort (Welt noch nicht geladen), wird es regelmäßig erneut versucht.
pub async fn repariere_nach_absturz(server: &Server) {
    let Some((sicherung, kaputt)) = speicher::lade_sicherung() else {
        return;
    };
    if kaputt > 0 {
        crate::protokoll::warnung(&format!("{kaputt} unlesbare Zeile(n) in wiederherstellen.txt übersprungen."));
    }
    if sicherung.ist_leer() {
        speicher::loesche_sicherung();
        return;
    }
    crate::protokoll::warnung(&format!(
        "{} Blöcke waren noch nicht zurückgesetzt – werden jetzt repariert.",
        sicherung.bloecke.len()
    ));
    mit(|z| z.sicherung = Some(sicherung));
    if !stelle_wieder_her(server).await {
        plane_nachpruefung();
    }
}

/// Versucht alle 10 Sekunden erneut, bis das Feld repariert ist.
pub fn plane_nachpruefung() {
    if mit(|z| z.nachpruef_aufgabe.is_some()) {
        return;
    }
    let aufgabe = schedule_repeating_task(200, 200, |server| async move {
        if laeuft() || mit(|z| z.sicherung.is_none()) {
            return;
        }
        if stelle_wieder_her(&server).await {
            crate::protokoll::info("Alle Blöcke erfolgreich wiederhergestellt.");
            if let Some(id) = mit(|z| z.nachpruef_aufgabe.take()) {
                cancel_task(id);
            }
        }
    });
    mit(|z| z.nachpruef_aufgabe = Some(aufgabe));
}

/// Kurzbeschreibung des Spielstands für Menü und Befehle.
pub fn status() -> Vec<String> {
    mit(|z| {
        let mut zeilen = Vec::new();
        match &z.spiel {
            Some(_) => zeilen.push("Status: läuft".to_string()),
            None => zeilen.push("Status: gestoppt".to_string()),
        }
        zeilen.push("Gilt für alle auf dem Server".to_string());
        if z.sicherung.is_some() {
            zeilen.push("Blöcke werden gerade zurückgesetzt".to_string());
        }
        zeilen
    })
}
