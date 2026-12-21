//! Ausgaben ins Server-Log.

use pumpkin_plugin_api::logging::{LogLevel, log};

pub fn info(meldung: &str) {
    log(LogLevel::Info, &format!("[BameMiniGames] {meldung}"));
}

pub fn warnung(meldung: &str) {
    log(LogLevel::Warn, &format!("[BameMiniGames] {meldung}"));
}
