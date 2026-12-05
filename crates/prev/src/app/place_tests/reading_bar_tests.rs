//! Pictures and pointer checks in the app's real document view, with a
//! disposable document and no OS window or native actions.
use super::*;
use std::time::{Duration, Instant};

fn fixture(width: f32) -> App {
    named_fixture(width, "Coastal survey.pdf")
}

fn named_fixture(width: f32, name: &str) -> App {
    let mut app = App::open_with(
        name,
        |path| {
            if let Some(source) = std::env::var_os("PREV_READING_FIXTURE") {
                std::fs::copy(source, path).unwrap();
            } else {
                numbered_packet(path, &[(612, 792); 12]);
            }
        },
        |app, opening| {
            app.held = Some(Held::new());
            app.absorb(opening);
        },
    );
    app.frame(TITLE_BAR, Size::new(width, 700.), false);
    app.deliver(vec![Message::ScaleFactor(app.id, 2.)]);
    finish(&mut app);
    app
}

fn finish(app: &mut App) {
    use iced::advanced::Renderer as _;
    let start = Instant::now();
    let mut quiet = start;
    loop {
        let held = app.held.as_mut().unwrap();
        held.pool.run_until_stalled();
        while let Ok(action) = held.receiver.try_recv() {
            match action {
                iced_runtime::Action::Image(iced_runtime::image::Action::Allocate(
                    handle,
                    sender,
                )) => {
                    app.renderer.allocate_image(&handle, move |allocation| {
                        let _ = sender.send(allocation);
                    });
                }
                iced_runtime::Action::Widget(op) => app.pending.push(op),
                iced_runtime::Action::Output(msg) => app.ready.push(msg),
                _ => {}
            }
        }
        if !app.ready.is_empty() || !app.pending.is_empty() {
            let batch = std::mem::take(&mut app.ready);
            app.deliver(batch);
            app.settle(vec![]);
            quiet = Instant::now();
        }
        let ready = match &app.prev.windows[&app.id].content {
            Content::Document(doc) => {
                doc.pdf.as_ref().is_some_and(|p| p.viewer().is_some())
                    || doc
                        .images
                        .as_ref()
                        .is_some_and(|p| p.shown_image().is_some())
                    || doc.markdown.as_ref().is_some_and(|p| p.counts().0 > 0)
            }
            _ => false,
        };
        if quiet.elapsed() > Duration::from_millis(300) && ready {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(40),
            "fixture never settled"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn reading_image(app: &mut App, dark: bool) -> ::image::RgbaImage {
    app.prev.theme = ui::scheme::theme("Reading".into(), Color::from_rgb8(184, 87, 59), dark);
    let theme = app.prev.theme.clone();
    let mut view = UserInterface::build(
        app.prev.view(app.id),
        app.size,
        app.cache.take().unwrap_or_default(),
        &mut app.renderer,
    );
    let _ = view.update(
        &[Event::Window(
            window::Event::RedrawRequested(Instant::now()),
        )],
        app.pointer,
        &mut app.renderer,
        &mut clipboard::Null,
        &mut vec![],
    );
    view.draw(
        &mut app.renderer,
        &theme,
        &iced::advanced::renderer::Style {
            text_color: theme.palette().text,
        },
        app.pointer,
    );
    let px = Size::new((app.size.width * 2.) as u32, (2. * app.size.height) as u32);
    let rgba = app.renderer.screenshot(px, 2., theme.palette().background);
    app.cache = Some(view.into_cache());
    ::image::RgbaImage::from_raw(px.width, px.height, rgba).unwrap()
}

fn capture(app: &mut App, dark: bool, out: &Path, name: &str) {
    reading_image(app, dark)
        .save(out.join(format!(
            "{name}-{}-{}.png",
            app.size.width,
            if dark { "dark" } else { "light" }
        )))
        .unwrap();
}

#[test]
#[ignore = "writes Retina pictures to PREV_READING_PICTURES"]
fn reading_bar_pictures() {
    let out = PathBuf::from(std::env::var_os("PREV_READING_PICTURES").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    {
        let mut system = iced::advanced::graphics::text::font_system()
            .write()
            .unwrap();
        for font in ui::font::files() {
            system.load_font(font);
        }
    }
    if let Some(file) = std::env::var_os("PREV_READING_FIXTURE") {
        let inputs = Path::new(&file).parent().unwrap();
        for (name, kind) in [
            ("Coastal ridge.png", "photo"),
            ("Survey notes.md", "markdown"),
        ] {
            let mut app = App::open_with(
                name,
                |path| {
                    std::fs::copy(inputs.join(name), path).unwrap();
                    if kind == "markdown" {
                        std::fs::copy(inputs.join("ridge.png"), path.with_file_name("ridge.png"))
                            .unwrap();
                    }
                },
                |app, opening| {
                    app.held = Some(Held::new());
                    app.absorb(opening);
                },
            );
            for width in [900., 1500.] {
                app.frame(TITLE_BAR, Size::new(width, 700.), false);
                app.deliver(vec![Message::ScaleFactor(app.id, 2.)]);
                finish(&mut app);
                for dark in [false, true] {
                    capture(&mut app, dark, &out, kind);
                }
            }
        }
    }
    for width in [900., 1500.] {
        let mut app = fixture(width);
        app.shortcut(Action::Thumbnails);
        app.tell_pdf(PdfMessage::Zoom(prev::pdf::viewer::Zoom::FitWidth));
        finish(&mut app);
        for dark in [false, true] {
            capture(&mut app, dark, &out, "reader");
        }
        let gap = if width == 900. { 17. } else { 24. };
        use ui::reading::Glyph::*;
        let w: f32 = [Assistant, Width, Page, Rotate, Pen, Info, Share, More]
            .iter()
            .map(|g| g.width())
            .sum();
        let right = width - 8. - gap / 2.;
        let assistant = right - 7. * gap - w + Assistant.width() / 2.;
        app.pointer = mouse::Cursor::Available(iced::Point::new(assistant, 23.));
        app.settle(vec![Event::Mouse(mouse::Event::CursorMoved {
            position: app.pointer.position().unwrap(),
        })]);
        std::thread::sleep(Duration::from_millis(500));
        capture(&mut app, false, &out, "hover");
        app.pointer = mouse::Cursor::Unavailable;
        app.deliver(vec![Message::Pdf(
            app.id,
            pdf_window::Message::Overflow(Some(pdf_window::Bar::Main)),
        )]);
        app.settle(vec![]);
        capture(&mut app, false, &out, "more");
        app.deliver(vec![
            Message::Pdf(app.id, pdf_window::Message::Overflow(None)),
            Message::Pdf(app.id, pdf_window::Message::ToggleMarkupBar),
        ]);
        app.settle(vec![]);
        capture(&mut app, false, &out, "marking");
        if width == 900. {
            app.prev.windows.get_mut(&app.id).unwrap().settings_open = true;
            app.prev.settings_tab = settings_view::SettingsTab::Assistant;
            capture(&mut app, false, &out, "choose-app-settings");
        }
    }
}

fn click_at(app: &mut App, x: f32, y: f32) -> Vec<pdf_window::Message> {
    app.pointer = mouse::Cursor::Available(iced::Point::new(x, y));
    app.pass(&[
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ])
    .into_iter()
    .filter_map(|m| match m {
        Message::Pdf(id, msg) => {
            assert_eq!(id, app.id);
            Some(msg)
        }
        _ => None,
    })
    .collect()
}
#[test]
fn pen_tile_follows_the_markup_row_in_windowed_and_full_screen_bars() {
    use pdf_window::Message::ToggleMarkupBar;
    let mut app = App::open_pdf("Coastal survey.pdf", five_pages);
    for (fullscreen, width, pen_x) in [(false, 900., 739_u32), (true, 1512., 1342)] {
        app.frame(
            if fullscreen { 0. } else { TITLE_BAR },
            Size::new(width, 700.),
            fullscreen,
        );
        for (step, open) in [false, true, false].into_iter().enumerate() {
            if step > 0 {
                let hits = click_at(&mut app, pen_x as f32, 23.);
                assert!(matches!(hits.as_slice(), [ToggleMarkupBar]), "{hits:?}");
                app.deliver(hits.into_iter().map(|m| Message::Pdf(app.id, m)).collect());
                app.settle(vec![]);
            }
            app.pointer = mouse::Cursor::Unavailable;
            assert_eq!(app.pdf().markup_bar_shown(), open);
            let image = reading_image(&mut app, false);
            // Look for the reading theme's coral tile inside the Pen hit area at 2×.
            let coral = (2 * pen_x - 12..2 * pen_x + 12)
                .any(|x| (34..58).any(|y| image.get_pixel(x, y).0 == [244, 221, 211, 255]));
            assert_eq!(coral, open, "Pen at {width} points after {step} clicks");
        }
    }
}

#[test]
fn reading_bar_clicks_send_the_installed_commands_to_the_clicked_document() {
    use pdf_window::Message as P;
    use prev::pdf::viewer::Zoom;
    let mut app = App::open_pdf("Coastal survey.pdf", five_pages);
    app.tell_pdf(PdfMessage::GoTo {
        page: 2,
        point: None,
    });
    let y = 27.;
    macro_rules! check {
        ($x:expr, $m:pat) => {{
            let got = click_at(&mut app, $x, y);
            assert!(matches!(got.as_slice(), [$m]), "{:?} at {}", got, $x);
        }};
    }
    check!(88., P::ShowSidebar(Some(pdf_window::Sidebar::Thumbnails)));
    check!(132., P::Viewer(PdfMessage::Back));
    assert!(click_at(&mut app, 164., y).is_empty());
    app.tell_pdf(PdfMessage::Back);
    check!(164., P::Viewer(PdfMessage::Forward));
    check!(576., P::OpenReadingAssistant);
    check!(618., P::Viewer(PdfMessage::Zoom(Zoom::FitWidth)));
    check!(658., P::Viewer(PdfMessage::Zoom(Zoom::FitPage)));
    check!(698., P::PageAction(pdf_window::PageAction::RotateRight));
    check!(739., P::ToggleMarkupBar);
    check!(780., P::ToggleInspector);
    check!(821., P::ShowShareMenu);
    check!(868., P::Overflow(Some(pdf_window::Bar::Main)));
    // A press on Rotate cannot turn into a choice from More after narrowing.
    app.pointer = mouse::Cursor::Available(iced::Point::new(698., y));
    app.pass(&[Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    app.frame(TITLE_BAR, Size::new(420., 600.), false);
    app.pointer = mouse::Cursor::Available(iced::Point::new(390., y));
    assert!(
        app.pass(&[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left
        ))])
        .is_empty()
    );
}

/// Locate the labels as iced actually laid them out, including menu overlays.
fn laid_out_labels(app: &mut App) -> Vec<(String, Rectangle)> {
    struct Labels(Vec<(String, Rectangle)>);
    impl Operation for Labels {
        fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn Operation)) {
            f(self)
        }
        fn text(&mut self, _: Option<&iced::widget::Id>, bounds: Rectangle, text: &str) {
            self.0.push((text.into(), bounds));
        }
    }
    let mut view = UserInterface::build(
        app.prev.view(app.id),
        app.size,
        app.cache.take().unwrap_or_default(),
        &mut app.renderer,
    );
    let mut labels = Labels(Vec::new());
    view.operate(&app.renderer, &mut labels);
    app.cache = Some(view.into_cache());
    labels.0
}

fn label_bounds(app: &mut App, name: &str) -> Option<Rectangle> {
    laid_out_labels(app)
        .into_iter()
        .rev()
        .find(|(text, _)| text == name)
        .map(|(_, bounds)| bounds)
}

fn click_label(app: &mut App, name: &str) -> Vec<pdf_window::Message> {
    let bounds = label_bounds(app, name).unwrap_or_else(|| panic!("Missing {name}"));
    click_at(app, bounds.center_x(), bounds.center_y())
}
#[test]
fn reading_menu_and_marking_strip_deliver_their_named_commands() {
    use pdf_window::{Bar, Menu, Message as P, PageAction};
    use prev::pdf::{markup::Tool, viewer::editing::EditMessage as E};
    let mut app = App::open_pdf("Review.pdf", five_pages);
    app.page_action(PageAction::RotateRight); // one undoable command
    let more = P::Overflow(Some(Bar::Main));
    app.deliver(vec![Message::Pdf(app.id, more.clone())]);
    app.settle(vec![]);
    macro_rules! pick {
        ($label:expr,$pattern:pat) => {{
            let mut got = click_label(&mut app, &$label);
            got.retain(|m| !matches!(m, P::Overflow(None)));
            assert!(
                matches!(got.as_slice(), [$pattern]),
                "{} sent {:?}",
                $label,
                got
            );
        }};
    }
    pick!(
        prev::fl!("reading-scrolling"),
        P::ModeSelected(pdf_window::ModeChoice(ViewMode::Continuous))
    );
    pick!(
        prev::fl!("reading-one"),
        P::ModeSelected(pdf_window::ModeChoice(ViewMode::SinglePage))
    );
    pick!(
        prev::fl!("reading-two"),
        P::ModeSelected(pdf_window::ModeChoice(ViewMode::TwoPages))
    );
    assert!(label_bounds(&mut app, &prev::fl!("reading-built-in-assistant")).is_none());
    pick!(prev::fl!("reading-other-toolbars"), P::ToggleFloatingBars);
    pick!(prev::fl!("pdf-undo"), P::ReadingShortcut(Action::Undo));
    pick!(
        prev::fl!("pdf-rotate-left"),
        P::PageAction(PageAction::RotateLeft)
    );
    pick!(
        prev::fl!("reading-bookmark"),
        P::ReadingShortcut(Action::ToggleBookmark)
    );
    pick!(prev::fl!("menu-print"), P::Print);
    pick!(prev::fl!("menu-export"), P::PageAction(PageAction::Export));
    app.deliver(vec![Message::Pdf(app.id, P::Overflow(None))]);
    app.shortcut(Action::Undo);
    app.deliver(vec![Message::Pdf(app.id, more)]);
    app.settle(vec![]);
    pick!(prev::fl!("pdf-redo"), P::ReadingShortcut(Action::Redo));
    app.deliver(vec![
        Message::Pdf(app.id, P::Overflow(None)),
        Message::Pdf(app.id, P::ToggleMarkupBar),
    ]);
    app.settle(vec![]);
    pick!(prev::fl!("reading-pen"), P::Edit(E::SetTool(Tool::Draw)));
    pick!(
        prev::fl!("markup-tool-highlight"),
        P::Menu(Some(Menu::Highlight))
    );
    pick!(
        prev::fl!("reading-text"),
        P::Edit(E::SetTool(Tool::TextBox))
    );
    pick!(prev::fl!("reading-shape"), P::Menu(Some(Menu::Shapes)));
    pick!(
        prev::fl!("markup-tool-note"),
        P::Edit(E::SetTool(Tool::Note))
    );
    pick!(
        prev::fl!("markup-tool-sign"),
        P::Menu(Some(Menu::Signatures))
    );
    pick!(
        prev::fl!("markup-tool-redact"),
        P::Edit(E::SetTool(Tool::Redact))
    );
}

#[test]
fn reading_bar_preserves_the_original_pages_menu_at_ordinary_and_minimum_width() {
    use pdf_window::{Bar, Menu, Message as P, PageAction};
    for width in [420., 900.] {
        let mut app = App::open_pdf("Page commands.pdf", five_pages);
        app.frame(TITLE_BAR, Size::new(width, 700.), false);
        app.deliver(vec![Message::Pdf(app.id, P::Overflow(Some(Bar::Main)))]);
        app.settle(vec![]);
        // Open the nested dropdown by its rendered anchor, then click its entries.
        let got = click_label(&mut app, &prev::fl!("reading-page-tools"));
        assert!(
            matches!(got.as_slice(), [P::Menu(Some(Menu::Pages))]),
            "Pages did not open: {got:?}"
        );
        app.deliver(got.into_iter().map(|m| Message::Pdf(app.id, m)).collect());
        app.settle(vec![]);
        for (label, expected) in [
            (prev::fl!("pages-insert-blank"), PageAction::InsertBlank),
            (prev::fl!("pages-insert-file"), PageAction::InsertFile),
            (prev::fl!("pages-copy", count = 1), PageAction::Copy),
            (prev::fl!("pages-select-all"), PageAction::SelectAll),
            (prev::fl!("pages-delete", count = 1), PageAction::Delete),
        ] {
            let got = click_label(&mut app, &label);
            assert!(
                got.iter()
                    .any(|m| matches!(m,P::PageAction(action) if *action==expected)),
                "{width} {label}: {got:?}"
            );
        }
    }
}

#[test]
fn shared_document_buttons_keep_their_mac_actions_and_photo_identity() {
    use image_window::Message as I;
    use markdown::Message as M;
    fn write_photo(path: &Path) {
        ::image::RgbImage::from_pixel(80, 60, ::image::Rgb([92, 140, 168]))
            .save(path)
            .unwrap();
    }
    fn click(app: &mut App, x: f32) -> Vec<Message> {
        app.pointer = mouse::Cursor::Available(iced::Point::new(x, TITLE_BAR + 23.));
        app.pass(&[
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ])
    }
    let mut app = App::open_with("First.png", write_photo, |app, work| {
        app.held = Some(Held::new());
        app.absorb(work);
    });
    let second = app._dir.path().join("Second.png");
    write_photo(&second);
    let files = [app._dir.path().join("First.png"), second]
        .into_iter()
        .map(|p| {
            let Some(FileKind::Image(format)) = filetype::detect_path(&p).unwrap() else {
                panic!("image")
            };
            (p, Source::Raster(format))
        })
        .collect();
    let (images, loading) = ImageWindow::open(files);
    let Content::Document(doc) = &mut app.prev.windows.get_mut(&app.id).unwrap().content else {
        panic!("document")
    };
    doc.images = Some(Box::new(images));
    let id = app.id;
    app.absorb(loading.map(move |m| Message::Image(id, m)));
    app.frame(TITLE_BAR, Size::new(1700., 640.), false);
    finish(&mut app);
    let mut rotate = None;
    let mut seen = [false; 5];
    for x in (12..1700).step_by(14) {
        for msg in click(&mut app, x as f32) {
            match msg {
                Message::Image(id, command) if id == app.id => match command {
                    I::OpenReadingAssistant => seen[0] = true,
                    I::TogglePanel(image_window::Panel::Inspector) => seen[1] = true,
                    I::ToggleMarkup => seen[2] = true,
                    I::FitToWindow => seen[3] = true,
                    I::ToggleSidebar => seen[4] = true,
                    I::Edit(image_window::Edit::RotateRight) => rotate = Some(x as f32),
                    _ => {}
                },
                _ => {}
            }
        }
    }
    assert_eq!(seen, [true; 5], "Missing photo controls");
    let x = rotate.expect("Rotate was not reachable");
    app.pointer = mouse::Cursor::Available(iced::Point::new(x, TITLE_BAR + 23.));
    app.pass(&[Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    app.deliver(vec![Message::Image(app.id, I::Select(1))]);
    finish(&mut app);
    assert!(
        !app.pass(&[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left
        ))])
        .iter()
        .any(|m| matches!(m, Message::Image(_, I::Edit(_)))),
        "A photo accepted its neighbour's press"
    );
    let mut app = App::open("Notes.md", |p| {
        std::fs::write(p, "# Field notes\n\nA quiet day.").unwrap()
    });
    app.frame(TITLE_BAR, Size::new(1500., 640.), false);
    let mut seen = [false; 2];
    for x in (12..1500).step_by(14) {
        for msg in click(&mut app, x as f32) {
            match msg {
                Message::Markdown(id, M::OpenReadingAssistant) if id == app.id => seen[0] = true,
                Message::Markdown(id, M::ToggleInspector) if id == app.id => seen[1] = true,
                _ => {}
            }
        }
    }
    assert_eq!(seen, [true; 2], "Missing Markdown controls");
}

#[test]
fn empty_reading_bar_space_moves_the_window_and_leaves_its_top_edge_free() {
    use pdf_window::Message::ReadingBarPressed;
    let mut app = App::open_pdf("Coastal survey.pdf", five_pages);
    assert!(click_at(&mut app, 340., 1.).is_empty());
    assert!(matches!(
        click_at(&mut app, 340., 8.).as_slice(),
        [ReadingBarPressed]
    ));
    assert!(matches!(
        click_at(&mut app, 576., 27.).as_slice(),
        [pdf_window::Message::OpenReadingAssistant]
    ));
    assert!(click_at(&mut app, 164., 27.).is_empty()); // disabled Forward
    app.frame(0., Size::new(900., 700.), true);
    assert!(click_at(&mut app, 340., 8.).is_empty());
}

#[test]
#[ignore = "writes windowed and full-screen Retina pictures to PREV_READING_PICTURES"]
fn reading_polish_pictures() {
    let out = PathBuf::from(std::env::var_os("PREV_READING_PICTURES").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    for font in ui::font::files() {
        iced::advanced::graphics::text::font_system()
            .write()
            .unwrap()
            .load_font(font);
    }
    let wide_only = std::env::var_os("PREV_PICTURE_WIDE_ONLY").is_some();
    if !wide_only {
        // The tabs use the Material Symbols fonts registered above, just as
        // in main. A standalone renderer otherwise paints missing-glyph boxes.
        capture_scrollbars(&out);
    }
    let mut threshold = fixture(712.);
    let first = (712..820)
        .find(|width| {
            threshold.frame(TITLE_BAR, Size::new(*width as f32, 700.), false);
            click_at(&mut threshold, *width as f32 - 324., 27.)
                .iter()
                .any(|m| matches!(m, pdf_window::Message::OpenReadingAssistant))
        })
        .expect("full reading row");
    println!(
        "First full row {first}; preceding compact row {}",
        first - 1
    );
    for width in [
        420.,
        613.,
        (first - 1) as f32,
        first as f32,
        712.,
        900.,
        1512.,
        1728.,
    ] {
        if wide_only && width < 1500. {
            continue;
        }
        let mut app = fixture(width);
        app.shortcut(Action::Thumbnails);
        app.tell_pdf(PdfMessage::Zoom(prev::pdf::viewer::Zoom::FitWidth));
        let height = if width == 420. { 320. } else { 700. };
        for fullscreen in [false, true] {
            if fullscreen && width < 712. {
                continue;
            }
            app.frame(
                if fullscreen { 0. } else { TITLE_BAR },
                Size::new(width, height),
                fullscreen,
            );
            finish(&mut app);
            let mode = if fullscreen { "fullscreen" } else { "window" };
            capture(&mut app, false, &out, mode);
            if !fullscreen || width == 1512. {
                capture(&mut app, true, &out, mode);
            }
            if (!fullscreen && width == 900.) || (fullscreen && width == 1512.) {
                app.deliver(vec![Message::Pdf(
                    app.id,
                    pdf_window::Message::ToggleMarkupBar,
                )]);
                app.settle(vec![]);
                capture(&mut app, false, &out, &format!("markup-{mode}"));
                app.deliver(vec![Message::Pdf(
                    app.id,
                    pdf_window::Message::ToggleMarkupBar,
                )]);
                app.settle(vec![]);
            }
        }
        if width == 420. || width == 900. {
            app.frame(TITLE_BAR, Size::new(width, height), false);
            app.deliver(vec![Message::Pdf(
                app.id,
                pdf_window::Message::Overflow(Some(pdf_window::Bar::Main)),
            )]);
            app.settle(vec![]);
            for dark in [false, true] {
                capture(&mut app, dark, &out, "menu");
            }
            if width == 420. {
                let (bounds, _, _) = menu_scroll(&mut app);
                move_pointer(&mut app, iced::Point::new(bounds.x + bounds.width - 7., bounds.y + 12.));
                std::thread::sleep(Duration::from_millis(170));
                for dark in [false, true] {
                    capture(&mut app, dark, &out, "menu-thumb-hover");
                }
                app.mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Pixels { x: 0., y: -1500. },
                });
                capture(&mut app, false, &out, "menu-scrolled");
                app.pointer = mouse::Cursor::Unavailable;
                app.deliver(vec![
                    Message::Pdf(app.id, pdf_window::Message::Overflow(None)),
                    Message::Pdf(app.id, pdf_window::Message::ToggleInspector),
                ]);
                app.settle(vec![]);
                finish(&mut app);
                capture(&mut app, false, &out, "inspector");
                let open = click_at(&mut app, 92., 23.);
                assert!(matches!(
                    open.as_slice(),
                    [pdf_window::Message::Overflow(Some(pdf_window::Bar::Main))]
                ));
                app.deliver(open.into_iter().map(|m| Message::Pdf(app.id, m)).collect());
                app.settle(vec![]);
                capture(&mut app, false, &out, "inspector-menu");
            }
            if width == 900. {
                let got = click_label(&mut app, &prev::fl!("reading-page-tools"));
                app.deliver(got.into_iter().map(|m| Message::Pdf(app.id, m)).collect());
                app.settle(vec![]);
                capture(&mut app, false, &out, "page-tools");
            }
        }
    }
    // The actual click at each sample must still select the pictured tool.
    for (width, rotate, fit_width) in [
        (613., 493., 453.),
        (712., 510., 430.),
        (900., 698., 618.),
        (1512., 1232., 1112.),
        (1728., 1448., 1328.),
    ] {
        if wide_only && width < 1500. {
            continue;
        }
        let mut feedback = fixture(width);
        feedback.tell_pdf(PdfMessage::Zoom(prev::pdf::viewer::Zoom::FitWidth));
        for (name, x) in [("rotate", rotate), ("fit-width", fit_width)] {
            let hits = click_at(&mut feedback, x, 27.);
            assert!(matches!((name, hits.as_slice()),
                ("rotate", [pdf_window::Message::PageAction(pdf_window::PageAction::RotateRight)])
                | ("fit-width", [pdf_window::Message::Viewer(PdfMessage::Zoom(prev::pdf::viewer::Zoom::FitWidth))])
            ), "{width} {name} {hits:?}");
            move_pointer(&mut feedback, iced::Point::new(x, 27.));
            for state in ["hover", "pressed"] {
                if state == "pressed" {
                    feedback.pass(&[Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
                }
                for dark in [false, true] {
                    capture(&mut feedback, dark, &out, &format!("{name}-{state}"));
                }
            }
            // Capturing the pressed state must not apply the example page command.
            feedback.pass(&[Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
        }
    }
    let long_name = "Illustrated Reference Guide to Coastal Habitats, Field Methods, and Conservation Planning, Eighth Edition.pdf";
    let mut long = named_fixture(900., long_name);
    long.shortcut(Action::Thumbnails);
    long.tell_pdf(PdfMessage::Zoom(prev::pdf::viewer::Zoom::FitWidth));
    for width in [420., 613., 712., 900., 1512., 1728.] {
        if wide_only && width < 1500. {
            continue;
        }
        long.frame(
            TITLE_BAR,
            Size::new(width, if width == 420. { 320. } else { 700. }),
            false,
        );
        finish(&mut long);
        for fullscreen in [false, true] {
            if fullscreen {
                if width < 1500. {
                    continue;
                }
                long.frame(0., Size::new(width, 700.), true);
                finish(&mut long);
            }
            let name = if fullscreen { "coastal-reference-fullscreen" } else { "coastal-reference" };
            if width >= 613. {
                let labels = laid_out_labels(&mut long);
                let (title, _) = labels.iter().find(|(s, _)| s.ends_with(".pdf") && s.contains('…')).expect("middle-truncated filename");
                println!("{name} at {width} points displays {title}");
            }
            for dark in [false, true] {
                capture(&mut long, dark, &out, name);
            }
        }
    }
    if wide_only {
        return;
    }
    let mut app = fixture(900.);
    let theme = ui::scheme::theme("Reading".into(), Color::from_rgb8(184, 87, 59), false);
    app.prev.theme = theme.clone();
    let mut view = UserInterface::build(
        app.prev.view(app.id),
        app.size,
        app.cache.take().unwrap_or_default(),
        &mut app.renderer,
    );
    let pos = iced::Point::new(576., 27.);
    let cursor = mouse::Cursor::Available(pos);
    let _ = view.update(
        &[Event::Mouse(mouse::Event::CursorMoved { position: pos })],
        cursor,
        &mut app.renderer,
        &mut clipboard::Null,
        &mut vec![],
    );
    for i in 0..5 {
        if i == 1 {
            std::thread::sleep(Duration::from_millis(510));
        }
        let _ = view.update(
            &[Event::Window(
                window::Event::RedrawRequested(Instant::now()),
            )],
            cursor,
            &mut app.renderer,
            &mut clipboard::Null,
            &mut vec![],
        );
        view.draw(
            &mut app.renderer,
            &theme,
            &iced::advanced::renderer::Style {
                text_color: theme.palette().text,
            },
            cursor,
        );
        let px = Size::new(1800, 1400);
        let rgba = app.renderer.screenshot(px, 2., theme.palette().background);
        ::image::save_buffer(
            out.join(format!("assistant-frame-{i}-900-light.png")),
            &rgba,
            px.width,
            px.height,
            ::image::ColorType::Rgba8,
        )
        .unwrap();
    }
}

#[test]
fn more_has_fifty_four_contiguous_click_positions_with_a_panel_open() {
    use pdf_window::{Bar, Message as P};
    let mut app = App::open_pdf("Coastal survey.pdf", five_pages);
    for (width, inspector) in [(420, true), (420, false), (712, false), (1512, false)] {
        app.frame(TITLE_BAR, Size::new(width as f32, 320.), false);
        if app.pdf().has_side_panel() != inspector {
            app.deliver(vec![Message::Pdf(app.id, P::ToggleInspector)]);
            app.settle(vec![]);
        }
        assert_eq!(app.pdf().has_side_panel(), inspector);
        let hits: Vec<_> = (0..width)
            .filter(|&x| {
                click_at(&mut app, x as f32, 23.)
                    .iter()
                    .any(|m| matches!(m, P::Overflow(Some(Bar::Main))))
            })
            .collect();
        println!(
            "{width} points, Inspector {inspector}: {} More hits, {:?} through {:?}",
            hits.len(),
            hits.first(),
            hits.last()
        );
        assert!(hits.len() >= 54 && hits.windows(2).all(|p| p[1] == p[0] + 1));
        assert!(hits[0] >= 72, "window buttons must remain clear");
    }
}

#[test]
fn the_empty_search_label_fits_at_minimum_windowed_field_width() {
    use iced::advanced::{layout::Limits, widget::Tree};
    struct Fields(Vec<Rectangle>);
    impl Operation for Fields {
        fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
            visit(self);
        }
        fn text_input(
            &mut self,
            _: Option<&iced::widget::Id>,
            bounds: Rectangle,
            _: &mut dyn iced::advanced::widget::operation::TextInput,
        ) {
            self.0.push(bounds);
        }
    }
    for font in ui::font::files() {
        iced::advanced::graphics::text::font_system()
            .write()
            .unwrap()
            .load_font(font);
    }
    let mut app = App::open_pdf("Coastal survey.pdf", five_pages);
    app.frame(TITLE_BAR, Size::new(613., 680.), false);
    let mut view = UserInterface::build(
        app.prev.view(app.id),
        app.size,
        app.cache.take().unwrap_or_default(),
        &mut app.renderer,
    );
    let mut fields = Fields(vec![]);
    view.operate(&app.renderer, &mut fields);
    let search = fields
        .0
        .iter()
        .find(|b| b.y < 54. && b.width > 30.)
        .unwrap();
    let mut hint: Element<'_, Message> = text(prev::fl!("pdf-search")).size(11.5 * 1.35).into();
    let mut tree = Tree::new(&hint);
    let measured = hint
        .as_widget_mut()
        .layout(
            &mut tree,
            &app.renderer,
            &Limits::new(Size::ZERO, Size::INFINITE),
        )
        .size()
        .width;
    assert!(
        search.width >= measured,
        "Search label {measured} points, field text room {} points",
        search.width
    );
}

#[test]
fn the_windowed_bar_and_its_hit_areas_grow_and_return_after_full_screen() {
    use pdf_window::{Bar, Message as P};
    let mut app = App::open_pdf("Bar height.pdf", five_pages);
    for (fullscreen, height) in [(false, 54.), (true, 46.), (false, 54.)] {
        app.frame(
            if fullscreen { 0. } else { TITLE_BAR },
            Size::new(900., 680.),
            fullscreen,
        );
        assert_eq!(app.scroller().0.y, height);
        let hits: Vec<_> = (0..height as i32)
            .filter(|&y| {
                click_at(&mut app, 870., y as f32)
                    .iter()
                    .any(|m| matches!(m, P::Overflow(Some(Bar::Main))))
            })
            .collect();
        assert_eq!(
            (hits[0], *hits.last().unwrap()),
            if fullscreen { (10, 35) } else { (10, 44) }
        );
        assert!(hits.windows(2).all(|pair| pair[1] == pair[0] + 1));
    }
}

#[test]
fn a_delayed_mode_reply_cannot_borrow_a_closed_native_window() {
    use iced::futures::{StreamExt, executor::block_on};
    use iced_runtime::{Action as Runtime, window::Action as W};
    use raw_window_handle::{
        DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
    };
    use std::cell::Cell;

    struct Probe(Cell<usize>);
    impl HasWindowHandle for Probe {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            self.0.set(self.0.get() + 1);
            Err(HandleError::Unavailable)
        }
    }
    impl HasDisplayHandle for Probe {
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            Ok(DisplayHandle::web())
        }
    }

    // Model iced_winit's Run dispatch: get_mut(id) invokes the callback
    // only while that runtime window is owned. No AppKit address is forged.
    fn dispatch(task: Task<Message>, id: window::Id, owner: Option<&Probe>) -> usize {
        let mut queued = 0;
        if let Some(mut stream) = iced_runtime::task::into_stream(task) {
            while let Some(action) = block_on(stream.next()) {
                if let Runtime::Window(W::Run(target, callback)) = action {
                    assert_eq!(target, id);
                    queued += 1;
                    if let Some(owner) = owner {
                        callback(owner);
                    }
                }
            }
        }
        queued
    }

    let mut app = App::open_pdf("close.pdf", five_pages);
    let id = app.id;
    let probe = Probe(Cell::new(0));
    let mode = || Message::ModeKnown(id, window::Mode::Windowed);
    assert_eq!(dispatch(app.prev.update(mode()), id, Some(&probe)), 1);
    assert_eq!(probe.0.replace(0), 1); // live positive control
    let resize = app.prev.update(Message::Resized(id, Size::new(800., 620.)));
    let mut resize = iced_runtime::task::into_stream(resize).unwrap();
    let reply = loop {
        match block_on(resize.next()).expect("mode reply") {
            Runtime::Window(W::GetMode(target, sender)) => {
                assert_eq!(target, id);
                sender.send(window::Mode::Windowed).unwrap();
            }
            Runtime::Output(m @ Message::ModeKnown(..)) => break m,
            _ => {}
        }
    };
    let close = app.prev.update(Message::CloseRequested(id));
    let mut streams = iced::futures::stream::SelectAll::new();
    streams.push(iced_runtime::task::into_stream(close).unwrap());
    loop {
        match block_on(streams.next()).expect("runtime Close action") {
            Runtime::Window(W::Close(target)) => {
                assert_eq!(target, id);
                break;
            }
            Runtime::Output(m) => {
                if let Some(s) = iced_runtime::task::into_stream(app.prev.update(m)) {
                    streams.push(s);
                }
            }
            _ => {}
        }
    }
    assert!(app.prev.windows.contains_key(&id));
    assert_eq!(dispatch(app.prev.update(reply), id, None), 1);
    assert_eq!(probe.0.get(), 0);
    println!(
        "After runtime Close and before Closed: one guarded request, zero native handle borrows."
    );
    let _ = app.prev.update(Message::WindowClosed(id));
    assert_eq!(dispatch(app.prev.update(mode()), id, None), 0);
    assert_eq!(probe.0.get(), 0);
    println!("After Closed: zero requests and zero native handle borrows.");
}

#[test]
fn nonready_pdfs_keep_the_window_title_gestures() {
    use pdf_window::Message as P;
    let mut app = App::open_with("waiting.pdf", five_pages, |_, _| {});
    for (name, message) in [
        ("opening", None),
        (
            "locked",
            Some(P::Opened(Ok(prev_pdf::worker::Opened::NeedsPassword))),
        ),
        ("failed", Some(P::Opened(Err("fixture".into())))),
    ] {
        if let Some(message) = message {
            app.deliver(vec![Message::Pdf(app.id, message)]);
            app.settle(vec![]);
        }
        assert!(
            matches!(
                click_at(&mut app, 210., 23.).as_slice(),
                [P::ReadingBarPressed]
            ),
            "{name}"
        );
        assert!(
            click_at(&mut app, 210., 1.).is_empty(),
            "{name} resize edge"
        );
    }
}

fn reading_pointer_app(write: impl FnOnce(&Path)) -> App {
    for font in ui::font::files() {
        iced::advanced::graphics::text::font_system()
            .write()
            .unwrap()
            .load_font(font);
    }
    let mut app = App::open_with("Coastal survey.pdf", write, |app, opening| {
        app.held = Some(Held::new());
        app.absorb(opening);
    });
    app.frame(0., Size::new(1512., 700.), true);
    finish(&mut app);
    app
}

fn press_hand(app: &mut App) {
    let hits = (380..=500)
        .step_by(4)
        .map(|x| click_at(app, x as f32, 23.))
        .find(|hits| matches!(hits.as_slice(), [pdf_window::Message::ChooseReadingHand]))
        .expect("Hand button should be clickable in the full-screen bar");
    app.deliver(vec![Message::Pdf(app.id, hits.into_iter().next().unwrap())]);
    app.settle(vec![]);
    assert!(app.pdf().viewer().unwrap().hand_active());
}

fn reading_point(app: &mut App, x: f32, y: f32) -> iced::Point {
    let (bounds, _, offset) = app.scroller();
    let (x, y) = app
        .pdf()
        .viewer()
        .unwrap()
        .layout
        .to_document(0, prev_pdf::geometry::Point::new(x, y))
        .unwrap();
    let point = iced::Point::new(x + bounds.x - offset.x, y + bounds.y - offset.y);
    assert!(bounds.contains(point), "{point:?} outside {bounds:?}");
    point
}

fn move_pointer(app: &mut App, position: iced::Point) -> Vec<Message> {
    app.pointer = mouse::Cursor::Available(position);
    app.mouse(mouse::Event::CursorMoved { position })
}

fn reading_cursor(app: &mut App) -> mouse::Interaction {
    let mut view = UserInterface::build(
        app.prev.view(app.id),
        app.size,
        app.cache.take().unwrap_or_default(),
        &mut app.renderer,
    );
    let (state, _) = view.update(
        &[],
        app.pointer,
        &mut app.renderer,
        &mut clipboard::Null,
        &mut vec![],
    );
    app.cache = Some(view.into_cache());
    match state {
        iced_runtime::user_interface::State::Updated {
            mouse_interaction, ..
        } => mouse_interaction,
        _ => panic!("expected a settled canvas"),
    }
}

#[test]
fn fullscreen_hand_drags_the_page_and_select_restores_text_and_links() {
    use mouse::{
        Button::Left,
        Event::{ButtonPressed, ButtonReleased},
    };
    use pdf_window::Message as P;
    let mut app = reading_pointer_app(|path| {
        std::fs::write(path, pdf_fixtures::navigation_fixture()).unwrap()
    });
    app.shortcut(Action::ActualSize);
    finish(&mut app);
    let links = iced::futures::executor::block_on(app.pdf().viewer().unwrap().handle.links(0))
        .unwrap()
        .unwrap();
    app.tell_pdf(PdfMessage::LinksReady(0, links));
    let start = reading_point(&mut app, 74., 87.);
    let end = reading_point(&mut app, 187., 87.);
    let (x, y) = app.in_view(start);
    assert!(matches!(
        app.pdf().viewer().unwrap().link_at(x, y),
        Some(prev_pdf::engine::LinkTarget::Page { index: 1, .. })
    ));
    press_hand(&mut app);
    move_pointer(&mut app, start);
    let check_pan = |messages: &[Message], expected| {
        let page: Vec<_> = messages
            .iter()
            .filter_map(|m| match m {
                Message::Pdf(
                    _,
                    P::Viewer(
                        p @ (PdfMessage::Panning(_)
                        | PdfMessage::Pan { .. }
                        | PdfMessage::Press { .. }
                        | PdfMessage::Drag { .. }
                        | PdfMessage::Release { .. }),
                    ),
                ) => Some(p),
                _ => None,
            })
            .collect();
        match expected {
            0 => assert!(
                matches!(page.as_slice(), [PdfMessage::Panning(true)]),
                "{page:?}"
            ),
            1 => assert!(
                matches!(page.as_slice(),[PdfMessage::Pan{dx,dy}] if *dx<0. && *dy==0.),
                "{page:?}"
            ),
            _ => assert!(
                matches!(page.as_slice(), [PdfMessage::Panning(false)]),
                "{page:?}"
            ),
        }
    };
    assert_eq!(reading_cursor(&mut app), mouse::Interaction::Grab);
    app.tell_pdf(PdfMessage::Peek { x, y });
    finish(&mut app);
    assert!(
        app.pdf()
            .viewer()
            .unwrap()
            .peek
            .as_ref()
            .unwrap()
            .image
            .is_some()
    );
    move_pointer(&mut app, iced::Point::new(start.x, start.y + 36.));
    let preview_press = app.mouse(ButtonPressed(Left));
    check_pan(&preview_press, 0);
    assert!(
        preview_press
            .iter()
            .any(|m| matches!(m, Message::Pdf(_, P::Viewer(PdfMessage::Unpeek))))
    );
    assert!(
        !preview_press
            .iter()
            .any(|m| matches!(m, Message::Pdf(_, P::Viewer(PdfMessage::OpenPeek))))
    );
    check_pan(&app.mouse(ButtonReleased(Left)), 2);
    assert_eq!(app.pdf().viewer().unwrap().current, 0);
    move_pointer(&mut app, start);
    check_pan(&app.mouse(ButtonPressed(Left)), 0);
    assert_eq!(reading_cursor(&mut app), mouse::Interaction::Grabbing);
    check_pan(&app.mouse(ButtonReleased(Left)), 2);
    assert_eq!(
        app.pdf().viewer().unwrap().current,
        0,
        "clicking an internal link with Hand must stay here"
    );
    check_pan(&app.mouse(ButtonPressed(Left)), 0);
    check_pan(&move_pointer(&mut app, end), 1);
    check_pan(&app.mouse(ButtonReleased(Left)), 2);
    assert!(app.pdf().viewer().unwrap().selection.is_none());
    // A resize while the mouse is down must not retain an invisible hand drag.
    app.mouse(ButtonPressed(Left));
    assert!(app.pdf().viewer().unwrap().panning());
    app.frame(0., Size::new(1200., 700.), true);
    let moved = move_pointer(&mut app, end);
    assert!(
        !moved
            .iter()
            .any(|m| matches!(m, Message::Pdf(_, P::Viewer(PdfMessage::Pan { .. }))))
    );
    assert!(!app.pdf().viewer().unwrap().panning());
    app.mouse(ButtonReleased(Left));
    app.frame(0., Size::new(1512., 700.), true);
    press_hand(&mut app);
    let select = (360..=480)
        .step_by(4)
        .map(|x| click_at(&mut app, x as f32, 23.))
        .find(|hits| {
            matches!(
                hits.as_slice(),
                [P::Edit(prev::pdf::viewer::editing::EditMessage::SetTool(
                    prev::pdf::markup::Tool::Select
                ))]
            )
        })
        .expect("Select button should be clickable in the full-screen bar");
    app.deliver(vec![Message::Pdf(
        app.id,
        select.into_iter().next().unwrap(),
    )]);
    app.settle(vec![]);
    assert!(!app.pdf().viewer().unwrap().hand_active());
    let start = reading_point(&mut app, 74., 87.);
    let end = reading_point(&mut app, 187., 87.);
    move_pointer(&mut app, start);
    app.mouse(ButtonPressed(Left));
    move_pointer(&mut app, end);
    app.mouse(ButtonReleased(Left));
    let text = app.pdf().viewer().unwrap().selected_text().unwrap();
    assert!(text.contains("Hello"), "{text}");
}

#[test]
fn fullscreen_hand_clears_at_every_exit_and_zoom_matches_the_shortcuts() {
    use pdf_window::Message as P;
    use prev::pdf::{markup::Tool, viewer::editing::EditMessage as E};
    let mut app = reading_pointer_app(five_pages);
    assert!(!app.pdf().viewer().unwrap().hand_active());
    for exit in [
        "Escape",
        "captured Escape",
        "mark",
        "window",
        "narrow",
        "Inspector",
    ] {
        press_hand(&mut app);
        match exit {
            "Escape" => app.shortcut(Action::Escape),
            "captured Escape" => app.deliver(vec![Message::EscapeCaptured(app.id)]),
            "mark" => app.deliver(vec![Message::Pdf(app.id, P::Edit(E::SetTool(Tool::Draw)))]),
            "window" => app.frame(TITLE_BAR, Size::new(1512., 700.), false),
            "narrow" => app.frame(0., Size::new(1200., 700.), true),
            _ => app.deliver(vec![Message::Pdf(app.id, P::ToggleInspector)]),
        }
        app.settle(vec![]);
        assert!(!app.pdf().viewer().unwrap().hand_active(), "{exit}");
        if matches!(exit, "window" | "narrow" | "Inspector") {
            app.deliver(vec![Message::Pdf(app.id, P::ChooseReadingHand)]);
            assert!(
                !app.pdf().viewer().unwrap().hand_active(),
                "stale Hand after {exit}"
            );
        }
        if exit == "Inspector" {
            app.deliver(vec![Message::Pdf(app.id, P::ToggleInspector)]);
        }
        app.frame(0., Size::new(1512., 700.), true);
        assert!(
            !app.pdf().viewer().unwrap().hand_active(),
            "return from {exit}"
        );
    }
    for (pos, action) in [(497., Action::ZoomOut), (544., Action::ZoomIn)] {
        app.shortcut(Action::ActualSize);
        let messages = click_at(&mut app, pos, 23.);
        assert!(matches!(messages.as_slice(),[P::ReadingShortcut(sent)] if *sent==action));
        app.deliver(vec![Message::Pdf(
            app.id,
            messages.into_iter().next().unwrap(),
        )]);
        app.settle(vec![]);
        let actual = app.pdf().viewer().unwrap().layout.zoom;
        app.shortcut(Action::ActualSize);
        let initial = app.pdf().viewer().unwrap().layout.zoom;
        app.shortcut(action);
        assert_ne!(actual, initial);
        assert_eq!(actual, app.pdf().viewer().unwrap().layout.zoom);
    }
}

#[test]
fn fullscreen_hand_pans_over_a_form_without_editing_it_or_stealing_its_keyboard() {
    use mouse::{
        Button::Left,
        Event::{ButtonPressed, ButtonReleased},
    };
    use pdf_window::Message as P;
    let mut app =
        reading_pointer_app(|path| std::fs::write(path, pdf_fixtures::form_fixture()).unwrap());
    app.shortcut(Action::ActualSize);
    let markup = iced::futures::executor::block_on(app.pdf().viewer().unwrap().handle.markup(0))
        .unwrap()
        .unwrap();
    let field = markup
        .fields
        .iter()
        .find(|f| f.name == "name")
        .unwrap()
        .rect;
    app.tell_pdf(PdfMessage::MarkupReady(0, Some(markup)));
    let at = reading_point(
        &mut app,
        (field.x0 + field.x1) / 2.,
        (field.y0 + field.y1) / 2.,
    );
    press_hand(&mut app);
    move_pointer(&mut app, at);
    app.mouse(ButtonPressed(Left));
    app.mouse(ButtonReleased(Left));
    assert!(app.pdf().viewer().unwrap().edit.field.is_none());
    app.deliver(vec![Message::Pdf(
        app.id,
        P::Edit(prev::pdf::viewer::editing::EditMessage::SetTool(
            prev::pdf::markup::Tool::Select,
        )),
    )]);
    app.settle(vec![]);
    app.mouse(ButtonPressed(Left));
    app.mouse(ButtonReleased(Left));
    assert!(app.pdf().viewer().unwrap().edit.field.is_some());
    app.settle(vec![typed("A")]);
    let value = |app: &App| {
        app.pdf()
            .viewer()
            .unwrap()
            .edit
            .field
            .as_ref()
            .unwrap()
            .value
            .clone()
    };
    assert_eq!(value(&app), "A");
    // Keep the live editor focused while the same button command reaches the window.
    app.deliver(vec![Message::Pdf(app.id, P::ChooseReadingHand)]);
    app.settle(vec![]);
    assert!(app.pdf().viewer().unwrap().hand_active());
    let down = app.mouse(ButtonPressed(Left));
    assert!(
        down.iter()
            .any(|m| matches!(m, Message::Pdf(_, P::Viewer(PdfMessage::Panning(true))))),
        "{down:?}"
    );
    app.mouse(ButtonReleased(Left));
    assert_eq!(value(&app), "A");
    app.settle(vec![typed("B")]);
    assert_eq!(value(&app), "AB");
}

#[test]
#[ignore = "writes pointer states and adjacent full-screen layouts to PREV_READING_PICTURES"]
fn fullscreen_pointer_pictures() {
    use pdf_window::Message as P;
    use prev::pdf::{markup::Tool, viewer::editing::EditMessage as E};
    let out = PathBuf::from(std::env::var_os("PREV_READING_PICTURES").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    for font in ui::font::files() {
        iced::advanced::graphics::text::font_system()
            .write()
            .unwrap()
            .load_font(font);
    }
    let mut app = fixture(1512.);
    app.shortcut(Action::Thumbnails);
    app.tell_pdf(PdfMessage::Zoom(prev::pdf::viewer::Zoom::FitWidth));
    let mut low = 1200;
    let mut high = 1512;
    while high - low > 1 {
        let width = low + (high - low) / 2;
        app.frame(0., Size::new(width as f32, 700.), true);
        if matches!(
            click_at(&mut app, 441., 23.).as_slice(),
            [P::ChooseReadingHand]
        ) {
            high = width;
        } else {
            low = width;
        }
    }
    println!("Last ordinary row {low}, first expanded row {high}");
    for width in [low, high] {
        app.frame(0., Size::new(width as f32, 700.), true);
        assert_eq!(
            matches!(
                click_at(&mut app, 441., 23.).as_slice(),
                [P::ChooseReadingHand]
            ),
            width == high
        );
        app.pointer = mouse::Cursor::Unavailable;
        finish(&mut app);
        capture(&mut app, false, &out, "fullscreen");
    }
    app.frame(0., Size::new(1512., 700.), true);
    press_hand(&mut app);
    app.pointer = mouse::Cursor::Unavailable;
    capture(&mut app, false, &out, "hand");
    app.deliver(vec![Message::Pdf(app.id, P::Edit(E::SetTool(Tool::Draw)))]);
    app.settle(vec![]);
    capture(&mut app, false, &out, "marking");
    app.deliver(vec![
        Message::Pdf(app.id, P::Edit(E::SetTool(Tool::Select))),
        Message::Pdf(
            app.id,
            P::ModeSelected(pdf_window::ModeChoice(ViewMode::TwoPages)),
        ),
    ]);
    app.settle(vec![]);
    finish(&mut app);
    capture(&mut app, false, &out, "two-pages");
}

#[test]
fn fullscreen_bar_commands_reach_the_same_document_as_the_menu() {
    use pdf_window::{Message as P, ModeChoice, PageAction, Sidebar};
    let mut app = reading_pointer_app(five_pages);
    macro_rules! check {
        ($x:expr,$pattern:pat) => {{
            let messages = click_at(&mut app, $x, 23.);
            assert!(
                matches!(messages.as_slice(), [$pattern]),
                "at {}: {messages:?}",
                $x
            );
        }};
    }
    check!(307., P::ModeSelected(ModeChoice(ViewMode::Continuous)));
    check!(345., P::ModeSelected(ModeChoice(ViewMode::TwoPages)));
    check!(590., P::ReadingShortcut(Action::ToggleBookmark));
    app.shortcut(Action::ToggleBookmark);
    check!(590., P::ReadingShortcut(Action::ToggleBookmark));
    check!(636., P::ShowSidebar(Some(Sidebar::Notes)));
    app.deliver(vec![Message::Pdf(
        app.id,
        P::ShowSidebar(Some(Sidebar::Notes)),
    )]);
    app.settle(vec![]);
    check!(636., P::ShowSidebar(None));
    assert!(click_at(&mut app, 684., 23.).is_empty());
    assert!(click_at(&mut app, 731., 23.).is_empty());
    app.page_action(PageAction::RotateRight);
    check!(684., P::ReadingShortcut(Action::Undo));
    app.shortcut(Action::Undo);
    check!(731., P::ReadingShortcut(Action::Redo));
    check!(1249., P::PageAction(PageAction::RotateLeft));
    check!(1296., P::PageAction(PageAction::RotateRight));
    check!(1484., P::Overflow(Some(pdf_window::Bar::Main)));
}

#[test]
fn history_from_the_bar_and_more_preserves_live_notes_and_fields_in_the_shared_pdf() {
    use pdf_window::Message as P;
    use prev::pdf::viewer::editing::{AgentEdit, EditMessage};
    use prev_pdf::{
        annotation::{Annotation, Kind},
        engine::Engine,
        mupdf_engine::MupdfEngine,
    };

    for menu in [false, true] {
        for field in [false, true] {
            let mut app = reading_pointer_app(|path| {
                std::fs::write(path, pdf_fixtures::form_fixture()).unwrap()
            });
            app.shortcut(Action::ActualSize);
            for (id, x, contents) in [
                ("first", 180., "Original"),
                ("second", 240., "Earlier separate mark"),
                ("undone", 300., "Undone mark"),
            ] {
                let mut annotation =
                    Annotation::new(id, Kind::Note, Rect::new(x, 120., x + 24., 145.));
                annotation.contents = contents.into();
                app.deliver(vec![Message::Pdf(
                    app.id,
                    P::Edit(EditMessage::Agent(Box::new(AgentEdit::Add {
                        page: 0,
                        annotation,
                    }))),
                )]);
                finish(&mut app);
            }
            app.shortcut(Action::Undo);
            finish(&mut app);
            let viewer = app.pdf().viewer().unwrap();
            let markup = iced::futures::executor::block_on(viewer.handle.markup(0))
                .unwrap()
                .unwrap();
            let at = if field {
                let rect = markup
                    .fields
                    .iter()
                    .find(|f| f.name == "name")
                    .unwrap()
                    .rect;
                Point::new((rect.x0 + rect.x1) / 2., (rect.y0 + rect.y1) / 2.)
            } else {
                Point::new(190., 130.)
            };
            let (x, y) = viewer.layout.to_document(0, at).unwrap();
            app.tell_pdf(PdfMessage::MarkupReady(0, Some(markup)));
            app.tell_pdf(PdfMessage::Press { x, y, clicks: 1 });
            app.tell_pdf(PdfMessage::Release { x, y });
            finish(&mut app);
            for ch in "GRADE".chars() {
                app.settle(vec![typed(&ch.to_string())]);
            }
            for (label, x) in [(prev::fl!("pdf-undo"), 684.), (prev::fl!("pdf-redo"), 731.)] {
                let hits = if menu {
                    app.deliver(vec![Message::Pdf(
                        app.id,
                        P::Overflow(Some(pdf_window::Bar::Main)),
                    )]);
                    app.settle(vec![]);
                    click_label(&mut app, &label)
                } else {
                    click_at(&mut app, x, 23.)
                };
                assert!(
                    hits.iter().any(|m| !matches!(m, P::Overflow(None))),
                    "{label}: {hits:?}"
                );
                app.deliver(hits.into_iter().map(|m| Message::Pdf(app.id, m)).collect());
                finish(&mut app);
                let edit = &app.pdf().viewer().unwrap().edit;
                if field {
                    assert_eq!(edit.field.as_ref().unwrap().value, "GRADE");
                } else {
                    assert_eq!(edit.text.as_ref().unwrap().content.text(), "GRADEOriginal");
                }
            }
            app.deliver(vec![
                Message::WindowFocused(app.id),
                Message::External(crate::External::SaveForShare),
            ]);
            finish(&mut app);
            assert!(app.prev.share_wait.is_none());
            let file = MupdfEngine.open(app.pdf().path()).unwrap();
            let notes: Vec<_> = file
                .annotations(0)
                .unwrap()
                .into_iter()
                .map(|a| a.contents)
                .collect();
            assert_eq!(
                notes,
                [
                    if field { "Original" } else { "GRADEOriginal" },
                    "Earlier separate mark"
                ]
            );
            if field {
                assert_eq!(
                    file.fields(0)
                        .unwrap()
                        .into_iter()
                        .find(|f| f.name == "name")
                        .unwrap()
                        .value,
                    "GRADE"
                );
            }
        }
    }
}

#[test]
fn hand_pan_ends_on_focus_loss_window_change_or_an_outside_release() {
    use mouse::{
        Button::Left,
        Event::{ButtonPressed, ButtonReleased},
    };
    let mut app = reading_pointer_app(five_pages);
    let other = app._dir.path().join("Other.pdf");
    five_pages(&other);
    let open = app.prev.open_document(other);
    app.load(open);
    let other = *app.prev.windows.keys().find(|id| **id != app.id).unwrap();
    press_hand(&mut app);
    for interruption in 0..4 {
        app.deliver(vec![Message::WindowFocused(app.id)]);
        let start = iced::Point::new(580., 370.);
        move_pointer(&mut app, start);
        app.mouse(ButtonPressed(Left));
        assert!(app.pdf().viewer().unwrap().panning());
        let offset = app.scroller().2;
        match interruption {
            0 => app.settle(vec![Event::Window(window::Event::Unfocused)]),
            1 => app.settle(vec![Event::Mouse(mouse::Event::CursorLeft)]),
            2 => app.deliver(vec![Message::WindowFocused(other)]),
            _ => app.deliver(vec![Message::MouseReleased(other)]),
        };
        app.deliver(vec![Message::WindowFocused(app.id)]);
        let movement = move_pointer(&mut app, iced::Point::new(start.x, start.y - 120.));
        assert!(!movement.iter().any(|m| matches!(
            m,
            Message::Pdf(_, pdf_window::Message::Viewer(PdfMessage::Pan { .. }))
        )));
        assert_eq!(app.scroller().2, offset);
        assert_eq!(reading_cursor(&mut app), mouse::Interaction::Grab);
        app.mouse(ButtonReleased(Left));
    }
}

#[test]
fn escape_clears_selected_text_and_releases_hand_in_one_press() {
    let mut app =
        reading_pointer_app(|p| std::fs::write(p, pdf_fixtures::navigation_fixture()).unwrap());
    for hand in [false, true] {
        app.shortcut(Action::SelectAll);
        finish(&mut app);
        assert!(app.pdf().viewer().unwrap().selection.is_some());
        if hand {
            press_hand(&mut app);
        }
        let key = Key::Named(keyboard::key::Named::Escape);
        let event = Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
            modifiers: Modifiers::empty(),
            location: keyboard::Location::Standard,
            text: None,
            repeat: false,
        });
        let mut view = UserInterface::build(
            app.prev.view(app.id),
            app.size,
            app.cache.take().unwrap_or_default(),
            &mut app.renderer,
        );
        let mut messages = vec![];
        let (_, status) = view.update(
            &[event],
            app.pointer,
            &mut app.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        app.cache = Some(view.into_cache());
        assert_eq!(status, [iced::event::Status::Ignored]);
        messages.push(Message::Key(app.id, key, Modifiers::empty()));
        app.deliver(messages);
        let viewer = app.pdf().viewer().unwrap();
        assert!(viewer.selection.is_none());
        assert!(!viewer.hand_active());
        assert!(app.prev.windows[&app.id].fullscreen);
    }
}

#[test]
fn reading_button_feedback_has_the_selected_tile_size_and_theme_colours() {
    use ui::reading::{self, Glyph};
    let mut app = App::open_pdf("Tile.pdf", five_pages);
    // Each hit area is wider than its painted tile. The last button is disabled.
    let glyph = Glyph::Pen;
    let hit = glyph.width() + 32.;
    let size = Size::new(hit * 3., 26.);
    for dark in [false, true] {
        let theme = ui::scheme::theme("Reading".into(), Color::from_rgb8(184, 87, 59), dark);
        let base = reading::tone(&theme, 0xf8f4ee, 0x24201d);
        let row = iced::widget::Row::with_children(
            [(Some(()), false), (Some(()), true), (None, false)]
                .map(|(message, on)| reading::glyph_button(glyph, "Pen".into(), message, on, 32.)),
        );
        let mut view = UserInterface::build(row, size, Cache::default(), &mut app.renderer);
        for (i, active) in [false, true, false].into_iter().enumerate() {
            let x = hit * (i as f32 + 0.5);
            for pressed in [false, true] {
                let pos = iced::Point::new(x, 13.);
                let cursor = mouse::Cursor::Available(pos);
                let event = if pressed {
                    mouse::Event::ButtonPressed(mouse::Button::Left)
                } else {
                    mouse::Event::CursorMoved { position: pos }
                };
                let _ = view.update(
                    &[Event::Mouse(event)],
                    cursor,
                    &mut app.renderer,
                    &mut clipboard::Null,
                    &mut vec![],
                );
                view.draw(
                    &mut app.renderer,
                    &theme,
                    &iced::advanced::renderer::Style {
                        text_color: reading::ink(&theme),
                    },
                    cursor,
                );
                let width = (size.width * 2.) as u32;
                let bytes = app.renderer.screenshot(Size::new(width, 52), 2., base);
                let pixel = |x: u32, y: u32| &bytes[(4 * (y * width + x)) as usize..][..3];
                let paper = base.into_rgba8();
                let off = (hit * i as f32 * 2.) as u32;
                let end = (hit * (i + 1) as f32 * 2.) as u32;
                let painted: Vec<_> = (off..end)
                    .filter(|x| pixel(*x, 26) != &paper[..3])
                    .collect();
                if i == 2 {
                    assert_eq!(pixel((2. * x) as u32, 3), &paper[..3]);
                } else {
                    let w = painted.last().unwrap() - painted.first().unwrap() + 1;
                    assert!(
                        (w as f32 - 2. * (glyph.width() + 7.)).abs() <= 2.,
                        "width {w}"
                    );
                    let alpha = match (dark, pressed) {
                        (false, false) => 0.08,
                        (false, true) => 0.16,
                        (true, false) => 0.12,
                        (true, true) => 0.22,
                    };
                    let from = if active {
                        reading::tone(&theme, 0xf4ddd3, 0x3d2a22)
                    } else {
                        base
                    }
                    .into_rgba8();
                    let to = if active {
                        Color::BLACK
                    } else {
                        reading::ink(&theme)
                    }
                    .into_rgba8();
                    for y in [1, 3, 50] {
                        for ((v, a), b) in pixel((2. * x) as u32, y).iter().zip(from).zip(to) {
                            let expected =
                                (a as f32 * (1. - alpha) + b as f32 * alpha).round() as u8;
                            assert!(
                                v.abs_diff(expected) <= 2,
                                "{dark} {pressed} {active} {v} != {expected}"
                            );
                        }
                    }
                }
            }
            let _ = view.update(
                &[Event::Mouse(mouse::Event::ButtonReleased(
                    mouse::Button::Left,
                ))],
                mouse::Cursor::Unavailable,
                &mut app.renderer,
                &mut clipboard::Null,
                &mut vec![],
            );
        }
    }
}

fn capture_scrollbars(out: &Path) {
    let mut app = fixture(900.);
    app.shortcut(Action::Thumbnails);
    app.frame(TITLE_BAR, Size::new(900., 420.), false);
    finish(&mut app);
    let mut panes = app.scrollers();
    panes.retain(|(bounds, content, _)| content.height > bounds.height);
    panes.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    assert_eq!(panes.len(), 2);
    for dark in [false, true] {
        let neutral = iced::Point::new(300., 30.);
        move_pointer(&mut app, neutral);
        std::thread::sleep(Duration::from_millis(620));
        app.settle(vec![]);
        std::thread::sleep(Duration::from_millis(170));
        capture(&mut app, dark, out, "scroll-rest");
        let initial = offsets(&app.scrollers());
        for (kind, (bounds, _, _)) in ["sidebar", "page"].into_iter().zip(&panes) {
            move_pointer(
                &mut app,
                iced::Point::new(bounds.x + bounds.width - 9., bounds.y + 14.),
            );
            app.settle(vec![]);
            std::thread::sleep(Duration::from_millis(170));
            capture(&mut app, dark, out, &format!("scroll-hover-{kind}"));
            assert_eq!(offsets(&app.scrollers()), initial);
            move_pointer(&mut app, neutral);
            std::thread::sleep(Duration::from_millis(620));
            app.settle(vec![]);
            std::thread::sleep(Duration::from_millis(170));
        }
    }
}

fn menu_scroll(app: &mut App) -> (Rectangle, Rectangle, Vector) {
    let menu_right = app.size.width - 9.;
    app.scrollers()
        .into_iter()
        .find(|(bounds, content, _)| {
            bounds.y >= 46.
                && (bounds.x + bounds.width - menu_right).abs() < 0.01
                && bounds.width >= 236.
                && bounds.width < 270.
                && content.height > bounds.height
        })
        .expect("the open menu's scrollable viewport")
}

#[test]
fn the_short_more_menu_scrolls_below_the_bar_and_its_button_stays_reachable() {
    use pdf_window::{Bar, Message as P};
    let mut app = App::open_pdf("Menu.pdf", five_pages);
    app.frame(TITLE_BAR, Size::new(420., 320.), false);
    app.deliver(vec![Message::Pdf(app.id, P::Overflow(Some(Bar::Main)))]);
    app.settle(vec![]);
    let (bounds, _, before) = menu_scroll(&mut app);
    assert_eq!(
        bounds.y, 67.,
        "54-point bar, 4-point gap and 9-point menu padding"
    );
    assert!(bounds.y + bounds.height <= 311.);
    let heading = label_bounds(&mut app, &prev::fl!("reading-pages")).unwrap();
    assert!(heading.y >= bounds.y);
    let thumb_pixels = |app: &mut App| {
        let picture = reading_image(app, false);
        let end = ((bounds.x + bounds.width) * 2.) as u32;
        (end - 28..end)
            .filter(|x| {
                picture.get_pixel(*x, ((bounds.y + 14.) * 2.) as u32).0[..3] == [184, 87, 59]
            })
            .count()
    };
    assert_eq!(thumb_pixels(&mut app), 6);
    move_pointer(
        &mut app,
        iced::Point::new(bounds.x + bounds.width - 7., bounds.y + 12.),
    );
    std::thread::sleep(Duration::from_millis(170));
    assert_eq!(thumb_pixels(&mut app), 18);
    let document_offset = app.offset();
    app.pointer = mouse::Cursor::Available(iced::Point::new(bounds.center_x(), bounds.center_y()));
    app.mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0., y: -1500. },
    });
    let (_, _, after) = menu_scroll(&mut app);
    assert!(after.y > before.y);
    assert_eq!(app.offset(), document_offset);
    // A real bottom-row click is now reachable; leave the menu open for the anchor check.
    let commands = click_at(&mut app, bounds.center_x(), bounds.y + bounds.height - 12.);
    assert!(
        commands.iter().any(|m| matches!(m, P::ToggleFloatingBars)),
        "{commands:?}"
    );
    assert!(
        click_at(&mut app, 394., 23.)
            .iter()
            .any(|m| matches!(m, P::Overflow(None)))
    );
}

