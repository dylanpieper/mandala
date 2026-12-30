//! The window's own buttons (close, minimize, zoom) on the window's lines: their
//! left edge on the stone in the stone rail, their middle on the middle of the
//! title bar. Both lines are in the page, so they move with the zoom (⌘+, ⌘−);
//! the buttons do not, so they are placed here, through AppKit, at each zoom.
//! AppKit puts them back at its own place when the window resizes, takes focus
//! or changes theme, so each of those places them again (`main.rs`).

use std::sync::atomic::{AtomicU64, Ordering};

/// At 100%, in the page's pixels: the left edge of the stone, and the middle of the 44 px title bar.
pub const LEFT: f64 = 17.0;
pub const MIDDLE: f64 = 22.0;

/// The page's zoom, as the window last said (`zoom.ts`). 1.0 until then.
static ZOOM: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000);

pub fn set_zoom(zoom: f64) {
    if zoom.is_finite() && zoom > 0.0 {
        ZOOM.store(zoom.to_bits(), Ordering::Relaxed);
    }
}

pub fn zoom() -> f64 {
    f64::from_bits(ZOOM.load(Ordering::Relaxed))
}

/// Where the buttons go: the title bar's container is as tall as the bar, and
/// each button sits `bottom` up from its base (AppKit counts from the bottom).
#[derive(Debug, PartialEq)]
pub struct Frames {
    pub container_height: f64,
    pub left: f64,
    pub bottom: f64,
}

/// The frames at `zoom` for buttons `size` tall: the gap above them equals the gap below.
pub fn frames(zoom: f64, size: f64) -> Frames {
    let top = MIDDLE * zoom - size / 2.0;
    Frames { container_height: top * 2.0 + size, left: LEFT * zoom, bottom: top }
}

/// Place the buttons for the current zoom. Off a Mac there are none to place.
pub fn place<R: tauri::Runtime>(window: &tauri::Window<R>) {
    #[cfg(target_os = "macos")]
    {
        let w = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Ok(ptr) = w.ns_window() {
                // SAFETY: on the main thread, with the window's own NSWindow, which outlives this call.
                unsafe { mac::place(&*(ptr as *const objc2_app_kit::NSWindow), zoom()) };
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

#[cfg(target_os = "macos")]
mod mac {
    use super::frames;
    use objc2_app_kit::{NSWindow, NSWindowButton, NSWindowStyleMask};
    use objc2_foundation::NSPoint;

    pub unsafe fn place(window: &NSWindow, zoom: f64) {
        // In full screen the buttons live in the menu bar's strip, where AppKit places them.
        if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            return;
        }
        let (Some(close), Some(mini), Some(full)) = (
            window.standardWindowButton(NSWindowButton::CloseButton),
            window.standardWindowButton(NSWindowButton::MiniaturizeButton),
            window.standardWindowButton(NSWindowButton::ZoomButton),
        ) else {
            return;
        };
        let Some(container) = close.superview().and_then(|v| v.superview()) else {
            return;
        };
        let f = frames(zoom, close.frame().size.height);
        let mut rect = container.frame();
        rect.size.height = f.container_height;
        rect.origin.y = window.frame().size.height - f.container_height;
        container.setFrame(rect);
        // AppKit's own spacing between the buttons; the buttons do not zoom.
        let space = mini.frame().origin.x - close.frame().origin.x;
        for (i, button) in [close, mini, full].iter().enumerate() {
            button.setFrameOrigin(NSPoint::new(f.left + i as f64 * space, f.bottom));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_100_percent_the_buttons_sit_on_the_stone_and_the_bar_middle() {
        assert_eq!(frames(1.0, 14.0), Frames { container_height: 44.0, left: 17.0, bottom: 15.0 });
    }

    #[test]
    fn the_lines_move_with_the_zoom_and_the_buttons_keep_their_size() {
        let f = frames(1.1, 14.0);
        assert!((f.container_height - 48.4).abs() < 1e-9);
        assert!((f.left - 18.7).abs() < 1e-9);
        assert!((f.bottom - 17.2).abs() < 1e-9);
        let small = frames(0.8, 14.0);
        assert!((small.bottom - 10.6).abs() < 1e-9);
        assert!((small.container_height - 35.2).abs() < 1e-9);
    }

    #[test]
    fn the_zoom_starts_at_100_percent_and_ignores_nonsense() {
        assert_eq!(zoom(), 1.0);
        set_zoom(f64::NAN);
        set_zoom(0.0);
        set_zoom(-2.0);
        assert_eq!(zoom(), 1.0);
    }
}
