//! Texteingabe per Java-Dialog.
//!
//! **Warum nicht `java-player.show-dialog`?** In Pumpkin 0.3.0+26.4-26.70 wandelt der Host den
//! Plugin-Dialog in `DialogNBT::from_dialog(..)` um, dessen Serialisierung immer mit
//! „Serializing Dialog struct to NBT is not supported“ fehlschlägt – der Client bekommt nichts.
//! Außerdem hat `dialog-input-text` dort kein `key` und Knöpfe sind nur statische
//! `custom`-Aktionen, der eingetippte Wert käme also nie zurück.
//!
//! Stattdessen schickt das Plugin den Dialog als SNBT über den eingebauten Befehl
//! `/dialog show <spieler> <snbt>` (der sendet rohes NBT und funktioniert). Der Knopf nutzt
//! `minecraft:dynamic/custom`, dann schickt der Client die Eingaben als NBT-Compound im
//! `payload` des `dialog-click-action-event` zurück. Diesen Payload liest [`lies_payload`].

use std::collections::BTreeMap;

/// Namensraum der Dialog-Aktionen dieses Plugins.
pub const AKTION_PRAEFIX: &str = "bameminigames:eingabe/";
/// Aktion für „Abbrechen“.
pub const AKTION_ABBRECHEN: &str = "bameminigames:eingabe_abbrechen";
/// Schlüssel des Textfelds.
pub const FELD: &str = "wert";

/// Setzt einen Text als SNBT-String in Anführungszeichen.
pub fn snbt_text(text: &str) -> String {
    let mut aus = String::with_capacity(text.len() + 2);
    aus.push('"');
    for c in text.chars() {
        match c {
            '\\' => aus.push_str("\\\\"),
            '"' => aus.push_str("\\\""),
            '\n' => aus.push_str("\\n"),
            // Grafik- und Abstandszeichen (Private Use Area) sicher als \uXXXX schreiben
            c if ('\u{E000}'..='\u{F8FF}').contains(&c) => aus.push_str(&format!("\\u{:04X}", c as u32)),
            c => aus.push(c),
        }
    }
    aus.push('"');
    aus
}

/// Schrift mit den Dialog-Grafiken (aus dem Texturenpack, siehe `grafik/erzeuge.py`).
pub const SCHRIFT: &str = "bameminigames:dialog";
const TAFEL: char = '\u{E100}';
const KNOPF_OK: char = '\u{E101}';
const KNOPF_ABBRECHEN: char = '\u{E102}';
/// Breite (Vorschub) der Tafel-Grafik: 240 Pixel + 1.
const TAFEL_BREITE: i32 = 241;
/// Vorschub der Knopf-Grafiken: 145 Pixel + 1 – passt genau in einen 150 breiten Knopf, ohne
/// dass Minecraft den Text scrollen lässt.
const KNOPF_BREITE: i32 = 146;

/// Pixelbreite eines Textes in der Standardschrift (inklusive 1 Pixel Abstand je Zeichen).
pub fn textbreite(text: &str, fett: bool) -> i32 {
    text.chars()
        .map(|c| {
            let w = match c {
                ' ' | 'I' | 't' | '[' | ']' | '(' | ')' | '"' | '*' => 4,
                '.' | ',' | ':' | ';' | '!' | 'i' | '|' | '\'' => 2,
                'l' | '`' => 3,
                'k' | 'f' | '<' | '>' | '{' | '}' => 5,
                '@' | '~' => 7,
                _ => 6,
            };
            w + i32::from(fett)
        })
        .sum()
}

/// Leerraum mit beliebiger Breite (auch negativ) aus den Abstandszeichen der Dialog-Schrift.
pub fn abstand(pixel: i32) -> String {
    let basis = if pixel < 0 { 0xF111 } else { 0xF101 };
    let mut rest = pixel.unsigned_abs();
    let mut aus = String::new();
    while rest > 0 {
        let bit = (31 - rest.leading_zeros()).min(7);
        aus.push(char::from_u32(basis + bit).unwrap_or(' '));
        rest -= 1 << bit;
    }
    aus
}

