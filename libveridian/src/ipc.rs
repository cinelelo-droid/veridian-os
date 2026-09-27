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
