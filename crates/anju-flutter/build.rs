use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if let Ok(engine_dir) = env::var("DEP_FLUTTER_ENGINE_ENGINE_DIR") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{engine_dir}");
    }
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/local/lib/anju-wm");
}
