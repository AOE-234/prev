//! Mac PDF reading controls. All document actions go through the window's
//! existing messages. Only opening the existing native Share menu is new.
mod fullscreen;

use super::*;
use crate::ui::reading::{self as bar, BarScale, Glyph};
use iced::widget::{button, text as label};

const POPOVER_GAP: f32 = 4.; // scramble-ui's gap below its anchor
const SEARCH_BASIS: f32 = 110.;
const SEARCH_CAP: f32 = 160.;
const NAME_FIRST: f32 = 100.;
const NAME_CAP: f32 = 240.;
const WIDE_NAME_CAP: f32 = 320.;
const HIDE_FIRST: [Glyph; 10] = [
    Glyph::Assistant,
    Glyph::Share,
    Glyph::Info,
    Glyph::Page,
    Glyph::Rotate,
    Glyph::Width,
    Glyph::Pen,
    Glyph::Sidebar,
    Glyph::Back,
    Glyph::Forward,
];
const RIGHT: [Glyph; 8] = [
    Glyph::Assistant,
    Glyph::Width,
    Glyph::Page,
    Glyph::Rotate,
    Glyph::Pen,
    Glyph::Info,
    Glyph::Share,
    Glyph::More,
];
const LEFT: [Glyph; 3] = [Glyph::Sidebar, Glyph::Back, Glyph::Forward];

struct OrdinaryBar {
    leading: f32,
    trailing: f32,
    gap: f32,
    tail: f32,
    hidden: &'static [Glyph],
    left_to_title: f32,
    title_width: f32,
    search_width: f32,
    between: f32,
    remaining: f32,
}

impl OrdinaryBar {
    fn fit(width: f32, fullscreen: bool, scale: BarScale, natural: f32, title_floor: f32) -> Self {
        let wide = ((width - 900.) / 600.).clamp(0., 1.);
        let (small_gap, large_gap) = match scale {
            BarScale::Standard => (17., 32.),
            BarScale::Windowed => (23., 43.),
        };
        let gap = ((small_gap + wide * (large_gap - small_gap)) * 2.).round() / 2.;
        let margin: f32 = if width < 320. { 2. } else { 8. };
        let leading = if fullscreen {
            margin
        } else {
            bar::NATIVE_BUTTON_ROOM
        };
        let more_with_gap = Glyph::More.width_at(scale) + gap;
        let more_width = more_with_gap.max(scale.points(component::TOOL_WIDTH));
        let tail = more_width - more_with_gap;
        let trailing = (margin - tail).max(if width < 320. { 2. } else { 5. });
        let inner = width - leading - trailing - more_width;
        let free = |hidden: &[Glyph]| {
            inner
                - LEFT
                    .iter()
                    .chain(&RIGHT[..7])
                    .filter(|g| !hidden.contains(g))
                    .map(|g| g.width_at(scale) + gap)
                    .sum::<f32>()
        };
        // The first right button supplies half an icon gap on Search's right.
        let room_for_text = |hidden: &[Glyph]| free(hidden) - 12. + gap / 2.;
        let mut count = 0;
        while count < 7 && room_for_text(&HIDE_FIRST[..count]) < title_floor + SEARCH_BASIS + 32. {
            count += 1;
        }
        let has_search = room_for_text(&HIDE_FIRST[..count]) >= title_floor + SEARCH_BASIS + 32.;
        let has_title = has_search || free(&HIDE_FIRST[..count]) >= title_floor + 12.;
        while count < HIDE_FIRST.len() && free(&HIDE_FIRST[..count]) < 0. {
            count += 1;
        }
        let hidden = &HIDE_FIRST[..count];
        let left_to_title = if has_title { 12. } else { 0. };
        let available = (free(hidden) - left_to_title).max(0.);
        let optical = available + gap / 2.;
        let min_gap = ((optical - title_floor - SEARCH_BASIS) / 2.).clamp(16., 28.);
        let text_room = optical - 2. * min_gap;
        let title_first = natural.min(NAME_FIRST).max(title_floor);
        let title_cap = if gap == large_gap { WIDE_NAME_CAP } else { NAME_CAP };
        let search_width = if has_search {
            (text_room - title_first).clamp(SEARCH_BASIS, SEARCH_CAP)
        } else {
            0.
        };
        let title_width = if has_search {
            natural
                .min(title_cap.max(title_floor))
                .min((text_room - search_width).max(title_floor))
        } else if has_title {
            natural.min(title_cap).min(available)
        } else {
            0.
        };
        let remaining = (available - title_width - search_width).max(0.);
        let between = (remaining / 2. + gap / 4.).min(remaining);
        Self {
            leading,
            trailing,
            gap,
            tail,
            hidden,
            left_to_title,
            title_width,
            search_width,
            between,
            remaining,
        }
    }
}

