use std::env;
use std::path::{Path, PathBuf};

const CORE_HEADERS: &[(&str, &str)] = &[
    ("fcntl.h", "fcntl.rs"),
    ("unistd.h", "unistd.rs"),
    ("sys/mman.h", "mman.rs"),
    ("sys/shm.h", "shm.rs"),
    ("sys/stat.h", "stat.rs"),
    ("poll.h", "poll.rs"),
    ("time.h", "time.rs"),
    ("errno.h", "errno.rs"),
    ("dirent.h", "dirent.rs"),
    ("futex.h", "futex.rs"),
    ("unit.h", "unit.rs"),
    ("realm.h", "realm.rs"),
    ("channel.h", "channel.rs"),
    ("vbus.h", "vbus.rs"),
    ("vespera/dev/mice.h", "mice.rs"),
    ("vespera/dev/kbd.h", "kbd.rs"),
];

fn base_builder(include_dir: &str) -> bindgen::Builder {
    let allowlist_pattern = format!("{include_dir}/.*");
    bindgen::Builder::default()
        .blocklist_var("errno")
        .blocklist_function(".*errno.*")
        .use_core()
        .ctypes_prefix("core::ffi")
        .clang_arg("-nostdinc")
        .clang_arg(format!("-I{include_dir}"))
        .clang_arg("--target=x86_64-unknown-none")
        .allowlist_file(&allowlist_pattern)
        .derive_default(true)
}

fn resolve_sysroot() -> PathBuf {
    if let Ok(sr) = env::var("VESPERA_SYSROOT") {
        let p = PathBuf::from(sr);
        if p.exists() {
            return p;
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../VesperaSysroot")
        .canonicalize()
        .expect("VESPERA_SYSROOT not found; set VESPERA_SYSROOT or ensure ../VesperaSysroot exists")
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=VESPERA_SYSROOT");

    let sysroot = resolve_sysroot();
    let sysroot_str = sysroot.to_str().expect("non-UTF8 VESPERA_SYSROOT");
    let include_dir = format!("{sysroot_str}/usr/include");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    for (header, out_name) in CORE_HEADERS {
        let header_path = format!("{include_dir}/{header}");
        println!("cargo:rerun-if-changed={header_path}");

        let bindings = base_builder(&include_dir)
            .header(&header_path)
            .generate()
            .unwrap_or_else(|e| panic!("bindgen failed for {header}: {e}"));

        bindings
            .write_to_file(out_dir.join(out_name))
            .unwrap_or_else(|e| panic!("failed to write {out_name}: {e}"));
    }

    if env::var_os("CARGO_FEATURE_WAYLAND").is_some() {
        let wl_client_h = format!("{include_dir}/wayland-client.h");
        let xdg_shell_h = format!("{include_dir}/wayland-protocols/xdg-shell-client-protocol.h");
        println!("cargo:rerun-if-changed={wl_client_h}");
        println!("cargo:rerun-if-changed={xdg_shell_h}");

        let wrapper_src = format!(
            "#include <wayland-client.h>\n#include <wayland-protocols/xdg-shell-client-protocol.h>\n"
        );

        let bindings = base_builder(&include_dir)
            .header_contents("wayland_wrapper.h", &wrapper_src)
            .generate()
            .expect("bindgen failed for wayland-client + xdg-shell");

        bindings
            .write_to_file(out_dir.join("wayland.rs"))
            .expect("failed to write wayland.rs");
    }

    if env::var_os("CARGO_FEATURE_EGL").is_some() {
        let wl_egl_h = format!("{include_dir}/wayland-egl-core.h");
        let egl_h = format!("{include_dir}/EGL/egl.h");
        let eglplatform_h = format!("{include_dir}/EGL/eglplatform.h");
        println!("cargo:rerun-if-changed={wl_egl_h}");
        println!("cargo:rerun-if-changed={egl_h}");
        println!("cargo:rerun-if-changed={eglplatform_h}");

        let wrapper_src = "#define WL_EGL_PLATFORM 1\n#include <wayland-egl-core.h>\n#include <EGL/egl.h>\n";

        let bindings = base_builder(&include_dir)
            .header_contents("egl_wrapper.h", wrapper_src)
            .generate()
            .expect("bindgen failed for wayland-egl + EGL");

        bindings
            .write_to_file(out_dir.join("egl.rs"))
            .expect("failed to write egl.rs");
    }

    println!("cargo:rustc-link-search=native={sysroot_str}/lib");
    println!("cargo:rustc-link-search=native={sysroot_str}/usr/lib");
    if env::var_os("CARGO_FEATURE_WAYLAND").is_some() {
        println!("cargo:rustc-link-lib=dylib=wayland-client");
        println!("cargo:rustc-link-lib=static=wayland-protocols-code");
    }
    if env::var_os("CARGO_FEATURE_EGL").is_some() {
        println!("cargo:rustc-link-lib=dylib=wayland-egl");
        println!("cargo:rustc-link-lib=dylib=EGL");
    }
    println!("cargo:rustc-link-lib=dylib=vesp");
}
