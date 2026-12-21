//! Zeitformat für Intervall und Suchzeit.
//!
//! Erlaubt sind Angaben wie `30s`, `3m`, `1h` und Kombinationen wie `1m30s` oder `1h 5m`.
//! Jede Einheit darf höchstens einmal vorkommen, und zwar in der Reihenfolge h → m → s.
//! Groß-/Kleinschreibung und Leerzeichen sind egal.

use std::fmt;

/// Obergrenze für jede Zeitangabe (24 Stunden), damit niemand versehentlich „999h“ einstellt.
pub const MAXIMUM_SEKUNDEN: u64 = 24 * 60 * 60;

/// Kleinste erlaubte Suchzeit.
pub const MIN_SUCHZEIT: u64 = 1;

/// Fehler beim Einlesen einer Zeitangabe. `Display` liefert eine Meldung für Spieler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZeitFehler {
    Leer,
    UngueltigesZeichen(char),
    ZahlOhneEinheit,
    EinheitOhneZahl(char),
    EinheitDoppelt(char),
    FalscheReihenfolge,
    ZuGross,
    Null,
}

impl fmt::Display for ZeitFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Leer => write!(f, "Bitte gib eine Zeit ein, z. B. 30s, 3m, 1h oder 1m30s."),
            Self::UngueltigesZeichen(c) => write!(
                f,
                "Das Zeichen „{c}“ ist nicht erlaubt. Erlaubt sind Zahlen mit h, m oder s, z. B. 1m30s."
            ),
            Self::ZahlOhneEinheit => write!(
                f,
                "Hinter der Zahl fehlt die Einheit. Schreibe z. B. 30s statt 30."
            ),
            Self::EinheitOhneZahl(c) => write!(f, "Vor „{c}“ fehlt eine Zahl, z. B. 5{c}."),
            Self::EinheitDoppelt(c) => write!(f, "Die Einheit „{c}“ kommt doppelt vor."),
            Self::FalscheReihenfolge => write!(
                f,
                "Bitte in der Reihenfolge Stunden, Minuten, Sekunden schreiben, z. B. 1h5m30s."
            ),
            Self::ZuGross => write!(f, "Die Zeit darf höchstens 24h betragen."),
            Self::Null => write!(f, "Die Zeit muss größer als 0s sein."),
        }
    }
}

impl std::error::Error for ZeitFehler {}

/// Liest eine Zeitangabe wie `1m30s` und gibt die Dauer in Sekunden zurück.
pub fn parse_dauer(eingabe: &str) -> Result<u64, ZeitFehler> {
    let text: String = eingabe
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if text.is_empty() {
        return Err(ZeitFehler::Leer);
    }

    let mut summe: u64 = 0;
    let mut zahl: Option<u64> = None;
    // Rang der zuletzt gelesenen Einheit: h = 0, m = 1, s = 2
    let mut letzter_rang: Option<u8> = None;

    for c in text.chars() {
        if let Some(ziffer) = c.to_digit(10) {
            let neu = zahl
                .unwrap_or(0)
                .checked_mul(10)
                .and_then(|z| z.checked_add(u64::from(ziffer)))
                .ok_or(ZeitFehler::ZuGross)?;
            zahl = Some(neu);
            continue;
        }
        let (rang, faktor) = match c {
            'h' => (0u8, 3600u64),
            'm' => (1, 60),
            's' => (2, 1),
            other => return Err(ZeitFehler::UngueltigesZeichen(other)),
        };
        let wert = zahl.take().ok_or(ZeitFehler::EinheitOhneZahl(c))?;
        match letzter_rang {
            Some(r) if r == rang => return Err(ZeitFehler::EinheitDoppelt(c)),
            Some(r) if r > rang => return Err(ZeitFehler::FalscheReihenfolge),
            _ => {}
        }
        letzter_rang = Some(rang);
        summe = wert
            .checked_mul(faktor)
            .and_then(|w| summe.checked_add(w))
            .ok_or(ZeitFehler::ZuGross)?;
    }

    if zahl.is_some() {
        return Err(ZeitFehler::ZahlOhneEinheit);
    }
    if summe == 0 {
        return Err(ZeitFehler::Null);
    }
    if summe > MAXIMUM_SEKUNDEN {
        return Err(ZeitFehler::ZuGross);
    }
    Ok(summe)
}

