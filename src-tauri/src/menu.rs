//! Native menu bar. Custom items are sent to the interface as `menu` events.

use tauri::menu::{Menu, MenuBuilder, MenuItem, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

const NAME: &str = "Term vlv";

pub fn build<R: Runtime>(app: &AppHandle<R>, spanish: bool) -> tauri::Result<Menu<R>> {
    let t = |en: &str, es: &str| if spanish { es.to_string() } else { en.to_string() };
    let item = |id: &str, text: String, key: Option<&str>| MenuItem::with_id(app, id, text, true, key);

    let main = SubmenuBuilder::new(app, NAME)
        .item(&item("about", t("About Term vlv", "Acerca de Term vlv"), None)?)
        .separator()
        .item(&item("settings", t("Settings", "Ajustes"), Some("Cmd+,"))?)
        .separator()
        .hide_with_text(t("Hide Term vlv", "Ocultar Term vlv"))
        .hide_others_with_text(t("Hide others", "Ocultar otros"))
        .show_all_with_text(t("Show all", "Mostrar todo"))
        .separator()
        .quit_with_text(t("Quit Term vlv", "Salir de Term vlv"))
        .build()?;
    let edit = SubmenuBuilder::new(app, t("Edit", "Edición"))
        .undo_with_text(t("Undo", "Deshacer"))
        .redo_with_text(t("Redo", "Rehacer"))
        .separator()
        .cut_with_text(t("Cut", "Cortar"))
        .copy_with_text(t("Copy", "Copiar"))
        .paste_with_text(t("Paste", "Pegar"))
        .select_all_with_text(t("Select all", "Seleccionar todo"))
        .build()?;
    let view =
        SubmenuBuilder::new(app, t("View", "Ver")).fullscreen_with_text(t("Enter full screen", "Pantalla completa")).build()?;
    let window = SubmenuBuilder::new(app, t("Window", "Ventana"))
        .minimize_with_text(t("Minimize", "Minimizar"))
        .maximize_with_text("Zoom")
        .build()?;
    MenuBuilder::new(app).items(&[&main, &edit, &view, &window]).build()
}

#[tauri::command]
pub fn set_menu_language(app: AppHandle, spanish: bool) -> crate::error::Result<()> {
    build(&app, spanish)
        .and_then(|menu| app.set_menu(menu))
        .map(drop)
        .map_err(|e| crate::error::AppError::new("io", e.to_string()))
}
