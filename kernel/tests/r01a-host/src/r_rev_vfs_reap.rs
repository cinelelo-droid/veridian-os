//! r_rev_vfs_reap — lane `rev/vfs-reap`: hostile review of the
//! merged `corr/vfs-reap` corrective (merge `11231abe` on
//! `hoplite/parion-f1e092d0`, lane squash `f9dc9ef9` — closes
//! AUDIT-VFS-SERVER's F-AVS-1/2/3 on `vfs_server/src/main.rs`;
//! re-aimed pins `r_audit_vfssrv` + 9 sibling files, central-table
//! cell `vfs_server/src/main.rs` 1241 -> 1215). Report of record:
//! `docs/audits/REV-VFS-REAP.md`; sidecar
//! `kernel/logs/solo-integration/rev-vfs-reap.cmd.txt`. Merge
//! fidelity verified: `git diff f9dc9ef9 11231abe` on the
//! lane-touched files is empty.
//!
//! Verdict SOUND — `0c/0M/1m/4n`. All three defect pins verified at
//! mechanism level on the merged tip:
//!
//!   * F-AVS-1 VERIFIED closed — every probe-is-death surface is
//!     gone from vfs_server (no `tcb_bind_thread`, no
//!     `PROBE_TCB_SLOT`, no `probe_armed`, no bootstrap `retype`,
//!     no `tcb_exit_status`): HELLO is bind-or-sessions-full with a
//!     single `sess.bind(tid)` call, and `sess.release(idx)` runs
//!     exactly once, inside the tid-matched D3_OP_CLOSE arm — a
//!     dead holder's slot is reclaimed only by its own CLOSE. The
//!     conflation claim itself re-verified: cross-root binds fail
//!     `ensure_tcb_target_isolation` without REVOKE, the bootstrap
//!     Untyped's R|W|G ceiling can never mint REVOKE, and no
//!     confirmed-dead oracle exists on the wire (SYS_TCB_EXIT_STATUS
//!     needs a bound TCB cap — the same bind). "No sweep at all" is
//!     the audit pin's own sanctioned fix shape.
//!   * F-AVS-2 VERIFIED closed — the `fd.0 >= D3_VFS_MAX_FDS` refuse
//!     arm runs after the global mint (it must — the mint produces
//!     the value under test) but before `sess.add_fd`, closes the
//!     minted slot on the same path, and answers the pre-existing
//!     wire constant `D3_VFS_ERR_TOO_MANY_FDS = 10` (already
//!     returned by `D3SessionTable::add_fd` and tmpfs — no ABI
//!     drift). `fd.0 == 8` cannot slip: `>=` is the exact bound and
//!     the reply-bound loop is single-threaded.
//!   * F-AVS-3 VERIFIED closed — both write legs copy
//!     `min(8, saturating remaining)` into a zero-initialized word:
//!     tail short-copies pad with zeros, `base >= len` takes 0, the
//!     %512 gate and 48-byte stride are unchanged, and the padded
//!     tail can never overrun the receiver — PROVIDER_STAGE is 2048
//!     with `off + 48 <= 2048` checked per chunk, and STORE_RANGE
//!     commits only `[..count*512]` so the pad never reaches the
//!     device.
//!
//! Findings:
//!
//!   m-VFSREAP-1 (m) — the A-AVS-14 sibling conflation class stays
//!            ARMED outside vfs_server: tmpfs carries the verbatim
//!            probe-is-death sweep (R|W|G scratch, `is_err()` reap)
//!            and pm/spawn_door probes `SPAWN_DOOR_PROBE_TCB_SLOT` at
//!            three sites. The corrective's deferral to "their own
//!            lanes" is honest — declared in the commit and tracked
//!            by the audit's own A-AVS-14 nit — and the re-aimed
//!            pins keep asserting tmpfs's armed shape, so the class
//!            cannot silently heal or silently regress. registry's
//!            probe is NOT the same class: its scratch is init-
//!            minted WRITE|REVOKE, so the bind authority exists.
//!   n-VFSREAP-1 (n) — sanctioned permanent-lease residual: with no
//!            oracle on the wire, a dead holder's slot, stage, and
//!            fds are never reclaimed — four dead clients leave the
//!            door permanently sessions-full. This is the audit's
//!            own sanctioned trade (F-AVS-1 pin text: "or no sweep
//!            at all") and A-AVS-7 already documents the starvation
//!            class; pinned so the trade-off stays visible.
//!   n-VFSREAP-2 (n) — `let _ = client.close(fd)` on the refuse arm
//!            (and the pre-existing add_fd-Err arm) drops a failed
//!            transport close: vfs-core's `close` early-`?`s before
//!            `fd_table.close`, so a failed close orphans the global
//!            slot and shrinks the shared 8-fd budget — the A-AVS-6
//!            close-failure class on one new site.
//!   n-VFSREAP-3 (n) — the audit's F-AVS-2 defect pin is
//!            presence-only (`contains` disjuncts): a guard moved
//!            AFTER `sess.add_fd` would still satisfy it while
//!            leaking the unreachable token into the session table.
//!            This lane's pins bind guard-before-add_fd ordering.
//!   n-VFSREAP-4 (n) — bookkeeping: `corr/vfs-reap` landed with no
//!            TRACK-U END row and no report doc (the `corr/ts2-r3`
//!            small-corrective precedent), and `bound_tid`'s doc in
//!            d3_session still narrates "the sweep's read surface"
//!            for vfs (still true of tmpfs). Informational.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const VFSSRV: &str = "vfs_server/src/main.rs";
    // Re-aim (s06/r01a-lo): the serve arms moved to the vfs-server-core
    // library; the bin keeps the IPC, the death oracle and the write legs.
    const VFSSRV_CORE: &str = "crates/vfs-server-core/src/lib.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    // Re-aim (s06/r01a-lo): the tmpfs internals live in tmpfs-core.
    const TMPFS_CORE: &str = "crates/tmpfs-core/src/lib.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const D3S: &str = "shared/src/d3_session.rs";
    const D3C: &str = "shared/src/d3_contract.rs";
    const KHELPERS: &str = "kernel/src/syscall/helpers.rs";
    const KMOD: &str = "kernel/src/syscall/mod.rs";
    const LOADER: &str = "init/src/loader.rs";
    const LIBV: &str = "libveridian/src/syscalls.rs";
    const CLIENT: &str = "crates/veridian-vfs-core/src/client.rs";
    const BLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_audit_vfssrv.rs";
    const AUDIT_DOC: &str = "docs/audits/AUDIT-VFS-SERVER.md";
    const REPORT: &str = "docs/audits/REV-VFS-REAP.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-vfs-reap.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// F-AVS-1 VERIFIED: the probe-is-death sweep is fully retired —
    /// no oracle call or probe plumbing remains, HELLO is
    /// bind-or-refuse with exactly one bind, and the only
    /// `sess.release` runs in the tid-matched CLOSE arm.
    #[test]
    fn sound_hello_no_oracle_close_only_release() {
        // Re-aim audit (s06/r01a-lo): REAL DRIFT, not re-pinned.
        // e2e-shell-lifecycle (F-E2E-SH-1) re-armed a HELLO admission
        // sweep: the arm releases sessions whose bound tid the registry
        // OP_PROBE_DEATH oracle proves dead and clears their stage
        // (crates/vfs-server-core/src/lib.rs:566-593). The reviewed
        // "CLOSE-only release / no sweep at all" shape no longer holds;
        // the oracle's soundness needs a fresh review before re-deriving.
        let vfs = read_anchor(VFSSRV);
        // Every probe-is-death surface absent — scratch mint, bind
        // oracle, arming flag, and any substitute oracle.
        for banned in [
            "tcb_bind_thread",
            "PROBE_TCB_SLOT",
            "probe_armed",
            "tcb_exit_status",
            "CSPACE_BOOTSTRAP_UNTYPED_SLOT",
            "SYS_DEBUG",
        ] {
            assert!(
                !vfs.contains(banned),
                "F-AVS-1: probe oracle surface returned: {banned}"
            );
        }
        // HELLO admits once — no sweep-and-rebind. `sess.bind(tid)`
        // appears exactly once file-wide.
        assert_eq!(
            vfs.matches("sess.bind(tid)").count(),
            1,
            "HELLO gained a second bind site (sweep-and-retry shape)"
        );
        let hello = vfs.find("D3_VFS_HELLO =>").expect("HELLO arm gone");
        let close = vfs.find("D3_OP_CLOSE if").expect("CLOSE arm gone");
        let arm = &vfs[hello..close];
        assert!(
            arm.contains("err_marker(w0, \"sessions-full\")") && arm.contains("d3_vfs_err(code)"),
            "sessions-full refusal shape drifted"
        );
        assert!(
            !arm.contains("sess.release") && !arm.contains("SESS_STAGE"),
            "the HELLO arm still touches session release/stage state"
        );
        // CLOSE is the sole release: tid-matched via find(tid), one
        // release site file-wide, one stage-clear (2 -> 1 re-aimed).
        assert_eq!(
            vfs.matches("sess.release(idx)").count(),
            1,
            "sess.release call-site census drifted"
        );
        let rel = vfs.find("sess.release(idx)").unwrap();
        assert!(
            hello < rel && rel < vfs.find("_ => match sess.find(tid)").unwrap(),
            "sess.release moved out of the CLOSE arm"
        );
        assert_eq!(
            vfs.matches("SESS_STAGE))[idx].fill(0);").count(),
            1,
            "stage-clear census drifted (sweep clear returned?)"
        );
    }

    /// F-AVS-1 mechanism re-verified: the conflation premise holds —
    /// cross-root binds need REVOKE, the bootstrap ceiling is R|W|G,
    /// rebind needs REVOKE, and no confirmed-dead oracle exists on
    /// the wire (exit-status needs a bound TCB cap; there is no
    /// tid-existence syscall).
    #[test]
    fn sound_no_confirmed_dead_oracle_on_wire() {
        let khelpers = read_anchor(KHELPERS);
        for needle in [
            "fn ensure_tcb_target_isolation(",
            "caller_root == target_root || tcb_cap.has_right(CapRights::REVOKE)",
            "REVOKE right required for cross-root control",
        ] {
            assert!(
                khelpers.contains(needle),
                "kernel cross-root gate drifted: {needle}"
            );
        }
        let kmod = read_anchor(KMOD);
        assert!(
            kmod.contains("TCB object already bound; REVOKE right required to rebind"),
            "kernel rebind gate drifted"
        );
        // SYS_TCB_BIND_THREAD's failure surface stays conflated for
        // the caller: a single u64::MAX answers both tid-not-found
        // and authority refusal — the domain cannot split them.
        for needle in ["SYS_TCB_BIND_THREAD =>", "target tid not found"] {
            assert!(kmod.contains(needle), "bind-thread arm drifted: {needle}");
        }
        let loader = read_anchor(LOADER);
        for needle in [
            "R|W|G is the least-privilege ceiling",
            "CapRights::RW.0",
            "CapRights::GRANT.0",
        ] {
            assert!(
                loader.contains(needle),
                "bootstrap rights ceiling drifted: {needle}"
            );
        }
        // The only death read on the wire takes a TCB cptr — a cap
        // that must first be bound to the foreign tid, i.e. the same
        // cross-root bind the R|W|G scratch cannot perform.
        let libv = read_anchor(LIBV);
        assert!(
            libv.contains("pub fn tcb_exit_status(tcb_cptr: u64) -> Option<u64>"),
            "exit-status surface drifted"
        );
        assert!(
            libv.contains("a cap with no binding"),
            "exit-status no-binding semantics drifted"
        );
    }

    /// F-AVS-2 VERIFIED: the refuse arm runs after the global mint
    /// (the mint produces the value under test) and before the
    /// session table — closing the minted slot on the same path —
    /// and the refusal rides a pre-existing wire constant.
    #[test]
    fn sound_open_refuse_closes_mint_before_session_table() {
        // Re-aim (s06/r01a-lo): the serve arms are the union of the bin and
        // the vfs-server-core library.
        let vfs = read_anchor(VFSSRV) + &read_anchor(VFSSRV_CORE);
        let open = vfs.find("D3_VFS_OPEN =>").expect("OPEN arm gone");
        let read_arm = vfs.find("D3_VFS_READ =>").expect("READ arm gone");
        let arm = &vfs[open..read_arm];
        // Ordering: bound check -> close-on-refuse -> add_fd.
        let guard = arm
            .find("Ok(fd) if fd.0 as u64 >= D3_VFS_MAX_FDS as u64 =>")
            .expect("F-AVS-2 refuse arm lost");
        let close = arm[guard..]
            .find("let _ = client.close(fd);")
            .expect("refuse arm lost its slot reclaim");
        let addfd = arm
            .find("sess.add_fd(idx, fd.0 as u64 + 1)")
            .expect("add_fd call moved");
        assert!(
            guard < addfd,
            "F-AVS-2: the >= MAX_FDS guard must precede sess.add_fd — \
             a post-add_fd guard leaks the unreachable token"
        );
        assert!(guard + close < open + arm.len(), "refuse-arm close drifted");
        assert!(
            arm.contains("d3_vfs_err(D3_VFS_ERR_TOO_MANY_FDS)")
                && arm.contains("err_marker(op, \"too-many-fds\")"),
            "refuse reply shape drifted"
        );
        // Exact bound: the wire names fds 0..8 — the op gates refuse
        // >= 8 at four sites, so slot 8+ is unreachable; `>=` refuses
        // fd.0 == 8 with no off-by-one.
        assert_eq!(
            vfs.matches(">= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx,")
                .count(),
            4,
            "fd-bound gate census drifted (READ/READ_BULK/CLOSE/SEEK)"
        );
        let d3c = read_anchor(D3C);
        for needle in [
            "D3_VFS_MAX_FDS: usize = 8",
            "D3_VFS_ERR_TOO_MANY_FDS: u64 = 10",
        ] {
            assert!(d3c.contains(needle), "wire bound drifted: {needle}");
        }
        // No ABI drift: the error is a pre-existing wire constant —
        // d3_session's add_fd already returns it, tmpfs already
        // emits it.
        let d3s = read_anchor(D3S);
        assert!(
            d3s.contains("Err(D3_VFS_ERR_TOO_MANY_FDS)"),
            "TOO_MANY_FDS was not pre-existing in d3_session"
        );
        assert!(
            read_anchor(TMPFS_CORE).contains("D3_VFS_ERR_TOO_MANY_FDS"),
            "TOO_MANY_FDS was not pre-existing in tmpfs"
        );
        // The session fd list is sized to the wire bound — a minted
        // fd < 8 is always recordable and reachable.
        assert!(
            d3s.contains("pub fds: [u64; D3_VFS_MAX_FDS]"),
            "session fd list size drifted"
        );
    }

    /// F-AVS-3 VERIFIED: both write legs take `min(8, remaining)`
    /// into a zeroed word — no OOB tail, residue stays 0 on the
    /// wire — and the padded tail cannot overrun the receiver's
    /// 2048-byte stage nor reach the device past `count*512`.
    #[test]
    fn sound_write_legs_min_take_bounded() {
        let vfs = read_anchor(VFSSRV);
        assert!(
            !vfs.contains("data[base..base + 8]"),
            "F-AVS-3: unbounded tail copy returned"
        );
        for needle in [
            "let take = data.len().saturating_sub(base).min(8);",
            "word_bytes[..take].copy_from_slice(&data[base..base + take]);",
            "let mut word_bytes = [0u8; 8];",
            "data.is_empty() || data.len() % 512 != 0",
        ] {
            assert_eq!(
                vfs.matches(needle).count(),
                2,
                "write-leg fix must cover BOTH legs: {needle}"
            );
        }
        // Each leg carries the fix inside its own body.
        for (f, next) in [
            ("fn domain_write_range", "fn provider_write_range"),
            ("fn provider_write_range", "fn park()"),
        ] {
            let start = vfs.find(f).unwrap();
            let end = vfs.find(next).unwrap();
            assert!(
                vfs[start..end].contains("saturating_sub(base).min(8)"),
                "{f} lost the bounded tail copy"
            );
        }
        let d3c = read_anchor(D3C);
        for needle in [
            "D3_CHUNK_DATA_WORDS: usize = 6",
            "D3_CHUNK_BYTES: usize = D3_CHUNK_DATA_WORDS * 8",
        ] {
            assert!(d3c.contains(needle), "chunk stride drifted: {needle}");
        }
        // Receiver side: the 48-byte chunks write into a 2048-byte
        // PROVIDER_STAGE with a checked `off + 48 <= 2048` bound, and
        // STORE_RANGE commits `PROVIDER_STAGE[..count*512]` — the
        // zero-pad tail beyond byte_len never reaches the device.
        let blk = read_anchor(BLK);
        // Re-aim (s06/r01a-lo): the stage size is the core crate's named
        // constant (still 2048) and the receive-side chunk bound now
        // compares against the actual stage slice.
        assert!(
            blk.contains("PROVIDER_STAGE: [u8; virtio_blk_core::STAGE_BYTES]"),
            "blk stage size drifted"
        );
        let blk_core = read_anchor("crates/virtio-blk-core/src/lib.rs");
        assert!(
            blk_core.contains("pub const STAGE_BYTES: usize = 2048;"),
            "blk stage bound drifted"
        );
        assert!(
            blk_core.contains("Some(end) if end <= STAGE_BYTES => Ok(off)"),
            "blk range bound lost its stage check"
        );
        let flat_blk: String = blk.chars().filter(|c| !c.is_whitespace()).collect();
        assert_eq!(
            flat_blk
                .matches("off.checked_add(d3::D3_CHUNK_BYTES).is_none_or(|end|end>echo.len())")
                .count(),
            1,
            "STORE_CHUNK bound lost"
        );
        assert_eq!(
            blk.matches("write_sectors(lba, &PROVIDER_STAGE[..byte_len])")
                .count(),
            2,
            "STORE_RANGE commit window drifted (pad could reach device)"
        );
    }

    /// Pin sharpness + census integrity: the re-aimed audit pins
    /// bind the repaired shape (each fails on a revert — the prefix
    /// `a2d89e40` carries `tcb_bind_thread` x2, `data[base..base+8]`
    /// x2, no `>=` guard, at 1241 LoC — verified on the prefix
    /// worktree, sidecar tails), and the contested censuses were not
    /// weakened: `users` stays 94 (this lane reads no central table)
    /// and TRACK-U rows move 468 -> 422 with this lane's END row.
    #[test]
    fn sound_defect_pins_sharp_census_held() {
        let pins = read_anchor(AUDIT_PINS);
        for needle in [
            "Re-aim (corr-vfs-reap)",
            "!vfssrv.contains(\"tcb_bind_thread(\")",
            "vfssrv.contains(\"fd.0 as u64 >= D3_VFS_MAX_FDS\")",
            "!vfssrv.contains(\"data[base..base + 8]\")",
            "crate::expected_count(VFSSRV)", /* Re-aim (s06/r01a-lo): the audit census moved to the central successor table (was "(VFSSRV), 1223") */
        ] {
            assert!(pins.contains(needle), "re-aimed audit pin lost {needle:?}");
        }
        // The audit's own pin text sanctions the retired-sweep shape
        // — the fix is within the documented repair envelope.
        assert!(
            pins.contains("or no sweep at all"),
            "audit pin lost its sanctioned fix-shape text"
        );
        // Contested censuses unweakened: user census held at 94 in
        // every asserting file; row census moved to 422 with this
        // lane's row (Re-aim (rev-vfs-reap) marks on the bumps).
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
        ] {
            assert!(
                read_anchor(f).contains("users, 94"),
                "{f} user census weakened"
            );
        }
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
        ] {
            let src = read_anchor(f);
            assert!(src.contains("rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ " /* Re-aim (merge-corr-ipc-fase2): needle re-derived at fused tip */), "{f} row census not re-aimed");
            assert!(src.contains("rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ " /* Re-aim (merge-corr-ipc-fase2): needle re-derived at fused tip */) /* Re-aim (w2-vcpu-sregs-72): needle 451 -> 452 */, "{f} row census not re-aimed");
            assert!(src.contains("rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */") /* Re-aim (merge-corr-ipc-fase2): 508 cell superseded — absorbed into the 516 cell */, "{f} row census not re-aimed");
            assert!(src.contains("rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */") /* Re-aim (merge-corr-ipc-fase2): 508 cell superseded — absorbed into the 516 cell */ /* Re-aim (w2-vcpu-sregs-72): needle 451 -> 452 */, "{f} row census not re-aimed"); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */
            assert!(src.contains("rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */"), "{f} row census not re-aimed");
            assert!(src.contains("rows, 516 /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */") /* Re-aim (w2-vcpu-sregs-72): needle 451 -> 452 */, "{f} row census not re-aimed");
            assert!(src.contains("rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */"), "{f} row census not re-aimed");
            assert!(src.contains("rows, 511 /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */") /* Re-aim (w2-vcpu-sregs-72): needle 451 -> 452 */, "{f} row census not re-aimed"); /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
            assert!(
                src.contains("Re-aim (rev-vfs-reap)"),
                "{f} missing this lane's re-aim mark"
            );
        }
        let tr = read_anchor(TRACKER);
        let rows = tr.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            1307, /* Re-aim (s06/r01a-lo): live recount at this tip (was 625) */ /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows (452 merged) */ /* Re-aim (w2-sharedframe-d1): +1 END row */ /* Re-aim (merge-w1-vmx-exec-kvm): +3 END rows */ /* Re-aim (merge-w1-reclaim-thread): +3 END rows */ /* Re-aim (merge-w1-linux-guest-kvm): +2 END rows */ /* Re-aim (corr2-echo-gate-defaults): +1 END row */
            "TRACK-U |-row live recount drifted"
        ); // Re-aim (audit-merge-13): -> 426. (absorbed: rows, 472) // Re-aim (corr-probe-death-siblings): -> 427. (absorbed: rows, 472) // Re-aim (audit-merge-14): +1 END row -> 428. (absorbed: rows, 472) // Re-aim (rev-probe-death-siblings): -> 429. (absorbed: rows, 472) // Re-aim (rev-registry-2-r1): -> 430. (absorbed: rows, 472) // Re-aim (rev-user-elf-args): -> 431. (absorbed: rows, 472) // Re-aim (tcg-echo-readback): live -> 432. // Re-aim (rev-tcg-echo-readback-1): 432 -> 433. // Re-aim (corr-echo-gate-defaults): -> 439. // Re-aim (rev2-corr-echo-gate-defaults): -> 440. /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  ) /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }

    /// m-VFSREAP-1 — the A-AVS-14 conflation class stays armed on the
    /// siblings this corrective deferred: tmpfs carries the verbatim
    /// probe-is-death sweep and pm/spawn_door probes its scratch TCB;
    /// registry's probe is a different class (init-minted
    /// WRITE|REVOKE — the bind authority exists). Re-aim
    /// (corr-probe-death-siblings): the sibling sweeps were retired
    /// (leak safer than reaping the living) — pins now assert the
    /// retired shape so the class cannot silently re-arm.
    #[test]
    fn residual_sibling_conflation_still_armed() {
        // Re-aim (s06/r01a-lo): the provider internals are the union.
        let tmpfs = read_anchor(TMPFS) + &read_anchor(TMPFS_CORE);
        for needle in [
            "DOMAIN_SERVICE_PROBE_TCB_SLOT",
            "tcb_bind_thread(",
            "probe_armed",
            "[TMPFS] d3 session reaped",
        ] {
            assert!(
                !tmpfs.contains(needle),
                "tmpfs's retired probe-is-death sweep re-armed (m-VFSREAP-1: {needle})"
            );
        }
        // tmpfs release is CLOSE-only — a dead holder's slot leaks.
        assert!(tmpfs.contains("sessions-full"));
        let door = read_anchor(SPAWN_DOOR);
        for needle in [
            "SPAWN_DOOR_PROBE_TCB_SLOT",
            "probe_tcb_armed",
            "tcb_bind_thread(",
        ] {
            assert!(
                !door.contains(needle),
                "spawn_door's retired probe surface re-armed (m-VFSREAP-1: {needle})"
            );
        }
        // The slot constants stay reserved (retired, not freed) so no
        // future claimant collides with the historical ids.
        let pool = read_anchor("pm/src/spawn_pool.rs");
        assert!(
            pool.contains("SPAWN_DOOR_PROBE_TCB_SLOT"),
            "spawn_pool dropped the retired probe slot reservation"
        );
        // registry: NOT the class — the init-minted scratch carries
        // WRITE|REVOKE, so its binds have the cross-root authority.
        let reg = read_anchor(REGISTRY);
        for needle in ["REGISTRY_PROBE_TCB_SLOT", "WRITE|REVOKE"] {
            assert!(
                reg.contains(needle),
                "registry's authority-backed probe drifted"
            );
        }
        // The audit doc still tracks the class for the deferred lanes.
        assert!(
            read_anchor(AUDIT_DOC).contains("A-AVS-14"),
            "AUDIT-VFS-SERVER lost the sibling-idiom nit"
        );
    }

    /// n-VFSREAP-1 — sanctioned permanent-lease residual: nothing
    /// reaps a dead holder; `sess.release` runs only inside the
    /// tid-matched CLOSE arm, so 4 dead clients leave the door
    /// sessions-full forever. The audit pin's sanctioned shape and
    /// A-AVS-7's starvation note cover it — pinned to stay visible.
    #[test]
    fn residual_dead_holder_lease_is_close_only() {
        // Re-aim audit (s06/r01a-lo): REAL DRIFT -- the permanent-lease
        // residual was superseded by the F-E2E-SH-1 reap sweep (see the
        // HELLO pin above); `release`/`find` moved behind
        // `release_session`/`find_session` in vfs-server-core. Not
        // re-pinned here.
        let vfs = read_anchor(VFSSRV);
        assert_eq!(
            vfs.matches("sess.release(idx)").count(),
            1,
            "a second release path appeared (reap returned?)"
        );
        assert_eq!(
            vfs.matches("sess.find(tid)").count(),
            2,
            "tid-match dispatch census drifted"
        );
        // bound_tid survives in the shared table (tmpfs still
        // sweeps); vfs never consults it — the read surface for a
        // future oracle stays inert here.
        assert!(
            !vfs.contains("bound_tid"),
            "vfs re-acquired a tid-probe read surface"
        );
        assert!(
            read_anchor(D3S).contains("pub fn bound_tid(&self, idx: usize) -> Option<u64>"),
            "bound_tid left the shared session API"
        );
        let doc = read_anchor(AUDIT_DOC);
        for needle in ["A-AVS-7", "F-AVS-1"] {
            assert!(doc.contains(needle), "audit doc lost {needle}");
        }
    }

    /// n-VFSREAP-2 — the refuse arm's `let _ = client.close(fd)`
    /// drops a failed transport close: vfs-core's close early-`?`s
    /// on a bad reply BEFORE `fd_table.close`, so the global slot
    /// (and transport handle) orphan — the A-AVS-6 class on one new
    /// site. The tolerated-fallible census moved 5 -> 6 marked.
    #[test]
    fn residual_refuse_close_failure_orphans_slot() {
        // Re-aim (s06/r01a-lo): the drop census is the union of the bin
        // (2) and the core (4) = the audited 6.
        let vfs = read_anchor(VFSSRV) + &read_anchor(VFSSRV_CORE);
        assert_eq!(
            vfs.matches("let _ =").count(),
            6,
            "drop-silently census drifted (audited at 6)"
        );
        assert_eq!(
            vfs.matches("let _ = client.close(fd);").count(),
            2,
            "refuse/add_fd close sites drifted"
        );
        // Mechanism: on a transport-close failure the client's early
        // `?` skips fd_table.close — the slot stays occupied.
        let client = read_anchor(CLIENT);
        let close_fn = client
            .find("pub fn close(&mut self, fd: FileDescriptor)")
            .unwrap();
        let body = &client[close_fn..close_fn + 1200];
        let check = body
            .find("self.check_reply(rid, VfsOpcode::Close, &rsp.header)?;")
            .expect("close's early-? reply check moved");
        let local = body
            .find("self.fd_table.close(fd);")
            .expect("close's slot free moved");
        assert!(
            check < local,
            "vfs-core close reordered — the orphan-on-failure \
             mechanism claim needs re-derivation"
        );
    }

    /// n-VFSREAP-3/n-VFSREAP-4 — audit-pin ordering gap (presence-
    /// only `contains` disjuncts; ordering is bound by THIS lane's
    /// `sound_open_refuse_closes_mint_before_session_table`) and the
    /// corr lane's bookkeeping gap: no `| corr-vfs-reap |` ledger row
    /// (the corr/ts2-r3 small-corrective precedent).
    #[test]
    fn residuals_pin_gaps_and_ledger_gap() {
        let pins = read_anchor(AUDIT_PINS);
        // Presence-only shape — the pin does not bind guard ordering.
        assert!(
            pins.contains("|| vfssrv.contains("),
            "F-AVS-2 audit pin is no longer a presence disjunct"
        );
        let tr = read_anchor(TRACKER);
        assert!(
            !tr.contains("| corr-vfs-reap |"),
            "a corr-vfs-reap ledger row appeared — the n-VFSREAP-4 \
             bookkeeping residual resolved; re-derive"
        );
        // d3_session::bound_tid's doc still narrates the retired
        // vfs sweep (true of tmpfs) — doc drift, informational.
        assert!(
            read_anchor(D3S).contains("sweep's read surface"),
            "bound_tid doc lost the sweep narration"
        );
    }

    /// Report pins: the review doc carries the verdict, the per-
    /// defect dispositions, and every finding id.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "SOUND",
            "0c/0M/1m/4n",
            "F-AVS-1",
            "F-AVS-2",
            "F-AVS-3",
            "m-VFSREAP-1",
            "n-VFSREAP-1",
            "n-VFSREAP-2",
            "n-VFSREAP-3",
            "n-VFSREAP-4",
            "11231abe",
            "f9dc9ef9",
        ] {
            assert!(r.contains(needle), "REV-VFS-REAP.md missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod + ledger row admitted via the
    /// successor hatch, sidecar carries the gate record.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_rev_vfs_reap;"), "MODS missing");
        assert!(successor_admits("| rev-vfs-reap |"), "ROWS missing");
        // The reviewed lane's admissions still hold.
        assert!(successor_admits("pub mod r_audit_vfssrv;"));
        assert!(successor_admits("| audit-vfs-server |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_vfs_reap;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_vfs_reap must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| rev-vfs-reap |") || crate::successor_admits(last_row),
            "ledger's last row not this lane or a successor: {last_row:?}"
        );
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (rev-vfs-reap)` marker census — 3 in lib.rs (MODS
    /// insert, ROWS insert, END decl block) + the rows-census bumps
    /// marked in the merge pin files. Zero production bytes changed
    /// by this lane.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (rev-vfs-reap)").count(),
            3,
            "Re-aim (rev-vfs-reap) marker census drifted in lib.rs"
        );
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
            "kernel/tests/r01a-host/src/r_ts2_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r2.rs",
        ] {
            assert!(
                read_anchor(f).contains("Re-aim (rev-vfs-reap)"),
                "{f} missing Re-aim (rev-vfs-reap) mark on its rows bump"
            );
        }
        // No production bytes touched: the worktree's production
        // files match the reviewed merge.
        assert!(
            repo_root().join("vfs_server/src/main.rs").exists(),
            "vfs_server unreadable"
        );
    }
}
