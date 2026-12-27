use std::{env, fs, path::PathBuf, process::Command};

fn windows_resources() {
    for suffix in ["ico", "rc", "manifest"] {
        println!("cargo:rerun-if-changed=packaging/kotya.{suffix}");
    }
    let obj = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("kotya-res.o");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    let status =
        Command::new(env::var_os("WINDRES").unwrap_or_else(|| "x86_64-w64-mingw32-windres".into()))
            .args(["-O", "coff", "packaging/kotya.rc"])
            .arg(format!("-DKOTYA_VERSION={numbers},0"))
            .arg(format!("-DKOTYA_VERSION_STR={version}"))
            .arg(&obj)
            .status()
            .expect("MinGW windres is required for the Windows icon and manifest");
    assert!(status.success(), "Windows resource compilation failed");
    println!("cargo:rustc-link-arg={}", obj.display());
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-env-changed=WINDRES");
        windows_resources();
        return;
    }
    println!("cargo:rerun-if-changed=kwin");
    println!("cargo:rerun-if-changed=CMakeLists.txt");
    if env::var_os("CARGO_FEATURE_PLASMA").is_none() {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let build = out.join("bridge");
    for step in [
        Command::new("cmake")
            .args(["-S", ".", "-B"])
            .arg(&build)
            .arg("-DCMAKE_BUILD_TYPE=Release"),
        Command::new("cmake")
            .arg("--build")
            .arg(&build)
            .args(["--target", "kotyapointer"]),
    ] {
        assert!(
            step.status()
                .expect("CMake is required for Plasma")
                .success(),
            "Building the Plasma adapter failed. For X11 only, use --no-default-features"
        );
    }
    let config = fs::read_to_string(build.join("kwin-config")).unwrap();
    println!("cargo:rerun-if-changed={config}");
    let version = fs::read_to_string(build.join("kwin-version")).unwrap();
    println!("cargo:rustc-env=KOTYA_KWIN_VERSION={version}");
}
