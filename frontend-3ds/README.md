# Ruffle 3DS frontend

This is an unofficial, experimental Ruffle port. It loads SWFs from
`sdmc:/3ds/ruffle/` at runtime. No game conversion is required, and fixes
target general Flash features rather than individual games.

For install, usage, controls, and the `software` workaround, see the
[root README](../README.md) ([한국어](../docs/README.ko.md)). For how SWF
structure, AVM1/AVM2, and the rendering pipeline map to 3DS constraints, see
[Flash structure notes (Korean)](docs/flash-structure-ko.md).

## Current implementation

- Native 400x240 top-screen game output (aspect-ratio preserving scale) and
  320x240 file selection UI.
- Unicode filenames, directory navigation, and seven readable rows per page.
  The launcher reads only SWF headers and caches per-item info, so scrolling
  long lists no longer re-reads whole files (merged, real-hardware
  verification pending).
- Citro3D accelerates vector-only frames with normal/layer blending.
- Frames with bitmaps, masks, unsupported blending, or more than 65,535 expanded
  vertices fall back to the CPU renderer. GPU allocation/init failure also falls back.
- Keyboard mappings and mouse/touch events are connected; SELECT+START returns
  to the file list. Touch positions/clicks use the bottom screen; L+R also clicks.
- Button remapping UI, automatic game classification, and persistent game profiles
  are not implemented. Current mappings live in `app.rs`. Space/Z/WASD are not
  mapped yet (#21).

Both render paths still have compatibility limitations: gradients are approximated
with mesh vertex colors, software masks/blends are incomplete, bitmap fills are
limited, and offscreen/BitmapData rendering is unsupported. Audio is partially
connected (embedded MP3 decoding/mixing); video, Stage3D, Pixel Bender, network
loading, and persistent Flash saves are not provided here.
Visible output and speed do not establish full gameplay compatibility.

## Known issues

- #24 GPU (Citro3D) path fails on real hardware; the `software` file
  workaround forces CPU rendering. A fix (init logging to `gpu_trace.log`,
  double buffering on, cache-flush normalization, empty-frame sync removal)
  is merged but **not verified on real hardware**.
- #32 No offscreen bitmap cache base (`render_offscreen` returns `None`,
  no `is_filter_supported`/`apply_filter` overrides). Draft implementation
  exists; compile and real-hardware verification pending.
- #31 Filters are approximated/ignored (Blur-heavy games break or slow down).
- #14 White screen with sound only on some SWFs.
- #13 Console freeze right after SWF load on some SWFs.
- #12 Sprites can appear flipped upside down.
- #25 Gradients are vertex-color approximations.
- #26 No device font registered; dynamic text may not appear.
- #21 Space/Z/WASD unmapped; dual-axis input unsupported.
- #22 External file / SharedObject / network backends not connected.
- #33 AVM2 `loadBytes` and network/projector dependencies need graceful
  failure handling.
- #17 AlphaMask, #18 Blend modes incomplete.

## Build and package on Windows

Use the installed Rust nightly/cargo-3ds, devkitARM, libctru/Citro3D, picasso,
bannertool, makerom, LLVM and Java. Set `DEVKITPRO`, `DEVKITARM`,
and the tool/Java directories on PATH as in the root build instructions.

From the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File .\frontend-3ds\build-cia.ps1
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
In game: D-pad/Circle Pad = arrows, A = Enter, B = Escape, X/Y = X/Y keys,
L = Shift, R = Control, touch = mouse, L+R = click.

Developer flags in `sdmc:/3ds/ruffle/`:

- `dev`: enables developer mode; `auto` may name a SWF to launch unattended.
- `diag`: explicitly requests the framebuffer test pattern and waits for A.
  Developer mode alone no longer blocks unattended runs on this prompt.
- `capture`: writes native-size PPMs of launcher and game framebuffers. This is
  diagnostic device output, not a screenshot of the Windows emulator UI.
- `software`: disables Citro3D acceleration for comparison or troubleshooting.
  On real hardware this is currently the known workaround when the GPU path
  fails to start (#24).

Logs go to `run.log`; GPU init steps go to `gpu_trace.log`. Invalid
application-memory readings display `unavailable`.
Do not interpret emulator speed or frame-submit counts as hardware measurements.

## Validation notes

Cross-compilation and Azahar were used for earlier measurements (2026-12-01):
baseline CPU rendering recorded roughly 2-3.6 displays/s in one unattended
run; the vector GPU path reached about 12 displays/s after startup.
Native framebuffer captures verified game output and readable launcher layout.

This is not real-3DS verification or a completed interactive playthrough.
Real-hardware behavior of the latest merged fixes (launcher smoothness, GPU
path), actual button/touch input on hardware, menu return, HOME-menu
appearance, and hardware speed remain unverified until tested on a device.
