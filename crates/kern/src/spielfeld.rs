//! Das Spielfeld: 2×2 Chunks (32×32 Blöcke), ausgerichtet an Chunk-Grenzen.

use serde::{Deserialize, Serialize};

/// Kantenlänge des Spielfelds in Blöcken (2 Chunks).
pub const BREITE: i32 = 32;

/// Größte einstellbare Höhe (Schichten).
pub const MAX_HOEHE: i32 = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spielfeld {
    /// Name der Welt (Dimension), z. B. `minecraft:overworld`.
    pub welt: String,
    /// Kleinste X-Koordinate (Chunk-Grenze).
    pub x_min: i32,
    /// Kleinste Z-Koordinate (Chunk-Grenze).
    pub z_min: i32,
    /// Y der Spielfeld-Ebene (oberste Schicht, auf der man steht).
    pub y_ebene: i32,
    /// Hierhin kommen Spieler beim Beitreten und wenn sie raus sind.
    pub spawn: [f64; 3],
}

impl Spielfeld {
    /// Spielfeld um eine Spielerposition legen. Ebene = Block unter den Füßen.
    ///
    /// Gewählt werden die 2×2 Chunks, deren Mitte der Position am nächsten liegt,
    /// der Spieler steht also immer innerhalb des Felds.
    pub fn um_position(welt: &str, x: f64, y: f64, z: f64) -> Self {
        let block_x = x.floor() as i32;
        let block_z = z.floor() as i32;
        let x_min = Self::chunk_start(block_x);
        let z_min = Self::chunk_start(block_z);
        let y_ebene = y.floor() as i32 - 1;
        Spielfeld {
            welt: welt.to_string(),
            x_min,
            z_min,
            y_ebene,
            spawn: [
                f64::from(x_min) + f64::from(BREITE) / 2.0,
                f64::from(y_ebene + 1),
                f64::from(z_min) + f64::from(BREITE) / 2.0,
            ],
        }
    }

    /// Start der 2 Chunks, deren gemeinsame Grenze der Koordinate am nächsten liegt.
    fn chunk_start(block: i32) -> i32 {
        // Nächste Chunk-Grenze (Vielfaches von 16), dann 1 Chunk zurück
        let grenze = (block + 8).div_euclid(16) * 16;
        grenze - 16
    }

    pub fn x_max(&self) -> i32 {
        self.x_min + BREITE - 1
    }

    pub fn z_max(&self) -> i32 {
        self.z_min + BREITE - 1
    }

    /// Unterste Schicht bei `hoehe` Schichten.
    pub fn y_unten(&self, hoehe: i32) -> i32 {
        self.y_ebene - hoehe.clamp(1, MAX_HOEHE) + 1
    }

    /// Alle Blockpositionen des Spielfelds (oberste Schicht zuerst).
    pub fn bloecke(&self, hoehe: i32) -> impl Iterator<Item = (i32, i32, i32)> + '_ {
        let y_unten = self.y_unten(hoehe);
        (y_unten..=self.y_ebene).rev().flat_map(move |y| {
            (self.x_min..=self.x_max())
                .flat_map(move |x| (self.z_min..=self.z_max()).map(move |z| (x, y, z)))
        })
    }

    /// Liegt die Position (x/z) über dem Spielfeld?
    pub fn enthaelt_xz(&self, x: f64, z: f64) -> bool {
        let bx = x.floor() as i32;
        let bz = z.floor() as i32;
        (self.x_min..=self.x_max()).contains(&bx) && (self.z_min..=self.z_max()).contains(&bz)
    }

    /// Steht jemand „im Spielfeld“ (für Titel und Start)? Etwas Luft nach oben und unten.
    pub fn im_bereich(&self, welt: &str, x: f64, y: f64, z: f64, hoehe: i32) -> bool {
        welt == self.welt
            && self.enthaelt_xz(x, z)
            && y >= f64::from(self.y_unten(hoehe) - 2)
            && y <= f64::from(self.y_ebene + 20)
    }

    /// Ist ein Spieler mit dieser Fußhöhe unter die Spielfeld-Ebene gefallen?
    pub fn ist_herausgefallen(&self, welt: &str, y: f64, hoehe: i32) -> bool {
        welt != self.welt || y < f64::from(self.y_unten(hoehe))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spieler_steht_immer_im_feld() {
        for x in -40..40 {
            let x = f64::from(x) + 0.5;
            let feld = Spielfeld::um_position("w", x, 65.0, -x);
            assert!(feld.enthaelt_xz(x, -x), "x={x} feld={feld:?}");
            assert_eq!(feld.x_min.rem_euclid(16), 0);
            assert_eq!(feld.z_min.rem_euclid(16), 0);
        }
    }

    #[test]
    fn feld_ist_zentriert_und_32_breit() {
        let feld = Spielfeld::um_position("w", 5.5, 65.0, 12.2);
        assert_eq!((feld.x_min, feld.x_max()), (-16, 15));
        assert_eq!((feld.z_min, feld.z_max()), (0, 31));
        assert_eq!(feld.y_ebene, 64);
        assert_eq!(feld.spawn, [0.0, 65.0, 16.0]);
    }

    #[test]
    fn blockanzahl_und_schichten() {
        let feld = Spielfeld::um_position("w", 0.0, 65.0, 0.0);
        assert_eq!(feld.bloecke(1).count(), 32 * 32);
        assert_eq!(feld.bloecke(3).count(), 3 * 32 * 32);
        assert!(feld.bloecke(3).all(|(_, y, _)| (62..=64).contains(&y)));
        // Erste Position ist die oberste Schicht
        assert_eq!(feld.bloecke(3).next().map(|p| p.1), Some(64));
        // Unsinnige Höhen werden begrenzt
        assert_eq!(feld.bloecke(0).count(), 32 * 32);
        assert_eq!(feld.y_unten(99), 64 - MAX_HOEHE + 1);
    }

    #[test]
    fn herausfallen() {
        let feld = Spielfeld::um_position("w", 0.0, 65.0, 0.0);
        assert!(!feld.ist_herausgefallen("w", 65.0, 1));
        assert!(!feld.ist_herausgefallen("w", 64.2, 1)); // steckt gerade im Loch
        assert!(feld.ist_herausgefallen("w", 63.9, 1));
        assert!(!feld.ist_herausgefallen("w", 63.0, 2));
        assert!(feld.ist_herausgefallen("anders", 65.0, 1));
    }

    #[test]
    fn bereich() {
        let feld = Spielfeld::um_position("w", 0.0, 65.0, 0.0);
        assert!(feld.im_bereich("w", 1.0, 65.0, 1.0, 1));
        assert!(!feld.im_bereich("w", 100.0, 65.0, 1.0, 1));
        assert!(!feld.im_bereich("w", 1.0, 200.0, 1.0, 1));
        assert!(!feld.im_bereich("x", 1.0, 65.0, 1.0, 1));
    }
}
