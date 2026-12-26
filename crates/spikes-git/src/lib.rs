//! Version control for a topic (a folder of projects), using the git that's installed.
//!
//! Callers get a fixed set of operations, never a command line. Every one takes the topic's folder and sees only the
//! files in it, even when the repository holds others: paths are relative to the topic's folder, with `/`.

mod branches;
mod find;
mod history;
mod remote;
mod status;

use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};

use base64::Engine as _;
use serde::{Deserialize, Serialize};

pub use branches::{Branch, Conflict, Merged, Resolution};
pub use find::Check;
pub use history::{Commit, Filter, Log};
pub use remote::{Remote, check_url, web_page};
pub use status::{Change, Kind, Upstream};

/// What went wrong, in words for the user.
pub type Result<T> = std::result::Result<T, String>;

/// Files longer than this aren't shown, only their size.
const TEXT_LIMIT: u64 = 2 << 20;
const IMAGE_LIMIT: u64 = 10 << 20;

/// Where a topic's repository is, or would be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Plan {
    /// The topic is in this repository already.
    Uses { root: String },
    /// There's none: one can be created here.
    Creates { root: String },
    /// The location asked for doesn't contain the topic.
    Outside,
    /// The topic is in this repository's folder, but its .gitignore leaves the topic out.
    Ignored { root: String },
}

/// Who commits are by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub name: String,
    pub email: String,
}

/// A topic's state in its repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The repository's top folder.
    pub root: String,
    /// The branch; none when a commit is checked out instead of one.
    pub branch: Option<String>,
    /// Whether anything has been committed yet.
    pub has_commits: bool,
    /// What's half done ("merge", "rebase", …): nothing can be committed from here meanwhile.
    pub busy: Option<String>,
    /// None: git doesn't know who the user is, and won't commit until it does.
    pub identity: Option<Identity>,
    /// The remote branch that this one goes with, if it has one.
    pub upstream: Option<Upstream>,
    pub remote: Option<Remote>,
    /// The topic's files that differ from the last commit, by path.
    pub changes: Vec<Change>,
}

/// A file's content, as far as it can be shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Content {
    Missing,
    Text { text: String },
    Image { mime: String, base64: String },
    Binary { size: u64 },
    Large { size: u64 },
}

/// A file in the last commit, and as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Versions {
    pub old: Content,
    pub new: Content,
}

/// The installed git.
#[derive(Debug, Clone)]
pub struct Git {
    program: PathBuf,
    env: Vec<(String, String)>,
}

impl Git {
    /// The installed git, or why there's none to use.
    ///
    /// # Errors
    /// When git isn't installed, or is too old.
    pub fn find() -> Result<Self> {
        let (check, program) = find::find(&find::search_path());
        match (check, program) {
            (Check::Ready { .. }, Some(program)) => Ok(Self { program, env: vec![] }),
            (Check::Old { version }, _) => Err(format!(
                "git {version} is too old: {} or later is needed",
                find::OLDEST_TEXT
            )),
            _ => Err("git isn't installed".into()),
        }
    }

    /// Whether there's a git to use.
    #[must_use]
    pub fn check() -> Check {
        find::find(&find::search_path()).0
    }

    /// Sets an environment variable for the commands (tests keep the user's own git configuration out with it).
    #[must_use]
    pub fn with_env(mut self, name: &str, value: &str) -> Self {
        self.env.push((name.into(), value.into()));
        self
    }

    // ----- running it -----

