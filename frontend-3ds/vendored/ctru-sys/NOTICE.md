# Vendored `ctru-sys`

This directory is a minimal copy of `ctru-sys` 0.5.0 from
<https://github.com/rust3ds/ctru-rs> at commit `9279f080`. It is used only as a
Cargo patch for the 3DS frontend.

The upstream crate is licensed under the zlib license. The only local change is
in `build.rs`: devkitPro paths are normalized to forward slashes before being
passed to bindgen and GCC, and bindgen allowlist patterns use generic regexes.
Without this, cross-compiling from Windows generates empty bindings because
absolute paths contain backslashes.
