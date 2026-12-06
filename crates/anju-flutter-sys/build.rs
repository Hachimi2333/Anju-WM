use std::env;
use std::path::{Path, PathBuf};

const DEFAULT_SEARCH_DIRS: &[&str] = &[
    "/opt/anju-flutter-engine/release",
    "/opt/anju-flutter-engine/debug",
    "/usr/local/lib/anju-wm",
];

fn locate_engine_dir() -> PathBuf {
    if let Ok(raw) = env::var("ANJU_FLUTTER_ENGINE_DIR") {
        let dir = PathBuf::from(&raw);
        let header = dir.join("embedder.h");
        if header.is_file() {
            return dir;
        }
        panic!(
            "ANJU_FLUTTER_ENGINE_DIR is set to '{raw}', but '{}' was not found",
            header.display()
        );
    }

    for candidate in DEFAULT_SEARCH_DIRS {
        let dir = Path::new(candidate);
        if dir.join("embedder.h").is_file() {
            return dir.to_path_buf();
        }
    }

    panic!(
        "Could not locate Flutter Engine embedder.h. Set ANJU_FLUTTER_ENGINE_DIR or install \
         embedder artifacts in one of: {}",
        DEFAULT_SEARCH_DIRS.join(", ")
    );
}

fn main() {
    println!("cargo:rerun-if-env-changed=ANJU_FLUTTER_ENGINE_DIR");
    println!("cargo:rerun-if-changed=build.rs");

    let engine_dir = locate_engine_dir();
    let header_path = engine_dir.join("embedder.h");
    println!("cargo:rerun-if-changed={}", header_path.display());

    // Expose engine directory to dependent build scripts via DEP_FLUTTER_ENGINE_ENGINE_DIR.
    println!("cargo:engine_dir={}", engine_dir.display());
    println!("cargo:rustc-link-search=native={}", engine_dir.display());
    println!("cargo:rustc-link-lib=dylib=flutter_engine");

    // Ensure linkable targets (including unit tests) of this crate can locate libflutter_engine.so.
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", engine_dir.display());
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/local/lib/anju-wm");

    let bindings = bindgen::Builder::default()
        .header(header_path.to_string_lossy())
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate_comments(false)
        .allowlist_type("Flutter.*")
        .allowlist_function("Flutter.*")
        .allowlist_var("FLUTTER_.*")
        .allowlist_var("kFlutter.*")
        .derive_debug(true)
        .derive_default(true)
        .generate()
        .unwrap_or_else(|err| {
            panic!(
                "Failed to generate bindgen bindings for {}: {err}",
                header_path.display()
            )
        });

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set by Cargo"));
    let out_path = out_dir.join("embedder.rs");
    bindings
        .write_to_file(&out_path)
        .unwrap_or_else(|err| panic!("Failed to write {}: {err}", out_path.display()));
}
