//! Embeds runtime rpath hints for `libflutter_engine.so` so both development
//! builds on the VM and `/usr/local/bin/anju-wm` resolve the engine cleanly.

use std::env;

fn main() {
    println!("cargo:rerun-if-env-changed=ANJU_FLUTTER_ENGINE_DIR");

    if let Ok(engine_dir) = env::var("DEP_FLUTTER_ENGINE_ENGINE_DIR") {
        if !engine_dir.is_empty() {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{engine_dir}");
        }
    } else if let Ok(engine_dir) = env::var("ANJU_FLUTTER_ENGINE_DIR") {
        if !engine_dir.is_empty() {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{engine_dir}");
        }
    }

    // Standard installation directory created by `scripts/vm-install.sh`.
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/local/lib/anju-wm");
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/../lib/anju-wm");
}
