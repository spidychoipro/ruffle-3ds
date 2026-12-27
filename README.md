# Ruffle 3DS

An unofficial, experimental [Ruffle](https://github.com/ruffle-rs/ruffle) fork that plays Flash (`.swf`) files on a Nintendo 3DS. Drop an original SWF into a folder on the SD card and run it — no per-game conversion or tuning. The goal is a **general-purpose Flash player**: fixes are made at the level of Flash features (rendering, input, storage), not patched per game.

> **Status: early and experimental.** Some SWFs run, many do not run correctly yet. The latest merged fixes have **not been verified on real hardware** — see [Known issues](#known-issues). Emulator (Azahar) results are not real-hardware validation.

[English](README.md) · [한국어](docs/README.ko.md) · [日本語](docs/README.ja.md) · [Español](docs/README.es.md) · [Português (BR)](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md)

## Install

### CIA (Home Menu, via FBI QR)

The latest published test build is [3ds-v0.1.1-test](https://github.com/spidychoipro/ruffle-3ds/releases/tag/3ds-v0.1.1-test). In FBI, choose **Remote Install → Scan QR Code** and scan the QR image on the release page, or download `ruffle_3ds.cia` and install it manually.

Note: that release predates the launcher-smoothness and GPU-path fixes merged afterwards. A newer release with QR is prepared but not published yet; until then, [build from source](#building) for the latest code.

### 3DSX (Homebrew Launcher)

Download `ruffle_3ds.3dsx` from the same release (or build it), copy it to `sdmc:/3ds/`, and launch it from the Homebrew Launcher. You can also send it over the network:

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

## Usage

Create this folder on the SD card and copy your own `.swf` files into it:

```text
sdmc:/3ds/ruffle/
```

Launch the app, pick a file from the list, and press **A** to run it. The stage is scaled to the 400x240 top screen keeping its aspect ratio (letterboxed, not stretched). Korean and English games are both targets; embedded-font text renders, while dynamic text that relies on a device font may not appear yet ([#26](https://github.com/spidychoipro/ruffle-3ds/issues/26)).

### If it does not start on real hardware: `software` workaround

If the app fails to start or shows nothing on a real 3DS, create an empty file (or folder) named `software` inside `sdmc:/3ds/ruffle/`:

```text
sdmc:/3ds/ruffle/software
```

This forces the CPU software renderer and skips GPU (Citro3D) initialization. It is a workaround, not a fix: software rendering is slower and bitmaps use nearest-neighbor sampling, so scaled images look rougher. The GPU path failing on real hardware is tracked in [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24); a fix is merged but **not yet verified on real hardware**, so please report whether the latest build runs without the `software` file, and include `gpu_trace.log` if present.

Other developer flag files in the same folder: `dev` (developer mode, enables `auto`), `diag` (framebuffer test pattern), `capture` (write framebuffer PPMs). Logs go to `run.log`.

### Controls

File browser:

| Input | Action |
|---|---|
| D-pad | Select |
| A | Open folder / run SWF |
| B | Parent folder |
| L / R | Previous / next page |
| X | Refresh |
| START | Exit |

In game, buttons send Flash keys through a generic **input profile**.
Press **L + R together** (in movement mode) to cycle profiles; the
bottom screen always shows the current profile and its mapping. The
choice is kept when you return to the file list and launch another
game, but resets to Classic on restart.

| Profile | D-pad / Circle Pad | A / B / X / Y | L / R | START |
|---|---|---|---|---|
| 1 Classic (default) | Arrow keys | Enter / Escape / X / Y | Shift / Control | Enter |
| 2 Arrows + Space | Arrow keys | Space / Z / Enter / Escape | Shift / Control | Enter |
| 3 WASD + Space | WASD | Space / Z / Enter / Escape | Shift / Control | Enter |
| 4 Dual WASD+Arrows | WASD | Arrow keys (X up, B down, Y left, A right) | Space / E | P |
| 5 Dual Arrows+WASD | Arrow keys | WASD (X = W, B = S, Y = A, A = D) | Space / E | P |
| 6 Mouse | D-pad arrows; Circle Pad aims cursor | Space / Space / Z / Enter | Shift / Control | Escape |

The dual profiles give two independent axes at once (left thumb moves,
right thumb aims, e.g. WASD + arrow keys in opposite directions).
Holding one trigger and then pressing the other still sends both keys
(Shift+Control, Space+E); only pressing L and R in the same frame
cycles the profile.

| 3DS input | Action |
|---|---|
| Touch (bottom screen) | Enter cursor (mouse) mode / aim |
| Circle Pad (cursor mode) | Move mouse cursor |
| A or R (cursor mode) | Mouse click / hold to drag |
| SELECT | Back to movement mode / hide cursor |
| L + R (movement mode) | Next input profile |
| SELECT + START | Back to file list |

In cursor mode the Circle Pad, A, and R are mouse controls and do not
send keys (L still sends Shift in the Mouse profile). SELECT is
reserved by the frontend, so no profile maps it to Escape.

## Known issues

Verified facts, separated from speculation; details and evidence are in each issue.

- [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) GPU (Citro3D) path fails on real hardware; the `software` file workaround is needed. Fix merged, real-hardware verification pending.
- [#32](https://github.com/spidychoipro/ruffle-3ds/issues/32) No offscreen bitmap cache base (`render_offscreen`/`BitmapData`), which filters and bitmap-heavy games depend on.
- [#31](https://github.com/spidychoipro/ruffle-3ds/issues/31) Filters (Blur/Glow/etc.) are approximated or ignored; filter-heavy games can look broken or run slowly.
- [#14](https://github.com/spidychoipro/ruffle-3ds/issues/14) Some SWFs show a white screen with sound only.
- [#13](https://github.com/spidychoipro/ruffle-3ds/issues/13) Some SWFs freeze the console right after loading.
- [#12](https://github.com/spidychoipro/ruffle-3ds/issues/12) Sprites can appear flipped upside down.
- [#25](https://github.com/spidychoipro/ruffle-3ds/issues/25) Gradients are vertex-color approximations; radial/repeating gradients are inaccurate.
- [#26](https://github.com/spidychoipro/ruffle-3ds/issues/26) No device font registered; dynamic Korean/English text may not appear.
- [#21](https://github.com/spidychoipro/ruffle-3ds/issues/21) Input profiles (Space/Z/WASD, dual-axis) are implemented but not yet verified on real hardware; there is no Q key or per-game remapping yet.
- [#22](https://github.com/spidychoipro/ruffle-3ds/issues/22) External files, SharedObject saves, and network backends are not connected.
- [#33](https://github.com/spidychoipro/ruffle-3ds/issues/33) AVM2 dynamic loading (`loadBytes`) and network/projector dependencies need graceful failure handling.
- [#17](https://github.com/spidychoipro/ruffle-3ds/issues/17) / [#18](https://github.com/spidychoipro/ruffle-3ds/issues/18) AlphaMask and Blend modes are incomplete.

Not goals at original quality: heavy AS3/Stage3D/video/network content, complex vector scenes at 60 fps on an original 3DS, single textures over 1024x1024, and pixel-exact support for every blend/filter. Heavy games that a native 3DS port could run smoothly are optimization targets, not rejected outright.

## Building

The 3DS target is Tier 3 and needs a nightly Rust toolchain with `build-std`. The rest of Ruffle still follows upstream's stable Rust policy.

Requirements:

- devkitPro with `devkitARM`, `libctru`, `3dslink`, `3dsxtool`, and `smdhtool`
- Rust nightly with `rustfmt`
- `cargo-3ds`
- Java on `PATH`, because `ruffle_core` builds both AVM1 and AVM2 player globals
- Python 3 only if regenerating the fixture SWF

Install the Rust side:

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

On Windows, set devkitPro paths for the shell before building:

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

On Linux or macOS, use the paths from your devkitPro install, for example:

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Build the 3DSX:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

Output: `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`.

On Windows, build and package the CIA (this also regenerates the banner/SMDH) from the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File .\frontend-3ds\build-cia.ps1
```

Outputs: `target/armv6k-nintendo-3ds/release/ruffle_3ds.{cia,3dsx,elf,smdh}`.

A host-side check is also available and does not need devkitPro:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

### Azahar emulator

Azahar is the only emulator used for this fork. On Windows its virtual SD card defaults to `%APPDATA%\Azahar\sdmc`. Copy the build there and open the `.3dsx` directly. A `3dsx` warning in the Azahar log is expected. Emulator speed and rendering do not prove real-hardware behavior.

### Windows `ctru-sys` patch

`ctru-sys` 0.5.0 generates empty bindgen bindings when devkitPro paths contain Windows backslashes. This fork patches it locally in `frontend-3ds/vendored/ctru-sys` and applies it through `[patch."https://github.com/rust3ds/ctru-rs"]` in the root `Cargo.toml`. The vendored copy is source-only, carries upstream's zlib notice, and contains no Citro3D code.

## Documentation

- [Frontend README](frontend-3ds/README.md) — implementation details, diagnostics, validation notes
- [Flash structure notes (Korean)](frontend-3ds/docs/flash-structure-ko.md) — SWF tags, AVM1/AVM2, rendering pipeline, offscreen cache, and how they map to 3DS constraints

## Repository layout

- `frontend-3ds` - native 3DS frontend, SD-card browser, render backends, and vendored `ctru-sys` patch
- `core` - upstream Ruffle core, parser, timeline, ActionScript, and player state
- `render` - upstream render traits and null backend
- `video` - upstream video traits and null backend
- `swf` - upstream SWF parser
- `docs` - translated quick-start READMEs

Most of this repository is upstream Ruffle; the fork's own work lives in `frontend-3ds`. Upstream docs still apply to the shared code: [CONTRIBUTING.md](CONTRIBUTING.md), [LICENSE.md](LICENSE.md), and the [Ruffle wiki](https://github.com/ruffle-rs/ruffle/wiki).

## Contributing

Bug reports and requests go to the [Issues tab](https://github.com/spidychoipro/ruffle-3ds/issues). Please include your 3DS model (original/New), firmware, build commit or release tag, whether the `software` workaround was used, the SWF name/source, and what you expected to happen. Attach `run.log` / `gpu_trace.log` when available.

Fixes should target general Flash features, not individual games: if a game breaks, the useful report is which Flash feature it exercises (mask, filter, BitmapData, input keys, storage) so the player can be fixed for every game using it.

This fork follows the upstream [AI tool policy](CONTRIBUTING.md#ai-tool-use-policy); LLM-assisted patches must be labeled and must not dump untested code.

## License

Ruffle is dual-licensed under Apache-2.0 or MIT, at your option. The vendored `ctru-sys` patch is from rust3ds/ctru-rs and remains under its zlib license. See [LICENSE.md](LICENSE.md) for full third-party information.
