//! A topic's remote: where its commits are shared. Fetching, pulling, pushing and cloning, with an access token (given to
//! git through its environment: never in a command line, a file or a URL) or the user's own SSH keys.

use std::path::Path;
use std::process::Output;

use serde::Serialize;

use crate::{Git, Merged, Result, complaint, existing};

/// Where commits are shared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Remote {
    /// Its name in the repository ("origin").
    pub name: String,
    /// Without any password in it.
    pub url: String,
}

/// The environment variable that git's helper reads the token from.
const TOKEN: &str = "SPIKES_GIT_TOKEN";

/// Checks an address someone typed: https, SSH, or a folder.
///
/// # Errors
/// When it's something else, or has a password in it.
pub fn check_url(url: &str) -> Result<()> {
    if url.is_empty()
        || url.starts_with('-')
        || url.contains(|c: char| c.is_whitespace() || c.is_control()) && !Path::new(url).is_absolute()
    {
        return Err("The address isn't one git can use".into());
    }
    if let Some(rest) = url.strip_prefix("https://") {
        let host = rest.split('/').next().unwrap_or_default();
        if host.contains('@') {
            return Err("Leave the user name and password out of the address: paste the token in its own field".into());
        }
        return if host.is_empty() {
            Err("The address has no host".into())
        } else {
            Ok(())
        };
    }
    if url.starts_with("http://") {
        return Err("Use https:// (http:// would send the token, and the files, unencrypted)".into());
    }
    let ssh = url.starts_with("ssh://")
        || (!url.contains("::")
            && url
                .split_once(':')
                .is_some_and(|(host, _)| host.contains('@') && !host.contains('/')));
    if ssh || Path::new(url).is_absolute() {
        Ok(())
    } else {
        Err("Use an address like https://github.com/name/repository.git or git@github.com:name/repository.git".into())
    }
}

/// A text without the user names and passwords that addresses in it have.
fn without_passwords(text: &str) -> String {
    let mut parts = text.split("://");
    let mut clean = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let end = part
            .find(|c: char| c == '/' || c.is_whitespace() || c == '\'')
            .unwrap_or(part.len());
        let start = part[..end].rfind('@').map_or(0, |at| at + 1);
        clean.push_str("://");
        // (An SSH address's user name says nothing secret, and is needed.)
        clean.push_str(if clean.ends_with("ssh://") {
            part
        } else {
            &part[start..]
        });
    }
    clean
}

/// The page that shows a branch in a browser, for the hosts whose addresses are known; else the repository's.
#[must_use]
pub fn web_page(url: &str, branch: Option<&str>) -> Option<String> {
    let path = if let Some(rest) = url.strip_prefix("https://") {
        rest.to_string()
    } else {
        let rest = url.strip_prefix("ssh://").unwrap_or(url);
        let (_, rest) = rest.split_once('@')?;
        rest.replacen(':', "/", 1)
    };
    let path = path.trim_end_matches('/').trim_end_matches(".git").to_string();
    let safe = |c: char| c.is_ascii_alphanumeric() || "-._~/".contains(c);
    let host = path.split('/').next()?.to_string();
    if host.is_empty() || !path.chars().all(safe) {
        return None;
    }
    let tree = match host.as_str() {
        "github.com" => "/tree/",
        "gitlab.com" => "/-/tree/",
        _ => return Some(format!("https://{path}")),
    };
    Some(match branch.filter(|b| b.chars().all(safe)) {
        Some(branch) => format!("https://{path}{tree}{branch}"),
        None => format!("https://{path}"),
    })
}

/// What went wrong with the remote, in words for the user, with what git said.
fn explain(out: &Output) -> String {
    let said = without_passwords(&complaint(out));
    let has = |texts: &[&str]| texts.iter().any(|t| said.contains(t));
    let why = if has(&[
        "could not read Username",
        "could not read Password",
        "Authentication failed",
        "error: 403",
        "error: 401",
    ]) {
        "The remote refused. It needs an access token that may read this repository (and write to it, to push)."
    } else if has(&["Permission denied (publickey"]) {
        "The remote refused your SSH key."
    } else if has(&["Host key verification failed"]) {
        "SSH doesn't know this host yet. Connect to it once in a terminal, to say it's the right one."
    } else if has(&[
        "Could not resolve host",
        "Failed to connect",
        "timed out",
        "Network is unreachable",
        "Operation too slow",
    ]) {
        "The remote can't be reached."
    } else if has(&["not found", "does not appear to be a git repository", "does not exist"]) {
        "There's no repository there, or the token can't see it."
    } else if has(&["(fetch first)", "(non-fast-forward)"]) {
        "The remote has commits that aren't here: pull first."
    } else {
        return said;
    };
    format!("{why}\n\n{said}")
}

