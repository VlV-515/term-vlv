//! Native menu bar. Custom items are sent to the interface as `menu` events; their ids and
//! keys are the ones of `src/lib/shortcuts.ts`.

use tauri::menu::{Menu, MenuBuilder, MenuItem, SubmenuBuilder};
use tauri::{AppHandle, Runtime};

const NAME: &str = "Term vlv";

pub fn build<R: Runtime>(app: &AppHandle<R>, spanish: bool) -> tauri::Result<Menu<R>> {
    let t = |en: &str, es: &str| if spanish { es.to_string() } else { en.to_string() };
    let item =
        |id: &str, en: &str, es: &str, key: &str| MenuItem::with_id(app, id, t(en, es), true, (!key.is_empty()).then_some(key));

    let main = SubmenuBuilder::new(app, NAME)
        .item(&item("about", "About Term vlv", "Acerca de Term vlv", "")?)
        .separator()
        .item(&item("settings", "Settings", "Ajustes", "Cmd+,")?)
        .separator()
        .hide_with_text(t("Hide Term vlv", "Ocultar Term vlv"))
        .hide_others_with_text(t("Hide others", "Ocultar otros"))
        .show_all_with_text(t("Show all", "Mostrar todo"))
        .separator()
        // Not the predefined item: running commands must be confirmed first.
        .item(&item("quit", "Quit Term vlv", "Salir de Term vlv", "Cmd+Q")?)
        .build()?;
    let file = SubmenuBuilder::new(app, t("File", "Archivo"))
        .item(&item("new-tab", "New tab", "Nueva pestaña", "Cmd+T")?)
        .item(&item("split-right", "Split right", "Dividir a la derecha", "Cmd+D")?)
        .item(&item("split-down", "Split down", "Dividir abajo", "Cmd+Shift+D")?)
        .separator()
        .item(&item("add-bookmark", "Bookmark this location", "Agregar ubicación a marcadores", "Cmd+Alt+B")?)
        .separator()
        .item(&item("close", "Close", "Cerrar", "Cmd+W")?)
        .build()?;
    let edit = SubmenuBuilder::new(app, t("Edit", "Edición"))
        .undo_with_text(t("Undo", "Deshacer"))
        .redo_with_text(t("Redo", "Rehacer"))
        .separator()
        .cut_with_text(t("Cut", "Cortar"))
        .copy_with_text(t("Copy", "Copiar"))
        .paste_with_text(t("Paste", "Pegar"))
        .select_all_with_text(t("Select all", "Seleccionar todo"))
        .separator()
        .item(&item("find", "Find in terminal", "Buscar en la terminal", "Cmd+F")?)
        .item(&item("clear", "Clear terminal", "Limpiar terminal", "Cmd+Alt+K")?)
        .build()?;
    let view = SubmenuBuilder::new(app, t("View", "Ver"))
        .item(&item("palette", "Search everything", "Buscar todo", "Cmd+K")?)
        .separator()
        .item(&item("tabs", "Show or hide tabs", "Mostrar u ocultar pestañas", "Cmd+B")?)
        .item(&item("files", "Files", "Archivos", "Cmd+Shift+E")?)
        .item(&item("bookmarks", "Bookmarks", "Marcadores", "Cmd+Shift+B")?)
        .item(&item("favorites", "Favorite commands", "Comandos favoritos", "Cmd+Shift+F")?)
        .item(&item("history", "History", "Historial", "Cmd+Shift+H")?)
        .item(&item("servers", "Servers", "Servidores", "Cmd+Shift+S")?)
        .separator()
        .item(&item("bigger", "Bigger text", "Texto más grande", "Cmd+=")?)
        .item(&item("smaller", "Smaller text", "Texto más pequeño", "Cmd+-")?)
        .item(&item("normal-size", "Normal text size", "Tamaño normal", "Cmd+0")?)
        .separator()
        .fullscreen_with_text(t("Enter full screen", "Pantalla completa"))
        .build()?;
    let window = SubmenuBuilder::new(app, t("Window", "Ventana"))
        .minimize_with_text(t("Minimize", "Minimizar"))
        .maximize_with_text("Zoom")
        .separator()
        .item(&item("next-tab", "Next tab", "Pestaña siguiente", "Cmd+Shift+]")?)
        .item(&item("previous-tab", "Previous tab", "Pestaña anterior", "Cmd+Shift+[")?)
        .item(&item("move-up", "Move tab up", "Subir pestaña", "Cmd+Alt+Up")?)
        .item(&item("move-down", "Move tab down", "Bajar pestaña", "Cmd+Alt+Down")?)
        .item(&item("next-pane", "Next pane", "Panel siguiente", "Cmd+]")?)
        .item(&item("previous-pane", "Previous pane", "Panel anterior", "Cmd+[")?)
        .build()?;
    MenuBuilder::new(app).items(&[&main, &file, &edit, &view, &window]).build()
}

#[tauri::command]
pub fn set_menu_language(app: AppHandle, spanish: bool) -> crate::error::Result<()> {
    build(&app, spanish)
        .and_then(|menu| app.set_menu(menu))
        .map(drop)
        .map_err(|e| crate::error::AppError::new("io", e.to_string()))
}
