//! Admin-Menü (Kisten-GUI).
//!
//! Aufbau der Seite „Farbrausch“ (9×6):
//! ```text
//! Reihe 0:  [Zurück] . . . [Info] . . . [Start/Stopp]
//! Reihe 1:  . . . [Intervall] . [Suchzeit] . . .
//! Reihe 2:  Wolle Farbe 1–8          Reihe 3: Schalter Farbe 1–8
//! Reihe 4:  Wolle Farbe 9–16         Reihe 5: Schalter Farbe 9–16
//! ```
//! Alle Klicks werden gecancelt; die eigentliche Aktion läuft einen Tick später
//! (siehe [`crate::ereignisse`]), damit der blockierende Event-Handler sofort fertig ist.

use bameminigames_kern::farben::Farbe;
use bameminigames_kern::zeit::formatiere_dauer;
use pumpkin_plugin_api::common::{ClickType, NamedColor};
use pumpkin_plugin_api::gui::Gui;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use pumpkin_plugin_api::{Inventory, Player, Screen, Server, TextComponent};

use crate::anzeige::{self, benannt, icon, rgb};
use crate::zustand::{EingabeZiel, OffenesMenue, Seite, mit};
use crate::{eingabe, speicher, spiel};

const START_FARBRAUSCH: u32 = 13;

const ZURUECK: u32 = 0;
const INFO: u32 = 4;
const START_STOPP: u32 = 8;
const INTERVALL: u32 = 12;
const SUCHZEIT: u32 = 14;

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

/// Beide Seiten nutzen dasselbe Fenster (9×6, gleicher Titel und Hintergrund). So kann zwischen
/// ihnen gewechselt werden, ohne das Fenster neu zu öffnen – der Mauszeiger bleibt, wo er ist.
fn screen() -> Screen {
    Screen::Generic9x6
}

fn titel() -> TextComponent {
    anzeige::menue_titel(true, "Minispiele")
}