impl Git {
    /// Runs git with access to `url`. With a token, only that host's requests get it, and none of the user's own
    /// credential helpers are asked (or told); without, they are.
    fn network(&self, folder: &Path, url: &str, token: Option<&str>, args: &[&str]) -> Result<Output> {
        let ssh = match self.run(folder, &["config", "--get", "core.sshCommand"], b"") {
            Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
            _ => std::env::var("GIT_SSH_COMMAND").unwrap_or_else(|_| "ssh".into()),
        };
        // (Nobody is there to answer a question, so none is asked.)
        let mut git = self
            .clone()
            .with_env("GIT_SSH_COMMAND", &format!("{ssh} -oBatchMode=yes -oConnectTimeout=15"))
            .with_env("GIT_ASKPASS", "")
            .with_env("SSH_ASKPASS", "")
            .with_env("GIT_ALLOW_PROTOCOL", "https:ssh:file");
        let mut all: Vec<String> = ["-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=30"]
            .map(String::from)
            .into();
        if let Some((token, host)) = token.zip(https_host(url)) {
            if token.contains(|c: char| c.is_whitespace() || c.is_control()) {
                return Err("The token has spaces or line breaks in it: copy it again".into());
            }
            git = git.with_env(TOKEN, token);
            all.extend(credential(host));
        }
        all.extend(args.iter().map(ToString::to_string));
        git.run(folder, &all, b"")
    }

    /// The topic's remote: "origin", or else the first.
    ///
    /// # Errors
    /// When the topic isn't in a repository.
    pub fn remote(&self, topic: &Path) -> Result<Option<Remote>> {
        let names = self.line(topic, &["remote"])?;
        let Some(name) = names.lines().find(|n| *n == "origin").or(names.lines().next()) else {
            return Ok(None);
        };
        let url = self.line(topic, &["remote", "get-url", name])?;
        Ok(Some(Remote {
            name: name.into(),
            url: without_passwords(&url),
        }))
    }

    fn needs_remote(&self, topic: &Path) -> Result<Remote> {
        self.remote(topic)?
            .ok_or_else(|| "The repository has no remote yet".into())
    }

    /// Sets where the topic's commits are shared. `whole`: also when that changes the remote of a repository that holds
    /// more than the topic.
    ///
    /// # Errors
    /// When the address isn't one to use, or (without `whole`) others in the repository use the remote it has.
    pub fn set_remote(&self, topic: &Path, url: &str, whole: bool) -> Result<()> {
        match self.remote(topic)? {
            Some(remote) if remote.url == url => {} // (as it is, whatever it is)
            Some(remote) => {
                check_url(url)?;
                if !whole && !self.prefix(topic)?.is_empty() {
                    return Err(format!(
                        "The repository holds more than this topic, and all of it uses the remote {}",
                        remote.url
                    ));
                }
                self.output(topic, &["remote", "set-url", &remote.name, url], b"")?;
            }
            None => {
                check_url(url)?;
                self.output(topic, &["remote", "add", "origin", url], b"")?;
            }
        }
        Ok(())
    }

    /// Whether the repository at `url` can be read.
    ///
    /// # Errors
    /// When it can't, with why.
    pub fn try_remote(&self, folder: &Path, url: &str, token: Option<&str>) -> Result<()> {
        check_url(url)?;
        let (there, _) = existing(folder)?;
        let out = self.network(&there, url, token, &["ls-remote", "--quiet", "--heads", "--", url])?;
        if out.status.success() {
            Ok(())
        } else {
            Err(explain(&out))
        }
    }

    fn with_remote(&self, topic: &Path, remote: &Remote, token: Option<&str>, args: &[&str]) -> Result<()> {
        let out = self.network(topic, &remote.url, token, args)?;
        if out.status.success() {
            Ok(())
        } else {
            Err(explain(&out))
        }
    }

    /// Gets the remote's new commits, without changing any file or branch here.
    ///
    /// # Errors
    /// When there's no remote, or it can't be read.
    pub fn fetch(&self, topic: &Path, token: Option<&str>) -> Result<()> {
        let remote = self.needs_remote(topic)?;
        self.with_remote(
            topic,
            &remote,
            token,
            &["fetch", "--quiet", "--prune", "--", &remote.name],
        )
    }

    /// Fetches, and merges the current branch's commits on the remote into it (see `merge`).
    ///
    /// # Errors
    /// As `fetch` and `merge`, and when the branch isn't on the remote.
    pub fn pull(&self, topic: &Path, token: Option<&str>) -> Result<Merged> {
        self.not_busy(topic)?;
        self.fetch(topic, token)?;
        let status = self.status(topic)?;
        let branch = status
            .branch
            .ok_or("No branch is checked out, so there's nothing to pull into")?;
        let upstream = match status.upstream {
            Some(upstream) => upstream.name,
            None => {
                let name = format!("{}/{branch}", self.needs_remote(topic)?.name);
                if !self.resolves(topic, &format!("refs/remotes/{name}"))? {
                    return Err(format!("The remote has no branch {branch} yet: push it first"));
                }
                self.output(topic, &["branch", "--quiet", &format!("--set-upstream-to={name}")], b"")?;
                name
            }
        };
        self.merge_from(topic, &format!("refs/remotes/{upstream}"))
    }

