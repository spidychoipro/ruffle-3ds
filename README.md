# Ruffle 3DS

This is [`spidychoipro/ruffle-3ds`](https://github.com/spidychoipro/ruffle-3ds), a fork of [Ruffle](https://github.com/ruffle-rs/ruffle) for experimenting with a native Nintendo 3DS frontend. It is not an official Ruffle release.

[English](README.md) · [한국어](docs/README.ko.md) · [日本語](docs/README.ja.md) · [Español](docs/README.es.md) · [Português (BR)](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md)

Bug reports and requests go to the [Issues tab](https://github.com/spidychoipro/ruffle-3ds/issues). Please include your 3DS model, firmware, `.3dsx` build commit, the SWF source, and what you expected to happen.

## Status

The experimental frontend now draws SWFs with a Citro3D vector path and a software
fallback. It has a native-size Unicode file browser, touch/mouse input, and button
mapping. Normal startup opens the file browser. Full Flash compatibility, audio,
video, and persistent game saves are not implemented.

See [the frontend README](frontend-3ds/README.md) for current limitations,
reproducible CIA packaging, controls, diagnostics and verification results.
Azahar measurements are not real-hardware validation.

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

Controls and diagnostic flags are documented in
[the frontend README](frontend-3ds/README.md). An `auto` file is honored only with
the explicit `dev` flag; normal startup always shows the browser.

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

- `frontend-3ds` - native 3DS frontend, SD-card browser, render backends, and vendored `ctru-sys` patch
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
