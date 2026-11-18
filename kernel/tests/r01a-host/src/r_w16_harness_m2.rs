//! Lane `w16-harness-m2` pins -- closes REVIEW-REVISAO1's **M-2**
//! ("the gate command as documented does not compile"). The review's
//! `cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml`
//! (no `--lib`) builds the harness's non-test lib target, which at the
//! report's base failed five ways and at this lane's head failed six:
//!
//! - E0432 `veridian_ipc_model` -- a dev-dep reached by the non-cfg
//!   `pub mod r_corr_ipc_fase0` (its non-test lib build imports it).
//! - E0432 `super::super::r31_2::host` -- `r_w15_net_bind`'s `mod tests`
//!   lacked the `#[cfg(test)]` gate its siblings carry, so the non-test
//!   build reached the cfg-gated test host (landed post-review).
//! - E0425 x3 + E0599 -- the mounted `kernel/src/cap/space.rs` reclaim
//!   thread (cfg(not(test)) code) calls `clear_last_switched_out`,
//!   `block_current_unless`, `create_kernel_thread`, and
//!   `ThreadState::BlockedOnReclaim`, none of which the shadow
//!   `sched::scheduler` defined.
//!
//! Closure: the crate moved to `[dependencies]` (the non-cfg module
//! makes it a genuine lib dependency), `mod tests` gained the gate,
//! the shadow scheduler grew the four mirrors (plus production-parity
//! `BlockedOnReclaim` in `unblock_thread`), and CONTRIBUTING now
//! documents the `--lib` invocation every lane records beside the
//! full command -- which compiles and runs the same suite.

#[cfg(test)]
mod tests {
    use crate::sched::scheduler::{
        block_current_unless, clear_last_switched_out, create_kernel_thread, unblock_thread,
        CLEAR_LAST_SWITCHED_OUT_CALLS, CURRENT_THREAD_IDX, KERNEL_THREAD_SPAWNS, THREADS,
    };
    use crate::sched::tcb::ThreadState;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use core::sync::atomic::{AtomicBool, Ordering};

    const CARGO_TOML: &str = "kernel/tests/r01a-host/Cargo.toml";
    const NET_BIND_PINS: &str = "kernel/tests/r01a-host/src/r_w15_net_bind.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const CONTRIBUTING: &str = "CONTRIBUTING.md";
    const REVIEW: &str = "REVIEW-REVISAO1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LANE_DOC: &str = "docs/tracku/W16_HARNESS_M2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w16-harness-m2.cmd.txt";