fn teil_schrift(text: &str) -> String {
    format!("{{text:{},font:\"{SCHRIFT}\"}}", snbt_text(text))
}

fn teil_text(text: &str, farbe: &str, fett: bool) -> String {
    let fett = if fett { ",bold:1b" } else { "" };
    format!("{{text:{},color:\"{farbe}\"{fett}}}", snbt_text(text))
}

/// Eine Zeile, die genau `breite` Pixel breit ist und den Text darin mittig zeigt. So sieht sie
/// gleich aus, egal ob Minecraft die Zeile zentriert oder links ausrichtet.
fn mittig(breite: i32, text: &str, farbe: &str, fett: bool) -> Vec<String> {
    let w = textbreite(text, fett);
    let links = ((breite - w) / 2).max(0);
    let rechts = (breite - w - links).max(0);
    vec![teil_schrift(&abstand(links)), teil_text(text, farbe, fett), teil_schrift(&abstand(rechts))]
}

fn zusammen(teile: Vec<String>) -> String {
    format!("{{text:\"\",extra:[{}]}}", teile.join(","))
}

/// Knopf-Beschriftung: farbige Grafik über dem ganzen Knopf, Text mittig darauf.
fn knopf(grafik: char, text: &str) -> String {
    let w = textbreite(text, true);
    // Nach der Grafik steht der Cursor bei KNOPF_BREITE: zurück zur Textmitte, Text, wieder ans Ende
    let zurueck = (KNOPF_BREITE + w) / 2;
    zusammen(vec![
        teil_schrift(&grafik.to_string()),
        teil_schrift(&abstand(-zurueck)),
        teil_text(text, "white", true),
        teil_schrift(&abstand(zurueck - w)),
    ])
}

/// Baut das Eingabefenster: Metalltafel mit Überschrift und zwei Zeilen Text, darunter das
/// Textfeld und die Knöpfe „Speichern“ (grün) und „Abbrechen“ (rot).
///
/// `ziel` landet in der Aktions-ID (`bameminigames:eingabe/<ziel>`) und sagt dem Plugin,
/// welche Einstellung gemeint ist.
pub fn eingabe_dialog_snbt(ueberschrift: &str, zeilen: [&str; 2], startwert: &str, ziel: &str) -> String {
    let b = TAFEL_BREITE;
    let mut teile = vec![teil_schrift(&TAFEL.to_string()), teil_text("\n", "white", false)];
    teile.extend(mittig(b, &ueberschrift.to_uppercase(), "#f3a04a", true));
    teile.push(teil_text("\n\n", "white", false));
    teile.extend(mittig(b, zeilen[0], "#e6e8ec", false));
    teile.push(teil_text("\n", "white", false));
    teile.extend(mittig(b, zeilen[1], "#9aa1ad", false));
    teile.push(teil_text("\n", "white", false));
    teile.push(teil_schrift(&abstand(b)));
    let tafel = zusammen(teile);
    format!(
        "{{type:\"minecraft:confirmation\",title:{titel},\
body:[{{type:\"minecraft:plain_message\",width:{breite},contents:{tafel}}}],\
inputs:[{{type:\"minecraft:text\",key:\"{FELD}\",label:\"\",label_visible:0b,width:200,initial:{startwert},max_length:32}}],\
yes:{{label:{ok},width:150,action:{{type:\"minecraft:dynamic/custom\",id:\"{AKTION_PRAEFIX}{ziel}\"}}}},\
no:{{label:{abbrechen},width:150,action:{{type:\"minecraft:dynamic/custom\",id:\"{AKTION_ABBRECHEN}\"}}}},\
can_close_with_escape:1b,pause:0b,after_action:\"close\"}}",
        titel = snbt_text(ueberschrift),
        breite = b + 10,
        startwert = snbt_text(startwert),
        ok = knopf(KNOPF_OK, "SPEICHERN"),
        abbrechen = knopf(KNOPF_ABBRECHEN, "ABBRECHEN"),
    )
}

/// Ganzer Befehl für die Konsole.
pub fn dialog_befehl(spieler: &str, snbt: &str) -> String {
    format!("dialog show {spieler} {snbt}")
}

