use std::env;
use std::path::{Path, PathBuf};

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("vespera-build must live under <workspace>/crates/vespera-build")
        .to_path_buf()
}

pub fn resolve_sysroot() -> PathBuf {
    if let Ok(sr) = env::var("VESPERA_SYSROOT") {
        let p = PathBuf::from(sr);
        if p.exists() {
            return p;
        }
    }
    workspace_root()
        .join("../VesperaSysroot")
        .canonicalize()
        .expect("VESPERA_SYSROOT not found; set VESPERA_SYSROOT")
}

pub fn slint_config() -> slint_build::CompilerConfiguration {
    let ui_dir = workspace_root().join("crates/vespera-ui");
    assert!(
        ui_dir.exists(),
        "crates/vespera-ui not found at {}",
        ui_dir.display()
    );

    slint_build::CompilerConfiguration::new()
        .with_library_paths([("vespera-ui".to_string(), ui_dir)].into())
}

pub fn link_vespera_app() {
    println!("cargo:rerun-if-env-changed=VESPERA_SYSROOT");
    let sysroot = resolve_sysroot();
    let sysroot_str = sysroot.to_str().expect("non-UTF8 VESPERA_SYSROOT");

    println!("cargo:rustc-link-arg=-e");
    println!("cargo:rustc-link-arg=_start");
    println!("cargo:rustc-link-arg={sysroot_str}/usr/lib/crt0.o");
    println!("cargo:rustc-link-arg=-dynamic-linker=/lib/ld-vespera.so");
    println!("cargo:rustc-link-search=native={sysroot_str}/lib");
    println!("cargo:rustc-link-search=native={sysroot_str}/usr/lib");
    println!("cargo:rustc-link-lib=dylib=vesp");
}

/// One-line build.rs helper for VesperaOS Slint apps: compiles the given `.slint`
/// entry file with the shared `vespera-ui` library path and configures VesperaOS linking.
pub fn setup_slint_app(slint_entry: impl AsRef<Path>) {
    slint_build::compile_with_config(slint_entry, slint_config())
        .expect("Slint compilation failed");
    link_vespera_app();
}
