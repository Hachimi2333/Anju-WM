//! Platform Channel bridge connecting `AnjuState` to the embedded Flutter desktop shell.

pub mod dispatcher;
pub mod emitter;

pub use dispatcher::dispatch_platform_event;
