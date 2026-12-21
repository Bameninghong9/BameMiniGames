//! Event-Handler.
//!
//! Blockierende Handler (Klick, Dialog) setzen nur `cancelled` und planen die eigentliche
//! Arbeit einen Tick später ein. So hält kein Handler den Server auf und es wird nie ein
//! Zustands-Borrow über ein `.await` gehalten.

use pumpkin_plugin_api::events::{
    DialogClickActionEvent, EventHandler, EventRef, InventoryClickEvent, InventoryCloseEvent,
    PlayerJoinEvent, PlayerLeaveEvent,
};
use pumpkin_plugin_api::scheduler::schedule_delayed_task;
use pumpkin_plugin_api::Server;

use crate::eingabe::{self, DialogAntwort};
use crate::zustand::mit;
use crate::{menue, spiel};

pub struct MenueKlick;

impl EventHandler<InventoryClickEvent> for MenueKlick {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryClickEvent>) {
        crate::protokoll::info("DEBUG click-event kommt an");
        let mut daten = match event.get() {
            Ok(d) => d,
            Err(f) => {
                crate::protokoll::info(&format!("DEBUG click-event get fehlgeschlagen: {f:?}"));
                return;
            }
        };
        let name = daten.player.get_name();
        crate::protokoll::info(&format!(
            "DEBUG click-event slot {} fenster {:?} menue {:?}",
            daten.slot,
            daten.window_type.is_some(),
            mit(|z| z.menues.get(&name).map(|m| (m.seite, m.erwartete_schliessungen)))
        ));
        let Some(seite) = mit(|z| z.menues.get(&name).map(|m| m.seite)) else {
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
            menue::klick(&server, &spieler, seite, slot, art).await;
        });
    }
}

pub struct MenueSchliessen;

impl EventHandler<InventoryCloseEvent> for MenueSchliessen {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        crate::protokoll::info("DEBUG close-event kommt an");
        let Ok(daten) = event.get() else {
            return;
        };
        let name = daten.player.get_name();
        mit(|z| {
            if let Some(menue) = z.menues.get_mut(&name) {
                if menue.erwartete_schliessungen > 0 {
                    menue.erwartete_schliessungen -= 1;
                } else {
                    z.menues.remove(&name);
                }
            }
        });
        if mit(|z| !z.menues.contains_key(&name)) {
            menue::vergiss(&name);
        }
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
            if !spieler.has_permission("bameminigames:admin".to_string()).await {
                return;
            }
            match antwort {
                DialogAntwort::Wert(ziel, _) if ziel != offenes_ziel => {}
                DialogAntwort::Wert(_, Some(wert)) => eingabe::verarbeite(&server, &spieler, &wert).await,
                DialogAntwort::Wert(_, None) => crate::anzeige::fehler(&spieler, "Der Wert aus dem Fenster kam nicht an."),
            }
        });
    }
}

/// Server verlassen: offenes Menü und Eingabe vergessen.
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
        menue::vergiss(&name);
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
