//! Files that Finder opens. A Mac does not start a program twice: it tells the one that runs, through
//! the delegate of the application, which winit leaves to us.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::Sender;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationDelegate};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSURL};

use crate::app::Message;

/// The window, and the files that came before it was there.
static WINDOW: Mutex<(Option<Sender<Message>>, Vec<PathBuf>)> = Mutex::new((None, Vec::new()));

define_class!(
    // SAFETY: NSObject may have subclasses, and this one has nothing to drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustBlockDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(application:openURLs:))]
        fn open(&self, _application: &NSApplication, urls: &NSArray<NSURL>) {
            let files = urls.iter().filter(|url| url.isFileURL()).filter_map(|url| url.path());
            opened(files.map(|path| PathBuf::from(path.to_string())).collect());
        }
    }
);

fn opened(files: Vec<PathBuf>) {
    let mut window = WINDOW.lock().unwrap();
    match &window.0 {
        _ if files.is_empty() => {}
        Some(sender) => drop(sender.send(Message::Opened(files))),
        None => window.1.extend(files),
    }
}

/// From here on files are taken. After winit has made the application, and before it runs.
pub fn listen() {
    let Some(main) = MainThreadMarker::new() else { return };
    // SAFETY: `init` of NSObject takes nothing and gives the object back.
    let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(main), init] };
    NSApplication::sharedApplication(main).setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The application holds it weakly, and needs it to the end.
    std::mem::forget(delegate);
}

/// Files go to this window, first those that came already.
pub fn send_to(sender: Sender<Message>) {
    let waiting = {
        let mut window = WINDOW.lock().unwrap();
        window.0 = Some(sender);
        std::mem::take(&mut window.1)
    };
    opened(waiting);
}
