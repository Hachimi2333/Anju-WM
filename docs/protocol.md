# Platform Channel Protocol

This document defines the exact wire contract between the Rust Wayland compositor (`anju-compositor` via `anju-flutter`) and the embedded Flutter desktop shell (`shell/`).

All Rust types live in [`crates/anju-protocol`](../crates/anju-protocol/src/lib.rs) and are the canonical source of truth.

## Transport & Codec

- **Channels**: All custom `anju/*` channels use Flutter's `BasicMessageChannel<String>(channel, const StringCodec())`.
- **Encoding**: Raw UTF-8 JSON object strings in `FlutterPlatformMessage.message` (`message_size` bytes, no null terminator required).
- **Discriminant**: Both `ShellCommand` (Flutter -> Rust) and `CompositorEvent` (Rust -> Flutter) are internally tagged JSON objects with `"type"` in `snake_case`.
- **Enum values**: All enum variants serialize as `snake_case` strings.
- **Channel routing**: Each command/event has a canonical channel below; the Rust dispatcher accepts any valid `ShellCommand` JSON on any `anju/*` channel, while the emitter always sends each `CompositorEvent` on its canonical channel.

### Channel Registry

| Constant | Channel Name | Direction | Purpose |
| --- | --- | --- | --- |
| `CHANNEL_WINDOWS` | `anju/windows` | Bidirectional | Window list, focus, geometry, popups, Aero Snap previews |
| `CHANNEL_INPUT` | `anju/input` | Flutter -> Rust | Interactive titlebar drag and 8-edge resize lifecycle |
| `CHANNEL_SHELL` | `anju/shell` | Bidirectional | Workspaces, Start Screen, Action Center, Task View, Alt+Tab, output info |
| `CHANNEL_APPS` | `anju/apps` | Bidirectional | Discovered `.desktop` applications and launch requests |
| `CHANNEL_SYSTEM` | `anju/system` | Bidirectional | PipeWire volume/mute, NetworkManager, freedesktop notifications, power |
| `CHANNEL_CONFIG` | `anju/config` | Bidirectional | Dark/Light theme mode and persisted `config.toml` updates |

Standard Flutter engine channels (`flutter/textinput`, `flutter/mousecursor`, `flutter/platform`, `flutter/keyevent`) are handled directly inside `crates/anju-flutter`.

---

## Core Data Models

### Window & Geometry Types

```json
// WindowRect (logical desktop pixels)
{ "x": 120, "y": 80, "width": 960, "height": 640 }

// WindowSize (logical desktop pixels)
{ "width": 320, "height": 200 }
```

**Geometry Contract** (shared between `anju-compositor` hit-testing and `shell/` layout):
- `WindowSnapshot.rect` is the **total outer frame rect** in logical desktop pixels (e.g., maximized = `(0, 0, output_w, output_h - 44)` excluding the `44px` bottom taskbar).
- For `server_side` windows when `state != "fullscreen"`, the `34px` SSD titlebar occupies `(rect.x, rect.y, rect.width, 34)` and the client external `Texture` occupies `(rect.x, rect.y + 34, rect.width, rect.height - 34)`.
- For `client_side` or `fullscreen` windows, the client external `Texture` fills the entire `rect`.
- Interactive 8-edge resize borders use a `6px` hit zone along all edges and corners.
- `PopupSnapshot.rect` is expressed in absolute logical desktop coordinates.

- `WindowId`: unsigned 64-bit integer serialized transparently as a JSON number (e.g., `42`).
- `WindowState`: `"normal" | "maximized" | "minimized" | "fullscreen"`
- `DecorationMode`: `"server_side" | "client_side"`
- `SnapZone`: `"none" | "left_half" | "right_half" | "maximize"`
- `ResizeEdge`: `"top" | "bottom" | "left" | "right" | "top_left" | "top_right" | "bottom_left" | "bottom_right"`

```json
// WindowSnapshot
{
  "id": 42,
  "texture_id": 1001,
  "app_id": "org.gnome.Terminal",
  "title": "Terminal",
  "rect": { "x": 120, "y": 80, "width": 960, "height": 640 },
  "state": "normal",
  "decoration": "server_side",
  "workspace": 0,
  "focused": true,
  "is_xwayland": false,
  "icon_path": "/usr/share/icons/hicolor/scalable/apps/org.gnome.Terminal.svg",
  "min_size": { "width": 320, "height": 200 },
  "max_size": null
}
```

```json
// PopupSnapshot
{
  "id": 7,
  "parent_id": 42,
  "texture_id": 2007,
  "rect": { "x": 140, "y": 120, "width": 220, "height": 180 }
}
```

```json
// SnapPreviewState
{
  "zone": "left_half",
  "rect": { "x": 0, "y": 0, "width": 960, "height": 1036 }
}
```

