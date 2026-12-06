//! Aero Snap geometry math, usable work-area calculation, and 8-edge resize clamping.

use anju_protocol::{ResizeEdge, SnapPreviewState, SnapZone, WindowRect, WindowSize};

use crate::wm::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, SNAP_EDGE_THRESHOLD, TASKBAR_HEIGHT};

/// Computes the usable desktop work area excluding the 44px bottom taskbar exclusive zone.
#[must_use]
pub fn work_area(output_width: i32, output_height: i32) -> WindowRect {
    let width = output_width.max(1);
    let height = (output_height - TASKBAR_HEIGHT).max(1);
    WindowRect::new(0, 0, width, height)
}

/// Detects the active Aero Snap zone for a pointer position during an interactive window drag.
#[must_use]
pub fn detect_snap_zone(
    pointer_x: f64,
    pointer_y: f64,
    output_width: i32,
    output_height: i32,
) -> SnapZone {
    let work = work_area(output_width, output_height);
    if pointer_y >= f64::from(work.bottom()) {
        return SnapZone::None;
    }

    let threshold = f64::from(SNAP_EDGE_THRESHOLD);
    if pointer_x <= threshold {
        SnapZone::LeftHalf
    } else if pointer_x >= f64::from(work.right() - SNAP_EDGE_THRESHOLD) {
        SnapZone::RightHalf
    } else if pointer_y <= threshold {
        SnapZone::Maximize
    } else {
        SnapZone::None
    }
}

/// Computes the target outer window frame rectangle for a given [`SnapZone`].
#[must_use]
pub fn snap_rect(zone: SnapZone, output_width: i32, output_height: i32) -> Option<WindowRect> {
    let work = work_area(output_width, output_height);
    match zone {
        SnapZone::None => None,
        SnapZone::LeftHalf => Some(WindowRect::new(work.x, work.y, work.width / 2, work.height)),
        SnapZone::RightHalf => {
            let left_w = work.width / 2;
            Some(WindowRect::new(
                work.x + left_w,
                work.y,
                work.width - left_w,
                work.height,
            ))
        }
        SnapZone::Maximize => Some(work),
    }
}

/// Builds a [`SnapPreviewState`] payload for the Flutter shell overlay.
#[must_use]
pub fn snap_preview(zone: SnapZone, output_width: i32, output_height: i32) -> SnapPreviewState {
    SnapPreviewState {
        zone,
        rect: snap_rect(zone, output_width, output_height),
    }
}

/// Computes the restored floating geometry when a maximized or snapped window is dragged
/// away from its docked position, keeping the pointer proportionally anchored along the titlebar.
#[must_use]
pub fn compute_unsnap_rect(
    restore_rect: WindowRect,
    pointer_x: f64,
    pointer_y: f64,
    docked_rect: WindowRect,
    output_width: i32,
    output_height: i32,
) -> WindowRect {
    let work = work_area(output_width, output_height);
    let width = restore_rect.width.clamp(MIN_WINDOW_WIDTH, work.width);
    let height = restore_rect.height.clamp(MIN_WINDOW_HEIGHT, work.height);

    let ratio_x = if docked_rect.width > 0 {
        ((pointer_x - f64::from(docked_rect.x)) / f64::from(docked_rect.width)).clamp(0.1, 0.9)
    } else {
        0.5
    };

    let target_x = (pointer_x - ratio_x * f64::from(width)).round() as i32;
    let target_y = (pointer_y - 16.0).round() as i32;

    let max_x = (work.right() - width).max(work.x);
    let max_y = (work.bottom() - 48).max(work.y);

    WindowRect::new(
        target_x.clamp(work.x, max_x),
        target_y.clamp(work.y, max_y),
        width,
        height,
    )
}

