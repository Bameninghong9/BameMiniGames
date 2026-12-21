//! Farbrausch auf dem Server: Starten, Stoppen, Takt, Blöcke entfernen und zurücksetzen.

use std::collections::BTreeSet;

use bameminigames_kern::farben::Farbe;
use bameminigames_kern::farbrausch::{Ereignis, Ergebnis, Farbrausch};
use bameminigames_kern::farbtabelle::passt_zu;
use bameminigames_kern::sicherung::{GesicherterBlock, Sicherung, baue_zustand, zerlege_zustand};
use bameminigames_kern::spielfeld::Spielfeld;
use bameminigames_kern::zeit::formatiere_dauer;
use bameminigames_kern::zufall::Zufall;
use pumpkin_plugin_api::common::{BlockPos, NamedColor};
use pumpkin_plugin_api::host::sounds::Sound;
use pumpkin_plugin_api::scheduler::{cancel_task, schedule_repeating_task};
use pumpkin_plugin_api::world::{self as welt_api, BlockFlags};
use pumpkin_plugin_api::{Player, Server, World};

use crate::anzeige::{an_alle, benannt, rgb, text, titel, ton};
use crate::speicher;
use crate::zustand::{LaufendesSpiel, mit};

/// Takt der Spielschleife in Ticks (4× pro Sekunde für die Fall-Erkennung).
const SCHRITT_TICKS: u64 = 5;
const SCHRITTE_PRO_SEKUNDE: u64 = 20 / SCHRITT_TICKS;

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

/// Position und Weltname eines Spielers.
fn ort(spieler: &Player) -> (String, f64, f64, f64) {
    let (x, y, z) = spieler.get_position();
    (spieler.get_world().get_name(), x, y, z)
}

async fn zum_spawn(spieler: &Player, feld: &Spielfeld, server: &Server) {
    let Some(welt) = server.get_world_by_name(&feld.welt) else {
        return;
    };
    let [x, y, z] = feld.spawn;
    spieler.teleport((x, y, z), None, None, welt).await;
}

/// Startet Farbrausch. `Ok` = Meldung für den Admin, `Err` = Grund, warum es nicht geht.
pub async fn starte(server: &Server) -> Result<String, String> {
    if laeuft() {
        return Err("Farbrausch läuft bereits.".into());
    }
    // Liegt noch eine alte Sicherung herum, zuerst das Feld reparieren
    if mit(|z| z.sicherung.is_some()) && !stelle_wieder_her(server).await {
        return Err("Das Spielfeld konnte noch nicht vollständig wiederhergestellt werden. Bitte später erneut versuchen.".into());
    }
    let (feld, hoehe, farben, angemeldet) = mit(|z| {
        let f = &z.einstellungen.farbrausch;
        (f.spielfeld.clone(), f.hoehe, f.farben.clone(), z.angemeldet.clone())
    });
    let Some(feld) = feld else {
        return Err("Es ist noch kein Spielfeld gesetzt (Menü → „Spielfeld hier setzen“).".into());
    };
    if farben.is_empty() {
        return Err("Es ist keine Farbe eingeschaltet.".into());
    }
    if server.get_world_by_name(&feld.welt).is_none() {
        return Err(format!("Die Welt „{}“ des Spielfelds ist nicht geladen.", feld.welt));
    }

    // Teilnehmer: angemeldete Spieler, die online sind, plus alle, die im Spielfeld stehen
    let mut teilnehmer = BTreeSet::new();
    let mut zu_teleportieren = Vec::new();
    for spieler in server.get_all_players() {
        let name = spieler.get_name();
        let (w, x, y, z) = ort(&spieler);
        let im_feld = feld.im_bereich(&w, x, y, z, hoehe);
        if im_feld || angemeldet.contains(&name) {
            teilnehmer.insert(name);
            if !im_feld {
                zu_teleportieren.push(spieler);
            }
        }
    }
    if teilnehmer.is_empty() {
        return Err("Niemand steht im Spielfeld oder hat sich mit /minigames join angemeldet.".into());
    }
    for spieler in &zu_teleportieren {
        zum_spawn(spieler, &feld, server).await;
    }

    let anzahl = teilnehmer.len();
    let aufgabe = schedule_repeating_task(SCHRITT_TICKS, SCHRITT_TICKS, |server| async move {
        schritt(&server).await;
    });
    mit(|z| {
        z.spiel = Some(LaufendesSpiel {
            spiel: Farbrausch::neu(teilnehmer),
            zufall: Zufall::neu(zufalls_startwert()),
            schritte: 0,
            aufgabe,
        });
    });
    an_alle(
        server,
        &format!("Farbrausch startet in 5 Sekunden mit {anzahl} Spieler(n)! Bleib auf der richtigen Farbe."),
        NamedColor::Yellow,
    );
    Ok(format!("Farbrausch gestartet ({anzahl} Spieler)."))
}

/// Stoppt das Spiel und setzt das Spielfeld zurück.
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

