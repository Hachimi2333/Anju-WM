# Anju Design System

`anju-wm` draws its visual identity from **Nabari Anju (隐杏珠)** of *LimeLight Lemonade Jam* — translating her muted plum-slate and soft orchid hair tones into a calm, architectural, high-craft Linux desktop environment.

## Design Philosophy

1. **Restrained & Architectural**: Clarity, alignment, and tactile craft over spectacle. Every visual decision serves legibility and focus.
2. **Dual Polarity First-Class**: Both **Dark Mode (default)** and **Light Mode** are calibrated independently with balanced contrast ratios (WCAG AA+ for primary/secondary text).
3. **Strict Anti-AI-Slop Guardrails**:
   - **Never** use generic cyan/magenta/purple neon gradients or outer neon glow shadows.
   - **Never** stack heavy, noisy frosted glass blur over busy backgrounds.
   - **Never** clutter chrome with decorative emojis, pulsing badges, or cheap anime overlay stickers on top of application windows.
   - **Always** favor crisp `1px` structural hairlines, disciplined `4px` / `8px` spatial rhythms, restrained tonal depth, and crisp typography.

---

## Color Tokens (Sampled from `anju.png`)

### Reference Hair & Eye Samples

| Reference Anchor | Hex | Role |
| --- | --- | --- |
| Dominant Hair Plum-Slate | `#544460` | Structural plum tint, subtle accent fills, light-mode hover |
| Deep Hair Shadow | `#342C40` | Dark elevated plum accents, wallpaper architectural planes |
| Deepest Hair Shade | `#241C2C` | Light-mode primary ink & hairline base |
| Orchid Highlight Mid | `#A868B0` | Dark-mode primary interactive accent & active indicator |
| Orchid Highlight Soft | `#C488C4` | Dark-mode focus hairline & light-mode subtle accent tint |
| Eye Semantic Green | `#98CC58` | Sparing semantic success/online micro-dot (`#5B8A2B` in Light Mode) |

### Dark Mode Palette (Default)

| Token | Value | Usage |
| --- | --- | --- |
| `surfaceCanvas` | `#16141A` | Base desktop canvas & backdrop scrim foundation |
| `surfaceElevated` | `#1F1C26` | Taskbar, Action Center, window SSD titlebars, menus |
| `surfaceSubtle` | `#282431` | Tiles, quick-control buttons, hovered items, search bar |
| `surfaceHover` | `#322D3D` | Interactive control hover state |
| `borderHairline` | `#FFFFFF` @ `8%` | Default `1px` architectural divider & unfocused window edge |
| `borderFocused` | `#C488C4` @ `45%` | Active window `1px` perimeter & focused input ring |
| `textPrimary` | `#F2EFF5` | Titles, labels, active navigation, clock |
| `textSecondary` | `#ACA5B8` | Subtitles, metadata, timestamps, inactive icons |
| `textMuted` | `#7A7387` | Placeholders, disabled labels |
| `accentPrimary` | `#A868B0` | Active taskbar underline, slider fill, active toggles |
| `accentHover` | `#B97CC1` | Accent hover state |
| `accentSubtle` | `#544460` @ `42%` | Selected tile/row fill, Snap preview wash |
| `semanticSuccess` | `#98CC58` | Online / connected micro-indicator |
| `semanticDanger` | `#D9687A` | Close button hover, destructive power confirmations |

### Light Mode Palette

