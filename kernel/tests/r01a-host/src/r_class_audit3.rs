//! Lane `audit-class-3` — the third class-scoped audit cycle
//! (`docs/audit-class-3.md`), verdict findings-filed **0c/0M/1m/5n**.
//! Read-only on production code: this module pins the census counts and the
//! conformant/violation mechanism shapes so the audited classes cannot grow
//! or shed a mitigation silently.
//!
//!   * C3-A (verdict-under-guard, act-after-drop): the 102-site `drop(`
//!     census — every sampled family consumes the verdict inside the hold,
//!     re-derives it under a fresh hold, or cleans up self-minted state.
//!   * C3-B (eviction-without-release): every registry/table eviction path
//!     pinned release-before / release-after / counted-retention.
//!   * C3-C (panic/wrap arithmetic on untrusted input): the four unchecked
//!     `phoff + i * size_of` ELF-header sites in init's loader are the known
//!     residual — pinned so a fifth site or a weakening of the checked twin
//!     trips immediately.
//!   * C3-D (try_lock failure paths): 44 occurrences, 9 kernel files, zero
//!     elsewhere — every failure arm is bail/defer/fallback/self-reporting.
//!
//! Findings pins bind the filed latent shapes verbatim so the future
//! corrective's diff is mechanically visible here.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audit-class-3.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-class-3.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC_DIR: &str = "kernel/src";

    const LOADER: &str = "init/src/loader.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const REGISTRY: &str = "registry/src/main.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    const USERLAND_RT_TOOLCALL: &str = "userland_rt/src/toolcall.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_ARCH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const VM: &str = "kernel/src/vm.rs";
    const IOMMU: &str = "kernel/src/iommu/mod.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const TIMER: &str = "kernel/src/arch/x86_64/timer.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const MICROTENSOR: &str = "llm_agent/src/microtensor.rs";

    /// Every .rs under `root_rel` (recursive), as (repo-rel path, text).
    fn rs_files(root_rel: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root().join(root_rel)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("dir unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .unwrap()
                        .to_string_lossy()
                        .to_string();
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    out.push((rel, String::from_utf8_lossy(&bytes).into_owned()));
                }
            }
        }
        out
    }

    /// `drop(` occurrences on lines that are call sites — `fn drop`,
    /// `impl Drop`/`Drop for`, `drop_in_place`, `ManuallyDrop`, and
    /// `drop.` receivers are excluded; the predicate is recorded verbatim
    /// in docs/audit-class-3.md so the census is reproducible.
    fn drop_callsites(text: &str) -> usize {
        text.lines()
            .map(|ln| {
                if ln.contains("drop(")
                    && !(ln.contains("fn drop")
                        || ln.contains("Drop for")
                        || ln.contains("impl Drop")
                        || ln.contains("drop_in_place")
                        || ln.contains("ManuallyDrop")
                        || ln.contains("drop."))
                {
                    ln.matches("drop(").count()
                } else {
                    0
                }
            })
            .sum()
    }

    fn u_ledger() -> String {
        let doc = read_anchor(TRACK_U);
        let pos = doc
            .lines()
            .position(|l| l.trim() == "## U-ledger")
            .expect("## U-ledger heading missing");
        doc.lines().skip(pos + 1).collect::<Vec<_>>().join("\n")
    }

    // ---------------------------------------------------------------
    // C3-D — try_lock census + failure-arm classification
    // ---------------------------------------------------------------

    /// (i) The exact per-file `try_lock` occurrence census (substring
    /// count incl. doc mentions) — 44 total, confined to the pinned
    /// 9-file kernel set; a new site ANYWHERE (kernel or userland)
    /// trips this before the audit reruns.
    #[test]
    fn c3d_try_lock_census_exact() {
        const EXPECTED: &[(&str, usize)] = &[
            ("kernel/src/arch/x86_64/syscall.rs", 12),
            ("kernel/src/ipc/endpoint.rs", 13), /* Re-aim (sweep-w16-census): endpoint.rs try_lock sites 12 -> 13 */
            ("kernel/src/sched/scheduler.rs", 9),
            ("kernel/src/serial.rs", 3),
            ("kernel/src/iommu/mod.rs", 2),
            ("kernel/src/mm/vmm.rs", 2),
            ("kernel/src/vm.rs", 2),
            ("kernel/src/cap/space.rs", 1),
            // Re-aim (class3-corr): F-C3D-1 removed the vestigial
            // timer.rs arm — the census dropped to 43 in 8 files.
        ];
        let mut total = 0usize;
        let mut seen = std::collections::BTreeMap::new();
        for (rel, text) in rs_files(SRC_DIR) {
            let n = text.matches("try_lock").count();
            if n > 0 {
                seen.insert(rel, n);
            }
            total += n;
        }
        for &(file, n) in EXPECTED {
            assert_eq!(
                seen.remove(file),
                Some(n),
                "try_lock count drifted in {file}"
            );
        }
        assert!(
            seen.is_empty(),
            "new try_lock file(s) outside the pinned set: {seen:?}"
        );
        assert_eq!(
            total, 44,
            /* Re-aim (sweep-w16-census): try_lock total 43 -> 44 */
            "kernel try_lock census drifted"
        );

        // Non-kernel surface: zero try_lock anywhere else.
        for dir in [
            "userland_rt",
            "registry",
            "vfs_server",
            "tmpfs",
            "init",
            "llm_agent",
            "vision_agent",
            "shared",
            "shell",
            "crates",
        ] {
            for (rel, text) in rs_files(dir) {
                assert_eq!(
                    text.matches("try_lock").count(),
                    0,
                    "try_lock surfaced outside kernel: {rel}"
                );
            }
        }
    }

    /// (ii) Every C3-D failure arm is one of the pinned shapes:
    /// bail-to-slowpath / defer-to-backlog / atomic-fallback /
    /// self-reporting — never a silent stale-live skip.
    #[test]
    fn c3d_failure_arms_hold() {
        let sc = read_anchor(SYSCALL_ARCH);
        // fastpath: every contended acquire bails to the slowpath
        assert!(
            sc.matches("None => return 0").count() >= 10,
            "syscall fastpath bail arms missing"
        );
        assert!(
            sc.matches("current_entry.tcb.reply_owed = Some(reply_idx)")
                .count()
                == 21, /* Re-aim (ipc-fase1): +1 — bound-buffer fastpath re-defer site */
            "fastpath reply_owed defer idiom count drifted"
        );

        let ep = read_anchor(ENDPOINT);
        assert!(
            ep.matches("try_lock()?").count() >= 5,
            "endpoint ?-propagation arms missing"
        );

        let sched = read_anchor(SCHED);
        assert!(
            sched.contains("TimerImpl::set_oneshot(10)"),
            "tick try_lock contention no longer re-arms the oneshot"
        );
        assert!(
            sched.contains("deferred_ipc_purge") && sched.contains("DROPPED_IPC_PURGES"),
            "CAP_SPACE-busy purge lost its deferred backlog + drop counter"
        );
        assert!(
            sched.contains("ensure_fpu_saved_in_queue"),
            "FPU try_lock family changed shape"
        );

        let vm = read_anchor(VM);
        assert!(
            vm.contains("dying_mirror.load"),
            "vCPU kick lost the dying_mirror contention fallback"
        );

        let serial = read_anchor(SERIAL);
        assert!(
            serial.contains("[uart] held ring busy — lock held at panic"),
            "panic-time ring dump lost its busy self-report"
        );

        let iommu = read_anchor(IOMMU);
        assert!(
            iommu.contains("try_lock") && iommu.contains(".unwrap_or(0)"),
            "iommu ISR bound-read lost the contended-skip arm"
        );
    }

    /// (iii) F-C3D-1 CLOSED (class3-corr): the vestigial timer arm is
    /// gone — the hot IRQ path never takes a contended lock on
    /// cores != 0. Assert absence.
    #[test]
    fn c3d_timer_dead_arm_shape() {
        let t = read_anchor(TIMER);
        assert!(
            !t.contains("cpu != 0 && tick % 100 == 0"),
            "timer dead-debug arm returned — F-C3D-1 regressed"
        );
        assert!(
            !t.contains("let _ = q;"),
            "timer dead-debug arm returned — F-C3D-1 regressed"
        );
    }

    // ---------------------------------------------------------------
    // C3-A — verdict-under-guard, act-after-drop
    // ---------------------------------------------------------------

    /// (iv) The `drop(` call-site census — 102 sites across the pinned
    /// file set; any new explicit guard drop (the R-1 shape's surface)
    /// is a visible diff here.
    #[test]
    fn c3a_drop_callsite_census_exact() {
        const EXPECTED: &[(&str, usize)] = &[
            ("kernel/src/vm.rs", 1),
            (
                "kernel/src/arch/x86_64/syscall.rs",
                31, /* Re-aim (ipc-fase1): +1 — bound-buffer fastpath drops the entry lock before phys-address copy */
            ),
            ("kernel/src/cap/space.rs", 10),
            ("kernel/src/iommu/mod.rs", 1),
            ("kernel/src/sched/pi_selftest.rs", 1),
            (
                "kernel/src/sched/scheduler.rs",
                44, /* Re-aim (ipc-fase5): +1 — LAPSED leg drop(q) */ /* Re-aim (merge-corr-ipc-fase3) */
            ),
            ("kernel/src/platform/broker/broker.rs", 3),
            (
                "kernel/src/syscall/mod.rs",
                9, /* Re-aim (corr-exp-irq): -1 — the dead-notif sweep leg moved to abi.rs drain_pending_irq_deliveries */
            ),
            (
                "kernel/src/syscall/abi.rs",
                1, /* Re-aim (corr-exp-irq): +1 — drop(registry) in the deferred sweep */
            ),
            ("kernel/src/mm/vmm.rs", 1),
            ("kernel/src/mm/tlb.rs", 3),
            (
                "kernel/src/vm/guest_apic_runtime.rs",
                1, /* Re-aim (corr-ext-smp-pins): the ext-smp-concurrency grant's new bus runtime has drop(bus) at :315 */
            ),
        ];
        let mut seen = std::collections::BTreeMap::new();
        let mut total = 0usize;
        for (rel, text) in rs_files(SRC_DIR) {
            let n = drop_callsites(&text);
            if n > 0 {
                seen.insert(rel, n);
            }
            total += n;
        }
        for &(file, n) in EXPECTED {
            assert_eq!(
                seen.remove(file),
                Some(n),
                "drop() census drifted in {file}"
            );
        }
        assert!(
            seen.is_empty(),
            "new drop() callsites outside the pinned set: {seen:?}"
        );
        assert_eq!(
            total, 106, /* Re-aim (corr-ext-smp-pins): +1 -- guest_apic_runtime drop(bus) */
            /* Re-aim (ipc-fase5): +1 — LAPSED leg drop(q) */
            /* Re-aim (merge-corr-ipc-fase3): +1 — reply_leg/discard helper drop */ /* Re-aim (ipc-fase1): +1 — arch fastpath entry-lock drop before phys-address copy */
            "kernel drop() census drifted"
        );
    }

    /// (v) The conformant families' mitigations stay in place: post-hold
    /// re-poll contract, insert-hold dedupe re-check, preflight-latch
    /// rollback, and the one-hold indivisible mark+commit.
    #[test]
    fn c3a_mitigation_shapes_hold() {
        let sm = read_anchor(SYSCALL_MOD);
        assert!(
            sm.contains("a mutation racing this window re-polls itself"),
            "uart_claim_poll post-hold contract wording removed — the drop-then-poll window is only safe under it"
        );
        assert!(
            sm.contains("The poll is run with zero locks held"),
            "zero-locks poll contract dropped"
        );
        assert!(
            sm.matches("crate::serial::uart_claim_poll();").count() >= 4,
            "uart_claim_poll chokepoint sites drifted below the restored wave4-r2 set"
        );

        let cs = read_anchor(CAP_SPACE);
        assert!(
            cs.contains("re-check the (claim, table_index) dedupe inside"),
            "m-36-1 insert-hold dedupe re-check removed — the pre-route check is NOT atomic with insert"
        );
        assert!(
            cs.contains("release_preflight_latches"),
            "vcpu preflight lost its drop-then-rollback ladder"
        );
        assert!(
            cs.contains("claim_binding_keys") && cs.contains("unbind_irq_lines_for_claim"),
            "claim-edge teardown lost its IRQ-line release leg"
        );

        let sched = read_anchor(SCHED);
        assert!(
            sched.contains("mark_dying_commit_pending_exit"),
            "dying+committed indivisible-mark entry point gone"
        );

        let tlb = read_anchor(TLB);
        assert!(
            tlb.contains("TLB_COORDINATOR.lock()"),
            "TLB shootdown lost its serialising coordinator hold"
        );
    }

    // ---------------------------------------------------------------
    // C3-B — eviction-without-release
    // ---------------------------------------------------------------

    /// (vi) Every enumerated eviction path still releases its backing —
    /// or documents the retention. Order pins catch a reordered
    /// remove-before-release regression.
    #[test]
    fn c3b_evictions_still_release() {
        let reg = read_anchor(REGISTRY);
        let revoke = reg
            .find("let _ = cnode_revoke(self.services[i].1);")
            .expect("registry release() no longer revokes the row cap");
        let swap = reg
            .find("self.services[i] = self.services[self.count - 1];")
            .expect("registry swap-remove gone");
        assert!(
            revoke < swap,
            "registry release() revokes AFTER the swap-remove — the cap escapes"
        );
        assert!(
            reg.contains("tcb_bind_thread"),
            "dead-holder sweep lost its liveness proof"
        );

        let tmp = read_anchor(TMPFS);
        assert!(
            tmp.contains("files[f].used = false;") && tmp.contains("files[f].len = 0;"),
            "tmpfs DELETE arm changed — recheck C3-B-2 remanence"
        );
        assert!(
            tmp.contains("SESS_STAGE") && tmp.contains("fill(0)"),
            "session stage clear gone"
        );

        let abi = read_anchor(ABI);
        assert!(
            abi.contains("release_msi_route(&route)")
                && abi.contains("MSI_VECTORS.lock().free(route.vector)"),
            "dead-notification evict no longer returns route+vector"
        );

        let sched = read_anchor(SCHED);
        assert!(
            sched.contains("evict_stale_timer_events") && sched.contains("q.timer_queue = rebuilt"),
            "stale-timer reclaim removed — full now means accumulated garbage again"
        );

        let hand = read_anchor(HANDOFF);
        let unmap = hand
            .find("revoke_domain_mappings(dom)")
            .expect("revoke_device lost the domain unmap");
        let inact = hand
            .find("entry.active = false;")
            .expect("revoke_device lost the active flag");
        assert!(
            unmap < inact,
            "virtio entry marked inactive before its mappings unwind"
        );

        let door = read_anchor(SPAWN_DOOR);
        assert!(
            door.contains("tcb_delete(band.tcb_slot)")
                && door.contains("revoke_band(band)")
                && door.contains("pool.release(index)"),
            "dead-band reap lost a release leg"
        );
    }

    /// (vii) F-C3B-1 CLOSED (class3-corr): the record is consumed only
    /// when destroy fully settled; a partial-destroy Err retains it in
    /// the bounded 8-slot table instead of dropping it silently.
    #[test]
    fn c3b_pending_exit_lossy_consume_pinned() {
        let sched = read_anchor(SCHED);
        assert!(
            sched.contains("process exit: vspace destroy FAILED")
                && sched.contains("RETAINED — partial destroy, bounded"),
            "F-C3B-1 regressed — the retained-record arm is gone"
        );
        assert!(
            !sched.contains("(record dropped)"),
            "F-C3B-1 regressed — lossy consume wording returned"
        );
        assert!(
            sched.contains("vspace already destroyed")
                && sched.contains("vspace incarnation superseded")
                && sched.contains("vspace incarnation unknown"),
            "F-C3B-1 settled-classification lost — recheck reap semantics"
        );
        // The record is consumed even when destroy refused for a
        // non-active reason — the logged-dropped arm exists.
        let idx = sched
            .find("fn reap_exited_thread")
            .expect("reap_exited_thread gone");
        // Re-aim (class3-r1-corr): the delete leg is now the
        // incumbent-gated `if let` + match form (wider window), but
        // delete still precedes the resolved gate's consume.
        let body = &sched[idx..idx + 5200.min(sched.len() - idx)];
        let del = body
            .find("delete_thread_reaping(thread_idx, Some(thread_generation))")
            .expect("reap delete leg gone");
        let res = body.find("let resolved =").expect("resolved gate gone");
        assert!(
            del < res,
            "reap order changed — delete must precede the record consume"
        );
    }

    // ---------------------------------------------------------------
    // C3-C — unchecked arithmetic on untrusted input
    // ---------------------------------------------------------------

    /// (viii) The unchecked-ELF-arithmetic census is exact: exactly four
    /// `phoff + i * size_of` sites and one checked twin. A fifth
    /// unchecked site, or the twin losing its `checked_add`, trips here.
    #[test]
    fn c3c_unchecked_elf_arithmetic_census() {
        let ld = read_anchor(LOADER);
        // Re-aim (class3-corr): F-C3C-1 closed — every phdr-table
        // consumer is gated by the shared `phdr_table_in_bounds` helper
        // (5 call sites + the def itself = 6) and carries per-entry
        // `checked_add(i.checked_mul(..))` arithmetic (5 sites). The
        // unchecked forms must be ZERO, not just censused.
        assert_eq!(
            ld.matches("phoff + i * size_of::<Elf64_Phdr>()").count()
                + ld.matches("ehdr.e_phoff as usize + i * size_of::<Elf64_Phdr>()")
                    .count(),
            0,
            "an unchecked phdr-offset site reappeared — F-C3C-1 regressed"
        );
        assert_eq!(
            ld.matches("phdr_offset + size_of::<Elf64_Phdr>() > elf_data.len()")
                .count(),
            0,
            "an unchecked phdr-end bound site reappeared — F-C3C-1 regressed"
        );
        assert_eq!(
            ld.matches("checked_add(i.checked_mul").count(),
            5,
            "checked phdr-entry arithmetic census drifted (one per consumer)"
        );
        assert_eq!(
            ld.matches("phdr_table_in_bounds(ehdr").count(),
            6,
            "shared phdr-table gate census drifted (5 consumers + 1 def)"
        );
        assert!(
            ld.matches("frame_band_limit").count() >= 5,
            "spawn_agent band bound weakened — F-C3C-1 staging leg regressed"
        );
        assert!(
            ld.contains("p_filesz > p_memsz"),
            "segment validator lost — F-C3C-1 staging leg regressed"
        );
        assert_eq!(
            ld.matches("p_vaddr + p_memsz + 0xFFF").count(),
            2,
            "unchecked extent arithmetic census drifted (1 live + 1 comment)"
        );
        // spawn_agent's staging loop carries NO explicit band bound —
        // the virtio twin's VIRTIO_DRIVER_FRAME_END gate proves the
        // shape; pin that the gate exists exactly on that loop.
        assert!(
            ld.matches("VIRTIO_DRIVER_FRAME_END").count() >= 3,
            "virtio-driver band bound weakened"
        );
    }

    /// (ix) The bounded request-path arithmetic stays bounded —
    /// spawn-door name cap, tmpfs/vfs fd gates, registry window decode.
    #[test]
    fn c3c_bounded_paths_stay_bounded() {
        let sd = read_anchor(SPAWN_DOOR);
        assert!(
            sd.contains("SPAWN_MAX_NAME_BYTES"),
            "spawn-door name lost its 28-byte cap — member build can overflow [u8;40]"
        );
        let tmp = read_anchor(TMPFS);
        assert!(
            tmp.contains("fd >= D3_VFS_MAX_FDS as u64 || !sess.owns_fd(idx, fd + 1)"),
            "tmpfs fd gate loosened"
        );
        assert!(
            tmp.contains("tf.cursor + len > TMPFS_FILE_CAP as u64"),
            "tmpfs write extent cap loosened"
        );
        let vs = read_anchor(VFS_SERVER);
        // Re-aim (class3-corr): F-C3C-2 closed — the wire-supplied
        // count goes through checked_mul before any use.
        assert!(
            vs.contains("(count as usize).checked_mul(512)"),
            "vfs provider stream-width lost its checked_mul — F-C3C-2 regressed"
        );
        assert_eq!(
            vs.matches("count as usize * 512").count(),
            0,
            "unchecked stream-width arithmetic reappeared — F-C3C-2 regressed"
        );
        let rt = read_anchor(USERLAND_RT_TOOLCALL);
        assert!(
            rt.contains("saturating_sub"),
            "toolcall pull arithmetic lost its saturating bound"
        );
        let mt = read_anchor(MICROTENSOR);
        // F-C3C-3: the fail-closed expect()s on tensor dims pinned.
        assert!(
            mt.matches(".checked_mul(").count() >= 3,
            "microtensor checked_mul family weakened"
        );
    }

    // ---------------------------------------------------------------
    // Lane bookkeeping
    // ---------------------------------------------------------------

    /// (x) Report + sidecar exist with the required verdict content.
    #[test]
    fn report_and_sidecar_present() {
        assert!(
            anchor_path(REPORT_MD).exists(),
            "docs/audit-class-3.md missing"
        );
        let r = read_anchor(REPORT_MD);
        assert!(r.contains("0c/0M/1m/5n"), "report lacks the verdict tally");
        assert!(r.contains("check-abi-freeze"), "report lacks gate listing");
        assert!(r.contains("F-C3C-1"), "report lacks the finding IDs");
        assert!(
            anchor_path(SIDECAR).exists(),
            "audit-class-3.cmd.txt missing"
        );
    }

    /// (xi) The ledger row is the LAST row of the U-ledger table.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let last = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("| "))
            .expect("no table rows under ## U-ledger");
        assert!(
            last.trim_start().starts_with("| audit-class-3 |")
                || crate::successor_admits(last.trim_start()),
            "ledger row is not at END — last row is `{last}`"
        );
    }

    /// (xii) `pub mod r_class_audit3;` is the LAST `pub mod` in lib.rs.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod lines");
        assert!(
            last_mod.trim() == "pub mod r_class_audit3;"
                || crate::successor_admits(last_mod.trim()),
            "pub mod r_class_audit3; is not at lib.rs END — last mod is `{last_mod}`"
        );
        assert_eq!(
            lib.matches("pub mod r_class_audit3;").count(),
            1,
            "r_class_audit3 declared more than once"
        );
    }

    /// (xiii) This lane's own re-aim markers — the census of
    /// `Re-aim (audit-class-3)` occurrences across the crate is exact.
    #[test]
    fn reaim_census() {
        // lib.rs: MODS insert comment + ROWS insert comment (2 — the
        // decl-block marker became `Re-aim (class3-corr)` when the
        // class-2 chain merged first); this file: the doc line + the
        // match needle + the assert message (3).
        const REAIM_MARKERS: usize = 5;
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut n = 0usize;
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                n += String::from_utf8_lossy(&std::fs::read(&p).unwrap())
                    .matches("Re-aim (audit-class-3)")
                    .count();
            }
        }
        assert_eq!(n, REAIM_MARKERS, "Re-aim (audit-class-3) census drifted");
    }

    /// (xiv) kernel/src recount — Re-aim (class3-corr): re-derived at
    /// the merged base + this corrective's scheduler/timer/net drift
    /// (+226 vs the audit's cut — class-2 chain + wave4-r2/conf-r2
    /// reviews landed on base between branch and merge).
    #[test]
    fn recount_cells_unchanged() {
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        for (_rel, text) in rs_files(SRC_DIR) {
            files += 1;
            loc += text.matches('\n').count();
            unsafe_n += text.matches("unsafe {").count()
                + text.matches("unsafe fn").count()
                + text.matches("unsafe impl").count();
            asm_n += text.matches("asm!").count();
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe -> 645 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */ /* Re-aim (merge succ-table): verified at merged truth */ // Re-aim (merge wave-a-c1): +111 — class-2-r3's production edits (evicted-gated park, owner-verdict drain, queue bound) were not re-derived at their merge; measured at merged truth. // Re-aim (class3-corr): kernel/src recount re-derived at post-corrective truth (sched retained-record + timer-arm edits).            "kernel/src recount drifted — re-derive at merged truth" /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
         /* heal (w25-heal-derived, r_class_audit3::recount_cells_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
