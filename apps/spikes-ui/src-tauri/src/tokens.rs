//! Access tokens for git remotes, in the system's keychain, one for each address. They go from there to git, and never to
//! the page: it can only ask whether there is one.

/// Which addresses have a token: only https ones use it (SSH has keys, and a folder needs nothing).
fn uses_token(url: &str) -> bool {
    url.starts_with("https://")
}

#[cfg(any(target_os = "macos", windows))]
mod store {
    const SERVICE: &str = "org.spikes.desktop.git";

    fn entry(url: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, url).map_err(failed)
    }

    #[allow(clippy::needless_pass_by_value)] // (for map_err)
    fn failed(e: keyring::Error) -> String {
        format!("The keychain couldn't be used: {e}")
    }

    pub fn get(url: &str) -> Result<Option<String>, String> {
        match entry(url)?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(failed(e)),
        }
    }

    pub fn set(url: &str, token: &str) -> Result<(), String> {
        entry(url)?.set_password(token).map_err(failed)
    }

    pub fn remove(url: &str) -> Result<(), String> {
        match entry(url)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(failed(e)),
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod store {
    pub fn get(_url: &str) -> Result<Option<String>, String> {
        Ok(None)
    }

    pub fn set(_url: &str, _token: &str) -> Result<(), String> {
        Err("Tokens can't be kept on this system: use an SSH address, or git's own credential helper".into())
    }

    pub fn remove(_url: &str) -> Result<(), String> {
        Ok(())
    }
}

pub fn get(url: &str) -> Result<Option<String>, String> {
    if uses_token(url) { store::get(url) } else { Ok(None) }
}

pub fn set(url: &str, token: &str) -> Result<(), String> {
    if uses_token(url) {
        store::set(url, token)
    } else {
        Err("Only https:// addresses use a token".into())
    }
}

pub fn remove(url: &str) -> Result<(), String> {
    if uses_token(url) { store::remove(url) } else { Ok(()) }
}
