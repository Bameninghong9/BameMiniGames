# BameMiniGames

Minispiel-Plugin für den Minecraft-Server [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin)
(Version `0.3.0+26.4-26.70`, Minecraft Java 26.4). Das erste Minispiel ist **Farbrausch**.

Das Plugin ist eine WASM-Komponente für `wasm32-wasip3`.

## Farbrausch – so geht's

1. In festen Abständen (**Intervall**) wird eine zufällige Farbe gerollt, nie zweimal hintereinander dieselbe.
2. Alle im Spielfeld sehen einen großen Titel in der Farbe (z. B. **GRÜN**) und in der Actionbar
   einen Countdown für die **Suchzeit**. Die letzten 3 Sekunden ticken mit Ton.
3. Ist die Zeit um, verschwinden im Spielfeld alle Blöcke, die nicht zur Farbe passen.
4. Nach 3 Sekunden sind alle Blöcke wieder genau so da wie vorher.
5. Wer unter die Spielfeld-Ebene fällt, ist raus: Alle bekommen eine Nachricht, und der Spieler wird
   zum Spawn des Spielfelds teleportiert. Bleibt nur einer übrig, hat er gewonnen.

Mitspieler sind alle, die sich mit `/minigames join` angemeldet haben, plus alle, die beim Start im
Spielfeld stehen. Wer allein startet, kann nicht „gewinnen“: Das Spiel läuft dann, bis er herausfällt.

## Befehle

| Befehl | Wer | Was |
|---|---|---|
| `/minigames` | alle | Hilfe und Status |
| `/minigames join` | alle | bei Farbrausch mitspielen (Teleport zum Spawn des Spielfelds) |
| `/minigames leave` | alle | nicht mehr mitspielen |
| `/adminminigames` | Admins | öffnet das Admin-Menü |
| `/adminminigames start farbrausch` | Admins, Konsole | Farbrausch starten |
| `/adminminigames stop farbrausch` | Admins, Konsole | Farbrausch stoppen, Spielfeld zurücksetzen |

## Rechte

| Recht | Standard |
|---|---|
| `bameminigames:admin` | Op-Level 2 oder höher |
| `bameminigames:spielen` | alle |

## Admin-Menü

**Startseite:** Liste der Minispiele. Ein Klick auf *Farbrausch* öffnet die Einstellungen.

**Farbrausch:**

| Knopf | Funktion |
|---|---|
| Farbstoff oben rechts | Start/Stopp (grün = läuft, grau = gestoppt) |
| Uhr – *Intervall* | wie oft eine Farbe gerollt wird |
| Kompass – *Suchzeit* | wie lange man Zeit hat, auf die Farbe zu gehen |
| Grasblock – *Spielfeld hier setzen* | 2×2 Chunks (32×32 Blöcke) um deine Position, Ebene = Block unter deinen Füßen |
| Bett – *Spawn hier setzen* | wohin Spieler beim Beitreten und Ausscheiden kommen (Standard: Mitte des Spielfelds) |
| Leiter – *Höhe* | Schichten ab der Ebene nach unten (1–10, Standard 1). Linksklick +1, Rechtsklick −1 |
| Wolle / Farbstoff je Farbe | Farbe an (grüner Farbstoff) oder aus (grauer Farbstoff) |

Die aktuellen Werte stehen im Item-Namen und in der Beschreibung. Items lassen sich nicht herausnehmen.
Spielfeld und Höhe kann man nur ändern, wenn das Spiel gestoppt ist.

### Zeiten eingeben

Nach einem Klick auf Intervall oder Suchzeit schließt sich das Menü. Den neuen Wert gibst du entweder
im Eingabefenster ein, falls es erscheint, oder du schreibst ihn einfach in den Chat. Die Chat-Nachricht
sehen andere Spieler nicht. Mit `abbrechen` brichst du ab.

- Erlaubt: `30s`, `3m`, `1h` und Kombinationen wie `1m30s` oder `1h5m` (höchstens 24h)
- Die Suchzeit muss mindestens `1s` sein.
- Das Intervall muss länger als die Suchzeit sein.

Eine Runde dauert mindestens Suchzeit + 3 s (Blöcke weg) + 1 s Pause. Ist das Intervall kürzer, wird
die Runde entsprechend länger.

> **Technischer Hinweis zum Eingabefenster:** Pumpkin 0.3.0 kann einen Dialog, der über
> `show-dialog` aus einem Plugin kommt, nicht serialisieren. Er erreicht den Client also nie.
> Das Plugin schickt das Fenster deshalb über den eingebauten Befehl `/dialog show` als SNBT.
> Ops sehen dabei eventuell die Konsolenrückmeldung „Showed dialog to …“. Der Chat funktioniert
> immer als Fallback.

## Einstellungen

Die Einstellungen liegen in `plugins/data/bameminigames/config.toml`. Jede Änderung im Menü wird
sofort gespeichert, beim Start wird die Datei geladen. Man kann sie auch von Hand bearbeiten:

```toml
[farbrausch]
intervall = "30s"
suchzeit = "10s"
hoehe = 1
farben = ["weiss", "orange", "magenta", "hellblau", "gelb", "hellgruen", "rosa", "grau",
          "hellgrau", "tuerkis", "violett", "blau", "braun", "gruen", "rot", "schwarz"]

[farbrausch.spielfeld]
welt = "world"
x_min = -16
z_min = 0
y_ebene = 64
spawn = [0.0, 65.0, 16.0]
```

Ungültige Werte werden beim Laden durch Standardwerte ersetzt, und im Server-Log steht ein Hinweis.

### Schutz des Spielfelds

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
Farbe gehört. Blöcke ohne Farbe (z. B. Grundgestein) verschwinden bei jeder Farbe.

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
crates/kern     reine Logik mit Unit-Tests: Zeitformat, Farben, Farbtabelle, Spielfeld,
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
