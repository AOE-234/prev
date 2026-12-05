//! The paper colours and Retina artwork from the locked Mac reading bar.
#[cfg(target_os = "macos")]
mod symbols_macos;
mod tile;
use tile::Tile;
use std::cell::RefCell;
use std::collections::HashMap;

use iced::advanced::image::{Image, Renderer as _};
use iced::advanced::{Layout, Widget, layout, renderer, widget::Tree};
use iced::widget::{button, container, image::Handle, text, tooltip};
use iced::{Center, Color, Element, Length, Rectangle, Size, Theme, mouse};

pub fn tone(theme: &Theme, light: u32, dark: u32) -> Color {
    let rgb = if theme.extended_palette().is_dark {
        dark
    } else {
        light
    };
    Color::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
pub fn paper(theme: &Theme) -> container::Style {
    container::Style::default().background(tone(theme, 0xf8f4ee, 0x24201d))
}
pub fn ink(theme: &Theme) -> Color {
    tone(theme, 0x6f6157, 0xa99a8d)
}
pub fn muted(theme: &Theme) -> Color {
    tone(theme, 0x9a8b7e, 0x8d7f73)
}
pub fn title(theme: &Theme) -> Color {
    tone(theme, 0x3d342e, 0xf1e7dd)
}
pub fn field(theme: &Theme) -> Color {
    tone(theme, 0xefe7dd, 0x332f2d)
}
pub fn accent(theme: &Theme) -> Color {
    tone(theme, 0xb8573b, 0xe8805f)
}

/// Only the ordinary PDF window uses the larger artwork and controls.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BarScale {
    Standard,
    Windowed,
}

impl BarScale {
    pub(crate) fn points(self, base: f32) -> f32 {
        match self {
            Self::Standard => base,
            Self::Windowed => base * 1.35,
        }
    }
}

/// Masks preserve the single AppKit text baseline. Only horizontal transparent
/// bearings are removed, so the row can space the actual ink.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Glyph {
    Sidebar,
    Back,
    Forward,
    Search,
    Assistant,
    Width,
    Page,
    Rotate,
    Pen,
    Info,
    Share,
    More,
    OneColumn,
    TwoPages,
    Bookmark,
    Bookmarked,
    Notes,
    Undo,
    Redo,
    Select,
    Hand,
    ZoomOut,
    ZoomIn,
    RotateLeft,
}
impl Glyph {
    fn mask(self, scale: BarScale) -> Option<&'static [u8]> {
        macro_rules! mask {
            ($name:literal) => {
                Some(include_bytes!(concat!("reading_icons/", $name, ".mask")).as_slice())
            };
        }
        macro_rules! window_mask {
            ($name:literal) => {
                match scale {
                    BarScale::Standard => mask!($name),
                    BarScale::Windowed => {
                        Some(include_bytes!(concat!("reading_icons/window/", $name, ".mask")).as_slice())
                    }
                }
            };
        }
        match self {
            // Kept non-Apple icons (10 masks: original prev SVGs and Material Symbols Rounded).
            Self::Sidebar => window_mask!("sidebar"),
            Self::Rotate => window_mask!("prev.rotate-right-crisp"),
            Self::Pen => window_mask!("pen"),
            Self::More => window_mask!("more"),
            Self::Notes => mask!("sticky_note_thin"),
            Self::RotateLeft => mask!("prev.rotate-left-crisp"),
            // Runtime macOS SF Symbols; fall back to bundled Material Symbols Rounded otherwise.
            #[cfg(target_os = "macos")]
            _ => symbols_macos::glyph_mask(self, scale),
            #[cfg(not(target_os = "macos"))]
            _ => None,
        }
    }

    fn fallback_icon(self) -> (crate::ui::Icon, bool) {
        use crate::ui::Icon;
        match self {
            Self::Sidebar => (Icon::LeftPanelOpen, false),
            Self::Back => (Icon::ChevronLeft, false),
            Self::Forward => (Icon::ChevronRight, false),
            Self::Search => (Icon::Search, false),
            Self::Assistant => (Icon::SmartToy, false),
            Self::Width => (Icon::FitWidth, false),
            Self::Page => (Icon::FitPage, false),
            Self::Rotate => (Icon::RotateRight, false),
            Self::Pen => (Icon::EditDocument, false),
            Self::Info => (Icon::Info, false),
            Self::Share => (Icon::Upload, false),
            Self::More => (Icon::MoreVert, false),
            Self::OneColumn => (Icon::Draft, false),
            Self::TwoPages => (Icon::TwoPager, false),
            Self::Bookmark => (Icon::Bookmark, false),
            Self::Bookmarked => (Icon::Bookmark, true),
            Self::Notes => (Icon::StickyNote, false),
            Self::Undo => (Icon::Undo, false),
            Self::Redo => (Icon::Redo, false),
            Self::Select => (Icon::ArrowSelector, false),
            Self::Hand => (Icon::Resize, false),
            Self::ZoomOut => (Icon::ZoomOut, false),
            Self::ZoomIn => (Icon::ZoomIn, false),
            Self::RotateLeft => (Icon::RotateLeft, false),
        }
    }

    fn fallback_size(self, scale: BarScale) -> f32 {
        let base = match self {
            Self::Search => 12.0,
            Self::Back | Self::Forward => 14.0,
            Self::ZoomOut | Self::ZoomIn => 14.0,
            _ => 15.0,
        };
        match self {
            Self::Sidebar
            | Self::Back
            | Self::Forward
            | Self::Search
            | Self::Assistant
            | Self::Width
            | Self::Page
            | Self::Rotate
            | Self::Pen
            | Self::Info
            | Self::Share
            | Self::More => scale.points(base),
            _ => base,
        }
    }

    fn fallback_image<'a, M: 'a>(self, scale: BarScale) -> Element<'a, M> {
        let (glyph, filled) = self.fallback_icon();
        let size = self.fallback_size(scale);
        let text_icon = if filled {
            crate::ui::icon::filled(glyph, size)
        } else {
            crate::ui::icon::icon(glyph, size)
        };
        container(text_icon)
            .center_x(size)
            .center_y(scale.points(26.))
            .into()
    }

    pub fn width(self) -> f32 {
        self.width_at(BarScale::Standard)
    }
    pub(crate) fn width_at(self, scale: BarScale) -> f32 {
        match self.mask(scale) {
            Some(mask) => mask[0] as f32 / 2.,
            None => self.fallback_size(scale),
        }
    }
    pub fn image<'a, M: 'a>(self) -> Element<'a, M> {
        self.image_at(BarScale::Standard)
    }
    pub(crate) fn image_at<'a, M: 'a>(self, scale: BarScale) -> Element<'a, M> {
        match self.mask(scale) {
            Some(mask) => mask_image(mask),
            None => self.fallback_image(scale),
        }
    }
}

