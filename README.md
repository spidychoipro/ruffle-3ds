# Ruffle 3DS

This is [`spidychoipro/ruffle-3ds`](https://github.com/spidychoipro/ruffle-3ds), a fork of [Ruffle](https://github.com/ruffle-rs/ruffle) for experimenting with a native Nintendo 3DS frontend. It is not an official Ruffle release.

[English](README.md) · [한국어](docs/README.ko.md) · [日本語](docs/README.ja.md) · [Español](docs/README.es.md) · [Português (BR)](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md)

Bug reports and requests go to the [Issues tab](https://github.com/spidychoipro/ruffle-3ds/issues). Please include your 3DS model, firmware, `.3dsx` build commit, the SWF source, and what you expected to happen.

## Status

This fork is at the **core-integration milestone**, not a playable Flash port.

Verified by compilation:

- A `ruffle_3ds.3dsx` cross-compiles with `cargo-3ds`.
- Host `cargo check` and `cargo fmt --check` pass.

Implemented in the code; launch-verified on Azahar 2127.0.1, but not visually inspected or run on hardware:

- The app shows a text-based tile grid inspired by the homebrew launcher on the bottom screen and file details on the top screen, reading `.swf` files from `sdmc:/3ds/ruffle/`.
- Selecting a file reads it from the SD card, parses it with `ruffle_core`, builds a player with null backends, advances frames, and prints loop timing and application memory on the top screen.
- The upstream parser, timeline, ActionScript, and backend abstractions are reused with no broad changes to `core`.

What does **not** work yet:

- No visible SWF output. The renderer is the upstream `NullRenderer`, so `submit_frame` discards commands.
- No audio, video decode, filesystem persistence, networking, Stage3D, filters, or PixelBender.
- No Citro3D renderer. Only `libctru` is linked at this stage.
- No hardware result or visual confirmation is claimed. Azahar only proves the `.3dsx` boots and stays alive; build success is not runtime verification.
- No compatibility claim is made for arbitrary Flash games. AVM2 cannot be turned off through a feature flag.

The first target is New 3DS / New 2DS XL. Older models are not the priority for the first usable renderer.

## Install and run

Create this folder on the SD card:

```text
sdmc:/3ds/ruffle/
```

Copy your own `.swf` files there. For a tiny original fixture, run:

```sh
python frontend-3ds/fixtures/generate_tiny_swf.py
```

and copy `frontend-3ds/fixtures/tiny.swf` to `sdmc:/3ds/ruffle/`. The generated file is SWF 6, 400x240, 12 fps, 1 frame, and `ruffle_scanner execute-report` parses and completes it on the host.

Build `ruffle_3ds.3dsx` as described below, copy it to the SD card, then launch it with the homebrew launcher. Send it over the network with:

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

### Azahar emulator

Azahar is the only emulator used for this fork. On Windows its virtual SD card defaults to `%APPDATA%\Azahar\sdmc`. Copy the build there and open the `.3dsx` directly:

```powershell
$copy = "$env:APPDATA\Azahar\sdmc\3ds"
New-Item -ItemType Directory -Force -Path "$copy\ruffle" | Out-Null
Copy-Item target\armv6k-nintendo-3ds\release\ruffle_3ds.3dsx "$copy\ruffle_3ds.3dsx"
Copy-Item target\armv6k-nintendo-3ds\release\ruffle_3ds.smdh "$copy\ruffle_3ds.smdh"
Copy-Item frontend-3ds\fixtures\tiny.swf "$copy\ruffle\tiny.swf"
& 'C:\Program Files\Azahar\azahar.exe' "$copy\ruffle_3ds.3dsx"
```

A `3dsx` warning in the Azahar log is expected. The window title should become `Azahar ... | ruffle_3ds`.

Controls:

- D-Pad / Circle Pad: move the selection
- A: run the selected SWF
- B / L: previous page; B also returns from a run
- R: next page
- X: refresh the SWF list
- START: exit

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

Build:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

The output is `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`.

A host-side check is also available and does not need devkitPro:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

### Windows `ctru-sys` patch

`ctru-sys` 0.5.0 generates empty bindgen bindings when devkitPro paths contain Windows backslashes. This fork patches it locally in `frontend-3ds/vendored/ctru-sys` and applies it through `[patch."https://github.com/rust3ds/ctru-rs"]` in the root `Cargo.toml`. The vendored copy is source-only, carries upstream's zlib notice, and contains no Citro3D code.

## Repository layout

- `frontend-3ds` - native 3DS frontend, SD-card browser, null backends, and vendored `ctru-sys` patch
- `core` - upstream Ruffle core, parser, timeline, ActionScript, and player state
- `render` - upstream render traits and null backend
- `video` - upstream video traits and null backend
- `swf` - upstream SWF parser
- `docs` - translated quick-start READMEs

Upstream Ruffle docs still apply to the shared code: [CONTRIBUTING.md](CONTRIBUTING.md), [LICENSE.md](LICENSE.md), and the [Ruffle wiki](https://github.com/ruffle-rs/ruffle/wiki).

## Contributing

Issues are enabled in this fork: [open an issue](https://github.com/spidychoipro/ruffle-3ds/issues/new). Please keep reports specific and include build and runtime details. This fork follows the upstream [AI tool policy](CONTRIBUTING.md#ai-tool-use-policy); LLM-assisted patches must be labeled and must not dump untested code.

## License

Ruffle is dual-licensed under Apache-2.0 or MIT, at your option. The vendored `ctru-sys` patch is from rust3ds/ctru-rs and remains under its zlib license. See [LICENSE.md](LICENSE.md) for full third-party information.
