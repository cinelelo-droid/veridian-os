//! High-level IPC abstractions for VeridianOS
use crate::types::MessageRegisters;

pub const OP_REGISTER: u64 = 1;
pub const OP_LOOKUP: u64 = 2;
pub const OP_PROCESS: u64 = 3;
/// registry-lease (Track U wave C): pm's death report to the
/// registry — `words[1]` carries a tid the caller believes dead. The
/// tid is a hint, never trusted: the registry re-proves death with
/// its own liveness probe before any lease under it falls, so a
/// live tid earns a typed refusal and a badged caller is refused
/// like REGISTER's class gate. The op mutates only rows whose lease
/// owner the probe independently proves dead.
pub const OP_NOTIFY_EXIT: u64 = 4;

/// e2e-shell-lifecycle (F-E2E-SH-1): the shared confirmed-dead
/// oracle — `words[1]` names a tid the caller believes dead. Doors
/// and providers whose leases die with their holder (the pm door's
/// bound epoch, the vfs/tmpfs session tables) consult this op
/// because their own cspace holds no cross-root liveness authority:
/// the registry's init-minted `REGISTRY_PROBE_TCB_SLOT` bind is the
/// only oracle that survives the rights ceiling. Reply status: 0 =
/// proven dead (the caller may reap the lease it names), 7
/// (LEASE_OWNER_LIVE) = live or unproven — callers keep the lease on
/// any non-zero word. Caller class: the sender must own a live
/// registry row (the published services — pm/vfs/tmpfs/console — are
/// exactly the domains holding foreign-owned leases); a badged
/// mint or an anonymous badge-0 caller is refused NOTIFY_DENIED.
/// The probe re-proves death registry-side on every call — a caller
/// hint is never trusted.
pub const OP_PROBE_DEATH: u64 = 5;

/// door2-r1-corr (F-R-DOOR2-REV1-1): optional REGISTER extension
/// word — `words[5]`, valid when the declared `info.length >= 6`,
/// claims a resolve scope for the registered row. A nonzero scope
/// (value `REGISTER_SCOPE_BOOT_CLASS`) restricts the row's LOOKUP
/// mint to badge-0 callers: the registry endpoint's badge is
/// kernel-written on delivery (spawned programs always arrive at
/// `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE` and, without GRANT on
/// their copy, cannot remint it away), so the scope check is a
/// caller-class authentication bound to the sender's door, not a
/// caller-asserted field. Absent word ⇒ unscoped row, resolvable
/// by every caller class as before.
pub const REGISTER_SCOPE_BOOT_CLASS: u64 = 1;

/// registry-tidpin (the REVIEW-DOOR2-R1 deferred residual): REGISTER's
/// second optional extension — `words[6..8]`, valid when the declared
/// `info.length >= 8` AND the scope word is nonzero, carry a 16-byte
/// NUL-padded UTF-8 service name: the row's *resolve member*. A
/// membered scoped row's LOOKUP mint resolves only for the registrar's
/// own kernel-written `sender_tid` or the owner tid of the live row
/// the member name resolves to (the member domain's own REGISTER
/// supplies the tid→name binding — REVIEW-DOOR2-R1's deferred
/// mechanism). The badge-0 class gate still runs first: a member pin
/// narrows the boot-class bound, never widens past it. Absent/zero
/// member ⇒ the boot-class scope stands (every badge-0 caller).
pub const REGISTER_MEMBER_NAME_BYTES: usize = 16;

/// A fixed 32-byte name string array.
#[derive(Copy, Clone)]
pub struct ServiceName(pub [u8; 32]);

impl ServiceName {
    pub fn from_str(s: &str) -> Self {
        let mut name = [0u8; 32];
        let bytes = s.as_bytes();
        // a-ulib-corr (F-ULIB-1-7): a name longer than the 32-byte
        // wire field must never truncate silently onto another
        // service's row — refuse it at construction instead of
        // encoding a name the registry can never mean.
        assert!(
            bytes.len() <= 32,
            "ServiceName exceeds the 32-byte wire field"
        );
        name[..bytes.len()].copy_from_slice(bytes);
        Self(name)
    }

    pub fn to_str(&self) -> &str {
        let len = self.0.iter().position(|&c| c == 0).unwrap_or(32);
        core::str::from_utf8(&self.0[..len]).unwrap_or("")
    }

