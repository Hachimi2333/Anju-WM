//! Thread-safe external OpenGL texture registry for rendering Wayland / XWayland
//! client surfaces inside Flutter `Texture(textureId: ...)` widgets.

use std::any::Any;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, RwLock};

use anju_flutter_sys as sys;
use tracing::{trace, warn};

/// OpenGL 2D texture target (`GL_TEXTURE_2D`).
pub const GL_TEXTURE_2D: u32 = 0x0DE1;

/// OpenGL external OES texture target (`GL_TEXTURE_EXTERNAL_OES`).
pub const GL_TEXTURE_EXTERNAL_OES: u32 = 0x8D65;

/// OpenGL sized RGBA8 internal format (`GL_RGBA8`).
pub const GL_RGBA8: u32 = 0x8058;

/// OpenGL unsized RGBA format (`GL_RGBA`).
pub const GL_RGBA: u32 = 0x1908;

/// Opaque type-erased owner kept alive until Flutter invokes the texture's
/// `destruction_callback` after sampling completes on the raster thread.
pub type TextureOwner = Arc<dyn Any + Send + Sync>;

/// OpenGL texture parameters published to Flutter for a single external texture ID.
#[derive(Clone)]
pub struct ExternalTextureDescriptor {
    /// Texture target (`GL_TEXTURE_2D` or `GL_TEXTURE_EXTERNAL_OES`).
    pub gl_target: u32,
    /// OpenGL texture object name (`GLuint`) in the shared EGL context group.
    pub gl_name: u32,
    /// OpenGL sized internal format (typically `GL_RGBA8`).
    pub format: u32,
    /// Texture width in physical pixels.
    pub width: usize,
    /// Texture height in physical pixels.
    pub height: usize,
    /// Optional ref-counted owner (for example a wrapped Smithay `GlesTexture`)
    /// retained until Flutter finishes sampling this frame.
    pub owner: Option<TextureOwner>,
}

impl std::fmt::Debug for ExternalTextureDescriptor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExternalTextureDescriptor")
            .field("gl_target", &format_args!("0x{:04X}", self.gl_target))
            .field("gl_name", &self.gl_name)
            .field("format", &format_args!("0x{:04X}", self.format))
            .field("width", &self.width)
            .field("height", &self.height)
            .field("has_owner", &self.owner.is_some())
            .finish()
    }
}

impl PartialEq for ExternalTextureDescriptor {
    fn eq(&self, other: &Self) -> bool {
        self.gl_target == other.gl_target
            && self.gl_name == other.gl_name
            && self.format == other.format
            && self.width == other.width
            && self.height == other.height
    }
}

impl Eq for ExternalTextureDescriptor {}

impl ExternalTextureDescriptor {
    /// Create a new descriptor without a retained owner handle.
    #[must_use]
    pub const fn new(
        gl_target: u32,
        gl_name: u32,
        format: u32,
        width: usize,
        height: usize,
    ) -> Self {
        Self {
            gl_target,
            gl_name,
            format,
            width,
            height,
            owner: None,
        }
    }

    /// Attach a ref-counted resource owner to keep alive until Flutter drops the frame.
    #[must_use]
    pub fn with_owner(mut self, owner: TextureOwner) -> Self {
        self.owner = Some(owner);
        self
    }

    /// Returns `true` when the texture has a valid GL name and non-zero extent.
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.gl_name != 0 && self.width > 0 && self.height > 0
    }
}

#[derive(Debug, Default)]
struct TextureEntry {
    descriptor: Option<ExternalTextureDescriptor>,
}

/// Concurrent map of Flutter external texture IDs to their latest GL texture descriptors.
///
/// The compositor writes descriptors from the main Wayland thread, while Flutter's raster
/// thread reads them inside `gl_external_texture_frame_callback`.
#[derive(Debug, Default)]
pub struct ExternalTextureRegistry {
    entries: RwLock<HashMap<i64, TextureEntry>>,
}

impl ExternalTextureRegistry {
    /// Create an empty external texture registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a texture ID before frames are uploaded for it.
    pub fn register(&self, texture_id: i64) {
        let mut guard = self
            .entries
            .write()
            .unwrap_or_else(|poison| poison.into_inner());
        guard.entry(texture_id).or_default();
        trace!(texture_id, "registered external texture slot");
    }

    /// Update the GL texture backing `texture_id` (registering the ID if needed).
    pub fn update(&self, texture_id: i64, descriptor: ExternalTextureDescriptor) {
        let mut guard = self
            .entries
            .write()
            .unwrap_or_else(|poison| poison.into_inner());
        guard.insert(
            texture_id,
            TextureEntry {
                descriptor: Some(descriptor),
            },
        );
    }

    /// Remove `texture_id` from the registry.
    pub fn unregister(&self, texture_id: i64) -> Option<ExternalTextureDescriptor> {
        let mut guard = self
            .entries
            .write()
            .unwrap_or_else(|poison| poison.into_inner());
        guard.remove(&texture_id).and_then(|entry| entry.descriptor)
    }

    /// Clone the current descriptor for `texture_id`, if registered and populated.
    #[must_use]
    pub fn lookup(&self, texture_id: i64) -> Option<ExternalTextureDescriptor> {
        let guard = self
            .entries
            .read()
            .unwrap_or_else(|poison| poison.into_inner());
        guard
            .get(&texture_id)
            .and_then(|entry| entry.descriptor.clone())
    }

    /// Returns `true` if `texture_id` is currently registered.
    #[must_use]
    pub fn is_registered(&self, texture_id: i64) -> bool {
        let guard = self
            .entries
            .read()
            .unwrap_or_else(|poison| poison.into_inner());
        guard.contains_key(&texture_id)
    }

