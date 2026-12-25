//! D3_VFS v2 session table (A-U6-VFS — Track U.6).
//!
//! The multi-requester amendment replaces the DQ-28-9a single-requester
//! pin with a bounded per-tid table served by every D3_VFS provider:
//! `bind` at `D3_VFS_HELLO` (same-tid re-HELLO re-ACKs its own slot —
//! the v1 idempotent-resend rule), `find` gates every other op
//! (`no-session` on a miss), `release` at `D3_OP_CLOSE` (idempotent on
//! a dead epoch — a CLOSE with no bound session still ACKs because the
//! requested post-state holds). The pull cursor and the fd set live
//! per session: another session's traffic never lapses this one's
//! armed pull, and an op naming a handle the session did not open is
//! `bad-handle`.
//!
//! Pure data + logic, `no_std`, no IPC — both provider domains and the
//! host test suite mount the same file so the table's contract is the
//! contract's.

use crate::d3_contract::{
    D3_BULK_MAX, D3_VFS_ERR_SESSIONS_FULL, D3_VFS_ERR_TOO_MANY_FDS, D3_VFS_MAX_FDS,
    D3_VFS_MAX_SESSIONS,
};

/// One bound session: the owning `sender_tid`, the fd tokens it opened
/// (0 = empty slot), and its armed-pull cursor state (`pull_len == 0`
/// is "no pull armed" — a stream arms on a `D3_OP_CHUNK` reply and
/// lapses at DONE / a non-NEXT op / ERR / CLOSE).
#[derive(Clone, Copy)]
pub struct D3Session {
    /// Kernel-delivered `sender_tid` of the HELLO that bound this slot.
    pub tid: u64,
    /// Provider-opaque fd tokens this session opened (sessions own
    /// their handles — ops on a foreign token are `bad-handle`).
    pub fds: [u64; D3_VFS_MAX_FDS],
    /// corr-w25-shared (F-SHR-3): the session's own staged-pull byte
    /// bound — the provider's per-session stage size (in-tree
    /// `D3_BULK_MAX`; a provider mounting a smaller stage lowers the
    /// field at bind). `arm_pull` clamps to this bound, never to the
    /// wire's bulk band by name.
    pub pull_stage: u64,
    /// Staged-pull byte length armed on this session (0 = lapsed).
    pub pull_len: u64,
    /// Next byte offset the pull serves.
    pub pull_off: u64,
}

impl D3Session {
    const fn empty() -> Self {
        Self {
            tid: 0,
            fds: [0; D3_VFS_MAX_FDS],
            pull_stage: D3_BULK_MAX as u64,
            pull_len: 0,
            pull_off: 0,
        }
    }
}

/// The bounded session table — `D3_VFS_MAX_SESSIONS` slots.
pub struct D3SessionTable {
    /// Session slots; `None` = free.
    pub sessions: [Option<D3Session>; D3_VFS_MAX_SESSIONS],
}

impl D3SessionTable {
    /// All slots free.
    pub const fn new() -> Self {
        Self {
            sessions: [None; D3_VFS_MAX_SESSIONS],
        }
    }

    /// HELLO: bind `tid` to a session. A same-tid re-HELLO returns its
    /// existing slot (idempotent under resend — the v1 rule); a fresh
    /// tid takes the first free slot or `Err(D3_VFS_ERR_SESSIONS_FULL)`.
    pub fn bind(&mut self, tid: u64) -> Result<usize, u64> {
        if let Some(idx) = self.find(tid) {
            return Ok(idx);
        }
        for (i, s) in self.sessions.iter_mut().enumerate() {
            if s.is_none() {
                *s = Some(D3Session::empty());
                s.as_mut().unwrap().tid = tid;
                return Ok(i);
            }
        }
        Err(D3_VFS_ERR_SESSIONS_FULL)
    }

    /// The session slot bound to `tid`, if any.
    pub fn find(&self, tid: u64) -> Option<usize> {
        self.sessions
            .iter()
            .position(|s| matches!(s, Some(sess) if sess.tid == tid))
    }

    /// Number of bound sessions.
    pub fn bound(&self) -> usize {
        self.sessions.iter().filter(|s| s.is_some()).count()
    }

    /// The tid bound at slot `idx` (`None` on a free slot). The
    /// sweep's read surface is retired: cross-root bind probes
    /// require REVOKE authority to prove death, while this lookup
    /// proves nothing. A parked owner retains its lease until CLOSE.
    pub fn bound_tid(&self, idx: usize) -> Option<u64> {
        self.sessions.get(idx).and_then(|s| s.as_ref().map(|s| s.tid))
    }

    /// CLOSE: release the slot and return the session so the server can
    /// close the handles it still owns. `None` on a dead epoch — the
    /// caller still ACKs (idempotent teardown).
    pub fn release(&mut self, idx: usize) -> Option<D3Session> {
        self.sessions[idx].take()
    }

    /// True when the session recorded `fd` as one of its opens.
    pub fn owns_fd(&self, idx: usize, fd: u64) -> bool {
        match &self.sessions[idx] {
            Some(s) => s.fds.contains(&fd),
            None => false,
        }
    }

    /// Record a newly-opened fd on the session.
    /// `Err(D3_VFS_ERR_TOO_MANY_FDS)` when the session's fd table is full.
    pub fn add_fd(&mut self, idx: usize, fd: u64) -> Result<(), u64> {
        let Some(s) = &mut self.sessions[idx] else {
            return Err(D3_VFS_ERR_TOO_MANY_FDS);
        };
        for slot in s.fds.iter_mut() {
            if *slot == 0 {
                *slot = fd;
                return Ok(());
            }
        }
        Err(D3_VFS_ERR_TOO_MANY_FDS)
    }

