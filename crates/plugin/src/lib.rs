//! BameMiniGames – Minispiel-Plugin für Pumpkin (WASM-Komponente, `wasm32-wasip3`).
//!
//! Die Spiellogik steckt im Crate `bameminigames-kern`; hier ist nur die Anbindung an den
//! Server: Befehle, Menü, Events, Scheduler, Dateien.

mod anzeige;
mod befehle;
mod eingabe;
mod ereignisse;
mod menue;
mod protokoll;
mod speicher;
mod spiel;
mod zustand;

use pumpkin_plugin_api::permission::{Permission, PermissionDefault, PermissionLevel};
use pumpkin_plugin_api::{Context, EventPriority, Plugin, PluginMetadata, Result, register_plugin};

use crate::zustand::mit;

struct BameMiniGames;

impl Plugin for BameMiniGames {
    fn new() -> Self {
        BameMiniGames
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            // Der Name bestimmt den Datenordner (plugins/data/bameminigames/) und den
            // Namensraum der Rechte (bameminigames:...)
            name: "bameminigames".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["BameMiniGames".into()],
            description: "Minispiele für Pumpkin – zuerst Farbrausch".into(),
            dependencies: Vec::new(),
            // Nur Dateizugriff im eigenen Datenordner, kein Netzwerk
            permissions: vec!["fs.read.data".into(), "fs.write.data".into()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        // 1. Einstellungen laden
        let (einstellungen, hinweise) = speicher::lade_einstellungen();
        for h in &hinweise {
            protokoll::info(h);
        }
        mit(|z| z.einstellungen = einstellungen);

        // 2. Rechte
        context.register_permission(&Permission {
            node: befehle::RECHT_ADMIN.into(),
            description: "Darf /adminminigames nutzen und Minispiele verwalten".into(),
            default: PermissionDefault::Op(PermissionLevel::Two),
            children: Vec::new(),
        })?;
        context.register_permission(&Permission {
            node: befehle::RECHT_SPIELEN.into(),
            description: "Darf /minigames join und leave nutzen".into(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        })?;

        // 3. Befehle und Events
        befehle::registriere(&context).await;
        context.register_event_handler(ereignisse::MenueKlick, EventPriority::Highest, true);
        context.register_event_handler(ereignisse::MenueSchliessen, EventPriority::Normal, false);
        context.register_event_handler(ereignisse::ChatEingabe, EventPriority::Highest, true);
        context.register_event_handler(ereignisse::DialogKlick, EventPriority::Normal, true);
        context.register_event_handler(ereignisse::Verlassen, EventPriority::Normal, false);
        context.register_event_handler(ereignisse::Beitreten, EventPriority::Normal, false);

        // 4. Liegengebliebene Sicherung (Absturz/Neuladen) zurückschreiben
        let server = context.get_server();
        spiel::repariere_nach_absturz(&server).await;

        protokoll::info("Geladen. Admin-Menü: /adminminigames");
        Ok(())
    }

    async fn on_unload(&self, context: Context) -> Result<()> {
        let server = context.get_server();
        // Spiel stoppen und Feld zurücksetzen; klappt das nicht, bleibt die Sicherungsdatei liegen
        spiel::stoppe(&server, Some("Farbrausch wurde beendet (Plugin wird entladen).")).await;
        if !spiel::stelle_wieder_her(&server).await {
            protokoll::warnung("Spielfeld nicht vollständig zurückgesetzt – wird beim nächsten Laden repariert.");
        }
        let _ = mit(|z| speicher::speichere_einstellungen(&z.einstellungen));
        Ok(())
    }
}

register_plugin!(BameMiniGames);