fn named(name: String, action: Option<Action>) -> String {
    match action.and_then(crate::shortcuts::label) {
        Some(key) => format!("{name}  {key}"),
        None => name,
    }
}
fn tip(glyph: Glyph) -> String {
    let (name, action) = match glyph {
        Glyph::Sidebar => (crate::fl!("pdf-sidebar"), None),
        Glyph::Back => (crate::fl!("menu-back"), Some(Action::Back)),
        Glyph::Forward => (crate::fl!("menu-forward"), Some(Action::Forward)),
        Glyph::OneColumn => (crate::fl!("reading-one-page"), None),
        Glyph::TwoPages => (crate::fl!("reading-two-pages"), None),
        Glyph::Bookmark | Glyph::Bookmarked => {
            (crate::fl!("reading-bookmark"), Some(Action::ToggleBookmark))
        }
        Glyph::Notes => (crate::fl!("menu-notes"), Some(Action::NotesSidebar)),
        Glyph::Undo => (crate::fl!("pdf-undo"), Some(Action::Undo)),
        Glyph::Redo => (crate::fl!("pdf-redo"), Some(Action::Redo)),
        Glyph::Select => (crate::fl!("markup-tool-select"), None),
        Glyph::Hand => (crate::fl!("reading-move-page"), None),
        Glyph::ZoomOut => (crate::fl!("menu-zoom-out"), Some(Action::ZoomOut)),
        Glyph::ZoomIn => (crate::fl!("menu-zoom-in"), Some(Action::ZoomIn)),
        Glyph::RotateLeft => (crate::fl!("pdf-rotate-left"), Some(Action::RotateLeft)),
        Glyph::Search => (crate::fl!("pdf-search"), Some(Action::Find)),
        Glyph::Assistant => (crate::fl!("assistant-title"), None),
        Glyph::Width => (crate::fl!("pdf-fit-width"), None),
        Glyph::Page => (crate::fl!("pdf-fit-page"), Some(Action::ZoomToFit)),
        Glyph::Rotate => (crate::fl!("pdf-rotate-right"), Some(Action::RotateRight)),
        Glyph::Pen => (crate::fl!("pdf-markup"), Some(Action::ShowMarkup)),
        Glyph::Info => (crate::fl!("pdf-inspector"), Some(Action::Inspector)),
        Glyph::Share => (crate::fl!("menu-share"), None),
        Glyph::More => (ui::labels::get().more.to_string(), None),
    };
    named(name, action)
}
impl PdfWindow {
    fn bar_message(&self, viewer: &PdfViewer, glyph: Glyph) -> Option<Message> {
        Some(match glyph {
            Glyph::Sidebar => Message::ShowSidebar(if self.sidebar.is_some() {
                None
            } else {
                Some(Sidebar::Thumbnails)
            }),
            Glyph::Back => {
                return viewer
                    .can_go_back()
                    .then_some(Message::Viewer(PdfMessage::Back));
            }
            Glyph::Forward => {
                return viewer
                    .can_go_forward()
                    .then_some(Message::Viewer(PdfMessage::Forward));
            }
            Glyph::Width => Message::Viewer(PdfMessage::Zoom(Zoom::FitWidth)),
            Glyph::Page => Message::Viewer(PdfMessage::Zoom(Zoom::FitPage)),
            Glyph::Rotate => Message::PageAction(PageAction::RotateRight),
            Glyph::Pen => Message::ToggleMarkupBar,
            Glyph::Info => Message::ToggleInspector,
            Glyph::Share => Message::ShowShareMenu,
            Glyph::Assistant => Message::OpenReadingAssistant,
            Glyph::More => {
                Message::Overflow((self.overflow != Some(Bar::Main)).then_some(Bar::Main))
            }
            Glyph::OneColumn => Message::ModeSelected(ModeChoice(ViewMode::Continuous)),
            Glyph::TwoPages => Message::ModeSelected(ModeChoice(ViewMode::TwoPages)),
            Glyph::Bookmark | Glyph::Bookmarked => Message::ReadingShortcut(Action::ToggleBookmark),
            Glyph::Notes => Message::ShowSidebar(
                (self.sidebar != Some(Sidebar::Notes)).then_some(Sidebar::Notes),
            ),
            Glyph::Undo => {
                return viewer
                    .edit
                    .history
                    .can_undo()
                    .then_some(Message::ReadingShortcut(Action::Undo));
            }
            Glyph::Redo => {
                return viewer
                    .edit
                    .history
                    .can_redo()
                    .then_some(Message::ReadingShortcut(Action::Redo));
            }
            Glyph::Select => Message::Edit(EditMessage::SetTool(crate::pdf::markup::Tool::Select)),
            Glyph::Hand => Message::ChooseReadingHand,
            Glyph::ZoomOut => Message::ReadingShortcut(Action::ZoomOut),
            Glyph::ZoomIn => Message::ReadingShortcut(Action::ZoomIn),
            Glyph::RotateLeft => Message::PageAction(PageAction::RotateLeft),
            Glyph::Search => return None,
        })
    }

