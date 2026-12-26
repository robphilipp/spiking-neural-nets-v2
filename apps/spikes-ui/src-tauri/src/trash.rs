//! Moving a topic's project to the system's trash.

use std::path::Path;

use tauri::{AppHandle, Runtime};

use crate::git::opened;

/// Only a project folder directly in a topic: whatever the page asks for, nothing else can be thrown away.
fn is_project_of_a_topic(folder: &Path) -> bool {
    let has_network = || {
        folder.read_dir().is_ok_and(|entries| {
            entries
                .flatten()
                .any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("boo")))
        })
    };
    let real = folder.symlink_metadata().is_ok_and(|m| m.is_dir());
    real && folder.parent().is_some_and(|topic| topic.join("topic.toml").is_file())
        && (folder.join("project.toml").is_file() || has_network())
}

#[cfg(target_os = "macos")]
fn trash(folder: &Path) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| format!("It couldn't be moved to the Trash: {}", e.localizedDescription()))
}

#[cfg(not(target_os = "macos"))]
fn trash(_folder: &Path) -> Result<(), String> {
    Err("The app can't use the trash on this system: move the project to another folder instead".into())
}

#[tauri::command(async)]
pub fn trash_project<R: Runtime>(app: AppHandle<R>, folder: &str) -> Result<(), String> {
    let folder = opened(&app, folder)?;
    if is_project_of_a_topic(&folder) {
        trash(&folder)
    } else {
        Err(format!("{} isn't a project of a topic", folder.display()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn only_a_topics_projects_can_go() {
        let base = std::env::temp_dir().join(format!("spikes-trash-{}", std::process::id()));
        for file in [
            "t/topic.toml",
            "t/a/project.toml",
            "t/b/n.boo",
            "t/docs/notes.md",
            "t/a/deep/n.boo",
            "c/project.toml",
        ] {
            let file = base.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        let may = |p: &str| is_project_of_a_topic(&base.join(p));
        assert!(may("t/a") && may("t/b"));
        assert!(
            !may("t") && !may("t/docs") && !may("t/a/deep") && !may("c") && !may("t/gone") && !may("t/a/project.toml")
        );
        fs::remove_dir_all(&base).unwrap();
    }
}
