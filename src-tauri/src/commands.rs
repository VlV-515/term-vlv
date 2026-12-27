//! Thin commands: take the call, use a module, return.

use crate::error::{AppError, Result};
use crate::files::{Files, Job, Listing, Outcome, Place, Preview, Progress, join};
use crate::history::{Entry, History, Query};
use crate::servers::{self, Server};
use crate::store::{self, Store};
use crate::terminal::{Open, Terminals};
use serde::Deserialize;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

/// Work that can wait for a disk or a process, outside of the threads of the app.
pub async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| AppError::new("io", e.to_string()))?
}

pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| "/".into())
}

#[tauri::command]
pub fn load(store: State<Store>, name: &str) -> Result<Option<Value>> {
    store.load(name)
}

#[tauri::command]
pub fn save(store: State<Store>, name: &str, value: Value) -> Result<()> {
    store.save(name, &value)
}

#[tauri::command]
pub fn home_folder() -> PathBuf {
    home()
}

/// Starts in the person's folder when `cwd` no longer exists.
#[tauri::command]
pub async fn terminal_open(
    terminals: State<'_, Terminals>,
    id: String,
    cwd: Option<PathBuf>,
    cols: u16,
    rows: u16,
    run: Option<String>,
    output: Channel<InvokeResponseBody>,
) -> Result<()> {
    let terminals = terminals.inner().clone();
    blocking(move || {
        let cwd = cwd.filter(|folder| folder.is_absolute() && folder.is_dir()).unwrap_or_else(home);
        let open = Open { id: &id, cwd: &cwd, size: (cols, rows), run };
        terminals.open(open, move |bytes| {
            let _ = output.send(InvokeResponseBody::Raw(bytes));
        })
    })
    .await
}

/// Not async, so the calls keep their order.
#[tauri::command]
pub fn terminal_write(terminals: State<Terminals>, id: &str, data: String) {
    terminals.write(id, data);
}

#[tauri::command]
pub fn terminal_resize(terminals: State<Terminals>, id: &str, cols: u16, rows: u16) -> Result<()> {
    terminals.resize(id, cols, rows)
}

#[tauri::command]
pub fn terminal_drawn(terminals: State<Terminals>, id: &str, bytes: usize) {
    terminals.drawn(id, bytes);
}

#[tauri::command]
pub fn terminals_busy(terminals: State<Terminals>) -> Vec<String> {
    terminals.busy()
}

