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

use files::Files;
use history::{Entry, History};
use store::Store;
use tauri::{Emitter, Manager, RunEvent};
use terminal::{Event, Setup, Terminals};

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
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