    /// Sends the current branch's commits to the remote. Never by force.
    ///
    /// # Errors
    /// When the remote has commits that aren't here, or refuses.
    pub fn push(&self, topic: &Path, token: Option<&str>) -> Result<()> {
        let remote = self.needs_remote(topic)?;
        let status = self.status(topic)?;
        let branch = status
            .branch
            .ok_or("No branch is checked out, so there's nothing to push")?;
        if !status.has_commits {
            return Err("There's nothing to push: commit something first".into());
        }
        let refs = format!("refs/heads/{branch}:refs/heads/{branch}");
        self.with_remote(
            topic,
            &remote,
            token,
            &["push", "--quiet", "--set-upstream", "--", &remote.name, &refs],
        )
    }

    /// Copies the repository at `url`, with its history, into a new folder.
    ///
    /// # Errors
    /// When the folder is there already, or the repository can't be read.
    pub fn clone_to(&self, url: &str, folder: &Path, token: Option<&str>) -> Result<()> {
        check_url(url)?;
        if folder.exists() {
            return Err(format!("{} is there already", folder.display()));
        }
        let (there, rest) = existing(folder)?;
        let to = there.join(rest).to_string_lossy().into_owned();
        let out = self.network(&there, url, token, &["clone", "--quiet", "--", url, &to])?;
        if out.status.success() {
            Ok(())
        } else {
            Err(explain(&out))
        }
    }
}

fn https_host(url: &str) -> Option<&str> {
    url.strip_prefix("https://")?.split('/').next()
}

/// Settings that make git take its password from `TOKEN`, for this host only, and forget its other helpers.
fn credential(host: &str) -> Vec<String> {
    let user = if host == "bitbucket.org" {
        "x-token-auth"
    } else {
        "x-access-token"
    };
    let helper = format!(r#"!f() {{ test "$1" = get && echo username={user} && echo "password=${TOKEN}"; }}; f"#);
    vec![
        "-c".into(),
        "credential.helper=".into(),
        "-c".into(),
        format!("credential.https://{host}.helper={helper}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_https_ssh_and_folders_as_addresses() {
        for good in [
            "https://github.com/a/b.git",
            "git@github.com:a/b.git",
            "ssh://git@host:22/a/b",
            "/Volumes/shared drive/a.git",
        ] {
            assert_eq!(check_url(good), Ok(()), "{good}");
        }
        for bad in [
            "",
            "-u",
            "--upload-pack=x",
            "http://github.com/a/b",
            "https://me:secret@github.com/a/b",
            "https://",
            "ext::sh -c x",
            "ext::x@y:z",
            "github.com/a/b",
            "https://a b/c",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn hides_passwords_in_addresses() {
        let text = "fatal: 'https://me:secret@host/a@b' and https://t0ken@x.org failed, ssh://git@h/x didn't";
        assert_eq!(
            without_passwords(text),
            "fatal: 'https://host/a@b' and https://x.org failed, ssh://git@h/x didn't"
        );
    }

    #[test]
    fn finds_the_branchs_web_page() {
        let page = |url, branch| web_page(url, branch);
        assert_eq!(
            page("https://github.com/a/b.git", Some("x/y")).as_deref(),
            Some("https://github.com/a/b/tree/x/y")
        );
        assert_eq!(
            page("git@gitlab.com:a/b.git", Some("m")).as_deref(),
            Some("https://gitlab.com/a/b/-/tree/m")
        );
        assert_eq!(
            page("https://example.org/a", Some("m")).as_deref(),
            Some("https://example.org/a")
        );
        assert_eq!(page("/a/b", None), None);
        assert_eq!(page("https://x.org/$(a)", None), None);
    }

    /// Git itself, asked for a password: only this host gets the token, and no other helper is asked.
    #[test]
    fn gives_the_token_to_its_host_only() {
        let folder = tempfile::tempdir().unwrap();
        let ask = |host: &str| {
            let git = Git::find()
                .unwrap()
                .with_env("GIT_CONFIG_GLOBAL", "/dev/null")
                .with_env(TOKEN, "s3cret$x\"y");
            let mut args = vec!["-c".to_string(), "credential.helper=!echo password=other; false".into()];
            args.extend(credential("github.com"));
            args.extend(["credential".into(), "fill".into()]);
            let asked = format!("protocol=https\nhost={host}\n\n");
            let out = git
                .with_env("GIT_ASKPASS", "")
                .run(folder.path(), &args, asked.as_bytes())
                .unwrap();
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        let told = ask("github.com");
        assert!(
            told.contains("username=x-access-token\n") && told.contains("password=s3cret$x\"y\n"),
            "{told}"
        );
        assert!(!ask("evil.example").contains("password"));
    }
}