#[tauri::command]
pub async fn terminals_close(terminals: State<'_, Terminals>, ids: Vec<String>) -> Result<()> {
    let terminals = terminals.inner().clone();
    blocking(move || {
        terminals.close(&ids);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn copy_text(text: String) -> Result<()> {
    blocking(move || {
        let mut copy = Command::new("/usr/bin/pbcopy").env("LC_CTYPE", "UTF-8").stdin(Stdio::piped()).spawn()?;
        // Dropping the pipe tells pbcopy that the text is complete.
        copy.stdin.take().unwrap().write_all(text.as_bytes())?;
        copy.wait()?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn read_clipboard() -> Result<String> {
    blocking(|| {
        let output = Command::new("/usr/bin/pbpaste").env("LC_CTYPE", "UTF-8").output()?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    })
    .await
}

/// Opens a link of the terminal in the browser. Never anything but a web address.
#[tauri::command]
pub fn open_link(url: &str) -> Result<()> {
    let web = url.starts_with("https://") || url.starts_with("http://");
    if !web || url.contains(char::is_control) {
        return Err(AppError::new("invalid", url));
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| AppError::new("io", e.to_string()))
}

#[tauri::command]
pub fn notify(pane: String, title: String, body: String) {
    crate::notifications::show(pane, title, body);
}

/// Number on the icon of the Dock. Zero removes it.
#[tauri::command]
pub fn set_badge(window: tauri::Window, count: i64) {
    let _ = window.set_badge_count((count > 0).then_some(count));
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn history_search(history: State<History>, query: Query) -> Vec<Entry> {
    history.search(&query)
}

#[tauri::command]
pub fn history_remove(history: State<History>, command: &str) -> Result<()> {
    history.remove(command)
}

#[tauri::command]
pub fn history_clear(history: State<History>) -> Result<()> {
    history.clear()
}

/// Reads the history of zsh of the person. Returns how many commands were new.
#[tauri::command]
pub async fn history_import(app: AppHandle) -> Result<usize> {
    blocking(move || {
        let file = std::env::var_os("HISTFILE").map_or_else(|| home().join(".zsh_history"), PathBuf::from);
        app.state::<History>().import(&std::fs::read(file)?)
    })
    .await
}

#[tauri::command]
pub async fn servers() -> Result<Vec<Server>> {
    blocking(|| Ok(servers::list(&home()))).await
}

/// Adds a server to the person's configuration, or changes the one called `before`.
#[tauri::command]
pub async fn server_save(before: Option<String>, server: Server) -> Result<()> {
    blocking(move || servers::save(&home(), before.as_deref(), server)).await
}

#[tauri::command]
pub async fn server_remove(name: String) -> Result<()> {
    blocking(move || servers::remove(&home(), &name)).await
}

/// Folder or file of this Mac, or of the server where a pane has a session.
#[derive(Deserialize)]
pub struct Spot {
    pane: Option<String>,
    /// Which server the interface shows, as `Host::key` writes it.
    server: Option<String>,
    folder: String,
}

async fn place(app: &AppHandle, spot: &Spot) -> Result<Place> {
    let pane = spot.pane.as_deref();
    let sockets = pane.and_then(|pane| app.state::<Terminals>().sockets(pane));
    app.state::<Files>().place(pane, spot.server.as_deref().unwrap_or_default(), sockets).await
}

/// The folder of `at` does not matter.
#[tauri::command]
pub async fn files_home(app: AppHandle, at: Spot) -> Result<String> {
    place(&app, &at).await?.home().await
}

#[tauri::command]
pub async fn files_list(app: AppHandle, at: Spot) -> Result<Listing> {
    place(&app, &at).await?.list(&at.folder).await
}

#[tauri::command]
pub async fn files_existing(app: AppHandle, at: Spot, names: Vec<String>) -> Result<Vec<String>> {
    place(&app, &at).await?.existing(&at.folder, &names).await
}

#[tauri::command]
pub async fn files_make(app: AppHandle, at: Spot, name: String, is_folder: bool) -> Result<()> {
    place(&app, &at).await?.make(&at.folder, &name, is_folder).await
}

#[tauri::command]
pub async fn files_rename(app: AppHandle, at: Spot, from: String, to: String) -> Result<()> {
    place(&app, &at).await?.rename_in(&at.folder, &from, &to).await
}

#[tauri::command]
pub async fn files_delete(app: AppHandle, at: Spot, names: Vec<String>) -> Result<()> {
    place(&app, &at).await?.delete(&at.folder, &names).await
}

#[tauri::command]
pub async fn files_preview(app: AppHandle, at: Spot, name: String) -> Result<Preview> {
    place(&app, &at).await?.preview(&join(&at.folder, &name)).await
}

/// Copies or moves inside a place or between two.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn files_transfer(
    app: AppHandle,
    id: String,
    from: Spot,
    names: Vec<String>,
    to: Spot,
    cut: bool,
    replace: bool,
    progress: Channel<Progress>,
) -> Result<Outcome> {
    let job = Job {
        from: place(&app, &from).await?,
        from_folder: from.folder,
        names,
        to: place(&app, &to).await?,
        to_folder: to.folder,
        cut,
        replace,
    };
    let tell = move |now| {
        let _ = progress.send(now);
    };
    app.state::<Files>().run(&id, job, &tell).await
}

#[tauri::command]
pub fn files_stop(files: State<Files>, id: &str) {
    files.stop(id);
}

/// Opens a file of this Mac with its app.
#[tauri::command]
pub fn files_open(path: &str) -> Result<()> {
    if !Path::new(path).is_absolute() {
        return Err(AppError::new("invalid", path));
    }
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(|e| AppError::new("io", e.to_string()))
}

#[tauri::command]
pub fn files_reveal(path: &str) -> Result<()> {
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(|e| AppError::new("io", e.to_string()))
}

/// Whole path of something written in the terminal, when it exists.
#[tauri::command]
pub async fn find_path(cwd: PathBuf, text: String) -> Result<Option<PathBuf>> {
    blocking(move || {
        let path = match text.strip_prefix("~/") {
            Some(rest) => home().join(rest),
            None => cwd.join(&text),
        };
        Ok(path.exists().then_some(path))
    })
    .await
}

/// Asks where to save the backup. False when the person cancels.
#[tauri::command]
pub async fn export_backup(app: AppHandle, value: Value, name: String) -> Result<bool> {
    blocking(move || {
        let Some(file) = app.dialog().file().set_file_name(name).add_filter("JSON", &["json"]).blocking_save_file() else {
            return Ok(false);
        };
        let file = file.into_path().map_err(|e| AppError::new("io", e.to_string()))?;
        store::write(&file, &serde_json::to_vec_pretty(&value).map_err(|e| AppError::new("invalid", e.to_string()))?)?;
        Ok(true)
    })
    .await
}

/// Asks for a backup file and reads it. The interface checks what it has.
#[tauri::command]
pub async fn import_backup(app: AppHandle) -> Result<Option<Value>> {
    blocking(move || {
        let Some(file) = app.dialog().file().add_filter("JSON", &["json"]).blocking_pick_file() else { return Ok(None) };
        let file = file.into_path().map_err(|e| AppError::new("io", e.to_string()))?;
        if std::fs::metadata(&file)?.len() > 20 * 1024 * 1024 {
            return Err(AppError::new("invalid", "size"));
        }
        serde_json::from_slice(&std::fs::read(file)?).map(Some).map_err(|e| AppError::new("invalid", e.to_string()))
    })
    .await
}
