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
//! welt minecraft:overworld
//! 10 64 -3 1234 minecraft:oak_log[axis=y]
//! ```

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GesicherterBlock {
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
    pub welt: String,
    pub bloecke: Vec<GesicherterBlock>,
}

impl Sicherung {
    pub fn neu(welt: &str) -> Self {
        Sicherung {
            welt: welt.to_string(),
            bloecke: Vec::new(),
        }
    }

    pub fn ist_leer(&self) -> bool {
        self.bloecke.is_empty()
    }

    pub fn als_text(&self) -> String {
        let mut text = String::from("# BameMiniGames – Sicherung, bitte nicht bearbeiten\n");
        text.push_str(&format!("welt {}\n", self.welt));
        for b in &self.bloecke {
            text.push_str(&format!("{} {} {} {} {}\n", b.x, b.y, b.z, b.id, b.zustand));
        }
        text
    }

    /// Liest eine Sicherung. Kaputte Zeilen werden übersprungen und gezählt,
    /// damit eine halb geschriebene Datei trotzdem so viel wie möglich rettet.
    pub fn aus_text(text: &str) -> (Sicherung, usize) {
        let mut sicherung = Sicherung::default();
        let mut kaputt = 0;
        for zeile in text.lines() {
            let zeile = zeile.trim();
            if zeile.is_empty() || zeile.starts_with('#') {
                continue;
            }
            if let Some(welt) = zeile.strip_prefix("welt ") {
                sicherung.welt = welt.trim().to_string();
                continue;
            }
            match Self::lies_block(zeile) {
                Some(b) => sicherung.bloecke.push(b),
                None => kaputt += 1,
            }
        }
        (sicherung, kaputt)
    }

    fn lies_block(zeile: &str) -> Option<GesicherterBlock> {
        let mut teile = zeile.splitn(5, ' ');
        let x = teile.next()?.parse().ok()?;
        let y = teile.next()?.parse().ok()?;
        let z = teile.next()?.parse().ok()?;
        let id = teile.next()?.parse().ok()?;
        let zustand = teile.next()?.trim().to_string();
        if zustand.is_empty() {
            return None;
        }
        Some(GesicherterBlock { x, y, z, id, zustand })
    }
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

    fn beispiel() -> Sicherung {
        Sicherung {
            welt: "minecraft:overworld".into(),
            bloecke: vec![
                GesicherterBlock { x: 10, y: 64, z: -3, id: 1234, zustand: "minecraft:oak_log[axis=y]".into() },
                GesicherterBlock { x: -16, y: 63, z: 31, id: 1, zustand: "minecraft:stone".into() },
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
        assert_eq!(gelesen.bloecke.len(), 2);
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
