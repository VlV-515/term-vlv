//! Thin commands: take the call, use a module, return.

use crate::error::Result;
use crate::store::Store;
use serde_json::Value;
use tauri::State;

#[tauri::command]
pub fn load_settings(store: State<Store>) -> Result<Option<Value>> {
    store.load()
}

#[tauri::command]
pub fn save_settings(store: State<Store>, settings: Value) -> Result<()> {
    store.save(&settings)
}
