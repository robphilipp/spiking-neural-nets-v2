# 08 Topics, and version control

Status: **done** (G1–G5, 2026-12-26).

A **topic** is a folder of related projects with notes of its own. Each topic can have its own git repository, so its
projects have versions and history. Desktop only: a web page can't open folders. How to use it is in the app's help
(`docs/topics-and-git/`).

## The topic file

```toml
# @doc[start]
# # Rings
#
# What happens to waves of spikes going round a ring of neurons?
# @doc[end]

name = "Rings"
docs = "docs/notes.md"
projects = ["ring", "ring-even-spaced", "ring-jitter"]
```

- A topic is a folder with a `topic.toml`. Its projects are the folders directly inside it that have a `project.toml` or a
  `.boo` file. `projects` only sets the order; a folder it doesn't list is shown after those it does.
- A project belongs to one topic, since it lives in the topic's folder. Using it in another topic makes a copy.
- Project files don't change, and a project outside any topic opens as before.
- The topics opened on a computer are remembered there, not in any file.

The sample projects are in topics too: `test-data/topics/<topic>/<project>`. Projects that use each other's files are in the
same topic, so `../other-project` still works.

## Version control, per topic

- **Local git (the default):** history on this computer only. **Local git and a remote:** the same, with fetch, pull and
  push. **None:** files only.
- Both git choices ask where the repository is, starting with the topic's folder: an existing one is used, or one is
  created. The topic must be inside it. A folder already inside a repository uses that one; none is nested. (A choice of
  None only hides git in the app: the repository stays.)
- The choice is remembered on the computer, not in `topic.toml`: a topic from someone else never runs git by itself.
- Without git installed, both are disabled, with how to install it and a button to check again.
- Save writes files; committing is separate. Only the topic's own files are shown and committed.
- Three ways to undo: discard changes (asks first), restore an old version (as an uncommitted change), and revert a commit (a
  new commit). No rewritten history and no force push. Each asks first; the open project's unsaved edits are saved before,
  and the project is read again after, while a running simulation goes on. A file, or a whole project, can be restored.
- A revert that later commits get in the way of is refused, with everything left as it was, and so is one of a merge, or of a
  commit that also changed files outside the topic.
- A branch is the whole repository's: switching and merging say so when it holds more than the topic. A branch that the
  topic isn't in can't be switched to. Merging needs everything committed first, so canceling it loses nothing.
- A file in conflict is settled with *mine*, *theirs*, or an edited text; then the merge is finished. If files outside the topic
  conflict, the merge is undone at once.
- Fetch, pull, push and clone go only where the topic's choice is *Local git and a remote*. The first push of a branch asks,
  and says where it goes. A push is never forced: if the remote has newer commits, pull first.
- An access token is kept in the system's keychain (one for each address), and never shown again or written to a file. Git gets
  it through its environment, for that address's host only. The page can ask whether there is one, not what it is.
- An address is https, SSH (using the keys already there) or a folder. Plain http, and addresses with a password in them, are
  refused.
- A commit takes the ticked files as they are on disk, and nothing else: files staged by hand stay staged. Hooks run as
  usual, and a refused commit leaves everything as it was.
- The desktop side (Rust, `crates/spikes-git`) runs the installed `git` through a fixed list of operations; the UI can't run other commands.

## Steps

| Step | What | |
| --- | --- | --- |
| G1 | Topics: `topic.toml`, the Topics page, new, open, convert, copy a project in; the sample projects grouped | done |
| G2 | Check for git, the choice per topic, a local repository, changes, diffs, commit | done |
| G3 | History, discard, restore, revert | done |
| G4 | Branches, merging, conflicts | done |
| G5 | A remote and its token, clone, fetch, pull, push | done |
