//! Finding the installed git. An app started from the Finder or a dock gets a bare PATH, so the usual places are looked
//! in too.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

/// The oldest git with every option used here (`init --initial-branch`).
const OLDEST: (u32, u32) = (2, 28);
pub(crate) const OLDEST_TEXT: &str = "2.28";

/// Whether there's a git to use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Check {
    Ready { version: String },
    Old { version: String },
    Missing,
}

#[cfg(windows)]
const NAME: &str = "git.exe";
#[cfg(not(windows))]
const NAME: &str = "git";

const USUAL: [&str; 4] = [
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/usr/bin",
    "C:\\Program Files\\Git\\cmd",
];

pub(crate) fn search_path() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    for usual in USUAL.map(PathBuf::from) {
        if usual.is_absolute() && !dirs.contains(&usual) {
            dirs.push(usual);
        }
    }
    dirs
}

/// The PATH for git itself, so it finds what it runs (hooks, large-file storage, signing).
pub(crate) fn path_for_children() -> OsString {
    std::env::join_paths(search_path()).unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default())
}

/// The first usable git in these folders; failing that, whether there's one that's too old.
pub(crate) fn find(dirs: &[PathBuf]) -> (Check, Option<PathBuf>) {
    let mut found = Check::Missing;
    for program in dirs
        .iter()
        .filter(|d| d.is_absolute())
        .map(|d| d.join(NAME))
        .filter(|p| p.is_file())
    {
        let Some(version) = version(&program) else { continue };
        if numbers(&version) >= OLDEST {
            return (Check::Ready { version }, Some(program));
        }
        found = Check::Old { version };
    }
    (found, None)
}

fn version(program: &Path) -> Option<String> {
    // On a Mac without the command line tools, /usr/bin/git is a stand-in that asks to install them when it's run.
    if cfg!(target_os = "macos") && program == Path::new("/usr/bin/git") {
        let tools = Command::new("/usr/bin/xcode-select")
            .arg("-p")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !tools.is_ok_and(|s| s.success()) {
            return None;
        }
    }
    let out = Command::new(program)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    // "git version 2.50.1 (Apple Git-155)"
    let version = text.strip_prefix("git version ")?.split_whitespace().next()?;
    out.status.success().then(|| version.to_string())
}

fn numbers(version: &str) -> (u32, u32) {
    let mut parts = version.split('.').map(|p| p.parse().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A folder with a `git` that prints this.
    fn fake(says: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("git");
        std::fs::write(&program, format!("#!/bin/sh\necho '{says}'\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }

    #[test]
    fn says_whether_there_is_a_git_to_use() {
        let (none, old, new) = (
            tempfile::tempdir().unwrap(),
            fake("git version 2.9.5"),
            fake("git version 2.50.1 (Apple Git-155)"),
        );
        let at = |dirs: &[&tempfile::TempDir]| find(&dirs.iter().map(|d| d.path().to_path_buf()).collect::<Vec<_>>());
        assert_eq!(at(&[]), (Check::Missing, None));
        assert_eq!(at(&[&none]), (Check::Missing, None));
        assert_eq!(
            at(&[&none, &old]).0,
            Check::Old {
                version: "2.9.5".into()
            }
        );
        // An old one first on the path doesn't hide a newer one.
        assert_eq!(
            at(&[&old, &new]),
            (
                Check::Ready {
                    version: "2.50.1".into()
                },
                Some(new.path().join("git"))
            )
        );
        assert_eq!(at(&[&fake("something else")]).0, Check::Missing);
    }
}
