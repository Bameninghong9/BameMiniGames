//! Texteingabe für Intervall und Suchzeit.
//!
//! Zwei Wege laufen immer gleichzeitig:
//! 1. **Java-Dialog** mit Textfeld, gesendet per `/dialog show` über die Konsole
//!    (warum nicht `show-dialog`, steht in `bameminigames_kern::dialog`).
//! 2. **Chat-Fallback:** Das Menü schließt sich, der Admin tippt den Wert in den Chat.
//!    „abbrechen“ bricht ab. Funktioniert auch, wenn der Dialog nicht ankommt.
//!
//! Was zuerst kommt, gilt. Ungültige Werte werden mit Meldung abgelehnt, die Eingabe
//! bleibt dann offen.

use bameminigames_kern::dialog::{
    AKTION_ABBRECHEN, AKTION_PRAEFIX, FELD, dialog_befehl, eingabe_dialog_snbt, lies_payload,
};
use bameminigames_kern::zeit::formatiere_dauer;
use pumpkin_plugin_api::server::CommandSender as ServerSender;
use pumpkin_plugin_api::{Player, Server};

use crate::anzeige;
use crate::menue;
use crate::zustand::{EingabeZiel, Seite, mit};

/// Startet die Eingabe: Menü zu, Dialog schicken, Chat-Hinweis.
pub async fn starte(server: &Server, spieler: &Player, ziel: EingabeZiel) {
    let name = spieler.get_name();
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

    let beschreibung = match ziel {
        EingabeZiel::Intervall => format!(
            "Wie oft eine Farbe gerollt wird. Aktuell: {aktuell}. Erlaubt: 30s, 3m, 1h, 1m30s. Muss länger als die Suchzeit sein."
        ),
        EingabeZiel::Suchzeit => format!(
            "Wie lange man Zeit hat, auf die Farbe zu gehen. Aktuell: {aktuell}. Erlaubt: 30s, 3m, 1h, 1m30s. Mindestens 1s."
        ),
    };
    let snbt = eingabe_dialog_snbt(
        &format!("Farbrausch – {}", ziel.anzeigename()),
        &beschreibung,
        ziel.anzeigename(),
        &aktuell,
        ziel.kennung(),
    );
    server
        .execute_command(dialog_befehl(&name, &snbt), ServerSender::Console)
        .await;

    anzeige::info(
        spieler,
        &format!(
            "Neuer Wert für {} (aktuell {aktuell}): im Fenster eintippen oder einfach hier in den Chat schreiben, z. B. 1m30s. „abbrechen“ bricht ab.",
            ziel.anzeigename()
        ),
    );
}

/// Ist für diesen Spieler eine Eingabe offen?
pub fn wartet(name: &str) -> bool {
    mit(|z| z.eingaben.contains_key(name))
}

/// Verarbeitet einen eingegebenen Text (aus Chat oder Dialog).
pub async fn verarbeite(spieler: &Player, eingabe: &str) {
    let name = spieler.get_name();
    let Some(ziel) = mit(|z| z.eingaben.get(&name).copied()) else {
        return;
    };
    let eingabe = eingabe.trim();
    if eingabe.eq_ignore_ascii_case("abbrechen") || eingabe.eq_ignore_ascii_case("abbruch") {
        return abbrechen(spieler).await;
    }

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
            anzeige::info(spieler, "Versuch es nochmal oder schreibe „abbrechen“.");
        }
    }
}

pub async fn abbrechen(spieler: &Player) {
    let name = spieler.get_name();
    if mit(|z| z.eingaben.remove(&name)).is_some() {
        anzeige::info(spieler, "Eingabe abgebrochen.");
        menue::oeffne(spieler, Seite::Farbrausch).await;
    }
}

/// Auswertung eines Dialog-Klicks. `None` = gehört nicht zu diesem Plugin.
pub enum DialogAntwort {
    Wert(EingabeZiel, Option<String>),
    Abbrechen,
}

pub fn deute_dialog(id: &str, payload: Option<&[u8]>) -> Option<DialogAntwort> {
    if id == AKTION_ABBRECHEN {
        return Some(DialogAntwort::Abbrechen);
    }
    let ziel = EingabeZiel::aus_kennung(id.strip_prefix(AKTION_PRAEFIX)?)?;
    let wert = payload.and_then(lies_payload).and_then(|mut w| w.remove(FELD));
    Some(DialogAntwort::Wert(ziel, wert))
}