/// Computes a clamped outer frame rectangle during an interactive 8-edge resize.
#[must_use]
pub fn apply_resize(
    start_rect: WindowRect,
    edge: ResizeEdge,
    dx: i32,
    dy: i32,
    min_frame_size: WindowSize,
    max_frame_size: Option<WindowSize>,
    work: WindowRect,
) -> WindowRect {
    let min_w = min_frame_size.width.max(MIN_WINDOW_WIDTH);
    let min_h = min_frame_size.height.max(MIN_WINDOW_HEIGHT);
    let max_w = max_frame_size
        .map(|s| s.width)
        .filter(|&w| w > 0)
        .unwrap_or(i32::MAX)
        .max(min_w);
    let max_h = max_frame_size
        .map(|s| s.height)
        .filter(|&h| h > 0)
        .unwrap_or(i32::MAX)
        .max(min_h);

    let mut left = start_rect.x;
    let mut right = start_rect.right();
    let mut top = start_rect.y;
    let mut bottom = start_rect.bottom();

    match edge {
        ResizeEdge::Left | ResizeEdge::TopLeft | ResizeEdge::BottomLeft => {
            let new_w = (start_rect.width - dx).clamp(min_w, max_w);
            left = right - new_w;
        }
        ResizeEdge::Right | ResizeEdge::TopRight | ResizeEdge::BottomRight => {
            let new_w = (start_rect.width + dx).clamp(min_w, max_w);
            right = left + new_w;
        }
        ResizeEdge::Top | ResizeEdge::Bottom => {}
    }

    match edge {
        ResizeEdge::Top | ResizeEdge::TopLeft | ResizeEdge::TopRight => {
            let new_h = (start_rect.height - dy).clamp(min_h, max_h);
            top = (bottom - new_h).max(work.y);
            if bottom - top < min_h {
                top = bottom - min_h;
            }
        }
        ResizeEdge::Bottom | ResizeEdge::BottomLeft | ResizeEdge::BottomRight => {
            let new_h = (start_rect.height + dy).clamp(min_h, max_h);
            bottom = (top + new_h).min(work.bottom());
            if bottom - top < min_h {
                bottom = top + min_h;
            }
        }
        ResizeEdge::Left | ResizeEdge::Right => {}
    }

    WindowRect::new(
        left,
        top,
        (right - left).max(min_w),
        (bottom - top).max(min_h),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_area_excludes_bottom_taskbar() {
        let area = work_area(1920, 1080);
        assert_eq!(area, WindowRect::new(0, 0, 1920, 1036));
    }

    #[test]
    fn aero_snap_zones_and_rects_respect_taskbar() {
        assert_eq!(detect_snap_zone(5.0, 400.0, 1920, 1080), SnapZone::LeftHalf);
        assert_eq!(
            detect_snap_zone(1912.0, 400.0, 1920, 1080),
            SnapZone::RightHalf
        );
        assert_eq!(detect_snap_zone(900.0, 4.0, 1920, 1080), SnapZone::Maximize);
        assert_eq!(detect_snap_zone(900.0, 500.0, 1920, 1080), SnapZone::None);
        // Pointer over taskbar never triggers snap.
        assert_eq!(detect_snap_zone(2.0, 1060.0, 1920, 1080), SnapZone::None);

        assert_eq!(
            snap_rect(SnapZone::LeftHalf, 1920, 1080),
            Some(WindowRect::new(0, 0, 960, 1036))
        );
        assert_eq!(
            snap_rect(SnapZone::RightHalf, 1920, 1080),
            Some(WindowRect::new(960, 0, 960, 1036))
        );
        assert_eq!(
            snap_rect(SnapZone::Maximize, 1920, 1080),
            Some(WindowRect::new(0, 0, 1920, 1036))
        );
        // Odd display widths still sum to full output width without 1px gap.
        let left = snap_rect(SnapZone::LeftHalf, 1365, 768).expect("left half");
        let right = snap_rect(SnapZone::RightHalf, 1365, 768).expect("right half");
        assert_eq!(left.right(), right.x);
        assert_eq!(left.width + right.width, 1365);
    }

    #[test]
    fn unsnap_preserves_pointer_anchor_and_restore_size() {
        let restore = WindowRect::new(200, 120, 800, 600);
        let docked = WindowRect::new(0, 0, 1920, 1036);
        let unsnapped = compute_unsnap_rect(restore, 960.0, 24.0, docked, 1920, 1080);
        assert_eq!(unsnapped.width, 800);
        assert_eq!(unsnapped.height, 600);
        assert_eq!(unsnapped.x, 560);
        assert_eq!(unsnapped.y, 8);
    }

    #[test]
    fn apply_resize_clamps_to_min_and_max_bounds() {
        let start = WindowRect::new(200, 150, 600, 400);
        let work = work_area(1920, 1080);
        let min = WindowSize::new(320, 240);
        let max = Some(WindowSize::new(900, 700));

        // Pulling left edge far right stops at min width while keeping right edge pinned.
        let shrunk = apply_resize(start, ResizeEdge::Left, 500, 0, min, max, work);
        assert_eq!(shrunk.right(), start.right());
        assert_eq!(shrunk.width, 320);

        // Pulling bottom-right corner far out stops at max bounds.
        let grown = apply_resize(start, ResizeEdge::BottomRight, 800, 800, min, max, work);
        assert_eq!(grown.x, 200);
        assert_eq!(grown.y, 150);
        assert_eq!(grown.width, 900);
        assert_eq!(grown.height, 700);
    }
}
