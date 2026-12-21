# BameMiniGames

Minispiel-Plugin für den Minecraft-Server [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin)
(Version `0.3.0+26.4-26.70`, Minecraft Java 26.4). Das erste Minispiel ist **Farbrausch**.

Das Plugin ist eine WASM-Komponente für `wasm32-wasip3`.

## Farbrausch – so geht's

Farbrausch gilt für **alle, die auf dem Server sind**. Man muss sich nicht anmelden.

1. In festen Abständen (**Intervall**) wird eine zufällige Farbe gerollt, nie zweimal hintereinander dieselbe.
2. Alle sehen einen großen Titel in der Farbe (z. B. **GRÜN**) und in der Actionbar einen Countdown
   für die **Suchzeit**. Die letzten 3 Sekunden ticken mit Ton.
3. Ist die Zeit um, verschwinden **um jeden Spieler herum** alle Blöcke, die nicht zur Farbe passen:
   in den 2×2 Chunks (32×32 Blöcke), in denen er steht, **alles** von ganz oben bis 48 Blöcke
   unter seinen Füßen – Wasser, Lava und Grundgestein eingeschlossen.
4. Die Blöcke verschwinden Schicht für Schicht von oben nach unten. Nach 10 Sekunden kommen sie
   Schicht für Schicht von unten nach oben zurück, genau so wie vorher.

**Achtung:** Auch Kisten, Fässer, Öfen usw. verschwinden. Beim Zurücksetzen kommen sie wieder,
aber **leer** – ihr Inhalt ist weg. Farbrausch also nur in einer Minispiel-Welt spielen.

## Befehle

| Befehl | Wer | Was |
|---|---|---|
| `/adminminigames` | Admins | öffnet das Admin-Menü |
| `/adminminigames start farbrausch` | Admins, Konsole | Farbrausch starten |
| `/adminminigames stop farbrausch` | Admins, Konsole | Farbrausch stoppen, alle Blöcke zurücksetzen |

## Rechte

| Recht | Standard |
|---|---|
| `bameminigames:admin` | Op-Level 2 oder höher |

## Admin-Menü

**Startseite:** Liste der Minispiele. Ein Klick auf *Farbrausch* öffnet die Einstellungen.

**Farbrausch:**

| Knopf | Funktion |
|---|---|
| Oben rechts | Start/Stopp |
| *Intervall* | wie oft eine Farbe gerollt wird |
| *Suchzeit* | wie lange man Zeit hat, auf die Farbe zu gehen |
| Farbfeld und Schalter je Farbe | Farbe an oder aus |

Die aktuellen Werte stehen im Namen und in der Beschreibung der Knöpfe. Items lassen sich nicht herausnehmen.

> Im **Zuschauermodus** (Spectator) reagiert das Menü nicht: Pumpkin gibt Klicks von Zuschauern
> nicht an Plugins weiter. Vorher `/gamemode creative` oder `survival`.

### Zeiten eingeben

Nach einem Klick auf Intervall oder Suchzeit öffnet sich ein Eingabefenster. Wert eintippen, **OK**
drücken. **ESC** schließt das Fenster ohne Änderung. Ein ungültiger Wert wird gemeldet und das
Fenster erscheint erneut.

- Erlaubt: `30s`, `3m`, `1h` und Kombinationen wie `1m30s` oder `1h5m` (höchstens 24h)
- Die Suchzeit muss mindestens `1s` sein.
- Das Intervall muss länger als die Suchzeit sein.

Eine Runde dauert mindestens Suchzeit + 10 s (Blöcke weg) + 3 s Pause. Ist das Intervall kürzer, wird
die Runde entsprechend länger.

> **Technischer Hinweis zum Eingabefenster:** Pumpkin 0.3.0 kann einen Dialog, der über
> `show-dialog` aus einem Plugin kommt, nicht serialisieren. Er erreicht den Client also nie.
> Das Plugin schickt das Fenster deshalb über den eingebauten Befehl `/dialog show` als SNBT.
> Ops sehen dabei eventuell die Konsolenrückmeldung „Showed dialog to …“.

## Einstellungen

Die Einstellungen liegen in `plugins/data/bameminigames/config.toml`. Jede Änderung im Menü wird
sofort gespeichert, beim Start wird die Datei geladen. Man kann sie auch von Hand bearbeiten:

```toml
[farbrausch]
intervall = "30s"
suchzeit = "10s"
farben = ["weiss", "orange", "magenta", "hellblau", "gelb", "hellgruen", "rosa", "grau",
          "hellgrau", "tuerkis", "violett", "blau", "braun", "gruen", "rot", "schwarz"]

```

