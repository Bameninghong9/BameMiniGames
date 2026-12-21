//! Kleiner Zufallsgenerator (xorshift64*). Reicht für Farbwahl, braucht keine Abhängigkeit
//! und ist in Tests mit festem Startwert reproduzierbar.

#[derive(Debug, Clone)]
pub struct Zufall {
    zustand: u64,
}

impl Zufall {
    /// Neuer Generator. Startwert 0 wird ersetzt, weil xorshift damit hängen bliebe.
    pub fn neu(startwert: u64) -> Self {
        Zufall {
            zustand: if startwert == 0 { 0x9E37_79B9_7F4A_7C15 } else { startwert },
        }
    }

    pub fn naechste(&mut self) -> u64 {
        let mut x = self.zustand;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.zustand = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Zahl in `0..grenze` (für `grenze == 0` immer 0).
    pub fn bis(&mut self, grenze: usize) -> usize {
        if grenze == 0 {
            return 0;
        }
        (self.naechste() % grenze as u64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verteilung_trifft_alle_werte() {
        let mut z = Zufall::neu(0);
        let mut gesehen = [0u32; 16];
        for _ in 0..16_000 {
            gesehen[z.bis(16)] += 1;
        }
        assert!(gesehen.iter().all(|&n| n > 700), "{gesehen:?}");
        assert_eq!(z.bis(0), 0);
    }

    #[test]
    fn reproduzierbar() {
        let a: Vec<u64> = { let mut z = Zufall::neu(5); (0..5).map(|_| z.naechste()).collect() };
        let b: Vec<u64> = { let mut z = Zufall::neu(5); (0..5).map(|_| z.naechste()).collect() };
        assert_eq!(a, b);
    }
}
