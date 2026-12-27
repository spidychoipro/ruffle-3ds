# Ruffle 3DS

Ein inoffizieller, experimenteller [Ruffle](https://github.com/ruffle-rs/ruffle)-Fork, der Flash-Dateien (`.swf`) auf einem Nintendo 3DS abspielt. Einfach eine originale SWF-Datei in einen Ordner auf der SD-Karte legen und starten — keine Konvertierung oder Anpassung pro Spiel nötig. Ziel ist ein **universeller Flash-Player**: Korrekturen erfolgen auf der Ebene der Flash-Funktionen (Rendering, Eingabe, Speicher), statt einzelne Spiele zu patchen.

> **Status: früh und experimentell.** Manche SWFs laufen, viele laufen noch nicht korrekt. Die zuletzt zusammengeführten Korrekturen wurden **nicht auf echter Hardware verifiziert** — siehe [Bekannte Probleme](#bekannte-probleme). Ergebnisse im Emulator (Azahar) sind keine Validierung auf echter Hardware.

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

## Installation

### CIA (Home-Menü, per FBI-QR-Code)

Der zuletzt veröffentlichte Test-Build ist [3ds-v0.1.1-test](https://github.com/spidychoipro/ruffle-3ds/releases/tag/3ds-v0.1.1-test). Wähle in FBI **Remote Install → Scan QR Code** und scanne das QR-Bild auf der Release-Seite, oder lade `ruffle_3ds.cia` herunter und installiere sie manuell.

Hinweis: Dieses Release stammt aus der Zeit vor den danach zusammengeführten Korrekturen für die Launcher-Flüssigkeit und den GPU-Pfad. Ein neueres Release mit QR-Code ist vorbereitet, aber noch nicht veröffentlicht; bis dahin solltest du für den neuesten Code [aus dem Quellcode bauen](#aus-dem-quellcode-bauen).

### 3DSX (Homebrew Launcher)

Lade `ruffle_3ds.3dsx` aus demselben Release herunter (oder baue sie selbst), kopiere sie nach `sdmc:/3ds/` und starte sie über den Homebrew Launcher. Du kannst sie auch über das Netzwerk senden:

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

## Verwendung

Erstelle diesen Ordner auf der SD-Karte und kopiere deine eigenen `.swf`-Dateien hinein:

```text
sdmc:/3ds/ruffle/
```

Starte die App, wähle eine Datei aus der Liste und drücke **A**, um sie auszuführen. Die Bühne wird unter Beibehaltung ihres Seitenverhältnisses auf den oberen Bildschirm mit 400x240 skaliert (Letterbox, nicht gestreckt). Koreanische und englische Spiele sind beide Ziel; Text mit eingebetteten Schriftarten wird gerendert, während dynamischer Text, der auf eine Geräteschriftart angewiesen ist, möglicherweise noch nicht erscheint ([#26](https://github.com/spidychoipro/ruffle-3ds/issues/26)).

### Wenn es auf echter Hardware nicht startet: `software`-Workaround

Wenn die App auf einem echten 3DS nicht startet oder nichts anzeigt, erstelle eine leere Datei (oder einen Ordner) mit dem Namen `software` in `sdmc:/3ds/ruffle/`:

```text
sdmc:/3ds/ruffle/software
```

Dadurch wird der CPU-Software-Renderer erzwungen und die GPU-Initialisierung (Citro3D) übersprungen. Das ist ein Workaround, keine Lösung: Software-Rendering ist langsamer und Bitmaps verwenden Nearest-Neighbor-Sampling, sodass skalierte Bilder gröber aussehen. Dass der GPU-Pfad auf echter Hardware fehlschlägt, wird in [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) nachverfolgt; eine Korrektur ist zusammengeführt, aber **noch nicht auf echter Hardware verifiziert**. Bitte melde daher, ob der neueste Build ohne die `software`-Datei läuft, und füge `gpu_trace.log` bei, falls vorhanden.

Weitere Entwickler-Flag-Dateien im selben Ordner: `dev` (Entwicklermodus, aktiviert `auto`), `diag` (Framebuffer-Testmuster), `capture` (Framebuffer-PPMs schreiben). Logs gehen an `run.log`.

### Steuerung

Dateibrowser:

| Eingabe | Aktion |
|---|---|
| D-Pad | Auswählen |
| A | Ordner öffnen / SWF ausführen |
| B | Übergeordneter Ordner |
| L / R | Vorherige / nächste Seite |
| X | Aktualisieren |
| START | Beenden |

Im Spiel:

| 3DS-Eingabe | Flash-Eingabe |
|---|---|
| D-Pad / Circle Pad | Pfeiltasten |
| A | Enter |
| B | Escape |
| X | Taste X |
| Y | Taste Y |
| L | Shift |
| R | Control |
| Touch (unterer Bildschirm) | Mausbewegung / Klick |
| L + R | Mausklick |
| SELECT + START | Zurück zur Dateiliste |

Leertaste, Z und WASD sind **noch nicht zugeordnet** ([#21](https://github.com/spidychoipro/ruffle-3ds/issues/21)), sodass Spiele, die sie benötigen (oder gleichzeitige WASD- + Pfeiltasten), noch nicht richtig gespielt werden können.

## Bekannte Probleme

Verifizierte Fakten, getrennt von Spekulation; Details und Belege stehen in den jeweiligen Issues.

- [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) GPU-Pfad (Citro3D) schlägt auf echter Hardware fehl; der `software`-Datei-Workaround ist nötig. Korrektur zusammengeführt, Verifizierung auf echter Hardware ausstehend.
- [#32](https://github.com/spidychoipro/ruffle-3ds/issues/32) Keine Basis für Offscreen-Bitmap-Cache (`render_offscreen`/`BitmapData`), auf die Filter und bitmap-lastige Spiele angewiesen sind.
- [#31](https://github.com/spidychoipro/ruffle-3ds/issues/31) Filter (Blur/Glow/etc.) werden angenähert oder ignoriert; filterlastige Spiele können fehlerhaft aussehen oder langsam laufen.
- [#14](https://github.com/spidychoipro/ruffle-3ds/issues/14) Manche SWFs zeigen einen weißen Bildschirm nur mit Ton.
- [#13](https://github.com/spidychoipro/ruffle-3ds/issues/13) Manche SWFs frieren die Konsole direkt nach dem Laden ein.
- [#12](https://github.com/spidychoipro/ruffle-3ds/issues/12) Sprites können kopfüber gedreht erscheinen.
- [#25](https://github.com/spidychoipro/ruffle-3ds/issues/25) Verläufe sind Vertex-Farb-Annäherungen; radiale/sich wiederholende Verläufe sind ungenau.
- [#26](https://github.com/spidychoipro/ruffle-3ds/issues/26) Keine Geräteschriftart registriert; dynamischer koreanischer/englischer Text erscheint möglicherweise nicht.
- [#21](https://github.com/spidychoipro/ruffle-3ds/issues/21) Leertaste/Z/WASD-Eingabe nicht zugeordnet; Eingabe mit zwei Achsen (WASD + Pfeile) noch nicht unterstützt.
- [#22](https://github.com/spidychoipro/ruffle-3ds/issues/22) Externe Dateien, SharedObject-Speicherstände und Netzwerk-Backends sind nicht angebunden.
- [#33](https://github.com/spidychoipro/ruffle-3ds/issues/33) Dynamisches Laden in AVM2 (`loadBytes`) sowie Netzwerk-/Projektor-Abhängigkeiten benötigen eine saubere Fehlerbehandlung.
- [#17](https://github.com/spidychoipro/ruffle-3ds/issues/17) / [#18](https://github.com/spidychoipro/ruffle-3ds/issues/18) AlphaMask- und Blend-Modi sind unvollständig.

Nicht als Ziel in Originalqualität: schwere AS3-/Stage3D-/Video-/Netzwerk-Inhalte, komplexe Vektorszenen mit 60 fps auf einem originalen 3DS, einzelne Texturen über 1024x1024 und pixelgenaue Unterstützung für jeden Blend-/Filter-Modus. Schwere Spiele, die ein nativer 3DS-Port flüssig ausführen könnte, sind Optimierungsziele und werden nicht pauschal abgelehnt.

## Aus dem Quellcode bauen

Das 3DS-Target ist Tier 3 und benötigt eine Nightly-Rust-Toolchain mit `build-std`. Der Rest von Ruffle folgt weiterhin der Stable-Rust-Richtlinie von Upstream.

Voraussetzungen:

- devkitPro mit `devkitARM`, `libctru`, `3dslink`, `3dsxtool` und `smdhtool`
- Rust Nightly mit `rustfmt`
- `cargo-3ds`
- Java im `PATH`, weil `ruffle_core` sowohl die AVM1- als auch die AVM2-Player-Globals baut
- Python 3 nur, wenn die Fixture-SWF neu generiert wird

Installiere die Rust-Seite:

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

Setze unter Windows vor dem Bauen die devkitPro-Pfade für die Shell:

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

Verwende unter Linux oder macOS die Pfade aus deiner devkitPro-Installation, zum Beispiel:

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Baue die 3DSX:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

Ausgabe: `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`.

Baue und packe unter Windows die CIA (dadurch werden auch Banner/SMDH neu generiert) aus dem Repository-Root:

```powershell
powershell -ExecutionPolicy Bypass -File .\frontend-3ds\build-cia.ps1
```

Ausgaben: `target/armv6k-nintendo-3ds/release/ruffle_3ds.{cia,3dsx,elf,smdh}`.

Eine Host-seitige Prüfung ist ebenfalls verfügbar und benötigt kein devkitPro:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

### Azahar-Emulator

Azahar ist der einzige Emulator, der für diesen Fork verwendet wird. Unter Windows liegt seine virtuelle SD-Karte standardmäßig unter `%APPDATA%\Azahar\sdmc`. Kopiere den Build dorthin und öffne die `.3dsx` direkt. Eine `3dsx`-Warnung im Azahar-Log ist zu erwarten. Geschwindigkeit und Rendering im Emulator beweisen kein Verhalten auf echter Hardware.

### Windows-Patch für `ctru-sys`

`ctru-sys` 0.5.0 generiert leere Bindgen-Bindings, wenn devkitPro-Pfade Windows-Backslashes enthalten. Dieser Fork patcht es lokal in `frontend-3ds/vendored/ctru-sys` und wendet den Patch über `[patch."https://github.com/rust3ds/ctru-rs"]` in der Root-`Cargo.toml` an. Die vendorte Kopie enthält nur Quellcode, trägt den zlib-Hinweis von Upstream und enthält keinen Citro3D-Code.

## Dokumentation

- [Frontend-README](../frontend-3ds/README.md) — Implementierungsdetails, Diagnostik, Validierungsnotizen
- [Notizen zur Flash-Struktur (Koreanisch)](../frontend-3ds/docs/flash-structure-ko.md) — SWF-Tags, AVM1/AVM2, Rendering-Pipeline, Offscreen-Cache und wie sie auf die 3DS-Einschränkungen abgebildet werden

## Repository-Aufbau

- `frontend-3ds` - natives 3DS-Frontend, SD-Karten-Browser, Render-Backends und vendorter `ctru-sys`-Patch
- `core` - Upstream-Ruffle-Core, Parser, Timeline, ActionScript und Player-Zustand
- `render` - Upstream-Render-Traits und Null-Backend
- `video` - Upstream-Video-Traits und Null-Backend
- `swf` - Upstream-SWF-Parser
- `docs` - übersetzte Quick-Start-READMEs

Der Großteil dieses Repositorys ist Upstream-Ruffle; die eigene Arbeit des Forks liegt in `frontend-3ds`. Die Upstream-Dokumentation gilt weiterhin für den gemeinsamen Code: [CONTRIBUTING.md](../CONTRIBUTING.md), [LICENSE.md](../LICENSE.md) und das [Ruffle-Wiki](https://github.com/ruffle-rs/ruffle/wiki).

## Mitwirken

Fehlermeldungen und Anfragen gehen an den [Issues-Tab](https://github.com/spidychoipro/ruffle-3ds/issues). Bitte gib dein 3DS-Modell (Original/New), die Firmware, den Build-Commit oder das Release-Tag an, ob der `software`-Workaround verwendet wurde, den SWF-Namen/die Quelle und was du erwartet hast. Füge `run.log` / `gpu_trace.log` bei, falls verfügbar.

Korrekturen sollten auf allgemeine Flash-Funktionen abzielen, nicht auf einzelne Spiele: Wenn ein Spiel kaputtgeht, ist die nützliche Meldung, welche Flash-Funktion es nutzt (Maske, Filter, BitmapData, Eingabetasten, Speicher), damit der Player für jedes Spiel, das sie verwendet, korrigiert werden kann.

Dieser Fork folgt der Upstream-[KI-Tool-Richtlinie](../CONTRIBUTING.md#ai-tool-use-policy); LLM-unterstützte Patches müssen gekennzeichnet sein und dürfen keinen ungetesteten Code abladen.

## Lizenz

Ruffle ist dual unter Apache-2.0 oder MIT lizenziert, nach deiner Wahl. Der vendorte `ctru-sys`-Patch stammt von rust3ds/ctru-rs und bleibt unter seiner zlib-Lizenz. Vollständige Informationen zu Drittanbietern findest du in [LICENSE.md](../LICENSE.md).
