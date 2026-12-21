//! Farbrausch auf dem Server: Starten, Stoppen, Takt, Blöcke entfernen und zurücksetzen.
//!
//! Das Spiel gilt für alle, die auf dem Server sind. Ist die Suchzeit um, verschwinden um jeden
//! Spieler herum (2×2 Chunks, Schichten unter den Füßen) alle Blöcke, die nicht zur Farbe passen.

use std::collections::BTreeSet;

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
use crate::zustand::{LaufendesSpiel, mit};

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
        Ereignis::BloeckeWiederherstellen => {
            stelle_wieder_her(server).await;
        }
        Ereignis::KeineFarbeErlaubt => {
            stoppe(server, Some("Farbrausch gestoppt: Es ist keine Farbe eingeschaltet.")).await;
        }
    }
}

fn block_pos(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos { x, y, z }
}

/// Blöcke, die nie verschwinden: Inhalte (Kisten, Öfen …) gingen beim Zurücksetzen verloren,
/// Flüssigkeiten und Portale würden sich verändern.
fn geschuetzt(name: &str) -> bool {
    const TEILE: &[&str] = &[
        "chest", "barrel", "shulker_box", "furnace", "smoker", "hopper", "dispenser", "dropper", "sign", "banner",
        "_bed", "spawner", "beacon", "lectern", "brewing_stand", "enchanting_table", "jukebox", "crafter",
        "decorated_pot", "bookshelf", "command_block", "structure_block", "jigsaw", "portal", "bedrock", "barrier",
        "head", "skull", "campfire", "bell", "conduit", "beehive", "bee_nest", "sculk_sensor", "sculk_shrieker",
        "sculk_catalyst", "vault", "creaking_heart", "piston", "water", "lava", "bubble_column", "frame", "end_gateway",
    ];
    let name = ohne_namensraum(name);
    TEILE.iter().any(|t| name.contains(t))
}

/// Entfernt um jeden Spieler alle Blöcke, die nicht zu `farbe` passen. Sichert sie vorher in eine Datei.
async fn entferne_bloecke(server: &Server, farbe: Farbe) {
    let luft = welt_api::resolve_block_state("minecraft:air", &[]).unwrap_or(0);

    // 1. Bereiche aller Spieler lesen und Sicherung bauen (jede Position nur einmal)
    let mut sicherung = Sicherung::neu();
    let mut gesehen: BTreeSet<(String, i32, i32, i32)> = BTreeSet::new();
    let mut welten = Vec::new();
    for spieler in server.get_all_players() {
        let welt = spieler.get_world();
        let name = welt.get_name();
        let (x, y, z) = spieler.get_position();
        for (bx, by, bz) in Bereich::um_position(x, y, z).bloecke() {
            if !gesehen.insert((name.clone(), bx, by, bz)) {
                continue;
            }
            let zustand = welt.get_block_state(block_pos(bx, by, bz));
            if zustand.is_air || passt_zu(&zustand.block_name, farbe) || geschuetzt(&zustand.block_name) {
                continue;
            }
            let text = welt_api::block_state_to_info(zustand.id)
                .map(|i| baue_zustand(&i.name, &i.properties))
                .unwrap_or_else(|| zustand.block_name.clone());
            sicherung.bloecke.push(GesicherterBlock { welt: name.clone(), x: bx, y: by, z: bz, id: zustand.id, zustand: text });
        }
        if !welten.iter().any(|(n, _)| *n == name) {
            welten.push((name, welt));
        }
    }
    if sicherung.ist_leer() {
        return;
    }

    // 2. Erst sichern – klappt das nicht, wird nichts entfernt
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
    let epoche = match epoche {
        Ok(e) => e,
        Err(f) => {
            crate::protokoll::warnung(&format!("Sicherung fehlgeschlagen, Blöcke bleiben stehen: {f}"));
            mit(|z| z.sicherung = None);
            return;
        }
    };

    // 3. Entfernen – bricht ab, sobald jemand wiederherstellt (Stopp, Entladen)
    for b in &sicherung.bloecke {
        if mit(|z| z.epoche) != epoche {
            break;
        }
        let Some((_, welt)) = welten.iter().find(|(n, _)| *n == b.welt) else {
            continue;
        };
        welt.set_block_state(block_pos(b.x, b.y, b.z), luft, flags()).await;
    }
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
    for b in sicherung.bloecke.iter().rev() {
        match server.get_world_by_name(&b.welt) {
            Some(welt) => welt.set_block_state(block_pos(b.x, b.y, b.z), ziel_id(b), flags()).await,
            None => nicht_geladen.push(b.welt.clone()),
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
