//! Phase 31.1 — virtio-pci transport + split-virtqueue engine for the
//! VMM domain (DQ-31-2: `vmm_smoke` is the vehicle crate; mounted
//! host-side via `#[path]` like `boot/`, dormant-compiled until the
//! first K-capable phase).
//!
//! Three pieces, all pure `core` byte-level machines:
//!
//! - [`guestmem`] — `GuestMem`, the single bounds-checked path into
//!   guest RAM (P31-R5: the VMM's own `VSPACE_MAP_FRAME` mapping of the
//!   frames it `GMEM_MAP`ped; `read_obj`/`write_obj`/`copy_in`/`copy_out`,
//!   typed errors, no raw pointer arithmetic outside it — there is none
//!   inside either);
//! - [`queue`] — the split-virtqueue engine (P31-R4: `desc`/`avail`/`used`
//!   accessors, chain walking with the full validation set, indirect one
//!   level deep, `EVENT_IDX` suppression; every violation a named
//!   [`queue::VirtqError`], never a panic, never a silent drop);
//! - [`pci`] — the virtio-pci device-model core (P31-R2/R3: config-space
//!   image + capability list, common-cfg/ISR/device-cfg in an I/O BAR,
//!   notify in a never-mapped memory BAR, MSI-X table/PBA in a RAM-backed
//!   BAR, the §3.1.1 negotiation machine, doorbell `gpa → queue` decode);
//! - [`console`] — the virtio-console device model (31.3, spec §5.3):
//!   one port over RX/TX queues, the §5.3.4 cfg image, and the
//!   [`console::ConsoleSink`] hvc0-mirror interface — a trait the K leg
//!   binds to the `[VMM][hvc0]` door, never a print.
//! - [`vsock`] — the virtio-vsock device model (31.4; spec §5.10):
//!   guest CID 3 ↔ host CID from the spawn spec, RX/TX/event queues
//!   over the engine, `STREAM`-only type, per-connection `buf_alloc`/
//!   `fwd_cnt` credit accounting, and the `VsockConn`/`VsockEndpoint`
//!   surface the VB1 accepter binds in-process at the K phase.
//! - [`blk`] — the virtio-blk device model (w11-virtio-blk; spec
//!   §5.2): one requestq, the §5.2.4 cfg image (capacity only — every
//!   feature-gated field is zero), IN/OUT/FLUSH/GET_ID over the
//!   engine, and the [`blk::BlkBackend`] trait the K leg binds to the
//!   generated scratch disk.
//! - [`net`] — the virtio-net device model (w12-virtio-net; spec
//!   §5.1): rx/tx pair, the reduced §5.1.4 cfg image (MAC + LINK_DOWN
//!   status — `F_MAC`/`F_STATUS` only), packet service over the
//!   engine (tx streamed into the backend, rx held until the wire
//!   has a packet), and the [`net::NetBackend`] trait the K leg
//!   binds to a null wire.
//! - [`rng`] -- the virtio-rng device model (w13-virtio-rng; spec
//!   sec 5.5): one requestq, no cfg image and no device feature bits
//!   (sec 5.5.1 defines neither), entropy fill of device-writable
//!   chains over the engine, and the [`rng::RngBackend`] trait the
//!   K leg binds to a named deterministic source -- never a
//!   hardware-entropy claim.
//!
//! No `alloc`, no `unsafe`, no guest instruction executed — evidence
//! class H only (host pins `r31_1`/`r31_3`/`r31_4`/`r_w11_virtio_blk`/
//! `r_w12_virtio_net`/`r_w13_virtio_rng`); every runtime leg is
//! K-parked or captured under `kernel/logs/w11-virtio-blk/`/
//! `kernel/logs/w12-virtio-net/`/`kernel/logs/w13-virtio-rng/`.

pub mod blk;
pub mod console;
pub mod guestmem;
pub mod net;
pub mod pci;
pub mod queue;
pub mod rng;
pub mod vsock;
