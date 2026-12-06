//! Wayland clipboard (`wl_data_device`) and primary selection (`zwp_primary_selection_v1`)
//! handlers bridged with XWayland and Flutter's `Clipboard` channel.

use std::io::Write;
use std::os::unix::io::OwnedFd;

use smithay::input::Seat;
use smithay::wayland::selection::data_device::{
    ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
};
use smithay::wayland::selection::primary_selection::{
    PrimarySelectionHandler, PrimarySelectionState,
};
use smithay::wayland::selection::{SelectionHandler, SelectionSource, SelectionTarget};
use tracing::debug;

use crate::state::AnjuState;

impl SelectionHandler for AnjuState {
    type SelectionUserData = ();

    fn new_selection(
        &mut self,
        ty: SelectionTarget,
        source: Option<SelectionSource>,
        _seat: Seat<Self>,
    ) {
        if let Some(xwm) = self.x11_wm.as_mut() {
            if let Some(ref offer) = source {
                let mime_types = offer.mime_types();
                if let Err(err) = xwm.new_selection(ty, Some(mime_types)) {
                    debug!(error = ?err, "failed to sync Wayland selection to XWayland");
                }
            } else {
                let _ = xwm.new_selection(ty, None);
            }
        }
    }

    fn send_selection(
        &mut self,
        ty: SelectionTarget,
        mime_type: String,
        fd: OwnedFd,
        _seat: Seat<Self>,
        _user_data: &Self::SelectionUserData,
    ) {
        if ty == SelectionTarget::Clipboard && mime_type.starts_with("text/") {
            if let Some(text) = self.clipboard_text.as_deref() {
                let mut file = std::fs::File::from(fd);
                let _ = file.write_all(text.as_bytes());
                return;
            }
        }

        if let Some(xwm) = self.x11_wm.as_mut() {
            if let Err(err) = xwm.send_selection(ty, mime_type, fd, self.loop_handle.clone()) {
                debug!(error = ?err, "failed to request X11 selection payload");
            }
        }
    }
}

impl DataDeviceHandler for AnjuState {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for AnjuState {}
impl ServerDndGrabHandler for AnjuState {}

impl PrimarySelectionHandler for AnjuState {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.primary_selection_state
    }
}
