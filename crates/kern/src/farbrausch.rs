//! Spielzustand von „Farbrausch“ als reine Zustandsmaschine.
//!
//! Das Plugin ruft einmal pro Sekunde [`Farbrausch::sekunde`] auf und setzt die
//! zurückgegebenen [`Ereignis`]se in Titel, Töne und Blockänderungen um.
//!
//! Ablauf einer Runde (Länge = Intervall):
//! ```text
//! Pause ──▶ Farbe gerollt ──(Suchzeit)──▶ Blöcke weg ──(3 s)──▶ Blöcke zurück ──▶ Pause …
//! ```
//! Ist das Intervall kürzer als Suchzeit + 3 s, dauert die Pause mindestens 1 s.

use std::collections::BTreeSet;

use crate::farben::Farbe;
use crate::zufall::Zufall;

/// Wie lange die Blöcke verschwunden bleiben (Sekunden).
pub const WEG_SEKUNDEN: u64 = 3;

/// Vorlauf nach dem Start bis zur ersten Farbe (Sekunden).
pub const VORLAUF_SEKUNDEN: u64 = 5;

/// Ab dieser Restzeit gibt es beim Countdown einen Ton.
pub const TON_AB: u64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Warten auf die nächste Farbe.
    Pause { rest: u64 },
    /// Farbe ist bekannt, Spieler suchen.
    Suchen { farbe: Farbe, rest: u64 },
    /// Falsche Blöcke sind weg.
    Weg { farbe: Farbe, rest: u64 },
}

/// Was das Plugin jetzt tun soll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ereignis {
    /// Neue Farbe: großer Titel für alle im Spielfeld.
    FarbeGerollt { farbe: Farbe, suchzeit: u64 },
    /// Restzeit anzeigen (Actionbar), `ton` = letzte Sekunden mit Ton.
    Countdown { farbe: Farbe, rest: u64, ton: bool },
    /// Alle Blöcke entfernen, die nicht zu `farbe` passen.
    BloeckeEntfernen { farbe: Farbe },
    /// Entfernte Blöcke genau wiederherstellen.
    BloeckeWiederherstellen,
    /// Die Farbliste ist leer – das Spiel kann keine Farbe rollen.
    KeineFarbeErlaubt,
}

/// Ergebnis, wenn sich die Teilnehmerliste ändert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ergebnis {
    /// Spiel läuft weiter.
    Weiter,
    /// Nur noch einer übrig – gewonnen.
    Sieger(String),
    /// Niemand mehr übrig.
    KeinerMehr,
    /// Der Spieler war gar nicht dabei.
    NichtDabei,
}

#[derive(Debug, Clone)]
pub struct Farbrausch {
    phase: Phase,
    letzte_farbe: Option<Farbe>,
    teilnehmer: BTreeSet<String>,
    /// Höchste Teilnehmerzahl – nur wer gegen andere gespielt hat, kann „gewinnen“.
    max_teilnehmer: usize,
}

