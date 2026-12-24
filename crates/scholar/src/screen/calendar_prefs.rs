//! TUI-only visibility. Store hidden IDs so new calendars start out visible.
use std::{
    collections::BTreeSet,
    env, fs, io,
    path::{Path, PathBuf},
};

pub(super) fn path(account: &str) -> io::Result<PathBuf> {
    let config = env::var_os(if cfg!(windows) {
        "APPDATA"
    } else {
        "XDG_CONFIG_HOME"
    })
    .map(PathBuf::from)
    .filter(|dir| dir.is_absolute())
    .or_else(|| {
        env::home_dir()
            .filter(|dir| dir.is_absolute())
            .map(|home| home.join(".config"))
    })
    .ok_or_else(|| io::Error::other("No user configuration directory"))?;
    if account.len() != 64 || !account.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("Invalid account fingerprint"));
    }
    Ok(config
        .join("scholar/calendars")
        .join(format!("{account}.json")))
}

pub(super) fn load(path: &Path) -> io::Result<BTreeSet<String>> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(e) => Err(e),
    }
}

pub(super) fn save(path: &Path, hidden: &BTreeSet<String>) -> io::Result<()> {
    // Never replace an unreadable or malformed configuration.
    load(path)?;
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing configuration directory"))?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut file, hidden)?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_ids_persist_per_account() {
        let tmp = tempfile::tempdir().unwrap();
        let prefs = |account: &str| {
            let file = path(&account.repeat(64)).unwrap();
            tmp.path().join("calendars").join(file.file_name().unwrap())
        };
        let hidden = BTreeSet::from(["business".to_owned(), "hermes".to_owned()]);
        save(&prefs("a"), &hidden).unwrap();
        assert_eq!(load(&prefs("a")).unwrap(), hidden);
        assert!(load(&prefs("b")).unwrap().is_empty());
        save(&prefs("a"), &BTreeSet::new()).unwrap();
        assert!(load(&prefs("a")).unwrap().is_empty());
    }

    #[test]
    fn malformed_preferences_are_preserved() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("prefs.json");
        fs::write(&file, "[").unwrap();
        assert!(load(&file).is_err());
        assert!(save(&file, &BTreeSet::new()).is_err());
        assert_eq!(fs::read_to_string(file).unwrap(), "[");
    }
}
