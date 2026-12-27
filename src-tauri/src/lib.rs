mod commands;
mod error;
mod menu;
mod store;

use store::Store;
use tauri::{Emitter, Manager};

pub fn run() {
    tauri::Builder::default()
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
            Ok(())
        })
        .on_menu_event(|app, event| {
            let _ = app.emit("menu", event.id().as_ref());
        })
        .invoke_handler(tauri::generate_handler![commands::load_settings, commands::save_settings, menu::set_menu_language,])
        .run(tauri::generate_context!())
        .expect("failed to start the app");
}
