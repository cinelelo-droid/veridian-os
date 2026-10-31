//! New Phase 2 tests (immutability/golden/negative/broker/ownership).
pub mod manifest_immutability;
pub mod broker_negative_baseline;
pub mod golden_madt;
pub mod pmm_reservation;
// LANE-09: PMM frame-exhaustion boundary — clean refusal, drained-state
// bookkeeping consistency, alloc-after-free, bounded subset recovery,
// a descending-order drain ladder, and a LIFO free-all scaling
// diagnostic backing the live QEMU probe's order-0 drain shape
// (kernel/src/mm/exhaustion_probe.rs, feature lane09-frame-exhaustion-probe).
pub mod pmm_frame_exhaustion;
<<<<<<< HEAD
// LANE-09: mid-operation PMM-`None` propagation boundary — a drained
// PMM must refuse a multi-frame operation, not panic mid-flight, and
// must hand back the partial frame prefix. Models the
// create_new_vspace/telemetry footprint on the real BuddyAllocator and
// pins the production arms (vmm.rs, elf.rs, syscall/mod.rs) by source.
pub mod pmm_mid_op_refusal;
// LANE-09: order>0 allocation under fragmentation — the honest buddy
// contract. Checkerboard/partial-merge free patterns pin that
// `allocate(k)` succeeds iff a free block of order >= k exists and
// refuses typed (None, never panic) otherwise — even with ~50 % of the
// pool free — because the allocator can split but never synthesise
// contiguity. Also pins the `largest_free_order()` metric behind the
// `[MM] frag` boot marker in pmm::print_stats.
pub mod pmm_fragmentation;
=======
>>>>>>> ff944847a (merge(lane03): sync to integration fc3b4b3 + argv handoff for run <name> <args>)
pub mod ownership;
pub mod broker_delivery;
