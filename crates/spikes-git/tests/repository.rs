//! The operations against real repositories, in temporary folders, away from the user's git configuration.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use spikes_git::{Content, Filter, Git, Identity, Kind, Merged, Plan, Resolution};
use tempfile::TempDir;

fn git() -> Git {
    Git::find()
        .expect("these tests need git")
        .with_env("GIT_CONFIG_GLOBAL", "/dev/null")
        .with_env("GIT_CONFIG_NOSYSTEM", "1")
}

/// Git as a user would run it.
fn cli(folder: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim_end().to_string()
}

fn write(folder: &Path, path: &str, text: impl AsRef<[u8]>) {
    let full = folder.join(path);
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, text).unwrap();
}

/// A temporary folder, and its real path.
fn temp() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();
    (dir, path)
}

fn identify(topic: &Path) {
    git()
        .set_identity(
            topic,
            &Identity {
                name: "Test".into(),
                email: "test@example.com".into(),
            },
        )
        .unwrap();
}

/// A topic with a repository of its own and a first commit.
fn topic() -> (TempDir, PathBuf) {
    let (dir, path) = temp();
    write(&path, "topic.toml", "name = \"Rings\"\n");
    write(&path, "ring/network.boo", "one\ntwo\n");
    git().set_up(&path, &path).unwrap();
    identify(&path);
    commit_all(&path);
    (dir, path)
}

fn commit_all(topic: &Path) {
    let paths: Vec<String> = git()
        .status(topic)
        .unwrap()
        .changes
        .into_iter()
        .map(|c| c.path)
        .collect();
    git().commit(topic, &paths, "All").unwrap();
}

fn changes(topic: &Path) -> Vec<(String, Kind)> {
    git()
        .status(topic)
        .unwrap()
        .changes
        .into_iter()
        .map(|c| (c.path, c.kind))
        .collect()
}

fn strings(paths: &[&str]) -> Vec<String> {
    paths.iter().map(ToString::to_string).collect()
}

#[test]
fn creates_a_repository_or_uses_the_one_that_is_there() {
    let (_dir, base) = temp();
    let topic = base.join("topics/rings"); // not made yet
    let text = |p: &Path| p.to_string_lossy().into_owned();
    assert_eq!(
        git().plan(&topic, &topic).unwrap(),
        Plan::Creates { root: text(&topic) }
    );
    assert_eq!(git().plan(&topic, &base).unwrap(), Plan::Creates { root: text(&base) });
    assert_eq!(git().plan(&topic, &base.join("topics/rin")).unwrap(), Plan::Outside);
    assert!(git().set_up(&topic, &base.join("elsewhere")).is_err());

    fs::create_dir_all(&topic).unwrap();
    assert_eq!(git().set_up(&topic, &topic).unwrap(), text(&topic));
    let status = git().status(&topic).unwrap();
    assert_eq!(
        (status.branch.as_deref(), status.has_commits, status.identity),
        (Some("main"), false, None)
    );
    assert_eq!(changes(&topic), [(".gitignore".into(), Kind::Added)]);

    // Another topic in a folder of that repository: it's used, wherever a new one was asked for, and none is nested.
    let inner = topic.join("more/waves");
    fs::create_dir_all(&inner).unwrap();
    assert_eq!(git().plan(&inner, &inner).unwrap(), Plan::Uses { root: text(&topic) });
    assert_eq!(git().set_up(&inner, &inner).unwrap(), text(&topic));
    assert!(!inner.join(".git").exists());
    // Unless the repository ignores it.
    write(&topic, ".gitignore", "more/\n");
    assert_eq!(
        git().plan(&inner, &inner).unwrap(),
        Plan::Ignored { root: text(&topic) }
    );
    assert!(git().set_up(&inner, &inner).is_err());
}

#[test]
fn an_existing_gitignore_is_kept() {
    let (_dir, path) = temp();
    write(&path, ".gitignore", "mine\n");
    git().set_up(&path, &path).unwrap();
    assert_eq!(fs::read_to_string(path.join(".gitignore")).unwrap(), "mine\n");
}

