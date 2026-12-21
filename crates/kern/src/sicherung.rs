//! Sicherung entfernter Blöcke, damit das Spielfeld nie dauerhaft kaputtgeht.
//!
//! Bevor Blöcke verschwinden, schreibt das Plugin diese Sicherung in
//! `plugins/data/bameminigames/wiederherstellen.txt`. Erst wenn alles zurückgesetzt ist,
//! wird die Datei gelöscht. Liegt sie beim Laden des Plugins noch da (Absturz, Neuladen),
//! werden die Blöcke sofort zurückgeschrieben.
//!
//! Gespeichert wird pro Block die Zustands-ID **und** der Zustand als Text
//! (`minecraft:oak_log[axis=y]`). Der Text gewinnt beim Zurückschreiben, denn IDs können sich
//! zwischen Minecraft-Versionen ändern.
//!
//! Format (eine Zeile pro Block, bewusst einfach und von Hand lesbar):
//! ```text
//! # BameMiniGames – Sicherung, bitte nicht bearbeiten
//! welt minecraft:overworld          (gilt für alle folgenden Zeilen)
//! 10 64 -3 1234 minecraft:oak_log[axis=y]
//! ```

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GesicherterBlock {
    /// Name der Welt, z. B. `minecraft:overworld`.
    pub welt: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Block-Zustands-ID zum Zeitpunkt der Sicherung (Rückfallwert).
    pub id: u16,
    /// Zustand als Text, z. B. `minecraft:oak_log[axis=y]`.
    pub zustand: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sicherung {
    pub bloecke: Vec<GesicherterBlock>,
}

impl Sicherung {
    pub fn neu() -> Self {
        Sicherung::default()
    }

    pub fn ist_leer(&self) -> bool {
        self.bloecke.is_empty()
    }

    pub fn als_text(&self) -> String {
        let mut text = String::from("# BameMiniGames – Sicherung, bitte nicht bearbeiten\n");
        let mut welt = None;
        for b in &self.bloecke {
            if welt != Some(&b.welt) {
                text.push_str(&format!("welt {}\n", b.welt));
                welt = Some(&b.welt);
            }
            text.push_str(&format!("{} {} {} {} {}\n", b.x, b.y, b.z, b.id, b.zustand));
        }
        text
    }

    /// Liest eine Sicherung. Kaputte Zeilen werden übersprungen und gezählt,
    /// damit eine halb geschriebene Datei trotzdem so viel wie möglich rettet.
    pub fn aus_text(text: &str) -> (Sicherung, usize) {
        let mut sicherung = Sicherung::default();
        let mut kaputt = 0;
        let mut welt = String::new();
        for zeile in text.lines() {
            let zeile = zeile.trim();
            if zeile.is_empty() || zeile.starts_with('#') {
                continue;
            }
            if let Some(w) = zeile.strip_prefix("welt ") {
                welt = neue_welt(w);
                continue;
            }
            match Self::lies_block(zeile, &welt) {
                Some(b) => sicherung.bloecke.push(b),
                None => kaputt += 1,
            }
        }
        (sicherung, kaputt)
    }

    fn lies_block(zeile: &str, welt: &str) -> Option<GesicherterBlock> {
        if welt.is_empty() {
            return None;
        }
        let mut teile = zeile.splitn(5, ' ');
        let x = teile.next()?.parse().ok()?;
        let y = teile.next()?.parse().ok()?;
        let z = teile.next()?.parse().ok()?;
        let id = teile.next()?.parse().ok()?;
        let zustand = teile.next()?.trim().to_string();
        if zustand.is_empty() {
            return None;
        }
        Some(GesicherterBlock { welt: welt.to_string(), x, y, z, id, zustand })
    }
}

fn neue_welt(w: &str) -> String {
    w.trim().to_string()
}

/// Baut aus Blockname und Eigenschaften den Zustandstext `name[a=b,c=d]`.
pub fn baue_zustand(name: &str, eigenschaften: &[(String, String)]) -> String {
    if eigenschaften.is_empty() {
        return name.to_string();
    }
    let liste: Vec<String> = eigenschaften.iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!("{name}[{}]", liste.join(","))
}

/// Zerlegt `name[a=b,c=d]` in Name und Eigenschaften.
pub fn zerlege_zustand(zustand: &str) -> (String, Vec<(String, String)>) {
    let Some((name, rest)) = zustand.split_once('[') else {
        return (zustand.trim().to_string(), Vec::new());
    };
    let inhalt = rest.trim_end_matches(']');
    let eigenschaften = inhalt
        .split(',')
        .filter_map(|paar| {
            let (k, v) = paar.split_once('=')?;
            Some((k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    (name.trim().to_string(), eigenschaften)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(welt: &str, x: i32, zustand: &str) -> GesicherterBlock {
        GesicherterBlock { welt: welt.into(), x, y: 64, z: -3, id: 7, zustand: zustand.into() }
    }

    fn beispiel() -> Sicherung {
        Sicherung {
            bloecke: vec![
                block("minecraft:overworld", 10, "minecraft:oak_log[axis=y]"),
                block("minecraft:overworld", -16, "minecraft:stone"),
                block("minecraft:the_nether", 3, "minecraft:netherrack"),
            ],
        }
    }

    #[test]
    fn hin_und_zurueck() {
        let s = beispiel();
        let (gelesen, kaputt) = Sicherung::aus_text(&s.als_text());
        assert_eq!(kaputt, 0);
        assert_eq!(gelesen, s);
    }

    #[test]
    fn halb_geschriebene_datei_rettet_den_rest() {
        let mut text = beispiel().als_text();
        text.push_str("5 6 7\nmuell\n");
        let (gelesen, kaputt) = Sicherung::aus_text(&text);
        assert_eq!(gelesen.bloecke.len(), 3);
        assert_eq!(kaputt, 2);
    }

    #[test]
    fn zustand_zerlegen_und_bauen() {
        let (name, eig) = zerlege_zustand("minecraft:oak_leaves[distance=1,persistent=true]");
        assert_eq!(name, "minecraft:oak_leaves");
        assert_eq!(eig, vec![("distance".into(), "1".into()), ("persistent".into(), "true".into())]);
        assert_eq!(baue_zustand(&name, &eig), "minecraft:oak_leaves[distance=1,persistent=true]");
        assert_eq!(zerlege_zustand("minecraft:stone"), ("minecraft:stone".into(), vec![]));
        assert_eq!(baue_zustand("minecraft:stone", &[]), "minecraft:stone");
    }
}
