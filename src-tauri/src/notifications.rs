//! macOS notifications for when the app is not in front. macOS asks for permission the
//! first time there is something to say. A click goes to the pane.

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest, UNNotificationResponse,
    UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use tauri::{AppHandle, Emitter, Manager};

/// The center, or nothing outside of an app bundle, where asking for it would end the process.
fn center() -> Option<Retained<UNUserNotificationCenter>> {
    let packaged = NSBundle::mainBundle().bundlePath().to_string().ends_with(".app");
    packaged.then(UNUserNotificationCenter::currentNotificationCenter)
}

/// Must run on the main thread.
pub fn listen(app: &AppHandle) {
    let (Some(center), Some(main)) = (center(), MainThreadMarker::new()) else { return };
    let listener = Listener::new(app.clone(), main);
    center.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
    // The center does not retain it, and it lives as long as the app.
    std::mem::forget(listener);
}

/// A second notification of the same pane replaces the first one.
pub fn show(pane: String, title: String, body: String) {
    let Some(center) = center() else { return };
    let answered = RcBlock::new(move |yes: Bool, _: *mut NSError| {
        if !yes.as_bool() {
            return;
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&title));
        content.setBody(&NSString::from_str(&body));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(&pane), &content, None);
        UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, None);
    });
    center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &answered);
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the class does not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppHandle]
    struct Listener;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for Listener {}

    // SAFETY: the method has the signature that the protocol declares.
    unsafe impl UNUserNotificationCenterDelegate for Listener {
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(&self, _: &UNUserNotificationCenter, answer: &UNNotificationResponse, done: &DynBlock<dyn Fn()>) {
            let app = self.ivars();
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            let _ = app.emit("go-to-pane", answer.notification().request().identifier().to_string());
            done.call(());
        }
    }
);

impl Listener {
    fn new(app: AppHandle, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(app);
        // SAFETY: `init` of `NSObject`.
        unsafe { msg_send![super(this), init] }
    }
}