#[test]
fn commits_the_chosen_files_and_nothing_else() {
    let (_dir, t) = topic();
    write(&t, "ring/network.boo", "one\n2\n");
    write(&t, "odd [name] é/*.toml", "new");
    write(&t, "left.txt", "not chosen");
    write(&t, "staged.txt", "staged by hand");
    cli(&t, &["add", "staged.txt"]);
    fs::remove_file(t.join("topic.toml")).unwrap();
    assert_eq!(
        changes(&t),
        [
            ("left.txt".to_string(), Kind::Added),
            ("odd [name] é/*.toml".into(), Kind::Added),
            ("ring/network.boo".into(), Kind::Modified),
            ("staged.txt".into(), Kind::Added),
            ("topic.toml".into(), Kind::Deleted),
        ]
    );
    let id = git()
        .commit(
            &t,
            &strings(&["ring/network.boo", "odd [name] é/*.toml", "topic.toml"]),
            "Second\n\n# not a comment",
        )
        .unwrap();
    assert_eq!(cli(&t, &["rev-parse", "--short", "HEAD"]), id);
    assert_eq!(
        cli(&t, &["log", "-1", "--format=%an|%B"]),
        "Test|Second\n\n# not a comment"
    );
    assert_eq!(
        changes(&t),
        [
            ("left.txt".to_string(), Kind::Added),
            ("staged.txt".into(), Kind::Added)
        ]
    );
    assert_eq!(cli(&t, &["diff", "--cached", "--name-only"]), "staged.txt"); // still staged

    let refused = |paths: &[&str], message: &str| git().commit(&t, &strings(paths), message).unwrap_err();
    assert!(refused(&["left.txt"], " \n").contains("message"));
    assert!(refused(&[], "m").contains("Choose"));
    assert!(refused(&["ring/network.boo"], "m").contains("hasn't changed"));
    assert!(refused(&["../x"], "m").contains("isn't a file in the topic"));
}

#[test]
fn a_file_unstaged_as_deleted_but_there_commits_as_changed() {
    let (_dir, t) = topic();
    cli(&t, &["rm", "--cached", "-q", "ring/network.boo"]);
    write(&t, "ring/network.boo", "three\n");
    assert_eq!(changes(&t), [("ring/network.boo".to_string(), Kind::Modified)]);
    git().commit(&t, &strings(&["ring/network.boo"]), "Changed").unwrap();
    assert_eq!(cli(&t, &["show", "HEAD:ring/network.boo"]), "three");
    assert!(changes(&t).is_empty());
}

#[test]
fn only_the_topics_files_are_seen_and_committed() {
    let (_dir, base) = temp();
    let t = base.join("topics/rings");
    write(&t, "topic.toml", "a");
    write(&base, "other.txt", "outside");
    git().set_up(&t, &base).unwrap();
    identify(&t);
    assert_eq!(changes(&t), [("topic.toml".to_string(), Kind::Added)]);
    commit_all(&t);
    assert_eq!(cli(&base, &["ls-files"]), "topics/rings/topic.toml");
    write(&t, "topic.toml", "b");
    let v = git().versions(&t, "topic.toml").unwrap();
    assert_eq!(
        (v.old, v.new),
        (Content::Text { text: "a".into() }, Content::Text { text: "b".into() })
    );
}

#[cfg(unix)]
#[test]
fn a_refused_first_commit_leaves_everything_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, t) = temp();
    write(&t, "a.txt", "a");
    git().set_up(&t, &t).unwrap();
    identify(&t);
    let hook = t.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\necho 'the hook says no' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let before = cli(&t, &["status", "--porcelain"]);
    assert!(
        git()
            .commit(&t, &strings(&["a.txt"]), "First")
            .unwrap_err()
            .contains("the hook says no")
    );
    assert_eq!(cli(&t, &["status", "--porcelain"]), before);
    fs::remove_file(&hook).unwrap();
    git().commit(&t, &strings(&["a.txt"]), "First").unwrap();
    assert!(git().status(&t).unwrap().has_commits);
}

#[test]
fn shows_both_versions_as_text_images_or_sizes() {
    let (_dir, t) = topic();
    let versions = |path: &str| git().versions(&t, path).unwrap();
    fs::remove_file(t.join("ring/network.boo")).unwrap();
    assert_eq!(
        versions("ring/network.boo").old,
        Content::Text {
            text: "one\ntwo\n".into()
        }
    );
    assert_eq!(versions("ring/network.boo").new, Content::Missing);
    write(&t, "plot.png", [1, 2, 3]);
    assert_eq!(versions("plot.png").old, Content::Missing);
    assert_eq!(
        versions("plot.png").new,
        Content::Image {
            mime: "image/png".into(),
            base64: "AQID".into()
        }
    );
    write(&t, "data.arrow", [0, 159, 146, 150]);
    assert_eq!(versions("data.arrow").new, Content::Binary { size: 4 });
    let big = vec![b'a'; (2 << 20) + 1];
    write(&t, "big.csv", &big);
    assert_eq!(versions("big.csv").new, Content::Large { size: big.len() as u64 });
    commit_all(&t);
    assert_eq!(versions("big.csv").old, Content::Large { size: big.len() as u64 });
    assert!(git().versions(&t, "../secret").is_err());
    assert!(git().versions(&t, "/etc/hosts").is_err());
}

