//! Pointer, scroll, interactive move/resize grab, keyboard, and global shortcut
//! dispatch methods on [`crate::state::AnjuState`].

use anju_flutter::{PointerButtons, PointerEvent, PointerPhase};
use anju_protocol::{SnapPreviewState, SnapZone};
use smithay::backend::input::{Axis, ButtonState, KeyState};
use smithay::desktop::utils::under_from_surface_tree;
use smithay::desktop::WindowSurfaceType;
use smithay::input::keyboard::{FilterResult, Keycode, ModifiersState};
use smithay::input::pointer::{AxisFrame, ButtonEvent, MotionEvent};
use smithay::utils::{Logical, Point, SERIAL_COUNTER};
use tracing::debug;

use crate::bridge::emitter;
use crate::input::{
    forward_key_to_flutter, GlobalShortcut, HitTarget, InputRouter, ModifierFlags, PopupEntry,
};
use crate::state::AnjuState;

// Linux evdev mouse button constants (`<linux/input-event-codes.h>`).
pub const BTN_LEFT: u32 = 0x110;
pub const BTN_RIGHT: u32 = 0x111;
pub const BTN_MIDDLE: u32 = 0x112;
pub const BTN_SIDE: u32 = 0x113;
pub const BTN_EXTRA: u32 = 0x114;

impl AnjuState {
    /// Advances an active native interactive move or resize grab.
    pub fn advance_interactive_grab(&mut self, pointer_x: f64, pointer_y: f64) {
        let Some(update) = self
            .input_router
            .update_grab(&mut self.wm, pointer_x, pointer_y)
        else {
            return;
        };
        self.configure_window(update.window_id);
        emitter::emit_windows(self);
        if let Some(preview) = update.snap_preview {
            emitter::emit_snap_preview(self, preview);
        }
    }

    /// Commits and clears an active interactive move or resize grab.
    pub fn finish_interactive_grab(&mut self) {
        let Some((window_id, had_snap)) = self.input_router.end_grab(&mut self.wm) else {
            return;
        };
        self.configure_window(window_id);
        emitter::emit_windows(self);
        if had_snap {
            emitter::emit_snap_preview(
                self,
                SnapPreviewState {
                    zone: SnapZone::None,
                    rect: None,
                },
            );
        }
    }

    /// Processes logical pointer motion from Winit or libinput.
    pub fn handle_pointer_motion(&mut self, logical_x: f64, logical_y: f64, time_msec: u32) {
        let (out_w, out_h) = self.wm.output_size();
        let x = logical_x.clamp(0.0, f64::from(out_w - 1));
        let y = logical_y.clamp(0.0, f64::from(out_h - 1));
        self.input_router.pointer_x = x;
        self.input_router.pointer_y = y;
        self.needs_redraw = true;

        if self.input_router.grab.is_some() {
            self.advance_interactive_grab(x, y);
            return;
        }

        let popup_entries: Vec<PopupEntry> = self.popups.iter().map(|p| p.entry.clone()).collect();
        let target = InputRouter::hit_test(x, y, &self.wm, self.overlays, &popup_entries);

        // Route pointer motion to Smithay client surface (including child `wl_subsurface`s).
        let client_surface = self
            .input_router
            .pointer_captured_by_client
            .and_then(|win_id| resolve_window_pointer_surface(self, win_id, x, y))
            .or_else(|| match target {
                HitTarget::Popup { popup_id, .. } => self
                    .popups
                    .iter()
                    .find(|p| p.entry.id == popup_id)
                    .and_then(|p| {
                        let root = p.backing.wl_surface()?;
                        let origin_x = p.entry.rect.x;
                        let origin_y = p.entry.rect.y;
                        let rel = Point::<f64, Logical>::from((
                            x - f64::from(origin_x),
                            y - f64::from(origin_y),
                        ));
                        if let Some((surf, sub_offset)) =
                            under_from_surface_tree(&root, rel, (0, 0), WindowSurfaceType::ALL)
                        {
                            Some((
                                surf,
                                Point::<f64, Logical>::from((
                                    f64::from(origin_x + sub_offset.x),
                                    f64::from(origin_y + sub_offset.y),
                                )),
                            ))
                        } else {
                            Some((
                                root,
                                Point::<f64, Logical>::from((
                                    f64::from(origin_x),
                                    f64::from(origin_y),
                                )),
                            ))
                        }
                    }),
                HitTarget::ClientContent { window_id, .. } => {
                    resolve_window_pointer_surface(self, window_id, x, y)
                }
                _ => None,
            });

        let serial = SERIAL_COUNTER.next_serial();
        if let Some(pointer) = self.seat.get_pointer() {
            pointer.motion(
                self,
                client_surface,
                &MotionEvent {
                    location: Point::<f64, Logical>::from((x, y)),
                    serial,
                    time: time_msec,
                },
            );
            pointer.frame(self);
        }

        // Forward Hover/Move to Flutter whenever not captured by a client drag.
        if self.input_router.pointer_captured_by_client.is_none() {
            let phase = if self.input_router.buttons.is_empty() {
                PointerPhase::Hover
            } else {
                PointerPhase::Move
            };
            self.send_flutter_pointer(phase, x, y);
        }
    }

