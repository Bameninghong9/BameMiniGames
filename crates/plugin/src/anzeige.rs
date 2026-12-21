//! Hilfen für Texte, Nachrichten, Titel, Töne und Menü-Items.

use pumpkin_plugin_api::common::{NamedColor, RgbColor};
use pumpkin_plugin_api::host::sounds::{Sound, SoundCategory};
use pumpkin_plugin_api::{ItemStack, ItemStackExt as _, Player, Server, TextComponent};

pub fn text(inhalt: &str) -> TextComponent {
    TextComponent::text(inhalt)
}

pub fn benannt(inhalt: &str, farbe: NamedColor) -> TextComponent {
    TextComponent::text(inhalt).color_named(farbe)
}

pub fn rgb(inhalt: &str, (r, g, b): (u8, u8, u8)) -> TextComponent {
    TextComponent::text(inhalt).color_rgb(RgbColor { r, g, b })
}

/// Nachricht mit Präfix „[Minispiele]“.
pub fn nachricht(inhalt: &str, farbe: NamedColor) -> TextComponent {
    benannt("[Minispiele] ", NamedColor::Gold).add_child(benannt(inhalt, farbe))
}

pub fn info(spieler: &Player, inhalt: &str) {
    spieler.send_system_message(nachricht(inhalt, NamedColor::Gray), false);
}

pub fn erfolg(spieler: &Player, inhalt: &str) {
    spieler.send_system_message(nachricht(inhalt, NamedColor::Green), false);
}

pub fn fehler(spieler: &Player, inhalt: &str) {
    spieler.send_system_message(nachricht(inhalt, NamedColor::Red), false);
}

/// Nachricht an alle Spieler auf dem Server.
pub fn an_alle(server: &Server, inhalt: &str, farbe: NamedColor) {
    for spieler in server.get_all_players() {
        spieler.send_system_message(nachricht(inhalt, farbe), false);
    }
}

/// Großer Titel mit Untertitel. Zeiten in Ticks.
pub fn titel(spieler: &Player, oben: TextComponent, unten: TextComponent, bleiben: i32) {
    spieler.send_title_animation(5, bleiben, 10);
    spieler.show_subtitle(unten);
    spieler.show_title(oben);
}

pub fn ton(spieler: &Player, sound: Sound, tonhoehe: f32) {
    spieler.play_sound(sound, SoundCategory::Master, 1.0, tonhoehe);
}

/// Menü-Item mit Namen (nicht kursiv) und Beschreibungszeilen.
pub async fn item(id: &str, name: TextComponent, beschreibung: &[&str]) -> ItemStack {
    let stack = ItemStack::new(id, 1);
    stack.set_custom_name(Some(name.italic(false))).await;
    let zeilen: Vec<TextComponent> = beschreibung
        .iter()
        .map(|z| benannt(z, NamedColor::Gray).italic(false))
        .collect();
    if !zeilen.is_empty() {
        stack.set_lore(zeilen).await;
    }
    stack
}

/// Menü-Button mit eigener Grafik aus dem Texturenpack (`bameminigames:gui/<name>`).
/// Ohne Texturenpack sieht man stattdessen Papier.
pub async fn icon(name: &str, titel: TextComponent, beschreibung: &[&str]) -> ItemStack {
    let stack = item("minecraft:paper", titel, beschreibung).await;
    stack.set_item_model(Some(format!("bameminigames:gui/{name}"))).await;
    stack
}

/// Fenstertitel mit eigenem Hintergrund: Das Bild steckt als Schriftzeichen in der Schrift
/// `bameminigames:menue` (siehe grafik/erzeuge.py) und wird vor den eigentlichen Titel gesetzt.
pub fn menue_titel(gross: bool, titel: &str) -> TextComponent {
    let bild = if gross { '\u{E000}' } else { '\u{E001}' };
    TextComponent::text(&format!("\u{F801}{bild}\u{F802}"))
        .font("bameminigames:menue".into())
        .color_rgb(RgbColor { r: 255, g: 255, b: 255 })
        .add_child(rgb(titel, (236, 238, 242)).font("minecraft:default".into()))
}