#[cfg(unix)]
#[test]
fn links_are_not_followed_out_of_the_topic() {
    let (_dir, t) = topic();
    let (_other, secret) = temp();
    write(&secret, "key.txt", "secret");
    std::os::unix::fs::symlink(secret.join("key.txt"), t.join("link.txt")).unwrap();
    std::os::unix::fs::symlink(&secret, t.join("folder")).unwrap();
    let Content::Text { text } = git().versions(&t, "link.txt").unwrap().new else {
        panic!("a link shows where it goes")
    };
    assert!(text.ends_with("key.txt"));
    assert!(git().versions(&t, "folder/key.txt").is_err());
}

#[test]
fn a_repository_inside_the_topic_is_marked_and_a_merge_blocks_committing() {
    let (_dir, t) = topic();
    write(&t, "inner/file.txt", "x");
    cli(&t.join("inner"), &["init", "-q"]);
    assert_eq!(changes(&t), [("inner".to_string(), Kind::Repository)]);
    assert!(
        git()
            .commit(&t, &strings(&["inner"]), "m")
            .unwrap_err()
            .contains("repository of its own")
    );

    cli(&t, &["switch", "-q", "-c", "other"]);
    write(&t, "ring/network.boo", "theirs\n");
    git().commit(&t, &strings(&["ring/network.boo"]), "Theirs").unwrap();
    cli(&t, &["switch", "-q", "main"]);
    write(&t, "ring/network.boo", "mine\n");
    git().commit(&t, &strings(&["ring/network.boo"]), "Mine").unwrap();
    let merge = Command::new("git")
        .arg("-C")
        .arg(&t)
        .args(["merge", "-q", "other"])
        .output()
        .unwrap();
    assert!(!merge.status.success());
    let status = git().status(&t).unwrap();
    assert_eq!(status.busy.as_deref(), Some("merge"));
    assert!(
        status
            .changes
            .iter()
            .any(|c| c.path == "ring/network.boo" && c.kind == Kind::Conflicted)
    );
    assert!(
        git()
            .commit(&t, &strings(&["ring/network.boo"]), "m")
            .unwrap_err()
            .contains("merge is under way")
    );
}

#[test]
fn a_folder_outside_any_repository_says_so() {
    let (_dir, path) = temp();
    assert!(git().status(&path).unwrap_err().contains("not a git repository"));
    assert_eq!(git().locate(&path).unwrap(), None);
}

/// Writes a file, and commits it; the commit's id.
fn save(topic: &Path, path: &str, text: &str, message: &str) -> String {
    write(topic, path, text);
    git().commit(topic, &strings(&[path]), message).unwrap();
    cli(topic, &["rev-parse", "HEAD"])
}

fn read(topic: &Path, path: &str) -> String {
    fs::read_to_string(topic.join(path)).unwrap()
}

#[test]
fn lists_the_history_by_file_project_and_branch() {
    let (_dir, t) = temp();
    git().set_up(&t, &t).unwrap();
    let all = Filter::default();
    let empty = git().log(&t, all, 0, 10).unwrap();
    assert_eq!((empty.commits.len(), empty.more), (0, false));
    identify(&t);
    save(&t, "a/x.txt", "1", "First\n\nWith a body.\n\nAnd more.");
    let second = save(&t, "b/y.txt", "1", "Second");
    save(&t, "a/x.txt", "2", "Third");
    let subjects = |filter, skip, limit| {
        let log = git().log(&t, filter, skip, limit).unwrap();
        (
            log.commits
                .iter()
                .map(|c| c.message.lines().next().unwrap().to_string())
                .collect::<Vec<_>>(),
            log.more,
        )
    };
    assert_eq!(subjects(all, 0, 2), (strings(&["Third", "Second"]), true));
    assert_eq!(subjects(all, 2, 2), (strings(&["First"]), false));
    let under = |path| Filter {
        path: Some(path),
        branch: None,
    };
    assert_eq!(subjects(under("a"), 0, 9).0, ["Third", "First"]);
    assert_eq!(subjects(under("b/y.txt"), 0, 9).0, ["Second"]);
    cli(&t, &["branch", "old", &second]);
    assert_eq!(names(&t), ["main", "old"]);
    assert_eq!(
        subjects(
            Filter {
                path: None,
                branch: Some("old")
            },
            0,
            9
        )
        .0,
        ["Second", "First"]
    );
    assert!(
        git()
            .log(
                &t,
                Filter {
                    path: None,
                    branch: Some("--all")
                },
                0,
                9
            )
            .is_err()
    );
    let first = git().log(&t, all, 2, 1).unwrap().commits.remove(0);
    assert_eq!((first.author.as_str(), first.merge), ("Test", false));
    assert_eq!(first.message, "First\n\nWith a body.\n\nAnd more.");
    assert!(first.id.starts_with(&first.short) && first.time > 1_600_000_000);
}

