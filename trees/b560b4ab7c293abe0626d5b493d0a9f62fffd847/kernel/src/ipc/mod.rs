//! # Inter-Process Communication (IPC)
//!
//! Synchronous message-passing IPC inspired by seL4.
//!
//! ## Components
//!
//! - [`message`] — Message registers (up to 8 words)
//! - [`endpoint`] — Synchronous rendezvous endpoint

pub mod endpoint;
pub mod reply_wait;
pub mod message;
pub mod notification;
/// SEC-15 (lane15): reply-wait pairing primitives — both halves of the
/// caller↔server reply authority must move together.
pub mod reply_wait;
