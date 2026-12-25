//! Accounts and identities.
//!
//! Only offline accounts exist today. The `AccountProvider` trait keeps the
//! launch pipeline independent of how an identity is obtained so a Microsoft
//! provider can be added later without touching argument building.

use md5::{Digest, Md5};

use crate::error::{CluxError, Result};

/// A resolved player identity handed to Minecraft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Player name shown in game (3–16 chars for offline accounts).
    pub username: String,
    /// Undashed UUID string, as Minecraft expects on the command line.
    pub uuid: String,
    /// Session token. Offline accounts use `0`.
    pub access_token: String,
    /// `legacy` for offline accounts, `msa` for Microsoft accounts later.
    pub user_type: String,
    /// Xbox user id (Microsoft accounts only).
    pub xuid: String,
    /// Azure client id (Microsoft accounts only).
    pub client_id: String,
}

impl Account {
    /// Dashed representation used in logs and UI.
    pub fn dashed_uuid(&self) -> String {
        let u = &self.uuid;
        if u.len() == 32 {
            format!(
                "{}-{}-{}-{}-{}",
                &u[0..8],
                &u[8..12],
                &u[12..16],
                &u[16..20],
                &u[20..32]
            )
        } else {
            u.clone()
        }
    }
}

/// Source of a player identity.
pub trait AccountProvider {
    fn account(&self) -> Result<Account>;
}

/// Offline account: username only, deterministic UUID.
#[derive(Debug, Clone)]
pub struct OfflineAccount {
    username: String,
}

impl OfflineAccount {
    /// Validates the name (3–16 chars, ASCII letters, digits, underscore).
    pub fn new(username: impl Into<String>) -> Result<Self> {
        let username = username.into().trim().to_string();
        validate_offline_username(&username)?;
        Ok(Self { username })
    }

    pub fn username(&self) -> &str {
        &self.username
    }
}

/// Checks the rules Mojang uses for offline names.
pub fn validate_offline_username(username: &str) -> Result<()> {
    let len = username.chars().count();
    if !(3..=16).contains(&len) {
        return Err(CluxError::InvalidInput(
            "nama pemain offline harus 3–16 karakter".to_string(),
        ));
    }
    if !username
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(CluxError::InvalidInput(
            "nama pemain offline hanya boleh berisi huruf, angka, dan garis bawah".to_string(),
        ));
    }
    Ok(())
}

impl AccountProvider for OfflineAccount {
    fn account(&self) -> Result<Account> {
        Ok(Account {
            username: self.username.clone(),
            uuid: offline_uuid(&self.username),
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
            xuid: String::new(),
            client_id: String::new(),
        })
    }
}

/// Same as Java's `UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes(UTF_8))`.
pub fn offline_uuid(username: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{username}").as_bytes());
    let mut bytes = hasher.finalize();
    bytes[6] = (bytes[6] & 0x0f) | 0x30; // version 3 (name based, MD5)
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
    hex::encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_uuid_matches_java() {
        assert_eq!(
            offline_uuid("Notch"),
            "b50ad385829d3141a2167e7d7539ba7f"
        );
        assert_eq!(
            offline_uuid("Clux"),
            "8428269d8dd333d390437cc2738c3c2d"
        );
    }

    #[test]
    fn account_provider_returns_legacy_identity() {
        let account = OfflineAccount::new("Israa").unwrap().account().unwrap();
        assert_eq!(account.username, "Israa");
        assert_eq!(account.uuid, offline_uuid("Israa"));
        assert_eq!(account.uuid.len(), 32);
        assert_eq!(account.access_token, "0");
        assert_eq!(account.user_type, "legacy");
        assert!(account.xuid.is_empty());
        assert_eq!(account.dashed_uuid().len(), 36);
    }

    #[test]
    fn validates_offline_names() {
        assert!(validate_offline_username("Israa").is_ok());
        assert!(validate_offline_username("abc").is_ok());
        assert!(validate_offline_username("Player_123456789").is_ok());
        assert!(validate_offline_username("ab").is_err());
        assert!(validate_offline_username("this_name_is_too_long").is_err());
        assert!(validate_offline_username("bad name").is_err());
        assert!(validate_offline_username("nama-keren").is_err());
    }
}