/// Markup-strip tool icons loaded from macOS SF Symbols at runtime,
/// falling back to bundled Material Symbols Rounded off macOS.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MarkGlyph {
    Pen,
    Highlight,
    Text,
    Shape,
    Note,
    Sign,
    Redact,
}

impl MarkGlyph {
    fn mask(self) -> Option<&'static [u8]> {
        #[cfg(target_os = "macos")]
        {
            symbols_macos::mark_mask(self)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = self;
            None
        }
    }

    fn fallback_icon(self) -> (crate::ui::Icon, bool) {
        use crate::ui::Icon;
        match self {
            Self::Pen => (Icon::Draw, false),
            Self::Highlight => (Icon::InkHighlighter, false),
            Self::Text => (Icon::TextFields, false),
            Self::Shape => (Icon::Shapes, false),
            Self::Note => (Icon::StickyNote, false),
            Self::Sign => (Icon::Signature, false),
            Self::Redact => (Icon::Rectangle, true),
        }
    }

    fn fallback_image<'a, M: 'a>(self) -> Element<'a, M> {
        let (glyph, filled) = self.fallback_icon();
        let text_icon = if filled {
            crate::ui::icon::filled(glyph, 14.0)
        } else {
            crate::ui::icon::icon(glyph, 14.0)
        };
        container(text_icon).center_x(15.0).center_y(15.0).into()
    }

    pub fn image<'a, M: 'a>(self) -> Element<'a, M> {
        match self.mask() {
            Some(mask) => mask_image(mask),
            None => self.fallback_image(),
        }
    }
}

