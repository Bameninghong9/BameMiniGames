//! Event-Handler.
//!
//! Blockierende Handler (Klick, Chat, Dialog) setzen nur `cancelled` und planen die eigentliche
//! Arbeit einen Tick später ein. So hält kein Handler den Server auf und es wird nie ein
//! Zustands-Borrow über ein `.await` gehalten.

use pumpkin_plugin_api::events::{
    DialogClickActionEvent, EventHandler, EventRef, InventoryClickEvent, InventoryCloseEvent,
    PlayerChatEvent, PlayerJoinEvent, PlayerLeaveEvent,
};
use pumpkin_plugin_api::scheduler::schedule_delayed_task;
use pumpkin_plugin_api::Server;

use crate::eingabe::{self, DialogAntwort};
use crate::zustand::mit;
use crate::{menue, spiel};

pub struct MenueKlick;

impl EventHandler<InventoryClickEvent> for MenueKlick {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut daten) = event.get() else {
            return;
        };
        let name = daten.player.get_name();
        let seite = mit(|z| z.menues.get(&name).map(|m| m.seite));
        crate::protokoll::info(&format!(
            "[Test] Klick von {name}: Slot {}, Fenster {:?}, Menü gemerkt: {:?}",
            daten.slot, daten.window_type, seite
        ));
        let Some(seite) = seite else {
            return;
        };
        // Klick in einem fremden Fenster (z. B. eigenes Inventar ohne Menü)? Dann nicht anfassen.
        if daten.window_type.is_none() {
            return;
        }
        // Jeden Klick im Menü abbrechen – niemand kann Items herausnehmen oder hineinlegen
        daten.cancelled = true;
        let slot = daten.slot;
        let art = daten.click_type;
        let _ = event.set(daten);

        let Ok(slot) = u32::try_from(slot) else {
            return;
        };
        schedule_delayed_task(1, move |server| async move {
            let Some(spieler) = server.get_player_by_name(&name) else {
                return;
            };
            crate::protokoll::info(&format!("[Test] Klick wird ausgeführt: Slot {slot}"));
            menue::klick(&server, &spieler, seite, slot, art).await;
        });
    }
}

pub struct MenueSchliessen;

impl EventHandler<InventoryCloseEvent> for MenueSchliessen {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(daten) = event.get() else {
            return;
        };
        let name = daten.player.get_name();
        crate::protokoll::info(&format!("[Test] Fenster geschlossen von {name}: {:?}", daten.window_type));
        mit(|z| {
            if let Some(menue) = z.menues.get_mut(&name) {
                if menue.erwartete_schliessungen > 0 {
                    menue.erwartete_schliessungen -= 1;
                } else {
                    z.menues.remove(&name);
                }
            }
        });
    }
}

/// Chat-Fallback für die Werteingabe.
pub struct ChatEingabe;

impl EventHandler<PlayerChatEvent> for ChatEingabe {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerChatEvent>) {
        let Ok(mut daten) = event.get() else {
            return;
        };
        let name = daten.player.get_name();
        if !eingabe::wartet(&name) {
            return;
        }
        // Die Eingabe soll nicht im öffentlichen Chat landen
        daten.cancelled = true;
        let text = daten.message.clone();
        let _ = event.set(daten);
        schedule_delayed_task(1, move |server| async move {
            if let Some(spieler) = server.get_player_by_name(&name) {
                eingabe::verarbeite(&spieler, &text).await;
            }
        });
    }
}

/// Antwort aus dem Java-Dialog.
pub struct DialogKlick;

impl EventHandler<DialogClickActionEvent> for DialogKlick {
    async fn handle(&self, _server: Server, event: EventRef<'_, DialogClickActionEvent>) {
        let Ok(mut daten) = event.get() else {
            return;
        };
        let Some(antwort) = eingabe::deute_dialog(&daten.id, daten.payload.as_deref()) else {
            return;
        };
        let name = daten.player.get_name();
        daten.cancelled = true;
        let _ = event.set(daten);

        // Nur wer wirklich gerade eine Eingabe offen hat, darf etwas ändern
        let offen = mit(|z| z.eingaben.get(&name).copied());
        let Some(offenes_ziel) = offen else {
            return;
        };
        schedule_delayed_task(1, move |server| async move {
            let Some(spieler) = server.get_player_by_name(&name) else {
                return;
            };
            match antwort {
                DialogAntwort::Abbrechen => eingabe::abbrechen(&spieler).await,
                DialogAntwort::Wert(ziel, _) if ziel != offenes_ziel => {}
                DialogAntwort::Wert(_, Some(wert)) => eingabe::verarbeite(&spieler, &wert).await,
                DialogAntwort::Wert(_, None) => crate::anzeige::fehler(
                    &spieler,
                    "Der Wert aus dem Fenster kam nicht an. Bitte schreibe ihn in den Chat.",
                ),
            }
        });
    }
}

/// Server verlassen: aus Menü, Eingabe und Spiel austragen.
pub struct Verlassen;

impl EventHandler<PlayerLeaveEvent> for Verlassen {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(daten) = event.get() else {
            return;
        };
        let name = daten.player.get_name();
        mit(|z| {
            z.menues.remove(&name);
            z.eingaben.remove(&name);
        });
        // Die eigentliche Spiel-Logik später, damit der Spieler sicher weg ist
        schedule_delayed_task(1, move |server| async move {
            let im_spiel = mit(|z| z.spiel.as_ref().is_some_and(|l| l.spiel.ist_dabei(&name)));
            if im_spiel {
                // Angemeldet bleiben – nur aus der laufenden Runde nehmen
                let ergebnis = mit(|z| z.spiel.as_mut().map(|l| l.spiel.ausscheiden(&name)));
                if let Some(e) = ergebnis {
                    crate::anzeige::an_alle(
                        &server,
                        &format!("{name} hat den Server verlassen und ist raus."),
                        pumpkin_plugin_api::common::NamedColor::Gray,
                    );
                    spiel::beende_wenn_noetig(&server, e).await;
                }
            }
        });
    }
}

/// Beim Beitreten eines Spielers: liegengebliebene Sicherung erneut versuchen
/// (Chunks sind dann sicher geladen).
pub struct Beitreten;

impl EventHandler<PlayerJoinEvent> for Beitreten {
    async fn handle(&self, _server: Server, _event: EventRef<'_, PlayerJoinEvent>) {
        if mit(|z| z.sicherung.is_some()) && !spiel::laeuft() {
            schedule_delayed_task(40, |server| async move {
                if mit(|z| z.sicherung.is_some()) && !spiel::laeuft() {
                    spiel::stelle_wieder_her(&server).await;
                }
            });
        }
    }
}