### Workspace Types

```json
// WorkspaceSnapshot
{
  "active_index": 0,
  "workspaces": [
    { "index": 0, "name": "Desktop 1", "window_count": 2, "active": true },
    { "index": 1, "name": "Desktop 2", "window_count": 0, "active": false }
  ]
}
```

### Application & Start Tile Types

- `TileSize`: `"small" | "medium" | "wide"`

```json
// DesktopAppEntry
{
  "id": "firefox",
  "name": "Firefox",
  "generic_name": "Web Browser",
  "comment": "Browse the World Wide Web",
  "icon_path": "/usr/share/icons/hicolor/128x128/apps/firefox.png",
  "icon_name": "firefox",
  "exec": "firefox",
  "categories": ["Network", "WebBrowser"],
  "terminal": false
}
```

```json
// StartTileGroup
{
  "title": "Essentials",
  "items": [
    { "app_id": "org.gnome.Terminal", "size": "wide", "custom_label": "Terminal" },
    { "app_id": "firefox", "size": "medium", "custom_label": "Firefox" }
  ]
}
```

### System, Overlay, & Configuration Types

- `ThemeMode`: `"dark" | "light"`
- `TaskbarItemStyle`: `"compact" | "wide"`
- `NetworkKind`: `"disconnected" | "ethernet" | "wifi" | "other"`
- `NotificationUrgency`: `"low" | "normal" | "critical"`
- `PowerAction`: `"logout" | "reboot" | "shutdown" | "suspend"`

```json
// AudioState
{ "volume": 0.75, "muted": false, "sink_name": "Built-in Audio" }

// NetworkState
{
  "enabled": true,
  "connected": true,
  "kind": "ethernet",
  "ssid": null,
  "device_name": "ens33",
  "signal_strength": null
}

// NotificationItem
{
  "id": 9,
  "app_name": "notify-send",
  "app_icon": null,
  "summary": "Build succeeded",
  "body": "anju-wm release bundle is ready.",
  "urgency": "normal",
  "timestamp_ms": 1765000000000
}

// OutputInfo
{ "name": "Virtual-1", "width": 1920, "height": 1080, "scale": 1.0, "refresh_mhz": 60000 }

// ShellOverlayState
{
  "start_screen_open": false,
  "action_center_open": false,
  "task_view_open": false,
  "do_not_disturb": false
}

// AltTabState
{ "active": true, "window_ids": [42, 17], "selected_index": 1 }

// AnjuConfig
{
  "theme_mode": "dark",
  "wallpaper_dark": null,
  "wallpaper_light": null,
  "taskbar_item_style": "compact",
  "pinned_apps": ["org.gnome.Terminal", "firefox-esr", "org.gnome.Nautilus"],
  "start_tile_groups": [
    {
      "title": "Essentials",
      "items": [
        { "app_id": "org.gnome.Terminal", "size": "wide", "custom_label": "Terminal" },
        { "app_id": "firefox-esr", "size": "medium", "custom_label": "Firefox" },
        { "app_id": "org.gnome.Nautilus", "size": "medium", "custom_label": "Files" }
      ]
    }
  ],
  "terminal_command": "gnome-terminal",
  "output_scale": 1.0,
  "workspace_count": 4
}
```

---

## Flutter -> Rust: `ShellCommand`

### `anju/windows`

| `type` | Fields | Description |
| --- | --- | --- |
| `focus_window` | `window_id: u64` | Raise and focus window (restores if minimized) |
| `close_window` | `window_id: u64` | Send polite close request (`xdg_toplevel::close` / `WM_DELETE_WINDOW`) |
| `minimize_window` | `window_id: u64` | Minimize window into taskbar |
| `maximize_window` | `window_id: u64` | Maximize window within usable work area (excluding 44px taskbar) |
| `restore_window` | `window_id: u64` | Restore maximized/minimized/snapped window to saved normal geometry |
| `snap_window` | `window_id: u64`, `zone: SnapZone` | Snap window to left half, right half, maximize, or none |
| `set_window_rect` | `window_id: u64`, `rect: WindowRect` | Apply explicit logical geometry |
| `move_window_to_workspace` | `window_id: u64`, `workspace: usize` | Move window to target 0-based workspace |

### `anju/input`

| `type` | Fields | Description |
| --- | --- | --- |
| `begin_move` | `window_id: u64`, `pointer_x: f64`, `pointer_y: f64` | Start interactive move grab |
| `update_move` | `window_id: u64`, `pointer_x: f64`, `pointer_y: f64` | Advance interactive move (updates Aero Snap preview) |
| `end_move` | `window_id: u64` | Commit move (applies active snap zone if any) |
| `begin_resize` | `window_id: u64`, `edge: ResizeEdge`, `pointer_x: f64`, `pointer_y: f64` | Start 8-edge interactive resize |
| `update_resize` | `window_id: u64`, `pointer_x: f64`, `pointer_y: f64` | Advance interactive resize |
| `end_resize` | `window_id: u64` | Commit interactive resize |

