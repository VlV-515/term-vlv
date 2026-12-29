mod commands;
mod connection;
mod error;
mod files;
mod history;
mod menu;
mod notifications;
mod process;
mod scanner;
mod servers;
mod store;
mod terminal;
#[cfg(test)]
mod testing;
mod update;

use files::Files;
use history::{Entry, History};
use store::Store;
use tauri::{Emitter, Manager, RunEvent};
use terminal::{Event, Setup, Terminals};

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Lets a test run use its own data instead of the user's.
            let dir = match std::env::var_os("TERM_VLV_DATA_DIR") {
                Some(dir) => dir.into(),
                None => app.path().app_data_dir()?,
            };
            let store = Store::new(&dir);
            app.set_menu(menu::build(app.handle(), store.spanish())?)?;
            app.manage(store);
            app.manage(History::new(&dir));
            app.manage(Files::default());
            app.manage(update::Pending::default());
            let handle = app.handle().clone();
            app.manage(Terminals::new(Setup::new(&dir)?, move |event| {
                remember(&handle.state::<History>(), &event);
                let _ = handle.emit("terminal", event);
            }));
            notifications::listen(app.handle());
            #[cfg(debug_assertions)]
            run_script(app.handle());
            Ok(())
        })
        .on_menu_event(|app, event| {
            let _ = app.emit("menu", event.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![
            commands::load,
            commands::save,
            commands::home_folder,
            commands::terminal_open,
            commands::terminal_write,
            commands::terminal_resize,
            commands::terminal_drawn,
            commands::terminals_busy,
            commands::terminals_close,
            commands::copy_text,
            commands::read_clipboard,
            commands::open_link,
            commands::notify,
            commands::set_badge,
            commands::quit,
            commands::history_search,
            commands::history_remove,
            commands::history_clear,
            commands::history_import,
            commands::servers,
            commands::server_save,
            commands::server_remove,
            commands::files_home,
            commands::files_list,
            commands::files_existing,
            commands::files_make,
            commands::files_rename,
            commands::files_delete,
            commands::files_preview,
            commands::files_transfer,
            commands::files_stop,
            commands::files_open,
            commands::files_reveal,
            commands::find_path,
            commands::export_backup,
            commands::import_backup,
            menu::set_menu_language,
            update::update_check,
            update::update_download,
            update::update_install,
            #[cfg(debug_assertions)]
            press_key,
        ])
        .build(tauri::generate_context!())
        .expect("failed to start the app");
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<Terminals>().close_all();
        }
    });
}

fn remember(history: &History, event: &Event) {
    let Event::Finished { command, code, ms, cwd, host, hidden: false, .. } = event else { return };
    let entry =
        Entry { command: command.clone(), cwd: Some(cwd.clone()), host: host.clone(), at: history::now(), code: *code, ms: *ms };
    if let Err(error) = history.add(entry) {
        eprintln!("history: {error}");
    }
}

/// Only in debug builds: presses a key on the native menu, as macOS does with the keyboard of
/// the person. Returns whether some item took it.
#[cfg(debug_assertions)]
#[tauri::command]
fn press_key(code: u16, flags: u64) -> bool {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use std::ffi::c_void;
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreateKeyboardEvent(source: *const c_void, code: u16, down: bool) -> *mut c_void;
        fn CGEventSetFlags(event: *mut c_void, flags: u64);
        fn CFRelease(value: *const c_void);
    }
    // SAFETY: synchronous commands run in the main thread, and the event is only posted here.
    unsafe {
        let source = CGEventCreateKeyboardEvent(std::ptr::null(), code, true);
        CGEventSetFlags(source, flags);
        let event: Option<Retained<AnyObject>> = msg_send![class!(NSEvent), eventWithCGEvent: source.cast::<CGEvent>()];
        CFRelease(source);
        let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
        let menu: Retained<AnyObject> = msg_send![&*app, mainMenu];
        event.is_some_and(|event| msg_send![&*menu, performKeyEquivalent: &*event])
    }
}

/// Objective-C checks the name of the type.
#[cfg(debug_assertions)]
#[repr(C)]
struct CGEvent([u8; 0]);
#[cfg(debug_assertions)]
// SAFETY: an opaque type of CoreGraphics.
unsafe impl objc2::RefEncode for CGEvent {
    const ENCODING_REF: objc2::Encoding = objc2::Encoding::Pointer(&objc2::Encoding::Struct("__CGEvent", &[]));
}

/// Only in debug builds: runs a script in the window, to test the real app. See `docs/TESTING.md`.
#[cfg(debug_assertions)]
fn run_script(app: &tauri::AppHandle) {
    let Some(script) = std::env::var_os("TERM_VLV_SCRIPT").and_then(|path| std::fs::read_to_string(path).ok()) else { return };
    let window = app.get_webview_window("main").expect("the main window");
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let _ = window.eval(script);
    });
}
