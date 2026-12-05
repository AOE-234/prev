//! Loads macOS system SF Symbols at runtime into Retina alpha masks.
//!
//! Each symbol is rasterized off-screen into an `NSBitmapImageRep` using
//! AppKit's text-attachment baseline metrics so live symbols line up on the
//! exact same baseline and visual scale as the bundled custom reading-bar
//! artwork. Results are cached once per process.
#![allow(unsafe_code)]

use std::ptr;
use std::sync::{Mutex, OnceLock};

use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSAttributedStringAttachmentConveniences, NSAttributedStringNSStringDrawing,
    NSBitmapImageRep, NSCalibratedRGBColorSpace, NSCompositingOperation, NSFont,
    NSFontAttributeName, NSFontWeight, NSFontWeightLight, NSFontWeightRegular,
    NSGraphicsContext, NSImage, NSImageSymbolConfiguration, NSTextAttachment,
};
use objc2_foundation::{
    NSAttributedString, NSMutableAttributedString, NSPoint, NSRange, NSRect, NSSize, NSString,
};

use super::{BarScale, Glyph, MarkGlyph};

/// Standard reading-bar mask height in 2x Retina pixels (26 pt).
const STANDARD_HEIGHT: usize = 52;
/// Windowed reading-bar mask height in 2x Retina pixels (35 pt).
const WINDOWED_HEIGHT: usize = 70;
/// Markup-strip square mask side in 2x Retina pixels (15 pt).
const MARK_SIDE: usize = 30;
/// Point size matching the locked 50 px Retina glyph scale on a 52 px canvas.
const STANDARD_POINT: f64 = 14.0;
const WINDOWED_SCALE: f64 = 1.35;
/// Alpha threshold used when stripping transparent left and right margins.
const MARGIN_ALPHA_CUTOFF: u8 = 20;

#[derive(Clone, Copy)]
enum SymbolWeight {
    Regular,
    Light,
}

impl SymbolWeight {
    fn ns_weight(self) -> NSFontWeight {
        // SAFETY: AppKit exports immutable `NSFontWeight` globals.
        unsafe {
            match self {
                Self::Regular => NSFontWeightRegular,
                Self::Light => NSFontWeightLight,
            }
        }
    }
}

#[derive(Clone, Copy)]
struct GlyphSpec {
    name: &'static str,
    point: f64,
    baseline_point: f64,
    weight: SymbolWeight,
}

/// Serializes first-time AppKit off-screen rasterization across threads.
static RENDER_LOCK: Mutex<()> = Mutex::new(());

/// One cache slot per `(Glyph, BarScale)` SF Symbol combination:
/// slots 0..17 and 25 are Standard (all 18 SF Symbol glyphs),
/// slots 17..25 are Windowed (the 8 ordinary-bar SF Symbol glyphs).
static GLYPH_CACHE: [OnceLock<Option<&'static [u8]>>; 26] =
    [const { OnceLock::new() }; 26];

/// One cache slot per markup-strip SF Symbol.
static MARK_CACHE: [OnceLock<Option<&'static [u8]>>; 7] = [const { OnceLock::new() }; 7];

/// Look up or rasterize a reading-bar SF Symbol mask for `(glyph, scale)`.
/// Returns `None` if `glyph` is not an SF Symbol or if macOS cannot load it.
pub(super) fn glyph_mask(glyph: Glyph, scale: BarScale) -> Option<&'static [u8]> {
    let (slot, spec, canvas_h) = glyph_slot(glyph, scale)?;
    *GLYPH_CACHE[slot].get_or_init(|| {
        let _guard = RENDER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let bytes = render_baseline_mask(
            spec.name,
            spec.point,
            spec.baseline_point,
            spec.weight,
            canvas_h,
        )?;
        Some(Box::leak(bytes.into_boxed_slice()))
    })
}

/// Look up or rasterize a markup-strip SF Symbol mask (30x30 Retina square).
pub(super) fn mark_mask(mark: MarkGlyph) -> Option<&'static [u8]> {
    let (slot, name) = match mark {
        MarkGlyph::Pen => (0, "pencil"),
        MarkGlyph::Highlight => (1, "highlighter"),
        MarkGlyph::Text => (2, "textformat"),
        MarkGlyph::Shape => (3, "square.on.circle"),
        MarkGlyph::Note => (4, "note.text"),
        MarkGlyph::Sign => (5, "signature"),
        MarkGlyph::Redact => (6, "rectangle.fill"),
    };
    *MARK_CACHE[slot].get_or_init(|| {
        let _guard = RENDER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let bytes = render_centered_square_mask(name, 13.0, SymbolWeight::Regular, MARK_SIDE, 14.0)?;
        Some(Box::leak(bytes.into_boxed_slice()))
    })
}

