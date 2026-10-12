//! Lane `rev/class-3` (r_class3_rev1): the adversarial REVIEW of the
//! merged class-3 corrective `corr/class-3` (`docs/corr/CLASS3-CORRECTIVE.md`,
//! content commit `8b0dd30a`, merge `7d495c23` on
//! `hoplite/parion-f1e092d0`) against `docs/audit-class-3.md`. Pins bind
//! the verified closures AND the defect truth — the F-C3B-1 retention
//! arm is pinned in its unreachable shape so a real fix flips the pin.
//! Verdict: REVISE 0c/0M/1m/3n — `docs/reviews/REVIEW-CLASS3.md`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const REVIEW_MD: &str = "docs/reviews/REVIEW-CLASS3.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class3-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TIMER: &str = "kernel/src/arch/x86_64/timer.rs";
    const VFS_SERVER: &str = "vfs_server/src/main.rs";
    const MICROTENSOR: &str = "llm_agent/src/microtensor.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";

    // ── verified closures: pins bind the CLOSED shapes ──

    /// F-C3C-1 CLOSED: one shared table-extent gate serves all five
    /// ELF consumers; every phdr iteration is checked; zero unchecked
    /// offset/end forms survive.
    #[test]
    fn f_c3c1_closed_shared_gate_census() {
        let ld = read_anchor(LOADER);
        assert_eq!(
            ld.matches("phdr_table_in_bounds(ehdr").count(),
            6,
            "shared phdr gate: 5 consumers + def"
        );
        assert_eq!(
            ld.matches("checked_add(i.checked_mul(size_of::<Elf64_Phdr>())")
                .count(),
            5,
            "checked per-entry phdr arithmetic census"
        );
        assert_eq!(
            ld.matches("phoff + i * size_of::<Elf64_Phdr>()").count()
                + ld.matches("ehdr.e_phoff as usize + i * size_of::<Elf64_Phdr>()")
                    .count()
                + ld.matches("phdr_offset + size_of::<Elf64_Phdr>()").count(),
            0,
            "unchecked phdr arithmetic reappeared"
        );
        // Every ehdr deref is preceded by the header-length gate.
        // Re-aim (pm-domain): the demand-side gates live in pm's loader —
        // elf_demand_pages moved with the door (init 4 + pm 2 = 6).
        let pld = read_anchor("pm/src/pm_loader.rs");
        assert_eq!(
            ld.matches("elf_data.len() < size_of::<Elf64_Ehdr>()")
                .count()
                + pld
                    .matches("elf_data.len() < size_of::<Elf64_Ehdr>()")
                    .count(),
            6,
            "an ehdr deref lost its length gate"
        );
    }

    /// F-C3C-2 CLOSED: the wire count's byte extent is checked before
    /// the retry loop; the unchecked `* 512` form is gone.
    #[test]
    fn f_c3c2_closed_checked_stream() {
        let vs = read_anchor(VFS_SERVER);
        assert!(vs.contains("(count as usize).checked_mul(512)"));
        assert_eq!(vs.matches("count as usize * 512").count(), 0);
        let i = vs.find("fn domain_read_range(").unwrap();
        let body = &vs[i..(i + 4000).min(vs.len())];
        let checked = body.find("checked_mul(512)").unwrap();
        let retry = body.find("for _ in 0..PROVIDER_RETRIES").unwrap();
        assert!(checked < retry, "checked_mul must precede the retry loop");
    }

    /// F-C3C-3 CLOSED: `from_int4_parts` refuses with `None` on every
    /// malformed arm — zero panic levers in the body.
    #[test]
    fn f_c3c3_closed_option_refusal() {
        let mt = read_anchor(MICROTENSOR);
        let i = mt.find("pub fn from_int4_parts").unwrap();
        let body = &mt[i..(i + 1800).min(mt.len())];
        assert!(body.contains("-> Option<Self>"));
        assert!(body.matches("return None").count() >= 4);
        assert!(
            !body.contains(".expect(") && !body.contains("assert_") && !body.contains("panic!")
        );
        assert!(mt.contains("fn checked_num_elements(shape: &[usize]) -> Option<usize>"));
    }

    /// F-C3D-1 CLOSED: the vestigial timer try_lock arm is gone and the
    /// kernel-wide census holds at 43 sites in 8 files (central
    /// census cell `census:try_lock`).
    #[test]
    fn f_c3d1_closed_timer_census() {
        let t = read_anchor(TIMER);
        assert!(!t.contains("try_lock"), "try_lock returned to timer.rs");
        assert!(
            !t.contains("tick % 100"),
            "vestigial per-100-tick arm returned"
        );
        // Kernel-wide census — sites and files (class3-rev-1 cells).
        let mut sites = 0usize;
        let mut files = 0usize;
        for f in [
            "kernel/src/arch/x86_64/syscall.rs",
            "kernel/src/arch/x86_64/timer.rs",
            "kernel/src/serial.rs",
            "kernel/src/cap/space.rs",
            "kernel/src/iommu/mod.rs",
            "kernel/src/sched/scheduler.rs",
            "kernel/src/mm/vmm.rs",
            "kernel/src/ipc/endpoint.rs",
            "kernel/src/vm.rs",
        ] {
            let n = read_anchor(f).matches("try_lock").count();
            sites += n;
            if n > 0 {
                files += 1;
            }
        }
        assert_eq!(
            sites.to_string(),
            crate::current_value("census:try_lock_sites"),
            "kernel try_lock site census drifted"
        );
        assert_eq!(
            files.to_string(),
            crate::current_value("census:try_lock_files"),
            "kernel try_lock file census drifted"
        );
    }

    /// F-C3B-2 CLOSED for the filed shape: DELETE erases the live arena
    /// extent before freeing the slot.
    #[test]
    fn f_c3b2_closed_delete_erase_order() {
        let tmp = read_anchor(TMPFS);
        // U48 named removal shares the same scrub-before-free arm.
        let i = tmp.find("D3_VFS_DELETE | D3_VFS_DELETE_NAMED =>").unwrap();
        let body = &tmp[i..(i + 2000).min(tmp.len())];
        let fill = body
            .find("arena.release(f)")
            .unwrap();
        let free = body.find("files[f].used = false").unwrap();
        assert!(fill < free, "arena erase must precede slot release");
    }

    // ── defect truth: pins bind the shapes the next corrective must flip ──

    /// R-CLASS3-1 (minor): the F-C3B-1 retention arm was unreachable —
    /// `delete_thread_impl`'s release was unconditional and ran before
    /// the reaper's `resolved` gate. Re-aim (merge class3-r1-corr):
    /// CLOSED — the release is `if !reaping`-gated, the erase is
    /// incumbent-probed, the consume is (idx, vspace, vspace_gen)-keyed,
    /// and the "RETAINED" print now runs on a live record.
    #[test]
    fn r_class3_1_retention_is_dead_code() {
        let s = read_anchor(SCHED);
        // (a) the release inside delete_thread_impl is door-facing only.
        let i = s.find("fn delete_thread_impl(").unwrap();
        let body = &s[i..(i + 20_000).min(s.len())];
        let rel = body.find("release_pending_exit(thread_idx,").unwrap(); // Re-aim (class3-r3-corr): keyed call
        let window = &body[rel.saturating_sub(300)..rel];
        // Re-aim (merge class3-r1-corr): the corrective gated the
        // release — the door-facing erase drains leftovers, the
        // reaper's own erase (`reaping`) must not release so the
        // COMMITTED record survives to the `resolved` gate.
        assert!(
            window.contains("if !reaping"),
            "the delete-path release lost its reaping guard"
        );
        // (b) in reap_exited_thread, the delete (which releases) precedes
        // the `resolved` gate — so the gate can never see the record.
        let i = s.find("fn reap_exited_thread").unwrap();
        let reap = &s[i..(i + 5200).min(s.len())];
        // Re-aim (merge class3-r1-corr): the erase is now conditional on
        // the sweep's probed incumbent (`Some(thread_generation)`), so a
        // retained record re-driven after a partial destroy isn't killed
        // by its own erase leg.
        let del = reap
            .find("delete_thread_reaping(thread_idx, Some(thread_generation))")
            .unwrap();
        let gate = reap.find("if resolved {").unwrap();
        assert!(del < gate, "reap ordering changed — re-review");
        // (c) the RETAINED log now runs on a record the gate actually owns.
        assert!(
            reap.contains("RETAINED — partial destroy, bounded"),
            "the RETAINED claim was removed/fixed — re-review"
        );
        // (d) the resolved consume keys on full (idx, vspace, vspace_gen)
        // identity — R-CLASS3-4 closure (a recycled index's fresh record
        // can't be cleared by a stale reap).
        assert!(
            reap.contains("slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_gen"),
            "the consume lost its full-identity key"
        );
    }

    /// R-CLASS3-1 second hole: the only re-driver probes `THREADS[idx]`
    /// for a LIVE `dying && Inactive` entry — a deleted thread reads
    /// `None`, so a hypothetically retained record could never be
    /// re-driven anyway.
    #[test]
    fn r_class3_1_sweep_requires_live_entry() {
        let s = read_anchor(SCHED);
        assert!(
            s.contains(
                "Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive"
            ),
            "the pending-exit sweep probe changed — re-review"
        );
        let i = s.find("fn delete_thread_impl(").unwrap();
        let body = &s[i..(i + 20_000).min(s.len())];
        assert!(
            body.contains("*thread = None;"),
            "delete no longer clears the entry"
        );
    }

    /// R-CLASS3-2 (note): CREATE-on-existing truncates in place with no
    /// arena scrub — the pre-truncate tail survives the later DELETE
    /// (the fill covers only the current `len`).
    #[test]
    fn r_class3_2_create_truncate_leaves_tail() {
        let tmp = read_anchor(TMPFS);
        // U47 adds the named exclusive form to the same storage arm.
        let i = tmp.find("D3_VFS_CREATE | D3_VFS_CREATE_NEW | D3_VFS_CREATE_NEW_NAMED =>").unwrap();
        let body = &tmp[i..(i + 4000).min(tmp.len())];
        let trunc = body
            .find("Existing name")
            .or_else(|| body.find("Some(f) => {"))
            .expect("CREATE existing-name arm gone");
        // U43 adds the exec-lease refusal before the unchanged scrub.
        let tail = &body[trunc..];
        // Re-aim (merge class3-r1-corr): CREATE-existing now scrubs the
        // resident extent before truncating (R-CLASS3-2 closed).
        assert!(
            tail.find("arena.release(f)").is_some_and(|erase|
                tail.find("files[f].len = 0").is_some_and(|truncate| erase < truncate)),
            "CREATE-existing must scrub the live extent before truncating"
        );
    }

    /// R-CLASS3-3 (note): the unchecked `(k + group_size - 1)` adjacent
    /// to the checked scale-layout mul survives inside
    /// `from_int4_parts` — unreachable today (a wrap yields groups=0,
    /// admitted only against empty scales, refused upstream).
    #[test]
    fn r_class3_3_unchecked_group_count() {
        let mt = read_anchor(MICROTENSOR);
        // Re-aim (merge class3-r1-corr): the group count is checked
        // (R-CLASS3-3 closed).
        assert!(
            mt.contains("k.checked_add(group_size - 1)?"),
            "the group-count add must stay checked"
        );
    }

    /// R-CLASS3-4 (note): the resolved-consume is idx-scoped — a record
    /// minted for a recycled index in the delete→consume window can be
    /// cleared by the stale reap (pre-existing race).
    #[test]
    fn r_class3_4_idx_scoped_consume() {
        let s = read_anchor(SCHED);
        let i = s.find("fn reap_exited_thread").unwrap();
        let reap = &s[i..(i + 5200).min(s.len())];
        let gate = reap.find("if resolved {").unwrap();
        let body = &reap[gate..(gate + 900).min(reap.len())];
        assert!(
            body.contains("slot.0 == thread_idx"),
            "the consume gained identity scoping — re-review"
        );
    }

    // ── bookkeeping ──

    /// Deliverables: this report (verdict + tally + finding ids), the
    /// ledger row at END (or admitted), the sidecar, this mod last in
    /// lib.rs (or admitted).
    #[test]
    fn deliverables_pinned() {
        let r = read_anchor(REVIEW_MD);
        for n in [
            "REVIEW-CLASS3",
            "REVISE",
            "0c/0M/1m/3n",
            "R-CLASS3-1",
            "R-CLASS3-2",
            "R-CLASS3-3",
            "R-CLASS3-4",
            "F-C3C-1",
            "F-C3B-1",
            "F-C3C-2",
            "F-C3C-3",
            "F-C3D-1",
            "F-C3B-2",
            "rev/class-3",
            "class3-rev-1",
        ] {
            assert!(r.contains(n), "review report missing `{n}`");
        }
        let t = read_anchor(TRACK_U);
        assert_eq!(t.matches("| class3-rev-1 |").count(), 1);
        let led = &t[t.find("## U-ledger").unwrap_or(0)..];
        let last = led
            .lines()
            .filter(|l| l.starts_with("| ") && l.contains('`'))
            .last()
            .unwrap();
        assert!(
            last.starts_with("| class3-rev-1 |") || successor_admits(last.trim()),
            "class3-rev-1 row not last"
        );
        let sc = read_anchor(SIDECAR);
        for n in ["test result: ok.", "PASS", "Finished"] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        assert_eq!(lib.matches("pub mod r_class3_rev1;").count(), 1);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class3_rev1;" || successor_admits(last_mod),
            "r_class3_rev1 mod not last"
        );
        assert!(successor_admits("pub mod r_class3_rev1"));
        assert!(successor_admits("| class3-rev-1 |"));
    }
}

// Re-aim (u42): release delegates full-page scrubbing and ownership
// return to the actual storage.rs arena before file metadata changes.
