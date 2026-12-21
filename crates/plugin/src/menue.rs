//! Admin-Menü (Kisten-GUI).
//!
//! Aufbau der Seite „Farbrausch“ (9×6):
//! ```text
//! Reihe 0:  [Zurück] . . . [Info] . . . [Start/Stopp]
//! Reihe 1:  . [Intervall] . [Suchzeit] . [Spielfeld] [Spawn] [Höhe] .
//! Reihe 2:  Wolle Farbe 1–8          Reihe 3: Schalter Farbe 1–8
//! Reihe 4:  Wolle Farbe 9–16         Reihe 5: Schalter Farbe 9–16
//! ```
//! Alle Klicks werden gecancelt; die eigentliche Aktion läuft einen Tick später
//! (siehe [`crate::ereignisse`]), damit der blockierende Event-Handler sofort fertig ist.

use bameminigames_kern::farben::Farbe;
use bameminigames_kern::spielfeld::{MAX_HOEHE, Spielfeld};
use bameminigames_kern::zeit::formatiere_dauer;
use pumpkin_plugin_api::common::{ClickType, NamedColor};
use pumpkin_plugin_api::gui::Gui;
use pumpkin_plugin_api::{Player, Screen, Server, TextComponent};

use crate::anzeige::{self, benannt, item, rgb};
use crate::zustand::{EingabeZiel, OffenesMenue, Seite, mit};
use crate::{eingabe, speicher, spiel};

const START_FARBRAUSCH: u32 = 13;

const ZURUECK: u32 = 0;
const INFO: u32 = 4;
const START_STOPP: u32 = 8;
const INTERVALL: u32 = 10;
const SUCHZEIT: u32 = 12;
const SPIELFELD: u32 = 14;
const SPAWN: u32 = 15;
const HOEHE: u32 = 16;

/// Slot der Wolle (Anzeige) und des Schalters einer Farbe.
fn farb_slots(farbe: Farbe) -> (u32, u32) {
    let i = farbe.index() as u32;
    let (reihe_wolle, spalte) = if i < 8 { (2, i) } else { (4, i - 8) };
    (reihe_wolle * 9 + spalte, (reihe_wolle + 1) * 9 + spalte)
}

fn farbe_an_slot(slot: u32) -> Option<Farbe> {
    Farbe::ALLE.into_iter().find(|f| {
        let (a, b) = farb_slots(*f);
        a == slot || b == slot
    })
}

fn screen(seite: Seite) -> Screen {
    match seite {
        Seite::Start => Screen::Generic9x3,
        Seite::Farbrausch => Screen::Generic9x6,
    }
}

fn titel(seite: Seite) -> TextComponent {
    match seite {
        Seite::Start => benannt("Minispiele", NamedColor::DarkGray),
        Seite::Farbrausch => benannt("Minispiele › Farbrausch", NamedColor::DarkGray),
    }
}

/// Öffnet (oder aktualisiert) eine Menüseite.
pub async fn oeffne(spieler: &Player, seite: Seite) {
    let gui = Gui::new(screen(seite), titel(seite));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;
    let items = match seite {
        Seite::Start => start_items().await,
        Seite::Farbrausch => farbrausch_items().await,
    };
    for (slot, stack) in items {
        gui.set_item(slot, stack).await;
    }

    let name = spieler.get_name();
    // Ist schon ein Fenster offen, schließt Pumpkin es beim Öffnen – dieses Close-Event ignorieren
    let schliesst_altes = spieler.has_open_inventory();
    mit(|z| {
        let erwartet = z.menues.get(&name).map_or(0, |m| m.erwartete_schliessungen)
            + u32::from(schliesst_altes);
        z.menues.insert(name, OffenesMenue { seite, erwartete_schliessungen: erwartet });
    });
    crate::protokoll::info(&format!("[Test] Menü {seite:?} wird geöffnet"));
    spieler.open_gui(gui).await;
}

async fn start_items() -> Vec<(u32, pumpkin_plugin_api::ItemStack)> {
    let mut beschreibung: Vec<String> = spiel::status();
    beschreibung.push(String::new());
    beschreibung.push("Klicken für Einstellungen".into());
    let zeilen: Vec<&str> = beschreibung.iter().map(String::as_str).collect();
    let name = rgb("Farbrausch", Farbe::Hellgruen.rgb()).bold(true);
    vec![(START_FARBRAUSCH, item("minecraft:lime_wool", name, &zeilen).await)]
}

fn feld_beschreibung(feld: &Option<Spielfeld>) -> Vec<String> {
    match feld {
        Some(f) => vec![
            format!("Welt: {}", f.welt),
            format!("X {} bis {}, Z {} bis {}", f.x_min, f.x_max(), f.z_min, f.z_max()),
            format!("Ebene: Y {}", f.y_ebene),
        ],
        None => vec!["Noch nicht gesetzt".into()],
    }
}

