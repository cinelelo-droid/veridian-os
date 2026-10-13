//! U49 bounded RUN/RUNV codec. The caller owns the HELLO-bound pm epoch
//! and must close it on every outcome, including an incomplete ARG stage.
//! A lost committing reply does not authorize a retry or invent a PID.

use veridian_shared::{
    spawn_contract as sc,
    syscall_abi::{SYS_ERR_IPC_TIMEOUT, is_lapse_word},
};

pub const CALL_US: u64 = 400_000;
pub const TOTAL_US: u64 = 5_000_000;
/// U51: the final tmpfs commit includes pm's bounded private ELF read
/// (30s), handle/epoch cleanup and loader work. Staging keeps its 5s bound.
pub const TMPFS_COMMIT_US: u64 = 35_000_000;

pub trait Transport {
    fn now_us(&mut self) -> u64;
    fn call(&mut self, ep: u64, words: &[u64; 8], timeout_us: u64) -> u64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    NotStarted,
    Possible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Malformed,
    Deadline,
    Transport,
    Clock,
    Protocol,
    Refused(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub reason: Reason,
    pub effect: Effect,
}

fn validate(name: &str, bare: bool, argv: &[&[u8]], envp: &[&[u8]]) -> bool {
    if name.is_empty()
        || name.len() > sc::SPAWN_MAX_NAME_BYTES
        || !name.bytes().all(|b| (0x20..=0x7e).contains(&b))
    {
        return false;
    }
    if bare {
        return true;
    }
    if argv.is_empty() || argv.len() > sc::SPAWN_ARGV_MAX || envp.len() > sc::SPAWN_ENVP_MAX {
        return false;
    }
    let mut field = [0; sc::SPAWN_ARG_FIELD_WORDS];
    argv.iter().all(|s| sc::spawn_entry_pack(s, &mut field))
        && envp.iter().all(|s| {
            sc::spawn_entry_pack(s, &mut field)
                && s.iter().position(|&b| b == b'=').is_some_and(|i| i > 0)
        })
}

/// Five seconds for staging after HELLO, clipped to a timed command's
/// existing deadline. Discovery, HELLO, cleanup and child waiting remain
/// the caller's responsibility. At most one header and sixteen ARG calls.
/// Only a tmpfs committing call gets a fresh 35s confirmation budget,
/// still clipped to outer_end; lost replies remain possible/no-retry.
pub fn run<T: Transport>(
    transport: &mut T,
    ep: u64,
    name: &str,
    tmpfs: bool,
    bare: bool,
    argv: &[&[u8]],
    envp: &[&[u8]],
    outer_end: Option<u64>,
) -> Result<u64, Failure> {
    let mut effect = Effect::NotStarted;
    let outcome = (|| {
        if !validate(name, bare, argv, envp) {
            return Err(Reason::Malformed);
        }
        let mut last = transport.now_us();
        let own_end = last.checked_add(TOTAL_US).ok_or(Reason::Clock)?;
        let end = outer_end.map_or(own_end, |limit| limit.min(own_end));
        let mut submit = |words: &[u64; 8], commits: bool| -> Result<u64, Reason> {
            let now = transport.now_us();
            if now < last {
                return Err(Reason::Clock);
            }
            last = now;
            let remaining = end
                .checked_sub(now)
                .filter(|&n| n != 0)
                .ok_or(Reason::Deadline)?;
            let timeout = if commits && tmpfs {
                let commit_end = now.checked_add(TMPFS_COMMIT_US).ok_or(Reason::Clock)?;
                let commit_end = outer_end.map_or(commit_end, |limit| limit.min(commit_end));
                commit_end
                    .checked_sub(now)
                    .filter(|&n| n != 0)
                    .ok_or(Reason::Deadline)?
            } else {
                remaining.min(CALL_US)
            };
            if commits {
                effect = Effect::Possible;
            }
            let reply = transport.call(ep, words, timeout);
            if is_lapse_word(reply) {
                return Err(if reply == SYS_ERR_IPC_TIMEOUT {
                    Reason::Deadline
                } else {
                    Reason::Transport
                });
            }
            let (class, payload) = sc::spawn_reply_split(reply);
            if class == sc::SPAWN_OP_ERR {
                // The published pm ERR arms refuse before creating a child.
                effect = Effect::NotStarted;
                return Err(Reason::Refused(payload));
            }
            if class != sc::SPAWN_OP_ACK {
                return Err(Reason::Protocol);
            }
            Ok(payload)
        };
        let op = match (tmpfs, bare) {
            (false, true) => sc::SPAWN_OP_RUN,
            (false, false) => sc::SPAWN_OP_RUNV,
            (true, true) => sc::SPAWN_OP_RUN_TMP,
            (true, false) => sc::SPAWN_OP_RUN_TMPV,
        };
        let mut words = [0u64; 8];
        words[0] = op;
        for (i, &byte) in name.as_bytes().iter().enumerate() {
            words[1 + i / 8] |= (byte as u64) << (8 * (i % 8));
        }
        if bare {
            let pid = submit(&words, true)?;
            return if pid != 0 {
                Ok(pid)
            } else {
                Err(Reason::Protocol)
            };
        }
        words[5] = argv.len() as u64;
        words[6] = envp.len() as u64;
        let total = argv.len() + envp.len();
        if submit(&words, false)? != total as u64 {
            return Err(Reason::Protocol);
        }
        for (sequence, text) in argv.iter().chain(envp.iter()).enumerate() {
            let mut field = [0; sc::SPAWN_ARG_FIELD_WORDS];
            // Already validated before the first IPC.
            sc::spawn_entry_pack(text, &mut field);
            words = [
                sc::SPAWN_OP_ARG,
                sequence as u64,
                field[0],
                field[1],
                field[2],
                field[3],
                0,
                0,
            ];
            let commits = sequence + 1 == total;
            let payload = submit(&words, commits)?;
            if commits {
                return if payload != 0 {
                    Ok(payload)
                } else {
                    Err(Reason::Protocol)
                };
            }
            if payload != (sequence + 1) as u64 {
                return Err(Reason::Protocol);
            }
        }
        Err(Reason::Protocol)
    })();
    outcome.map_err(|reason| Failure { reason, effect })
}
