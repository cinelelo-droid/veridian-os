//! High-level IPC abstractions for VeridianOS
use crate::types::MessageRegisters;

pub const OP_REGISTER: u64 = 1;
pub const OP_LOOKUP: u64 = 2;
pub const OP_PROCESS: u64 = 3;
/// Lane-07 lifecycle: remove a name binding. Authorized senders only —
/// the registering thread (kernel-delivered `sender_tid` equals the
/// recorded owner) or a supervisor-badged endpoint cap
/// (`veridian_shared::syscall_abi::REGISTRY_SUPERVISOR_BADGE`).
pub const OP_DEREGISTER: u64 = 4;

/// A fixed 32-byte name string array.
#[derive(Copy, Clone)]
pub struct ServiceName(pub [u8; 32]);

impl ServiceName {
    pub fn from_str(s: &str) -> Self {
        let mut name = [0u8; 32];
        let bytes = s.as_bytes();
        let len = core::cmp::min(bytes.len(), 32);
        name[..len].copy_from_slice(&bytes[..len]);
        Self(name)
    }

    pub fn to_str(&self) -> &str {
        let len = self.0.iter().position(|&c| c == 0).unwrap_or(32);
        core::str::from_utf8(&self.0[..len]).unwrap_or("")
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
        Some(Self {
            name: ServiceName::from_words(&msg.words[1..5]),
        })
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
        Some(Self {
            name: ServiceName::from_words(&msg.words[1..5]),
        })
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

/// Lane-07 lifecycle: name-only request body shared with lookups —
/// the deregistered binding is selected by (name), authorized by
/// (sender_tid, badge) on the receive side.
pub struct DeregisterRequest {
    pub name: ServiceName,
}

impl DeregisterRequest {
    pub fn from_message(msg: &MessageRegisters) -> Option<Self> {
        if msg.words[0] != OP_DEREGISTER {
            return None;
        }
        Some(Self {
            name: ServiceName::from_words(&msg.words[1..5]),
        })
    }

    pub fn into_message(self, label: u64) -> MessageRegisters {
        let mut msg = MessageRegisters::empty();
        msg.words[0] = OP_DEREGISTER;
        let name_words = self.name.into_words();
        msg.words[1..5].copy_from_slice(&name_words);
        msg.info.label = label;
        msg.info.length = 5;
        msg
    }
}
