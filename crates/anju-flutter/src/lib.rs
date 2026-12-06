//! Safe Rust wrapper around Flutter Engine's C embedder (`libflutter_engine.so`),
//! designed for Smithay `0.7` (`calloop` main thread + shared `EGLContext` group).

pub mod engine;
pub mod error;
pub mod external_texture;
pub mod gl_surface;
pub mod keyboard;
pub mod platform_channel;
pub mod pointer;
pub mod standard_codec;
pub mod task_runner;

pub use engine::{FlutterEngine, FlutterEngineConfig, FlutterHandles};
pub use error::FlutterError;
pub use external_texture::{
    ExternalTextureDescriptor, ExternalTextureRegistry, TextureOwner, GL_RGBA, GL_RGBA8,
    GL_TEXTURE_2D, GL_TEXTURE_EXTERNAL_OES,
};
pub use gl_surface::{EglContextCallbacks, GlSurfacePool, PresentedFrame};
pub use keyboard::{keys, KeyEvent, KeyEventKind};
pub use platform_channel::{
    ChannelMessage, ClipboardResponder, PlatformEvent, SystemChannelEvent, TextEditingState,
    TextInputController, CHANNEL_KEY_EVENT, CHANNEL_LIFECYCLE, CHANNEL_MOUSE_CURSOR,
    CHANNEL_PLATFORM, CHANNEL_TEXT_INPUT,
};
pub use pointer::{PointerButtons, PointerEvent, PointerPhase, ScrollSignal};
pub use task_runner::{
    engine_current_time_nanos, register_task_runner, FlutterTask, ScheduledTask, TaskQueue,
    TaskReceiver,
};
