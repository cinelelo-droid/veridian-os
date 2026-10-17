//! One admitted mutation at a time, retained through completion consumption.
//! Mutations are never coalesced, overwritten, cancelled or automatically retried.
use crate::document::MAX;
use core::{
    cell::UnsafeCell,
    sync::atomic::{AtomicBool, Ordering},
};
use userland_rt::{removal, writer};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Save,
    Remove,
    Copy(crate::file_copy::Source),
}
#[derive(Clone, Copy)]
pub struct Request {
    pub token: usize,
    pub kind: Kind,
    pub name: [u8; 32],
    pub revision: u64,
    pub len: usize,
    pub bytes: [u8; MAX],
}
impl Request {
    const EMPTY: Self = Self {
        token: 0,
        kind: Kind::Save,
        name: [0; 32],
        revision: 0,
        len: 0,
        bytes: [0; MAX],
    };
}
#[derive(Clone, Copy)]
pub enum Outcome {
    Saved(u64),
    SaveFailed(writer::Failure),
    Removed,
    RemoveFailed(removal::Failure),
    Copied(u64),
    CopyFailed(crate::file_copy::Failure),
}
#[derive(Clone, Copy)]
pub struct Completion {
    pub token: usize,
    pub kind: Kind,
    pub name: [u8; 32],
    pub revision: u64,
    pub outcome: Outcome,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Busy,
    TooLarge,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Pending,
    Running,
    Complete,
}
struct State {
    request: Request,
    phase: Phase,
    result: Option<Completion>,
}
pub struct Channel {
    held: AtomicBool,
    state: UnsafeCell<State>,
}
// SAFETY: every state access is serialized by the same nonblocking copy-only lease.
unsafe impl Sync for Channel {}
impl Channel {
    pub const fn new() -> Self {
        Self {
            held: AtomicBool::new(false),
            state: UnsafeCell::new(State {
                request: Request::EMPTY,
                phase: Phase::Idle,
                result: None,
            }),
        }
    }
    fn with<T>(&self, operation: impl FnOnce(&mut State) -> T) -> Result<T, Refusal> {
        if self.held.swap(true, Ordering::Acquire) {
            return Err(Refusal::Busy);
        }
        // SAFETY: exclusive lease; no reference to state escapes.
        let result = operation(unsafe { &mut *self.state.get() });
        self.held.store(false, Ordering::Release);
        Ok(result)
    }
    /// Copy directly into the resident job; no 1KiB temporary on provider stacks.
    #[inline(never)]
    pub fn submit(
        &self,
        kind: Kind,
        name: [u8; 32],
        revision: u64,
        bytes: &[u8],
    ) -> Result<usize, Refusal> {
        if bytes.len() > MAX {
            return Err(Refusal::TooLarge);
        }
        self.with(|s| {
            if s.phase != Phase::Idle {
                return Err(Refusal::Busy);
            }
            s.request.token = s.request.token.wrapping_add(1).max(1);
            s.request.kind = kind;
            s.request.name = name;
            s.request.revision = revision;
            s.request.len = bytes.len();
            s.request.bytes[..bytes.len()].copy_from_slice(bytes);
            s.phase = Phase::Pending;
            Ok(s.request.token)
        })?
    }
    pub fn take_request(&self) -> Result<Option<Request>, Refusal> {
        self.with(|s| {
            if s.phase == Phase::Pending {
                s.phase = Phase::Running;
                Some(s.request)
            } else {
                None
            }
        })
    }
    pub fn publish(&self, completion: Completion) -> Result<bool, Refusal> {
        self.with(|s| {
            if s.phase != Phase::Running
                || s.request.token != completion.token
                || s.request.kind != completion.kind
                || s.request.name != completion.name
                || s.request.revision != completion.revision
            {
                return false;
            }
            let coherent = match (completion.kind, completion.outcome) {
                (Kind::Copy(source), Outcome::Copied(bytes)) => bytes == source.size,
                (Kind::Copy(_), Outcome::CopyFailed(_)) => true,
                (Kind::Save, Outcome::Saved(bytes)) => bytes == s.request.len as u64,
                (Kind::Save, Outcome::SaveFailed(_))
                | (Kind::Remove, Outcome::Removed | Outcome::RemoveFailed(_)) => true,
                _ => false,
            };
            if !coherent {
                return false;
            }
            s.result = Some(completion);
            s.phase = Phase::Complete;
            true
        })
    }
    pub fn take_completion(&self) -> Option<Completion> {
        self.with(|s| {
            if s.phase == Phase::Complete {
                s.phase = Phase::Idle;
                s.result.take()
            } else {
                None
            }
        })
        .ok()
        .flatten()
    }
}
pub static CHANNEL: Channel = Channel::new();
