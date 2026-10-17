use std::collections::HashMap;
use std::sync::Mutex;

use axum::http::HeaderMap;
use scorpius_core::AccountId;

/// Provider recorded for every identity mapping (DR-0103, proposed).
pub const PROVIDER: &str = "supabase";

/// Header carrying the identity subject in trusted test environments only.
pub const TEST_SUBJECT_HEADER: &str = "x-scorpius-test-subject";

/// Enables [`TEST_SUBJECT_HEADER`]; any other value leaves it ignored.
pub const TRUSTED_TEST_IDENTITY_ENV: &str = "SCORPIUS_TRUSTED_TEST_IDENTITY";

const MAX_SUBJECT_LEN: usize = 128;

/// Maps a verified (provider, subject) pair to the one trading account of that
/// user. Allocation is idempotent: the same pair always yields the same ID.
pub trait AccountDirectory: Send + Sync {
    fn resolve(&self, provider: &str, subject: &str) -> Option<AccountId>;
}

/// Process-local directory. The durable `account_identities` table replaces it
/// with the ledger migrations; until then mappings reset with the process.
#[derive(Default)]
pub struct InMemoryAccountDirectory {
    inner: Mutex<DirectoryState>,
}

#[derive(Default)]
struct DirectoryState {
    accounts: HashMap<(String, String), AccountId>,
    last_account_id: u64,
}

impl InMemoryAccountDirectory {
    pub fn new() -> Self {
        Self::default()
    }
}

impl AccountDirectory for InMemoryAccountDirectory {
    fn resolve(&self, provider: &str, subject: &str) -> Option<AccountId> {
        let mut state = self.inner.lock().ok()?;
        let key = (provider.to_string(), subject.to_string());
        if let Some(id) = state.accounts.get(&key) {
            return Some(*id);
        }
        let id = AccountId(state.last_account_id.checked_add(1)?);
        state.last_account_id = id.0;
        state.accounts.insert(key, id);
        Some(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityError {
    /// No accepted identity on the request.
    Unauthenticated,
    /// The directory could not allocate or read a mapping.
    Unavailable,
}

pub fn valid_subject(subject: &str) -> bool {
    !subject.is_empty()
        && subject.len() <= MAX_SUBJECT_LEN
        && subject
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Resolves the caller's account. Until session verification exists
/// (M2-E01-T01), the only accepted identity is the trusted test header, and only
/// when the gateway was started with the trusted-test flag.
pub fn resolve_account(
    headers: &HeaderMap,
    trusted_test_identity: bool,
    directory: &dyn AccountDirectory,
) -> Result<AccountId, IdentityError> {
    if !trusted_test_identity {
        return Err(IdentityError::Unauthenticated);
    }
    let subject = headers
        .get(TEST_SUBJECT_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|s| valid_subject(s))
        .ok_or(IdentityError::Unauthenticated)?;
    directory
        .resolve(PROVIDER, subject)
        .ok_or(IdentityError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(subject: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(TEST_SUBJECT_HEADER, HeaderValue::from_str(subject).unwrap());
        h
    }

    #[test]
    fn mapping_is_stable_and_one_per_subject() {
        let dir = InMemoryAccountDirectory::new();
        let a = resolve_account(&headers("user-a"), true, &dir).unwrap();
        let b = resolve_account(&headers("user-b"), true, &dir).unwrap();
        assert_ne!(a, b);
        assert_eq!(resolve_account(&headers("user-a"), true, &dir).unwrap(), a);
        assert_eq!(dir.resolve(PROVIDER, "user-b"), Some(b));
    }

    #[test]
    fn header_is_ignored_unless_trusted_test_mode() {
        let dir = InMemoryAccountDirectory::new();
        assert_eq!(
            resolve_account(&headers("user-a"), false, &dir),
            Err(IdentityError::Unauthenticated)
        );
        assert_eq!(
            resolve_account(&HeaderMap::new(), true, &dir),
            Err(IdentityError::Unauthenticated)
        );
        assert_eq!(
            resolve_account(&headers("bad subject"), true, &dir),
            Err(IdentityError::Unauthenticated)
        );
    }
}