    fn run<S: AsRef<OsStr>>(&self, folder: &Path, args: &[S], input: &[u8]) -> Result<Output> {
        let mut command = Command::new(&self.program);
        command
            .arg("-C")
            .arg(folder)
            // (A repository's own configuration could name a program for this one, which looking at it would run.)
            .args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false", "--no-pager"])
            .args(args)
            .env("PATH", find::path_for_children())
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true")
            .env("GIT_LITERAL_PATHSPECS", "1")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // (Set when the app is started from a git hook, say: they'd point at another repository.)
        for name in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY",
            "GIT_PREFIX",
        ] {
            command.env_remove(name);
        }
        command.envs(self.env.iter().map(|(k, v)| (k, v)));
        let mut child = command.spawn().map_err(|e| format!("git couldn't be started: {e}"))?;
        let mut stdin = child.stdin.take();
        std::thread::scope(|scope| {
            // On a thread of its own, so neither side waits for the other with full pipes.
            scope.spawn(move || {
                if let Some(mut stdin) = stdin.take() {
                    let _ = stdin.write_all(input); // (git may stop before reading it all: its exit code says why)
                }
            });
            child.wait_with_output().map_err(|e| format!("git failed: {e}"))
        })
    }

    /// Runs git, expecting it to succeed; what it printed.
    fn output<S: AsRef<OsStr>>(&self, folder: &Path, args: &[S], input: &[u8]) -> Result<Vec<u8>> {
        let out = self.run(folder, args, input)?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(complaint(&out))
        }
    }

    fn line<S: AsRef<OsStr>>(&self, folder: &Path, args: &[S]) -> Result<String> {
        let text = String::from_utf8_lossy(&self.output(folder, args, b"")?).into_owned();
        Ok(text.strip_suffix('\n').unwrap_or(&text).to_string())
    }

    // ----- the repository -----

    /// The repository a folder is in, by its top folder. (A folder that isn't there yet: the one it would be in.)
    ///
    /// # Errors
    /// When git can't tell (e.g. the repository belongs to another user).
    pub fn locate(&self, folder: &Path) -> Result<Option<PathBuf>> {
        let (there, _) = existing(folder)?;
        let out = self.run(&there, &["rev-parse", "--show-toplevel"], b"")?;
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            return Ok(Some(PathBuf::from(text.strip_suffix('\n').unwrap_or(&text))));
        }
        let why = complaint(&out);
        if why.contains("not a git repository") {
            Ok(None)
        } else {
            Err(why)
        }
    }

    /// What using git for `topic` would do, with the repository at `location` (the topic's folder, or one it's in).
    ///
    /// # Errors
    /// When git can't tell.
    pub fn plan(&self, topic: &Path, location: &Path) -> Result<Plan> {
        let (there, rest) = existing(topic)?;
        let full = there.join(rest);
        if let Some(root) = self.locate(topic)? {
            let text = display(&root);
            let ignored = full != root && self.ignores(&root, &full)?;
            return Ok(if ignored {
                Plan::Ignored { root: text }
            } else {
                Plan::Uses { root: text }
            });
        }
        let (there, rest) = existing(location)?;
        let at = there.join(rest);
        Ok(if full.starts_with(&at) {
            Plan::Creates { root: display(&at) }
        } else {
            Plan::Outside
        })
    }

    /// Whether the repository's .gitignore leaves a folder out.
    fn ignores(&self, root: &Path, folder: &Path) -> Result<bool> {
        // (The command refuses the setting for literal paths; a full path is taken literally anyway.)
        let git = self.clone().with_env("GIT_LITERAL_PATHSPECS", "0");
        let args = [OsStr::new("check-ignore"), OsStr::new("--quiet"), folder.as_os_str()];
        let out = git.run(root, &args, b"")?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(complaint(&out)),
        }
    }

    /// Puts a topic under version control as `plan` says, creating the repository if there's none; its top folder.
    ///
    /// # Errors
    /// When the location doesn't suit, or git can't create it.
    pub fn set_up(&self, topic: &Path, location: &Path) -> Result<String> {
        match self.plan(topic, location)? {
            Plan::Uses { root } => Ok(root),
            Plan::Outside => {
                Err("The topic has to be inside its repository: choose the topic's folder, or one that it's in".into())
            }
            Plan::Ignored { root } => Err(format!(
                "The repository at {root} ignores this folder (see its .gitignore)"
            )),
            Plan::Creates { root } => {
                let at = Path::new(&root);
                self.output(at, &["init", "--quiet", "--initial-branch=main"], b"")?;
                let ignore = at.join(".gitignore");
                if !ignore.exists() {
                    fs::write(&ignore, ".DS_Store\n").map_err(|e| format!("{}: {e}", ignore.display()))?;
                }
                Ok(root)
            }
        }
    }

    // ----- changes -----

    /// The topic's state: its branch, and the files that differ from the last commit.
    ///
    /// # Errors
    /// When the topic isn't in a repository, or git fails.
    pub fn status(&self, topic: &Path) -> Result<Status> {
        let root = self.line(topic, &["rev-parse", "--show-toplevel"])?;
        let prefix = self.prefix(topic)?;
        let args = [
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=all",
            "--no-renames",
            "--",
            ".",
        ];
        let read = status::parse(&self.output(topic, &args, b"")?, &prefix);
        Ok(Status {
            root,
            branch: read.branch,
            has_commits: read.has_commits,
            busy: self.busy(topic)?,
            identity: self.identity(topic)?,
            upstream: read.upstream,
            remote: self.remote(topic)?,
            changes: read.changes,
        })
    }

    /// The topic's folder from the repository's top: "" or "a/b/".
    fn prefix(&self, topic: &Path) -> Result<String> {
        self.line(topic, &["rev-parse", "--show-prefix"])
    }

    fn busy(&self, topic: &Path) -> Result<Option<String>> {
        const MARKS: [(&str, &str); 6] = [
            ("MERGE_HEAD", "merge"),
            ("rebase-merge", "rebase"),
            ("rebase-apply", "rebase"),
            ("CHERRY_PICK_HEAD", "cherry-pick"),
            ("REVERT_HEAD", "revert"),
            ("BISECT_LOG", "bisect"),
        ];
        let args: Vec<&str> = std::iter::once("rev-parse")
            .chain(MARKS.iter().flat_map(|(mark, _)| ["--git-path", mark]))
            .collect();
        let paths = self.line(topic, &args)?;
        Ok(paths
            .lines()
            .zip(MARKS)
            .find(|(path, _)| topic.join(path).exists())
            .map(|(_, (_, what))| what.to_string()))
    }

    fn identity(&self, topic: &Path) -> Result<Option<Identity>> {
        let read = |key: &str| -> Result<Option<String>> {
            let out = self.run(topic, &["config", "--get", key], b"")?;
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            Ok((out.status.success() && !text.is_empty()).then_some(text))
        };
        Ok(read("user.name")?
            .zip(read("user.email")?)
            .map(|(name, email)| Identity { name, email }))
    }

    /// Who commits in the topic's repository (only) are by.
    ///
    /// # Errors
    /// When either is empty, or git fails.
    pub fn set_identity(&self, topic: &Path, identity: &Identity) -> Result<()> {
        let (name, email) = (identity.name.trim(), identity.email.trim());
        if name.is_empty() || email.is_empty() {
            return Err("Commits need a name and an email address".into());
        }
        self.output(topic, &["config", "--local", "user.name", name], b"")?;
        self.output(topic, &["config", "--local", "user.email", email], b"")?;
        Ok(())
    }

    /// Commits these files as they are on disk (new, changed or deleted), and nothing else: what's staged elsewhere in
    /// the repository stays staged. The new commit's short id.
    ///
    /// # Errors
    /// When there's nothing to commit, or git (or one of the repository's hooks) refuses; the files are then as before.
    pub fn commit(&self, topic: &Path, paths: &[String], message: &str) -> Result<String> {
        if message.trim().is_empty() {
            return Err("The commit needs a message".into());
        }
        if paths.is_empty() {
            return Err("Choose the files to commit".into());
        }
        let status = self.status(topic)?;
        if let Some(what) = status.busy {
            return Err(format!(
                "A {what} is under way in the repository: finish or cancel it first"
            ));
        }
        let mut new = Vec::new();
        for path in paths {
            inside(path)?;
            let change = status.changes.iter().find(|c| &c.path == path);
            match change.ok_or_else(|| format!("{path} hasn't changed since the last commit"))? {
                Change {
                    kind: Kind::Repository, ..
                } => {
                    return Err(format!(
                        "{path} is a repository of its own, so it can't be committed here"
                    ));
                }
                Change { untracked: true, .. } => new.push(path.as_str()),
                _ => {}
            }
        }
        if !new.is_empty() {
            // Git commits only files it knows: tell it of the new ones, without their content.
            self.output(
                topic,
                &["add", "--intent-to-add", FROM_INPUT[0], FROM_INPUT[1]],
                &list(&new),
            )?;
        }
        let message = format!("--message={}", message.trim());
        let all: Vec<&str> = paths.iter().map(String::as_str).collect();
        let done = self.output(
            topic,
            &[
                "commit",
                "--quiet",
                "--only",
                "--cleanup=whitespace",
                &message,
                FROM_INPUT[0],
                FROM_INPUT[1],
            ],
            &list(&all),
        );
        if let Err(why) = done {
            if !new.is_empty() {
                let _ = self.output(topic, &["reset", "--quiet", FROM_INPUT[0], FROM_INPUT[1]], &list(&new));
            }
            return Err(why);
        }
        self.line(topic, &["rev-parse", "--short", "HEAD"])
    }

    /// A file in a commit.
    fn committed(&self, topic: &Path, revision: &str, path: &str) -> Result<Content> {
        // "<mode> <type> <id>\t<path>"
        let entry = self.output(topic, &["ls-tree", "-z", revision, "--", path], b"")?;
        let entry = String::from_utf8_lossy(&entry).into_owned();
        let mut fields = entry.split(['\t', ' ']);
        let (Some(mode), Some("blob"), Some(id)) = (fields.next(), fields.next(), fields.next()) else {
            return Ok(Content::Missing);
        };
        self.blob(topic, id, path, mode == "120000")
    }

    /// A stored content, as the file `path` would have it.
    fn blob(&self, topic: &Path, id: &str, path: &str, link: bool) -> Result<Content> {
        let size: u64 = self
            .line(topic, &["cat-file", "-s", id])?
            .parse()
            .map_err(|_| "git gave no size".to_string())?;
        if size > limit(path) {
            return Ok(Content::Large { size });
        }
        let bytes = if link {
            self.output(topic, &["cat-file", "blob", id], b"")?
        } else {
            // As a checkout would write it (line endings, large-file storage), to compare with the file on disk.
            let at = format!("--path={}{path}", self.prefix(topic)?);
            self.output(topic, &["cat-file", "--filters", &at, id], b"")?
        };
        Ok(content(path, bytes))
    }
}

