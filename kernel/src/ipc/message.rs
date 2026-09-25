//! # IPC Message Registers
//!
//! Message format for inter-process communication.
//! Up to 8 register-sized words for the fastpath.
//! Up to 3 capability transfers per message.

use crate::cap::capability::Capability;

/// Maximum number of capabilities that can be transferred per IPC message.
pub const MAX_EXTRA_CAPS: usize = 3;

/// IPC message metadata.
#[derive(Debug, Clone, Copy)]
pub struct MessageInfo {
    /// Application-defined message label (type/operation).
    pub label: u64,
    /// Number of data words in the message (0-8).
    pub length: usize,
    /// Number of capabilities being transferred (0-3).
    pub extra_caps: usize,
}

impl MessageInfo {
    pub const fn new(label: u64, length: usize) -> Self {
        Self {
            label,
            length,
            extra_caps: 0,
        }
    }

    pub const fn empty() -> Self {
        Self {
            label: 0,
            length: 0,
            extra_caps: 0,
        }
    }

    #[allow(dead_code)]
    pub const fn with_caps(label: u64, length: usize, extra_caps: usize) -> Self {
        Self {
            label,
            length,
            extra_caps,
        }
    }
}

/// Width of an IPC message payload in words.
pub const MAX_MSG_WORDS: usize = 8;

/// IPC message data — up to 8 words + up to 3 capability transfers.
#[derive(Debug, Clone)]
pub struct MessageRegisters {
    pub info: MessageInfo,
    pub words: [u64; MAX_MSG_WORDS],
    /// Badge stamped by the kernel from the sender's capability.
    pub badge: u64,
    /// Capabilities transferred with this message (resolved by the kernel).
    pub cap_transfer: [Option<Capability>; MAX_EXTRA_CAPS],
}

impl MessageRegisters {
    pub const fn empty() -> Self {
        Self {
            info: MessageInfo::empty(),
            words: [0; MAX_MSG_WORDS],
            badge: 0,
            cap_transfer: [None, None, None],
        }
    }

    /// Create a message with a single word.
    pub fn one_word(label: u64, word: u64) -> Self {
        let mut msg = Self::empty();
        msg.info = MessageInfo::new(label, 1);
        msg.words[0] = word;
        msg
    }
}