async fn farbrausch_items() -> Vec<(u32, pumpkin_plugin_api::ItemStack)> {
    let einst = mit(|z| z.einstellungen.farbrausch.clone());
    let laeuft = spiel::laeuft();
    let mut items = Vec::new();

    items.push((ZURUECK, item("minecraft:arrow", benannt("Zurück", NamedColor::White), &[]).await));

    let status: Vec<String> = spiel::status();
    let status_zeilen: Vec<&str> = status.iter().map(String::as_str).collect();
    items.push((INFO, item("minecraft:book", benannt("Farbrausch", NamedColor::Gold), &status_zeilen).await));

    let (id, name, zeile) = if laeuft {
        ("minecraft:lime_dye", benannt("Spiel läuft", NamedColor::Green), "Klicken zum Stoppen")
    } else {
        ("minecraft:gray_dye", benannt("Spiel gestoppt", NamedColor::Gray), "Klicken zum Starten")
    };
    items.push((START_STOPP, item(id, name, &[zeile]).await));

    let intervall = formatiere_dauer(einst.intervall);
    items.push((
        INTERVALL,
        item(
            "minecraft:clock",
            benannt(&format!("Intervall: {intervall}"), NamedColor::Yellow),
            &["Wie oft eine Farbe gerollt wird", "Muss länger als die Suchzeit sein", "", "Klicken zum Ändern"],
        )
        .await,
    ));
    let suchzeit = formatiere_dauer(einst.suchzeit);
    items.push((
        SUCHZEIT,
        item(
            "minecraft:compass",
            benannt(&format!("Suchzeit: {suchzeit}"), NamedColor::Yellow),
            &["Wie lange man Zeit hat, auf die Farbe zu gehen", "Mindestens 1s", "", "Klicken zum Ändern"],
        )
        .await,
    ));

    let mut feld_zeilen = feld_beschreibung(&einst.spielfeld);
    feld_zeilen.push(String::new());
    feld_zeilen.push("Klicken: 2×2 Chunks um deine Position,".into());
    feld_zeilen.push("Ebene = Block unter deinen Füßen".into());
    let feld_refs: Vec<&str> = feld_zeilen.iter().map(String::as_str).collect();
    items.push((
        SPIELFELD,
        item("minecraft:grass_block", benannt("Spielfeld hier setzen", NamedColor::Aqua), &feld_refs).await,
    ));

    let spawn_zeile = einst
        .spielfeld
        .as_ref()
        .map(|f| format!("Aktuell: {:.1} / {:.1} / {:.1}", f.spawn[0], f.spawn[1], f.spawn[2]))
        .unwrap_or_else(|| "Erst ein Spielfeld setzen".into());
    items.push((
        SPAWN,
        item(
            "minecraft:red_bed",
            benannt("Spawn hier setzen", NamedColor::Aqua),
            &[&spawn_zeile, "Hierhin kommen Spieler beim Beitreten", "und wenn sie raus sind"],
        )
        .await,
    ));

    let hoehe_name = format!("Höhe: {} Schicht{}", einst.hoehe, if einst.hoehe == 1 { "" } else { "en" });
    let grenze = format!("1 bis {MAX_HOEHE} Schichten ab der Ebene nach unten");
    items.push((
        HOEHE,
        item(
            "minecraft:ladder",
            benannt(&hoehe_name, NamedColor::Aqua),
            &[&grenze, "", "Linksklick: +1", "Rechtsklick: −1"],
        )
        .await,
    ));

    for farbe in Farbe::ALLE {
        let (slot_wolle, slot_schalter) = farb_slots(farbe);
        let an = einst.farbe_erlaubt(farbe);
        let name = rgb(farbe.name(), farbe.rgb()).bold(true);
        let zustand = if an { "Wird gerollt" } else { "Wird nicht gerollt" };
        items.push((slot_wolle, item(&farbe.wolle(), name, &[zustand, "Klicken zum Umschalten"]).await));
        let (id, schalter) = if an {
            ("minecraft:lime_dye", benannt(&format!("{}: an", farbe.name()), NamedColor::Green))
        } else {
            ("minecraft:gray_dye", benannt(&format!("{}: aus", farbe.name()), NamedColor::Gray))
        };
        items.push((slot_schalter, item(id, schalter, &["Klicken zum Umschalten"]).await));
    }
    items
}

