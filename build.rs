use std::{env, fs, path::PathBuf, process::Command};

fn main() {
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
