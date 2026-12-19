//! Explicit transfers between a session and an OS entry. No startup vault reads.
use crate::{normalize_origin, AiError, ProviderProfile, SecretStore};
use keyring::{Entry, Error};
use zeroize::Zeroizing;

fn failure(error: Error) -> AiError {
    match error {
        Error::NoStorageAccess(_) => AiError::VaultLocked,
        Error::NoEntry => AiError::MissingCredentials("selected provider".into()),
        _ => AiError::VaultUnavailable,
    }
}

fn transfer(
    entry: &Entry,
    session: &dyn SecretStore,
    id: &str,
    origin: &str,
    op: &str,
) -> Result<(), AiError> {
    match op {
        "save" => {
            let key = session.get_secret_for_origin(id, origin)?;
            let record = Zeroizing::new(format!("{origin}\n{}", key.as_str()));
            entry.set_password(&record).map_err(failure)
        }
        "load" => {
            let record = Zeroizing::new(entry.get_password().map_err(failure)?);
            let (saved, secret) = record.split_once('\n').ok_or(AiError::VaultUnavailable)?;
            if saved != origin {
                return Err(AiError::OriginMismatch(id.into()));
            }
            session.set_secret(id, secret.into(), origin)
        }
        "delete" => {
            entry.delete_credential().map_err(failure)?;
            session.delete_secret(id)?;
            Ok(())
        }
        _ => Err(AiError::VaultUnavailable),
    }
}

pub fn provider_vault(
    profile: &ProviderProfile,
    session: &dyn SecretStore,
    op: &str,
) -> Result<(), AiError> {
    let origin = normalize_origin(&profile.base_url, false)?;
    if profile.kind.is_local_loopback() || !profile.capabilities.requires_api_key {
        return Err(AiError::VaultUnavailable);
    }
    let entry = Entry::new("net.philon.radar.ai", &profile.profile_id).map_err(failure)?;
    transfer(&entry, session, &profile.profile_id, &origin, op)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SessionSecretStore;

    #[test]
    fn roundtrip_replacement_delete_and_wrong_origin_use_only_mock_storage() {
        let entry = Entry::new_with_credential(Box::new(keyring::mock::MockCredential::default()));
        let origin = "https://provider.invalid";
        let session = SessionSecretStore::new();
        for value in ["first", "second"] {
            session.set_secret("demo", value.into(), origin).unwrap();
            transfer(&entry, &session, "demo", origin, "save").unwrap();
        }
        let restarted = SessionSecretStore::new();
        assert!(matches!(
            transfer(&entry, &restarted, "demo", "https://other.invalid", "load"),
            Err(AiError::OriginMismatch(_))
        ));
        assert!(!restarted.has_secret("demo"));
        transfer(&entry, &restarted, "demo", origin, "load").unwrap();
        assert_eq!(
            restarted
                .get_secret_for_origin("demo", origin)
                .unwrap()
                .as_str(),
            "second"
        );
        transfer(&entry, &restarted, "demo", origin, "delete").unwrap();
        assert!(!restarted.has_secret("demo"));
        assert!(transfer(&entry, &restarted, "demo", origin, "load").is_err());
    }
}
