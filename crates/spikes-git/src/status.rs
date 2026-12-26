//! Reading `git status --porcelain=v2 --branch -z --no-renames`.

use std::collections::BTreeMap;

use serde::Serialize;

/// How a file differs from the last commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Added,
    Modified,
    Deleted,
    /// Two branches changed it, and nobody has said which version to keep.
    Conflicted,
    /// A folder that's a repository of its own: its files aren't this one's.
    Repository,
}

/// A file that differs from the last commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    /// From the topic's folder.
    pub path: String,
    pub kind: Kind,
    /// Git doesn't know the file yet.
    #[serde(skip)]
    pub untracked: bool,
}

/// A branch's place on the remote, as of the last fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Upstream {
    /// "origin/main"
    pub name: String,
    /// Commits here that aren't there, and the other way round.
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Read {
    pub upstream: Option<Upstream>,
    pub branch: Option<String>,
    pub has_commits: bool,
    pub changes: Vec<Change>,
}

const NONE: &str = "000000";

/// `prefix`: the topic's folder from the repository's top ("" or "a/b/"), which git's paths start with.
pub(crate) fn parse(bytes: &[u8], prefix: &str) -> Read {
    let text = String::from_utf8_lossy(bytes);
    let mut read = Read {
        has_commits: true,
        ..Read::default()
    };
    let mut changes: BTreeMap<String, Change> = BTreeMap::new();
    let mut upstream = None;
    for record in text.split('\0') {
        let (tag, rest) = record.split_once(' ').unwrap_or((record, ""));
        let (path, kind) = match tag {
            "#" => {
                match rest.split_once(' ') {
                    Some(("branch.oid", id)) => read.has_commits = id != "(initial)",
                    Some(("branch.head", name)) => read.branch = (name != "(detached)").then(|| name.to_string()),
                    // (Without counts when it's gone from the remote: then there's none.)
                    Some(("branch.upstream", name)) => upstream = Some(name.to_string()),
                    Some(("branch.ab", counts)) => {
                        let mut counts = counts.split(' ').map(|c| c[1..].parse().unwrap_or(0));
                        read.upstream = upstream.take().map(|name| Upstream {
                            name,
                            ahead: counts.next().unwrap_or(0),
                            behind: counts.next().unwrap_or(0),
                        });
                    }
                    _ => {}
                }
                continue;
            }
            // XY sub mH mI mW hH hI path: the modes in the last commit, staged, and on disk
            "1" => {
                let fields: Vec<&str> = rest.splitn(8, ' ').collect();
                let [_, sub, head, _, disk, _, _, path] = fields[..] else {
                    continue;
                };
                let kind = match (head, disk) {
                    (NONE, NONE) => continue, // staged, then deleted: nothing came of it
                    _ if sub.starts_with('S') => Kind::Repository,
                    (NONE, _) => Kind::Added,
                    (_, NONE) => Kind::Deleted,
                    _ => Kind::Modified,
                };
                (path, kind)
            }
            // XY sub m1 m2 m3 mW h1 h2 h3 path
            "u" => match rest.splitn(10, ' ').nth(9) {
                Some(path) => (path, Kind::Conflicted),
                None => continue,
            },
            "?" if rest.ends_with('/') => (rest.trim_end_matches('/'), Kind::Repository),
            "?" => (rest, Kind::Added),
            _ => continue,
        };
        let Some(path) = path.strip_prefix(prefix) else {
            continue;
        };
        let untracked = tag == "?";
        changes
            .entry(path.to_string())
            // Deleted as far as git was told, yet there: a changed file.
            .and_modify(|c| {
                c.kind = Kind::Modified;
                c.untracked |= untracked;
            })
            .or_insert_with(|| Change {
                path: path.to_string(),
                kind,
                untracked,
            });
    }
    read.changes = changes.into_values().collect();
    read
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_change() {
        let id = "a".repeat(40);
        let one = |xy: &str, sub: &str, head: &str, disk: &str, path: &str| {
            format!("1 {xy} {sub} {head} 100644 {disk} {id} {id} {path}\0")
        };
        let text = [
            format!("# branch.oid {id}\0# branch.head topics\0# branch.upstream origin/topics\0# branch.ab +2 -1\0"),
            one(".M", "N...", "100644", "100644", "t/a b.toml"),
            one(".D", "N...", "100644", NONE, "t/gone.boo"),
            one("A.", "N...", NONE, "100644", "t/staged.boo"),
            one("AD", "N...", NONE, NONE, "t/never.boo"),
            one(".M", "S.M.", "160000", "160000", "t/module"),
            one("D.", "N...", "100644", NONE, "t/back.boo"),
            format!("u UU N... 100644 100644 100644 100644 {id} {id} {id} t/both.boo\0"),
            "? t/back.boo\0? t/new.boo\0? t/nested/\0".into(),
        ]
        .concat();
        let read = parse(text.as_bytes(), "t/");
        assert_eq!((read.branch.as_deref(), read.has_commits), (Some("topics"), true));
        assert_eq!(
            read.upstream,
            Some(Upstream {
                name: "origin/topics".into(),
                ahead: 2,
                behind: 1
            })
        );
        let kinds: Vec<_> = read
            .changes
            .iter()
            .map(|c| (c.path.as_str(), c.kind, c.untracked))
            .collect();
        assert_eq!(
            kinds,
            [
                ("a b.toml", Kind::Modified, false),
                ("back.boo", Kind::Modified, true),
                ("both.boo", Kind::Conflicted, false),
                ("gone.boo", Kind::Deleted, false),
                ("module", Kind::Repository, false),
                ("nested", Kind::Repository, true),
                ("new.boo", Kind::Added, true),
                ("staged.boo", Kind::Added, false),
            ]
        );
        let first = parse(b"# branch.oid (initial)\0# branch.head (detached)\0", "");
        assert_eq!((first.branch, first.has_commits, first.changes.len()), (None, false, 0));
    }
}
