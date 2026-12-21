//! Der Bereich um einen Spieler: 2×2 Chunks (32×32 Blöcke), ausgerichtet an Chunk-Grenzen.
//!
//! Farbrausch gilt für alle auf dem Server. Am Ende jeder Suchzeit verschwinden um jeden Spieler
//! herum alle Blöcke, die nicht zur Farbe passen – in den Schichten direkt unter seinen Füßen.

/// Kantenlänge des Bereichs in Blöcken (2 Chunks).
pub const BREITE: i32 = 32;

/// So viele Schichten unter den Füßen werden geprüft.
pub const SCHICHTEN: i32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bereich {
    pub x_min: i32,
    pub z_min: i32,
    /// Oberste Schicht (Block direkt unter den Füßen).
    pub y_oben: i32,
}

impl Bereich {
    /// Die 2×2 Chunks, deren Mitte der Position am nächsten liegt. Der Spieler steht also immer darin.
    pub fn um_position(x: f64, y: f64, z: f64) -> Self {
        Bereich {
            x_min: chunk_start(x.floor() as i32),
            z_min: chunk_start(z.floor() as i32),
            y_oben: y.floor() as i32 - 1,
        }
    }

    /// Alle Blockpositionen, von oben nach unten.
    pub fn bloecke(&self) -> impl Iterator<Item = (i32, i32, i32)> + '_ {
        (0..SCHICHTEN).flat_map(move |dy| {
            (0..BREITE).flat_map(move |dx| (0..BREITE).map(move |dz| (self.x_min + dx, self.y_oben - dy, self.z_min + dz)))
        })
    }
}

/// Start der 2 Chunks, deren gemeinsame Grenze der Koordinate am nächsten liegt.
fn chunk_start(block: i32) -> i32 {
    (block + 8).div_euclid(16) * 16 - 16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spieler_steht_immer_im_bereich() {
        for x in -40..40 {
            let b = Bereich::um_position(f64::from(x) + 0.5, 70.0, -f64::from(x) - 0.3);
            assert!(b.x_min <= x && x < b.x_min + BREITE, "x={x}");
            assert_eq!(b.x_min.rem_euclid(16), 0);
            assert_eq!(b.y_oben, 69);
        }
    }

    #[test]
    fn blockanzahl() {
        let b = Bereich::um_position(0.5, 64.0, 0.5);
        let alle: Vec<_> = b.bloecke().collect();
        assert_eq!(alle.len(), (BREITE * BREITE * SCHICHTEN) as usize);
        assert_eq!(alle[0].1, 63);
        assert_eq!(alle.last().unwrap().1, 63 - SCHICHTEN + 1);
    }
}
