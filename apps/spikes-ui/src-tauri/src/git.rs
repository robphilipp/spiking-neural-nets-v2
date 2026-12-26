//! Version control for topics: the page's way to the fixed set of operations in `spikes-git`, for the folders the user
//! has opened (those the file system plugin lets the page use).

use std::path::PathBuf;

use spikes_git::{
    Branch, Change, Check, Conflict, Filter, Git, Identity, Log, Merged, Plan, Resolution, Status, Versions,
};
use tauri::{AppHandle, Runtime};
use tauri_plugin_fs::FsExt;

fn opened<R: Runtime>(app: &AppHandle<R>, folder: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(folder);
    let allowed = app.try_fs_scope().is_some_and(|scope| scope.is_allowed(&path));
    if allowed {
        Ok(path)
    } else {
        Err(format!("{folder} hasn't been opened in the app: choose it again"))
    }
}

// (`async`: git runs away from the window's thread.)

#[tauri::command(async)]
pub fn git_check() -> Check {
    Git::check()
}

#[tauri::command(async)]
pub fn git_plan<R: Runtime>(app: AppHandle<R>, topic: &str, location: &str) -> Result<Plan, String> {
    Git::find()?.plan(&opened(&app, topic)?, &opened(&app, location)?)
}

#[tauri::command(async)]
pub fn git_set_up<R: Runtime>(app: AppHandle<R>, topic: &str, location: &str) -> Result<String, String> {
    Git::find()?.set_up(&opened(&app, topic)?, &opened(&app, location)?)
}

#[tauri::command(async)]
pub fn git_status<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<Status, String> {
    Git::find()?.status(&opened(&app, topic)?)
}

#[tauri::command(async)]
pub fn git_versions<R: Runtime>(app: AppHandle<R>, topic: &str, path: &str) -> Result<Versions, String> {
    Git::find()?.versions(&opened(&app, topic)?, path)
}

#[tauri::command(async)]
pub fn git_commit<R: Runtime>(
    app: AppHandle<R>,
    topic: &str,
    paths: Vec<String>,
    message: &str,
) -> Result<String, String> {
    Git::find()?.commit(&opened(&app, topic)?, &paths, message)
}

#[tauri::command(async)]
pub fn git_set_identity<R: Runtime>(app: AppHandle<R>, topic: &str, name: String, email: String) -> Result<(), String> {
    Git::find()?.set_identity(&opened(&app, topic)?, &Identity { name, email })
}

#[tauri::command(async)]
pub fn git_branches<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<Vec<Branch>, String> {
    Git::find()?.branches(&opened(&app, topic)?)
}

#[tauri::command(async)]
pub fn git_log<R: Runtime>(
    app: AppHandle<R>,
    topic: &str,
    branch: Option<&str>,
    path: Option<&str>,
    skip: usize,
    limit: usize,
) -> Result<Log, String> {
    Git::find()?.log(&opened(&app, topic)?, Filter { branch, path }, skip, limit)
}

#[tauri::command(async)]
pub fn git_commit_changes<R: Runtime>(app: AppHandle<R>, topic: &str, id: &str) -> Result<Vec<Change>, String> {
    Git::find()?.commit_changes(&opened(&app, topic)?, id)
}

#[tauri::command(async)]
pub fn git_commit_versions<R: Runtime>(
    app: AppHandle<R>,
    topic: &str,
    id: &str,
    path: &str,
) -> Result<Versions, String> {
    Git::find()?.commit_versions(&opened(&app, topic)?, id, path)
}

#[tauri::command(async)]
pub fn git_discard<R: Runtime>(app: AppHandle<R>, topic: &str, paths: Vec<String>) -> Result<(), String> {
    Git::find()?.discard(&opened(&app, topic)?, &paths)
}

#[tauri::command(async)]
pub fn git_restore<R: Runtime>(
    app: AppHandle<R>,
    topic: &str,
    path: &str,
    id: &str,
    before: bool,
    overwrite: bool,
) -> Result<(), String> {
    Git::find()?.restore(&opened(&app, topic)?, path, id, before, overwrite)
}

#[tauri::command(async)]
pub fn git_revert<R: Runtime>(app: AppHandle<R>, topic: &str, id: &str) -> Result<String, String> {
    Git::find()?.revert(&opened(&app, topic)?, id)
}

#[tauri::command(async)]
pub fn git_create_branch<R: Runtime>(app: AppHandle<R>, topic: &str, name: &str) -> Result<(), String> {
    Git::find()?.create_branch(&opened(&app, topic)?, name)
}

#[tauri::command(async)]
pub fn git_switch<R: Runtime>(app: AppHandle<R>, topic: &str, branch: &str) -> Result<(), String> {
    Git::find()?.switch(&opened(&app, topic)?, branch)
}

#[tauri::command(async)]
pub fn git_delete_branch<R: Runtime>(app: AppHandle<R>, topic: &str, branch: &str, force: bool) -> Result<(), String> {
    Git::find()?.delete_branch(&opened(&app, topic)?, branch, force)
}

#[tauri::command(async)]
pub fn git_merge<R: Runtime>(app: AppHandle<R>, topic: &str, branch: &str) -> Result<Merged, String> {
    Git::find()?.merge(&opened(&app, topic)?, branch)
}

#[tauri::command(async)]
pub fn git_conflict<R: Runtime>(app: AppHandle<R>, topic: &str, path: &str) -> Result<Conflict, String> {
    Git::find()?.conflict(&opened(&app, topic)?, path)
}

#[tauri::command(async)]
pub fn git_resolve<R: Runtime>(app: AppHandle<R>, topic: &str, path: &str, how: Resolution) -> Result<(), String> {
    Git::find()?.resolve(&opened(&app, topic)?, path, &how)
}

#[tauri::command(async)]
pub fn git_finish_merge<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<String, String> {
    Git::find()?.finish_merge(&opened(&app, topic)?)
}

#[tauri::command(async)]
pub fn git_cancel_merge<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<(), String> {
    Git::find()?.cancel_merge(&opened(&app, topic)?)
}