struct Mask(&'static [u8]);
pub fn mask_image<'a, M: 'a>(mask: &'static [u8]) -> Element<'a, M> {
    Element::new(Mask(mask))
}
thread_local! { static MASKS: RefCell<HashMap<(usize, [u8; 4]), Handle>> = RefCell::default(); }
impl<M> Widget<M, Theme, iced::Renderer> for Mask {
    fn size(&self) -> Size<Length> {
        Size::new(
            (self.0[0] as f32 / 2.).into(),
            (self.0[1] as f32 / 2.).into(),
        )
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        _: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.resolve(self.0[0] as f32 / 2., self.0[1] as f32 / 2., Size::ZERO))
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut iced::Renderer,
        _: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let rgba = style.text_color.into_rgba8();
        let handle = MASKS.with_borrow_mut(|cache| {
            cache
                .entry((self.0.as_ptr() as usize, rgba))
                .or_insert_with(|| {
                    let mask = self.0;
                    let pixels: Vec<u8> = mask[2..]
                        .iter()
                        .flat_map(|a| [rgba[0], rgba[1], rgba[2], *a])
                        .collect();
                    Handle::from_rgba(mask[0] as u32, mask[1] as u32, pixels)
                })
                .clone()
        });
        renderer.draw_image(Image::new(handle), layout.bounds(), *viewport);
    }
}
pub fn hover<'a, M: 'a>(control: impl Into<Element<'a, M>>, label: String) -> Element<'a, M> {
    tooltip(
        control,
        container(text(label).size(11))
            .padding([5, 9])
            .style(|theme| {
                container::Style::default()
                    .background(tone(theme, 0x3d342e, 0x4a4038))
                    .color(Color::from_rgb8(251, 247, 241))
                    .border(iced::border::rounded(7))
            }),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .delay(std::time::Duration::from_millis(450))
    .into()
}
#[cfg(target_os = "macos")]
pub use crate::title_bar_macos::BUTTONS_END as NATIVE_BUTTON_ROOM;

/// Reserve the native buttons, More, and the trailing inset before sizing a panel.
#[cfg(target_os = "macos")]
pub fn beside_pdf_bar<'a, M: 'a>(
    fullscreen: bool,
    panel: impl Fn() -> Element<'a, M> + 'a,
) -> Element<'a, M> {
    let reserve = if fullscreen {
        crate::ui::component::TOOL_WIDTH + 4.
    } else {
        NATIVE_BUTTON_ROOM + BarScale::Windowed.points(crate::ui::component::TOOL_WIDTH) + 2.
    };
    iced::widget::responsive(move |size| {
        container(panel()).max_width((size.width - reserve).max(0.)).into()
    }).width(Length::Shrink).into()
}

pub fn glyph_button<'a, M: Clone + 'a>(
    glyph: Glyph,
    label: String,
    message: Option<M>,
    active: bool,
    gap: f32,
) -> Element<'a, M> {
    glyph_button_with_tail(glyph, label, message, active, gap, 0., BarScale::Standard)
}

/// Extend the click area on the trailing side without disturbing ink spacing.
pub(crate) fn glyph_button_with_tail<'a, M: Clone + 'a>(
    glyph: Glyph,
    label: String,
    message: Option<M>,
    active: bool,
    gap: f32,
    tail: f32,
    scale: BarScale,
) -> Element<'a, M> {
    reading_glyph(
        glyph,
        label,
        message,
        active,
        glyph.width_at(scale) + gap + tail,
        tail,
        false,
        scale,
    )
}

pub fn boxed_glyph<'a, M: Clone + 'a>(
    glyph: Glyph,
    label: String,
    message: Option<M>,
    active: bool,
    width: f32,
) -> Element<'a, M> {
    reading_glyph(glyph, label, message, active, width, 0., true, BarScale::Standard)
}

fn reading_glyph<'a, M: Clone + 'a>(
    glyph: Glyph,
    label: String,
    message: Option<M>,
    active: bool,
    width: f32,
    tail: f32,
    boxed: bool,
    scale: BarScale,
) -> Element<'a, M> {
    let enabled = message.is_some();
    let icon = container(glyph.image_at(scale))
        .padding(iced::Padding::default().right(tail))
        .center_x(Length::Fill)
        .center_y(scale.points(26.));
    let tile = Tile {
        width: if boxed { width } else { glyph.width_at(scale) + scale.points(7.) },
        height: scale.points(26.),
        radius: scale.points(7.),
        tail,
        active,
        enabled,
    };
    let content = iced::widget::stack![icon].push_under(Element::new(tile));
    let button = button(content)
        .width(width)
        .padding(0)
        .height(scale.points(26.))
        .on_press_maybe(message)
        .style(move |theme, status| {
            // A freshly rebuilt iced button reports Disabled until its first update.
            let disabled = !enabled && status == button::Status::Disabled;
            button::Style {
                text_color: if disabled {
                    tone(theme, 0xc9bcb0, 0x5c524a)
                } else if active {
                    tone(theme, 0x9a4027, 0xf0947a)
                } else {
                    ink(theme)
                },
                border: iced::border::rounded(7),
                ..Default::default()
            }
        });
    hover(crate::ui::bound::Bound::new(glyph, button), label)
}

