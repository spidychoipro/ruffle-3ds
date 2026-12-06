use std::{env, fs, path::PathBuf, process::Command};

fn run(mut command: Command) {
    let status = command.status().expect("could not launch 3DS build tool");
    assert!(status.success(), "3DS GPU build tool failed: {command:?}");
}

fn main() {
    println!("cargo:rerun-if-changed=src/gpu.c");
    println!("cargo:rerun-if-changed=src/gpu.v.pica");
    println!("cargo:rerun-if-env-changed=DEVKITPRO");
    println!("cargo:rerun-if-env-changed=DEVKITARM");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("horizon") {
        return;
    }
    let pro = PathBuf::from(env::var_os("DEVKITPRO").expect("DEVKITPRO is required"));
    let arm = PathBuf::from(env::var_os("DEVKITARM").expect("DEVKITARM is required"));
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let mut shader = Command::new(pro.join(format!("tools/bin/picasso{suffix}")));
    shader
        .args(["-o"])
        .arg(out.join("gpu.shbin"))
        .arg("src/gpu.v.pica");
    run(shader);
    let bytes = fs::read(out.join("gpu.shbin")).unwrap();
    let values = bytes
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(",");
    fs::write(
        out.join("gpu_shader.h"),
        format!(
            "static const unsigned char gpu_shader[] __attribute__((aligned(4))) = {{{values}}};\n"
        ),
    )
    .unwrap();
    let mut cc = Command::new(arm.join(format!("bin/arm-none-eabi-gcc{suffix}")));
    cc.args(["-c", "src/gpu.c", "-o"])
        .arg(out.join("gpu.o"))
        .args([
            "-O3",
            "-std=gnu11",
            "-march=armv6k",
            "-mtune=mpcore",
            "-mfloat-abi=hard",
            "-mfpu=vfp",
            "-mword-relocations",
            "-ffunction-sections",
            "-fdata-sections",
            "-D__3DS__",
            "-DARM11",
            "-I",
        ])
        .arg(pro.join("libctru/include"))
        .arg("-I")
        .arg(&out);
    run(cc);
    let mut ar = Command::new(arm.join(format!("bin/arm-none-eabi-ar{suffix}")));
    ar.arg("crs")
        .arg(out.join("libruffle_gpu.a"))
        .arg(out.join("gpu.o"));
    run(ar);
    println!("cargo:rustc-link-search=native={}", out.display());
    println!(
        "cargo:rustc-link-search=native={}",
        pro.join("libctru/lib").display()
    );
    println!("cargo:rustc-link-lib=static=ruffle_gpu");
    println!("cargo:rustc-link-lib=static=citro3d");
}