Ungültige Werte werden beim Laden durch Standardwerte ersetzt, und im Server-Log steht ein Hinweis.

### Schutz der Welt

Bevor Blöcke verschwinden, sichert das Plugin sie in `plugins/data/bameminigames/wiederherstellen.txt`
(Position, Zustands-ID und Zustand als Text). Klappt das Sichern nicht, wird nichts entfernt. Die Datei
wird erst gelöscht, wenn alle Blöcke nachweislich wieder stehen. Das gilt auch beim Stoppen und beim
Entladen des Plugins. Liegt die Datei beim Laden noch da (Absturz, Neuladen), schreibt das Plugin die
Blöcke sofort zurück. Ist die Welt dann noch nicht bereit, versucht es das alle 10 Sekunden und
zusätzlich, sobald ein Spieler beitritt.

## Farben

Zu jeder Farbe zählen Wolle, Beton, Betonpulver, Terrakotta, glasierte Terrakotta und Glas in dieser
Farbe, dazu einige natürliche Blöcke, zum Beispiel:

| Farbe | zusätzliche Blöcke (Auswahl) |
|---|---|
| Grün | Grasblock, Laub, Moosblock, Smaragdblock |
| Gelb | Sand, Sandstein, Heuballen, Goldblock |
| Weiß | Schneeblock, Quarz, Birkenstamm, Kalzit |
| Blau | Lapislazuliblock, Blaueis |
| Rot | Redstone-Block, Netherwarzenblock |
| Braun | Erde, Eichenstamm, Eichenbretter, Schlamm |
| Grau | Stein, Bruchstein, Steinziegel, Kies |
| Schwarz | Kohleblock, Obsidian, Schwarzstein |

Die vollständige Tabelle steht in [`crates/kern/src/farbtabelle.rs`](crates/kern/src/farbtabelle.rs).
Neue Blöcke trägst du dort bei der passenden Farbe ein. Ein Test prüft, dass jeder Block nur zu einer
Farbe gehört. Blöcke ohne Farbe verschwinden bei jeder Farbe.

## Installation

Lade `bameminigames.wasm` aus dem neuesten GitHub-Release in den Plugin-Ordner von Pumpkin. Das Plugin
verlangt nur die Rechte `fs.read.data` und `fs.write.data` für seinen Datenordner, aber kein Netzwerk.

Läuft der Server ohne interaktive Konsole (z. B. über ein Panel), kann niemand diese Rechte beim Laden
bestätigen. Pumpkin überspringt das Plugin dann mit „Permission denied for plugin "bameminigames"“.
Trage die Rechte deshalb vorab in `pumpkin.toml` ein und starte den Server neu:

```toml
[plugins.overrides."bameminigames"]
allowed_permissions = ["fs.read.data", "fs.write.data"]
```

## Selbst bauen

```bash
rustup target add wasm32-wasip3
cargo test --workspace                                        # Logik-Tests, ohne Server
cargo build --release -p bameminigames --target wasm32-wasip3
bash scripts/pruefe-wasi.sh target/wasm32-wasip3/release/bameminigames.wasm
```

`scripts/pruefe-wasi.sh` bricht ab, wenn die Datei WASI-2-Schnittstellen (`wasi:…@0.2.x`) importiert.
Pumpkin 0.3.0 kann solche Plugins nicht laden.

> Unter Windows mit sehr langen Projektpfaden kann der MSVC-Linker an die 260-Zeichen-Grenze stoßen.
> Dann hilft ein kurzer Zielordner, z. B. `CARGO_TARGET_DIR=C:\bmg-ziel`.

### Aufbau

```
crates/kern     reine Logik mit Unit-Tests: Zeitformat, Farben, Farbtabelle, Bereich,
                Spielzustand, Sicherung, Einstellungen, Dialog-SNBT/NBT
crates/plugin   Anbindung an Pumpkin: Befehle, Menü, Events, Scheduler, Dateien
```

Bei jedem Push auf `main` testet und baut [`.github/workflows/bauen.yml`](.github/workflows/bauen.yml)
das Plugin, prüft auf WASI 2 und veröffentlicht ein Release `v<Laufnummer>` mit `bameminigames.wasm`
und `bameminigames.wasm.sha256`.

## Eigenes Aussehen

Hintergründe und Buttons zeichnet `grafik/erzeuge.py`. Die Dateien gehören ins Texturenpack des Servers
(Projekt `texturen`, Ordner `pack`):

```
python3 grafik/erzeuge.py ../texturen/pack
```

Ohne Texturenpack sieht man normale Kisten mit Papier.
