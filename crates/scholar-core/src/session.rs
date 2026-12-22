use super::*;
use reqwest::header::HeaderValue;
use std::{cell::RefCell, rc::Rc};

/// The public API has no scope introspection endpoint. Default to reads only.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Access {
    #[default]
    ReadOnly,
    ReadWrite,
}

struct Credential {
    key: String,
    access: Access,
}

/// Clones share one credential. Disconnecting after a 401 invalidates every adapter.
#[derive(Default, Clone)]
pub struct Session(Rc<RefCell<Option<Credential>>>);
impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("connected", &self.is_connected())
            .finish()
    }
}

fn entry() -> Result<keyring::Entry> {
    keyring::Entry::new("scholarcal-control", "scholarcal.com").map_err(|_| Error::Keychain)
}
fn read_entry(entry: &keyring::Entry) -> Result<Option<String>> {
    match entry.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(Error::Keychain),
    }
}

impl Session {
    pub fn load(access: Access) -> Result<Self> {
        Self::resolve(std::env::var("SCHOLARCAL_API_KEY").ok(), access, || {
            read_entry(&entry()?)
        })
    }
    fn resolve(
        env: Option<String>,
        access: Access,
        keychain: impl FnOnce() -> Result<Option<String>>,
    ) -> Result<Self> {
        let session = Self::default();
        let key = match env.filter(|s| !s.is_empty()) {
            Some(key) => Some(key),
            None => keychain()?,
        };
        if let Some(key) = key {
            session.connect(key, access)?
        }
        Ok(session)
    }
    pub fn connect(&self, key: String, access: Access) -> Result<()> {
        if !key.starts_with("sc-") || key.len() <= 3 || !key.bytes().all(|c| c.is_ascii_graphic()) {
            return Err(Error::InvalidKey);
        }
        self.0.replace(Some(Credential { key, access }));
        Ok(())
    }
    pub fn save(&self) -> Result<()> {
        if !self.is_connected() {
            return Err(Error::Disconnected);
        }
        self.save_to(&entry()?)
    }
    fn save_to(&self, entry: &keyring::Entry) -> Result<()> {
        self.with_credential(false, |key| {
            entry.set_password(key).map_err(|_| Error::Keychain)
        })
    }
    pub(super) fn deny_writes(&self) {
        if let Some(credential) = self.0.borrow_mut().as_mut() {
            credential.access = Access::ReadOnly
        }
    }
    pub fn disconnect(&self) {
        self.0.take();
    }
    pub fn is_connected(&self) -> bool {
        self.0.borrow().is_some()
    }
    pub(super) fn with_credential<T>(
        &self,
        write: bool,
        action: impl FnOnce(&str) -> Result<T>,
    ) -> Result<T> {
        let state = self.0.borrow();
        let credential = state.as_ref().ok_or(Error::Disconnected)?;
        if write && credential.access != Access::ReadWrite {
            return Err(Error::MissingScope("agent:write"));
        }
        action(&credential.key)
    }
    pub(super) fn authorization(&self, write: bool) -> Result<HeaderValue> {
        self.with_credential(write, |key| {
            let mut header =
                HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| Error::InvalidKey)?;
            header.set_sensitive(true);
            Ok(header)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn environment_precedes_keychain() {
        let token = format!("sc-{}", Uuid::new_v4());
        let s = Session::resolve(Some(token.clone()), Access::ReadOnly, || {
            panic!("unexpected keychain access")
        })
        .unwrap();
        assert!(s.is_connected());
        let header = s.authorization(false).unwrap();
        assert!(header.is_sensitive());
        assert!(!format!("{s:?} {header:?}").contains(&token));
        let fallback = Session::resolve(None, Access::ReadOnly, || Ok(Some(token))).unwrap();
        assert!(fallback.is_connected());
        assert!(
            !Session::resolve(None, Access::ReadOnly, || Ok(None))
                .unwrap()
                .is_connected()
        );
        assert_eq!(
            Session::resolve(None, Access::ReadOnly, || Err(Error::Keychain)).unwrap_err(),
            Error::Keychain
        );
    }
    #[test]
    fn keychain_round_trip() {
        let entry =
            keyring::Entry::new_with_credential(Box::<keyring::mock::MockCredential>::default());
        assert!(read_entry(&entry).unwrap().is_none());
        let s = Session::default();
        s.connect(format!("sc-{}", Uuid::new_v4()), Access::ReadOnly)
            .unwrap();
        s.save_to(&entry).unwrap();
        let restored = Session::resolve(None, Access::ReadOnly, || read_entry(&entry)).unwrap();
        assert!(restored.authorization(false).unwrap() == s.authorization(false).unwrap());
    }
    #[test]
    fn validation_and_disconnect() {
        let s = Session::default();
        for invalid in [
            String::new(),
            Uuid::new_v4().to_string(),
            format!("sc-{}\r\n", Uuid::new_v4()),
        ] {
            assert_eq!(s.connect(invalid, Access::ReadOnly), Err(Error::InvalidKey));
        }
        assert_eq!(s.save(), Err(Error::Disconnected));
        s.connect(format!("sc-{}", Uuid::new_v4()), Access::ReadOnly)
            .unwrap();
        s.clone().disconnect();
        assert_eq!(s.authorization(false).unwrap_err(), Error::Disconnected);
    }
}