    /// Processes a mouse button press/release from Winit or libinput.
    pub fn handle_pointer_button(&mut self, evdev_button: u32, pressed: bool, time_msec: u32) {
        let x = self.input_router.pointer_x;
        let y = self.input_router.pointer_y;
        let flutter_btn = evdev_to_flutter_button(evdev_button);

        let was_empty = self.input_router.buttons.is_empty();
        if pressed {
            self.input_router.buttons = self.input_router.buttons.union(flutter_btn);
        } else {
            self.input_router.buttons = self.input_router.buttons.difference(flutter_btn);
        }
        let now_empty = self.input_router.buttons.is_empty();

        if !pressed && self.input_router.grab.is_some() && now_empty {
            self.finish_interactive_grab();
            return;
        }

        if let Some(captured_id) = self.input_router.pointer_captured_by_client {
            self.forward_pointer_button_to_smithay(evdev_button, pressed, time_msec);
            if !pressed && now_empty {
                self.input_router.pointer_captured_by_client = None;
                let _ = captured_id;
            }
            return;
        }

        let popup_entries: Vec<PopupEntry> = self.popups.iter().map(|p| p.entry.clone()).collect();
        let target = InputRouter::hit_test(x, y, &self.wm, self.overlays, &popup_entries);

        match target {
            HitTarget::ResizeBorder { window_id, edge } if pressed && evdev_button == BTN_LEFT => {
                if self
                    .input_router
                    .begin_resize(&mut self.wm, window_id, edge, x, y)
                {
                    self.sync_keyboard_focus_to_wm();
                    emitter::emit_windows(self);
                }
            }
            HitTarget::Popup { parent_id, .. } => {
                if pressed {
                    self.wm.focus_window(parent_id);
                    self.sync_keyboard_focus_to_wm();
                    emitter::emit_windows(self);
                }
                self.forward_pointer_button_to_smithay(evdev_button, pressed, time_msec);
            }
            HitTarget::ClientContent { window_id, .. } => {
                if pressed {
                    self.close_shell_overlays();
                    if self.wm.focused_window() != Some(window_id) {
                        self.wm.focus_window(window_id);
                        self.configure_all_toplevels();
                        emitter::emit_windows(self);
                    }
                    self.sync_keyboard_focus_to_wm();
                    self.input_router.pointer_captured_by_client = Some(window_id);
                }
                self.forward_pointer_button_to_smithay(evdev_button, pressed, time_msec);
            }
            HitTarget::Titlebar { window_id } => {
                if pressed && self.wm.focused_window() != Some(window_id) {
                    self.wm.focus_window(window_id);
                    self.configure_all_toplevels();
                    self.sync_keyboard_focus_to_wm();
                    emitter::emit_windows(self);
                }
                self.send_flutter_button_transition(pressed, was_empty, now_empty, x, y);
            }
            HitTarget::ShellOverlay | HitTarget::Taskbar | HitTarget::Desktop => {
                if pressed && matches!(target, HitTarget::Desktop) {
                    self.wm.clear_focus();
                    self.clear_client_keyboard_focus();
                    self.configure_all_toplevels();
                    emitter::emit_windows(self);
                }
                self.send_flutter_button_transition(pressed, was_empty, now_empty, x, y);
            }
            HitTarget::ResizeBorder { .. } => {
                self.send_flutter_button_transition(pressed, was_empty, now_empty, x, y);
            }
        }
    }

