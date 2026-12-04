//! Look Up on macOS: a force click on a word shows the system's
//! definition panel for it, as Preview does, over the word itself.

#![allow(unsafe_code)]

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSPoint, NSString};

/// Shows the definition of `word`, whose baseline starts at `at` in the key
/// window's view (points from its top left) and whose text is about `size`
/// points tall, so the system's highlight sits on the word.
pub fn show(word: &str, at: (f64, f64), size: f64) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let word = word.trim();
    if word.is_empty() {
        return;
    }
    let app = NSApplication::sharedApplication(mtm);
    let Some(view) = app.keyWindow().and_then(|window| window.contentView()) else {
        return;
    };
    let (Some(font_class), Some(dictionary_class), Some(string_class)) = (
        AnyClass::get(c"NSFont"),
        AnyClass::get(c"NSDictionary"),
        AnyClass::get(c"NSAttributedString"),
    ) else {
        return;
    };
    // SAFETY: plain AppKit and Foundation calls on the main thread, with
    // arguments of the types the selectors take.
    unsafe {
        let font: Retained<AnyObject> = msg_send![font_class, systemFontOfSize: size.max(4.0)];
        let key = NSString::from_str("NSFont");
        let attributes: Retained<AnyObject> =
            msg_send![dictionary_class, dictionaryWithObject: &*font, forKey: &*key];
        let text = NSString::from_str(word);
        let allocated: *mut AnyObject = msg_send![string_class, alloc];
        let string: Retained<AnyObject> = Retained::from_raw(msg_send![
            allocated,
            initWithString: &*text,
            attributes: &*attributes
        ])
        .expect("an attributed string");
        let _: () = msg_send![
            &*view,
            showDefinitionForAttributedString: &*string,
            atPoint: NSPoint::new(at.0, at.1)
        ];
    }
}