/// Liest das NBT, das der Client bei `dynamic/custom` mitschickt, als Schlüssel → Text.
///
/// Akzeptiert sowohl nacktes Netzwerk-NBT (Typ-Byte + Inhalt, ohne Namen) als auch eine
/// davor stehende VarInt-Länge, weil der Client den Payload längenpräfixiert senden kann
/// und Pumpkin den Rest des Pakets unverändert weiterreicht.
pub fn lies_payload(daten: &[u8]) -> Option<BTreeMap<String, String>> {
    if let Some(werte) = lies_wurzel(daten) {
        return Some(werte);
    }
    let (laenge, gelesen) = lies_varint(daten)?;
    let rest = daten.get(gelesen..)?;
    if laenge as usize <= rest.len() {
        return lies_wurzel(&rest[..laenge as usize]);
    }
    None
}

fn lies_varint(daten: &[u8]) -> Option<(u32, usize)> {
    let mut wert: u32 = 0;
    for (i, byte) in daten.iter().take(5).enumerate() {
        wert |= u32::from(byte & 0x7F) << (7 * i);
        if byte & 0x80 == 0 {
            return Some((wert, i + 1));
        }
    }
    None
}

/// Wurzel muss ein Compound sein und die Daten genau ausfüllen.
fn lies_wurzel(daten: &[u8]) -> Option<BTreeMap<String, String>> {
    let mut leser = Leser { daten, pos: 0 };
    if leser.u8()? != 10 {
        return None;
    }
    let mut werte = BTreeMap::new();
    loop {
        let typ = leser.u8()?;
        if typ == 0 {
            break;
        }
        let name = leser.text()?;
        if let Some(wert) = leser.wert(typ, 0)? {
            werte.insert(name, wert);
        }
    }
    (leser.pos == daten.len()).then_some(werte)
}

struct Leser<'a> {
    daten: &'a [u8],
    pos: usize,
}