    fn reset() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
        *CURRENT_THREAD_IDX.lock() = None;
    }

    extern "C" fn test_entry() -> ! {
        loop {}
    }

    /// Cause A re-derived: `veridian-ipc-model` sits in the manifest's
    /// real `[dependencies]`, not the dev-dep table the lib target
    /// cannot see.
    #[test]
    fn ipc_model_is_a_lib_dependency() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let toml = read_anchor(CARGO_TOML);
        let needle = "veridian-ipc-model = { path = \"../ipc-model\" }";
        let pos = toml.find(needle).expect("ipc-model dep line missing");
        match toml.find("[dev-dependencies]") {
            Some(dev) => assert!(
                pos < dev,
                "ipc-model still declared under [dev-dependencies]"
            ),
            None => {}
        }
        let deps = toml.find("[dependencies]").expect("[dependencies] missing");
        assert!(deps < pos, "ipc-model is not under [dependencies]");
    }

    /// The post-review sixth error re-derived: `r_w15_net_bind`'s
    /// `mod tests` carries the `#[cfg(test)]` gate, so the non-test lib
    /// target never reaches the cfg-gated `r31_2::host` import inside.
    #[test]
    fn net_bind_tests_mod_is_cfg_gated() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let src = read_anchor(NET_BIND_PINS);
        let gate = src.find("#[cfg(test)]").expect("cfg gate missing");
        let m = src.find("mod tests").expect("mod tests missing");
        assert!(gate < m, "`mod tests` precedes its #[cfg(test)] gate");
    }

    /// Cause B re-derived: the shadow `sched` source carries the four
    /// symbols the mounted `cap/space.rs` reclaim code calls -- and the
    /// production call sites the pins mirror are still there.
    #[test]
    fn shadow_scheduler_defines_the_four_symbols() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let lib = read_anchor(LIB);
        for needle in [
            "pub fn clear_last_switched_out()",
            "pub fn block_current_unless(",
            "pub fn create_kernel_thread(",
            "BlockedOnReclaim,",
            "pub static KERNEL_THREAD_SPAWNS",
            "pub static CLEAR_LAST_SWITCHED_OUT_CALLS",
        ] {
            assert!(lib.contains(needle), "shadow sched missing `{needle}`");
        }
        let space = read_anchor(SPACE_RS);
        for needle in [
            "crate::sched::scheduler::clear_last_switched_out()",
            "crate::sched::scheduler::block_current_unless(",
            "crate::sched::scheduler::create_kernel_thread(\"reclaim\", 128",
            "crate::sched::tcb::ThreadState::BlockedOnReclaim",
        ] {
            assert!(
                space.contains(needle),
                "mounted space.rs lost call site `{needle}`"
            );
        }
    }

    /// The four mirrors behave: `create_kernel_thread` publishes a
    /// Ready slot + records the spawn; `block_current_unless` consults
    /// the flag inside the publish hold (set -> no park, clear -> mark);
    /// `unblock_thread` wakes a `BlockedOnReclaim` park;
    /// `clear_last_switched_out` is an observable post-save call.
    #[test]
    fn shadow_scheduler_mirror_behaviour() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        let idx = create_kernel_thread("reclaim", 128, test_entry)
            .expect("[SCHED] No free thread slots!");
        {
            let g = THREADS[idx].lock();
            let entry = g.as_ref().expect("spawn installed no slot");
            assert_eq!(entry.tcb.state, ThreadState::Ready);
        }
        {
            let spawns = KERNEL_THREAD_SPAWNS.lock();
            let (name, pri, entry_addr) = spawns.last().expect("no spawn recorded");
            assert_eq!(name.as_str(), "reclaim");
            assert_eq!(*pri, 128);
            assert_eq!(*entry_addr, test_entry as *const () as u64);
        }
        *CURRENT_THREAD_IDX.lock() = Some(idx);
        let flag = AtomicBool::new(false);
        // Flag clear: the caller parks under the publish hold.
        flag.store(false, Ordering::Release);
        assert!(block_current_unless(&flag, ThreadState::BlockedOnReclaim));
        {
            let g = THREADS[idx].lock();
            assert_eq!(g.as_ref().unwrap().tcb.state, ThreadState::BlockedOnReclaim);
        }
        // The production-parity arm: a reclaim park is unblockable.
        unblock_thread(idx);
        {
            let g = THREADS[idx].lock();
            assert_eq!(g.as_ref().unwrap().tcb.state, ThreadState::Ready);
        }
        // Flag set inside the same hold: no park, state untouched.
        flag.store(true, Ordering::Release);
        assert!(!block_current_unless(&flag, ThreadState::BlockedOnReclaim));
        {
            let g = THREADS[idx].lock();
            assert_eq!(g.as_ref().unwrap().tcb.state, ThreadState::Ready);
        }
        // The post-save seam is observable.
        let before = CLEAR_LAST_SWITCHED_OUT_CALLS.load(Ordering::Acquire);
        clear_last_switched_out();
        assert_eq!(
            CLEAR_LAST_SWITCHED_OUT_CALLS.load(Ordering::Acquire),
            before + 1
        );
        // No current runner: the park is refused, not fabricated.
        *CURRENT_THREAD_IDX.lock() = None;
        flag.store(false, Ordering::Release);
        assert!(!block_current_unless(&flag, ThreadState::BlockedOnReclaim));
        reset();
    }

    /// CONTRIBUTING reconciled: the documented block carries the
    /// `--lib` invocation every lane records, and the full command
    /// (no flag) is documented as compiling+running the same suite.
    /// The r_contrib verbatim substring survives untouched.
    #[test]
    fn documented_command_reconciled() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let doc = read_anchor(CONTRIBUTING);
        assert!(
            doc.contains("RUST_MIN_STACK=16777216 cargo test --manifest-path"),
            "contrib verbatim command substring lost"
        );
        assert!(
            doc.contains(
                "cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib"
            ),
            "the lane-recorded --lib invocation is not documented"
        );
        // The review is still owned: M-2's addendum marks it closed.
        let review = read_anchor(REVIEW);
        assert!(
            review.contains("## Corrective addendum"),
            "REVIEW-REVISAO1 corrective addendum missing"
        );
        assert!(
            review.contains("| M-2 (M) | **Closed** |"),
            "M-2 closure row missing in the addendum"
        );
    }

    /// Lane bookkeeping: the END row, the END decl, both sorted
    /// admits, the lane doc and the sidecar all exist.
    #[test]
    fn m2_bookkeeping() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tracker = read_anchor(TRACKER);
        let last = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last.starts_with("| w16-harness-m2 |"),
            "the w16-harness-m2 row is not at END"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("pub mod r_w16_harness_m2;"),
            "END decl missing"
        );
        assert!(
            successor_admits("pub mod r_w16_harness_m2;"),
            "MODS admit missing"
        );
        assert!(successor_admits("| w16-harness-m2 |"), "ROWS admit missing");
        for path in [LANE_DOC, SIDECAR] {
            assert!(anchor_path(path).is_file(), "missing {path}");
        }
    }
}
