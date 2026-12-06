# Ruffle 3DS frontend

This is an unofficial, experimental Ruffle port. It loads SWFs from
`sdmc:/3ds/ruffle/` at runtime. No game conversion is required.

## Current implementation

- Native 400x240 top-screen game output and 320x240 file selection UI.
- Unicode filenames, directory navigation, and seven readable rows per page.
- Citro3D accelerates vector-only frames with normal/layer blending.
- Frames with bitmaps, masks, unsupported blending, or more than 65,535 expanded
  vertices fall back to the CPU renderer. GPU allocation/init failure also falls back.
- Keyboard mappings and mouse/touch events are connected; SELECT+START returns
  to the file list. Touch positions/clicks use the bottom screen; L+R also clicks.
- Button remapping UI, automatic game classification, and persistent game profiles
  are not implemented. Current mappings live in `app.rs`.

Both render paths still have compatibility limitations: gradients are approximated
with mesh vertex colors, software masks/blends are incomplete, bitmap fills are
limited, and offscreen/BitmapData rendering is unsupported. Audio, video, Stage3D,
Pixel Bender, network loading, and persistent Flash saves are not provided here.
Visible output and speed do not establish full gameplay compatibility.

## Build and package on Windows

Use the installed Rust nightly/cargo-3ds, devkitARM, libctru/Citro3D, picasso,
bannertool, makerom, LLVM and Java. Set `DEVKITPRO`, `DEVKITARM`,
and the tool/Java directories on PATH as in the root build instructions.

From the repository root:

```powershell
& ./frontend-3ds/build-cia.ps1
```

The script builds the current sources, regenerates the SMDH and banner from the
existing Ruffle artwork in `dist`, embeds RomFS, packages the CIA, and prints hashes.
Outputs are `target/armv6k-nintendo-3ds/release/ruffle_3ds.{cia,3dsx,elf,smdh}`.
`-SkipBuild` is only for an ELF newer than the frontend source files.
The cargo-3ds metadata also points to `dist/icon.png`, avoiding its default icon.
Code compression is disabled in the RSF for quick iteration; this increases the
CIA size without changing decompressed memory use.
No existing installed title or save data is deleted by this script.

## Normal use and diagnostics

Normal startup always shows the file list and ignores an old `auto` file.
Controls: D-pad select, A open/run, B parent folder, L/R page, X refresh,
START exit from the browser. SELECT+START returns from a game.

Developer flags in `sdmc:/3ds/ruffle/`:

- `dev`: enables developer mode; `auto` may name a SWF to launch unattended.
- `diag`: explicitly requests the framebuffer test pattern and waits for A.
  Developer mode alone no longer blocks unattended runs on this prompt.
- `capture`: writes native-size PPMs of launcher and game framebuffers. This is
  diagnostic device output, not a screenshot of the Windows emulator UI.
- `software`: disables Citro3D acceleration for comparison or troubleshooting.

Logs go to `run.log`; invalid application-memory readings display `unavailable`.
Do not interpret emulator speed or frame-submit counts as hardware measurements.

## Validation on 2026-12-01

Cross-compilation and the installed Azahar 2127.1 were used. In an unattended
Gohyang Mandu intro run, baseline CPU rendering recorded roughly 2-3.6 displays/s;
the vector GPU path reached about 12 displays/s with sim/real near 1.0 after startup.
Native framebuffer captures verified the game output and readable launcher layout.
This is not real-3DS verification or a completed interactive playthrough.
The Windows UI-control helper was unavailable, so actual button/touch input,
menu-return, HOME-menu appearance and hardware speed remain unverified.