    /// Remove a closed fd from the session's set.
    pub fn drop_fd(&mut self, idx: usize, fd: u64) {
        if let Some(s) = &mut self.sessions[idx] {
            for slot in s.fds.iter_mut() {
                if *slot == fd {
                    *slot = 0;
                    return;
                }
            }
        }
    }

    /// Arm the pull after a `D3_OP_CHUNK` reply: `len` staged bytes,
    /// clamped to the session's own stage bound (`pull_stage` — the
    /// provider's per-session stage, in-tree `D3_BULK_MAX`; a provider
    /// mounting a smaller stage lowers the field at bind, so an arm
    /// can never leave `pull_len` above the real stage). The serve
    /// side slices `stage[off..off + take]` with `take = min(8,
    /// pull_len - off)` trusting `pull_len ≤ pull_stage` — the
    /// a-d3-corr/F-D3-A-5 in-table convention, re-bound by
    /// corr-w25-shared/F-SHR-3 to the bound the session actually
    /// carries.
    pub fn arm_pull(&mut self, idx: usize, len: u64) {
        if let Some(s) = &mut self.sessions[idx] {
            s.pull_len = len.min(s.pull_stage);
            s.pull_off = 0;
        }
    }

    /// Lapse the session's armed pull — a non-NEXT op, an ERR, or
    /// teardown. A lapsed pull serves only `D3_OP_DONE`.
    pub fn lapse_pull(&mut self, idx: usize) {
        if let Some(s) = &mut self.sessions[idx] {
            s.pull_len = 0;
            s.pull_off = 0;
        }
    }

    /// Pull state for `D3_OP_NEXT`: `Some((off, len))` while staged
    /// bytes remain — the server serves `stage[off..off + take]` with
    /// `take = min(8, pull_len - off)`; `None` (or off ≥ len) means
    /// DONE. corr-w25-shared (F-SHR-3): the cursor advances by `take`,
    /// never a flat word — a non-8-aligned arm serves its tail as a
    /// partial word and `pull_off` lands exactly on `pull_len`, so no
    /// serve can reach stale stage bytes past the armed bound.
    pub fn pull_next(&mut self, idx: usize) -> Option<(u64, u64)> {
        self.pull_take(idx, 8)
    }

    /// `pull_next` with an explicit step — `D3_OP_NEXT_TAGGED` serves
    /// `take = min(D3_TAG_BYTES, pull_len - off)` bytes per word.
    pub fn pull_take(&mut self, idx: usize, max: u64) -> Option<(u64, u64)> {
        let s = self.sessions[idx].as_mut()?;
        if s.pull_off < s.pull_len {
            let off = s.pull_off;
            s.pull_off += max.min(s.pull_len - s.pull_off);
            Some((off, s.pull_len))
        } else {
            s.pull_len = 0;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::d3_contract::{D3_VFS_ERR_SESSIONS_FULL, D3_VFS_ERR_TOO_MANY_FDS};

    #[test]
    fn bind_idempotent_same_tid() {
        let mut t = D3SessionTable::new();
        let a = t.bind(7).unwrap();
        let b = t.bind(7).unwrap();
        assert_eq!(a, b, "same-tid re-HELLO re-binds its own slot");
        assert_eq!(t.bound(), 1);
    }

    #[test]
    fn sessions_full_refusal() {
        let mut t = D3SessionTable::new();
        for i in 0..D3_VFS_MAX_SESSIONS {
            t.bind(100 + i as u64).unwrap();
        }
        assert_eq!(t.bind(999), Err(D3_VFS_ERR_SESSIONS_FULL));
    }

    #[test]
    fn release_frees_slot() {
        let mut t = D3SessionTable::new();
        for i in 0..D3_VFS_MAX_SESSIONS {
            t.bind(100 + i as u64).unwrap();
        }
        let idx = t.find(101).unwrap();
        assert!(t.release(idx).is_some());
        assert_eq!(t.bind(999).unwrap(), idx, "released slot is reused");
    }

    #[test]
    fn fd_ownership_and_bound() {
        let mut t = D3SessionTable::new();
        let a = t.bind(1).unwrap();
        let b = t.bind(2).unwrap();
        t.add_fd(a, 33).unwrap();
        assert!(t.owns_fd(a, 33));
        assert!(!t.owns_fd(b, 33), "foreign fd is not owned");
        t.drop_fd(a, 33);
        assert!(!t.owns_fd(a, 33));
        for i in 0..D3_VFS_MAX_FDS {
            t.add_fd(b, 0x1000 + i as u64).unwrap();
        }
        assert_eq!(t.add_fd(b, 0xDEAD), Err(D3_VFS_ERR_TOO_MANY_FDS));
    }

    #[test]
    fn pull_arm_serve_lapse() {
        let mut t = D3SessionTable::new();
        let i = t.bind(1).unwrap();
        t.arm_pull(i, 16);
        assert_eq!(t.pull_next(i), Some((0, 16)));
        assert_eq!(t.pull_next(i), Some((8, 16)));
        assert_eq!(t.pull_next(i), None, "pull past len is DONE");
        t.arm_pull(i, 24);
        t.lapse_pull(i);
        assert_eq!(t.pull_next(i), None, "lapsed pull serves DONE");
    }
}