    fn bar_scale(&self) -> BarScale {
        if self.fullscreen || self.image_mode {
            BarScale::Standard
        } else {
            BarScale::Windowed
        }
    }

    pub(super) fn reading_bar_height(&self) -> f32 {
        match self.bar_scale() {
            BarScale::Standard => 46.,
            BarScale::Windowed => crate::title_bar_macos::PDF_BAR_HEIGHT,
        }
    }

    fn reading_button<'a>(
        &self,
        viewer: &PdfViewer,
        glyph: Glyph,
        gap: f32,
    ) -> Element<'a, Message> {
        let active =
            Self::reading_active(viewer, glyph) || (glyph == Glyph::Pen && self.markup_bar);
        bar::glyph_button_with_tail(
            glyph,
            tip(glyph),
            self.bar_message(viewer, glyph),
            active,
            gap,
            0.,
            self.bar_scale(),
        )
    }

    fn reading_active(viewer: &PdfViewer, glyph: Glyph) -> bool {
        (glyph == Glyph::Width && viewer.fit == Fit::Width)
            || (glyph == Glyph::Page && viewer.fit == Fit::Page)
            || (glyph == Glyph::OneColumn && viewer.mode == ViewMode::Continuous)
            || (glyph == Glyph::TwoPages && viewer.mode == ViewMode::TwoPages)
            || glyph == Glyph::Bookmarked
            || (viewer.edit.tool == crate::pdf::markup::Tool::Select
                && match glyph {
                    Glyph::Select => !viewer.hand_active(),
                    Glyph::Hand => viewer.hand_active(),
                    _ => false,
                })
    }
    pub(super) fn toolbar<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
        container(iced::widget::responsive(move |size| {
            self.toolbar_at(viewer, size.width)
        }))
        .width(Fill)
        .height(self.reading_bar_height())
        .align_y(Center)
        .style(bar::paper)
        .into()
    }
    pub(super) fn toolbar_at<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        width: f32,
    ) -> Element<'a, Message> {
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        let page = viewer.page_label(viewer.current);
        let current = self.page_input.as_deref().unwrap_or(&page);
        let scale = self.bar_scale();
        let page_size = scale.points(10.5);
        let title_floor = measure(&crate::fl!("reading-page"), page_size, ui::font::TEXT).ceil()
            + page_number_width(current, scale)
            + scale.points(4.)
            + measure(
                &crate::fl!("pdf-page-of", count = viewer.page_count()),
                page_size,
                ui::font::TEXT,
            )
            .ceil();
        let natural = measure(&name, scale.points(12.5), semibold()).ceil().max(title_floor);
        if self.fullscreen
            && !self.image_mode
            && let Some(row) = self.expanded_bar(viewer, width, &name, &page, natural.min(200.))
        {
            return row;
        }
        viewer
            .reading_pointer
            .set(super::super::viewer::ReadingPointer::Hidden);
        let OrdinaryBar {
            leading,
            trailing,
            gap,
            tail,
            hidden,
            left_to_title,
            title_width,
            search_width,
            between,
            remaining,
        } = OrdinaryBar::fit(width, self.fullscreen, scale, natural, title_floor);
        let mut buttons = iced::widget::Row::new().align_y(Center);
        for key in LEFT.into_iter().filter(|g| !hidden.contains(g)) {
            buttons = buttons.push(self.reading_button(viewer, key, gap));
        }
        let mut row = iced::widget::Row::new()
            .align_y(Center)
            .push(iced::widget::opaque(buttons))
            .push(space().width(left_to_title))
            .push(if title_width > 0. {
                self.reading_heading(viewer, &name, &page, title_width, false)
            } else {
                space().into()
            })
            .push(space().width(between))
            .push(if search_width > 0. {
                iced::widget::opaque(self.reading_search(viewer, search_width))
            } else {
                space().into()
            })
            .push(space().width(remaining - between));
        for key in RIGHT.into_iter().filter(|g| !hidden.contains(g)) {
            if key == Glyph::More {
                row = row.push(self.more_button(viewer, hidden, gap, tail));
            } else {
                row = row.push(self.reading_button(viewer, key, gap));
            }
        }
        let controls = container(row)
            .padding(iced::Padding::default().left(leading).right(trailing))
            .height(Fill)
            .align_y(Center);
        iced::widget::stack![self.reading_title_surface(), controls].into()
    }

    fn reading_heading<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        name: &str,
        page: &str,
        title_width: f32,
        align_to_box: bool,
    ) -> Element<'a, Message> {
        let size = self.bar_scale().points(12.5);
        let shown = fit_text(name, size, semibold(), title_width);
        let title = label(shown)
            .font(semibold())
            .size(size)
            .wrapping(text::Wrapping::None)
            .style(|t| text::Style {
                color: Some(bar::title(t)),
            });
        // Short names and ellipses keep their trailing edge beside the layout box.
        let title = if align_to_box {
            title
                .width(Fill)
                .align_x(iced::alignment::Horizontal::Right)
        } else {
            title
        };
        iced::widget::column![title, self.page_subtitle(viewer, page)]
            .clip(true)
            .width(title_width)
            .into()
    }

    pub(super) fn reading_title_surface(&self) -> Element<'_, Message> {
        // Controls see the press first. Leave the outermost five points
        // free for AppKit’s top and corner resize hit regions.
        let background = iced::widget::mouse_area(space().width(Fill).height(Fill));
        let background = if self.fullscreen {
            background
        } else {
            background.on_press(Message::ReadingBarPressed)
        };
        container(background)
            .padding(iced::Padding::default().top(5).left(5).right(5))
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn page_subtitle<'a>(&'a self, viewer: &PdfViewer, page: &str) -> Element<'a, Message> {
        let current = self.page_input.as_deref().unwrap_or(page);
        let scale = self.bar_scale();
        let small = |s| {
            label(s)
                .size(scale.points(10.5))
                .wrapping(text::Wrapping::None)
                .style(|t| text::Style {
                    color: Some(bar::muted(t)),
                })
        };
        let number = text_input("", current)
            .size(scale.points(10.5))
            .padding(0)
            .width(page_number_width(current, scale))
            .id(self.page_input_id.clone())
            .on_input(Message::PageInputChanged)
            .on_submit(Message::PageInputSubmitted)
            .style(|t, s| {
                let mut style = input_style(t, s);
                style.value = bar::muted(t);
                style
            });
        bar::hover(
            iced::widget::row![
                small(crate::fl!("reading-page")),
                number,
                small(crate::fl!("pdf-page-of", count = viewer.page_count()))
            ]
            .align_y(Center)
            .spacing(scale.points(2.)),
            named(crate::fl!("menu-go-to-page"), Some(Action::GoToPage)),
        )
    }
    fn reading_search<'a>(&'a self, viewer: &'a PdfViewer, width: f32) -> Element<'a, Message> {
        let scale = self.bar_scale();
        let search = &viewer.search;
        let input = text_input(
            crate::i18n::lasting(crate::fl!("pdf-search")),
            &search.query,
        )
        .id(self.search_id.clone())
        .size(scale.points(11.5))
        .padding(0)
        .width(Fill)
        .align_x(ui::dir::input_align(&search.query))
        .on_input(|q| Message::Viewer(PdfMessage::SearchChanged(q)))
        .on_submit(Message::Viewer(PdfMessage::NextMatch))
        .style(input_style);
        let mut row = iced::widget::row![Glyph::Search.image_at(scale), input]
            .align_y(Center)
            .spacing(5);
        if search.query.trim().is_empty() {
            if let Some(keys) = crate::shortcuts::label(Action::Find) {
                row = row.push(label(keys).size(scale.points(10.5)));
            }
        } else {
            let total = search.matches.len();
            let current = search.current.map_or(0, |i| i + 1);
            let status = match (total, search.finished) {
                (0, true) => crate::fl!("pdf-search-not-found"),
                (0, false) => crate::fl!("pdf-searching"),
                (_, true) => crate::fl!("pdf-search-match", current = current, total = total),
                (_, false) => crate::fl!("pdf-search-match-more", current = current, total = total),
            };
            if width >= 195. {
                row = row.push(label(status).size(scale.points(10.)));
            }
            for (icon, action, msg) in [
                (
                    Icon::KeyboardArrowUp,
                    Action::FindPrevious,
                    PdfMessage::PreviousMatch,
                ),
                (
                    Icon::KeyboardArrowDown,
                    Action::FindNext,
                    PdfMessage::NextMatch,
                ),
            ] {
                row = row.push(bar::hover(
                    bar::find_arrow(
                        icon::icon(icon, scale.points(14.)).into(),
                        (total > 0).then_some(Message::Viewer(msg)),
                        scale,
                    ),
                    named(
                        if action == Action::FindNext {
                            crate::fl!("menu-find-next")
                        } else {
                            crate::fl!("menu-find-previous")
                        },
                        Some(action),
                    ),
                ));
            }
        }
        bar::hover(
            container(row)
                .width(width)
                .clip(true)
                .height(scale.points(28.))
                .align_y(Center)
                .padding([0, 8])
                .style(move |t| {
                    container::Style::default()
                        .background(bar::field(t))
                        .color(bar::muted(t))
                        .border(
                            iced::border::rounded(scale.points(8.))
                                .width(1)
                                .color(Color::from_rgba8(90, 60, 40, 0.07)),
                        )
                }),
            tip(Glyph::Search),
        )
    }

    fn more_button<'a>(
        &'a self,
        viewer: &'a PdfViewer,
        hidden: &'a [Glyph],
        gap: f32,
        tail: f32,
    ) -> Element<'a, Message> {
        let key = Glyph::More;
        let anchor = bar::glyph_button_with_tail(
            key,
            tip(key),
            self.bar_message(viewer, key),
            false,
            gap,
            tail,
            self.bar_scale(),
        );
        let height = self.reading_bar_height();
        // Anchor the menu to the whole bar and scroll it in the remaining height.
        let anchor = container(anchor).center_y(height);
        let menu = (self.overflow == Some(Bar::Main)).then(|| {
            iced::widget::responsive(move |viewport| {
                container(self.reading_menu(viewer, hidden))
                    .max_height((viewport.height - height - POPOVER_GAP).max(0.))
                    .into()
            })
            .width(Length::Shrink)
            .height(Length::Shrink)
            .into()
        });
        ui::popover::popover(anchor, menu, Message::Overflow(None))
            .close_on_choice()
            .into()
    }

    fn reading_menu<'a>(&'a self, viewer: &'a PdfViewer, hidden: &[Glyph]) -> Element<'a, Message> {
        let mode_row = iced::widget::Row::with_children(MODES.into_iter().map(|mode| {
            let name = match mode.0 {
                ViewMode::Continuous => crate::fl!("reading-scrolling"),
                ViewMode::SinglePage => crate::fl!("reading-one"),
                ViewMode::TwoPages => crate::fl!("reading-two"),
            };
            let selected = viewer.mode == mode.0;
            let portion = 16 + measure(&name, 10.5, iced::Font::DEFAULT).ceil() as u16;
            Element::from(
                button(
                    container(label(name).size(10.5).wrapping(text::Wrapping::None)).center_x(Fill),
                )
                .width(Length::FillPortion(portion))
                .padding([4, 1])
                .style(move |t, s| {
                    let mut style = bar::choice_style(t, s, selected);
                    if selected {
                        style.background = Some(bar::tone(t, 0xfffdfa, 0x44372f).into());
                    }
                    style
                })
                .on_press(Message::ModeSelected(mode)),
            )
        }))
        .align_y(Center);
        let modes = container(mode_row.width(Fill)).padding(2).style(|t| {
            container::Style::default()
                .background(bar::field(t))
                .border(iced::border::rounded(9))
        });
        let divider = || {
            container(space())
                .width(Fill)
                .height(1)
                .style(|t| container::Style::default().background(bar::tone(t, 0xefe6dc, 0x433a33)))
        };
        let mut items = iced::widget::column![
            label(crate::fl!("reading-pages"))
                .size(10)
                .style(|t| text::Style {
                    color: Some(bar::muted(t))
                }),
            modes,
            divider()
        ]
        // Wide enough that every command fits on one line.
        .width(236)
        .spacing(3);
        let history = &viewer.edit.history;
        let commands = [
            (
                Icon::Undo,
                crate::fl!("pdf-undo"),
                Action::Undo,
                history
                    .can_undo()
                    .then_some(Message::ReadingShortcut(Action::Undo)),
            ),
            (
                Icon::Redo,
                crate::fl!("pdf-redo"),
                Action::Redo,
                history
                    .can_redo()
                    .then_some(Message::ReadingShortcut(Action::Redo)),
            ),
            (
                Icon::RotateLeft,
                crate::fl!("pdf-rotate-left"),
                Action::RotateLeft,
                Some(Message::PageAction(PageAction::RotateLeft)),
            ),
            (
                Icon::Bookmark,
                crate::fl!("reading-bookmark"),
                Action::ToggleBookmark,
                Some(Message::ReadingShortcut(Action::ToggleBookmark)),
            ),
            (
                Icon::Print,
                crate::fl!("menu-print"),
                Action::Print,
                Some(Message::Print),
            ),
            (
                Icon::FileExport,
                crate::fl!("menu-export"),
                Action::Export,
                Some(Message::PageAction(PageAction::Export)),
            ),
        ];
        for (glyph, name, action, message) in commands {
            if action == Action::Print {
                items = items.push(divider());
            }
            let key = crate::shortcuts::label(action).unwrap_or_default();
            items = items.push(ui::bound::Bound::new(
                action,
                menu_row(icon::icon(glyph, 15), name, label(key).size(10.5))
                    .on_press_maybe(message),
            ));
        }
        // These page-management commands have no equivalent in the Mac menu
        // bar. The original Pages submenu supplies its state and exact actions.
        items = items.push(divider()).push(self.page_tools(viewer));
        for &glyph in hidden {
            items = items.push(ui::bound::Bound::new(
                glyph,
                menu_row(glyph.image(), tip(glyph), space())
                    .on_press_maybe(self.bar_message(viewer, glyph)),
            ));
        }
        items = items.push(
            menu_row(
                icon::icon(Icon::TopPanelClose, 15),
                crate::fl!("reading-other-toolbars"),
                space(),
            )
            .on_press(Message::ToggleFloatingBars),
        );
        // Auto-hide remains a preference for the other document views.
        // Its toggle is still directly available under Settings > Appearance.
        // A short window scrolls the menu; the scrollbar then takes its own
        // room beside the rows instead of covering the shortcut hints.
        let scroll = scrollable(items).height(Length::Shrink).spacing(3)
            .style(|theme, status| {
                let mut style = style::scrollbar(theme, status);
                super::reading_scroll::transparent(&mut style);
                style
            });
        container(super::reading_scroll::decorate(scroll, super::reading_scroll::Kind::Page))
            .padding(9)
            .style(|t| {
                container::Style::default()
                    .background(bar::tone(t, 0xfffdfa, 0x302a26))
                    .color(bar::ink(t))
                    .border(
                        iced::border::rounded(12)
                            .width(1)
                            .color(bar::tone(t, 0xe4d9ce, 0x51463e)),
                    )
                    .shadow(iced::Shadow {
                        color: Color::from_rgba8(50, 34, 26, 0.18),
                        offset: iced::Vector::new(0., 4.),
                        blur_radius: 12.,
                    })
            })
            .into()
    }
}
impl PdfWindow {
    /// The Pages menu as one row of the reading menu: the same icon, size
    /// and left edge as the rows above it. It opens the original Pages
    /// entries, which send exactly the page actions the old menu sent.
    fn page_tools<'a>(&'a self, viewer: &'a PdfViewer) -> Element<'a, Message> {
        let open = self.menu == Some(Menu::Pages);
        let anchor = menu_row(
            icon::icon(Icon::Stacks, 15),
            crate::fl!("reading-page-tools"),
            icon::icon(Icon::ChevronRight, 15),
        )
        .on_press(Message::Menu((!open).then_some(Menu::Pages)));
        ui::popover::popover(
            anchor,
            open.then(|| ui::dropdown::surface(self.page_entries(viewer), 0.)),
            Message::Menu(None),
        )
        .close_on_choice()
        .into()
    }
}
/// One row of the reading menu: a 15-point icon, its name in 12 points and
/// anything trailing (a shortcut or an arrow) at the right edge.
fn menu_row<'a>(
    icon: impl Into<Element<'a, Message>>,
    name: String,
    trailing: impl Into<Element<'a, Message>>,
) -> iced::widget::Button<'a, Message> {
    let icon = container(icon.into()).width(15).center_x(15);
    button(
        iced::widget::row![
            icon,
            label(name).size(12).wrapping(text::Wrapping::None),
            space::horizontal(),
            trailing.into()
        ]
        .align_y(Center)
        .height(Fill)
        .spacing(7),
    )
    .width(Fill)
    .height(23.5)
    .padding([0, 5])
    .style(|t, s| bar::choice_style(t, s, false))
}
fn input_style(theme: &iced::Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Default::default(),
        icon: bar::muted(theme),
        placeholder: bar::muted(theme),
        value: bar::title(theme),
        ..text_input::default(theme, status)
    }
}
fn semibold() -> iced::Font {
    iced::Font {
        weight: iced::font::Weight::Semibold,
        ..iced::Font::DEFAULT
    }
}
fn page_number_width(current: &str, scale: BarScale) -> f32 {
    (measure(current, scale.points(10.5), ui::font::TEXT) + scale.points(1.))
        .ceil()
        .clamp(scale.points(5.), scale.points(70.))
}

