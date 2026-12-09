//! # INV-SYM provider parity (`parity`)
//!
//! ARCH-DECISION-3 **R-LDD-7** step 2 and **CRIT-DECAY (d)**:
//!
//! > "A native provider is **authorised** for `F` iff its `F-CONF`
//! > verdict table is identical to the LDD provider's (timing rows
//! > excluded)."
//!
//! `conformance/blk` produces the verdict table for one provider at a
//! time; nothing in the tree compares two providers' tables. This crate
//! is that comparison, written once and function-agnostic so a second
//! function (`net`, `proc`, …) needs a `F-CONF` suite and no new tooling.
//!
//! ## What it does and does not decide
//!
//! * **Does**: parse two `*-CONF` verdict tables fail-closed
//!   ([`table::parse`]), require the same suite banner, and decide
//!   whether every case carries the same verdict class, with
//!   timing-class rows exempt and their exemption *counted*
//!   ([`compare::compare`]).
//! * **Does not**: run a suite, drive a provider, know which provider is
//!   native and which is the driver-domain, or authorise a migration.
//!   The verdict is evidence for the architect's ruling under R-LDD-7
//!   step 2 — `IDENTICAL` is a precondition, never an authorisation.
//!
//! ## Blindness (why this is a symmetry test)
//!
//! The two arguments are positional (`first`, `second`), never labelled
//! as "reference" and "candidate": swapping them mirrors the report and
//! cannot change the verdict. A checker that privileged one side would
//! let a provider drift into being the standard by accident.
//!
//! ## Usage
//!
//! ```text
//! cargo run --manifest-path conformance/parity/Cargo.toml -- \
//!     conformance/blk/expected/loopback-host.txt \
//!     conformance/blk/expected/native-tcg.txt
//! ```
//!
//! Exit codes: `0` identical, `1` divergent (findings on stdout), `2`
//! refused (malformed table or mismatched suite).

pub mod compare;
pub mod table;

pub use compare::{Divergence, Parity, Policy, compare};
pub use table::{Outcome, Refusal, Row, Table, parse};

#[cfg(test)]
mod tests;
