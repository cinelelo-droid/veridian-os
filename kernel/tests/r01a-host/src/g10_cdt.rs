//! Track G10 (ai/g10-cdt): the CDT-node ceiling — cost model measured,
//! bound recorded honest at `MAX_CDT_NODES = 2048`. The architect
//! unratified the G-rev "no wholesale raise" pending exactly this
//! evidence; the measurement says NO consumer is arena-bound, so the
//! raise's value test fails — raising would inflate a limit nothing
//! can reach.
//!
//! The cost table (verified against `kernel/src/cap/cdt.rs` and the
//! u5-g10-measure TCG leg — `kernel/logs/solo-integration/u5-g10-
//! measure/logs/track-u5-spawn-tcg.log`):
//!
//!   | term                        | per node | N=2048   | N=4096   | N=8192    | N=16384   |
//!   |-----------------------------|----------|----------|----------|-----------|-----------|
//!   | arena `.data` (image+RAM)   | 20 B +16 | 40,976 B | 81,936 B | 163,856 B | 327,696 B |
//!   | `revoke()` stack worklists  | 8 B      | 16 KiB   | 32 KiB   | 64 KiB    | 128 KiB   |
//!   | `init()` boot writes        | O(N)     | —        | —        | —         | —         |
//!   | revocation sweep            | O(subtree)| ≤N      | ≤N       | ≤N        | ≤N        |
//!
//! Thread kernel stacks are `STACK_SIZE = 128 * 1024`
//! (kernel/src/sched/scheduler.rs:33); syscall revokes run on them —
//! 16384's worklists alone equal the whole stack, 8192 spends half of
//! it in one frame (no guard pages), 4096 is the largest raise in the
//! same margin class as today. `.data` cost stays trivial at every
//! level against the ~7.9 MiB image — the stack term is the real
//! bound on any raise.
//!
//! Measured demand (the TCG leg, `[CDT-G10]`/`[CDT]` lines):
//! ~484 nodes sustained under the full fabric (registry, vblk,
//! assistant + 49-node 96 MiB grant, vfs, console, shell, tmpfs,
//! spawn door, demand-paging legs), ~554 peak including the
//! transient demand-paging test thread, ~10-13 per spawned program —
//! the arena sits ~24-27% used, ~1,500 nodes / ≈115 spawned domains
//! of headroom. The operative ceilings live elsewhere: spawn is
//! band-territory-bound — U11 discharged that finding with the
//! bounded raise: the pool territory relocated to the radix-top free
//! span, 4 contiguous 32-slot bands at 3760..3888 fenced by
//! `INIT_ROOT_SLOTS` itself (4096 — `pool_limit ≤ next_fence`
//! preserved with 208 slots of headroom; the in-place fence had been
//! the tmpfs domain band at 1130..1199, which stays put). Grants are
//! untyped-store-bound (24,576-page store cap ≈ 96 MiB, minted at
//! 2 MiB frames = 49 nodes). The draft-era "dies inside SYS_RETYPE"
//! evidence ran under the monolithic fabric whose dominant consumer
//! was the assistant's 4 KiB-granularity grant (the 5 MiB declared
//! grant ≈ 1,281 nodes — 49 under the hugepage ruling).
//!
//! Pins: the recorded bound itself, the arena bytes term, the
//! worklist/stack ceiling (the raise bound), the operative spawn
//! fence, and the headroom arithmetic.

#[cfg(test)]
mod tests {
    use crate::cap::cdt::{CapDerivationTree, CDT, MAX_CDT_NODES};
    use crate::spawn_pool::{
        MAX_SPAWNED_PROGRAMS, PROGRAM_BAND_STRIDE, SPAWN_POOL_LIMIT,
    };

    /// Measured on the u5-g10-measure TCG leg — mirror constants the
    /// headroom pin is written against (see the module table above).
    const MEASURED_PEAK_NODES: usize = 554;
    const MEASURED_SPAWNED_PROGRAM_NODES: usize = 13;
    /// kernel/src/sched/scheduler.rs:33 `STACK_SIZE` — the thread
    /// kernel stack `revoke()`'s worklists land on (no guard pages).
    const KERNEL_THREAD_STACK_BYTES: usize = 128 * 1024;
    /// init/src/loader.rs `tmpfs.elf` cnode_slot — the first slot of
    /// the domain band that fenced the U5-vintage in-place pool
    /// (1065..1129; the U11 relocation retired that fence).
    const TMPFS_DOMAIN_BAND_BASE: u64 = 1130;
    /// init/src/loader.rs `INIT_ROOT_SLOTS` — the radix-12 root
    /// CNode's slot ceiling; the relocated pool's fence (U11).
    const INIT_ROOT_SLOTS: u64 = 4096;

    #[test]
    fn g10_bound_recorded() {
        // The recorded bound itself — any raise must touch this line
        // and re-justify the cost arithmetic below.
        // Re-aim (w4-bzimage-consumer): 2048 -> 6144 — the payload
        // window is the first arena-bound draw (2,723 mints) and the
        // whole-run demand (~3.8 K live + ~600 zero legs) overflowed
        // 4,096; the u16-worklist redesign prices the raise.
        assert_eq!(MAX_CDT_NODES, 6144);
    }

