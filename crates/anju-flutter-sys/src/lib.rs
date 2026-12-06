//! Raw FFI bindings to Flutter Engine's `embedder.h`.
//!
//! Bindings are generated at build time by `bindgen` against the installed
//! `embedder.h` matching `libflutter_engine.so`.

#[allow(
    non_upper_case_globals,
    non_camel_case_types,
    non_snake_case,
    dead_code,
    improper_ctypes,
    unsafe_op_in_unsafe_fn,
    clippy::all
)]
mod bindings {
    include!(concat!(env!("OUT_DIR"), "/embedder.rs"));
}

pub use bindings::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn engine_version_and_struct_sizes_are_valid() {
        const { assert!(FLUTTER_ENGINE_VERSION >= 1) };
        assert!(size_of::<FlutterProjectArgs>() > 0);
        assert!(size_of::<FlutterRendererConfig>() > 0);
        assert!(size_of::<FlutterOpenGLRendererConfig>() > 0);
        assert!(size_of::<FlutterWindowMetricsEvent>() > 0);
        assert!(size_of::<FlutterPointerEvent>() > 0);
        assert!(size_of::<FlutterKeyEvent>() > 0);
    }

    #[test]
    fn engine_clock_is_callable() {
        let now = unsafe { FlutterEngineGetCurrentTime() };
        assert!(now > 0);
    }
}