#[test]
fn shows_what_a_commit_changed_in_the_topic() {
    let (_dir, base) = temp();
    let t = base.join("rings");
    write(&t, "x.txt", "1");
    git().set_up(&t, &base).unwrap();
    identify(&t);
    commit_all(&t);
    let first = cli(&t, &["rev-parse", "HEAD"]);
    write(&t, "x.txt", "2");
    write(&t, "new é.txt", "n");
    write(&base, "outside.txt", "o");
    cli(&base, &["add", "."]);
    cli(&base, &["commit", "-qm", "Both"]);
    let second = cli(&t, &["rev-parse", "HEAD"]);
    let changed = |id: &str| {
        git()
            .commit_changes(&t, id)
            .unwrap()
            .into_iter()
            .map(|c| (c.path, c.kind))
            .collect::<Vec<_>>()
    };
    assert_eq!(changed(&first), [("x.txt".to_string(), Kind::Added)]);
    assert_eq!(
        changed(&second),
        [("new é.txt".to_string(), Kind::Added), ("x.txt".into(), Kind::Modified)]
    );
    let text = |s: &str| Content::Text { text: s.into() };
    let v = git().commit_versions(&t, &second, "x.txt").unwrap();
    assert_eq!((v.old, v.new), (text("1"), text("2")));
    let v = git().commit_versions(&t, &first, "x.txt").unwrap();
    assert_eq!((v.old, v.new), (Content::Missing, text("1")));
    // It isn't only the topic's to undo.
    assert!(git().revert(&t, &second).unwrap_err().contains("outside the topic"));
    for bad in ["HEAD", "--all", "main", "abc", "deadbeef"] {
        assert!(git().commit_changes(&t, bad).is_err(), "{bad}");
    }
}

#[test]
fn discards_only_the_files_named() {
    let (_dir, t) = topic();
    write(&t, "ring/network.boo", "changed");
    write(&t, "new/deep/a.txt", "new");
    write(&t, "staged.txt", "staged");
    cli(&t, &["add", "staged.txt"]);
    write(&t, "kept.txt", "kept");
    fs::remove_file(t.join("topic.toml")).unwrap();
    git()
        .discard(
            &t,
            &strings(&["ring/network.boo", "new/deep/a.txt", "staged.txt", "topic.toml"]),
        )
        .unwrap();
    assert_eq!(changes(&t), [("kept.txt".to_string(), Kind::Added)]);
    assert_eq!(read(&t, "ring/network.boo"), "one\ntwo\n");
    assert!(!t.join("new").exists() && !t.join("staged.txt").exists());
    assert!(git().discard(&t, &strings(&["kept.txt", "ring/network.boo"])).is_err()); // one hasn't changed: neither goes
    assert_eq!(read(&t, "kept.txt"), "kept");
    assert!(git().discard(&t, &strings(&["../x"])).is_err());

    // Before the first commit, too.
    let (_dir, t) = temp();
    write(&t, "a.txt", "a");
    git().set_up(&t, &t).unwrap();
    cli(&t, &["add", "a.txt"]);
    git().discard(&t, &strings(&["a.txt"])).unwrap();
    assert!(!t.join("a.txt").exists());
}