/// Keep both ends of the filename, including its PDF extension. Break only
/// between displayed characters, so a combining mark or emoji stays intact.
fn fit_text(content: &str, px: f32, font: iced::Font, room: f32) -> String {
    use unicode_segmentation::UnicodeSegmentation;

    let fits = |text: &str| measure(text, px, font) <= room;
    if fits(content) {
        return content.to_owned();
    }
    if !fits("…") {
        return String::new();
    }
    let boundaries: Vec<_> = content.grapheme_indices(true)
        .map(|(start, _)| start)
        .chain(std::iter::once(content.len()))
        .collect();
    let count = boundaries.len() - 1;
    let extension = if content.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("pdf")) {
        4
    } else {
        0
    };
    let elide = |kept: usize| {
        let end = (kept / 2).max(extension);
        let prefix = content[..boundaries[kept - end]].trim_end();
        let suffix = content[boundaries[count - end]..].trim_start();
        format!("{prefix}…{suffix}")
    };
    let mut low = extension;
    let mut high = count.saturating_sub(1);
    if low > high || !fits(&elide(low)) {
        return "…".into();
    }
    while low < high {
        let middle = (low + high).div_ceil(2);
        if fits(&elide(middle)) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    elide(low)
}
fn measure(s: &str, px: f32, font: iced::Font) -> f32 {
    use iced::advanced::graphics::text::Paragraph;
    use iced::advanced::text::{self, Paragraph as _};
    Paragraph::with_text(text::Text {
        content: s,
        bounds: iced::Size::INFINITE,
        size: iced::Pixels(px),
        line_height: Default::default(),
        font,
        align_x: Default::default(),
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
    .min_width()
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn long_names_keep_their_first_and_last_graphemes_and_pdf_extension() {
        let font = semibold();
        let name = "Illustrated Reference Guide to Coastal Habitats, Field Methods, and Conservation Planning, Eighth Edition.pdf";
        for room in [59., 100., 200., 240., 320.] {
            let shown = fit_text(name, 12.5, font, room);
            let (start, end) = shown.split_once('…').unwrap();
            assert!(!start.is_empty() && name.starts_with(start) && name.ends_with(end));
            assert!(end.ends_with(".pdf") && measure(&shown, 12.5, font) <= room);
            if room >= 200. {
                assert!(end.ends_with("Edition.pdf"));
            }
        }
        let name = "👩‍🏫é assignments from the spring semester.PDF";
        let shown = fit_text(name, 12.5, font, 100.);
        assert!(shown.starts_with("👩‍🏫é") && shown.ends_with(".PDF"));
        assert_eq!(fit_text(name, 12.5, font, 950.), name);
        assert_eq!(fit_text(name, 12.5, font, 0.), "");
    }

    #[test]
    fn the_name_and_search_yield_before_each_button_and_more_always_fits() {
        let mut last = 0;
        for width in (114..=1728).rev() {
            let row = OrdinaryBar::fit(width as f32, false, BarScale::Windowed, 720., 58.);
            assert!(row.hidden.len() == last || row.hidden.len() == last + 1);
            assert!(!row.hidden.contains(&Glyph::More));
            assert!(row.search_width == 0. || (110. ..=160.).contains(&row.search_width));
            if row.search_width == 0. {
                assert!(row.hidden.len() >= 7);
            }
            if row.title_width == 0. {
                assert_eq!(row.search_width, 0.);
            }
            if row.hidden.len() > last && last < 7 {
                let before = OrdinaryBar::fit(width as f32 + 1., false, BarScale::Windowed, 720., 58.);
                assert!(before.search_width <= 111. && before.title_width <= 59.);
            }
            last = row.hidden.len();
        }
        assert_eq!(last, HIDE_FIRST.len());
    }

    #[test]
    fn the_gap_ramp_then_the_two_heading_limits_control_width_allocation() {
        for file in ui::font::files() {
            iced::advanced::graphics::text::font_system().write().unwrap().load_font(file);
        }
        let floor = measure("Page", 10.5, ui::font::TEXT).ceil() + page_number_width("1", BarScale::Standard)
            + 4. + measure("of 12", 10.5, ui::font::TEXT).ceil();
        let short = measure("Coastal survey.pdf", 12.5, semibold()).ceil();
        let long = measure(
            "Illustrated Reference Guide to Coastal Habitats, Field Methods, and Conservation Planning, Eighth Edition.pdf",
            12.5, semibold(),
        ).ceil();
        for (width, gap, short_title, short_search, long_title, long_search) in [
            (613., 17., 66., 110., 66., 110.),
            (712., 17., short, 143.5, 100., 142.5),
            (900., 17., short, 160., 240., 160.),
            (1200., 24.5, short, 160., 240., 160.),
            (1512., 32., short, 160., 320., 160.),
            (1728., 32., short, 160., 320., 160.),
        ] {
            for (natural, title, search) in [(short, short_title, short_search), (long, long_title, long_search)] {
                let row = OrdinaryBar::fit(width, false, BarScale::Standard, natural, floor);
                assert_eq!(row.gap, gap);
                assert_eq!((row.title_width, row.search_width), (title, search), "width {width}");
                assert_eq!(row.between, row.remaining - row.between + gap / 2.);
            }
        }
    }

    #[test]
    fn enlarged_window_contents_keep_the_width_priorities() {
        for file in ui::font::files() {
            iced::advanced::graphics::text::font_system().write().unwrap().load_font(file);
        }
        let scale = BarScale::Windowed;
        let page_size = scale.points(10.5);
        let floor = measure("Page", page_size, ui::font::TEXT).ceil() + page_number_width("1", scale)
            + scale.points(4.) + measure("of 12", page_size, ui::font::TEXT).ceil();
        for (width, expected_gap, short, long, search, hidden) in [
            (613., 23., 87., 87., 110., 4),
            (712., 23., floor, floor, 110., 1),
            (800., 23., 100., 100., 119., 0),
            (900., 23., 134., 159., 160., 0),
            (1200., 33., 134., 240., 160., 0),
            (1512., 43., 134., 320., 160., 0),
            (1728., 43., 134., 320., 160., 0),
        ] {
            for (name, title) in [
                ("Coastal survey.pdf", short),
                ("Illustrated Reference Guide to Coastal Habitats, Field Methods, and Conservation Planning, Eighth Edition.pdf", long),
            ] {
                let natural = measure(name, scale.points(12.5), semibold()).ceil();
                let row = OrdinaryBar::fit(width, false, scale, natural, floor);
                println!("{width} {name}: title {} search {} gap {} hidden {:?}", row.title_width, row.search_width, row.gap, row.hidden);
                assert_eq!((row.title_width, row.search_width, row.gap), (title, search, expected_gap));
                assert_eq!(row.hidden, &HIDE_FIRST[..hidden]);
                assert_eq!(row.between, row.remaining - row.between + row.gap / 2.);
            }
        }
    }
}