/// Inhalt der gerade offenen Menüfenster je Spieler. Pumpkin schickt Änderungen daran jeden Tick
/// an den Client – so wird das Menü aktualisiert, ohne es neu zu öffnen (Neu-Öffnen setzt den
/// Mauszeiger in die Mitte zurück).
static INVENTARE: LazyLock<Mutex<HashMap<String, (Seite, Inventory)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn inventare<R>(f: impl FnOnce(&mut HashMap<String, (Seite, Inventory)>) -> R) -> R {
    f(&mut INVENTARE.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Vergisst das Fenster eines Spielers (beim Schließen oder Verlassen).
pub fn vergiss(name: &str) {
    inventare(|i| i.remove(name));
}

async fn items(seite: Seite) -> Vec<(u32, pumpkin_plugin_api::ItemStack)> {
    match seite {
        Seite::Start => start_items().await,
        Seite::Farbrausch => farbrausch_items().await,
    }
}

/// Öffnet eine Menüseite – oder aktualisiert sie, wenn sie schon offen ist.
pub async fn oeffne(spieler: &Player, seite: Seite) {
    let name = spieler.get_name();

    // Ist das Menü schon offen, nur die Items austauschen – Mauszeiger bleibt, wo er ist
    let im_zustand = mit(|z| z.menues.contains_key(&name));
    let fenster = spieler.has_open_inventory();
    let gemerkt = inventare(|i| i.contains_key(&name));
    crate::protokoll::info(&format!("DEBUG oeffne {seite:?}: menue={im_zustand} fenster={fenster} inventar={gemerkt}"));
    let offen = im_zustand && fenster;
    if offen {
        if let Some((_, inventar)) = inventare(|i| i.remove(&name)) {
            let mut neu: HashMap<u32, pumpkin_plugin_api::ItemStack> = items(seite).await.into_iter().collect();
            for slot in 0..54 {
                inventar.set_item(slot, neu.remove(&slot)).await;
            }
            crate::protokoll::info(&format!("DEBUG ausgetauscht, Slot 13 belegt: {}", inventar.get_item(13).is_some()));
            mit(|z| {
                if let Some(m) = z.menues.get_mut(&name) {
                    m.seite = seite;
                }
            });
            inventare(|i| i.insert(name, (seite, inventar)));
            return;
        }
    }

    let gui = Gui::new(screen(), titel());
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;
    for (slot, stack) in items(seite).await {
        gui.set_item(slot, stack).await;
    }
    let inventar = gui.get_inventory().await;

    // Ist schon ein Fenster offen, schließt Pumpkin es beim Öffnen – dieses Close-Event ignorieren
    let schliesst_altes = spieler.has_open_inventory();
    mit(|z| {
        let erwartet = z.menues.get(&name).map_or(0, |m| m.erwartete_schliessungen)
            + u32::from(schliesst_altes);
        z.menues.insert(name.clone(), OffenesMenue { seite, erwartete_schliessungen: erwartet });
    });
    inventare(|i| i.insert(name, (seite, inventar)));
    spieler.open_gui(gui).await;
    crate::protokoll::info("DEBUG open_gui fertig");
}

async fn start_items() -> Vec<(u32, pumpkin_plugin_api::ItemStack)> {
    let mut beschreibung: Vec<String> = spiel::status();
    beschreibung.push(String::new());
    beschreibung.push("Klicken für Einstellungen".into());
    let zeilen: Vec<&str> = beschreibung.iter().map(String::as_str).collect();
    let name = rgb("Farbrausch", Farbe::Hellgruen.rgb()).bold(true);
    vec![(START_FARBRAUSCH, icon("farbrausch", name, &zeilen).await)]
}

async fn farbrausch_items() -> Vec<(u32, pumpkin_plugin_api::ItemStack)> {
    let einst = mit(|z| z.einstellungen.farbrausch.clone());
    let laeuft = spiel::laeuft();
    let mut items = Vec::new();

    items.push((ZURUECK, icon("zurueck", benannt("Zurück", NamedColor::White), &[]).await));

    let status: Vec<String> = spiel::status();
    let status_zeilen: Vec<&str> = status.iter().map(String::as_str).collect();
    items.push((INFO, icon("info", benannt("Farbrausch", NamedColor::Gold), &status_zeilen).await));

    let (id, name, zeile) = if laeuft {
        ("stopp", benannt("Spiel läuft", NamedColor::Green), "Klicken zum Stoppen")
    } else {
        ("start", benannt("Spiel gestoppt", NamedColor::Gray), "Klicken zum Starten")
    };
    items.push((START_STOPP, icon(id, name, &[zeile]).await));

    let intervall = formatiere_dauer(einst.intervall);
    items.push((
        INTERVALL,
        icon(
            "intervall",
            benannt(&format!("Intervall: {intervall}"), NamedColor::Yellow),
            &["Wie oft eine Farbe gerollt wird", "Muss länger als die Suchzeit sein", "", "Klicken zum Ändern"],
        )
        .await,
    ));
    let suchzeit = formatiere_dauer(einst.suchzeit);
    items.push((
        SUCHZEIT,
        icon(
            "suchzeit",
            benannt(&format!("Suchzeit: {suchzeit}"), NamedColor::Yellow),
            &["Wie lange man Zeit hat, auf die Farbe zu gehen", "Mindestens 1s", "", "Klicken zum Ändern"],
        )
        .await,
    ));

    for farbe in Farbe::ALLE {
        let (slot_wolle, slot_schalter) = farb_slots(farbe);
        let an = einst.farbe_erlaubt(farbe);
        let name = rgb(farbe.name(), farbe.rgb()).bold(true);
        let zustand = if an { "Wird gerollt" } else { "Wird nicht gerollt" };
        items.push((slot_wolle, icon(&format!("farbe_{}", farbe.index()), name, &[zustand, "Klicken zum Umschalten"]).await));
        let (id, schalter) = if an {
            ("schalter_an", benannt(&format!("{}: an", farbe.name()), NamedColor::Green))
        } else {
            ("schalter_aus", benannt(&format!("{}: aus", farbe.name()), NamedColor::Gray))
        };
        items.push((slot_schalter, icon(id, schalter, &["Klicken zum Umschalten"]).await));
    }
    items
}

/// Führt einen Menü-Klick aus (läuft einen Tick nach dem Klick).
pub async fn klick(server: &Server, spieler: &Player, seite: Seite, slot: u32, art: ClickType) {
    crate::protokoll::info(&format!("DEBUG klick {seite:?} slot {slot}"));
    // Sicherheitsnetz: Rechte bei jedem Klick erneut prüfen
    if !spieler.has_permission("bameminigames:admin".to_string()).await {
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

async fn farbrausch_klick(server: &Server, spieler: &Player, slot: u32, _art: ClickType) {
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
        for feste in [ZURUECK, INFO, START_STOPP, INTERVALL, SUCHZEIT] {
            assert!(!alle.contains(&feste));
            alle.push(feste);
        }
        let anzahl = alle.len();
        alle.sort();
        alle.dedup();
        assert_eq!(alle.len(), anzahl);
    }
}