#[test]
fn restores_old_versions_as_uncommitted_changes() {
    let (_dir, t) = topic();
    let first = cli(&t, &["rev-parse", "HEAD"]);
    save(&t, "ring/network.boo", "second", "Second");
    let added = save(&t, "ring/late.txt", "late", "Late");
    fs::remove_file(t.join("topic.toml")).unwrap();
    git().commit(&t, &strings(&["topic.toml"]), "Deleted").unwrap();
    let deleted = cli(&t, &["rev-parse", "HEAD"]);

    git().restore(&t, "ring/network.boo", &first, false, false).unwrap();
    assert_eq!(read(&t, "ring/network.boo"), "one\ntwo\n");
    assert_eq!(changes(&t), [("ring/network.boo".to_string(), Kind::Modified)]);
    assert_eq!(cli(&t, &["rev-parse", "HEAD"]), deleted);
    // Now it has changes: they aren't overwritten without saying so.
    assert!(
        git()
            .restore(&t, "ring/network.boo", &added, false, false)
            .unwrap_err()
            .contains("aren't committed")
    );
    assert!(git().restore(&t, "ring", &added, false, false).is_err());
    git().restore(&t, "ring/network.boo", &added, false, true).unwrap();
    assert!(changes(&t).is_empty());

    // A deleted file: the version before.
    assert!(
        git()
            .restore(&t, "topic.toml", &deleted, false, false)
            .unwrap_err()
            .contains("wasn't there")
    );
    git().restore(&t, "topic.toml", &deleted, true, false).unwrap();
    assert!(read(&t, "topic.toml").contains("Rings"));

    // A whole project: what came later goes, unless it was never committed.
    write(&t, "ring/mine.txt", "mine");
    assert!(git().restore(&t, "ring", &first, false, false).is_err());
    git().restore(&t, "ring", &first, false, true).unwrap();
    assert!(!t.join("ring/late.txt").exists());
    assert_eq!(
        (
            read(&t, "ring/network.boo").as_str(),
            read(&t, "ring/mine.txt").as_str()
        ),
        ("one\ntwo\n", "mine")
    );
}

#[test]
fn reverts_a_commit_with_a_new_one_or_leaves_everything_as_it_was() {
    let (_dir, t) = topic();
    let second = save(&t, "ring/network.boo", "one\n2\n", "Second");
    save(&t, "other.txt", "x", "Third");
    write(&t, "left.txt", "uncommitted");
    let id = git().revert(&t, &second).unwrap();
    assert_eq!(cli(&t, &["rev-parse", "--short", "HEAD"]), id);
    assert!(cli(&t, &["log", "-1", "--format=%s"]).contains("Revert \"Second\""));
    assert_eq!(read(&t, "ring/network.boo"), "one\ntwo\n");
    assert_eq!(changes(&t), [("left.txt".to_string(), Kind::Added)]);

    let unchanged = |id: &str, why: &str| {
        let (head, before) = (cli(&t, &["rev-parse", "HEAD"]), cli(&t, &["status", "--porcelain"]));
        let said = git().revert(&t, id).unwrap_err();
        assert!(said.contains(why), "{said}");
        assert_eq!(
            (cli(&t, &["rev-parse", "HEAD"]), cli(&t, &["status", "--porcelain"])),
            (head, before)
        );
        assert_eq!(git().status(&t).unwrap().busy, None);
    };
    unchanged(&second, "undone already");
    let changed = save(&t, "ring/network.boo", "one\nII\n", "II");
    save(&t, "ring/network.boo", "one\nzwei\n", "Zwei");
    unchanged(&changed, "Later commits changed the same places");
    write(&t, "ring/network.boo", "being edited");
    unchanged(&changed, "aren't committed");
    git().discard(&t, &strings(&["ring/network.boo"])).unwrap();

    cli(&t, &["switch", "-q", "-c", "side"]);
    save(&t, "side.txt", "s", "Side");
    cli(&t, &["switch", "-q", "main"]);
    save(&t, "main.txt", "m", "Main");
    cli(&t, &["merge", "-q", "--no-edit", "side"]);
    unchanged(&cli(&t, &["rev-parse", "HEAD"]), "merged two branches");
}

// ----- branches -----

fn names(topic: &Path) -> Vec<String> {
    git().branches(topic).unwrap().into_iter().map(|b| b.name).collect()
}

fn current(topic: &Path) -> String {
    git().status(topic).unwrap().branch.unwrap()
}