/// The icon determines the hit bounds; the painted tile may extend past them.
pub(crate) fn find_arrow<'a, M: Clone + 'a>(icon: Element<'a, M>, message: Option<M>, scale: BarScale) -> Element<'a, M> {
    let enabled = message.is_some();
    let tile = Tile {
        width: scale.points(21.),
        height: scale.points(20.),
        radius: scale.points(7.),
        tail: 0.,
        active: false,
        enabled,
    };
    button(iced::widget::stack![icon].push_under(Element::new(tile)))
        .padding(0)
        .on_press_maybe(message)
        .style(move |theme,_| button::Style {
            text_color: if enabled { ink(theme) } else { muted(theme) },
            ..Default::default()
        }).into()
}

pub fn choice_style(t: &Theme, s: button::Status, selected: bool) -> button::Style {
    let hov = matches!(s, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: if selected {
            Some(tone(t, 0xf4ddd3, 0x3d2a22).into())
        } else {
            hov.then(|| field(t).into())
        },
        text_color: if s == button::Status::Disabled {
            tone(t, 0xc9bcb0, 0x5c524a)
        } else if selected {
            tone(t, 0x9a4027, 0xf0947a)
        } else {
            ink(t)
        },
        border: iced::border::rounded(7),
        ..Default::default()
    }
}

/// The photo and Markdown layouts have no drawn replacement. Match only
/// the shared glyphs and keep their established hit areas and overflow.
pub fn document_tool<'a, M: Clone + 'a>(
    icon: crate::ui::Icon,
    name: String,
    selected: bool,
    action: Option<M>,
) -> Element<'a, M> {
    use crate::ui::{Icon, component};
    #[cfg(target_os = "macos")]
    {
        let glyph = match icon {
            Icon::LeftPanelOpen | Icon::LeftPanelClose => Some(Glyph::Sidebar),
            Icon::FitPage => Some(Glyph::Page),
            Icon::RotateRight => Some(Glyph::Rotate),
            Icon::EditDocument => Some(Glyph::Pen),
            Icon::Info => Some(Glyph::Info),
            Icon::SmartToy => Some(Glyph::Assistant),
            _ => None,
        };
        if let Some(glyph) = glyph {
            return glyph_button(
                glyph,
                name,
                action,
                selected,
                component::TOOL_WIDTH - glyph.width(),
            );
        }
    }
    match action {
        Some(msg) if selected => component::toggle_tool(icon, name, true, msg),
        msg => component::tool(icon, name, msg),
    }
}

pub fn document_toolbar<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    use crate::ui::component;
    #[cfg(target_os = "macos")]
    if !component::floating_bars_enabled() {
        // Keep the same 56-point viewport boundary on both document types.
        return container(
            container(content)
                .padding([0, 8])
                .width(Length::Fill)
                .height(46)
                .align_y(Center),
        )
        .width(Length::Fill)
        .height(component::TOOLBAR_HEIGHT)
        .style(paper)
        .into();
    }
    component::toolbar(content)
}

/// The Markdown find field keeps its match counter, movement commands and
/// editable input. It uses the PDF reader's field artwork and shortcut hint.
pub fn document_search<'a, M: Clone + 'a>(
    input: iced::widget::text_input::TextInput<'a, M>,
    trailing: Vec<Element<'a, M>>,
    width: f32,
    empty: bool,
) -> Element<'a, M> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = empty;
        crate::ui::component::search_bar(input, trailing, width)
    }
    #[cfg(target_os = "macos")]
    {
        let mut row = iced::widget::row![
            Glyph::Search.image(),
            input
                .size(11.5)
                .padding(0)
                .width(Length::Fill)
                .style(crate::ui::style::bare_field)
        ]
        .align_y(Center)
        .spacing(5);
        if empty {
            if let Some(keys) = crate::shortcuts::label(crate::shortcuts::Action::Find) {
                row = row.push(text(keys).size(10.5));
            }
        } else {
            row = row.extend(trailing);
        }
        hover(
            container(row)
                .width(width)
                .height(28)
                .align_y(Center)
                .padding([0, 8])
                .clip(true)
                .style(|theme| {
                    container::Style::default()
                        .background(field(theme))
                        .color(muted(theme))
                        .border(
                            iced::border::rounded(8)
                                .width(1)
                                .color(Color::from_rgba8(90, 60, 40, 0.07)),
                        )
                }),
            crate::fl!("markdown-search"),
        )
    }
}