#[test]
fn standard_and_overflow_menu_commands_share_the_same_row_pitch() {
    use pdf_window::{Bar, Message as P};
    let mut app = App::open_pdf("Menu.pdf", five_pages);
    app.frame(TITLE_BAR, Size::new(420., 700.), false);
    app.deliver(vec![Message::Pdf(app.id, P::Overflow(Some(Bar::Main)))]);
    app.settle(vec![]);
    let tools = prev::fl!("reading-page-tools");
    let print = prev::fl!("menu-print");
    let undo = label_bounds(&mut app, &prev::fl!("pdf-undo")).unwrap();
    let mut rows = laid_out_labels(&mut app);
    rows.retain(|(_, b)| (b.x - undo.x).abs() < 0.01 && b.y >= undo.y);
    rows.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    assert!(
        rows.iter()
            .any(|(name, _)| name.starts_with(&prev::fl!("assistant-title")))
    );
    assert!(
        rows.iter()
            .any(|(name, _)| name.starts_with(&prev::fl!("menu-share")))
    );
    assert_eq!(rows.last().unwrap().0, prev::fl!("reading-other-toolbars"));
    for pair in rows.windows(2) {
        let divider = pair[1].0 == tools || pair[1].0 == print;
        let pitch = pair[1].1.center_y() - pair[0].1.center_y();
        let expected = if divider { 30.5 } else { 26.5 };
        assert!(
            (pitch - expected).abs() < 0.001,
            "{} to {} measured {pitch}",
            pair[0].0,
            pair[1].0
        );
    }
}

