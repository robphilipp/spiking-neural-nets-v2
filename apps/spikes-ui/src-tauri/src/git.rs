//! Version control for topics: the page's way to the fixed set of operations in `spikes-git`, for the folders the user
//! has opened (those the file system plugin lets the page use).

use std::path::PathBuf;

use spikes_git::{
    Branch, Change, Check, Conflict, Filter, Git, Identity, Log, Merged, Plan, Remote, Resolution, Status, Versions,
    check_url, web_page,
};
use tauri::{AppHandle, Runtime};
use tauri_plugin_fs::FsExt;

use crate::tokens;

pub(crate) fn opened<R: Runtime>(app: &AppHandle<R>, folder: &str) -> Result<PathBuf, String> {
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

// ----- the remote -----

/// A token as typed: none when it's left empty.
fn typed(token: Option<&str>) -> Option<&str> {
    token.map(str::trim).filter(|t| !t.is_empty())
}

/// The token to use for an address: the one typed, or the one kept for it.
fn token_for(url: &str, token: Option<&str>) -> Result<Option<String>, String> {
    typed(token).map_or_else(|| tokens::get(url), |t| Ok(Some(t.to_string())))
}

fn remote_token(git: &Git, topic: &std::path::Path) -> Result<Option<String>, String> {
    git.remote(topic)?.map_or(Ok(None), |remote| tokens::get(&remote.url))
}

#[tauri::command(async)]
pub fn git_remote<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<Option<Remote>, String> {
    Git::find()?.remote(&opened(&app, topic)?)
}

/// Whether a token is kept for this address.
#[tauri::command(async)]
pub fn git_has_token(url: &str) -> Result<bool, String> {
    Ok(tokens::get(url)?.is_some())
}

#[tauri::command(async)]
pub fn git_remove_token(url: &str) -> Result<(), String> {
    tokens::remove(url)
}

/// Sets the topic's remote, and keeps the token typed for it, if there is one.
#[tauri::command(async)]
pub fn git_set_remote<R: Runtime>(
    app: AppHandle<R>,
    topic: &str,
    url: &str,
    token: Option<&str>,
    whole: bool,
) -> Result<(), String> {
    Git::find()?.set_remote(&opened(&app, topic)?, url, whole)?;
    typed(token).map_or(Ok(()), |t| tokens::set(url, t))
}

#[tauri::command(async)]
pub fn git_try_remote<R: Runtime>(
    app: AppHandle<R>,
    folder: &str,
    url: &str,
    token: Option<&str>,
) -> Result<(), String> {
    check_url(url)?;
    Git::find()?.try_remote(&opened(&app, folder)?, url, token_for(url, token)?.as_deref())
}

#[tauri::command(async)]
pub fn git_fetch<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<(), String> {
    let (git, topic) = (Git::find()?, opened(&app, topic)?);
    git.fetch(&topic, remote_token(&git, &topic)?.as_deref())
}

#[tauri::command(async)]
pub fn git_pull<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<Merged, String> {
    let (git, topic) = (Git::find()?, opened(&app, topic)?);
    git.pull(&topic, remote_token(&git, &topic)?.as_deref())
}

#[tauri::command(async)]
pub fn git_push<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<(), String> {
    let (git, topic) = (Git::find()?, opened(&app, topic)?);
    git.push(&topic, remote_token(&git, &topic)?.as_deref())
}

/// Copies a repository into a new folder, and then keeps the token typed for it.
#[tauri::command(async)]
pub fn git_clone<R: Runtime>(app: AppHandle<R>, url: &str, folder: &str, token: Option<&str>) -> Result<(), String> {
    check_url(url)?;
    Git::find()?.clone_to(url, &opened(&app, folder)?, token_for(url, token)?.as_deref())?;
    typed(token).map_or(Ok(()), |t| tokens::set(url, t))
}

/// Opens the current branch's page on the remote in the browser.
#[tauri::command(async)]
pub fn git_open_remote<R: Runtime>(app: AppHandle<R>, topic: &str) -> Result<(), String> {
    let status = Git::find()?.status(&opened(&app, topic)?)?;
    // (A branch that isn't there yet has no page.)
    let own = |remote: &Remote, branch: &str| {
        status
            .upstream
            .as_ref()
            .is_some_and(|u| u.name == format!("{}/{branch}", remote.name))
    };
    let page = status
        .remote
        .as_ref()
        .and_then(|r| web_page(&r.url, status.branch.as_deref().filter(|b| own(r, b))))
        .ok_or("The remote has no web page")?;
    // (`page` is https, of plain characters only: nothing for a command to trip over.)
    let (program, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("/usr/bin/open", &[])
    } else if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else {
        ("xdg-open", &[])
    };
    let opened = std::process::Command::new(program).args(args).arg(page).status();
    if opened.is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err("The browser couldn't be opened".into())
    }
}
