//! The operations against real repositories, in temporary folders, away from the user's git configuration.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use spikes_git::{Content, Git, Identity, Kind, Plan};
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
