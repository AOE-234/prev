//! Expanded controls for a full-screen PDF, using the actual reading column width.
use super::*;
use crate::pdf::viewer::ReadingPointer;

const BOX_PADDING: f32 = 4.;
const CHOICE_PADDING: f32 = 12.;
const LAYOUT: [Glyph; 2] = [Glyph::OneColumn, Glyph::TwoPages];
const POINTER: [Glyph; 2] = [Glyph::Select, Glyph::Hand];
const RIGHT_BEFORE_MORE: [Glyph; 8] = [
    Glyph::Assistant,
    Glyph::Width,
    Glyph::Page,
    Glyph::RotateLeft,
    Glyph::Rotate,
    Glyph::Pen,
    Glyph::Info,
    Glyph::Share,
];

fn choice_width([first, second]: [Glyph; 2]) -> f32 {
    first.width().max(second.width()) + CHOICE_PADDING
}

impl PdfWindow {
    pub(super) fn expanded_bar<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        width: f32,
        name: &str,
        page: &str,
        title_width: f32,
    ) -> Option<Element<'a, Message>> {
        let bookmark = if self.bookmarks.iter().any(|b| b.page == viewer.current) {
            Glyph::Bookmarked
        } else {
            Glyph::Bookmark
        };
        let middle = [
            Glyph::ZoomOut,
            Glyph::ZoomIn,
            bookmark,
            Glyph::Notes,
            Glyph::Undo,
            Glyph::Redo,
        ];
        let boxes = 4. * BOX_PADDING + 2. * (choice_width(LAYOUT) + choice_width(POINTER));
        let icons = LEFT
            .iter()
            .chain(&middle)
            .chain(&RIGHT_BEFORE_MORE)
            .chain([&Glyph::More]);
        let ink: f32 = icons.map(|g| g.width()).sum();
        // Four points at each outer edge. Every free button contributes one
        // gap across its two hit-area margins. Complete the two margins at
        // the heading and boxes, and put one full gap between the boxes.
        let fixed = 8. + ink + boxes + title_width;
        let gap_count = (LEFT.len() + middle.len() + RIGHT_BEFORE_MORE.len() + 1) as f32 + 3.;
        let target = (240. + (width - 1512.) * 40. / 216.).clamp(200., 300.);
        let (gap, search, side) = (34..=40).rev().find_map(|g| {
            let gap = g as f32;
            let free = width - fixed - gap_count * gap;
            // Redo and Assistant each contribute half a gap to the 80 clear points.
            let search = target.min(free - (160. - gap));
            let minimum = if g == 34 { 160. } else { 200. };
            (search >= minimum).then_some((gap, search, (free - search) / 2.))
        })?;
        if viewer.reading_pointer.get() == ReadingPointer::Hidden {
            viewer.reading_pointer.set(ReadingPointer::Select);
        }
        let buttons = |icons: &[Glyph]| {
            iced::widget::Row::with_children(
                icons.iter().map(|&g| self.reading_button(viewer, g, gap)),
            )
            .align_y(Center)
        };
        let choices = |icons: [Glyph; 2]| {
            let width = choice_width(icons);
            let row = iced::widget::Row::with_children(icons.into_iter().map(|g| {
                bar::boxed_glyph(
                    g,
                    tip(g),
                    self.bar_message(viewer, g),
                    Self::reading_active(viewer, g),
                    width,
                )
            }))
            .align_y(Center);
            container(row)
                .padding([0., BOX_PADDING])
                .height(28)
                .align_y(Center)
                .style(|theme| {
                    container::Style::default()
                        .background(bar::field(theme))
                        .border(
                            iced::border::rounded(8)
                                .width(1)
                                .color(Color::from_rgba8(90, 60, 40, 0.07)),
                        )
                })
        };
        let row = iced::widget::row![
            buttons(&LEFT),
            space().width(gap / 2.),
            self.reading_heading(viewer, name, page, title_width, true),
            space().width(gap),
            choices(LAYOUT),
            space().width(gap),
            choices(POINTER),
            space().width(gap / 2.),
            buttons(&middle),
            space().width(side),
            iced::widget::opaque(self.reading_search(viewer, search)),
            space().width(side),
            buttons(&RIGHT_BEFORE_MORE),
            self.more_button(viewer, &[], gap, 0.)
        ]
        .align_y(Center);
        Some(
            container(row)
                .padding([0., 4.])
                .height(Fill)
                .align_y(Center)
                .into(),
        )
    }
}