impl Farbrausch {
    pub fn neu<I: IntoIterator<Item = String>>(teilnehmer: I) -> Self {
        let teilnehmer: BTreeSet<String> = teilnehmer.into_iter().collect();
        Farbrausch {
            phase: Phase::Pause {
                rest: VORLAUF_SEKUNDEN,
            },
            letzte_farbe: None,
            max_teilnehmer: teilnehmer.len(),
            teilnehmer,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn teilnehmer(&self) -> impl Iterator<Item = &String> {
        self.teilnehmer.iter()
    }

    pub fn ist_dabei(&self, name: &str) -> bool {
        self.teilnehmer.contains(name)
    }

    /// Sind gerade Blöcke entfernt?
    pub fn bloecke_weg(&self) -> bool {
        matches!(self.phase, Phase::Weg { .. })
    }

    /// Eine Sekunde weiterzählen.
    pub fn sekunde(
        &mut self,
        intervall: u64,
        suchzeit: u64,
        erlaubte_farben: &[Farbe],
        zufall: &mut Zufall,
    ) -> Vec<Ereignis> {
        let suchzeit = suchzeit.max(1);
        let mut ereignisse = Vec::new();
        match self.phase {
            Phase::Pause { rest } if rest > 1 => {
                self.phase = Phase::Pause { rest: rest - 1 };
            }
            Phase::Pause { .. } => {
                match waehle_farbe(erlaubte_farben, self.letzte_farbe, zufall) {
                    Some(farbe) => {
                        self.letzte_farbe = Some(farbe);
                        self.phase = Phase::Suchen {
                            farbe,
                            rest: suchzeit,
                        };
                        ereignisse.push(Ereignis::FarbeGerollt { farbe, suchzeit });
                        ereignisse.push(Ereignis::Countdown {
                            farbe,
                            rest: suchzeit,
                            ton: suchzeit <= TON_AB,
                        });
                    }
                    None => {
                        // Nochmal in 1 s versuchen, vielleicht schaltet ein Admin Farben frei
                        self.phase = Phase::Pause { rest: 1 };
                        ereignisse.push(Ereignis::KeineFarbeErlaubt);
                    }
                }
            }
            Phase::Suchen { farbe, rest } if rest > 1 => {
                let rest = rest - 1;
                self.phase = Phase::Suchen { farbe, rest };
                ereignisse.push(Ereignis::Countdown {
                    farbe,
                    rest,
                    ton: rest <= TON_AB,
                });
            }
            Phase::Suchen { farbe, .. } => {
                self.phase = Phase::Weg {
                    farbe,
                    rest: WEG_SEKUNDEN,
                };
                ereignisse.push(Ereignis::BloeckeEntfernen { farbe });
            }
            Phase::Weg { farbe, rest } if rest > 1 => {
                self.phase = Phase::Weg {
                    farbe,
                    rest: rest - 1,
                };
            }
            Phase::Weg { .. } => {
                let pause = intervall
                    .saturating_sub(suchzeit)
                    .saturating_sub(WEG_SEKUNDEN)
                    .max(1);
                self.phase = Phase::Pause { rest: pause };
                ereignisse.push(Ereignis::BloeckeWiederherstellen);
            }
        }
        ereignisse
    }

    /// Spieler macht (neu) mit.
    pub fn beitreten(&mut self, name: &str) -> bool {
        let neu = self.teilnehmer.insert(name.to_string());
        self.max_teilnehmer = self.max_teilnehmer.max(self.teilnehmer.len());
        neu
    }

    /// Spieler ist raus (gefallen, verlassen, Server verlassen).
    pub fn ausscheiden(&mut self, name: &str) -> Ergebnis {
        if !self.teilnehmer.remove(name) {
            return Ergebnis::NichtDabei;
        }
        match self.teilnehmer.len() {
            0 => Ergebnis::KeinerMehr,
            1 if self.max_teilnehmer >= 2 => self
                .teilnehmer
                .iter()
                .next()
                .cloned()
                .map_or(Ergebnis::KeinerMehr, Ergebnis::Sieger),
            _ => Ergebnis::Weiter,
        }
    }
}

/// Zufällige erlaubte Farbe, nie zweimal hintereinander dieselbe (sofern es eine andere gibt).
pub fn waehle_farbe(erlaubt: &[Farbe], letzte: Option<Farbe>, zufall: &mut Zufall) -> Option<Farbe> {
    let mut kandidaten: Vec<Farbe> = erlaubt.to_vec();
    kandidaten.sort();
    kandidaten.dedup();
    if kandidaten.len() > 1
        && let Some(letzte) = letzte
    {
        kandidaten.retain(|f| *f != letzte);
    }
    if kandidaten.is_empty() {
        return None;
    }
    Some(kandidaten[zufall.bis(kandidaten.len())])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spiel(namen: &[&str]) -> Farbrausch {
        Farbrausch::neu(namen.iter().map(|n| n.to_string()))
    }

    /// Lässt das Spiel `n` Sekunden laufen und sammelt alle Ereignisse.
    fn laufen(s: &mut Farbrausch, n: u64, intervall: u64, suchzeit: u64, z: &mut Zufall) -> Vec<(u64, Ereignis)> {
        let mut alle = Vec::new();
        for t in 1..=n {
            for e in s.sekunde(intervall, suchzeit, &Farbe::ALLE, z) {
                alle.push((t, e));
            }
        }
        alle
    }

    #[test]
    fn ablauf_einer_runde() {
        let mut z = Zufall::neu(1);
        let mut s = spiel(&["a", "b"]);
        let e = laufen(&mut s, 30, 20, 5, &mut z);

        let gerollt: Vec<u64> = e.iter().filter(|(_, e)| matches!(e, Ereignis::FarbeGerollt { .. })).map(|(t, _)| *t).collect();
        let weg: Vec<u64> = e.iter().filter(|(_, e)| matches!(e, Ereignis::BloeckeEntfernen { .. })).map(|(t, _)| *t).collect();
        let zurueck: Vec<u64> = e.iter().filter(|(_, e)| matches!(e, Ereignis::BloeckeWiederherstellen)).map(|(t, _)| *t).collect();

        // Erste Farbe nach dem Vorlauf, dann alle 20 s
        assert_eq!(gerollt, vec![VORLAUF_SEKUNDEN, VORLAUF_SEKUNDEN + 20]);
        // Nach der Suchzeit verschwinden die Blöcke …
        assert_eq!(weg, vec![VORLAUF_SEKUNDEN + 5, VORLAUF_SEKUNDEN + 25]);
        // … und sind nach 3 s wieder da
        assert_eq!(zurueck, vec![VORLAUF_SEKUNDEN + 5 + WEG_SEKUNDEN]);
    }

    #[test]
    fn countdown_mit_ton_am_ende() {
        let mut z = Zufall::neu(2);
        let mut s = spiel(&["a"]);
        let e = laufen(&mut s, VORLAUF_SEKUNDEN + 5, 60, 5, &mut z);
        let countdown: Vec<(u64, bool)> = e
            .iter()
            .filter_map(|(_, e)| match e {
                Ereignis::Countdown { rest, ton, .. } => Some((*rest, *ton)),
                _ => None,
            })
            .collect();
        assert_eq!(countdown, vec![(5, false), (4, false), (3, true), (2, true), (1, true)]);
    }

    #[test]
    fn nie_zweimal_dieselbe_farbe() {
        let mut z = Zufall::neu(42);
        let mut s = spiel(&["a"]);
        let e = laufen(&mut s, 2000, 5, 1, &mut z);
        let farben: Vec<Farbe> = e
            .iter()
            .filter_map(|(_, e)| match e {
                Ereignis::FarbeGerollt { farbe, .. } => Some(*farbe),
                _ => None,
            })
            .collect();
        assert!(farben.len() > 100);
        for paar in farben.windows(2) {
            assert_ne!(paar[0], paar[1]);
        }
    }

    #[test]
    fn nur_erlaubte_farben() {
        let mut z = Zufall::neu(7);
        let erlaubt = [Farbe::Rot, Farbe::Blau];
        let mut letzte = None;
        for _ in 0..100 {
            let f = waehle_farbe(&erlaubt, letzte, &mut z).unwrap();
            assert!(erlaubt.contains(&f));
            assert_ne!(Some(f), letzte);
            letzte = Some(f);
        }
        // Nur eine Farbe erlaubt: dann eben dieselbe
        assert_eq!(waehle_farbe(&[Farbe::Rot], Some(Farbe::Rot), &mut z), Some(Farbe::Rot));
        assert_eq!(waehle_farbe(&[], None, &mut z), None);
    }

    #[test]
    fn ohne_farben_wird_gemeldet() {
        let mut z = Zufall::neu(3);
        let mut s = spiel(&["a"]);
        let mut gemeldet = false;
        for _ in 0..VORLAUF_SEKUNDEN + 2 {
            gemeldet |= s.sekunde(30, 5, &[], &mut z).contains(&Ereignis::KeineFarbeErlaubt);
        }
        assert!(gemeldet);
        assert!(matches!(s.phase(), Phase::Pause { .. }));
    }

    #[test]
    fn kurzes_intervall_hat_trotzdem_pause() {
        let mut z = Zufall::neu(4);
        let mut s = spiel(&["a"]);
        // Intervall 6 s, Suchzeit 5 s: Runde dauert 5 + 3 + 1 = 9 s
        let e = laufen(&mut s, VORLAUF_SEKUNDEN + 9, 6, 5, &mut z);
        let gerollt = e.iter().filter(|(_, e)| matches!(e, Ereignis::FarbeGerollt { .. })).count();
        assert_eq!(gerollt, 2);
    }

    #[test]
    fn sieger_und_ausscheiden() {
        let mut s = spiel(&["a", "b", "c"]);
        assert_eq!(s.ausscheiden("x"), Ergebnis::NichtDabei);
        assert_eq!(s.ausscheiden("a"), Ergebnis::Weiter);
        assert_eq!(s.ausscheiden("b"), Ergebnis::Sieger("c".into()));
    }

    #[test]
    fn alleine_gibt_es_keinen_sieger() {
        let mut s = spiel(&["a"]);
        assert_eq!(s.ausscheiden("a"), Ergebnis::KeinerMehr);

        // Wer später dazukommt, zählt mit
        let mut s = spiel(&["a"]);
        assert!(s.beitreten("b"));
        assert!(!s.beitreten("b"));
        assert_eq!(s.ausscheiden("b"), Ergebnis::Sieger("a".into()));
    }
}