    /// A-V1-5/6 (a-v1-corr): the wire-name bound — a name field must
    /// be nonempty, NUL-padded (every byte after the first NUL is 0,
    /// so crafted interior-NUL names `a\0x`/`a\0y` can never truncate
    /// onto `a`'s row), and the pre-NUL prefix must be UTF-8 (the
    /// `to_str` convention). In-tree authored names
    /// (`ServiceName::from_str`) always pass — this only refuses
    /// raw-wire shapes no designed caller can produce.
    pub fn is_wire_formed(&self) -> bool {
        let len = self.0.iter().position(|&b| b == 0).unwrap_or(32);
        if len == 0 || !self.0[len..].iter().all(|&b| b == 0) {
            return false;
        }
        core::str::from_utf8(&self.0[..len]).is_ok()
    }

    /// registry-tidpin: the name as the REGISTER member field's two
    /// words (`words[6..8]`, `REGISTER_MEMBER_NAME_BYTES` = 16).
    /// `None` when the name does not fit — a >16-byte member name has
    /// no encoding and must be refused at the registrar, never
    /// truncated silently onto another row's name.
    pub fn member_words(&self) -> Option<[u64; 2]> {
        let len = self.0.iter().position(|&b| b == 0).unwrap_or(32);
        if len > REGISTER_MEMBER_NAME_BYTES {
            return None;
        }
        let mut words = [0u64; 2];
        for i in 0..2 {
            let mut buf = [0u8; 8];
            buf.copy_from_slice(&self.0[i * 8..i * 8 + 8]);
            words[i] = u64::from_le_bytes(buf);
        }
        Some(words)
    }

    pub fn into_words(&self) -> [u64; 4] {
        let mut words = [0u64; 4];
        for i in 0..4 {
            let start = i * 8;
            let mut buf = [0u8; 8];
            buf.copy_from_slice(&self.0[start..start + 8]);
            words[i] = u64::from_le_bytes(buf);
        }
        words
    }

    pub fn from_words(words: &[u64]) -> Self {
        let mut name = [0u8; 32];
        for i in 0..4 {
            if i < words.len() {
                let bytes = words[i].to_le_bytes();
                let start = i * 8;
                name[start..start + 8].copy_from_slice(&bytes);
            }
        }
        Self(name)
    }
}

pub struct RegisterRequest {
    pub name: ServiceName,
}

impl RegisterRequest {
    pub fn from_message(msg: &MessageRegisters) -> Option<Self> {
        if msg.words[0] != OP_REGISTER {
            return None;
        }
        // A-V1-5: the declared length must cover the 4 name words —
        // a short delivery can no longer read stale-word garbage as
        // a name (or truncate-collide onto a registered row).
        if msg.info.length < 5 {
            return None;
        }
        let name = ServiceName::from_words(&msg.words[1..5]);
        // A-V1-6: interior-NUL / non-UTF-8 wire names refuse at the
        // decoder, upstream of the register arm.
        if !name.is_wire_formed() {
            return None;
        }
        Some(Self { name })
    }

    pub fn into_message(self, label: u64) -> MessageRegisters {
        let mut msg = MessageRegisters::empty();
        msg.words[0] = OP_REGISTER;
        let name_words = self.name.into_words();
        msg.words[1..5].copy_from_slice(&name_words);
        msg.info.label = label;
        msg.info.length = 5;
        msg
    }
}

pub struct LookupRequest {
    pub name: ServiceName,
}

impl LookupRequest {
    pub fn from_message(msg: &MessageRegisters) -> Option<Self> {
        if msg.words[0] != OP_LOOKUP {
            return None;
        }
        // A-V1-5/6: see RegisterRequest — same length bound, same
        // wire-name bound.
        if msg.info.length < 5 {
            return None;
        }
        let name = ServiceName::from_words(&msg.words[1..5]);
        if !name.is_wire_formed() {
            return None;
        }
        Some(Self { name })
    }

    pub fn into_message(self, label: u64) -> MessageRegisters {
        let mut msg = MessageRegisters::empty();
        msg.words[0] = OP_LOOKUP;
        let name_words = self.name.into_words();
        msg.words[1..5].copy_from_slice(&name_words);
        msg.info.label = label;
        msg.info.length = 5;
        msg
    }
}
