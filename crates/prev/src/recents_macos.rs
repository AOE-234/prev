//! Recent files on macOS, as Preview keeps them. Each file prev opens is
//! noted with the shared document controller, which keeps the list, as
//! long as System Settings says, that the Dock shows when prev's icon is
//! right-clicked; choosing one there reaches prev as Finder's opens do,
//! through the application delegate. File > Open Recent shows the same
//! list. AppKit fills that menu itself only in apps whose menus come from
//! a nib, so here a delegate fills it each time it opens.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSDocumentController, NSMenu, NSMenuDelegate, NSMenuItem, NSWorkspace,
};
use objc2_foundation::{NSInteger, NSSize, NSString, NSURL};

type Handler = Box<dyn Fn(PathBuf) + Send>;
static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

thread_local! {
    /// The Open Recent menu's delegate; the menu holds it weakly.
    static DELEGATE: RefCell<Option<Retained<RecentMenu>>> = const { RefCell::new(None) };
}

/// Calls `handler` with each file chosen from File > Open Recent.
pub fn set_handler(handler: impl Fn(PathBuf) + Send + 'static) {
    *HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(handler));
}

/// Adds `path` to the top of prev's recent files, unless it is a file of
/// the moment in the temporary folder, such as one a drag or paste made.
/// Call it on the main thread, where iced runs.
pub fn note(path: &Path) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if is_temporary(path) || !path.is_file() {
        return;
    }
    let Some(path) = path.to_str() else {
        return;
    };
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    NSDocumentController::sharedDocumentController(mtm).noteNewRecentDocumentURL(&url);
}

fn is_temporary(path: &Path) -> bool {
    let temp = std::env::temp_dir();
    let temp = std::fs::canonicalize(&temp).unwrap_or(temp);
    path.starts_with(&temp)
}

define_class!(
    /// Fills File > Open Recent as it opens, and answers its items.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrevRecentMenu"]
    #[ivars = String]
    struct RecentMenu;

    unsafe impl NSObjectProtocol for RecentMenu {}

    unsafe impl NSMenuDelegate for RecentMenu {
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            self.fill(menu);
        }
    }

    impl RecentMenu {
        #[unsafe(method(openRecent:))]
        fn open_recent(&self, item: &NSMenuItem) {
            let Some(object) = item.representedObject() else {
                return;
            };
            let Ok(url) = object.downcast::<NSURL>() else {
                return;
            };
            let Some(path) = url.path() else {
                return;
            };
            if let Some(handler) = &*HANDLER.lock().unwrap_or_else(|e| e.into_inner()) {
                handler(PathBuf::from(path.to_string()));
            }
        }

        #[unsafe(method(clearRecent:))]
        fn clear_recent(&self, _item: &NSMenuItem) {
            let mtm = self.mtm();
            // SAFETY: the sender is only passed on as the action's sender.
            unsafe { NSDocumentController::sharedDocumentController(mtm).clearRecentDocuments(None) };
        }
    }
);

impl RecentMenu {
    /// The recent files, newest first, each with its icon, then Clear
    /// Menu, which is dimmed when there are none. Files that share a name
    /// show their folder too, as Preview's do.
    fn fill(&self, menu: &NSMenu) {
        let mtm = self.mtm();
        menu.removeAllItems();
        let urls = NSDocumentController::sharedDocumentController(mtm).recentDocumentURLs();
        let paths: Vec<(Retained<NSURL>, PathBuf)> = urls
            .iter()
            .filter_map(|url| Some((url.clone(), PathBuf::from(url.path()?.to_string()))))
            .collect();
        let name = |path: &Path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string_lossy().into_owned())
        };
        let workspace = NSWorkspace::sharedWorkspace();
        for (url, path) in &paths {
            let mut title = name(path);
            let shared = paths
                .iter()
                .filter(|(_, other)| name(other) == title)
                .count()
                > 1;
            if shared && let Some(folder) = path.parent().and_then(Path::file_name) {
                title = format!("{title} — {}", folder.to_string_lossy());
            }
            let item = menu_item(mtm, &title, Some(sel!(openRecent:)));
            unsafe { item.setTarget(Some(self)) };
            unsafe { item.setRepresentedObject(Some(url)) };
            let icon = workspace.iconForFile(&NSString::from_str(&path.to_string_lossy()));
            icon.setSize(NSSize::new(16.0, 16.0));
            item.setImage(Some(&icon));
            show_image(&item);
            menu.addItem(&item);
        }
        if !paths.is_empty() {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
        }
        let action = (!paths.is_empty()).then_some(sel!(clearRecent:));
        let clear = menu_item(mtm, self.ivars(), action);
        if action.is_some() {
            unsafe { clear.setTarget(Some(self)) };
        }
        menu.addItem(&clear);
    }
}

/// Shows `item`'s icon on macOS 27 and later, whose menus hide images an
/// app does not ask to show (`preferredImageVisibility`, `.visible`);
/// earlier versions show them anyway.
fn show_image(item: &NSMenuItem) {
    let setter = sel!(setPreferredImageVisibility:);
    if item.respondsToSelector(setter) {
        const VISIBLE: NSInteger = 1;
        // SAFETY: the item answers the selector, which takes an NSInteger.
        let _: () = unsafe { msg_send![item, setPreferredImageVisibility: VISIBLE] };
    }
}

fn menu_item(
    mtm: MainThreadMarker,
    title: &str,
    action: Option<objc2::runtime::Sel>,
) -> Retained<NSMenuItem> {
    unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            NSMenuItem::alloc(mtm),
            &NSString::from_str(title),
            action,
            &NSString::new(),
        )
    }
}

/// Puts File > Open Recent after the item at `after` in the File menu,
/// the menu bar's second, after the app menu. Call it after the menu bar
/// is installed.
pub fn install_menu(title: &str, clear: &str, after: isize) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(file) = app
        .mainMenu()
        .and_then(|bar| bar.itemAtIndex(1))
        .and_then(|item| item.submenu())
    else {
        return;
    };
    let delegate: Retained<RecentMenu> = {
        let this = RecentMenu::alloc(mtm).set_ivars(clear.to_owned());
        unsafe { msg_send![super(this), init] }
    };
    let recent = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
    recent.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // A first fill, so the menu shows as having items before it opens.
    delegate.fill(&recent);
    let item = menu_item(mtm, title, None);
    item.setSubmenu(Some(&recent));
    file.insertItem_atIndex(&item, after + 1);
    DELEGATE.with(|slot| *slot.borrow_mut() = Some(delegate));
}
