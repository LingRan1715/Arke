// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! A short-lived delivery ID for each IPC request. Ownership comes from the pipe token,
//! never from this envelope. The server serializes deliveries on one worker.

use std::collections::VecDeque;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::instance::{Request, decode, encode};

const MAGIC: &[u8; 4] = b"LMN\x01";
pub(super) const HEADER: usize = 4 + 16 + 8;
const MAX_AGE: u64 = 120_000;
const CAPACITY: usize = 1024;

fn millis() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis()
        .try_into()
        .ok()
}

fn envelope(req: &Request, id: u128, deadline: u64) -> Vec<u8> {
    let mut bytes = Vec::from(MAGIC.as_slice());
    bytes.extend(id.to_le_bytes());
    bytes.extend(deadline.to_le_bytes());
    bytes.extend(encode(req));
    bytes
}

pub(super) fn wrap(req: &Request, timeout: Duration) -> Option<Vec<u8>> {
    // SAFETY: generates a new value, takes no pointers and does not need an apartment.
    let id = unsafe { windows::Win32::System::Com::CoCreateGuid() }.ok()?;
    let budget = u64::try_from(timeout.as_millis()).ok()?.min(MAX_AGE);
    Some(envelope(req, id.to_u128(), millis()?.checked_add(budget)?))
}

#[derive(Default)]
pub(super) struct Inbox(VecDeque<(u128, u64)>);

impl Inbox {
    pub(super) fn read(&mut self, bytes: &[u8]) -> Option<Request> {
        self.read_at(bytes, millis()?)
    }

    fn read_at(&mut self, bytes: &[u8], now: u64) -> Option<Request> {
        let body = bytes.strip_prefix(MAGIC)?;
        let id = u128::from_le_bytes(body.get(..16)?.try_into().ok()?);
        let expires = u64::from_le_bytes(body.get(16..24)?.try_into().ok()?);
        if id == 0 || expires <= now || expires - now > MAX_AGE {
            return None;
        }
        self.0.retain(|&(_, end)| end > now);
        // Never evict a live request while its ID could be replayed.
        if self.0.len() >= CAPACITY || self.0.iter().any(|&(seen, _)| seen == id) {
            return None;
        }
        let mut req = decode(body.get(24..)?)?;
        if let Request::Select { deadline, .. } = &mut req {
            // A queued selection has only the remaining client budget. Waiting
            // for the GUI or a listing never gives it a fresh timeout.
            *deadline =
                Some(std::time::Instant::now().checked_add(Duration::from_millis(expires - now))?);
        }
        self.0.push_back((id, expires));
        Some(req)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_truncated_expired_and_repeated_requests_do_not_reach_the_handler() {
        let mut inbox = Inbox::default();
        let valid = envelope(&Request::Quit, 42, 105);
        for n in 0..HEADER {
            assert!(inbox.read_at(&valid[..n], 100).is_none());
        }
        let mut unknown = valid.clone();
        unknown[3] = 0;
        assert!(inbox.read_at(&unknown, 100).is_none());
        assert!(inbox.read_at(&encode(&Request::Quit), 100).is_none());
        assert!(inbox.read_at(&valid, 105).is_none());
        assert!(
            inbox
                .read_at(&envelope(&Request::Quit, 42, u64::MAX), 100)
                .is_none()
        );
        assert!(matches!(inbox.read_at(&valid, 100), Some(Request::Quit)));
        assert!(inbox.read_at(&valid, 101).is_none());
        assert!(
            inbox
                .read_at(&envelope(&Request::Search("二".into()), 42, 107), 102)
                .is_none()
        );
        assert!(
            matches!(inbox.read_at(&envelope(&Request::Search("二".into()), 43, 108), 103), Some(Request::Search(s)) if s == "二")
        );
    }

    #[test]
    fn forwarding_a_selection_does_not_renew_its_deadline() {
        let req = Request::select(r"C:\one".into(), vec![r"C:\one\a.txt".into()]);
        let wire = envelope(&req, 9, 30_000);
        let mut inbox = Inbox::default();
        let Some(Request::Select {
            deadline: Some(end),
            ..
        }) = inbox.read_at(&wire, 29_970)
        else {
            panic!("expected an admitted selection")
        };
        assert!(
            end.saturating_duration_since(std::time::Instant::now()) <= Duration::from_millis(30)
        );
        assert!(inbox.read_at(&wire, 29_971).is_none());
        assert!(inbox.read_at(&wire, 30_000).is_none());
    }

    #[test]
    fn admission_is_bounded_and_recovers_after_timeout() {
        let mut inbox = Inbox::default();
        for n in 1..=CAPACITY as u128 {
            assert!(inbox.read_at(&envelope(&Request::Quit, n, 42), 1).is_some());
        }
        let pending = envelope(&Request::Quit, 5000, 60);
        assert!(inbox.read_at(&pending, 2).is_none());
        assert!(inbox.read_at(&pending, 43).is_some());
    }
}