impl Leser<'_> {
    fn bytes(&mut self, n: usize) -> Option<&[u8]> {
        let ende = self.pos.checked_add(n)?;
        let teil = self.daten.get(self.pos..ende)?;
        self.pos = ende;
        Some(teil)
    }

    fn u8(&mut self) -> Option<u8> {
        self.bytes(1).map(|b| b[0])
    }

    fn i32(&mut self) -> Option<i32> {
        self.bytes(4).map(|b| i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn text(&mut self) -> Option<String> {
        let len = self.bytes(2).map(|b| u16::from_be_bytes([b[0], b[1]]))?;
        let roh = self.bytes(usize::from(len))?;
        // Modified UTF-8 unterscheidet sich nur bei NUL und Emojis – für Eingaben reicht lossy
        Some(String::from_utf8_lossy(roh).into_owned())
    }

    fn laenge(&mut self) -> Option<usize> {
        usize::try_from(self.i32()?).ok()
    }

    /// Liest einen Wert. Einfache Werte kommen als Text zurück, Listen/Compounds werden übersprungen.
    fn wert(&mut self, typ: u8, tiefe: u32) -> Option<Option<String>> {
        if tiefe > 32 {
            return None;
        }
        Some(match typ {
            1 => Some((self.u8()? as i8).to_string()),
            2 => Some(self.bytes(2).map(|b| i16::from_be_bytes([b[0], b[1]]))?.to_string()),
            3 => Some(self.i32()?.to_string()),
            4 => Some(self.bytes(8).map(|b| i64::from_be_bytes(b.try_into().unwrap_or([0; 8])))?.to_string()),
            5 => Some(self.bytes(4).map(|b| f32::from_be_bytes([b[0], b[1], b[2], b[3]]))?.to_string()),
            6 => Some(self.bytes(8).map(|b| f64::from_be_bytes(b.try_into().unwrap_or([0; 8])))?.to_string()),
            8 => Some(self.text()?),
            7 => {
                let n = self.laenge()?;
                self.bytes(n)?;
                None
            }
            11 => {
                let n = self.laenge()?;
                self.bytes(n.checked_mul(4)?)?;
                None
            }
            12 => {
                let n = self.laenge()?;
                self.bytes(n.checked_mul(8)?)?;
                None
            }
            9 => {
                let element = self.u8()?;
                let n = self.laenge()?;
                for _ in 0..n {
                    self.wert(element, tiefe + 1)?;
                }
                None
            }
            10 => {
                loop {
                    let t = self.u8()?;
                    if t == 0 {
                        break;
                    }
                    self.text()?;
                    self.wert(t, tiefe + 1)?;
                }
                None
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Baut ein Netzwerk-NBT-Compound mit String-Einträgen.
    fn compound(eintraege: &[(&str, &str)]) -> Vec<u8> {
        let mut v = vec![10u8];
        for (k, w) in eintraege {
            v.push(8);
            v.extend((k.len() as u16).to_be_bytes());
            v.extend(k.as_bytes());
            v.extend((w.len() as u16).to_be_bytes());
            v.extend(w.as_bytes());
        }
        v.push(0);
        v
    }

    #[test]
    fn payload_ohne_laenge() {
        let werte = lies_payload(&compound(&[("wert", "1m30s")])).unwrap();
        assert_eq!(werte.get("wert").map(String::as_str), Some("1m30s"));
    }

    #[test]
    fn payload_mit_varint_laenge() {
        let nbt = compound(&[("wert", "Grün 5s")]);
        let mut daten = vec![nbt.len() as u8];
        daten.extend(&nbt);
        let werte = lies_payload(&daten).unwrap();
        assert_eq!(werte["wert"], "Grün 5s");
    }

    #[test]
    fn andere_typen_werden_gelesen_oder_uebersprungen() {
        let mut v = vec![10u8];
        // int "zahl" = 7
        v.extend([3, 0, 4]);
        v.extend(b"zahl");
        v.extend(7i32.to_be_bytes());
        // list "liste" mit 2 bytes
        v.extend([9, 0, 5]);
        v.extend(b"liste");
        v.push(1);
        v.extend(2i32.to_be_bytes());
        v.extend([1, 2]);
        // verschachteltes compound
        v.extend([10, 0, 1, b'c', 8, 0, 1, b'x', 0, 1, b'y', 0]);
        // string
        v.extend([8, 0, 4]);
        v.extend(b"wert");
        v.extend([0, 2]);
        v.extend(b"5s");
        v.push(0);
        let werte = lies_payload(&v).unwrap();
        assert_eq!(werte["zahl"], "7");
        assert_eq!(werte["wert"], "5s");
        assert!(!werte.contains_key("liste"));
    }

    #[test]
    fn kaputte_payloads() {
        assert_eq!(lies_payload(&[]), None);
        assert_eq!(lies_payload(&[10, 8, 0, 4]), None);
        assert_eq!(lies_payload(&[1, 2, 3]), None);
    }

    #[test]
    fn snbt_maskiert_sonderzeichen() {
        assert_eq!(snbt_text(r#"a"b\c"#), r#""a\"b\\c""#);
        let dialog = eingabe_dialog_snbt("Intervall", ["Text mit \"Zitat\"", "zwei"], "30s", "intervall");
        assert!(dialog.contains("id:\"bameminigames:eingabe/intervall\""));
        assert!(dialog.contains("key:\"wert\""));
        assert!(dialog.contains("\\\"Zitat\\\""));
        // Klammern sind ausgeglichen
        let auf = dialog.matches('{').count();
        let zu = dialog.matches('}').count();
        assert_eq!(auf, zu);
        assert_eq!(dialog_befehl("Steve", "{}"), "dialog show Steve {}");
    }

    #[test]
    fn abstand_setzt_sich_richtig_zusammen() {
        let breite = |s: &str| -> i32 {
            s.chars()
                .map(|c| {
                    let n = c as u32;
                    if (0xF101..=0xF108).contains(&n) { 1 << (n - 0xF101) } else { -(1 << (n - 0xF111)) }
                })
                .sum()
        };
        for p in [-300, -146, -1, 0, 1, 5, 127, 128, 241, 300] {
            assert_eq!(breite(&abstand(p)), p, "{p}");
        }
        assert_eq!(textbreite("SPEICHERN", true), 61);
    }
}