/// Führt einen Menü-Klick aus (läuft einen Tick nach dem Klick).
pub async fn klick(server: &Server, spieler: &Player, seite: Seite, slot: u32, art: ClickType) {
    // Sicherheitsnetz: Rechte bei jedem Klick erneut prüfen
    if !spieler.has_permission("bameminigames:admin".to_string()).await {
        crate::protokoll::info("[Test] Klick abgelehnt: kein Recht bameminigames:admin");
        spieler.close_inventory().await;
        return;
    }
    match seite {
        Seite::Start => {
            if slot == START_FARBRAUSCH {
                oeffne(spieler, Seite::Farbrausch).await;
            }
        }
        Seite::Farbrausch => farbrausch_klick(server, spieler, slot, art).await,
    }
}

async fn farbrausch_klick(server: &Server, spieler: &Player, slot: u32, art: ClickType) {
    match slot {
        ZURUECK => return oeffne(spieler, Seite::Start).await,
        START_STOPP => {
            if spiel::laeuft() {
                spiel::stoppe(server, Some("Farbrausch wurde von einem Admin gestoppt.")).await;
            } else {
                match spiel::starte(server).await {
                    Ok(m) => anzeige::erfolg(spieler, &m),
                    Err(m) => anzeige::fehler(spieler, &m),
                }
            }
        }
        INTERVALL => return eingabe::starte(server, spieler, EingabeZiel::Intervall).await,
        SUCHZEIT => return eingabe::starte(server, spieler, EingabeZiel::Suchzeit).await,
        SPIELFELD => {
            if spiel::laeuft() {
                anzeige::fehler(spieler, "Das Spielfeld kann nur geändert werden, wenn das Spiel gestoppt ist.");
            } else {
                let (x, y, z) = spieler.get_position();
                let welt = spieler.get_world().get_name();
                let feld = Spielfeld::um_position(&welt, x, y, z);
                let meldung = format!(
                    "Spielfeld gesetzt: X {}–{}, Z {}–{}, Ebene Y {}.",
                    feld.x_min,
                    feld.x_max(),
                    feld.z_min,
                    feld.z_max(),
                    feld.y_ebene
                );
                aendere(spieler, |e| e.farbrausch.spielfeld = Some(feld));
                anzeige::erfolg(spieler, &meldung);
            }
        }
        SPAWN => {
            let (x, y, z) = spieler.get_position();
            let welt = spieler.get_world().get_name();
            let ok = mit(|zst| match &zst.einstellungen.farbrausch.spielfeld {
                Some(f) => f.welt == welt,
                None => false,
            });
            if ok {
                aendere(spieler, |e| {
                    if let Some(f) = e.farbrausch.spielfeld.as_mut() {
                        f.spawn = [x, y, z];
                    }
                });
                anzeige::erfolg(spieler, "Spawn des Spielfelds gesetzt.");
            } else {
                anzeige::fehler(spieler, "Setze zuerst ein Spielfeld in dieser Welt.");
            }
        }
        HOEHE => {
            if spiel::laeuft() {
                anzeige::fehler(spieler, "Die Höhe kann nur geändert werden, wenn das Spiel gestoppt ist.");
            } else {
                let delta = match art {
                    ClickType::Right | ClickType::ShiftRight => -1,
                    _ => 1,
                };
                aendere(spieler, |e| {
                    let neu = e.farbrausch.hoehe + delta;
                    e.farbrausch.setze_hoehe(neu);
                });
            }
        }
        andere => {
            let Some(farbe) = farbe_an_slot(andere) else {
                return;
            };
            aendere(spieler, |e| {
                e.farbrausch.farbe_umschalten(farbe);
            });
        }
    }
    oeffne(spieler, Seite::Farbrausch).await;
}

/// Ändert die Einstellungen und speichert sie sofort.
pub fn aendere(spieler: &Player, aenderung: impl FnOnce(&mut bameminigames_kern::einstellungen::Einstellungen)) {
    let ergebnis = mit(|z| {
        aenderung(&mut z.einstellungen);
        speicher::speichere_einstellungen(&z.einstellungen)
    });
    if let Err(f) = ergebnis {
        anzeige::fehler(spieler, &format!("Konnte nicht speichern: {f}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farb_slots_sind_eindeutig_und_im_fenster() {
        let mut alle = Vec::new();
        for f in Farbe::ALLE {
            let (a, b) = farb_slots(f);
            assert!(a < 54 && b < 54);
            assert_eq!(farbe_an_slot(a), Some(f));
            assert_eq!(farbe_an_slot(b), Some(f));
            alle.push(a);
            alle.push(b);
        }
        for feste in [ZURUECK, INFO, START_STOPP, INTERVALL, SUCHZEIT, SPIELFELD, SPAWN, HOEHE] {
            assert!(!alle.contains(&feste));
            alle.push(feste);
        }
        let anzahl = alle.len();
        alle.sort();
        alle.dedup();
        assert_eq!(alle.len(), anzahl);
    }
}
