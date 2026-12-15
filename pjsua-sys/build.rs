//! Locates pjproject through pkg-config and generates bindings for pjsua.
//!
//! Search order:
//!   1. `PJPROJECT_DIR` (an install prefix containing lib/pkgconfig)
//!   2. `<workspace>/.deps/pjproject` (created by scripts/build-pjproject.sh)
//!   3. the regular pkg-config search path (a system-wide install)
use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=wrapper.h");
    println!("cargo:rerun-if-env-changed=PJPROJECT_DIR");

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut prefixes: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = env::var("PJPROJECT_DIR") {
        prefixes.push(PathBuf::from(dir));
    }
    prefixes.push(manifest.join("../.deps/pjproject"));

    let mut pc_path: Vec<String> = prefixes
        .iter()
        .map(|p| p.join("lib/pkgconfig"))
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    if let Ok(existing) = env::var("PKG_CONFIG_PATH") {
        pc_path.push(existing);
    }
    // SAFETY: build scripts are single threaded.
    unsafe { env::set_var("PKG_CONFIG_PATH", pc_path.join(":")) };

    let lib = pkg_config::Config::new()
        .atleast_version("2.13")
        .statik(true)
        .probe("libpjproject")
        .expect(
            "pjproject not found. Run scripts/build-pjproject.sh, install pjproject \
             system-wide, or set PJPROJECT_DIR to an install prefix.",
        );

    let mut builder = bindgen::Builder::default()
        .header("wrapper.h")
        .allowlist_function("pj_.*|pjsua_.*|pjsip_.*|pjmedia_.*|pjnath_.*")
        .allowlist_type("pj_.*|pjsua_.*|pjsip_.*|pjmedia_.*")
        .allowlist_var("PJ_.*|PJSUA_.*|PJSIP_.*|PJMEDIA_.*|pjsip_sip_cfg_var")
        .derive_default(true)
        .layout_tests(false)
        .generate_comments(false)
        .prepend_enum_name(false)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()));
    for inc in &lib.include_paths {
        builder = builder.clang_arg(format!("-I{}", inc.display()));
    }
    for (k, v) in &lib.defines {
        builder = builder.clang_arg(match v {
            Some(v) => format!("-D{k}={v}"),
            None => format!("-D{k}"),
        });
    }

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    builder
        .generate()
        .expect("bindgen failed on pjsua.h")
        .write_to_file(out.join("bindings.rs"))
        .unwrap();
}
