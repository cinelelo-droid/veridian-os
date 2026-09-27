//! bootcheck crate library surface.
//!
//! The in-image test twin payloads (echo/shmem/console/shell) link into
//! `bootcheck.elf`'s `.echo_srv.text`/`.shmem_srv.text`/`.console_srv.text`/
//! `.shell.text` sections; the gauntlet stages them into managed threads'
//! vspaces at leg time (init kept the same twins inside its own image
//! before wave-a-c3 — see `docs/tracku/WAVE-A-C2.md`).
#![no_std]

pub mod payload_common;
pub mod payload_console;
pub mod payload_echo;
pub mod payload_shmem;
pub mod payload_shell;