#[test]
fn makes_switches_and_deletes_branches() {
    let (_dir, t) = topic();
    write(&t, "loose.txt", "uncommitted");
    git().create_branch(&t, "try/faster").unwrap();
    assert_eq!(
        (current(&t).as_str(), read(&t, "loose.txt").as_str()),
        ("try/faster", "uncommitted")
    );
    save(&t, "ring/network.boo", "faster", "Faster");
    git().switch(&t, "main").unwrap();
    assert_eq!(read(&t, "ring/network.boo"), "one\ntwo\n");
    let list: Vec<_> = git()
        .branches(&t)
        .unwrap()
        .into_iter()
        .map(|b| (b.name, b.current, b.ahead, b.subject))
        .collect();
    assert_eq!(
        list,
        [
            ("main".into(), true, 0, "All".into()),
            ("try/faster".into(), false, 1, "Faster".to_string())
        ]
    );

    for bad in ["", "-x", "a b", "a..b", "HEAD", "main", "@{-1}", "-"] {
        assert!(git().create_branch(&t, bad).is_err(), "{bad}");
    }
    assert!(git().switch(&t, "nowhere").unwrap_err().contains("no branch"));
    assert!(git().switch(&t, "-").is_err());
    // Uncommitted changes to a file that differs there: they stay, and so does the branch.
    write(&t, "ring/network.boo", "being edited");
    assert!(git().switch(&t, "try/faster").is_err());
    assert_eq!(
        (current(&t).as_str(), read(&t, "ring/network.boo").as_str()),
        ("main", "being edited")
    );

    assert!(git().delete_branch(&t, "main", true).is_err());
    assert!(
        git()
            .delete_branch(&t, "try/faster", false)
            .unwrap_err()
            .contains("commits that aren't in")
    );
    git().delete_branch(&t, "try/faster", true).unwrap();
    assert_eq!(names(&t), ["main"]);
}

#[test]
fn a_branch_without_the_topic_isnt_switched_to() {
    let (_dir, base) = temp();
    write(&base, "a.txt", "a");
    git().set_up(&base, &base).unwrap();
    identify(&base);
    commit_all(&base);
    git().create_branch(&base, "with-topic").unwrap();
    let t = base.join("rings");
    write(&t, "topic.toml", "x");
    commit_all(&t);
    assert!(
        git()
            .switch(&t, "main")
            .unwrap_err()
            .contains("isn't in the branch main")
    );
    assert!(t.join("topic.toml").exists());
}

/// `main` and `other`, with these versions of ring/network.boo (none: deleted there); `main` is checked out.
fn parted(mine: Option<&str>, theirs: Option<&str>) -> (TempDir, PathBuf) {
    let (dir, t) = topic();
    git().create_branch(&t, "other").unwrap();
    let change = |text: Option<&str>, message: &str| {
        match text {
            Some(text) => write(&t, "ring/network.boo", text),
            None => fs::remove_file(t.join("ring/network.boo")).unwrap(),
        }
        git().commit(&t, &strings(&["ring/network.boo"]), message).unwrap();
    };
    change(theirs, "Theirs");
    save(&t, "theirs.txt", "t", "Theirs too");
    git().switch(&t, "main").unwrap();
    change(mine, "Mine");
    (dir, t)
}

#[test]
fn merges_a_branch() {
    let (_dir, t) = topic();
    git().create_branch(&t, "other").unwrap();
    save(&t, "theirs.txt", "t", "Theirs");
    git().switch(&t, "main").unwrap();
    save(&t, "mine.txt", "m", "Mine");
    write(&t, "ring/network.boo", "uncommitted");
    assert!(git().merge(&t, "other").unwrap_err().contains("aren't committed"));
    git().discard(&t, &strings(&["ring/network.boo"])).unwrap();
    let Merged::Done { id } = git().merge(&t, "other").unwrap() else {
        panic!("merges")
    };
    assert_eq!(cli(&t, &["rev-parse", "--short", "HEAD"]), id);
    assert_eq!(
        (read(&t, "mine.txt").as_str(), read(&t, "theirs.txt").as_str()),
        ("m", "t")
    );
    assert_eq!(git().merge(&t, "other").unwrap(), Merged::UpToDate);
    git().delete_branch(&t, "other", false).unwrap();
}