#[cfg(test)]
mod symbol_tests {
    use super::*;

    const KEPT_STANDARD: [Glyph; 6] = [
        Glyph::Sidebar,
        Glyph::Rotate,
        Glyph::Pen,
        Glyph::More,
        Glyph::Notes,
        Glyph::RotateLeft,
    ];

    const KEPT_WINDOWED: [Glyph; 4] = [Glyph::Sidebar, Glyph::Rotate, Glyph::Pen, Glyph::More];

    const SF_WINDOWED: [Glyph; 8] = [
        Glyph::Back,
        Glyph::Forward,
        Glyph::Search,
        Glyph::Assistant,
        Glyph::Width,
        Glyph::Page,
        Glyph::Info,
        Glyph::Share,
    ];

    const SF_STANDARD_ONLY: [Glyph; 10] = [
        Glyph::OneColumn,
        Glyph::TwoPages,
        Glyph::Bookmark,
        Glyph::Bookmarked,
        Glyph::Undo,
        Glyph::Redo,
        Glyph::Select,
        Glyph::Hand,
        Glyph::ZoomOut,
        Glyph::ZoomIn,
    ];

    const ALL_MARKS: [MarkGlyph; 7] = [
        MarkGlyph::Pen,
        MarkGlyph::Highlight,
        MarkGlyph::Text,
        MarkGlyph::Shape,
        MarkGlyph::Note,
        MarkGlyph::Sign,
        MarkGlyph::Redact,
    ];

    fn ink_bounds(mask: &[u8]) -> (usize, usize, usize, usize, u8) {
        let w = mask[0] as usize;
        let h = mask[1] as usize;
        assert_eq!(mask.len(), 2 + w * h, "mask header disagrees with payload");
        let pixels = &mask[2..];
        let mut y0 = h;
        let mut y1 = 0;
        let mut x0 = w;
        let mut x1 = 0;
        let mut max_a = 0u8;
        for y in 0..h {
            for x in 0..w {
                let a = pixels[y * w + x];
                if a > max_a {
                    max_a = a;
                }
                if a >= 20 {
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                }
            }
        }
        assert!(max_a >= 200, "mask has weak/empty ink: max_a={max_a}");
        assert!(y0 <= y1 && x0 <= x1, "mask has no visible ink");
        (x0, x1, y0, y1, max_a)
    }

    #[test]
    fn kept_custom_and_material_masks_stay_intact() {
        for glyph in KEPT_STANDARD {
            let mask = glyph.mask(BarScale::Standard).expect("kept standard mask");
            assert_eq!(mask[1], 52, "{glyph:?} standard height");
            let (x0, x1, y0, y1, _) = ink_bounds(mask);
            assert_eq!(x0, 0, "{glyph:?} should be trimmed on left");
            assert_eq!(x1, mask[0] as usize - 1, "{glyph:?} should be trimmed on right");
            assert!(y0 >= 8 && y1 <= 40, "{glyph:?} standard baseline y=[{y0}..{y1}]");
        }
        for glyph in KEPT_WINDOWED {
            let mask = glyph.mask(BarScale::Windowed).expect("kept windowed mask");
            assert_eq!(mask[1], 70, "{glyph:?} windowed height");
            let (x0, x1, y0, y1, _) = ink_bounds(mask);
            assert_eq!(x0, 0, "{glyph:?} windowed should be trimmed on left");
            assert_eq!(
                x1,
                mask[0] as usize - 1,
                "{glyph:?} windowed should be trimmed on right"
            );
            assert!(
                y0 >= 10 && y1 <= 54,
                "{glyph:?} windowed baseline y=[{y0}..{y1}]"
            );
        }
    }

