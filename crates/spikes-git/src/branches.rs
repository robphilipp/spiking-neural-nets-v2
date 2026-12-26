//! Branches: making, switching, merging and deleting them, and settling a merge's conflicts. A branch is the whole
//! repository's, so switching and merging change files outside the topic too, if the repository holds any.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Content, FROM_INPUT, Git, Kind, Result, complaint, in_topic, inside, list};

/// A local branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub name: String,
    /// Whether it's the one checked out.
    pub current: bool,
    /// When its last commit was made (seconds since 1970), and that commit's first line.
    pub time: i64,
    pub subject: String,
    /// Its commits that the branch checked out doesn't have.
    pub ahead: usize,
    /// Whether it's only on the remote so far: switching to it makes a branch here that goes with it.
    pub remote: bool,
}

/// How a merge went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Merged {
    /// There was nothing to bring in.
    UpToDate,
    Done {
        id: String,
    },
    /// Both branches changed the same places in these files of the topic: the merge waits for them to be settled.
    Conflicts {
        paths: Vec<String>,
    },
}

/// A file in conflict: as it was before the branches parted, and in each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Conflict {
    pub base: Content,
    /// The branch checked out.
    pub mine: Content,
    /// The one being merged into it.
    pub theirs: Content,
    /// The file on disk: git's attempt, with both versions of each place in conflict between marks.
    pub now: Content,
}

/// How to settle a file in conflict.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Resolution {
    Mine,
    Theirs,
    Text { text: String },
}

