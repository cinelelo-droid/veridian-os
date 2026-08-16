//! Host-test mirror of the production kernel memory-management modules
//! (S7a-4): address/frame are pure types; pmm runs in identity mode
//! (direct-map never marked ready) over host buffers.
#![allow(dead_code)]
#[path = "../../../../src/mm/address.rs"]
pub mod address;
#[path = "../../../../src/mm/frame.rs"]
pub mod frame;
#[path = "../../../../src/mm/pmm.rs"]
pub mod pmm;
