//! Serverunabhängige Logik von BameMiniGames.
//!
//! Alles hier ist normales Rust ohne Pumpkin-Abhängigkeit und lässt sich mit `cargo test`
//! prüfen. Die Anbindung an den Server steckt im Crate `bameminigames` (crates/plugin).

pub mod dialog;
pub mod einstellungen;
pub mod farben;
pub mod farbrausch;
pub mod farbtabelle;
pub mod sicherung;
pub mod spielfeld;
pub mod zeit;
pub mod zufall;