    /// Processes pointer scroll wheel / touchpad scroll events.
    pub fn handle_pointer_scroll(&mut self, delta_x: f64, delta_y: f64, time_msec: u32) {
        let x = self.input_router.pointer_x;
        let y = self.input_router.pointer_y;
        let popup_entries: Vec<PopupEntry> = self.popups.iter().map(|p| p.entry.clone()).collect();
        let target = InputRouter::hit_test(x, y, &self.wm, self.overlays, &popup_entries);

        if matches!(
            target,
            HitTarget::ClientContent { .. } | HitTarget::Popup { .. }
        ) {
            if let Some(pointer) = self.seat.get_pointer() {
                let mut frame = AxisFrame::new(time_msec);
                if delta_x.abs() > f64::EPSILON {
                    frame = frame.value(Axis::Horizontal, delta_x);
                }
                if delta_y.abs() > f64::EPSILON {
                    frame = frame.value(Axis::Vertical, delta_y);
                }
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            return;
        }

        self.ensure_flutter_pointer_added(x, y);
        if let Some(engine) = &self.flutter {
            let scale = self.output_info.scale;
            let evt = PointerEvent::scroll(
                x * scale,
                y * scale,
                delta_x * scale,
                delta_y * scale,
                self.input_router.buttons,
            );
            let _ = engine.send_pointer_event(&evt);
        }
    }

    /// Processes a hardware keyboard transition through XKB, global keybindings, Flutter, and clients.
    pub fn handle_keyboard_event(&mut self, keycode: Keycode, key_state: KeyState, time_msec: u32) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let serial = SERIAL_COUNTER.next_serial();
        let pressed = key_state == KeyState::Pressed;
        let evdev_keycode = keycode.raw().saturating_sub(8);

        enum InterceptAction {
            Shortcut(GlobalShortcut),
            FlutterKey {
                keysym: smithay::input::keyboard::Keysym,
                utf8: Option<String>,
                mods: ModifierFlags,
            },
        }

        let intercepted = keyboard.input::<InterceptAction, _>(
            self,
            keycode,
            key_state,
            serial,
            time_msec,
            |state, modifiers, handle| {
                let mods = modifiers_to_flags(modifiers);
                let keysym = handle.modified_sym();

                if let Some(shortcut) = state.keybindings.handle_key(keysym, pressed, mods) {
                    return FilterResult::Intercept(InterceptAction::Shortcut(shortcut));
                }

                if state.flutter_has_keyboard_focus() {
                    let utf8 = handle.modified_sym().key_char().map(|c| c.to_string());
                    return FilterResult::Intercept(InterceptAction::FlutterKey {
                        keysym,
                        utf8,
                        mods,
                    });
                }

                FilterResult::Forward
            },
        );

        match intercepted {
            Some(InterceptAction::Shortcut(shortcut)) => self.execute_global_shortcut(shortcut),
            Some(InterceptAction::FlutterKey { keysym, utf8, mods }) => {
                if let Some(engine) = &self.flutter {
                    forward_key_to_flutter(
                        engine,
                        &mut self.text_input,
                        evdev_keycode,
                        keysym,
                        utf8.as_deref(),
                        pressed,
                        mods,
                    );
                }
            }
            None => {}
        }
    }

    fn execute_global_shortcut(&mut self, shortcut: GlobalShortcut) {
        debug!(?shortcut, "executing global compositor shortcut");
        match shortcut {
            GlobalShortcut::ToggleStartScreen => self.toggle_start_screen(),
            GlobalShortcut::ToggleActionCenter => self.toggle_action_center(),
            GlobalShortcut::StepAltTab { reverse } => {
                self.close_shell_overlays();
                self.wm.step_alt_tab(reverse);
                self.clear_client_keyboard_focus();
                emitter::emit_alt_tab(self);
            }
            GlobalShortcut::CommitAltTab => {
                if self.wm.commit_alt_tab().is_some() {
                    self.configure_all_toplevels();
                    self.sync_keyboard_focus_to_wm();
                    emitter::emit_windows(self);
                }
                emitter::emit_alt_tab(self);
            }
            GlobalShortcut::CancelAltTab => {
                self.wm.cancel_alt_tab();
                self.sync_keyboard_focus_to_wm();
                emitter::emit_alt_tab(self);
            }
            GlobalShortcut::Snap(direction) => {
                if let Some(id) = self.wm.focused_window() {
                    if self.wm.handle_directional_snap(id, direction) {
                        self.configure_window(id);
                        self.sync_keyboard_focus_to_wm();
                        emitter::emit_windows(self);
                    }
                }
            }
            GlobalShortcut::StepWorkspace(delta) => {
                self.close_shell_overlays();
                if self.wm.step_workspace(delta) {
                    self.sync_keyboard_focus_to_wm();
                    emitter::emit_workspaces(self);
                    emitter::emit_windows(self);
                }
            }
            GlobalShortcut::CloseFocused => {
                if let Some(id) = self.wm.focused_window() {
                    self.send_close_to_window(id);
                }
            }
            GlobalShortcut::LaunchTerminal => {
                let cmd = self.config.terminal_command.clone();
                self.close_shell_overlays();
                self.launch_raw_command(&cmd);
            }
            GlobalShortcut::ShowDesktop => {
                self.close_shell_overlays();
                if self.wm.toggle_show_desktop() {
                    self.sync_keyboard_focus_to_wm();
                    emitter::emit_windows(self);
                }
            }
            GlobalShortcut::SwitchVt(vt) => {
                self.pending_vt_switch = Some(vt);
            }
        }
    }

