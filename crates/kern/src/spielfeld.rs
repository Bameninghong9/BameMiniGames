//! Der Bereich um einen Spieler: die 2×2 Chunks (32×32 Blöcke), in denen er steht.
//!
//! Farbrausch gilt für alle auf dem Server. Ist die Suchzeit um, verschwindet in diesen Chunks
//! alles, was nicht zur Farbe passt: von ganz oben bis [`TIEFE`] Blöcke unter den Füßen.

/// So viele Blöcke unter den Füßen wird noch geleert (darunter bleibt die Welt stehen).
pub const TIEFE: i32 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bereich {
    /// Chunk-Koordinaten der linken oberen Ecke (2×2 Chunks ab hier).
    pub chunk_x: i32,
    pub chunk_z: i32,
    /// Unterste Schicht, die noch geleert wird.
    pub y_unten: i32,
}

impl Bereich {
    /// Die 2×2 Chunks, deren Mitte der Position am nächsten liegt. Der Spieler steht also immer darin.
    pub fn um_position(x: f64, y: f64, z: f64) -> Self {
        Bereich {
            chunk_x: chunk_start(x.floor() as i32),
            chunk_z: chunk_start(z.floor() as i32),
            y_unten: y.floor() as i32 - TIEFE,
        }
    }

    /// Die vier Chunks des Bereichs.
    pub fn chunks(&self) -> [(i32, i32); 4] {
        let (x, z) = (self.chunk_x, self.chunk_z);
        [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
    }
}

/// Erster der 2 Chunks, deren gemeinsame Grenze der Block-Koordinate am nächsten liegt.
fn chunk_start(block: i32) -> i32 {
    (block + 8).div_euclid(16) - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spieler_steht_immer_im_bereich() {
        for x in -40..40 {
            let b = Bereich::um_position(f64::from(x) + 0.5, 70.0, -f64::from(x) - 0.3);
            let start = b.chunk_x * 16;
            assert!(start <= x && x < start + 32, "x={x}");
            assert_eq!(b.y_unten, 70 - TIEFE);
        }
    }

    #[test]
    fn vier_chunks() {
        let b = Bereich::um_position(0.5, 64.0, 0.5);
        assert_eq!(b.chunks(), [(-1, -1), (0, -1), (-1, 0), (0, 0)]);
    }
}