### `anju/shell`

| `type` | Fields | Description |
| --- | --- | --- |
| `switch_workspace` | `index: usize` | Switch active 0-based virtual desktop |
| `toggle_start_screen` | *(none)* | Toggle Full-Screen Start Screen |
| `toggle_action_center` | *(none)* | Toggle right-edge Action & Notification Center |
| `toggle_task_view` | *(none)* | Toggle workspace switcher / Task View |
| `show_desktop` | *(none)* | Toggle minimizing/restoring all windows on active workspace |
| `set_overlay_state` | `state: ShellOverlayState` | Synchronize overlay and Do Not Disturb flags |
| `select_alt_tab_window` | `window_id: u64` | Focus a window directly from the Alt+Tab overlay |
| `request_initial_state` | *(none)* | Sent by Flutter once on startup to hydrate all initial snapshots |

### `anju/apps`

| `type` | Fields | Description |
| --- | --- | --- |
| `launch_app` | `app_id: String` | Launch a `.desktop` application by ID |
| `launch_command` | `command: String` | Launch a raw command line (e.g., terminal) |
| `refresh_apps` | *(none)* | Re-scan `.desktop` application directories |

### `anju/system`

| `type` | Fields | Description |
| --- | --- | --- |
| `set_volume` | `volume: f64` | Set default PipeWire audio sink volume (`0.0..=1.5`) |
| `toggle_mute` | *(none)* | Toggle mute on default PipeWire audio sink |
| `toggle_network` | `enabled: bool` | Enable or disable NetworkManager networking / Wi-Fi |
| `dismiss_notification` | `id: u32` | Close a single notification |
| `clear_notifications` | *(none)* | Clear all notifications |
| `power_action` | `action: PowerAction` | Trigger logout, suspend, reboot, or shutdown |

### `anju/config`

| `type` | Fields | Description |
| --- | --- | --- |
| `set_theme_mode` | `mode: ThemeMode` | Switch and persist `dark` or `light` theme mode |
| `update_config` | `config: AnjuConfig` | Persist full configuration update to `~/.config/anju/config.toml` |

---

## Rust -> Flutter: `CompositorEvent`

| Channel | `type` | Fields | Trigger |
| --- | --- | --- | --- |
| `anju/windows` | `windows_changed` | `windows: WindowSnapshot[]` | Z-order, focus, title, state, geometry, or texture registration change |
| `anju/windows` | `popups_changed` | `popups: PopupSnapshot[]` | Client `xdg_popup` or X11 override-redirect created/moved/closed |
| `anju/windows` | `snap_preview_changed` | `preview: SnapPreviewState` | Aero Snap target entered, changed, or cleared |
| `anju/shell` | `workspaces_changed` | `snapshot: WorkspaceSnapshot` | Workspace switch or window count change |
| `anju/shell` | `shell_overlay_changed` | `state: ShellOverlayState` | Global keybinding (`Super`, `Super+A`, etc.) or command changed overlay visibility |
| `anju/shell` | `alt_tab_state_changed` | `state: AltTabState` | `Alt+Tab` / `Alt+Shift+Tab` started, stepped, or committed |
| `anju/shell` | `output_changed` | `output: OutputInfo` | Initial display setup or dynamic VMware display resize |
| `anju/apps` | `apps_changed` | `apps: DesktopAppEntry[]` | Startup app discovery or manual refresh |
| `anju/system` | `audio_changed` | `audio: AudioState` | Startup read or PipeWire volume/mute update |
| `anju/system` | `network_changed` | `network: NetworkState` | Startup read or NetworkManager state update |
| `anju/system` | `notification_added` | `notification: NotificationItem` | New `org.freedesktop.Notifications.Notify` D-Bus call |
| `anju/system` | `notification_closed` | `id: u32` | Notification dismissed or closed by client/timeout |
| `anju/config` | `config_changed` | `config: AnjuConfig` | Startup config load or persisted config update |

## Initialization Handshake

1. Compositor starts `libflutter_engine.so` and loads the Flutter desktop shell.
2. Flutter registers listeners on all six `anju/*` `BasicMessageChannel<String>` instances.
3. Flutter sends `{"type":"request_initial_state"}` on `anju/shell`.
4. Compositor immediately replies with `output_changed`, `config_changed`, `workspaces_changed`, `windows_changed`, `popups_changed`, `shell_overlay_changed`, `apps_changed`, `audio_changed`, and `network_changed`.
