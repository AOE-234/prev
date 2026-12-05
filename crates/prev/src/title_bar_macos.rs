//! The macOS title bar, which prev's windows draw their own chrome behind:
//! the system bar is transparent, so prev's toolbar color runs up behind
//! the traffic lights and the title rather than the system's, which
//! macOS tints with the wallpaper.

#![allow(unsafe_code)]

use objc2_app_kit::NSView;
use objc2_foundation::{NSString, NSUserDefaults};
use raw_window_handle::{RawWindowHandle, WindowHandle};

/// Left portion of a windowed PDF toolbar reserved for native controls.
pub const BUTTONS_END: f32 = 72.;
pub const PDF_BAR_HEIGHT: f32 = 54.;

/// Borrow the AppKit content view only for the lifetime of the runtime's handle.
fn content_view(handle: WindowHandle<'_>) -> Option<&NSView> {
    objc2::MainThreadMarker::new()?;
    let RawWindowHandle::AppKit(mac) = handle.as_raw() else {
        return None;
    };
    // SAFETY: WindowHandle guarantees the view remains valid for this borrow.
    Some(unsafe { mac.ns_view.cast::<NSView>().as_ref() })
}

/// The height of the title bar over the window of the content view at
/// `view`, in points: what the window keeps above the area it lays content
/// out in. Zero in full screen, where the bar slides in over the content.
/// Call it on the main thread, where iced runs.
pub fn height(handle: WindowHandle<'_>) -> f32 {
    let Some(window) = content_view(handle).and_then(NSView::window) else {
        return 0.0;
    };
    let frame = window.frame();
    let content = window.contentLayoutRect();
    (frame.size.height - content.size.height).max(0.0) as f32
}

/// Does what a double-click on the title bar does in the user's settings
/// (Desktop & Dock, "Double-click a window's title bar to"): zoom,
/// minimize, or nothing. macOS does this itself only for clicks it
/// receives, and the ones on prev's content under the transparent bar go
/// to prev.
pub fn double_clicked(handle: WindowHandle<'_>) {
    let Some(window) = content_view(handle).and_then(NSView::window) else {
        return;
    };
    let defaults = NSUserDefaults::standardUserDefaults();
    let action = defaults
        .stringForKey(&NSString::from_str("AppleActionOnDoubleClick"))
        .map(|action| action.to_string());
    match action.as_deref() {
        Some("Minimize") => window.performMiniaturize(None),
        Some("None") => {}
        // Older systems kept only whether it minimized.
        None if defaults.boolForKey(&NSString::from_str("AppleMiniaturizeOnDoubleClick")) => {
            window.performMiniaturize(None);
        }
        _ => window.performZoom(None),
    }
}

/// Place the three real window buttons in the 54-point PDF reading row.
/// AppKit may rebuild these views on resize or on leaving full screen.
pub fn align_reading_buttons(handle: WindowHandle<'_>) {
    use objc2_app_kit::{NSWindowButton as Button, NSWindowStyleMask};

    let Some(content) = content_view(handle) else {
        return;
    };
    let Some(window) = content.window() else {
        return;
    };
    if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return;
    }

    let [Some(close), Some(minimize), Some(zoom)] = [
        Button::CloseButton,
        Button::MiniaturizeButton,
        Button::ZoomButton,
    ]
    .map(|id| window.standardWindowButton(id)) else {
        return;
    };
    // SAFETY: retain each parent while inspecting this window's view hierarchy
    // on its own thread. Do not depend on private AppKit class names.
    let Some((bar, container, frame_view)) = (unsafe {
        close.superview().and_then(|bar| {
            let container = bar.superview()?;
            let frame_view = container.superview()?;
            (std::ptr::eq(&*frame_view, &*content.superview()?)
                && std::ptr::eq(&*bar, &*minimize.superview()?)
                && std::ptr::eq(&*bar, &*zoom.superview()?))
            .then_some((bar, container, frame_view))
        })
    }) else {
        return;
    };

    const HEIGHT: f64 = PDF_BAR_HEIGHT as f64;
    let frame = container.frame();
    let bounds = frame_view.bounds();
    let buttons = [close, minimize, zoom];
    // A different native hierarchy, e.g. a tab strip or a future macOS
    // layout, keeps the system's own frames. Validate before any mutation.
    if bar.isFlipped()
        || container.isFlipped()
        || frame_view.isFlipped()
        || !(16. ..=HEIGHT).contains(&frame.size.height)
        || (frame.max().y - bounds.max().y).abs() > 1.
        || (bar.frame().size.width - frame.size.width).abs() > 1.
        || (bar.frame().size.height - frame.size.height).abs() > 1.
        || buttons
            .iter()
            .any(|b| !(8. ..=24.).contains(&b.frame().size.height))
    {
        return;
    }
    // Moving a displaced title bar or an unusual button cluster could put
    // native Close over a reading control. Check all three before resizing.
    if (frame.origin.x - bounds.origin.x).abs() > 0.5 || bar.frame().origin.x.abs() > 0.5 {
        return;
    }
    let mut previous_end = bounds.origin.x;
    for button in &buttons {
        let rect = button.convertRect_toView(button.bounds(), Some(&frame_view));
        if !(8. ..=24.).contains(&rect.size.width)
            || !(previous_end..=bounds.origin.x + f64::from(BUTTONS_END)).contains(&rect.min().x)
            || !(rect.min().x..=bounds.origin.x + f64::from(BUTTONS_END)).contains(&rect.max().x)
        {
            return;
        }
        previous_end = rect.max().x;
    }
    let mut target = frame;
    target.origin.y = frame.max().y - HEIGHT;
    target.size.height = HEIGHT;
    if frame != target {
        container.setFrame(target);
    }
    if bar.frame() != container.bounds() {
        bar.setFrame(container.bounds());
    }
    for button in buttons {
        let frame = button.frame();
        let mut origin = frame.origin;
        origin.y = bar.bounds().mid().y - frame.size.height / 2.;
        if origin != frame.origin {
            button.setFrameOrigin(origin);
        }
    }
}

/// AppKit's click count lets a double-click take the user's configured
/// title-bar action without also starting a window drag on that press.
pub fn reading_bar_pressed(handle: WindowHandle<'_>) {
    use objc2_app_kit::{NSEventType, NSWindowStyleMask};
    let Some(window) = content_view(handle).and_then(NSView::window) else {
        return;
    };
    let Some(event) = window.currentEvent() else {
        return;
    };
    if window.styleMask().contains(NSWindowStyleMask::FullScreen)
        || event.r#type() != NSEventType::LeftMouseDown
        || event.windowNumber() != window.windowNumber()
    {
        return;
    }
    if event.clickCount() == 2 {
        double_clicked(handle);
    } else {
        window.performWindowDragWithEvent(&event);
    }
}
