//! Dateien im Datenordner des Plugins.
//!
//! Pumpkin bindet `plugins/data/bameminigames/` als `data/` in die WASM-Sandbox ein
//! (Rechte `fs.read.data` / `fs.write.data`).

use std::fs;
use std::io::ErrorKind;

use bameminigames_kern::einstellungen::Einstellungen;
use bameminigames_kern::sicherung::Sicherung;

const KONFIG: &str = "data/config.toml";
const SICHERUNG: &str = "data/wiederherstellen.txt";

/// Schreibt erst in eine Hilfsdatei und benennt sie dann um – so ist die Datei nie halb geschrieben.
fn schreibe_sicher(pfad: &str, inhalt: &str) -> Result<(), String> {
    let tmp = format!("{pfad}.tmp");
    fs::write(&tmp, inhalt).map_err(|e| format!("{tmp} konnte nicht geschrieben werden: {e}"))?;
    if let Err(e) = fs::rename(&tmp, pfad) {
        // Manche Dateisysteme erlauben kein Überschreiben per rename – dann direkt schreiben
        fs::write(pfad, inhalt).map_err(|e2| format!("{pfad} konnte nicht geschrieben werden: {e} / {e2}"))?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

/// Lädt die Einstellungen. Fehlt die Datei, gibt es Standardwerte (und die Datei wird angelegt).
pub fn lade_einstellungen() -> (Einstellungen, Vec<String>) {
    match fs::read_to_string(KONFIG) {
        Ok(text) => Einstellungen::aus_toml(&text),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let standard = Einstellungen::default();
            let hinweise = match speichere_einstellungen(&standard) {
                Ok(()) => vec!["config.toml mit Standardwerten angelegt.".to_string()],
                Err(f) => vec![f],
            };
            (standard, hinweise)
        }
        Err(e) => (
            Einstellungen::default(),
            vec![format!("config.toml nicht lesbar ({e}), Standardwerte werden genutzt.")],
        ),
    }
}

pub fn speichere_einstellungen(einstellungen: &Einstellungen) -> Result<(), String> {
    schreibe_sicher(KONFIG, &einstellungen.als_toml())
}

pub fn schreibe_sicherung(sicherung: &Sicherung) -> Result<(), String> {
    schreibe_sicher(SICHERUNG, &sicherung.als_text())
}

/// Liest eine liegengebliebene Sicherung (nach Absturz/Neuladen). Gibt auch die Zahl
/// unlesbarer Zeilen zurück.
pub fn lade_sicherung() -> Option<(Sicherung, usize)> {
    let text = fs::read_to_string(SICHERUNG).ok()?;
    let (sicherung, kaputt) = Sicherung::aus_text(&text);
    Some((sicherung, kaputt))
}

pub fn loesche_sicherung() {
    let _ = fs::remove_file(SICHERUNG);
}
