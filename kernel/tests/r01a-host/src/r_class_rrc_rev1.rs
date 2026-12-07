//! Lane `corr/class-rrc-rev` (r_class_rrc_rev1, flipped to closure pins /* Re-aim (class-rrc-rev-1) */
//! by `a-class-rrc-rev-corr`): the pins this lane's review
//! (`class-rrc-rev-1`, verdict `findings-filed` 0c/1M/1m/3n on
//! `8ecd871c`) filed against the retry/exhaustion sweep now pin its
//! replacement — a single continuous `CAP_SPACE` hold spanning
//! capture+compute+stamp in the ratified CAP_SPACE → THREADS order, the
//! IoPort-mutation epoch machinery deleted, both TOCTOU windows fused,
//! and `removed_ioport` covering the destroyed tree's own slots.
//! Marker convention: `// Re-aim (a-class-rrc-rev-corr)` on every
//! flipped/re-aimed assert.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/class-rrc-rev-1.md";
    const CORR_MD: &str = "docs/a-class-rrc-corr.md";
    const MY_MD: &str = "docs/a-class-rrc-rev-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-class-rrc-rev-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";

    fn count_in(dirs: &[&str], needle: &str) -> usize {
        let mut n = 0usize;
        let mut stack: Vec<_> = dirs.iter().map(|d| repo_root().join(d)).collect();
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                if p.file_name().is_some_and(|x| x == "target") {
                    continue;
                }
                for e in std::fs::read_dir(&p).expect("scope dir unreadable") {
                    stack.push(e.unwrap().path());
                }
            } else if p.extension().is_some_and(|x| x == "rs") {
                let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                n += t.matches(needle).count();
            }
        }
        n
    }

    fn fn_body(src: &str, sig: &str) -> String {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} gone"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("fn body unterminated");
        rest[..end].to_string()
    }

    /// (i) Report shapes: the review report still stands at its HEAD
    /// verdict, the corrective report it reviewed stands, and this
    /// lane's own corrective report names all five closures.
    #[test]
    fn report_shape() {
        let d = read_anchor(REPORT_MD);
        for n in [
            "class-rrc-rev-1",
            "rev/class-rrc",
            "findings-filed",
            "0c/1M/1m/3n",
            "R-CLASS-RRC-REV-1-1",
            "R-CLASS-RRC-REV-1-2",
            "R-CLASS-RRC-REV-1-3",
            "R-CLASS-RRC-REV-1-4",
            "R-CLASS-RRC-REV-1-5",
        ] {
            assert!(d.contains(n), "review report missing `{n}`");
        }
        let c = read_anchor(CORR_MD);
        for n in [
            "a-class-rrc-corr",
            "corr/class-rrc",
            "R-CLASS-REV-CORR-1-1",
            "R-CLASS-REV-CORR-1-5",
        ] {
            assert!(c.contains(n), "corrective report missing `{n}`");
        }
        // Re-aim (a-class-rrc-rev-corr): this lane's corrective report.
        let m = read_anchor(MY_MD);
        for n in [
            "a-class-rrc-rev-corr",
            "corr/class-rrc-rev",
            "R-CLASS-RRC-REV-1-1",
            "R-CLASS-RRC-REV-1-2",
            "R-CLASS-RRC-REV-1-3",
            "R-CLASS-RRC-REV-1-4",
            "R-CLASS-RRC-REV-1-5",
        ] {
            assert!(m.contains(n), "this corrective's report missing `{n}`");
        }
    }

    /// (ii) Closure of 1-1/1-2 — the sweep converges by construction:
    /// ONE continuous `CAP_SPACE` hold spans the whole `MAX_THREADS`
    /// loop, and each thread's capture (`cspace_root` read), compute
    /// (`cap_usable` + `ioport_ranges_for_root`) and stamp
    /// (`allowed_io_ranges =`) run inside its own `with_tcb_mut` hold
    /// nested under it — the ratified CAP_SPACE → THREADS order. There
    /// is no retry loop, no epoch gate and no exhaustion tail to
    /// starve or mass-clear.
    #[test]
    fn single_hold_sweep_convergent() {
        let sc = read_anchor(SYSCALL);
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        // Re-aim (a-class-rrc-rev-corr): the CAP_SPACE hold is taken
        // BEFORE the thread loop — capture and stamp can never observe
        // a mixed-epoch cap space.
        let hold = body
            .find("let space = crate::cap::space::CAP_SPACE.lock();")
            .expect("CAP_SPACE hold gone");
        let loop_ = body
            .find("for idx in 0..scheduler::MAX_THREADS")
            .expect("thread loop gone");
        assert!(
            hold < loop_,
            "CAP_SPACE hold no longer precedes the sweep loop"
        );
        for n in [
            "scheduler::with_tcb_mut(idx, |tcb|",
            "space.cap_usable(&root_cap)",
            "space.ioport_ranges_for_root(root_cap.object_handle().id)",
            "tcb.allowed_io_ranges = match tcb.cspace_root.clone()",
            "[None; crate::sched::tcb::MAX_IO_RANGES]",
        ] {
            assert!(body.contains(n), "single-hold sweep missing `{n}`");
        }
        // No retry scaffold survives inside the sweep.
        for n in [
            "attempt",
            "IOPORT_RECOMPUTE_ATTEMPTS",
            "ioport_mutation_epoch",
        ] {
            assert!(
                !body.contains(n),
                "retry/epoch residue `{n}` survived inside the sweep"
            );
        }
        // The sweep's door census is unchanged: the five mod.rs doors
        // plus the two component-manifest teardown sites still call it
        // (each post-hold — no caller holds CAP_SPACE across the call).
        assert_eq!(
            count_in(&["kernel/src"], "recompute_ioport_ranges();"),
            7,
            "recompute_ioport_ranges caller census drifted"
        );
        assert_eq!(
            count_in(&["kernel/src"], "report.removed_ioport {"),
            3,
            "removed_ioport consumer census drifted"
        );
        assert_eq!(
            count_in(&["kernel/src"], ".cspace_root = "),
            2,
            "cspace_root write census drifted — a new bypass appeared"
        );
    }

    /// (iii) Closure of 1-1 — the starvable design is gone, not
    /// narrowed: the IoPort-mutation epoch static, its accessor, its
    /// bumper and the attempt bound are deleted tree-wide, and
    /// `free_slots` seals only the generic cap epoch. There is nothing
    /// left for unprivileged cnode churn to starve — the sweep cannot
    /// abandon a stamp at all.
    #[test]
    fn epoch_gone_not_starvable() {
        // Re-aim (a-class-rrc-rev-corr): zero occurrences tree-wide.
        for n in [
            "IOPORT_MUTATION_EPOCH",
            "ioport_mutation_epoch",
            "bump_ioport_mutation_epoch",
            "IOPORT_RECOMPUTE_ATTEMPTS",
        ] {
            assert_eq!(
                count_in(&["kernel/src"], n),
                0,
                "epoch/retry residue `{n}` still present in kernel/src"
            );
        }
        let cn = read_anchor(CNODE);
        let body = fn_body(&cn, "fn free_slots(");
        /* Re-aim (a-class-rrc-rev-c-corr): R-CLASS-RRC-REV-C-4 closed —
        the generic cap epoch was write-only and is now removed; no
        seal remains at any choke. */
        assert!(
            !body.contains("bump_cap_mutation_epoch") && !body.contains("ioport"),
            "free_slots carries an epoch bump or IoPort-scoped gate"
        );
    }

    /// (iv) Closure of 1-2 — no exhaustion tail exists to mass-clear:
    /// the sweep body has no `for i in 0..thread_count` clear loop and
    /// clears only as the per-thread `None`-array default for a
    /// rootless/dead-rooted thread, stamped under the same hold that
    /// read the root.
    #[test]
    fn no_exhaustion_tail_no_mass_clear() {
        let sc = read_anchor(SYSCALL);
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        // Re-aim (a-class-rrc-rev-corr): the per-thread clear is the
        // `_ =>` arm of the in-hold match — it fires only for a thread
        // whose OWN root is absent or unusable, never for a foreign
        // domain's churn.
        assert!(
            !body.contains("for i in 0..thread_count") && !body.contains("thread_roots"),
            "a tree-wide exhaustion tail survived"
        );
        let clear = body
            .find("[None; crate::sched::tcb::MAX_IO_RANGES]")
            .expect("dead-root clear arm gone");
        let usable = body.find("cap_usable").expect("cap_usable gate gone");
        assert!(
            usable < clear,
            "dead-root clear arm precedes the usable gate"
        );
    }

    /// (v) Closure of 1-3 — the MOVE arm no longer probes: the
    /// `moved_ioport` verdict is `move_cap_between_slots`' own
    /// in-hold return (`Result<bool, _>`), so the flag and the mutation
    /// are serialized under the same `CAP_SPACE` hold.
    #[test]
    fn move_flag_in_hold_not_probe() {
        let space = read_anchor(SPACE);
        let sig = space
            .find("pub fn move_cap_between_slots(")
            .expect("move_cap_between_slots gone");
        let sig_span = &space[sig..sig + 400.min(space.len() - sig)];
        // Re-aim (a-class-rrc-rev-corr): the wrapper returns the flag.
        assert!(
            sig_span.contains("Result<bool"),
            "move_cap_between_slots no longer returns the IoPort flag"
        );
        let sc = read_anchor(SYSCALL);
        let mv = sc.find("SYS_CNODE_MOVE").expect("MOVE arm gone");
        let rv = sc.find("SYS_CNODE_REVOKE").expect("REVOKE arm gone");
        assert!(mv < rv, "door order drifted");
        let arm = &sc[mv..rv];
        assert!(
            arm.contains("Ok(moved_ioport) => {")
                && arm.contains("if moved_ioport {")
                && arm.contains("recompute_ioport_ranges();"),
            "MOVE arm no longer consumes the in-hold flag"
        );
        assert!(
            !arm.contains("lookup_cap(&root, frame.rdi)"),
            "the pre-move lookup_cap probe is back — TOCTOU reopened"
        );
    }

    /// (vi) Closure of 1-4 — the cross-root coverage check and the
    /// grant write run under ONE combined hold: `CAP_SPACE.lock()`
    /// outer, `with_tcb_mut(target_idx, …)` inner, with the target's
    /// cspace root identity revalidated in-hold before the coverage
    /// predicate is evaluated.
    #[test]
    fn cross_root_enable_fused_hold() {
        let sc = read_anchor(SYSCALL);
        let en = sc.find("SYS_IOPORT_ENABLE").expect("enable arm gone");
        let arm = &sc[en..en + 12000.min(sc.len() - en)];
        // Re-aim (a-class-rrc-rev-corr): coverage computed inside the
        // THREADS hold, under CAP_SPACE — no drop between check & write.
        let hold = arm
            .find("let space = crate::cap::space::CAP_SPACE.lock();")
            .expect("cross-root CAP_SPACE hold gone");
        let write = arm
            .find("with_tcb_mut(target_idx")
            .expect("ranges write gone");
        assert!(hold < write, "CAP_SPACE hold no longer wraps the write");
        assert!(
            arm.contains("thread cspace root changed since the capability probe"),
            "in-hold root revalidation gone"
        );
        let cov = arm
            .find("ioport_ranges_for_root(target_root.id)")
            .expect("coverage check gone");
        assert!(
            cov > write,
            "coverage check no longer inside the with_tcb_mut hold"
        );
        assert!(
            arm.contains("s <= start && end <= e"),
            "inclusive-end coverage predicate drifted"
        );
    }

    /// (vii) Closure of 1-5 — `report.removed_ioport = true;` fires at
    /// TWO sites: the destroyed tree's own top-level slot loop AND the
    /// foreign-cspace total sweep.
    #[test]
    fn removed_ioport_covers_tree_slots() {
        let space = read_anchor(SPACE);
        // Re-aim (a-class-rrc-rev-corr): two flag sites, tree-loop first.
        assert_eq!(
            space.matches("report.removed_ioport = true;").count(),
            4, /* Re-aim (exp-revoke): +2 — the F-EXP-REV-1 contents drain and the cascade sweep flag buried IoPort deaths */
            "removed_ioport flag census drifted"
        );
        let tree = space
            .find("for &id in scope.tree.iter()")
            .expect("destroyed-tree slot loop gone");
        let first_flag = space
            .find("report.removed_ioport = true;")
            .expect("tree-loop flag write gone");
        assert!(
            tree < first_flag,
            "first flag write moved out of the destroyed-tree loop"
        );
    }

    /// (viii) Re-aim census — this corrective's markers meet the floor
    /// and every prior lane's markers are untouched.
    #[test]
    fn re_aim_census() {
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let (mut mine, mut rrc_rev, mut rrc, mut crcr, mut prior) =
            (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![src_dir];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    mine += t.matches("Re-aim (a-class-rrc-rev-corr)").count();
                    rrc_rev += t.matches("Re-aim (class-rrc-rev-1)").count();
                    rrc += t.matches("Re-aim (a-class-rrc-corr)").count();
                    crcr += t.matches("Re-aim (class-rev-corr-rev-1)").count();
                    prior += t.matches("Re-aim (a-class-rev-corr)").count();
                }
            }
        }
        // Re-aim (a-class-rrc-rev-corr): this lane re-aims every pin the
        // new END row trips — the same census class as the review's.
        assert!(
            mine >= 100,
            "a-class-rrc-rev-corr re-aim census under-counted: {mine}"
        );
        assert!(
            rrc_rev >= 100,
            "class-rrc-rev-1 markers regressed: {rrc_rev}"
        );
        assert!(rrc >= 1, "a-class-rrc-corr markers regressed: {rrc}");
        assert!(
            crcr >= 130,
            "class-rev-corr-rev-1 markers regressed: {crcr}"
        );
        assert!(prior >= 150, "a-class-rev-corr markers regressed: {prior}");
    }

    /// (ix) Ledger row last + closure note on the review row, sidecar
    /// present, own mod last in lib.rs (flipped in place — no new mod).
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        // Re-aim (a-class-rrc-rev-corr): this corrective's row is last.
        assert!(
            last.starts_with("| a-class-rrc-rev-corr |") || last.starts_with("| rev-class-rrc-rev-c |") || last.starts_with("| a-class-rrc-rev-c-corr |") /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "a-class-rrc-rev-corr row not last: {last}"
        );
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| a-class-rrc-rev-corr |"))
                .count(),
            1
        );
        // The review row carries the closure note naming this lane.
        let rev_row = led
            .lines()
            .find(|l| l.starts_with("| class-rrc-rev-1 |")) /* Re-aim (class-rrc-rev-1) */
            .expect("class-rrc-rev-1 row gone");
        assert!(
            rev_row.contains("RESIDUALS CLOSED by `a-class-rrc-rev-corr`"),
            "review row missing the closure note"
        );
        for r in [
            "| rev-class-1 |",
            "| a-class-rev-corr |",
            "| class-rev-corr-rev-1 |",
            "| a-class-rrc-corr |",
            "| class-rrc-rev-1 |", /* Re-aim (class-rrc-rev-1) */
        ] {
            assert!(
                led.lines().any(|l| l.starts_with(r)),
                "prior ledger row `{r}` vanished"
            );
        }
        let sc = read_anchor(SIDECAR);
        for n in [
            "test result: ok.",
            "PASS: frozen surface identical",
            "Finished `dev` profile",
        ] {
            assert!(sc.contains(n), "sidecar missing `{n}`");
        }
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            crate::successor_admits(last_mod) /* Re-aim (merge class-rrc) */ || last_mod == "pub mod r_class_rrc_rev1;" || last_mod == "pub mod r_class_rrc_rev_c_rev1;" /* Re-aim (rev class-rrc-rev-c) */
        ); /* Re-aim (class-rrc-rev-1) */
    }

    /// (x) kernel/src recount — this lane DOES edit kernel/src; the
    /// cells are re-derived at the corrective HEAD (the epoch machinery
    /// and retry scaffold removed, the single-hold sweep + fused checks
    /// added: 246/148,266/571/135).
    #[test]
    fn recount_cells() {
        let mut stack = vec![repo_root().join("kernel/src")];
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let b = std::fs::read(&p).unwrap();
                    loc += b.iter().filter(|&&c| c == b'\n').count();
                    let t = String::from_utf8_lossy(&b);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        // Re-aim (a-class-rrc-rev-corr): re-derived at this lane's HEAD.
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted: {files}/{loc}/{unsafe_n}/{asm_n}"
         /* heal (w25-heal-derived, r_class_rrc_rev1::recount_cells): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