/// Wird alle 5 Ticks aufgerufen.
async fn schritt(server: &Server) {
    let Some(ereignisse) = mit(|z| {
        let einst = z.einstellungen.farbrausch.clone();
        let laufend = z.spiel.as_mut()?;
        laufend.schritte += 1;
        let ereignisse = if laufend.schritte % SCHRITTE_PRO_SEKUNDE == 0 {
            laufend
                .spiel
                .sekunde(einst.intervall, einst.suchzeit, &einst.farben, &mut laufend.zufall)
        } else {
            Vec::new()
        };
        Some(ereignisse)
    }) else {
        return;
    };
    pruefe_gefallene(server).await;
    if !laeuft() {
        return;
    }
    for ereignis in ereignisse {
        verarbeite(server, ereignis).await;
    }
}

/// Spieler, die gerade Titel/Countdown sehen sollen: Teilnehmer + alle im Spielfeld.
fn empfaenger(server: &Server) -> Vec<Player> {
    let Some((feld, hoehe, teilnehmer)) = mit(|z| {
        let feld = z.einstellungen.farbrausch.spielfeld.clone()?;
        let teilnehmer: BTreeSet<String> = z.spiel.as_ref()?.spiel.teilnehmer().cloned().collect();
        Some((feld, z.einstellungen.farbrausch.hoehe, teilnehmer))
    }) else {
        return Vec::new();
    };
    server
        .get_all_players()
        .into_iter()
        .filter(|s| {
            if teilnehmer.contains(&s.get_name()) {
                return true;
            }
            let (w, x, y, z) = ort(s);
            feld.im_bereich(&w, x, y, z, hoehe)
        })
        .collect()
}