    /// Number of currently registered external texture slots.
    #[must_use]
    pub fn len(&self) -> usize {
        let guard = self
            .entries
            .read()
            .unwrap_or_else(|poison| poison.into_inner());
        guard.len()
    }

    /// Returns `true` when no external textures are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Clear all registered external texture descriptors.
    pub fn clear(&self) {
        let mut guard = self
            .entries
            .write()
            .unwrap_or_else(|poison| poison.into_inner());
        guard.clear();
    }

    /// Populate `texture_out` for Flutter's `gl_external_texture_frame_callback`.
    ///
    /// Returns `true` when a valid texture was written into `texture_out`.
    ///
    /// # Safety
    /// `texture_out` must be a valid, writable pointer provided by `libflutter_engine.so`.
    pub(crate) unsafe fn populate_flutter_texture(
        &self,
        texture_id: i64,
        requested_width: usize,
        requested_height: usize,
        texture_out: *mut sys::FlutterOpenGLTexture,
    ) -> bool {
        if texture_out.is_null() {
            warn!(
                texture_id,
                "Flutter passed null FlutterOpenGLTexture output pointer"
            );
            return false;
        }

        // Clone the descriptor and release the RwLock before touching raw FFI pointers.
        let Some(desc) = self.lookup(texture_id) else {
            trace!(
                texture_id,
                requested_width,
                requested_height,
                "external texture frame requested before descriptor was uploaded"
            );
            return false;
        };

        if !desc.is_valid() {
            warn!(
                texture_id,
                ?desc,
                "ignoring invalid external texture descriptor with zero name or dimensions"
            );
            return false;
        }

        let (user_data, destruction_callback): (*mut c_void, sys::VoidCallback) =
            if let Some(owner) = desc.owner {
                let boxed = Box::new(owner);
                (
                    Box::into_raw(boxed).cast::<c_void>(),
                    Some(release_texture_owner),
                )
            } else {
                (std::ptr::null_mut(), None)
            };

        // SAFETY: `texture_out` was verified non-null and is exclusively owned by this
        // callback invocation per Flutter's embedder.h contract.
        unsafe {
            (*texture_out).target = desc.gl_target;
            (*texture_out).name = desc.gl_name;
            (*texture_out).format = desc.format;
            (*texture_out).user_data = user_data;
            (*texture_out).destruction_callback = destruction_callback;
            (*texture_out).width = desc.width;
            (*texture_out).height = desc.height;
        }

        true
    }
}

/// Drops the `Box<TextureOwner>` stored in `FlutterOpenGLTexture.user_data`.
///
/// # Safety
/// `user_data` must have been produced by `Box::into_raw(Box::new(owner))` in
/// [`ExternalTextureRegistry::populate_flutter_texture`] and is invoked at most once.
unsafe extern "C" fn release_texture_owner(user_data: *mut c_void) {
    if !user_data.is_null() {
        // SAFETY: Reconstructs the exact Box created in `populate_flutter_texture`.
        unsafe {
            drop(Box::from_raw(user_data.cast::<TextureOwner>()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct DropFlag(Arc<AtomicBool>);

    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn register_update_lookup_and_unregister() {
        let registry = ExternalTextureRegistry::new();
        assert!(registry.is_empty());

        registry.register(42);
        assert!(registry.is_registered(42));
        assert!(registry.lookup(42).is_none());

        let desc = ExternalTextureDescriptor::new(GL_TEXTURE_2D, 7, GL_RGBA8, 800, 600);
        registry.update(42, desc.clone());
        assert_eq!(registry.lookup(42), Some(desc.clone()));
        assert_eq!(registry.len(), 1);

        let removed = registry.unregister(42);
        assert_eq!(removed, Some(desc));
        assert!(registry.is_empty());
    }

    #[test]
    fn populate_flutter_texture_retains_owner_until_destruction_callback() {
        let registry = ExternalTextureRegistry::new();
        let dropped = Arc::new(AtomicBool::new(false));
        let owner: TextureOwner = Arc::new(DropFlag(Arc::clone(&dropped)));

        let desc = ExternalTextureDescriptor::new(GL_TEXTURE_EXTERNAL_OES, 99, GL_RGBA8, 1280, 720)
            .with_owner(owner);
        registry.update(10, desc);

        let mut out = sys::FlutterOpenGLTexture::default();
        let ok = unsafe { registry.populate_flutter_texture(10, 1280, 720, &mut out) };
        assert!(ok);
        assert_eq!(out.target, GL_TEXTURE_EXTERNAL_OES);
        assert_eq!(out.name, 99);
        assert_eq!(out.format, GL_RGBA8);
        assert_eq!(out.width, 1280);
        assert_eq!(out.height, 720);
        assert!(!out.user_data.is_null());

        // Removing the entry from the registry must NOT drop the owner while Flutter holds it.
        registry.unregister(10);
        assert!(!dropped.load(Ordering::SeqCst));

        // Invoking Flutter's destruction_callback releases the final Arc reference.
        let cb = out
            .destruction_callback
            .expect("destruction callback should be set");
        unsafe { cb(out.user_data) };
        assert!(dropped.load(Ordering::SeqCst));
    }

    #[test]
    fn invalid_descriptor_returns_false() {
        let registry = ExternalTextureRegistry::new();
        registry.update(
            1,
            ExternalTextureDescriptor::new(GL_TEXTURE_2D, 0, GL_RGBA8, 100, 100),
        );
        let mut out = sys::FlutterOpenGLTexture::default();
        assert!(!unsafe { registry.populate_flutter_texture(1, 100, 100, &mut out) });
    }
}