/// Options that take the paths from git's input, as `list` gives them (a command line has a length limit).
const FROM_INPUT: [&str; 2] = ["--pathspec-from-file=-", "--pathspec-file-nul"];

fn list(paths: &[&str]) -> Vec<u8> {
    paths.join("\0").into_bytes()
}

/// The nearest folder that's there, resolved, and the rest of the path.
fn existing(folder: &Path) -> Result<(PathBuf, PathBuf)> {
    if !folder.is_absolute() || folder.components().any(|c| c == Component::ParentDir) {
        return Err(format!("{} isn't a full path", folder.display()));
    }
    let there = folder
        .ancestors()
        .find(|a| a.is_dir())
        .ok_or_else(|| format!("{} isn't there", folder.display()))?;
    let rest = folder.strip_prefix(there).map_err(|e| e.to_string())?.to_path_buf();
    Ok((
        there.canonicalize().map_err(|e| format!("{}: {e}", there.display()))?,
        rest,
    ))
}

fn display(path: &Path) -> String {
    // (Joining an empty rest leaves a trailing separator.)
    path.components().collect::<PathBuf>().to_string_lossy().into_owned()
}

/// Checks that a path is one inside the topic's folder.
fn inside(path: &str) -> Result<()> {
    let ok = !path.is_empty()
        && !path.contains('\0')
        && Path::new(path).components().all(|c| matches!(c, Component::Normal(_)));
    if ok {
        Ok(())
    } else {
        Err(format!("{path} isn't a file in the topic's folder"))
    }
}

