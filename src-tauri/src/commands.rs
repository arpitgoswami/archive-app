use crate::model::{ArchiveInfo, CreateSpec, Progress, SourceStats, TestReport};
use crate::detect::{extract_archive, inspect_sources, list_archive, test_archive};
use crate::create::create_archive;
use crate::rar::has_winrar;
use crate::util::{reset_cancel, set_cancel, CancelState};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;

#[tauri::command]
pub async fn list_archive_cmd(path: String, password: Option<String>) -> Result<ArchiveInfo, String> {
    let path = PathBuf::from(path);
    list_archive(&path, password.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn extract_archive_cmd(
    path: String,
    dest: String,
    entries: Option<Vec<usize>>,
    password: Option<String>,
    overwrite: bool,
    app: AppHandle,
) -> Result<(), String> {
    let path = PathBuf::from(path);
    let dest = PathBuf::from(dest);
    extract_archive(&path, &dest, entries.as_deref(), password.as_deref(), overwrite, Some(&app))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_archive_cmd(spec: CreateSpec, app: AppHandle) -> Result<String, String> {
    create_archive(&spec, Some(&app)).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn test_archive_cmd(path: String, password: Option<String>) -> Result<TestReport, String> {
    let path = PathBuf::from(path);
    test_archive(&path, password.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_to_zip_cmd(path: String, sources: Vec<String>) -> Result<usize, String> {
    let path = PathBuf::from(path);
    crate::zip::add_to_zip(&path, &sources).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_from_zip_cmd(path: String, names: Vec<String>) -> Result<usize, String> {
    let path = PathBuf::from(path);
    crate::zip::delete_from_zip(&path, &names).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn inspect_sources_cmd(sources: Vec<String>) -> Result<SourceStats, String> {
    inspect_sources(&sources).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn has_winrar_cmd() -> Result<bool, String> {
    Ok(has_winrar())
}

#[tauri::command]
pub async fn cancel_operation_cmd(state: State<'_, CancelState>) -> Result<(), String> {
    let mut cancel = state.0.lock().await;
    *cancel = true;
    set_cancel(true);
    Ok(())
}

#[tauri::command]
pub async fn reset_cancel_cmd(state: State<'_, CancelState>) -> Result<(), String> {
    let mut cancel = state.0.lock().await;
    *cancel = false;
    reset_cancel();
    Ok(())
}