| Token | Value | Usage |
| --- | --- | --- |
| `surfaceCanvas` | `#F6F5F8` | Base desktop canvas & backdrop foundation |
| `surfaceElevated` | `#FFFFFF` | Taskbar, Action Center, window SSD titlebars, menus |
| `surfaceSubtle` | `#EDEAF2` | Tiles, quick-control buttons, search input |
| `surfaceHover` | `#E3DEE9` | Interactive control hover state |
| `borderHairline` | `#241C2C` @ `10%` | Default `1px` architectural divider & unfocused window edge |
| `borderFocused` | `#6B4C7D` @ `55%` | Active window `1px` perimeter & focused input ring |
| `textPrimary` | `#241C2C` | Titles, labels, active navigation, clock |
| `textSecondary` | `#5F566D` | Subtitles, metadata, timestamps, inactive icons |
| `textMuted` | `#8A8099` | Placeholders, disabled labels |
| `accentPrimary` | `#6B4C7D` | Active taskbar underline, slider fill, active toggles |
| `accentHover` | `#544460` | Accent hover state |
| `accentSubtle` | `#C488C4` @ `18%` | Selected tile/row fill, Snap preview wash |
| `semanticSuccess` | `#5B8A2B` | Online / connected micro-indicator |
| `semanticDanger` | `#C44259` | Close button hover, destructive power confirmations |

---

## Typography

| Role | Font Family | Size | Weight | Line Height | Tracking |
| --- | --- | --- | --- | --- | --- |
| Display (Start Greeting / Date) | `Inter`, `Noto Sans CJK SC` | `24px` | `600` | `1.25` | `-0.3px` |
| Section Header (Tile Group / Panel) | `Inter`, `Noto Sans CJK SC` | `14px` | `600` | `1.3` | `0.1px` |
| Window Title / Primary Label | `Inter`, `Noto Sans CJK SC` | `13px` | `500` | `1.35` | `0px` |
| Body / Notification Copy | `Inter`, `Noto Sans CJK SC` | `13px` | `400` | `1.45` | `0px` |
| Caption / Timestamp / Badge | `Inter`, `Noto Sans CJK SC` | `11px` | `500` | `1.3` | `0.2px` |
| Clock & Monospace Metrics | `JetBrains Mono` | `12px` | `500` | `1.2` | `0px` (tabular numerals) |

---

## Layout & Geometry Metrics

- **Grid Unit**: `4px` micro / `8px` structural.
- **Taskbar**: Bottom-anchored, full output width, **`44px`** exclusive height, left-aligned classic Windows 10 layout (Start button -> Task View -> Pinned & Running apps -> System Tray -> Clock -> Action Center -> Show Desktop sliver).
- **SSD Window Titlebar**: **`34px`** height, crisp `1px` bottom hairline, only rendered when `decoration == server_side`.
- **Corner Radii**:
  - Floating windows & popovers: `8px`
  - Maximized / snapped windows: `0px`
  - Start Screen tiles & quick control buttons: `4px`
  - Inputs & compact pills: `6px`
- **Action & Notification Center**: Right-edge docked drawer, **`360px`** width, positioned flush above the `44px` taskbar.
- **Elevation**: Subtle neutral multi-layer drop shadows (higher opacity on Dark Mode surfaces, soft ambient shadow on Light Mode); never colored glow shadows.

---

## Motion System

Transitions are swift, decisive, and interruptible — using decelerating curves with zero bouncy overshoot:

| Interaction | Duration | Curve | Properties |
| --- | --- | --- | --- |
| Micro hover / press / focus | `120ms` | `Curves.easeOutCubic` | Surface fill, border color, icon tint |
| Aero Snap preview | `150ms` | `Cubic(0.16, 1.0, 0.3, 1.0)` | Rect geometry, opacity |
| Window open / minimize / maximize | `180ms` | `Cubic(0.16, 1.0, 0.3, 1.0)` | Scale (`0.97 -> 1.0`), opacity, geometry |
| Theme polarity switch | `200ms` | `Curves.easeInOutCubic` | `AnimatedTheme` color interpolation |
| Full-Screen Start Screen reveal | `220ms` | `Cubic(0.16, 1.0, 0.3, 1.0)` | Backdrop scrim fade + content scale (`0.98 -> 1.0`) & opacity |
| Action Center slide-in | `220ms` | `Cubic(0.2, 0.9, 0.2, 1.0)` | Horizontal translation (`+360px -> 0`) + opacity |
| Alt+Tab switcher | `140ms` | `Cubic(0.16, 1.0, 0.3, 1.0)` | Scale (`0.98 -> 1.0`), opacity |
