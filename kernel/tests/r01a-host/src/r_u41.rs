//! U41 executes the native shell's production controller on a host backend.
//! Timing/exit/kill races, bounded job ownership, and typed failures are
//! behavioral tests in the imported module, not a mirrored implementation.

#[path = "../../../../shell/src/process.rs"]
mod process;