    #[test]
    fn g10_arena_bytes_term() {
        // Arena = N × size_of::<CdtEntry>() + {free_head, count} —
        // measured 40,976 B at N=2048 (20 B/node + 16 B header) in
        // `.data`: image bytes AND resident RAM, `kernel/linker.ld`.
        assert_eq!(
            core::mem::size_of::<CapDerivationTree>(),
            122896 /* Re-aim (w4-bzimage-consumer): arena at N=6144 */
        );
        assert_eq!(
            core::mem::size_of::<CapDerivationTree>(),
            MAX_CDT_NODES * 20 + 16
        );
    }

    #[test]
    fn g10_worklist_stack_ceiling() {
        // `revoke()` runs `to_visit` + `post_order` = two [u16; N]
        // arrays on the caller's kernel stack — 4 B/node, paid on
        // every revoke regardless of subtree size (W4 redesign: node
        // ids never reach u16::MAX inside this arena). The recorded
        // margin: the worklists may take at most a quarter of the
        // 128 KiB thread stack — N ≤ 8192 structurally, everything
        // past that needs a worklist redesign or guard pages first.
        const WORKLIST_BYTES_PER_NODE: usize = 2 * core::mem::size_of::<u16>();
        assert_eq!(WORKLIST_BYTES_PER_NODE, 4);
        assert!(
            WORKLIST_BYTES_PER_NODE * MAX_CDT_NODES
                <= KERNEL_THREAD_STACK_BYTES / 4
        );
        // Verbatim: 2048 → 16 KiB at u32; the structurally-safe raise
        // bound 8192 → 32 KiB at u16; past that breaks this pin.
        // Re-aim (w4-bzimage-consumer): N=6144 → 24 KiB, still ≤ the
        // quarter-stack margin.
        assert_eq!(WORKLIST_BYTES_PER_NODE * MAX_CDT_NODES, 24 * 1024);
        assert_eq!(
            KERNEL_THREAD_STACK_BYTES / 4 / WORKLIST_BYTES_PER_NODE,
            8192
        );
    }

    #[test]
    fn g10_spawn_bound_is_band_territory() {
        // The operative spawn ceiling is slot geometry, not the
        // arena — U11's bounded raise (track-u/11-bands): the pool
        // territory relocated to the surveyed free span at the radix
        // top, four contiguous 32-slot bands at 3760..3888. The fence
        // invariant is preserved stronger: `pool_limit ≤ next_fence`
        // where the fence is the root CNode's own radix bound — a
        // structural fence, never a neighbour's contract. The
        // relocated territory is init's RUN-time staging, so no live
        // domain's slots moved (the doctrine the honest-bound
        // alternative required).
        assert_eq!(MAX_SPAWNED_PROGRAMS, 4);
        assert_eq!(SPAWN_POOL_LIMIT, 3760 + 4 * PROGRAM_BAND_STRIDE);
        assert_eq!(SPAWN_POOL_LIMIT, 3888);
        assert!(SPAWN_POOL_LIMIT <= INIT_ROOT_SLOTS);
        // The retired in-place bound, verbatim: two bands at
        // 1065..1129 sat exactly inside the tmpfs band's fence —
        // `pool_limit ≤ next_fence` held in place too, which is what
        // made the old bound mechanical rather than asserted.
        assert_eq!(1065 + 2 * PROGRAM_BAND_STRIDE, 1129);
        assert!(1065 + 2 * PROGRAM_BAND_STRIDE <= TMPFS_DOMAIN_BAND_BASE);
    }

    #[test]
    fn g10_headroom_arithmetic() {
        // The arena holds ≥3× the measured peak demand — the raise's
        // value test fails: no consumer is arena-bound.
        assert!(MAX_CDT_NODES >= 3 * MEASURED_PEAK_NODES);
        // ≈115 more spawned domains of headroom at the measured
        // per-program cost — two orders past the 2-band pool.
        assert!(
            (MAX_CDT_NODES - MEASURED_PEAK_NODES)
                / MEASURED_SPAWNED_PROGRAM_NODES
                >= 100
        );
    }

    #[test]
    fn g10_grant_bound_is_untyped_pool() {
        // The G8 2 MiB ruling keeps the whole 96 MiB grant at 49
        // nodes — arena cost is not the grant's binding term; the
        // 4 KiB shape needs 24,582 and stays impossible at every
        // feasible arena level (≤4096), which is why the hugepage
        // ruling is the permanent answer.
        assert!(48 + 1 <= MAX_CDT_NODES);
        assert!(24576 + 6 > MAX_CDT_NODES);
    }

    #[test]
    fn g10_init_provisions_full_arena() {
        // The production init path (`cap::init` → `cdt.init(MAX)`)
        // provisions the whole declared arena — the bound is live,
        // not aspirational.
        CDT.lock().init(MAX_CDT_NODES);
        assert_eq!(CDT.lock().count(), 0);
        assert_eq!(CDT.lock().available(), MAX_CDT_NODES);
    }
}