fn glyph_slot(glyph: Glyph, scale: BarScale) -> Option<(usize, GlyphSpec, usize)> {
    let windowed = matches!(scale, BarScale::Windowed);
    let mul = if windowed { WINDOWED_SCALE } else { 1.0 };
    let height = if windowed {
        WINDOWED_HEIGHT
    } else {
        STANDARD_HEIGHT
    };
    let (std_slot, win_slot, name, base_pt, base_ref, weight) = match glyph {
        Glyph::Back => (
            0,
            Some(17),
            "chevron.left",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Forward => (
            1,
            Some(18),
            "chevron.right",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Search => (
            2,
            Some(19),
            "magnifyingglass",
            10.5,
            10.5,
            SymbolWeight::Regular,
        ),
        Glyph::Assistant => (
            3,
            Some(20),
            "questionmark.bubble",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Width => (
            4,
            Some(21),
            "arrow.left.and.right.square",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Page => (
            5,
            Some(22),
            "arrow.up.and.down.square",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Info => (
            6,
            Some(23),
            "info.circle",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Share => (
            7,
            Some(24),
            "square.and.arrow.up",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::OneColumn => (
            8,
            None,
            "rectangle.portrait",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::TwoPages => (
            25,
            None,
            "rectangle.split.2x1",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Bookmark => (
            9,
            None,
            "bookmark",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Bookmarked => (
            10,
            None,
            "bookmark.fill",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Undo => (
            11,
            None,
            "arrow.uturn.backward",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Redo => (
            12,
            None,
            "arrow.uturn.forward",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Select => (
            13,
            None,
            "cursorarrow",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Hand => (
            14,
            None,
            "hand.raised",
            STANDARD_POINT,
            STANDARD_POINT,
            SymbolWeight::Light,
        ),
        Glyph::ZoomOut => (
            15,
            None,
            "minus.magnifyingglass",
            12.2,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::ZoomIn => (
            16,
            None,
            "plus.magnifyingglass",
            12.2,
            STANDARD_POINT,
            SymbolWeight::Regular,
        ),
        Glyph::Sidebar
        | Glyph::Rotate
        | Glyph::Pen
        | Glyph::More
        | Glyph::Notes
        | Glyph::RotateLeft => return None,
    };

    // Standard-only symbols always keep the 52 px full-screen/menu canvas.
    let (slot, factor, canvas_h) = match (windowed, win_slot) {
        (true, Some(slot)) => (slot, mul, height),
        _ => (std_slot, 1.0, STANDARD_HEIGHT),
    };

    Some((
        slot,
        GlyphSpec {
            name,
            point: base_pt * factor,
            baseline_point: base_ref * factor,
            weight,
        },
        canvas_h,
    ))
}

fn load_symbol(name: &str, point: f64, weight: SymbolWeight) -> Option<objc2::rc::Retained<NSImage>> {
    let symbol_name = NSString::from_str(name);
    let base = NSImage::imageWithSystemSymbolName_accessibilityDescription(&symbol_name, None)?;
    let config =
        NSImageSymbolConfiguration::configurationWithPointSize_weight(point, weight.ns_weight());
    base.imageWithSymbolConfiguration(&config)
}

fn make_retina_bitmap(pixels_w: usize, pixels_h: usize) -> Option<objc2::rc::Retained<NSBitmapImageRep>> {
    let bytes_per_row = pixels_w.checked_mul(4)?;
    // SAFETY: Passing null planes lets AppKit allocate and own the RGBA buffer.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            ptr::null_mut(),
            pixels_w as isize,
            pixels_h as isize,
            8,
            4,
            true,
            false,
            NSCalibratedRGBColorSpace,
            bytes_per_row as isize,
            32,
        )
    }?;
    // Ensure a clean transparent canvas before drawing.
    let data = rep.bitmapData();
    if data.is_null() {
        return None;
    }
    let bpr = usize::try_from(rep.bytesPerRow()).ok()?;
    let total = bpr.checked_mul(pixels_h)?;
    // SAFETY: `rep` owns `bpr * pixels_h` writable bytes at `data`.
    unsafe {
        std::slice::from_raw_parts_mut(data, total).fill(0);
    }
    rep.setSize(NSSize::new(pixels_w as f64 / 2.0, pixels_h as f64 / 2.0));
    Some(rep)
}

fn render_baseline_mask(
    name: &str,
    point: f64,
    baseline_point: f64,
    weight: SymbolWeight,
    canvas_h: usize,
) -> Option<Vec<u8>> {
    if canvas_h == 0 || canvas_h > u8::MAX as usize {
        return None;
    }
    autoreleasepool(|_| {
        let image = load_symbol(name, point, weight)?;
        let font = NSFont::systemFontOfSize(baseline_point);

        let attachment = NSTextAttachment::init(NSTextAttachment::alloc());
        attachment.setImage(Some(&image));
        let plain = NSAttributedString::attributedStringWithAttachment(&attachment);
        let text = NSMutableAttributedString::initWithAttributedString(
            NSMutableAttributedString::alloc(),
            &plain,
        );
        // SAFETY: `NSFontAttributeName` expects an `NSFont`, and `range` matches `text.length()`.
        unsafe {
            text.addAttribute_value_range(
                NSFontAttributeName,
                font.as_ref(),
                NSRange::new(0, text.length()),
            );
        }
        let text_size = text.size();

        // Give ample horizontal room before stripping transparent side bearings.
        let canvas_w = canvas_h * 2;
        let pt_w = canvas_w as f64 / 2.0;
        let pt_h = canvas_h as f64 / 2.0;
        let rep = make_retina_bitmap(canvas_w, canvas_h)?;
        let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;

        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        // Put the midpoint of a capital letter on the vertical center of the canvas.
        let baseline = pt_h / 2.0 - font.capHeight() / 2.0;
        text.drawAtPoint(NSPoint::new(
            (pt_w - text_size.width) / 2.0,
            baseline + font.descender(),
        ));
        ctx.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();

        extract_alpha_mask(&rep, canvas_w, canvas_h, true)
    })
}

fn render_centered_square_mask(
    name: &str,
    point: f64,
    weight: SymbolWeight,
    side_px: usize,
    fit_box_pt: f64,
) -> Option<Vec<u8>> {
    if side_px == 0 || side_px > u8::MAX as usize {
        return None;
    }
    autoreleasepool(|_| {
        let image = load_symbol(name, point, weight)?;
        let img_size = image.size();
        if img_size.width <= 0.0 || img_size.height <= 0.0 {
            return None;
        }
        let pt_side = side_px as f64 / 2.0;
        let scale = (fit_box_pt / img_size.width).min(fit_box_pt / img_size.height);
        let draw_w = img_size.width * scale;
        let draw_h = img_size.height * scale;
        let dst = NSRect::new(
            NSPoint::new((pt_side - draw_w) / 2.0, (pt_side - draw_h) / 2.0),
            NSSize::new(draw_w, draw_h),
        );

        let rep = make_retina_bitmap(side_px, side_px)?;
        let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;

        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        image.drawInRect_fromRect_operation_fraction(
            dst,
            NSRect::ZERO,
            NSCompositingOperation::SourceOver,
            1.0,
        );
        ctx.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();

        extract_alpha_mask(&rep, side_px, side_px, false)
    })
}

fn extract_alpha_mask(
    rep: &NSBitmapImageRep,
    width: usize,
    height: usize,
    trim_horizontal: bool,
) -> Option<Vec<u8>> {
    let data = rep.bitmapData();
    if data.is_null() {
        return None;
    }
    let bpr = usize::try_from(rep.bytesPerRow()).ok()?;
    let min_bpr = width.checked_mul(4)?;
    if bpr < min_bpr {
        return None;
    }
    let total = bpr.checked_mul(height)?;
    // SAFETY: `rep` owns `bpr * height` initialized bytes at `data`.
    let bytes = unsafe { std::slice::from_raw_parts(data, total) };

    let alpha_at = |x: usize, y: usize| bytes[y * bpr + x * 4 + 3];

    let (x0, x1) = if trim_horizontal {
        let mut first = None;
        let mut last = None;
        for x in 0..width {
            if (0..height).any(|y| alpha_at(x, y) >= MARGIN_ALPHA_CUTOFF) {
                first.get_or_insert(x);
                last = Some(x);
            }
        }
        (first?, last?)
    } else {
        if !(0..height).any(|y| (0..width).any(|x| alpha_at(x, y) >= MARGIN_ALPHA_CUTOFF)) {
            return None;
        }
        (0, width - 1)
    };

    let out_w = x1 - x0 + 1;
    if out_w == 0 || out_w > u8::MAX as usize || height == 0 || height > u8::MAX as usize {
        return None;
    }
    let mut mask = Vec::with_capacity(2 + out_w * height);
    mask.push(out_w as u8);
    mask.push(height as u8);
    for y in 0..height {
        for x in x0..=x1 {
            mask.push(alpha_at(x, y));
        }
    }
    Some(mask)
}

#[cfg(test)]
pub(super) fn try_render_by_name_for_test(name: &str) -> Option<Vec<u8>> {
    let _guard = RENDER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    render_baseline_mask(
        name,
        STANDARD_POINT,
        STANDARD_POINT,
        SymbolWeight::Regular,
        STANDARD_HEIGHT,
    )
}