    #[test]
    fn fallback_icons_are_defined_for_every_glyph_and_mark() {
        for glyph in KEPT_STANDARD
            .into_iter()
            .chain(SF_WINDOWED)
            .chain(SF_STANDARD_ONLY)
        {
            for scale in [BarScale::Standard, BarScale::Windowed] {
                assert!(glyph.fallback_size(scale) > 0.0);
                let _ = glyph.fallback_image::<()>(scale);
                assert!(glyph.width_at(scale) > 0.0);
            }
        }
        for mark in ALL_MARKS {
            let _ = mark.fallback_image::<()>();
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn runtime_sf_symbols_render_aligned_and_reuse_cache() {
        // Standard scale: all 17 reading-bar SF Symbols.
        for glyph in SF_WINDOWED.into_iter().chain(SF_STANDARD_ONLY) {
            let first = glyph
                .mask(BarScale::Standard)
                .unwrap_or_else(|| panic!("missing Standard SF Symbol for {glyph:?}"));
            let second = glyph
                .mask(BarScale::Standard)
                .expect("cached Standard SF Symbol");
            assert!(
                std::ptr::eq(first.as_ptr(), second.as_ptr()),
                "{glyph:?} standard mask was not reused from cache"
            );
            assert_eq!(first[1], 52, "{glyph:?} standard canvas height");
            let (x0, x1, y0, y1, _) = ink_bounds(first);
            assert_eq!(x0, 0, "{glyph:?} left margin not trimmed");
            assert_eq!(x1, first[0] as usize - 1, "{glyph:?} right margin not trimmed");
            // Same baseline band as the kept 52 px masks (y in 8..=40).
            assert!(
                y0 >= 7 && y1 <= 41,
                "{glyph:?} standard vertical bounds out of baseline band: y=[{y0}..{y1}]"
            );
        }

        // Windowed scale: all 8 ordinary-bar SF Symbols grow onto the 70 px canvas.
        for glyph in SF_WINDOWED {
            let std_mask = glyph.mask(BarScale::Standard).expect("standard mask");
            let win_first = glyph
                .mask(BarScale::Windowed)
                .unwrap_or_else(|| panic!("missing Windowed SF Symbol for {glyph:?}"));
            let win_second = glyph
                .mask(BarScale::Windowed)
                .expect("cached Windowed SF Symbol");
            assert!(
                std::ptr::eq(win_first.as_ptr(), win_second.as_ptr()),
                "{glyph:?} windowed mask was not reused from cache"
            );
            assert_eq!(win_first[1], 70, "{glyph:?} windowed canvas height");
            assert!(
                win_first[0] > std_mask[0],
                "{glyph:?} windowed width ({}) should exceed standard ({})",
                win_first[0],
                std_mask[0]
            );
            let (x0, x1, y0, y1, _) = ink_bounds(win_first);
            assert_eq!(x0, 0, "{glyph:?} windowed left margin not trimmed");
            assert_eq!(
                x1,
                win_first[0] as usize - 1,
                "{glyph:?} windowed right margin not trimmed"
            );
            assert!(
                y0 >= 10 && y1 <= 55,
                "{glyph:?} windowed vertical bounds out of baseline band: y=[{y0}..{y1}]"
            );
        }

        // Markup strip: all 7 SF Symbols render into centered 30x30 Retina squares.
        for mark in ALL_MARKS {
            let first = mark
                .mask()
                .unwrap_or_else(|| panic!("missing markup SF Symbol for {mark:?}"));
            let second = mark.mask().expect("cached markup SF Symbol");
            assert!(
                std::ptr::eq(first.as_ptr(), second.as_ptr()),
                "{mark:?} mask was not reused from cache"
            );
            assert_eq!((first[0], first[1]), (30, 30), "{mark:?} should be 30x30");
            let (x0, x1, y0, y1, _) = ink_bounds(first);
            assert!(
                x0 >= 1 && x1 <= 28 && y0 >= 1 && y1 <= 28,
                "{mark:?} ink touches edge unexpectedly: x=[{x0}..{x1}], y=[{y0}..{y1}]"
            );
        }

        // Unknown symbol names return None cleanly without panicking.
        assert!(
            symbols_macos::try_render_by_name_for_test("prev.nonexistent.symbol.test").is_none()
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn runtime_sf_symbols_are_thread_safe_under_parallel_access() {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(|| {
                    for glyph in SF_WINDOWED {
                        let s = glyph.mask(BarScale::Standard).expect("std");
                        let w = glyph.mask(BarScale::Windowed).expect("win");
                        assert_eq!(s[1], 52);
                        assert_eq!(w[1], 70);
                    }
                    for mark in ALL_MARKS {
                        let m = mark.mask().expect("mark");
                        assert_eq!((m[0], m[1]), (30, 30));
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().expect("symbol worker thread panicked");
        }
    }
}
