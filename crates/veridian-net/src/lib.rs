//! # veridian-net — the VeridianOS IPv4 stack (net-e1)
//!
//! A `no_std`, allocation-free IPv4 stack: Ethernet, ARP, IPv4, ICMP
//! echo, UDP, TCP (explicit state machine), DHCPv4 client and a DNS
//! client over UDP. Every table and buffer is a fixed slab bounded by
//! [`limits`]; every parser is total and fail-closed; all time is a
//! caller-injected `u64` (milliseconds) so host tests drive
//! retransmissions and timeouts deterministically.
//!
//! The stack is a pure state machine: frames in through
//! [`iface::Iface::recv_frame`], frames out through
//! [`iface::FrameSink`], signals out through [`iface::EventSink`], and
//! timers through [`iface::Iface::poll`]. It never touches hardware —
//! the net service (virtio-net driver domain) owns the device and
//! shovels frames.
//!
//! Profile and limitations: `docs/net/NET-PROFILE.md` (MTU 1500, no
//! IPv4 reassembly, strictly in-order TCP receive, no SACK/scaling/
//! timestamps, DNS A-only ≤512 bytes, DHCPv4 bounded FSM).

#![no_std]

pub mod arp;
pub mod checksum;
pub mod dhcp;
pub mod dns;
pub mod icmp;
pub mod iface;
pub mod limits;
pub mod tcp;
pub mod udp;
pub mod wire;

pub use iface::{
    broadcast_of, mask_is_contiguous, ClosedReason, DropCounters, Event, EventSink, FrameSink,
    Iface, IpCfg, SendStatus,
};
pub use tcp::{ConnSnapshot, TcpError, TcpState};
pub use udp::UdpError;
pub use wire::WireError;