fn full(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

impl Git {
    /// The local branches, by name, then the remote's that aren't here.
    ///
    /// # Errors
    /// When the topic isn't in a repository.
    pub fn branches(&self, topic: &Path) -> Result<Vec<Branch>> {
        let head = self.resolves(topic, "HEAD")?;
        let list = |refs: &str, skip: usize| -> Result<Vec<Branch>> {
            let format =
                format!("--format=%(refname:lstrip={skip})%1f%(HEAD)%1f%(committerdate:unix)%1f%(contents:subject)");
            let out = self.line(topic, &["for-each-ref", &format, refs])?;
            let read = |line: &str| -> Result<Branch> {
                let fields: Vec<&str> = line.splitn(4, '\x1f').collect();
                let [name, current, time, subject] = fields[..] else {
                    return Err("git listed a branch oddly".into());
                };
                let current = current == "*";
                let ahead = if current || !head {
                    0
                } else {
                    self.ahead(topic, &format!("{refs}/{name}"))?
                };
                let time = time.parse().unwrap_or(0);
                Ok(Branch {
                    name: name.into(),
                    current,
                    time,
                    subject: subject.into(),
                    ahead,
                    remote: skip > 2,
                })
            };
            out.lines().filter(|l| !l.starts_with("HEAD\x1f")).map(read).collect()
        };
        let mut all = list("refs/heads", 2)?;
        if let Some(remote) = self.remote(topic)? {
            let there = list(&format!("refs/remotes/{}", remote.name), 3)?;
            let new: Vec<Branch> = there
                .into_iter()
                .filter(|b| all.iter().all(|a| a.name != b.name))
                .collect();
            all.extend(new);
        }
        Ok(all)
    }

    /// How many commits a ref has that what's checked out doesn't.
    fn ahead(&self, topic: &Path, reference: &str) -> Result<usize> {
        let count = self.line(topic, &["rev-list", "--count", &format!("HEAD..{reference}")])?;
        count.parse().map_err(|_| "git gave no count".to_string())
    }

    fn known(&self, topic: &Path, branch: &str) -> Result<()> {
        if self.resolves(topic, &full(branch))? {
            Ok(())
        } else {
            Err(format!("There's no branch {branch}"))
        }
    }

    /// Makes a branch from what's checked out, and switches to it. Uncommitted changes stay as they are.
    ///
    /// # Errors
    /// When the name can't be a branch's, or is taken.
    pub fn create_branch(&self, topic: &Path, name: &str) -> Result<()> {
        self.not_busy(topic)?;
        // (`--branch` would take "-" and "@{-1}" for branches used before.)
        let valid = !name.starts_with('-')
            && self
                .run(topic, &["check-ref-format", &full(name)], b"")?
                .status
                .success();
        if !valid || name == "HEAD" {
            return Err(format!(
                "“{name}” can't be a branch's name: use letters, digits, - and /"
            ));
        }
        if self.resolves(topic, &full(name))? {
            return Err(format!("There's a branch {name} already"));
        }
        self.output(topic, &["switch", "--quiet", "--create", name], b"")?;
        Ok(())
    }

    /// Checks out another branch. Uncommitted changes come along, unless the branches differ in those files.
    ///
    /// # Errors
    /// When there's no such branch, the topic isn't in it, or uncommitted changes are in the way: nothing has changed.
    pub fn switch(&self, topic: &Path, branch: &str) -> Result<()> {
        self.not_busy(topic)?;
        let target = match self.remote(topic)? {
            Some(remote) if !self.resolves(topic, &full(branch))? => format!("refs/remotes/{}/{branch}", remote.name),
            _ => full(branch),
        };
        if !self.resolves(topic, &target)? {
            return Err(format!("There's no branch {branch}"));
        }
        // The topic would vanish: its files are in this branch, and not in that one.
        let has = |revision: &str| -> Result<bool> {
            Ok(!self
                .output(topic, &["ls-tree", "-z", revision, "--", "topic.toml"], b"")?
                .is_empty())
        };
        if self.resolves(topic, "HEAD")? && has("HEAD")? && !has(&target)? {
            return Err(format!(
                "The topic isn't in the branch {branch}, so it can't be opened there"
            ));
        }
        if target == full(branch) {
            self.output(topic, &["switch", "--quiet", "--no-guess", branch], b"")?;
        } else {
            self.output(
                topic,
                &["switch", "--quiet", "--track", "--create", branch, &target],
                b"",
            )?;
        }
        Ok(())
    }

    /// Deletes a branch. `force`: also when it has commits no other branch checked out here has.
    ///
    /// # Errors
    /// When it's checked out, or (without `force`) has commits of its own.
    pub fn delete_branch(&self, topic: &Path, branch: &str, force: bool) -> Result<()> {
        self.known(topic, branch)?;
        if !force && self.ahead(topic, &full(branch))? > 0 {
            return Err(format!("{branch} has commits that aren't in the current branch"));
        }
        self.output(topic, &["branch", "--quiet", "-D", "--", branch], b"")?;
        Ok(())
    }

    /// Whether files git knows have uncommitted changes, anywhere in the repository.
    fn changed_anywhere(&self, root: &Path) -> Result<bool> {
        Ok(!self
            .output(root, &["status", "--porcelain", "-z", "--untracked-files=no"], b"")?
            .is_empty())
    }

    /// The files in conflict, from the repository's top folder.
    fn unsettled(&self, root: &Path) -> Result<Vec<String>> {
        let out = self.output(root, &["diff", "--name-only", "--diff-filter=U", "-z"], b"")?;
        Ok(String::from_utf8_lossy(&out)
            .split_terminator('\0')
            .map(str::to_string)
            .collect())
    }

    /// Merges a branch into the one checked out. With conflicts in the topic's files, the merge waits: settle each
    /// (`resolve`), then `finish_merge`, or `cancel_merge`.
    ///
    /// # Errors
    /// When there are uncommitted changes, or it can't be done (conflicts outside the topic): nothing has changed.
    pub fn merge(&self, topic: &Path, branch: &str) -> Result<Merged> {
        self.not_busy(topic)?;
        self.known(topic, branch)?;
        self.merge_from(topic, &full(branch))
    }

    pub(crate) fn merge_from(&self, topic: &Path, reference: &str) -> Result<Merged> {
        let status = self.status(topic)?;
        if status.identity.is_none() {
            return Err("Commits need a name and an email address first".into());
        }
        let root = Path::new(&status.root);
        if self.changed_anywhere(root)? {
            return Err("There are changes that aren't committed: commit or discard them first, so a merge can be canceled safely".into());
        }
        if self.ahead(topic, reference)? == 0 {
            return Ok(Merged::UpToDate);
        }
        let out = self.run(topic, &["merge", "--quiet", "--no-edit", reference], b"")?;
        if out.status.success() {
            return Ok(Merged::Done {
                id: self.line(topic, &["rev-parse", "--short", "HEAD"])?,
            });
        }
        let why = complaint(&out);
        let all = self.unsettled(root)?;
        let own: Vec<String> = self
            .status(topic)?
            .changes
            .into_iter()
            .filter(|c| c.kind == Kind::Conflicted)
            .map(|c| c.path)
            .collect();
        if !own.is_empty() && own.len() == all.len() {
            return Ok(Merged::Conflicts { paths: own });
        }
        if self.busy(topic)?.as_deref() == Some("merge") {
            self.output(topic, &["merge", "--abort"], b"")?;
        }
        if why.contains("unrelated histories") {
            return Err(
                "The two histories have nothing in common. Use an empty repository as the remote, or clone that one"
                    .into(),
            );
        }
        if all.is_empty() {
            return Err(why);
        }
        Err(format!(
            "The branches conflict in files outside the topic, so they can't be merged from here: {}",
            all.join(", ")
        ))
    }

    fn stages(&self, topic: &Path, path: &str) -> Result<[Option<String>; 3]> {
        inside(path)?;
        let out = self.output(topic, &["ls-files", "--unmerged", "-z", "--", path], b"")?;
        let mut stages = [None, None, None];
        for record in String::from_utf8_lossy(&out).split_terminator('\0') {
            // "<mode> <id> <stage>\t<path>"
            let mut fields = record.split(['\t', ' ']).skip(1);
            let (id, stage) = (fields.next(), fields.next().and_then(|s| s.parse::<usize>().ok()));
            if let (Some(id), Some(stage @ 1..=3)) = (id, stage) {
                stages[stage - 1] = Some(id.to_string());
            }
        }
        if stages.iter().all(Option::is_none) {
            return Err(format!("{path} isn't in conflict"));
        }
        Ok(stages)
    }

    /// The versions of a file in conflict.
    ///
    /// # Errors
    /// When it isn't in conflict.
    pub fn conflict(&self, topic: &Path, path: &str) -> Result<Conflict> {
        let stages = self.stages(topic, path)?;
        let read = |id: &Option<String>| {
            id.as_ref()
                .map_or(Ok(Content::Missing), |id| self.blob(topic, id, path, false))
        };
        let [base, mine, theirs] = &stages;
        Ok(Conflict {
            base: read(base)?,
            mine: read(mine)?,
            theirs: read(theirs)?,
            now: crate::on_disk(topic, path)?,
        })
    }

    /// Settles a file in conflict: one branch's version (deleting the file if that branch did), or a text.
    ///
    /// # Errors
    /// When it isn't in conflict, or can't be written.
    pub fn resolve(&self, topic: &Path, path: &str, how: &Resolution) -> Result<()> {
        let [_, mine, theirs] = self.stages(topic, path)?;
        let (side, version) = match how {
            Resolution::Mine => ("--ours", mine),
            Resolution::Theirs => ("--theirs", theirs),
            Resolution::Text { text } => {
                let full = topic.join(path);
                if let Some(folder) = full.parent() {
                    fs::create_dir_all(folder).map_err(|e| format!("{path}: {e}"))?;
                }
                in_topic(topic, path)?;
                if full.is_symlink() {
                    return Err(format!("{path} is a link: choose one of its versions"));
                }
                fs::write(&full, text).map_err(|e| format!("{path}: {e}"))?;
                self.output(topic, &["add", "--", path], b"")?;
                return Ok(());
            }
        };
        if version.is_some() {
            self.output(topic, &["checkout", "--quiet", side, "--", path], b"")?;
            self.output(topic, &["add", "--", path], b"")?;
        } else {
            self.output(
                topic,
                &["rm", "--quiet", "--force", FROM_INPUT[0], FROM_INPUT[1]],
                &list(&[path]),
            )?;
        }
        Ok(())
    }

    fn merging(&self, topic: &Path) -> Result<()> {
        if self.busy(topic)?.as_deref() == Some("merge") {
            Ok(())
        } else {
            Err("There's no merge under way".into())
        }
    }

    /// Commits a merge whose conflicts are settled; its short id.
    ///
    /// # Errors
    /// When there's no merge, or conflicts are left.
    pub fn finish_merge(&self, topic: &Path) -> Result<String> {
        self.merging(topic)?;
        let root = self.line(topic, &["rev-parse", "--show-toplevel"])?;
        let left = self.unsettled(Path::new(&root))?;
        if !left.is_empty() {
            return Err(format!("Still in conflict: {}", left.join(", ")));
        }
        self.output(topic, &["commit", "--quiet", "--no-edit"], b"")?;
        self.line(topic, &["rev-parse", "--short", "HEAD"])
    }

    /// Gives up a merge under way: everything is as before it.
    ///
    /// # Errors
    /// When there's no merge.
    pub fn cancel_merge(&self, topic: &Path) -> Result<()> {
        self.merging(topic)?;
        self.output(topic, &["merge", "--abort"], b"")?;
        Ok(())
    }
}
