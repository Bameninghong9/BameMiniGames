//! Die 16 Minecraft-Farben mit deutschem Namen, Textfarbe und Item-IDs.
//!
//! Welche Blöcke zu einer Farbe zählen, steht in [`crate::farbtabelle`].

use serde::{Deserialize, Serialize};

/// Eine der 16 Minecraft-Farbstoff-Farben.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Farbe {
    Weiss,
    Orange,
    Magenta,
    Hellblau,
    Gelb,
    Hellgruen,
    Rosa,
    Grau,
    Hellgrau,
    Tuerkis,
    Violett,
    Blau,
    Braun,
    Gruen,
    Rot,
    Schwarz,
}

impl Farbe {
    /// Alle Farben in der Minecraft-Reihenfolge.
    pub const ALLE: [Farbe; 16] = [
        Farbe::Weiss,
        Farbe::Orange,
        Farbe::Magenta,
        Farbe::Hellblau,
        Farbe::Gelb,
        Farbe::Hellgruen,
        Farbe::Rosa,
        Farbe::Grau,
        Farbe::Hellgrau,
        Farbe::Tuerkis,
        Farbe::Violett,
        Farbe::Blau,
        Farbe::Braun,
        Farbe::Gruen,
        Farbe::Rot,
        Farbe::Schwarz,
    ];

    /// Position in [`Farbe::ALLE`] (0–15).
    pub fn index(self) -> usize {
        Farbe::ALLE.iter().position(|f| *f == self).unwrap_or(0)
    }

    /// Deutscher Anzeigename, z. B. „Hellblau“.
    pub fn name(self) -> &'static str {
        match self {
            Farbe::Weiss => "Weiß",
            Farbe::Orange => "Orange",
            Farbe::Magenta => "Magenta",
            Farbe::Hellblau => "Hellblau",
            Farbe::Gelb => "Gelb",
            Farbe::Hellgruen => "Hellgrün",
            Farbe::Rosa => "Rosa",
            Farbe::Grau => "Grau",
            Farbe::Hellgrau => "Hellgrau",
            Farbe::Tuerkis => "Türkis",
            Farbe::Violett => "Violett",
            Farbe::Blau => "Blau",
            Farbe::Braun => "Braun",
            Farbe::Gruen => "Grün",
            Farbe::Rot => "Rot",
            Farbe::Schwarz => "Schwarz",
        }
    }

    /// Name für den großen Titel, z. B. „GRÜN“.
    pub fn titel(self) -> String {
        self.name().to_uppercase()
    }

    /// Minecraft-Präfix der gefärbten Blöcke, z. B. `light_blue` in `light_blue_wool`.
    pub fn minecraft_id(self) -> &'static str {
        match self {
            Farbe::Weiss => "white",
            Farbe::Orange => "orange",
            Farbe::Magenta => "magenta",
            Farbe::Hellblau => "light_blue",
            Farbe::Gelb => "yellow",
            Farbe::Hellgruen => "lime",
            Farbe::Rosa => "pink",
            Farbe::Grau => "gray",
            Farbe::Hellgrau => "light_gray",
            Farbe::Tuerkis => "cyan",
            Farbe::Violett => "purple",
            Farbe::Blau => "blue",
            Farbe::Braun => "brown",
            Farbe::Gruen => "green",
            Farbe::Rot => "red",
            Farbe::Schwarz => "black",
        }
    }

    /// Textfarbe (RGB) für Titel und Menü – die Farbstoff-Farben aus Minecraft.
    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Farbe::Weiss => (0xF9, 0xFF, 0xFE),
            Farbe::Orange => (0xF9, 0x80, 0x1D),
            Farbe::Magenta => (0xC7, 0x4E, 0xBD),
            Farbe::Hellblau => (0x3A, 0xB3, 0xDA),
            Farbe::Gelb => (0xFE, 0xD8, 0x3D),
            Farbe::Hellgruen => (0x80, 0xC7, 0x1F),
            Farbe::Rosa => (0xF3, 0x8B, 0xAA),
            Farbe::Grau => (0x74, 0x7C, 0x80),
            Farbe::Hellgrau => (0x9D, 0x9D, 0x97),
            Farbe::Tuerkis => (0x16, 0x9C, 0x9C),
            Farbe::Violett => (0x89, 0x32, 0xB8),
            Farbe::Blau => (0x3C, 0x44, 0xAA),
            Farbe::Braun => (0x83, 0x54, 0x32),
            Farbe::Gruen => (0x5E, 0x7C, 0x16),
            Farbe::Rot => (0xB0, 0x2E, 0x26),
            // Echtes Schwarz wäre im Titel kaum lesbar, daher ein dunkles Grau
            Farbe::Schwarz => (0x3A, 0x3A, 0x40),
        }
    }

    /// Wolle in dieser Farbe – Symbol im Admin-Menü.
    pub fn wolle(self) -> String {
        format!("minecraft:{}_wool", self.minecraft_id())
    }

    /// Liest eine Farbe aus deutschem Namen oder Minecraft-ID (für Befehle/Konfiguration).
    pub fn aus_text(text: &str) -> Option<Farbe> {
        let t = text.trim().to_lowercase();
        Farbe::ALLE.into_iter().find(|f| {
            f.name().to_lowercase() == t
                || f.minecraft_id() == t
                || format!("{f:?}").to_lowercase() == t
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_passt_zu_alle() {
        for (i, f) in Farbe::ALLE.iter().enumerate() {
            assert_eq!(f.index(), i);
        }
    }

    #[test]
    fn namen_und_ids_sind_eindeutig() {
        let mut namen: Vec<_> = Farbe::ALLE.iter().map(|f| f.name()).collect();
        let mut ids: Vec<_> = Farbe::ALLE.iter().map(|f| f.minecraft_id()).collect();
        namen.sort();
        namen.dedup();
        ids.sort();
        ids.dedup();
        assert_eq!(namen.len(), 16);
        assert_eq!(ids.len(), 16);
    }

    #[test]
    fn titel_in_grossbuchstaben() {
        assert_eq!(Farbe::Gruen.titel(), "GRÜN");
        assert_eq!(Farbe::Weiss.titel(), "WEISS");
    }

    #[test]
    fn farbe_aus_text() {
        assert_eq!(Farbe::aus_text("Grün"), Some(Farbe::Gruen));
        assert_eq!(Farbe::aus_text("light_blue"), Some(Farbe::Hellblau));
        assert_eq!(Farbe::aus_text("tuerkis"), Some(Farbe::Tuerkis));
        assert_eq!(Farbe::aus_text("lila"), None);
    }
}