/// What git said went wrong.
fn complaint(out: &Output) -> String {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    let (err, said) = (text(&out.stderr), text(&out.stdout));
    let why = if err.is_empty() { said } else { err };
    let why = why
        .strip_prefix("fatal: ")
        .or(why.strip_prefix("error: "))
        .unwrap_or(&why);
    if why.is_empty() {
        format!("git failed ({})", out.status)
    } else {
        why.to_string()
    }
}

fn mime(path: &str) -> Option<&'static str> {
    // (An SVG is text, and compares as such.)
    match Path::new(path).extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

fn limit(path: &str) -> u64 {
    if mime(path).is_some() { IMAGE_LIMIT } else { TEXT_LIMIT }
}

fn content(path: &str, bytes: Vec<u8>) -> Content {
    if let Some(mime) = mime(path) {
        return Content::Image {
            mime: mime.into(),
            base64: base64::engine::general_purpose::STANDARD.encode(bytes),
        };
    }
    let size = bytes.len() as u64;
    match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => Content::Text { text },
        _ => Content::Binary { size },
    }
}

fn on_disk(topic: &Path, path: &str) -> Result<Content> {
    let full = topic.join(path);
    let failed = |e: std::io::Error| format!("{path}: {e}");
    let meta = match fs::symlink_metadata(&full) {
        Ok(meta) => meta,
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(Content::Missing);
        }
        Err(e) => return Err(failed(e)),
    };
    in_topic(topic, path)?;
    if meta.is_symlink() {
        return Ok(Content::Text {
            text: fs::read_link(&full).map_err(failed)?.to_string_lossy().into_owned(),
        });
    }
    if !meta.is_file() {
        return Ok(Content::Missing);
    }
    if meta.len() > limit(path) {
        return Ok(Content::Large { size: meta.len() });
    }
    Ok(content(path, fs::read(&full).map_err(failed)?))
}

/// Checks that the folder a file is in is really the topic's (one on the way could be a link to somewhere else).
fn in_topic(topic: &Path, path: &str) -> Result<()> {
    let real = |folder: &Path| folder.canonicalize().map_err(|e| format!("{path}: {e}"));
    let full = topic.join(path);
    if real(full.parent().unwrap_or(topic))?.starts_with(real(topic)?) {
        Ok(())
    } else {
        Err(format!("{path} isn't a file in the topic's folder"))
    }
}
