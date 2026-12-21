//! Gemeinsamer Zustand des Plugins.
//!
//! Achtung: Kein `thread_local`! Unter wasm32-wasip3 bekommt jede Aufgabe (Befehl, Event,
//! Scheduler) ihren eigenen Thread-Speicher, der Zustand ginge zwischen ihnen verloren.
//! Deshalb ein globales `static` mit `Mutex`. **Regel:** [`mit`] nie über ein `.await` hinweg halten – immer erst die
//! benötigten Werte herauskopieren, dann awaiten.

use std::sync::{LazyLock, Mutex, PoisonError};
use std::collections::BTreeMap;

use bameminigames_kern::einstellungen::Einstellungen;
use bameminigames_kern::farbrausch::Farbrausch;
use bameminigames_kern::sicherung::Sicherung;
use bameminigames_kern::zufall::Zufall;

/// Welche Menüseite ein Spieler offen hat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seite {
    Start,
    Farbrausch,
}

#[derive(Debug, Clone, Copy)]
pub struct OffenesMenue {
    pub seite: Seite,
    /// Beim Seitenwechsel schließt Pumpkin das alte Fenster und feuert dabei ein
    /// `inventory-close-event`. So viele Schließ-Events werden noch ignoriert.
    pub erwartete_schliessungen: u32,
}

/// Welche Einstellung gerade per Dialog/Chat eingegeben wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EingabeZiel {
    Intervall,
    Suchzeit,
}

impl EingabeZiel {
    pub fn kennung(self) -> &'static str {
        match self {
            EingabeZiel::Intervall => "intervall",
            EingabeZiel::Suchzeit => "suchzeit",
        }
    }

    pub fn aus_kennung(text: &str) -> Option<Self> {
        match text {
            "intervall" => Some(EingabeZiel::Intervall),
            "suchzeit" => Some(EingabeZiel::Suchzeit),
            _ => None,
        }
    }

    pub fn anzeigename(self) -> &'static str {
        match self {
            EingabeZiel::Intervall => "Intervall",
            EingabeZiel::Suchzeit => "Suchzeit",
        }
    }
}

pub struct LaufendesSpiel {
    pub spiel: Farbrausch,
    pub zufall: Zufall,
    /// ID der wiederholten Scheduler-Aufgabe.
    pub aufgabe: u32,
}

/// Ein Block, der in einer Animation gesetzt wird.
#[derive(Debug, Clone)]
pub struct Setzen {
    pub welt: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub id: u16,
    /// Block mit Block-Entity (Kiste …): braucht den normalen Welt-Weg.
    pub entity: bool,
}

pub struct Animation {
    /// Schichten in der Reihenfolge, in der sie gesetzt werden.
    pub schichten: std::collections::VecDeque<Vec<Setzen>>,
    /// `true` = Wiederaufbau; danach wird die Sicherung geprüft und gelöscht.
    pub aufbau: bool,
    /// Epoche beim Start – ändert sie sich (Stopp), bricht die Animation ab.
    pub epoche: u64,
    pub aufgabe: u32,
}

#[derive(Default)]
pub struct Zustand {
    pub einstellungen: Einstellungen,
    pub spiel: Option<LaufendesSpiel>,
    pub menues: BTreeMap<String, OffenesMenue>,
    pub eingaben: BTreeMap<String, EingabeZiel>,
    /// Entfernte Blöcke, die noch zurückgeschrieben werden müssen.
    pub sicherung: Option<Sicherung>,
    /// Wird bei jedem Wiederherstellen erhöht; eine laufende Entfernung bricht dann ab.
    pub epoche: u64,
    /// Laufende Schicht-für-Schicht-Animation (Entfernen oder Wiederaufbauen).
    pub animation: Option<Animation>,
    /// Aufgabe, die eine liegengebliebene Sicherung regelmäßig erneut versucht.
    pub nachpruef_aufgabe: Option<u32>,
}

static ZUSTAND: LazyLock<Mutex<Zustand>> = LazyLock::new(|| Mutex::new(Zustand::default()));

/// Kurzer, synchroner Zugriff auf den Zustand. Nicht über `.await` halten!
pub fn mit<R>(f: impl FnOnce(&mut Zustand) -> R) -> R {
    f(&mut ZUSTAND.lock().unwrap_or_else(PoisonError::into_inner))
}
