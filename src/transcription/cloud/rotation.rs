//! The cursor survives settings reads and successive dictations. No lock is
//! held during HTTP; cooldown identities are hashes, never raw credentials.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use super::Profile;

#[derive(Default)]
pub(super) struct Pool {
    next: usize,
    cooling: HashMap<[u8; 32], Instant>,
}

impl Pool {
    pub(super) fn take(&mut self, keys: &[String], tried: &[usize], now: Instant) -> Option<usize> {
        let configured: Vec<_> = keys.iter().map(|key| digest(key)).collect();
        self.cooling
            .retain(|key, until| *until > now && configured.contains(key));
        for offset in 0..keys.len() {
            let index = (self.next + offset) % keys.len();
            if tried.contains(&index) || self.cooling.contains_key(&digest(&keys[index])) {
                continue;
            }
            self.next = (index + 1) % keys.len();
            return Some(index);
        }
        None
    }

    pub(super) fn cool(&mut self, key: &str, wait: Duration, now: Instant) {
        self.cooling.insert(digest(key), now + wait);
    }
}

fn digest(key: &str) -> [u8; 32] {
    Sha256::digest(key.as_bytes()).into()
}

static POOLS: LazyLock<Mutex<HashMap<[u8; 32], Pool>>> = LazyLock::new(Default::default);

fn identity(profile: &Profile) -> [u8; 32] {
    let mut hash = Sha256::new();
    for field in [&profile.id, &profile.endpoint] {
        hash.update(field.as_bytes());
        hash.update([0]);
    }
    hash.finalize().into()
}

pub(super) fn take(profile: &Profile, tried: &[usize]) -> Option<usize> {
    let mut pools = POOLS.lock().unwrap_or_else(|e| e.into_inner());
    let id = identity(profile);
    // Bound stale profiles after repeated editing of endpoints.
    if pools.len() >= super::MAX_PROFILES && !pools.contains_key(&id) {
        pools.clear();
    }
    pools
        .entry(id)
        .or_default()
        .take(&profile.api_keys, tried, Instant::now())
}

pub(super) fn cool(profile: &Profile, key: usize, wait: Duration) {
    POOLS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(identity(profile))
        .or_default()
        .cool(&profile.api_keys[key], wait, Instant::now());
}
