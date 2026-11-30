# Ruffle 3DS

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

Dies ist ein Fork von [Ruffle](https://github.com/ruffle-rs/ruffle), um ein natives Nintendo-3DS-Frontend zu erproben. Es ist kein offizielles Release. Fehlerberichte und Anfragen gehören in den Reiter [Issues](https://github.com/spidychoipro/ruffle-3ds/issues).

## Aktueller Stand

Wir sind beim Meilenstein **Core-Integration**, noch nicht bei einer spielbaren Portierung.

Durch den Build verifiziert:

- `ruffle_3ds.3dsx` lässt sich mit `cargo-3ds` cross-kompilieren.
- `cargo check` und `cargo fmt --check` laufen auf dem Host durch.

Im Code umgesetzt, aber noch nicht auf Gerät oder Emulator ausgeführt:

- Die App zeigt auf dem unteren Bildschirm eine textbasierte Kachelauswahl nach Homebrew-Launcher-Art und oben die Dateidetails, damit `.swf`-Dateien aus `sdmc:/3ds/ruffle/` ausgewählt werden können.
- Nach der Auswahl liest sie die Datei von der SD, parst sie mit `ruffle_core`, erzeugt einen Player mit Null-Backends, schaltet Frames weiter und gibt Loop-Zeiten und Anwendungsspeicher auf dem oberen Bildschirm aus.
- Parser, Timeline, ActionScript und Backend-Abstraktionen stammen aus dem Originalcode.

Noch nicht verfügbar:

- Die SWF wird nicht gezeichnet. Der Renderer ist `NullRenderer` und verwirft Render-Befehle.
- Kein Audio, keine Videodekodierung, kein Speichern, kein Netzwerk, kein Stage3D, keine Filter und kein PixelBender.
- Noch kein Citro3D; derzeit wird nur `libctru` gelinkt.
- Ein erfolgreicher Build ist kein Beweis für einen Test auf Gerät oder Emulator.
- Es gibt keine Garantie, dass beliebige Flash-Spiele laufen. AVM2 lässt sich nicht über ein Feature-Flag abschalten.

Erstes Ziel ist New 3DS / New 2DS XL. Ältere Modelle haben in dieser ersten Renderer-Phase keine Priorität.

## Installieren und starten

Erstelle diesen Ordner auf der SD-Karte:

```text
sdmc:/3ds/ruffle/
```

Kopiere deine `.swf`-Dateien dorthin. Für eine kleine, eigene Testdatei:

```sh
python frontend-3ds/fixtures/generate_tiny_swf.py
```

Kopiere `frontend-3ds/fixtures/tiny.swf` nach `sdmc:/3ds/ruffle/`. Für die Übertragung über Netzwerk:

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

Steuerung:

- Kreuz / Circle Pad: Auswahl bewegen
- A: ausgewählte SWF starten
- B / L: vorherige Seite; B beendet auch den Lauf
- R: nächste Seite
- X: Liste aktualisieren
- START: beenden

## Bauen

Das 3DS-Ziel ist Tier 3 und benötigt Rust nightly mit `build-std`. Der Rest von Ruffle folgt weiterhin der Stable-Rust-Richtlinie des Originalprojekts.

Voraussetzungen:

- devkitPro mit `devkitARM`, `libctru`, `3dslink`, `3dsxtool` und `smdhtool`
- Rust nightly mit `rustfmt`
- `cargo-3ds`
- Java im `PATH`, weil `ruffle_core` die AVM1- und AVM2-Player-Globals baut

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

Unter Windows vor dem Bauen die Pfade setzen:

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

Unter Linux/macOS `DEVKITPRO` und `DEVKITARM` an die Installation anpassen.

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Bauen:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

Das Ergebnis liegt unter `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`. Ohne devkitPro ist nur die Host-Prüfung möglich:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

## Lizenz

Ruffle steht unter der Doppellizenz Apache-2.0 oder MIT. `frontend-3ds/vendored/ctru-sys` stammt von rust3ds/ctru-rs und behält die zlib-Lizenz. Siehe [LICENSE.md](../LICENSE.md).
