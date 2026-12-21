//! Farbtabelle: welche Blöcke zählen für welche Farbe?
//!
//! # Erweitern
//! - Neue **gefärbte Blockart** (gibt es in allen 16 Farben, z. B. `carpet`): Endung in
//!   [`GEFAERBTE_BLOCKARTEN`] eintragen. `<farbe>_<endung>` zählt dann automatisch.
//! - Neuer **einzelner Block** (z. B. `minecraft:melon` für Hellgrün): in [`EINZELNE_BLOECKE`]
//!   bei der passenden Farbe ergänzen. Das Präfix `minecraft:` darf fehlen.
//!
//! Jeder Block darf nur zu **einer** Farbe gehören (das prüft ein Test).

use crate::farben::Farbe;

/// Blockarten, die es in allen 16 Farben gibt. Block-ID = `<farbe>_<endung>`.
pub const GEFAERBTE_BLOCKARTEN: &[&str] = &[
    "wool",
    "concrete",
    "concrete_powder",
    "terracotta",
    "glazed_terracotta",
    "stained_glass",
];

/// Natürliche und sonstige Blöcke, die zusätzlich zu einer Farbe zählen.
pub const EINZELNE_BLOECKE: &[(Farbe, &[&str])] = &[
    (
        Farbe::Weiss,
        &[
            "snow_block",
            "quartz_block",
            "smooth_quartz",
            "quartz_bricks",
            "quartz_pillar",
            "chiseled_quartz_block",
            "birch_log",
            "birch_wood",
            "calcite",
            "bone_block",
            "diorite",
            "polished_diorite",
        ],
    ),
    (
        Farbe::Orange,
        &[
            "pumpkin",
            "honeycomb_block",
            "acacia_planks",
            "copper_block",
            "red_sand",
            "red_sandstone",
        ],
    ),
    (Farbe::Magenta, &[]),
    (Farbe::Hellblau, &["ice", "packed_ice", "diamond_block"]),
    (
        Farbe::Gelb,
        &[
            "sand",
            "sandstone",
            "smooth_sandstone",
            "cut_sandstone",
            "hay_block",
            "gold_block",
            "sponge",
        ],
    ),
    (Farbe::Hellgruen, &["slime_block", "melon"]),
    (
        Farbe::Rosa,
        &["cherry_leaves", "cherry_planks", "brain_coral_block"],
    ),
    (
        Farbe::Grau,
        &[
            "stone",
            "cobblestone",
            "stone_bricks",
            "smooth_stone",
            "gravel",
            "deepslate",
            "cobbled_deepslate",
            "tuff",
        ],
    ),
    (
        Farbe::Hellgrau,
        &["andesite", "polished_andesite", "clay", "iron_block"],
    ),
    (
        Farbe::Tuerkis,
        &[
            "prismarine",
            "prismarine_bricks",
            "dark_prismarine",
            "warped_planks",
            "warped_wart_block",
        ],
    ),
    (
        Farbe::Violett,
        &["amethyst_block", "purpur_block", "purpur_pillar"],
    ),
    (Farbe::Blau, &["lapis_block", "blue_ice"]),
    (
        Farbe::Braun,
        &[
            "dirt",
            "coarse_dirt",
            "rooted_dirt",
            "podzol",
            "mud",
            "packed_mud",
            "mud_bricks",
            "oak_log",
            "oak_wood",
            "oak_planks",
            "spruce_log",
            "spruce_planks",
            "dark_oak_log",
            "dark_oak_planks",
            "soul_sand",
            "soul_soil",
        ],
    ),
    (
        Farbe::Gruen,
        &[
            "grass_block",
            "moss_block",
            "oak_leaves",
            "spruce_leaves",
            "birch_leaves",
            "jungle_leaves",
            "acacia_leaves",
            "dark_oak_leaves",
            "mangrove_leaves",
            "azalea_leaves",
            "flowering_azalea_leaves",
            "emerald_block",
            "dried_kelp_block",
        ],
    ),
    (
        Farbe::Rot,
        &[
            "redstone_block",
            "nether_wart_block",
            "red_nether_bricks",
            "red_mushroom_block",
            "mangrove_planks",
        ],
    ),
    (Farbe::Schwarz, &["coal_block", "obsidian", "blackstone"]),
];

/// Entfernt das Präfix `minecraft:` und Block-Eigenschaften wie `[axis=y]`.
fn kurzname(block: &str) -> &str {
    let ohne_eigenschaften = block.split('[').next().unwrap_or(block);
    ohne_eigenschaften
        .strip_prefix("minecraft:")
        .unwrap_or(ohne_eigenschaften)
}

/// Zu welcher Farbe gehört dieser Block? `None` = keine Farbe (verschwindet immer).
pub fn farbe_von_block(block: &str) -> Option<Farbe> {
    let name = kurzname(block);

    for endung in GEFAERBTE_BLOCKARTEN {
        if let Some(praefix) = name.strip_suffix(endung).and_then(|p| p.strip_suffix('_'))
            && let Some(farbe) = Farbe::ALLE.into_iter().find(|f| f.minecraft_id() == praefix)
        {
            return Some(farbe);
        }
    }

    EINZELNE_BLOECKE
        .iter()
        .find(|(_, bloecke)| bloecke.iter().any(|b| kurzname(b) == name))
        .map(|(farbe, _)| *farbe)
}