/// Schreibt Sekunden im selben Format zurück, z. B. 90 → `1m30s`.
pub fn formatiere_dauer(sekunden: u64) -> String {
    if sekunden == 0 {
        return "0s".to_string();
    }
    let h = sekunden / 3600;
    let m = (sekunden % 3600) / 60;
    let s = sekunden % 60;
    let mut text = String::new();
    if h > 0 {
        text.push_str(&format!("{h}h"));
    }
    if m > 0 {
        text.push_str(&format!("{m}m"));
    }
    if s > 0 {
        text.push_str(&format!("{s}s"));
    }
    text
}

/// Prüft, ob Intervall und Suchzeit zusammenpassen. Gibt eine Meldung für Spieler zurück.
pub fn pruefe_zeiten(intervall: u64, suchzeit: u64) -> Result<(), String> {
    if suchzeit < MIN_SUCHZEIT {
        return Err("Die Suchzeit muss mindestens 1s betragen.".to_string());
    }
    if intervall <= suchzeit {
        return Err(format!(
            "Das Intervall ({}) muss länger als die Suchzeit ({}) sein.",
            formatiere_dauer(intervall),
            formatiere_dauer(suchzeit)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn einfache_einheiten() {
        assert_eq!(parse_dauer("30s"), Ok(30));
        assert_eq!(parse_dauer("3m"), Ok(180));
        assert_eq!(parse_dauer("1h"), Ok(3600));
    }

    #[test]
    fn kombinationen() {
        assert_eq!(parse_dauer("1m30s"), Ok(90));
        assert_eq!(parse_dauer("1h5m"), Ok(3900));
        assert_eq!(parse_dauer("1h 0m 5s"), Ok(3605));
        assert_eq!(parse_dauer(" 2M 10S "), Ok(130));
        assert_eq!(parse_dauer("90s"), Ok(90));
    }

    #[test]
    fn ungueltige_eingaben() {
        assert_eq!(parse_dauer(""), Err(ZeitFehler::Leer));
        assert_eq!(parse_dauer("   "), Err(ZeitFehler::Leer));
        assert_eq!(parse_dauer("30"), Err(ZeitFehler::ZahlOhneEinheit));
        assert_eq!(parse_dauer("1m30"), Err(ZeitFehler::ZahlOhneEinheit));
        assert_eq!(parse_dauer("s"), Err(ZeitFehler::EinheitOhneZahl('s')));
        assert_eq!(parse_dauer("5x"), Err(ZeitFehler::UngueltigesZeichen('x')));
        assert_eq!(parse_dauer("-5s"), Err(ZeitFehler::UngueltigesZeichen('-')));
        assert_eq!(parse_dauer("1.5m"), Err(ZeitFehler::UngueltigesZeichen('.')));
        assert_eq!(parse_dauer("5s5s"), Err(ZeitFehler::EinheitDoppelt('s')));
        assert_eq!(parse_dauer("30s1m"), Err(ZeitFehler::FalscheReihenfolge));
        assert_eq!(parse_dauer("0s"), Err(ZeitFehler::Null));
        assert_eq!(parse_dauer("25h"), Err(ZeitFehler::ZuGross));
        assert_eq!(parse_dauer("99999999999999999999s"), Err(ZeitFehler::ZuGross));
    }

    #[test]
    fn fehlermeldungen_sind_verstaendlich() {
        let meldung = parse_dauer("30").unwrap_err().to_string();
        assert!(meldung.contains("Einheit"), "{meldung}");
    }

    #[test]
    fn formatierung_hin_und_zurueck() {
        for sekunden in [1, 30, 59, 60, 90, 3600, 3661, 86_400] {
            let text = formatiere_dauer(sekunden);
            assert_eq!(parse_dauer(&text), Ok(sekunden), "{text}");
        }
        assert_eq!(formatiere_dauer(90), "1m30s");
        assert_eq!(formatiere_dauer(3605), "1h5s");
    }

    #[test]
    fn zeitgrenzen() {
        assert!(pruefe_zeiten(60, 10).is_ok());
        assert!(pruefe_zeiten(10, 10).is_err());
        assert!(pruefe_zeiten(5, 10).is_err());
        assert!(pruefe_zeiten(10, 0).is_err());
    }
}
