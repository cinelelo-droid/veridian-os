//! bootcheck crate library surface.
//!
//! The `payloads` feature is enabled by init's dependency edge: it surfaces
//! the in-image test twin payloads (echo/shmem/console/shell) that init
//! keeps inside its own ELF image in the `.echo_srv.text`, `.shmem_srv.text`,
//! `.console_srv.text` and `.shell.text` link sections and copies into the
//! managed threads' vspaces at gauntlet time. The `bootcheck` driver binary
//! itself does not enable `payloads`, so `bootcheck.elf` stays identical to
//! the wave-a-c1 skeleton.
#![no_std]

#[cfg(feature = "payloads")]
pub mod payload_common;
#[cfg(feature = "payloads")]
pub mod payload_console;
#[cfg(feature = "payloads")]
pub mod payload_echo;
#[cfg(feature = "payloads")]
pub mod payload_shmem;
#[cfg(feature = "payloads")]
pub mod payload_shell;
