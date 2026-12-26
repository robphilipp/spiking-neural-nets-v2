//! What was committed, and undoing: discarding changes, bringing an old version back, and reverting a commit. Nothing
//! here rewrites history.

use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::{Change, FROM_INPUT, Git, Kind, Result, Versions, complaint, in_topic, inside, list, on_disk};

/// A commit that changed the topic's files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub id: String,
    /// The id's first characters, enough to tell it apart.
    pub short: String,
    pub author: String,
    /// Seconds since 1970.
    pub time: i64,
    /// Whether it brought two branches together.
    pub merge: bool,
    pub message: String,
}

/// Part of a history, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Log {
    pub commits: Vec<Commit>,
    /// Whether there are older ones.
    pub more: bool,
}

/// Which commits to list.
#[derive(Debug, Clone, Copy, Default)]
pub struct Filter<'a> {
    /// A branch's history (none: what's checked out).
    pub branch: Option<&'a str>,
    /// Only commits that changed this file, or folder.
    pub path: Option<&'a str>,
}

impl Git {
    fn resolves(&self, topic: &Path, revision: &str) -> Result<bool> {
        let commit = format!("{revision}^{{commit}}");
        let args = ["rev-parse", "--quiet", "--verify", &commit];
        Ok(self.run(topic, &args, b"")?.status.success())
    }

    /// The local branches, by name.
    ///
    /// # Errors
    /// When the topic isn't in a repository.
    pub fn branches(&self, topic: &Path) -> Result<Vec<String>> {
        let out = self.line(topic, &["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"])?;
        Ok(out.lines().map(str::to_string).collect())
    }

    /// The commits that changed the topic's files, newest first: `limit` of them, after the first `skip`.
    ///
    /// # Errors
    /// When the branch isn't there, or the path isn't in the topic.
    pub fn log(&self, topic: &Path, filter: Filter<'_>, skip: usize, limit: usize) -> Result<Log> {
        let path = filter.path.unwrap_or(".");
        if filter.path.is_some() {
            inside(path)?;
        }
        let revision = filter.branch.map_or("HEAD".to_string(), |b| format!("refs/heads/{b}"));
        if !self.resolves(topic, &revision)? {
            return match filter.branch {
                Some(branch) => Err(format!("There's no branch {branch}")),
                None => Ok(Log {
                    commits: vec![],
                    more: false,
                }), // nothing committed yet
            };
        }
        let (skip, count) = (format!("--skip={skip}"), format!("--max-count={}", limit + 1));
        let format = "--format=%H%x1f%h%x1f%an%x1f%at%x1f%P%x1f%B";
        let args = [
            "log",
            "-z",
            "--no-show-signature",
            format,
            &skip,
            &count,
            &revision,
            "--",
            path,
        ];
        let out = self.output(topic, &args, b"")?;
        let mut commits: Vec<Commit> = String::from_utf8_lossy(&out).split('\0').filter_map(commit).collect();
        let more = commits.len() > limit;
        commits.truncate(limit);
        Ok(Log { commits, more })
    }

    /// The topic's files that a commit changed (a merge: compared with the branch it was made on).
    ///
    /// # Errors
    /// When there's no such commit.
    pub fn commit_changes(&self, topic: &Path, id: &str) -> Result<Vec<Change>> {
        self.diff_tree(topic, id, &["--relative"], ".")
    }

    fn diff_tree(&self, folder: &Path, id: &str, options: &[&str], path: &str) -> Result<Vec<Change>> {
        let parent = self.parent(folder, id)?;
        let mut args = vec![
            "diff-tree",
            "-r",
            "-z",
            "--name-status",
            "--no-renames",
            "--no-commit-id",
            "--root",
        ];
        args.extend(options);
        args.extend(parent.as_deref());
        args.extend([id, "--", path]);
        let out = self.output(folder, &args, b"")?;
        let text = String::from_utf8_lossy(&out).into_owned();
        let mut fields = text.split_terminator('\0');
        let mut changes = Vec::new();
        while let (Some(letter), Some(path)) = (fields.next(), fields.next()) {
            let kind = match letter {
                "A" => Kind::Added,
                "D" => Kind::Deleted,
                _ => Kind::Modified,
            };
            changes.push(Change {
                path: path.to_string(),
                kind,
                untracked: false,
            });
        }
        Ok(changes)
    }

    /// The version before a commit; none for the first.
    fn parent(&self, folder: &Path, id: &str) -> Result<Option<String>> {
        commit_id(id)?;
        if !self.resolves(folder, id)? {
            return Err(format!("There's no commit {id}"));
        }
        let parent = format!("{id}^1");
        Ok(self.resolves(folder, &parent)?.then_some(parent))
    }

    /// A file before a commit, and after it.
    ///
    /// # Errors
    /// When there's no such commit, or the path leaves the topic's folder.
    pub fn commit_versions(&self, topic: &Path, id: &str, path: &str) -> Result<Versions> {
        inside(path)?;
        let old = match self.parent(topic, id)? {
            Some(parent) => self.committed(topic, &parent, path)?,
            None => crate::Content::Missing,
        };
        Ok(Versions {
            old,
            new: self.committed(topic, id, path)?,
        })
    }

    // ----- undoing -----

    fn not_busy(&self, topic: &Path) -> Result<()> {
        match self.busy(topic)? {
            Some(what) => Err(format!(
                "A {what} is under way in the repository: finish or cancel it first"
            )),
            None => Ok(()),
        }
    }