/// Bleibt dieser Block stehen, wenn `farbe` gerollt wurde?
pub fn passt_zu(block: &str, farbe: Farbe) -> bool {
    farbe_von_block(block) == Some(farbe)
}

/// Alle Block-IDs (mit `minecraft:`), die zu einer Farbe zählen – z. B. für die README oder Hilfe.
pub fn bloecke_der_farbe(farbe: Farbe) -> Vec<String> {
    let mut liste: Vec<String> = GEFAERBTE_BLOCKARTEN
        .iter()
        .map(|e| format!("minecraft:{}_{e}", farbe.minecraft_id()))
        .collect();
    if let Some((_, bloecke)) = EINZELNE_BLOECKE.iter().find(|(f, _)| *f == farbe) {
        liste.extend(bloecke.iter().map(|b| format!("minecraft:{}", kurzname(b))));
    }
    liste
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn gefaerbte_bloecke_in_allen_farben() {
        for farbe in Farbe::ALLE {
            for art in GEFAERBTE_BLOCKARTEN {
                let id = format!("minecraft:{}_{art}", farbe.minecraft_id());
                assert_eq!(farbe_von_block(&id), Some(farbe), "{id}");
            }
        }
    }

    #[test]
    fn verwechslungsgefahr_bei_aehnlichen_namen() {
        // light_gray darf nicht als gray erkannt werden, glazed_terracotta nicht als terracotta
        assert_eq!(farbe_von_block("minecraft:light_gray_wool"), Some(Farbe::Hellgrau));
        assert_eq!(farbe_von_block("minecraft:gray_wool"), Some(Farbe::Grau));
        assert_eq!(farbe_von_block("minecraft:light_blue_glazed_terracotta"), Some(Farbe::Hellblau));
        assert_eq!(farbe_von_block("minecraft:lime_concrete_powder"), Some(Farbe::Hellgruen));
        // Ungefärbte Varianten haben keine Farbe
        assert_eq!(farbe_von_block("minecraft:terracotta"), None);
        assert_eq!(farbe_von_block("minecraft:glass"), None);
    }

    #[test]
    fn natuerliche_bloecke() {
        assert!(passt_zu("minecraft:grass_block", Farbe::Gruen));
        assert!(passt_zu("minecraft:oak_leaves", Farbe::Gruen));
        assert!(passt_zu("minecraft:moss_block", Farbe::Gruen));
        assert!(passt_zu("minecraft:sand", Farbe::Gelb));
        assert!(passt_zu("minecraft:hay_block", Farbe::Gelb));
        assert!(passt_zu("minecraft:gold_block", Farbe::Gelb));
        assert!(passt_zu("minecraft:snow_block", Farbe::Weiss));
        assert!(passt_zu("minecraft:quartz_block", Farbe::Weiss));
        assert!(passt_zu("minecraft:birch_log", Farbe::Weiss));
        assert!(passt_zu("minecraft:lapis_block", Farbe::Blau));
        assert!(passt_zu("minecraft:blue_ice", Farbe::Blau));
        assert!(passt_zu("minecraft:redstone_block", Farbe::Rot));
        assert!(passt_zu("minecraft:dirt", Farbe::Braun));
        assert!(passt_zu("minecraft:oak_log", Farbe::Braun));
        assert!(passt_zu("minecraft:oak_planks", Farbe::Braun));
        assert!(passt_zu("minecraft:stone", Farbe::Grau));
        assert!(passt_zu("minecraft:cobblestone", Farbe::Grau));
        assert!(!passt_zu("minecraft:stone", Farbe::Gruen));
    }

    #[test]
    fn ohne_praefix_und_mit_eigenschaften() {
        assert!(passt_zu("grass_block", Farbe::Gruen));
        assert!(passt_zu("minecraft:oak_log[axis=y]", Farbe::Braun));
        assert!(passt_zu("minecraft:oak_leaves[distance=1,persistent=true]", Farbe::Gruen));
    }

    #[test]
    fn luft_und_unbekannte_bloecke_haben_keine_farbe() {
        assert_eq!(farbe_von_block("minecraft:air"), None);
        assert_eq!(farbe_von_block("minecraft:bedrock"), None);
        assert_eq!(farbe_von_block("minecraft:wool"), None);
    }

    #[test]
    fn jeder_block_hat_hoechstens_eine_farbe() {
        let mut gesehen: HashMap<String, Farbe> = HashMap::new();
        for farbe in Farbe::ALLE {
            for block in bloecke_der_farbe(farbe) {
                if let Some(alt) = gesehen.insert(block.clone(), farbe) {
                    panic!("{block} steht bei {alt:?} und {farbe:?}");
                }
                assert_eq!(farbe_von_block(&block), Some(farbe), "{block}");
            }
        }
    }

    #[test]
    fn tabelle_enthaelt_jede_farbe_genau_einmal() {
        for farbe in Farbe::ALLE {
            let anzahl = EINZELNE_BLOECKE.iter().filter(|(f, _)| *f == farbe).count();
            assert_eq!(anzahl, 1, "{farbe:?}");
        }
    }
}
