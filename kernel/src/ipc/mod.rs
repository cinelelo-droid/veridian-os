//! # Inter-Process Communication (IPC)
//!
//! Synchronous message-passing IPC inspired by seL4.
//!
//! ## Components
//!
//! - [`message`] — Message registers (up to 8 words)
//! - [`endpoint`] — Synchronous rendezvous endpoint
//! - [`buffer`] — Per-TCB IPC buffer (IPC-FASE1)

pub mod buffer;
pub mod endpoint;
pub mod message;
pub mod notification;