    /// Puts these files back as they were in the last commit. New ones are deleted. The changes are gone for good.
    ///
    /// # Errors
    /// When a file hasn't changed, or can't be put back.
    pub fn discard(&self, topic: &Path, paths: &[String]) -> Result<()> {
        self.not_busy(topic)?;
        let changes = self.status(topic)?.changes;
        let (mut new, mut known) = (Vec::new(), Vec::new());
        for path in paths {
            inside(path)?;
            match changes.iter().find(|c| &c.path == path).map(|c| c.kind) {
                Some(Kind::Added) => new.push(path.as_str()),
                Some(Kind::Modified | Kind::Deleted) => known.push(path.as_str()),
                Some(_) => return Err(format!("{path} can't be put back from here")),
                None => return Err(format!("{path} hasn't changed since the last commit")),
            }
        }
        if !known.is_empty() {
            let args = [
                "restore",
                "--source=HEAD",
                "--staged",
                "--worktree",
                FROM_INPUT[0],
                FROM_INPUT[1],
            ];
            self.output(topic, &args, &list(&known))?;
        }
        if !new.is_empty() {
            // (Those staged by hand are taken out of there too.)
            let args = [
                "rm",
                "--cached",
                "--quiet",
                "--force",
                "--ignore-unmatch",
                FROM_INPUT[0],
                FROM_INPUT[1],
            ];
            self.output(topic, &args, &list(&new))?;
        }
        for path in new {
            in_topic(topic, path)?;
            let full = topic.join(path);
            fs::remove_file(&full).map_err(|e| format!("{path}: {e}"))?;
            // Folders left empty go too, as git does for files it knows.
            for folder in full.ancestors().skip(1).take_while(|f| *f != topic) {
                if fs::remove_dir(folder).is_err() {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Brings a file, or every file of a folder, back as it was after commit `id` (or just `before` it), as a change
    /// that isn't committed. In a folder, files that weren't there then go, if they're committed.
    ///
    /// # Errors
    /// When it wasn't there then, or has uncommitted changes (unless `overwrite`).
    pub fn restore(&self, topic: &Path, path: &str, id: &str, before: bool, overwrite: bool) -> Result<()> {
        inside(path)?;
        self.not_busy(topic)?;
        let parent = self.parent(topic, id)?;
        let gone = || format!("{path} wasn't there in that version");
        let source = if before {
            parent.ok_or_else(gone)?
        } else {
            id.to_string()
        };
        if self
            .output(topic, &["ls-tree", "-z", &source, "--", path], b"")?
            .is_empty()
        {
            return Err(gone());
        }
        let under = format!("{path}/");
        let changed = |c: &Change| c.path == path || c.path.starts_with(&under);
        if !overwrite && self.status(topic)?.changes.iter().any(changed) {
            return Err(format!("{path} has changes that aren't committed"));
        }
        let source = format!("--source={source}");
        self.output(topic, &["restore", &source, "--worktree", "--", path], b"")?;
        Ok(())
    }

    /// Makes a new commit that undoes commit `id`; its short id.
    ///
    /// # Errors
    /// When it can't be undone by itself (a merge, one that also changed files outside the topic, or one whose files
    /// changed since in the same places); everything is then as before.
    pub fn revert(&self, topic: &Path, id: &str) -> Result<String> {
        let status = self.status(topic)?;
        self.not_busy(topic)?;
        if status.identity.is_none() {
            return Err("Commits need a name and an email address first".into());
        }
        let own = self.commit_changes(topic, id)?;
        if self.resolves(topic, &format!("{id}^2"))? {
            return Err(
                "This commit merged two branches, which can't be undone in one go: revert the commits it brought in"
                    .into(),
            );
        }
        if self.diff_tree(Path::new(&status.root), id, &[], ".")?.len() != own.len() {
            return Err("This commit also changed files outside the topic, so it can't be reverted from here".into());
        }
        if let Some(c) = own.iter().find(|c| status.changes.iter().any(|now| now.path == c.path)) {
            return Err(format!(
                "{} has changes that aren't committed: commit or discard them first",
                c.path
            ));
        }
        let out = self.run(topic, &["revert", "--no-edit", id], b"")?;
        if out.status.success() {
            return self.line(topic, &["rev-parse", "--short", "HEAD"]);
        }
        let why = complaint(&out);
        let conflict = self.status(topic)?.changes.iter().any(|c| c.kind == Kind::Conflicted);
        if self.busy(topic)?.as_deref() == Some("revert") {
            self.output(topic, &["revert", "--abort"], b"")?;
        }
        Err(if conflict {
            "Later commits changed the same places, so this one can't be undone by itself. Restore the files' versions from before it instead".into()
        } else if why.contains("nothing to commit") || why.contains("nothing added to commit") {
            "What this commit did has been undone already".into()
        } else {
            why
        })
    }

    /// The file now, against its last commit.
    ///
    /// # Errors
    /// When the path leaves the topic's folder, or the file can't be read.
    pub fn versions(&self, topic: &Path, path: &str) -> Result<Versions> {
        inside(path)?;
        let old = if self.resolves(topic, "HEAD")? {
            self.committed(topic, "HEAD", path)?
        } else {
            crate::Content::Missing
        };
        Ok(Versions {
            old,
            new: on_disk(topic, path)?,
        })
    }
}

/// Checks that this is a commit's id, and nothing else git would take.
fn commit_id(id: &str) -> Result<()> {
    let ok = (4..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(format!("{id} isn't a commit's id"))
    }
}

fn commit(record: &str) -> Option<Commit> {
    let mut fields = record.splitn(6, '\x1f').map(str::to_string);
    let (id, short, author) = (fields.next()?, fields.next()?, fields.next()?);
    let (time, parents) = (fields.next()?.parse().ok()?, fields.next()?);
    let message = fields.next()?.trim_end().to_string();
    Some(Commit {
        id,
        short,
        author,
        time,
        merge: parents.contains(' '),
        message,
    })
}