#[test]
#[ignore = "writes light and dark reading bar pictures to PREV_READING_PICTURES"]
fn runtime_sf_symbols_pictures() {
    use ::image::GenericImageView;
    let out = PathBuf::from(std::env::var_os("PREV_READING_PICTURES").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    for font in ui::font::files() {
        iced::advanced::graphics::text::font_system()
            .write()
            .unwrap()
            .load_font(font);
    }

    let save_pair = |app: &mut App, out: &Path, name: &str, crop_h: u32| {
        for dark in [false, true] {
            let suffix = if dark { "dark" } else { "light" };
            let full = reading_image(app, dark);
            full.save(out.join(format!("{name}-{suffix}.png"))).unwrap();
            let h = crop_h.min(full.height());
            let strip = full.view(0, 0, full.width(), h).to_image();
            strip
                .save(out.join(format!("strip-{name}-{suffix}.png")))
                .unwrap();
        }
    };

    // Ordinary reading bar (900 pt), without and with the markup strip.
    let mut app = fixture(900.);
    app.shortcut(Action::Thumbnails);
    app.tell_pdf(PdfMessage::Zoom(prev::pdf::viewer::Zoom::FitWidth));
    app.tell_pdf(PdfMessage::GoTo {
        page: 2,
        point: None,
    });
    finish(&mut app);
    save_pair(&mut app, &out, "window-900", 120);

    app.deliver(vec![Message::Pdf(
        app.id,
        pdf_window::Message::ToggleMarkupBar,
    )]);
    app.settle(vec![]);
    save_pair(&mut app, &out, "window-markup-900", 210);

    // Full-screen bar (1512 pt) showing all expanded controls, light and dark.
    app.deliver(vec![Message::Pdf(
        app.id,
        pdf_window::Message::ToggleMarkupBar,
    )]);
    app.page_action(pdf_window::PageAction::RotateRight);
    app.frame(0., Size::new(1512., 700.), true);
    finish(&mut app);
    save_pair(&mut app, &out, "fullscreen-1512", 110);

    // Full-screen bar with bookmark filled and markup strip open.
    app.shortcut(Action::ToggleBookmark);
    app.deliver(vec![Message::Pdf(
        app.id,
        pdf_window::Message::ToggleMarkupBar,
    )]);
    app.settle(vec![]);
    save_pair(&mut app, &out, "fullscreen-markup-1512", 200);
}
