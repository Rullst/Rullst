//! Process-bound HMAC-SHA256 approval tokens for Studio SQL execution.
//!
//! Natural-language drafts are never executed directly: `/studio/sql/draft`
//! signs the validated normalized SQL statement with a time-limited token, and
//! `/studio/sql/execute` verifies that token in constant time before running
//! the statement.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use rand::{TryRng as _, rngs::SysRng};
use sha2::Sha256;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;

const APPROVAL_DOMAIN: &[u8] = b"rullst.studio.nl-sql-approval.v1";
const KEY_BYTES: usize = 32;

/// Maximum lifetime of a drafted SQL approval token (10 minutes).
pub(crate) const APPROVAL_TTL_SECS: u64 = 600;

#[derive(Clone)]
pub(crate) struct ApprovalSigner {
    key: Arc<[u8; KEY_BYTES]>,
}

impl ApprovalSigner {
    pub(crate) fn new() -> Result<Self, crate::StudioBuildError> {
        let mut key = [0_u8; KEY_BYTES];
        SysRng
            .try_fill_bytes(&mut key)
            .map_err(|_| crate::StudioBuildError::RandomnessUnavailable)?;
        Ok(Self { key: Arc::new(key) })
    }

    #[cfg(test)]
    pub(crate) fn from_key(key: [u8; KEY_BYTES]) -> Self {
        Self { key: Arc::new(key) }
    }

    pub(crate) fn sign(&self, normalized_sql: &str) -> Result<String, &'static str> {
        let now = unix_now_secs()?;
        self.sign_at(normalized_sql, now)
    }

    pub(crate) fn sign_at(
        &self,
        normalized_sql: &str,
        issued_at_secs: u64,
    ) -> Result<String, &'static str> {
        let mac = self.build_mac(normalized_sql, issued_at_secs)?;
        let tag = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        Ok(format!("{issued_at_secs}.{tag}"))
    }

    pub(crate) fn verify(&self, normalized_sql: &str, token: &str) -> bool {
        let Ok(now) = unix_now_secs() else {
            return false;
        };
        self.verify_at(normalized_sql, token, now)
    }

    pub(crate) fn verify_at(&self, normalized_sql: &str, token: &str, now_secs: u64) -> bool {
        let Some((ts_str, sig_str)) = token.split_once('.') else {
            return false;
        };
        let Ok(issued_at) = ts_str.parse::<u64>() else {
            return false;
        };
        if now_secs < issued_at || now_secs - issued_at > APPROVAL_TTL_SECS {
            return false;
        }
        let Ok(signature) = URL_SAFE_NO_PAD.decode(sig_str) else {
            return false;
        };
        if signature.len() != KEY_BYTES {
            return false;
        }
        let Ok(mac) = self.build_mac(normalized_sql, issued_at) else {
            return false;
        };
        mac.verify_slice(&signature).is_ok()
    }

    fn build_mac(
        &self,
        normalized_sql: &str,
        issued_at_secs: u64,
    ) -> Result<HmacSha256, &'static str> {
        let mut mac =
            HmacSha256::new_from_slice(&self.key[..]).map_err(|_| "approval key invalid")?;
        mac.update(APPROVAL_DOMAIN);
        mac.update(&issued_at_secs.to_be_bytes());
        mac.update(&(normalized_sql.len() as u64).to_be_bytes());
        mac.update(normalized_sql.as_bytes());
        Ok(mac)
    }
}

fn unix_now_secs() -> Result<u64, &'static str> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| "system clock is before UNIX_EPOCH")
}