    fn forward_pointer_button_to_smithay(&mut self, evdev_button: u32, pressed: bool, time: u32) {
        let serial = SERIAL_COUNTER.next_serial();
        let state = if pressed {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        };
        if let Some(pointer) = self.seat.get_pointer() {
            pointer.button(
                self,
                &ButtonEvent {
                    serial,
                    time,
                    button: evdev_button,
                    state,
                },
            );
            pointer.frame(self);
        }
    }

    fn ensure_flutter_pointer_added(&mut self, logical_x: f64, logical_y: f64) {
        if self.input_router.flutter_pointer_added {
            return;
        }
        if let Some(engine) = &self.flutter {
            let scale = self.output_info.scale;
            let add = PointerEvent::new(
                PointerPhase::Add,
                logical_x * scale,
                logical_y * scale,
                PointerButtons::NONE,
            );
            if engine.send_pointer_event(&add).is_ok() {
                self.input_router.flutter_pointer_added = true;
            }
        }
    }

    fn send_flutter_pointer(&mut self, phase: PointerPhase, logical_x: f64, logical_y: f64) {
        self.ensure_flutter_pointer_added(logical_x, logical_y);
        if let Some(engine) = &self.flutter {
            let scale = self.output_info.scale;
            let evt = PointerEvent::new(
                phase,
                logical_x * scale,
                logical_y * scale,
                self.input_router.buttons,
            );
            let _ = engine.send_pointer_event(&evt);
        }
    }

    fn send_flutter_button_transition(
        &mut self,
        pressed: bool,
        was_empty: bool,
        now_empty: bool,
        logical_x: f64,
        logical_y: f64,
    ) {
        let phase = if pressed && was_empty {
            PointerPhase::Down
        } else if !pressed && now_empty {
            PointerPhase::Up
        } else {
            PointerPhase::Move
        };
        self.send_flutter_pointer(phase, logical_x, logical_y);
    }
}

/// Resolves the specific `WlSurface` (root or child `wl_subsurface`) under `(px, py)`
/// within a managed window's content area and returns its desktop logical origin.
fn resolve_window_pointer_surface(
    state: &AnjuState,
    window_id: anju_protocol::WindowId,
    px: f64,
    py: f64,
) -> Option<(
    smithay::reexports::wayland_server::protocol::wl_surface::WlSurface,
    Point<f64, Logical>,
)> {
    let win = state.wm.window(window_id)?;
    let content = win.content_rect();
    let root = state.window_backings.get(&window_id)?.wl_surface()?;
    let rel = Point::<f64, Logical>::from((px - f64::from(content.x), py - f64::from(content.y)));

    if let Some((surf, sub_offset)) =
        under_from_surface_tree(&root, rel, (0, 0), WindowSurfaceType::ALL)
    {
        Some((
            surf,
            Point::<f64, Logical>::from((
                f64::from(content.x + sub_offset.x),
                f64::from(content.y + sub_offset.y),
            )),
        ))
    } else {
        Some((
            root,
            Point::<f64, Logical>::from((f64::from(content.x), f64::from(content.y))),
        ))
    }
}

const fn modifiers_to_flags(mods: &ModifiersState) -> ModifierFlags {
    ModifierFlags {
        ctrl: mods.ctrl,
        alt: mods.alt,
        shift: mods.shift,
        logo: mods.logo,
    }
}

const fn evdev_to_flutter_button(code: u32) -> PointerButtons {
    match code {
        BTN_LEFT => PointerButtons::PRIMARY,
        BTN_RIGHT => PointerButtons::SECONDARY,
        BTN_MIDDLE => PointerButtons::MIDDLE,
        BTN_SIDE => PointerButtons::BACK,
        BTN_EXTRA => PointerButtons::FORWARD,
        _ => PointerButtons::NONE,
    }
}
