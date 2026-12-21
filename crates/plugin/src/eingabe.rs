//! Texteingabe für Intervall und Suchzeit.
//!
//! Java-Dialog mit Textfeld und OK-Knopf, gesendet per `/dialog show` über die Konsole
//! (warum nicht `show-dialog`, steht in `bameminigames_kern::dialog`). ESC schließt ohne Änderung.
//! Ein ungültiger Wert wird mit Meldung abgelehnt und das Fenster erscheint erneut.

use bameminigames_kern::dialog::{
    AKTION_PRAEFIX, FELD, dialog_befehl, eingabe_dialog_snbt, lies_payload,
};
use bameminigames_kern::zeit::formatiere_dauer;
use pumpkin_plugin_api::server::CommandSender as ServerSender;
use pumpkin_plugin_api::{Player, Server};

use crate::anzeige;
use crate::menue;
use crate::zustand::{EingabeZiel, Seite, mit};

/// Startet die Eingabe: Menü zu, Dialog schicken.
pub async fn starte(server: &Server, spieler: &Player, ziel: EingabeZiel) {
    let name = spieler.get_name();
    menue::vergiss(&name);
    let aktuell = mit(|z| {
        z.menues.remove(&name);
        z.eingaben.insert(name.clone(), ziel);
        let f = &z.einstellungen.farbrausch;
        match ziel {
            EingabeZiel::Intervall => formatiere_dauer(f.intervall),
            EingabeZiel::Suchzeit => formatiere_dauer(f.suchzeit),
        }
    });
    spieler.close_inventory().await;

    let zweite = format!("Aktuell: {aktuell}  -  z. B. 30s, 3m, 1h");
    let erste = match ziel {
        EingabeZiel::Intervall => "Wie oft eine Farbe gerollt wird.",
        EingabeZiel::Suchzeit => "Zeit, um auf die Farbe zu gehen.",
    };
    let snbt = eingabe_dialog_snbt(
        &format!("{} eingeben", ziel.anzeigename()),
        [erste, &zweite],
        &aktuell,
        ziel.kennung(),
    );
    server
        .execute_command(dialog_befehl(&name, &snbt), ServerSender::Console)
        .await;

}

/// Verarbeitet einen eingegebenen Text (aus Chat oder Dialog).
pub async fn verarbeite(server: &Server, spieler: &Player, eingabe: &str) {
    let name = spieler.get_name();
    let Some(ziel) = mit(|z| z.eingaben.get(&name).copied()) else {
        return;
    };
    let eingabe = eingabe.trim();

    let ergebnis = mit(|z| {
        let mut neu = z.einstellungen.clone();
        let wert = match ziel {
            EingabeZiel::Intervall => neu.farbrausch.setze_intervall(eingabe),
            EingabeZiel::Suchzeit => neu.farbrausch.setze_suchzeit(eingabe),
        }?;
        crate::speicher::speichere_einstellungen(&neu)?;
        z.einstellungen = neu;
        z.eingaben.remove(&name);
        Ok::<u64, String>(wert)
    });
    match ergebnis {
        Ok(wert) => {
            anzeige::erfolg(
                spieler,
                &format!("{} ist jetzt {}.", ziel.anzeigename(), formatiere_dauer(wert)),
            );
            menue::oeffne(spieler, Seite::Farbrausch).await;
        }
        Err(meldung) => {
            anzeige::fehler(spieler, &meldung);
            starte(server, spieler, ziel).await;
        }
    }
}

/// Auswertung eines Dialog-Klicks. `None` = gehört nicht zu diesem Plugin.
pub enum DialogAntwort {
    Wert(EingabeZiel, Option<String>),
}

pub fn deute_dialog(id: &str, payload: Option<&[u8]>) -> Option<DialogAntwort> {
    let ziel = EingabeZiel::aus_kennung(id.strip_prefix(AKTION_PRAEFIX)?)?;
    let wert = payload.and_then(lies_payload).and_then(|mut w| w.remove(FELD));
    Some(DialogAntwort::Wert(ziel, wert))
}
