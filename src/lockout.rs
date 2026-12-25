//! Lockout after failed sign-ins (concept multiple newsletters 9.4, values like thermoctl-fleet):
//! per address 5 failures within 15 minutes → locked for 15 minutes, per account 50 within 24 hours → 60 minutes.
//! Kept in memory: every replica counts for itself (one by default), a restart lifts the lockouts. When the standby
//! takes over (preferred node failed or is back, Swarm with `app-bevorzugt` and `app`), the sign-in counters start
//! over, because the other instance does not know them. With several replicas the TLS proxy limits the rate
//! (deploy/proxy/nginx.conf.example, rate limit for the sign-in); there is no shared counter in the database.

use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub struct Rule {
    max_failures: usize,
    window_min: i64,
    lockout_min: i64,
}

pub const ADDRESS: Rule = Rule {
    max_failures: 5,
    window_min: 15,
    lockout_min: 15,
};

pub const ACCOUNT: Rule = Rule {
    max_failures: 50,
    window_min: 24 * 60,
    lockout_min: 60,
};

#[derive(Default)]
struct Entry {
    failures: Vec<DateTime<Utc>>,
    locked_until: Option<DateTime<Utc>>,
    /// Being checked right now: counts like a failure, otherwise simultaneous requests would slip past the lockout.
    pending: usize,
}

/// A running attempt; dropping it frees the slot again.
pub struct Attempt<'a> {
    lockouts: &'a Lockouts,
    keys: Vec<String>,
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        let mut m = self.lockouts.0.lock().unwrap_or_else(|e| e.into_inner());
        for k in &self.keys {
            if let Some(e) = m.get_mut(k) {
                e.pending = e.pending.saturating_sub(1);
            }
        }
    }
}

#[derive(Default)]
pub struct Lockouts(Mutex<HashMap<String, Entry>>);

impl Lockouts {
    /// End of the current lockout, if there is one.
    pub fn locked_until(&self, key: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.get(key)?.locked_until.filter(|until| *until > now)
    }

    /// Reserves one attempt per key before the check. `Err(index)`: failures and pending checks have already
    /// reached the limit of that key.
    pub fn attempt(&self, keys: &[(&str, Rule)], now: DateTime<Utc>) -> Result<Attempt<'_>, usize> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for (i, (k, rule)) in keys.iter().enumerate() {
            let full = m.get(*k).is_some_and(|e| {
                let counted = e
                    .failures
                    .iter()
                    .filter(|t| now - **t < Duration::minutes(rule.window_min))
                    .count();
                counted + e.pending >= rule.max_failures
            });
            if full {
                return Err(i);
            }
        }
        for (k, _) in keys {
            m.entry(k.to_string()).or_default().pending += 1;
        }
        Ok(Attempt {
            lockouts: self,
            keys: keys.iter().map(|(k, _)| k.to_string()).collect(),
        })
    }

    /// Counts a failure. `Some(end)` exactly when this failure triggered the lockout.
    pub fn record_failure(
        &self,
        key: &str,
        rule: Rule,
        now: DateTime<Utc>,
    ) -> Option<DateTime<Utc>> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() > 10_000 {
            m.retain(|_, e| {
                e.pending > 0
                    || e.locked_until.is_some_and(|until| until > now)
                    || e.failures
                        .last()
                        .is_some_and(|t| now - *t < Duration::hours(24))
            });
        }
        let e = m.entry(key.to_string()).or_default();
        e.failures
            .retain(|t| now - *t < Duration::minutes(rule.window_min));
        e.failures.push(now);
        if e.failures.len() < rule.max_failures {
            return None;
        }
        e.failures.clear();
        let until = now + Duration::minutes(rule.lockout_min);
        e.locked_until = Some(until);
        Some(until)
    }
}