#[test]
fn settles_a_conflict_by_side_or_text_or_cancels() {
    let settle = |mine: Option<&str>, theirs: Option<&str>, how: &Resolution| {
        let (dir, t) = parted(mine, theirs);
        assert_eq!(
            git().merge(&t, "other").unwrap(),
            Merged::Conflicts {
                paths: strings(&["ring/network.boo"])
            }
        );
        assert!(git().finish_merge(&t).unwrap_err().contains("ring/network.boo"));
        assert!(git().switch(&t, "other").unwrap_err().contains("under way"));
        git().resolve(&t, "ring/network.boo", how).unwrap();
        assert!(git().conflict(&t, "ring/network.boo").is_err());
        git().finish_merge(&t).unwrap();
        assert_eq!(cli(&t, &["rev-list", "--parents", "-1", "HEAD"]).split(' ').count(), 3);
        let status = git().status(&t).unwrap();
        assert_eq!((status.busy, status.changes.len()), (None, 0));
        let text = fs::read_to_string(t.join("ring/network.boo")).ok();
        drop(dir);
        text
    };
    let edited = Resolution::Text { text: "both\n".into() };
    assert_eq!(
        settle(Some("mine\n"), Some("theirs\n"), &Resolution::Mine).as_deref(),
        Some("mine\n")
    );
    assert_eq!(
        settle(Some("mine\n"), Some("theirs\n"), &Resolution::Theirs).as_deref(),
        Some("theirs\n")
    );
    assert_eq!(
        settle(Some("mine\n"), Some("theirs\n"), &edited).as_deref(),
        Some("both\n")
    );
    assert_eq!(settle(Some("mine\n"), None, &Resolution::Theirs), None);
    assert_eq!(
        settle(Some("mine\n"), None, &Resolution::Mine).as_deref(),
        Some("mine\n")
    );
    assert_eq!(settle(None, Some("theirs\n"), &Resolution::Mine), None);
    assert_eq!(settle(None, Some("theirs\n"), &edited).as_deref(), Some("both\n"));

    let (_dir, t) = parted(Some("mine\n"), Some("theirs\n"));
    let head = cli(&t, &["rev-parse", "HEAD"]);
    assert!(git().cancel_merge(&t).is_err());
    git().merge(&t, "other").unwrap();
    let text = |s: &str| Content::Text { text: s.into() };
    let c = git().conflict(&t, "ring/network.boo").unwrap();
    assert_eq!(
        (c.base, c.mine, c.theirs),
        (text("one\ntwo\n"), text("mine\n"), text("theirs\n"))
    );
    assert!(matches!(c.now, Content::Text { text } if text.contains("<<<<<<<")));
    git().cancel_merge(&t).unwrap();
    assert_eq!(
        (cli(&t, &["rev-parse", "HEAD"]), read(&t, "ring/network.boo")),
        (head, "mine\n".into())
    );
    assert!(changes(&t).is_empty() && !t.join("theirs.txt").exists());
}

#[test]
fn a_conflict_outside_the_topic_undoes_the_merge() {
    let (_dir, base) = temp();
    let t = base.join("rings");
    write(&t, "topic.toml", "x");
    write(&base, "outside.txt", "o");
    git().set_up(&t, &base).unwrap();
    identify(&t);
    commit_all(&base);
    git().create_branch(&t, "other").unwrap();
    save(&base, "outside.txt", "theirs", "Theirs");
    git().switch(&t, "main").unwrap();
    save(&base, "outside.txt", "mine", "Mine");
    assert!(git().merge(&t, "other").unwrap_err().contains("outside.txt"));
    assert_eq!(git().status(&t).unwrap().busy, None);
    assert_eq!(read(&base, "outside.txt"), "mine");
}

// ----- a remote: a folder standing in for a server -----

/// An empty shared repository.
fn server() -> (TempDir, String) {
    let (dir, path) = temp();
    cli(&path, &["init", "-q", "--bare", "--initial-branch=main"]);
    (dir, path.to_string_lossy().into_owned())
}

