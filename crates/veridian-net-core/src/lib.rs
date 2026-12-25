//! netd's protocol half, kept free of syscalls so it is host testable.
//!
//! * [`stack`]: smoltcp interface plus the per-client session table and the
//!   `shared::netd_contract` op dispatcher;
//! * [`http`]: URL and HTTP/1.x response-head parsing for client programs.
//!
//! Lane-19 carried hand-written ARP/IPv4/ICMP/UDP/DHCP parsers and no TCP.
//! They are replaced by smoltcp (pinned `=0.14.0`, no alloc) because a TCP
//! client needs retransmission, window and close handling that is well
//! covered upstream, and one stack is easier to reason about than two.

#![no_std]
#![forbid(unsafe_code)]

pub mod http;
#[cfg(feature = "stack")]
pub mod stack;