async fn verarbeite(server: &Server, ereignis: Ereignis) {
    match ereignis {
        Ereignis::FarbeGerollt { farbe, suchzeit } => {
            for s in empfaenger(server) {
                let oben = rgb(&farbe.titel(), farbe.rgb()).bold(true);
                let unten = text(&format!("Stell dich auf {} – {}!", farbe.name(), formatiere_dauer(suchzeit)));
                titel(&s, oben, unten, (suchzeit.min(5) * 20) as i32);
                ton(&s, Sound::BlockNoteBlockPling, 1.2);
            }
        }
        Ereignis::Countdown { farbe, rest, ton: mit_ton } => {
            for s in empfaenger(server) {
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
            for s in empfaenger(server) {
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

/// Prüft, wer unter die Spielfeld-Ebene gefallen ist.
async fn pruefe_gefallene(server: &Server) {
    let Some((feld, hoehe, teilnehmer)) = mit(|z| {
        let feld = z.einstellungen.farbrausch.spielfeld.clone()?;
        let namen: Vec<String> = z.spiel.as_ref()?.spiel.teilnehmer().cloned().collect();
        Some((feld, z.einstellungen.farbrausch.hoehe, namen))
    }) else {
        return;
    };

    for name in teilnehmer {
        let spieler = server.get_player_by_name(&name);
        let raus = match &spieler {
            None => true, // nicht mehr online
            Some(s) => {
                let (w, _, y, _) = ort(s);
                feld.ist_herausgefallen(&w, y, hoehe)
            }
        };
        if !raus {
            continue;
        }
        let Some(ergebnis) = mit(|z| z.spiel.as_mut().map(|l| l.spiel.ausscheiden(&name))) else {
            return;
        };
        if ergebnis == Ergebnis::NichtDabei {
            continue;
        }
        let uebrig = mit(|z| z.spiel.as_ref().map_or(0, |l| l.spiel.teilnehmer().count()));
        an_alle(server, &format!("{name} ist raus! Noch {uebrig} im Spiel."), NamedColor::Red);
        if let Some(s) = &spieler {
            zum_spawn(s, &feld, server).await;
        }
        if beende_wenn_noetig(server, ergebnis).await {
            return;
        }
    }
}

/// Reagiert auf das Ergebnis nach einem Ausscheiden. `true` = Spiel ist vorbei.
pub async fn beende_wenn_noetig(server: &Server, ergebnis: Ergebnis) -> bool {
    match ergebnis {
        Ergebnis::Sieger(name) => {
            for s in server.get_all_players() {
                let oben = benannt(&format!("{name} hat gewonnen!"), NamedColor::Gold).bold(true);
                titel(&s, oben, text("Farbrausch ist vorbei"), 80);
                ton(&s, Sound::EntityPlayerLevelup, 1.0);
            }
            stoppe(server, Some(&format!("{name} hat Farbrausch gewonnen!"))).await;
            true
        }
        Ergebnis::KeinerMehr => {
            stoppe(server, Some("Farbrausch ist vorbei – niemand ist mehr im Spiel.")).await;
            true
        }
        Ergebnis::Weiter | Ergebnis::NichtDabei => false,
    }
}

fn block_pos(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos { x, y, z }
}

/// Entfernt alle Blöcke, die nicht zu `farbe` passen. Sichert sie vorher in eine Datei.
async fn entferne_bloecke(server: &Server, farbe: Farbe) {
    let Some((feld, hoehe)) = mit(|z| {
        let f = &z.einstellungen.farbrausch;
        f.spielfeld.clone().map(|feld| (feld, f.hoehe))
    }) else {
        return;
    };
    let Some(welt) = server.get_world_by_name(&feld.welt) else {
        return;
    };
    let luft = welt_api::resolve_block_state("minecraft:air", &[]).unwrap_or(0);

    // 1. Feld lesen (synchron) und Sicherung bauen
    let mut sicherung = Sicherung::neu(&feld.welt);
    for (x, y, z) in feld.bloecke(hoehe) {
        let zustand = welt.get_block_state(block_pos(x, y, z));
        if zustand.is_air || passt_zu(&zustand.block_name, farbe) {
            continue;
        }
        let text = welt_api::block_state_to_info(zustand.id)
            .map(|i| baue_zustand(&i.name, &i.properties))
            .unwrap_or_else(|| zustand.block_name.clone());
        sicherung.bloecke.push(GesicherterBlock { x, y, z, id: zustand.id, zustand: text });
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

/// Schreibt alle gesicherten Blöcke zurück. `true` = Feld ist vollständig repariert.
pub async fn stelle_wieder_her(server: &Server) -> bool {
    let Some(sicherung) = mit(|z| {
        z.epoche += 1;
        z.sicherung.take()
    }) else {
        return true;
    };
    let Some(welt) = server.get_world_by_name(&sicherung.welt) else {
        lege_zurueck(sicherung);
        return false;
    };
    stelle_in_welt_wieder_her(&welt, sicherung).await
}

async fn stelle_in_welt_wieder_her(welt: &World, sicherung: Sicherung) -> bool {
    // Rückwärts: untere Schichten zuerst, damit nichts in Löcher fällt
    for b in sicherung.bloecke.iter().rev() {
        welt.set_block_state(block_pos(b.x, b.y, b.z), ziel_id(b), flags()).await;
    }
    // Nachprüfen – nur was wirklich steht, gilt als repariert. Verglichen wird der Blocktyp,
    // nicht die exakte Zustands-ID: Eigenschaften wie Laub-„distance“ dürfen sich danach ändern.
    let fehlend: Vec<GesicherterBlock> = sicherung
        .bloecke
        .iter()
        .filter(|b| {
            let jetzt = welt.get_block_state(block_pos(b.x, b.y, b.z)).block_name;
            let (soll, _) = zerlege_zustand(&b.zustand);
            ohne_namensraum(&jetzt) != ohne_namensraum(&soll)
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
        lege_zurueck(Sicherung { welt: sicherung.welt, bloecke: fehlend });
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
        "Spielfeld war nicht zurückgesetzt ({} Blöcke) – wird jetzt repariert.",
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
            crate::protokoll::info("Spielfeld erfolgreich wiederhergestellt.");
            if let Some(id) = mit(|z| z.nachpruef_aufgabe.take()) {
                cancel_task(id);
            }
        }
    });
    mit(|z| z.nachpruef_aufgabe = Some(aufgabe));
}

/// Spieler tritt bei (Befehl /minigames join).
pub async fn beitreten(server: &Server, spieler: &Player) -> Result<String, String> {
    let name = spieler.get_name();
    let Some(feld) = mit(|z| z.einstellungen.farbrausch.spielfeld.clone()) else {
        return Err("Es gibt noch kein Spielfeld. Ein Admin muss es zuerst setzen.".into());
    };
    let neu = mit(|z| z.angemeldet.insert(name.clone()));
    let im_spiel = mit(|z| z.spiel.as_mut().map(|l| l.spiel.beitreten(&name)));
    zum_spawn(spieler, &feld, server).await;
    Ok(match (im_spiel, neu) {
        (Some(_), _) => "Du spielst jetzt bei Farbrausch mit – viel Glück!".into(),
        (None, true) => "Du bist für Farbrausch angemeldet. Es geht los, sobald ein Admin startet.".into(),
        (None, false) => "Du bist bereits angemeldet.".into(),
    })
}

/// Spieler verlässt (Befehl /minigames leave oder Server verlassen).
pub async fn verlassen(server: &Server, name: &str) -> bool {
    let war_angemeldet = mit(|z| z.angemeldet.remove(name));
    let ergebnis = mit(|z| z.spiel.as_mut().map(|l| l.spiel.ausscheiden(name)));
    match ergebnis {
        Some(Ergebnis::NichtDabei) | None => war_angemeldet,
        Some(e) => {
            an_alle(server, &format!("{name} hat Farbrausch verlassen."), NamedColor::Gray);
            beende_wenn_noetig(server, e).await;
            true
        }
    }
}

/// Kurzbeschreibung des Spielstands für Menü und Befehle.
pub fn status() -> Vec<String> {
    mit(|z| {
        let mut zeilen = Vec::new();
        match &z.spiel {
            Some(l) => {
                zeilen.push("Status: läuft".to_string());
                let namen: Vec<&String> = l.spiel.teilnehmer().collect();
                zeilen.push(format!("Im Spiel: {}", namen.len()));
            }
            None => zeilen.push("Status: gestoppt".to_string()),
        }
        zeilen.push(format!("Angemeldet: {}", z.angemeldet.len()));
        if z.sicherung.is_some() {
            zeilen.push("Spielfeld wird gerade wiederhergestellt".to_string());
        }
        zeilen
    })
}
