# Versions with git

With git, a topic keeps versions of its files. You can see what changed since the last one, go back to an earlier one, try
something on a branch, and share it all through a service like GitHub. You need [the desktop app](README.md), and git
installed.

Saving and committing are separate. **Save** writes the files, as it always did. A **commit** keeps a version of them, with a
message saying what changed and why.

## Setting it up

Each [topic](README.md) has its own choice. You make it when you create the topic, and can change it with the button beside
**Notes** and **Description** on the Topics page (it says *Local git*, *Git, with a remote* or *No git*):

- **Local git:** versions and history, on this computer only.
- **Local git and a remote:** the same, and you can send commits to a remote repository and get them from there.
- **None:** files only.

Both git choices need a repository, the folder where git keeps the versions. If the topic is in one already, that one is used.
Otherwise the app creates one in the topic's folder, or in another folder that you choose. The topic has to be inside it.

Choosing *None* later only hides git in the app: the repository and its history stay.

If git isn't installed, both choices are disabled. On a Mac, run `xcode-select --install` in Terminal; elsewhere, get git from
git-scm.com. Then press **Check again**. Version 2.28 or later is needed.

## Changes and commits

The **Changes** tab of the Git page lists the files that differ from the last commit, by project. Choose one to see the last
commit on the left and the file as it is now on the right.

To commit, tick the files to include, write a message, and press **Commit**. The first time, git may ask for a name and an email
address. They go on each commit, where anyone who can read the repository can see them.

- A commit takes files as they are on disk. If the open project has unsaved edits, a notice says so: save them first to
  include them.
- Only the topic's own files are listed, even when the repository holds more.
- A `.gitignore` file names files to leave out for good, such as large recordings: one name or pattern on each line.

The top bar shows the branch and how many files changed, on every page. Its menu goes to the Git page, or to another branch.

## History

The **History** tab lists the commits, newest first. Choose one to see the files it changed, and one of those to see the
difference it made. You can list only the commits that changed one project, or those of another branch. **History** beside a
file lists only that file's commits.

In these lists, the up and down arrow keys move from one entry to the next.

## Undoing things

| To… | Use | What happens |
| --- | --- | --- |
| Drop changes you haven't committed | **Discard…**, on the Changes tab | The files go back to the last commit, and new files are deleted. This can't be undone. |
| Get an old version of a file back | **Restore this version…**, on the History tab | The file becomes as it was in that commit. That's a change like any other, until you commit it. |
| Get an old version of a whole project back | **Restore project…**, on the History tab | The same, for every file of the project. |
| Undo what one commit changed | **Revert commit…**, on the History tab | A new commit undoes it. The old one stays in the history. |

Each asks first. If the open project's files are among those that change, its unsaved edits are saved before, and the project is
loaded again after.

A revert is refused, with everything left as it was, when later commits changed the same places. A merge can't be reverted
either: revert the commits it brought in.

## Branches

A branch is a line of commits of its own. Try something there, and merge it when it works.

On the **Branches** tab:

- **Create and switch** makes a new branch that starts from where you are. No file changes.
- **Switch…** makes the files as they are in the other branch. Uncommitted changes come along. If the branches differ in
  those files, nothing happens, and you're told which.
- **Merge…** brings another branch's commits into the current one. Commit or discard your changes first.
- The trash can deletes a branch. If it has commits that the current one doesn't, it says so first.

A branch belongs to the whole repository. If yours holds more than this topic, switching and merging change all of it, and the
app says so.

### Conflicts

When both branches changed the same places in a file, the merge waits for you to choose. The files in conflict are marked `!`
on the Changes tab. For each one:

- **Keep mine** takes the current branch's version, and **Keep theirs** the other's.
- **Edit the text…** shows both, between marks (`<<<<<<<`, `=======` and `>>>>>>>`). Edit the text as it should be, take out the
  marks, and press **Use this text**.

Then press **Finish the merge**. **Cancel the merge…** puts everything back as it was before it.

## Sharing through a remote

A remote is a copy of the repository somewhere else, such as on GitHub. You can use it as a backup, to work on several computers,
or to work with others.

### Setting the remote

1. Make an empty repository on the service: without a README, a license or a `.gitignore`, because those would give it a
   history of its own that can't be merged with yours.
2. In the topic's version control settings, choose *Local git and a remote*, and paste the repository's address.
3. Paste an access token, unless you use SSH.
4. Press **Test connection**, then **OK**.

An address is one of these:

| Address | Signs in with |
| --- | --- |
| `https://github.com/name/repository.git` | The access token |
| `git@github.com:name/repository.git` | The SSH keys you have already |
| `/Volumes/shared/repository.git` (a folder) | Nothing |

A repository has one remote. If yours holds more than the topic, a new address would change it for everything in there, so the
app asks first. To give a topic a remote of its own, move its folder out of that repository, open it from its new place, and set up
version control for it there.

### The access token

A token is a password made for one purpose, which you can cancel without changing your own. On GitHub:

1. Go to Settings, Developer settings, Personal access tokens, Fine-grained tokens, and generate a new one.
2. Under *Repository access*, select only the repository for this topic.
3. Under *Permissions*, give *Contents* read and write access.
4. Copy the token and paste it in the app. GitHub shows it only once.

The app keeps the token in the system's keychain, uses it only for that address, and doesn't show it again. It's never written to
the topic's files. To replace it, paste another. **Remove token** takes it out of the keychain; to cancel it altogether, delete
it on GitHub too.

### Fetch, pull and push

These are on the Git page and in the top bar's menu:

- **Fetch** looks for new commits on the remote. It changes none of your files.
- **Pull** fetches, and merges the new commits into the current branch. As with any merge, commit your changes first. There can
  be [conflicts](#conflicts) to settle.
- **Push** sends the current branch's commits to the remote. The first push of a branch asks first, and says where it goes.

The top bar counts what's left to do: `↑2` means two commits to push, and `↓1` one to pull. The second is as of the last fetch: the
app doesn't look by itself.

The app never overwrites the remote's commits. If it has some that you don't, a push is refused: pull, then push again.

A push sends the branch's whole history, not only the latest files. A file that you committed once and later deleted is still in
it. If the repository holds more than the topic, all of that goes too.

**Open in browser** shows the branch on the service's site, where you can make a pull request, for example.

After a fetch, the Branches tab also lists the branches that are only on the remote. Switching to one makes it on this computer
too. Deleting a branch here leaves the remote's copy.

### Cloning a topic

**Clone…** on the Topics page copies a repository, with its history, to this computer. Choose where its folder goes, and give
the address and a token as above. If it isn't a topic yet, the app offers to make it one.

## When something goes wrong

| Message | What to do |
| --- | --- |
| The remote refused | The token is missing, has expired, or may not read or write this repository. Paste a new one. |
| The remote refused your SSH key | Add your public key to the service, and check that your SSH agent has the key: the app can't ask for its passphrase. |
| SSH doesn't know this host yet | Connect once in a terminal, with `ssh -T git@github.com` for example, and confirm that it's the right one. |
| There's no repository there | Check the address. Some services also say this when the token may not see the repository. |
| The remote has commits that aren't here | Pull, then push again. |
| The two histories have nothing in common | The remote wasn't empty. Use an empty repository, or clone that one. |

The app uses the git that's installed, on an ordinary repository. Anything it doesn't do, you can do in a terminal or
with another git program. Press the refresh button on the Changes tab afterwards.