#[test]
fn shares_commits_through_a_remote() {
    let (_server, url) = server();
    let (_dir, a) = topic();
    assert_eq!(git().status(&a).unwrap().remote, None);
    assert!(git().push(&a, None).unwrap_err().contains("no remote"));
    assert!(git().set_remote(&a, "http://x.org/a", false).is_err());
    git().set_remote(&a, "/elsewhere", false).unwrap();
    git().set_remote(&a, &url, false).unwrap();
    assert_eq!(git().remote(&a).unwrap().unwrap().url, url);
    assert!(git().pull(&a, None).unwrap_err().contains("push it first"));
    git().push(&a, None).unwrap();
    let counts = |t: &Path| git().status(t).unwrap().upstream.map(|u| (u.name, u.ahead, u.behind));
    assert_eq!(counts(&a), Some(("origin/main".into(), 0, 0)));

    let (_other, base) = temp();
    let b = base.join("copy of rings");
    git().try_remote(&b, &url, None).unwrap();
    git().clone_to(&url, &b, None).unwrap();
    identify(&b);
    assert_eq!(read(&b, "ring/network.boo"), "one\ntwo\n");
    assert!(git().clone_to(&url, &b, None).unwrap_err().contains("there already"));
    save(&b, "b.txt", "b", "From b");
    git().push(&b, None).unwrap();

    // Commits on both sides: a push is refused until they're pulled.
    save(&a, "a.txt", "a", "From a");
    assert!(git().push(&a, None).unwrap_err().contains("pull first"));
    git().fetch(&a, None).unwrap();
    assert_eq!(counts(&a), Some(("origin/main".into(), 1, 1)));
    assert!(!a.join("b.txt").exists());
    assert!(matches!(git().pull(&a, None).unwrap(), Merged::Done { .. }));
    assert_eq!(read(&a, "b.txt"), "b");
    git().push(&a, None).unwrap();
    assert!(matches!(git().pull(&b, None).unwrap(), Merged::Done { .. }));
    assert_eq!(git().pull(&b, None).unwrap(), Merged::UpToDate);

    // A conflict waits, as with any merge.
    save(&a, "ring/network.boo", "a\n", "A");
    git().push(&a, None).unwrap();
    save(&b, "ring/network.boo", "b\n", "B");
    assert!(matches!(git().pull(&b, None).unwrap(), Merged::Conflicts { .. }));
    git().resolve(&b, "ring/network.boo", &Resolution::Theirs).unwrap();
    git().finish_merge(&b).unwrap();
    assert_eq!(read(&b, "ring/network.boo"), "a\n");
}

#[test]
fn a_branch_on_the_remote_can_be_switched_to() {
    let (_server, url) = server();
    let (_dir, a) = topic();
    git().set_remote(&a, &url, false).unwrap();
    git().push(&a, None).unwrap();
    let (_other, base) = temp();
    let b = base.join("b");
    git().clone_to(&url, &b, None).unwrap();
    git().create_branch(&a, "try").unwrap();
    save(&a, "try.txt", "t", "Try");
    git().push(&a, None).unwrap();
    git().fetch(&b, None).unwrap();
    let list: Vec<_> = git()
        .branches(&b)
        .unwrap()
        .into_iter()
        .map(|b| (b.name, b.remote, b.ahead))
        .collect();
    assert_eq!(list, [("main".to_string(), false, 0), ("try".into(), true, 1)]);
    git().switch(&b, "try").unwrap();
    assert_eq!(read(&b, "try.txt"), "t");
    assert_eq!(git().status(&b).unwrap().upstream.unwrap().name, "origin/try");
}

#[test]
fn says_whats_wrong_with_a_remote() {
    let (_dir, t) = topic();
    let (_empty, folder) = temp();
    let failed = git().try_remote(&t, &folder.to_string_lossy(), None).unwrap_err();
    assert!(failed.contains("There's no repository there"), "{failed}");
    // One with a history of its own.
    let (_server, url) = server();
    let (_other, other) = temp();
    git().set_up(&other, &other).unwrap();
    identify(&other);
    git().set_remote(&other, &url, false).unwrap();
    save(&other, "x.txt", "x", "Other");
    git().push(&other, None).unwrap();
    git().set_remote(&t, &url, false).unwrap();
    save(&t, "y.txt", "y", "Mine");
    let failed = git().pull(&t, None).unwrap_err();
    assert!(failed.contains("nothing in common"), "{failed}");
    assert_eq!(git().status(&t).unwrap().busy, None);
}

#[test]
fn a_remote_that_more_than_the_topic_uses_is_kept_unless_told() {
    let (_dir, base) = temp();
    let topic = base.join("topics/rings");
    std::fs::create_dir_all(&topic).unwrap();
    std::fs::write(topic.join("topic.toml"), "name = \"rings\"\n").unwrap();
    git().set_up(&topic, &base).unwrap();
    git().set_remote(&topic, "/all", false).unwrap(); // (there was none)
    git().set_remote(&topic, "/all", false).unwrap(); // (nor is this a change)
    let refused = git().set_remote(&topic, "/rings", false).unwrap_err();
    assert!(refused.contains("holds more than this topic"), "{refused}");
    assert_eq!(git().remote(&topic).unwrap().unwrap().url, "/all");
    git().set_remote(&topic, "/rings", true).unwrap();
    assert_eq!(git().remote(&base).unwrap().unwrap().url, "/rings");
}
