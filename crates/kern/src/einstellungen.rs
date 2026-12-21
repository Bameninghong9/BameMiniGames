//! Einstellungen, gespeichert in `plugins/data/bameminigames/config.toml`.
//!
//! Zeiten stehen im selben Format in der Datei wie im Menü (`1m30s`), damit man sie
//! auch von Hand bearbeiten kann.

use serde::{Deserialize, Serialize};

use crate::farben::Farbe;
use crate::spielfeld::{MAX_HOEHE, Spielfeld};
use crate::zeit::{formatiere_dauer, parse_dauer, pruefe_zeiten};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    pub farbrausch: FarbrauschEinstellungen,
}

impl Default for Einstellungen {
    fn default() -> Self {
        Einstellungen {
            farbrausch: FarbrauschEinstellungen::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FarbrauschEinstellungen {
    /// Wie oft eine Farbe gerollt wird.
    #[serde(with = "dauer_text")]
    pub intervall: u64,
    /// Wie lange man Zeit hat, auf die Farbe zu gehen.
    #[serde(with = "dauer_text")]
    pub suchzeit: u64,
    /// Anzahl Schichten des Spielfelds (ab der Ebene nach unten).
    pub hoehe: i32,
    /// Farben, die gerollt werden dürfen.
    pub farben: Vec<Farbe>,
    /// Gesetztes Spielfeld, falls schon eines festgelegt wurde.
    pub spielfeld: Option<Spielfeld>,
}

impl Default for FarbrauschEinstellungen {
    fn default() -> Self {
        FarbrauschEinstellungen {
            intervall: 30,
            suchzeit: 10,
            hoehe: 1,
            farben: Farbe::ALLE.to_vec(),
            spielfeld: None,
        }
    }
}

impl FarbrauschEinstellungen {
    pub fn farbe_erlaubt(&self, farbe: Farbe) -> bool {
        self.farben.contains(&farbe)
    }

    /// Schaltet eine Farbe um und gibt den neuen Zustand zurück.
    pub fn farbe_umschalten(&mut self, farbe: Farbe) -> bool {
        if let Some(pos) = self.farben.iter().position(|f| *f == farbe) {
            self.farben.remove(pos);
            false
        } else {
            self.farben.push(farbe);
            self.farben.sort();
            true
        }
    }

    /// Setzt das Intervall aus einer Texteingabe. Fehler als Meldung für Spieler.
    pub fn setze_intervall(&mut self, eingabe: &str) -> Result<u64, String> {
        let wert = parse_dauer(eingabe).map_err(|e| e.to_string())?;
        pruefe_zeiten(wert, self.suchzeit)?;
        self.intervall = wert;
        Ok(wert)
    }

    /// Setzt die Suchzeit aus einer Texteingabe. Fehler als Meldung für Spieler.
    pub fn setze_suchzeit(&mut self, eingabe: &str) -> Result<u64, String> {
        let wert = parse_dauer(eingabe).map_err(|e| e.to_string())?;
        pruefe_zeiten(self.intervall, wert)?;
        self.suchzeit = wert;
        Ok(wert)
    }

    pub fn setze_hoehe(&mut self, hoehe: i32) -> i32 {
        self.hoehe = hoehe.clamp(1, MAX_HOEHE);
        self.hoehe
    }

    /// Korrigiert unsinnige Werte (z. B. von Hand bearbeitete Datei). Gibt Hinweise zurück.
    pub fn bereinigen(&mut self) -> Vec<String> {
        let mut hinweise = Vec::new();
        let standard = FarbrauschEinstellungen::default();
        if pruefe_zeiten(self.intervall, self.suchzeit).is_err() {
            hinweise.push(format!(
                "Intervall {} / Suchzeit {} passen nicht zusammen – Standardwerte {} / {} werden genutzt.",
                formatiere_dauer(self.intervall),
                formatiere_dauer(self.suchzeit),
                formatiere_dauer(standard.intervall),
                formatiere_dauer(standard.suchzeit)
            ));
            self.intervall = standard.intervall;
            self.suchzeit = standard.suchzeit;
        }
        if self.hoehe != self.hoehe.clamp(1, MAX_HOEHE) {
            hinweise.push(format!("Höhe {} ist ungültig, erlaubt sind 1–{MAX_HOEHE}.", self.hoehe));
            self.setze_hoehe(self.hoehe);
        }
        self.farben.sort();
        self.farben.dedup();
        hinweise
    }
}

impl Einstellungen {
    /// Liest die Datei. Bei Fehlern gibt es Standardwerte und eine Meldung.
    pub fn aus_toml(text: &str) -> (Einstellungen, Vec<String>) {
        match toml::from_str::<Einstellungen>(text) {
            Ok(mut e) => {
                let hinweise = e.farbrausch.bereinigen();
                (e, hinweise)
            }
            Err(fehler) => (
                Einstellungen::default(),
                vec![format!("config.toml ist fehlerhaft, Standardwerte werden genutzt: {fehler}")],
            ),
        }
    }

    pub fn als_toml(&self) -> String {
        let inhalt = toml::to_string_pretty(self).unwrap_or_default();
        format!(
            "# BameMiniGames – Einstellungen\n\
             # Zeiten im Format 30s, 3m, 1h oder 1m30s. Farben: weiss, orange, magenta, hellblau,\n\
             # gelb, hellgruen, rosa, grau, hellgrau, tuerkis, violett, blau, braun, gruen, rot, schwarz\n\n{inhalt}"
        )
    }
}

/// Serde-Hilfe: Sekunden als `1m30s` speichern und lesen.
mod dauer_text {
    use super::{formatiere_dauer, parse_dauer};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(sekunden: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&formatiere_dauer(*sekunden))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        let text = String::deserialize(d)?;
        parse_dauer(&text).map_err(|e| D::Error::custom(format!("„{text}“: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standardwerte_hin_und_zurueck() {
        let e = Einstellungen::default();
        let text = e.als_toml();
        assert!(text.contains("intervall = \"30s\""), "{text}");
        let (gelesen, hinweise) = Einstellungen::aus_toml(&text);
        assert!(hinweise.is_empty(), "{hinweise:?}");
        assert_eq!(gelesen, e);
    }

    #[test]
    fn mit_spielfeld() {
        let mut e = Einstellungen::default();
        e.farbrausch.spielfeld = Some(Spielfeld::um_position("minecraft:overworld", 3.0, 70.0, -9.0));
        e.farbrausch.farbe_umschalten(Farbe::Rot);
        e.farbrausch.setze_intervall("1m30s").unwrap();
        let (gelesen, _) = Einstellungen::aus_toml(&e.als_toml());
        assert_eq!(gelesen, e);
    }

    #[test]
    fn leere_oder_kaputte_datei() {
        let (e, hinweise) = Einstellungen::aus_toml("");
        assert_eq!(e, Einstellungen::default());
        assert!(hinweise.is_empty());

        let (e, hinweise) = Einstellungen::aus_toml("[farbrausch]\nintervall = \"abc\"\n");
        assert_eq!(e, Einstellungen::default());
        assert_eq!(hinweise.len(), 1);
    }

    #[test]
    fn unpassende_zeiten_werden_korrigiert() {
        let (e, hinweise) = Einstellungen::aus_toml("[farbrausch]\nintervall = \"5s\"\nsuchzeit = \"10s\"\nhoehe = 50\n");
        assert_eq!(e.farbrausch.intervall, 30);
        assert_eq!(e.farbrausch.suchzeit, 10);
        assert_eq!(e.farbrausch.hoehe, MAX_HOEHE);
        assert_eq!(hinweise.len(), 2);
    }

    #[test]
    fn zeiten_setzen_mit_grenzen() {
        let mut f = FarbrauschEinstellungen::default(); // 30s / 10s
        assert!(f.setze_intervall("10s").is_err());
        assert!(f.setze_intervall("abc").is_err());
        assert_eq!(f.setze_intervall("11s"), Ok(11));
        assert!(f.setze_suchzeit("11s").is_err());
        assert_eq!(f.setze_suchzeit("1s"), Ok(1));
        assert!(f.setze_suchzeit("0s").is_err());
    }

    #[test]
    fn farben_umschalten() {
        let mut f = FarbrauschEinstellungen::default();
        assert!(!f.farbe_umschalten(Farbe::Gelb));
        assert!(!f.farbe_erlaubt(Farbe::Gelb));
        assert!(f.farbe_umschalten(Farbe::Gelb));
        assert_eq!(f.farben, Farbe::ALLE.to_vec());
    }
}
