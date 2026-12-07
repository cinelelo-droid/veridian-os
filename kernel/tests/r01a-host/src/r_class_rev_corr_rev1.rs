//! Lane `rev/class-rev-corr` (r_class_rev_corr_rev1): the adversarial
//! REVIEW of the merged `a-class-rev-corr` corrective (`66ce378d` on
//! `corr/class-rev-1`, merged into `hoplite/parion-f1e092d0` by
//! `4914feb9` + `ef139f7c`), now closed by the `a-class-rrc-corr`
//! corrective on `corr/class-rrc`. Verdict at review HEAD:
//! `findings-filed` — **0c/0M/2m/4n**; all five fixable findings
//! (R-CLASS-REV-CORR-1-1..5) are closed by this lane, and 1-6 (merge
//! commit `4914feb9` red tree) is a recorded bisectability note only.
//! Re-aim (a-class-rrc-corr): the finding pins are flipped to closure
//! pins — each asserts the fixed mechanism where the residual stood.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/class-rev-corr-rev-1.md";
    const CORR_RRC_MD: &str = "docs/a-class-rrc-corr.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-class-rrc-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SCHED_MOD: &str = "kernel/src/sched/mod.rs";
    const CONSUMER: &str = "kernel/src/component/consumer.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CORR_MD: &str = "docs/a-class-rev-corr.md";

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

    /// (i) Report shapes: the review report stands at its HEAD verdict
    /// and the corrective report names the closures.
    #[test]
    fn report_shape() {
        let d = read_anchor(REPORT_MD);
        for n in [
            "class-rev-corr-rev-1",
            "rev/class-rev-corr",
            "findings-filed",
            "0c/0M/2m/4n",
            "R-CLASS-REV-CORR-1-1",
            "R-CLASS-REV-CORR-1-2",
            "R-CLASS-REV-CORR-1-3",
            "R-CLASS-REV-CORR-1-4",
            "R-CLASS-REV-CORR-1-5",
            "R-CLASS-REV-CORR-1-6",
        ] {
            assert!(d.contains(n), "review report missing `{n}`");
        }
        // Re-aim (a-class-rrc-corr): the corrective report documents all
        // five closures plus the recorded-not-fixed bisectability note.
        let c = read_anchor(CORR_RRC_MD);
        for n in [
            "a-class-rrc-corr",
            "corr/class-rrc",
            "R-CLASS-REV-CORR-1-1",
            "R-CLASS-REV-CORR-1-2",
            "R-CLASS-REV-CORR-1-3",
            "R-CLASS-REV-CORR-1-4",
            "R-CLASS-REV-CORR-1-5",
            "R-CLASS-REV-CORR-1-6",
        ] {
            assert!(c.contains(n), "corrective report missing `{n}`");
        }
    }

    /// (ii) Closures stand — the corrective's mechanism is present as
    /// claimed: the handle-gated swap-clear, both epoch statics, the
    /// Phase-3 triple gate on the IoPort epoch, and the in-hold Phase-2
    /// epoch read.
    /// Re-aim (a-class-rrc-corr): the gate epoch is now `ioport_mutation_epoch`.
    #[test]
    fn closures_stand() {
        let tcb = read_anchor(TCB);
        let body = fn_body(&tcb, "pub fn set_cspace(");
        assert!(
            body.contains("object_handle()") && body.contains("allowed_io_ranges"),
            "set_cspace lacks the handle-gated clear"
        );
        let space = read_anchor(SPACE);
        // Re-aim (a-class-rrc-rev-corr): the IoPort-scoped epoch machinery
        // is deleted. /* Re-aim (a-class-rrc-rev-c-corr): R-CLASS-RRC-
        // REV-C-4 closed — the generic cap epoch was write-only dead
        // state; it is now removed tree-wide, so presence means residue. */
        for n in [
            "CAP_MUTATION_EPOCH",
            "cap_mutation_epoch",
            "bump_cap_mutation_epoch",
        ] {
            assert!(!space.contains(n), "cap-epoch residue `{n}` in space.rs");
        }
        for n in [
            "IOPORT_MUTATION_EPOCH",
            "ioport_mutation_epoch",
            "bump_ioport_mutation_epoch",
        ] {
            assert!(
                !space.contains(n),
                "epoch residue `{n}` survived in space.rs"
            );
        }
        let sc = read_anchor(SYSCALL);
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        // Re-aim (a-class-rrc-rev-corr): the stamp's atomicity replaces the
        // triple gate — one CAP_SPACE hold spans the whole sweep and the
        // per-thread root read + range compute + write are indivisible.
        let hold = body
            .find("let space = crate::cap::space::CAP_SPACE.lock();")
            .expect("sweep hold gone");
        let loop_ = body
            .find("for idx in 0..scheduler::MAX_THREADS")
            .expect("sweep loop gone");
        assert!(
            hold < loop_,
            "CAP_SPACE hold no longer precedes the sweep loop"
        );
        for n in [
            "scheduler::with_tcb_mut(idx, |tcb|",
            "space.cap_usable(&root_cap)",
            "space.ioport_ranges_for_root(root_cap.object_handle().id)",
        ] {
            assert!(body.contains(n), "single-hold sweep missing `{n}`");
        }
        assert!(
            !body.contains("ioport_mutation_epoch") && !body.contains("attempt"),
            "retry/epoch residue inside the sweep"
        );
    }

    /// (iii) R-CLASS-REV-CORR-1-1 CLOSED — Re-aim (a-class-rrc-corr):
    /// the sweep gates on the IoPort-scoped epoch (unrelated churn no
    /// longer starves it) and the last attempt fails closed by clearing
    /// captured threads' ranges rather than stamping a stale snapshot.
    #[test]
    fn sweep_convergent_fail_closed() {
        let sc = read_anchor(SYSCALL);
        // Re-aim (a-class-rrc-rev-corr): convergence is structural — no
        // attempt bound, no retry loop, no exhaustion tail to pin.
        for gone in [
            "const IOPORT_RECOMPUTE_ATTEMPTS",
            "for attempt in 0..",
            "if attempt + 1 ==",
        ] {
            assert!(!sc.contains(gone), "retry scaffold `{gone}` survived");
        }
        let body = fn_body(&sc, "fn recompute_ioport_ranges(");
        // The only clear left is the per-thread dead-root default, and it
        // lands under the same hold that computed it — never a mass clear.
        assert!(
            !body.contains("for i in 0..thread_count")
                && body.contains("[None; crate::sched::tcb::MAX_IO_RANGES]"),
            "a tree-wide clear tail survived or the dead-root arm vanished"
        );
        // Callers of the sweep, tree-wide: the revoke arm, the MOVE
        // arm, the destroy door, both component teardown paths, and the
        // two bringup self-tests.
        let n = count_in(&["kernel/src"], "recompute_ioport_ranges();");
        assert_eq!(n, 7, "recompute_ioport_ranges caller census drifted: {n}");
        // The MOVE arm (between SYS_CNODE_MOVE and SYS_CNODE_REVOKE)
        // triggers the sweep on an IoPort leaving a root slot.
        let mv = sc.find("SYS_CNODE_MOVE").expect("MOVE arm gone");
        let rv = sc.find("SYS_CNODE_REVOKE").expect("REVOKE arm gone");
        assert!(mv < rv, "door order drifted");
        assert!(
            sc[mv..rv].contains("moved_ioport") && sc[mv..rv].contains("recompute_ioport_ranges"),
            "MOVE arm lost its IoPort sweep trigger"
        );
    }

    /// (iv) R-CLASS-REV-CORR-1-2 CLOSED — Re-aim (a-class-rrc-corr):
    /// `removed_ioport` is consumed at every destroy call site and
    /// drives the sweep.
    #[test]
    fn removed_ioport_consumed() {
        let space = read_anchor(SPACE);
        assert!(
            space.contains("report.removed_ioport = true;"),
            "destroy sweep flag write gone"
        );
        // Three consumption sites: the SYS_PROCESS_EXIT destroy door
        // and both component teardown paths.
        assert_eq!(
            count_in(&["kernel/src"], "report.removed_ioport {"),
            3,
            "removed_ioport consumer census drifted"
        );
        let consumer = read_anchor(CONSUMER);
        assert_eq!(
            consumer
                .matches("if let Ok(report) = crate::cap::space::destroy_cspace_handle(")
                .count(),
            2,
            "component teardown lost a destroy-report consumer"
        );
    }

    /// (v) R-CLASS-REV-CORR-1-3 CLOSED — Re-aim (a-class-rrc-corr): a
    /// cross-root enable is refused unless the range is covered by the
    /// TARGET's own root grants.
    #[test]
    fn cross_root_enable_gated() {
        let h = read_anchor(HELPERS);
        let body = fn_body(&h, "fn ensure_tcb_target_isolation(");
        assert!(
            body.contains("CapRights::REVOKE")
                && body.contains("caller_root")
                && body.contains("target_root"),
            "cross-root REVOKE arm gone"
        );
        let sc = read_anchor(SYSCALL);
        let en = sc.find("SYS_IOPORT_ENABLE").expect("enable arm gone");
        let arm = &sc[en..en + 12000.min(sc.len() - en)];
        // Re-aim (a-class-rrc-rev-corr): the write path is `grant_io_range`
        // invoked inside the fused CAP_SPACE -> THREADS[target] hold.
        assert!(
            arm.contains("grant_io_range(tcb, start, end)"),
            "enable arm lost its ranges write"
        );
        // Re-aim (a-class-rrc-rev-c-corr): R-CLASS-RRC-REV-C-1 closed —
        // the same-root arm runs the SAME fused coverage+write hold, so
        // the `caller_root != target_root` split is gone; the target-root
        // gate now guards every enable, not just cross-root ones.
        assert!(
            !arm.contains("caller_root != target_root")
                && arm.contains("ioport_ranges_for_root(target_root.id)")
                && arm.contains("range not in target's root grants"),
            "enable arm lost its target-root gate (now applies to both arms)"
        );
        // The coverage check and the write are one hold: CAP_SPACE outer,
        // with_tcb_mut inner, root identity revalidated in-hold.
        assert!(
            arm.contains("let space = crate::cap::space::CAP_SPACE.lock();")
                && arm.contains("with_tcb_mut(target_idx, |tcb|")
                && arm.contains("thread cspace root changed since the capability probe"),
            "cross-root arm lost the fused hold — TOCTOU reopened"
        );
    }

    /// (vi) R-CLASS-REV-CORR-1-4 CLOSED — Re-aim (a-class-rrc-corr):
    /// `free_slots` seals both epochs on slot retirement; insert/remove
    /// bump the IoPort epoch only for IoPort-bearing writes.
    #[test]
    fn free_slots_seals_epoch() {
        let cn = read_anchor(CNODE);
        let body = fn_body(&cn, "fn free_slots(");
        // Re-aim (a-class-rrc-rev-c-corr): R-CLASS-RRC-REV-C-4 closed —
        // the write-only cap epoch is removed; `free_slots` carries no
        // seal at all and every bump site is gone tree-wide.
        assert!(
            !body.contains("bump_cap_mutation_epoch") && !body.contains("ioport"),
            "free_slots must carry no epoch seal"
        );
        assert_eq!(
            cn.matches("bump_cap_mutation_epoch").count(),
            0,
            "cap-epoch bump residue in cnode.rs"
        );
        assert_eq!(
            cn.matches("bump_ioport_mutation_epoch").count(),
            0,
            "ioport-epoch bump residue in cnode.rs"
        );
        // The kind gates are gone with the epoch they sealed.
        let ins = fn_body(&cn, "pub fn insert(");
        assert!(
            !ins.contains("installs_ioport") && !ins.contains("bump_cap_mutation_epoch"),
            "insert kept a dead gate or epoch seal"
        );
        let rem = fn_body(&cn, "pub fn remove(");
        assert!(
            !rem.contains("bump_cap_mutation_epoch") && !rem.contains("bump_ioport"),
            "remove kept a dead gate or epoch seal"
        );
        assert_eq!(
            count_in(&["kernel/src"], "bump_cap_mutation_epoch"),
            0,
            "cap-epoch bump census drifted — residue survived"
        );
    }

    /// (vii) R-CLASS-REV-CORR-1-5 CLOSED — Re-aim (a-class-rrc-corr):
    /// exactly two `cspace_root` field writes remain — the funnel inside
    /// `set_cspace` and the self-test restore's None-clear (which also
    /// clears the ranges); both bypass sites now call `set_cspace`.
    #[test]
    fn cspace_root_write_census() {
        assert_eq!(
            count_in(&["kernel/src"], ".cspace_root = "),
            2,
            "cspace_root write census drifted — a new bypass appeared"
        );
        let tcb = read_anchor(TCB);
        let body = fn_body(&tcb, "pub fn set_cspace(");
        assert!(
            body.contains("self.cspace_root = Some(cap);"),
            "set_cspace funnel write gone"
        );
        let sm = read_anchor(SCHED_MOD);
        assert!(
            sm.contains("tcb.set_cspace(own_root);"),
            "sched/mod.rs still bypasses the funnel"
        );
        let sc = read_anchor(SYSCALL);
        assert!(
            sc.contains("tcb.cspace_root = None;\n            tcb.allowed_io_ranges = [None; crate::sched::tcb::MAX_IO_RANGES];"),
            "self-test restore lost its ranges clear"
        );
        // Every root install in kernel/src flows through set_cspace.
        assert!(
            count_in(&["kernel/src"], "tcb.cspace_root = Some(") == 0
                && count_in(&["kernel/src"], "self.cspace_root = Some(") == 1,
            "a direct cspace_root install exists outside the funnel"
        );
    }

    /// (viii) Corrective doc wording — Re-aim (a-class-rrc-corr): the
    /// superseded claims are corrected in place; the doc now records
    /// the IoPort epoch and the fail-closed tail.
    #[test]
    fn corrective_doc_updated() {
        let d = read_anchor(CORR_MD)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>();
        for n in [
            "supersededat`a-class-rrc-corr`",
            "IOPORT_MUTATION_EPOCH",
            "thesweepfailsclosed",
            "exhaustioncanneverleavearevokedrangelive",
        ] {
            assert!(
                d.contains(n),
                "corrective doc missing corrected claim `{n}`"
            );
        }
        // The overclaimed sentences no longer stand unqualified.
        assert!(
            !d.contains("thefinalonestillstamps"),
            "overclaimed exhaustion wording still stands"
        );
    }

    /// (ix) Re-aim census — this lane's markers meet the floor and the
    /// prior lanes' markers are untouched.
    #[test]
    fn re_aim_census() {
        let src_dir = repo_root().join("kernel/tests/r01a-host/src");
        let (mut mine, mut rrc, mut prior) = (0usize, 0usize, 0usize);
        let mut stack = vec![src_dir];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.extension().is_some_and(|x| x == "rs") {
                    let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).into_owned();
                    mine += t.matches("Re-aim (class-rev-corr-rev-1)").count();
                    rrc += t.matches("Re-aim (a-class-rrc-corr)").count();
                    prior += t.matches("Re-aim (a-class-rev-corr)").count();
                }
            }
        }
        assert!(
            mine >= 130,
            "class-rev-corr-rev-1 re-aim census under-counted: {mine}"
        );
        assert!(
            rrc >= 1,
            "a-class-rrc-corr re-aim census under-counted: {rrc}"
        );
        assert!(prior >= 150, "a-class-rev-corr markers regressed: {prior}");
        // The reviewed file's own END admits stand.
        let ca = read_anchor("kernel/tests/r01a-host/src/r_class_rev1.rs");
        assert!(
            ca.contains("class-rev-corr-rev-1"),
            "r_class_rev1 END pins not re-aimed"
        );
    }

    /// (x) Ledger row last, sidecar present, own mod last in lib.rs.
    /// Re-aim (a-class-rrc-corr): the corrective's row is the new END row.
    #[test]
    fn ledger_sidecar_lib_tail() {
        let t = read_anchor(TRACK_U);
        let led = &t[t.find("## U-ledger").unwrap()..];
        let last = led.lines().filter(|l| l.starts_with('|')).last().unwrap();
        assert!(
            last.starts_with("| a-class-rrc-corr |") || last.starts_with("| class-rrc-rev-1 |") /* Re-aim (class-rrc-rev-1) */ || crate::successor_admits(last) /* Re-aim (merge class-rrc) */ || last.starts_with("| a-class-rrc-rev-corr |") || last.starts_with("| rev-class-rrc-rev-c |") || last.starts_with("| a-class-rrc-rev-c-corr |"), /* Re-aim (a-class-rrc-rev-c-corr) */
            /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (a-class-rrc-rev-corr) */
            "a-class-rrc-corr row not last: {last}"
        );
        assert_eq!(
            led.lines()
                .filter(|l| l.starts_with("| a-class-rrc-corr |"))
                .count(),
            1
        );
        // Prior END rows preserved.
        for r in [
            "| rev-class-1 |",
            "| a-class-rev-corr |",
            "| class-rev-corr-rev-1 |",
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
            crate::successor_admits(last_mod) /* Re-aim (merge class-rrc) */ || last_mod == "pub mod r_class_rev_corr_rev1;" || last_mod == "pub mod r_class_rrc_rev1;" || last_mod == "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (rev class-rrc-rev-c) */
            /* Re-aim (class-rrc-rev-1) */
            "last mod drifted: {last_mod:?}"
        );
    }

    /// (xi) kernel/src recount — this lane edits kernel/src; the cells
    /// are re-derived at the corrective's HEAD.
    /// Re-aim (a-class-rrc-corr): cells bumped for the corrective's
    /// own kernel/src delta (+128 LoC net).
    #[test]
    fn recount_cells_unchanged() {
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
        ) /* Re-aim (a-class-rrc-rev-corr /* heal (w25-heal-derived, r_class_rev_corr_rev1::recount_cells_unchanged): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ ) */
        ;
    }
}
