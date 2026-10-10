//! Lane `rev-w25-fix-ipc-signal-wake` -- HOSTILE REVIEW of the
//! w25-fix-ipc-signal-wake merge `8da266a84` (PR #747 chain:
//! lane head `260e0d85a` + integrator re-aim), which claims
//! F-IE-1 healed (five residual idx-only `unblock_thread(` arms
//! on the SignalDelivery / commit-consumer paths now carry the
//! resolved (idx, generation) through `with_tcb_mut_if_generation`
//! + `unblock_thread_if_generation` gated on `armed.is_some()`)
//! and F-IE-4 ruled safe-by-lifecycle (space.rs:1615 reclaim
//! wake exempt). Census claim: idx-only `unblock_thread(` = 1,
//! `unblock_thread_if_generation(` = 31. Nothing was trusted:
//! every arm was re-read at the review tip, every generation
//! was traced to its provenance, the lifecycle ruling was
//! independently re-derived, and every census was recounted
//! from live text.
//!
//! Green pins (re-derivations):
//! - `review_records_present` -- fix doc, audit doc, ledger
//!   MERGED/RULED rows, sidecars, and this lane's own records
//!   exist.
//! - `heal_ie1_arm_provenance_gen` -- each healed arm binds the
//!   generation destructured from the `SignalDelivery` record
//!   (populated by `pop_wait` / `bound_endpoint_wait` under the
//!   CAP_SPACE + THREADS hold) or carried out of the commit as
//!   `.then_some(p.generation)`; no arm re-reads the TCB's
//!   current generation at use time.
//! - `heal_ie1_armed_gate_stamp_wake` -- every stamp+wake pair
//!   is gated: `with_tcb_mut_if_generation` returns `Option`
//!   (None on absent slot / generation mismatch) and the wake
//!   fires only inside `if armed.is_some()` (the four
//!   destructure arms) or `if let Some(generation) = committed`
//!   (the fault-forward arm). No arm stamps-skipped-but-wakes.
//! - `heal_ie4_reclaim_lifecycle_premise` -- the F-IE-4 ruling
//!   premise re-derived: `spawn_reclaim_thread` runs once from
//!   `main` before `scheduler::start`; `RECLAIM_THREAD_IDX`
//!   is store-once-never-cleared; `create_kernel_thread`
//!   mints no TcbObject (cap-unreachable); the wake is
//!   flag-first (`RECLAIM_WAKEUP` stored before the kick).
//! - `wake_census_recount` -- kernel-wide recount: qualified
//!   idx-only `crate::sched::scheduler::unblock_thread(` = 1
//!   (space.rs:1615), unqualified `unblock_thread(` = 2
//!   (the call + the def), `unblock_thread_if_generation(`
//!   = 31, `unblock_thread_if_pending_send_error(` = 5.
//! - `merge_union_junction_honesty` -- merge `8da266a84` vs
//!   parent2 `260e0d85a`: kernel/src is byte-identical (the
//!   heal is untouched); the junctions are the declared
//!   additive surfaces (.gitignore / lib.rs / TRACK-U).
//! - `reaim_fidelity_honest` -- the lane's re-aimed needles
//!   are live-true: IDX_ONLY_WAKE_CENSUS (0,0,1), the
//!   DEFECT_IE1_SITES healed-text needles, the sch_rev1 /
//!   sch_r1_corr committed-gen needles, and the capspace
//!   19_210 / 405 literals.
//! - `census_anchors_verbatim` -- the verbatim-admit-drift
//!   census literals recounted at HEAD: TRACK-U rows
//!   1_162 + 1 own row, `pub mod` decls 1_375 + 1 own decl,
//!   `fn defect_` sites 1_161 + own sites, kernel/src loc
//!   167_391 / arch 20_185 / mm 6_804 (wc convention:
//!   '\n' count +1 for an unterminated last line).
//! - `lane_bookkeeping_and_ascii` -- LANE_HEAD frozen to the
//!   content commit; BASE..LANE_HEAD is records-only;
//!   TRACK-U END row + lib.rs x3 + .gitignore negations
//!   admitted; authored surfaces are US-ASCII.
//!
//! Expected-red pins (findings; a corr leg flips them):
//! - `defect_n_iswr1_union_junction_comment_dedup` (F-ISWR-1 n)
//!   -- the merge's union junctions silently dropped six
//!   duplicate comment/blank lines vs parent1: .gitignore lost
//!   one copy each of the three pci-block comment lines
//!   ("# sibling convention; the unbraced twins follow because
//!   git" 18->17, "# wildmatch never expands braces in
//!   gitignore):" 18->17, "# solo-integration/ (not the lane's
//!   own dir):" 33->32), leaving the pci block's brace
//!   comment dangling mid-parenthesis; lib.rs lost the
//!   audit-pci-config END-comment's "prior END-reaching reader
//!   carries the successor_admits" + "// hatch." tail
//!   (83->82 / 51->50), truncating that block's sentence.
//!   Zero functional lines lost (every negation, decl, and
//!   row survives) -- records defect; the pin asserts the
//!   parent1-verbatim counts.
//! - `defect_n_iswr2_timer_event_generation` (F-ISWR-2 n) --
//!   residual in the same defect family the heal closed:
//!   `TimerEvent` carries (deadline, thread_idx, wait_seq),
//!   not the TCB generation, and `drain_expired_timer_events`
//!   revalidates `ipc_deadline == evt_deadline &&
//!   ipc_wait_seq == evt_wait_seq` inside its holds. Both
//!   fields are per-incarnation (`ipc_wait_seq` restarts at
//!   `Tcb::new`), so a slot recycled and re-armed within one
//!   frozen tick to the same seq + deadline can absorb a
//!   stale expiry's mark + Ready flip. Narrow convergence;
//!   the pin asserts the corrected shape (the event carries
//!   `generation` and the drain revalidates it).
//!
//! Own pins: 9 green re-derivation/bookkeeping pins + 2
//! expected-red defect_* pins asserting the corrected shapes
//! (flip green when a corr lane heals the records/residual).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_ipc_signal_wake.rs";

    /// Review cut: the wave1-integration tip this lane branched
    /// from (the reviewed merge's first parent carries it).
    const BASE: &str = "37ee7aaec525d986cdef04ded1e328aec30d5f92";

    /// Frozen to this lane's content commit after commit.
    const LANE_HEAD: &str = "55e3e75c26d601aa5b2e4e5afcb8d62428f79ad3";

    /// The reviewed merge, its first parent (pre-merge tip), and
    /// its second parent (lane tip).
    const MERGE: &str = "8da266a84f8ac5c155d90f372ef296a934a1c57c";
    const P1: &str = "4c59d264569185b0e92d4234617166dd7315e3d2";
    const LANE_TIP: &str = "260e0d85a8431d6a3429540ac0facf007026bfa1";

    const LANE_DOC: &str = "docs/tracku/reviews/rev-w25-fix-ipc-signal-wake.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_IPC_SIGNAL_WAKE.md";
    const AUDIT_DOC: &str = "docs/tracku/reviews/w25-ipc-endpoint.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-ipc-signal-wake.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-ipc-signal-wake.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const IRQ_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const MAIN_RS: &str = "kernel/src/main.rs";
    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_ipc_endpoint.rs";
    const CAPSPACE_PIN: &str = "kernel/tests/r01a-host/src/r_audit_capspace.rs";

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git spawn");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn non_ascii(path: &str) -> usize {
        read_anchor(path).bytes().filter(|b| !b.is_ascii()).count()
    }

    fn assert_ascii(path: &str) {
        assert_eq!(non_ascii(path), 0, "{path} carries non-ASCII bytes");
    }

    /// Whitespace-insensitive substring check.
    fn flat_has(text: &str, needle: &str) -> bool {
        let f = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        f(text).contains(&f(needle))
    }

    /// First line index containing `needle`; usize::MAX if absent.
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .unwrap_or(usize::MAX)
    }

    /// Concatenated kernel/src/*.rs text (lossy).
    fn kernel_src_text() -> String {
        let mut s = String::new();
        let mut stack = vec![anchor_path("kernel/src")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let b = std::fs::read(&p).expect("read");
                    s.push_str(&String::from_utf8_lossy(&b));
                    s.push('\n');
                }
            }
        }
        s
    }

    /// wc-style line count under the merge26 convention:
    /// `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(anchor_path(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .unwrap()
                        .to_string_lossy()
                        .into_owned();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    /// Every records surface this lane publishes exists, plus the
    /// reviewed chain's records it rests on.
    #[test]
    fn review_records_present() {
        for p in [
            SELF_RS,
            LANE_DOC,
            FIX_DOC,
            AUDIT_DOC,
            FINDINGS,
            FIX_SIDECAR,
            SIDECAR,
            AUDIT_PIN,
        ] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        let findings = read_anchor(FINDINGS);
        assert!(
            findings.contains("| F-IE-1 |") && findings.contains("MERGED"),
            "F-IE-1 not recorded MERGED in the ledger"
        );
        assert!(
            findings.contains("| F-IE-4 |") && findings.contains("RULED"),
            "F-IE-4 not recorded RULED in the ledger"
        );
    }

    /// Attack surface 1: each healed arm's generation is destructured
    /// from the delivery record resolved under CAP_SPACE (or carried
    /// out of the commit proof) -- none re-reads the TCB's current
    /// generation at use time.
    #[test]
    fn heal_ie1_arm_provenance_gen() {
        let abi = read_anchor(ABI_RS);
        // IRQ-drain BoundWaiter arm: destructure binds the record's
        // generation as `bound_gen`; both consumers name it.
        assert!(
            flat_has(&abi, "generation: bound_gen"),
            "abi BoundWaiter destructure must bind the record generation"
        );
        for n in [
            "with_tcb_mut_if_generation(bound_idx, bound_gen,",
            "unblock_thread_if_generation(bound_idx, bound_gen)",
        ] {
            assert!(flat_has(&abi, n), "abi BoundWaiter missing {n}");
        }
        // IRQ-drain QueueWaiter arm: the pop's (idx, generation) pair
        // is destructured and drives both halves.
        for n in [
            "QueueWaiter { thread_idx, generation, word,",
            "with_tcb_mut_if_generation(thread_idx, generation,",
            "unblock_thread_if_generation(thread_idx, generation)",
        ] {
            assert!(flat_has(&abi, n), "abi QueueWaiter missing {n}");
        }
        let irq = read_anchor(IRQ_RS);
        // Fault-forward arm: the generation is the popped peer's,
        // carried out of the commit as the proof value.
        for n in [
            "ep.take_last_delivered()",
            "commit_pending_ipc(",
            ".then_some(p.generation)",
            "if let Some(generation) = committed",
            "unblock_thread_if_generation(receiver_idx, generation)",
        ] {
            assert!(flat_has(&irq, n), "irq fault-forward missing {n}");
        }
        let space = read_anchor(SPACE_RS);
        // Domain-fault owner-signal arms: both destructured records
        // carry `generation` into the gated stamp+wake.
        for n in [
            "SignalDelivery::BoundWaiter { thread_idx, generation, word,",
            "SignalDelivery::QueueWaiter { thread_idx, generation, word,",
        ] {
            assert!(flat_has(&space, n), "space.rs arm destructure missing {n}");
        }
        assert_eq!(
            space.matches("unblock_thread_if_generation(").count(),
            2,
            "space.rs must carry exactly the two healed owner-signal wakes"
        );
    }

    /// Attack surface 2: `with_tcb_mut_if_generation` is Option-returning
    /// and every wake is inside the armed/committed gate -- no
    /// stamp-skipped-but-wake-fires arm.
    #[test]
    fn heal_ie1_armed_gate_stamp_wake() {
        let sched = read_anchor(SCHED_RS);
        assert!(
            flat_has(&sched, "pub fn with_tcb_mut_if_generation"),
            "the gen-checked stamp primitive must exist"
        );
        assert!(
            flat_has(&sched, "pub fn unblock_thread_if_generation"),
            "the gen-checked wake primitive must exist"
        );
        // The primitive's None arms: absent slot and generation
        // mismatch both refuse (the Option contract the gates rely on).
        assert!(
            flat_has(&sched, "return None"),
            "with_tcb_mut_if_generation must refuse via None"
        );
        // Each call-site arm: the wake is textually inside the
        // `if armed.is_some() { ... }` block (space.rs wraps the
        // call's argument list, hence the trailing comma).
        for (file, gated, want) in [
            (
                ABI_RS,
                "if armed.is_some() { crate::sched::scheduler::unblock_thread_if_generation(bound_idx, bound_gen); }",
                1usize,
            ),
            (
                ABI_RS,
                "if armed.is_some() { crate::sched::scheduler::unblock_thread_if_generation(thread_idx, generation); }",
                1,
            ),
            (
                SPACE_RS,
                "if armed.is_some() { crate::sched::scheduler::unblock_thread_if_generation( thread_idx, generation, ); }",
                2,
            ),
        ] {
            let text = read_anchor(file);
            let flat: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            let needle: String = gated.chars().filter(|c| !c.is_whitespace()).collect();
            assert_eq!(
                flat.matches(&needle).count(),
                want,
                "{file}: gated wake `{gated}` count != {want}"
            );
        }
        // Fault-forward: the wake is inside `if let Some(generation)
        // = committed`, i.e. gated on the commit's success AND bound
        // to the proved incarnation.
        let irq = read_anchor(IRQ_RS);
        let g = line_idx(&irq, "if let Some(generation) = committed");
        let w = line_idx(
            &irq,
            "unblock_thread_if_generation(receiver_idx, generation)",
        );
        assert!(g != usize::MAX && w != usize::MAX && g < w);
    }

    /// Attack surface 3: the F-IE-4 lifecycle ruling re-derived --
    /// space.rs:1615 wakes a kernel-spawned-once, cap-unreachable
    /// thread; its generation cannot cycle.
    #[test]
    fn heal_ie4_reclaim_lifecycle_premise() {
        let space = read_anchor(SPACE_RS);
        let ktext = kernel_src_text();
        // spawn-once: exactly one definition, called from main before
        // the scheduler starts.
        assert_eq!(
            ktext.matches("fn spawn_reclaim_thread").count(),
            1,
            "spawn_reclaim_thread must be defined once"
        );
        let main = read_anchor(MAIN_RS);
        let spawn = line_idx(&main, "spawn_reclaim_thread(");
        let start = line_idx(&main, "scheduler::start(");
        assert!(
            spawn != usize::MAX && start != usize::MAX && spawn < start,
            "reclaim thread must spawn before the scheduler starts"
        );
        // Store-once: RECLAIM_THREAD_IDX is published exactly once and
        // never reset.
        assert_eq!(
            space.matches("RECLAIM_THREAD_IDX.store(").count(),
            1,
            "RECLAIM_THREAD_IDX must be stored exactly once"
        );
        assert!(
            !space.contains("RECLAIM_THREAD_IDX.swap(")
                && !ktext.contains("RECLAIM_THREAD_IDX.store(0"),
            "RECLAIM_THREAD_IDX must never be cleared"
        );
        // Cap-unreachable: the kernel-spawn path mints no TcbObject.
        let sched = read_anchor(SCHED_RS);
        let flat: String = sched.chars().filter(|c| !c.is_whitespace()).collect();
        let open = flat
            .find("pubfncreate_kernel_thread(")
            .expect("create_kernel_thread");
        let rest = &flat[open..];
        let body = &rest[..rest.len().min(4_000)];
        assert!(
            !body.contains("TcbObject"),
            "create_kernel_thread must mint no cap-visible TcbObject"
        );
        // Flag-first ordering inside the wake itself.
        let flag = space.find("RECLAIM_WAKEUP.store(").expect("wakeup flag");
        let kick = space
            .find("crate::sched::scheduler::unblock_thread(idx)")
            .expect("reclaim kick");
        assert!(flag < kick, "the wakeup flag must publish before the kick");
    }

    /// Attack surface 4: the idx-only census recount -- the lane's
    /// claimed survivor counts are re-derived from live text.
    #[test]
    fn wake_census_recount() {
        let ktext = kernel_src_text();
        assert_eq!(
            ktext
                .matches("crate::sched::scheduler::unblock_thread(")
                .count(),
            1,
            "qualified idx-only unblock_thread census (F-IE-4 survivor)"
        );
        assert_eq!(
            ktext.matches("unblock_thread(").count(),
            2,
            "unqualified unblock_thread( = the survivor call + the def"
        );
        assert_eq!(
            ktext.matches("unblock_thread_if_generation(").count(),
            31,
            "unblock_thread_if_generation census"
        );
        assert_eq!(
            ktext
                .matches("unblock_thread_if_pending_send_error(")
                .count(),
            5,
            "unblock_thread_if_pending_send_error census"
        );
        // The survivor is the reclaim wake.
        let space = read_anchor(SPACE_RS);
        assert_eq!(space.matches("unblock_thread(").count(), 1);
        assert!(flat_has(
            &space,
            "crate::sched::scheduler::unblock_thread(idx)"
        ));
        // No healed arm survived idx-only: no SignalDelivery arm may
        // destructure past the generation (`..` eliding it) anymore.
        assert!(
            !flat_has(&space, "SignalDelivery::BoundWaiter { thread_idx, .. }")
                && !flat_has(&space, "SignalDelivery::QueueWaiter { thread_idx, .. }")
                && !flat_has(&ktext, "SignalDelivery::BoundWaiter { word, .. }"),
            "a SignalDelivery arm still elides generation"
        );
    }

    /// Merge fidelity: kernel/src under the merge is byte-identical
    /// to the lane tip (the heal is exactly what the lane wrote);
    /// the junctions are the declared additive surfaces only.
    #[test]
    fn merge_union_junction_honesty() {
        let src_drift = git(&["diff", "--name-only", LANE_TIP, MERGE, "--", "kernel/src/"]);
        assert_eq!(
            src_drift.trim(),
            "",
            "kernel/src drifted between lane tip and merge: {src_drift}"
        );
        // Every other file the merge rewrote relative to the lane
        // tip is byte-identical to parent1 (records the lane's base
        // did not carry) -- only the three additive junctions are
        // real unions.
        let all = git(&["diff", "--name-only", LANE_TIP, MERGE]);
        for f in all.lines() {
            if f == ".gitignore" || f == "TRACK-U-NATIVE-USERLAND.md" || f == LIB_RS {
                continue;
            }
            let drift = git(&["diff", "--name-only", P1, MERGE, "--", f]);
            assert!(
                drift.trim().is_empty(),
                "non-junction file {f} is neither P1-verbatim nor declared"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-fix-ipc-signal-wake |"),
            "TRACK-U missing the reviewed lane's row"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/fix-w25-ipc-signal-wake/**/*.log",
            "!kernel/logs/fix-w25-ipc-signal-wake/**/*.txt",
            "!kernel/logs/solo-integration/fix-w25-ipc-signal-wake.cmd.txt",
        ] {
            assert!(gi.contains(n), ".gitignore lost negation {n}");
        }
    }

    /// Attack surface 6: the lane's re-aimed sibling needles are
    /// live-true (each new literal exists in the file it claims).
    #[test]
    fn reaim_fidelity_honest() {
        let audit = read_anchor(AUDIT_PIN);
        // The census pin asserts the healed survivor count.
        assert!(
            flat_has(&audit, "assert_eq!(idx_only, 1"),
            "IDX_ONLY_WAKE_CENSUS must pin the recount 1"
        );
        // The re-aimed site needles are live literals.
        for (file, needle) in [
            (ABI_RS, "unblock_thread_if_generation(bound_idx, bound_gen)"),
            (
                ABI_RS,
                "unblock_thread_if_generation(thread_idx, generation)",
            ),
            (
                IRQ_RS,
                "unblock_thread_if_generation(receiver_idx, generation)",
            ),
            (SPACE_RS, "thread_idx, generation,"),
        ] {
            assert!(
                read_anchor(file).contains(needle),
                "re-aimed needle {needle} not live in {file}"
            );
        }
        let capspace = read_anchor(CAPSPACE_PIN);
        assert!(
            capspace.contains("19_210") && capspace.contains("405"),
            "capspace re-aimed literals absent"
        );
        // The +29 the re-aim cites is space.rs's net growth in the
        // lane (parent1..lane tip numstat: +42/-13).
        let numstat = git(&["diff", "--numstat", P1, LANE_TIP, "--", SPACE_RS]);
        let cols: Vec<&str> = numstat.split_whitespace().collect();
        let (add, del) = (
            cols[0].parse::<i64>().expect("added"),
            cols[1].parse::<i64>().expect("removed"),
        );
        assert_eq!((add, del), (42, 13), "space.rs lane diff != +42/-13");
        assert_eq!(add - del, 29, "space.rs net growth != the cited +29");
        // The 405 is the capspace pin's 8-file scope total.
        let mut gen_count = 0usize;
        for f in [
            "kernel/src/cap/capability.rs",
            "kernel/src/cap/cdt.rs",
            "kernel/src/cap/cnode.rs",
            "kernel/src/cap/ipc_test.rs",
            "kernel/src/cap/mod.rs",
            "kernel/src/cap/space.rs",
            "kernel/src/cap/transfer_policy.rs",
            "kernel/src/cap/untyped.rs",
        ] {
            gen_count += read_anchor(f).matches("generation").count();
        }
        assert_eq!(gen_count, 405, "capspace scope generation-token recount");
    }

    /// Verbatim-admit-drift census anchors, recounted at HEAD with
    /// this lane's own admits counted (+1 TRACK-U row, +1 pub mod
    /// decl, +this file's defect sites). kernel/src is untouched,
    /// so the loc literals stand.
    #[test]
    fn census_anchors_verbatim() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_171,
            "TRACK-U row census (1_167 + this lane's row; Re-aim post-#756)"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_383,
            "pub mod decl census (1_379 + this lane's decl; Re-aim post-#756)"
        );
        let src = std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                sites += std::fs::read_to_string(&p)
                    .expect("src file")
                    .matches("fn defect_")
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(sites, 1_468 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_463 -> 1_468 */ /* Re-aim (merge-corr-w25-space-doors): base 1_461 -> 1_463 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_457 -> 1_461 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_453 -> 1_457 */ /* Re-aim (merge-audit-vm-runloop): base 1_178 -> 1_453 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 168_290, "kernel/src total loc");
        assert_eq!(dir_loc("kernel/src/arch"), 20_185, "arch loc");
        assert_eq!(dir_loc("kernel/src/mm"), 6_804, "mm loc");
    }

    /// Lane bookkeeping: LANE_HEAD frozen to the content commit,
    /// the authored window carries records only, TRACK-U END row +
    /// lib.rs admits + .gitignore negations exist, all authored
    /// surfaces are US-ASCII.
    #[test]
    fn lane_bookkeeping_and_ascii() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let window = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for name in window.lines() {
            assert!(
                name == LANE_DOC
                    || name == SELF_RS
                    || name == SIDECAR
                    || name == LIB_RS
                    || name == TRACKER
                    || name == GITIGNORE
                    || name.starts_with("kernel/logs/rev-w25-fix-ipc-signal-wake/"),
                "non-record file in lane window: {name}"
            );
        }
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| rev-w25-fix-ipc-signal-wake |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_rev_w25_fix_ipc_signal_wake;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_rev_w25_fix_ipc_signal_wake;"));
        assert!(
            lib.contains("\"r_rev_w25_fix_ipc_signal_wake\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| rev-w25-fix-ipc-signal-wake |\""),
            "ROWS admit"
        );
        // Sorted seats: "r_rev_w25_fix_capspace" <
        // "r_rev_w25_fix_ipc_signal_wake" < "r_rev_w25_fix_loader".
        let mine = line_idx(&lib, "\"r_rev_w25_fix_ipc_signal_wake\"");
        let prev = line_idx(&lib, "\"r_rev_w25_fix_capspace\"");
        let next = line_idx(&lib, "\"r_rev_w25_fix_loader\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // "| rev-w10-ddenv-effective-scope |" <
        // "| rev-w25-fix-ipc-signal-wake |" <
        // "| rev-w9-native-halt-console |".
        let my_row = line_idx(&lib, "\"| rev-w25-fix-ipc-signal-wake |\"");
        let prev_row = line_idx(&lib, "\"| rev-w10-ddenv-effective-scope |\"");
        let next_row = line_idx(&lib, "\"| rev-w9-native-halt-console |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-fix-ipc-signal-wake/**/*.log",
            "!kernel/logs/rev-w25-fix-ipc-signal-wake/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-ipc-signal-wake.cmd.txt",
        ] {
            assert!(gi.contains(n), "missing negation {n}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
    }

    /// F-ISWR-1 (n): the merge's union junctions dropped duplicate
    /// comment/blank lines vs parent1 -- inside the audit-pci-config
    /// .gitignore block the two-line brace-comment tail and the
    /// sidecar's `# solo-integration/` marker line were dedup'd away
    /// (leaving `(brace line kept verbatim for the` dangling
    /// mid-parenthesis), and in lib.rs the pci END-comment's `prior
    /// END-reaching reader carries the successor_admits` + `//
    /// hatch.` tail was truncated mid-sentence (`Decl at END --
    /// every`). Multiset counts are coincidentally restored by this
    /// lane's own appended blocks sharing the phrasing -- the pin
    /// asserts the corrected ADJACENT text, so it stays red until a
    /// corr leg restores the lines inside the pci blocks.
    #[test]
    fn defect_n_iswr1_union_junction_comment_dedup() {
        let gi = read_anchor(GITIGNORE);
        let gi_flat: String = gi.chars().filter(|c| !c.is_whitespace()).collect();
        let pci_brace: String = "# audit-pci-config/ (brace line kept verbatim for the
            # sibling convention; the unbraced twins follow because git
            # wildmatch never expands braces in gitignore):
            !kernel/logs/audit-pci-config/**/*.{log,txt}"
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        assert!(
            gi_flat.contains(&pci_brace),
            ".gitignore audit-pci-config block lost its brace-comment tail"
        );
        let pci_sidecar: String = "# audit-pci-config sidecar rides kernel/logs/
            # solo-integration/ (not the lane's own dir):
            !kernel/logs/solo-integration/audit-pci-config.cmd.txt"
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        assert!(
            gi_flat.contains(&pci_sidecar),
            ".gitignore audit-pci-config block lost its solo-integration marker line"
        );
        let lib = read_anchor(LIB_RS);
        let lib_flat: String = lib.chars().filter(|c| !c.is_whitespace()).collect();
        let pci_tail: String = "+1 END row | w25-pci-config |. Decl at END -- every
            // prior END-reaching reader carries the successor_admits
            // hatch."
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        assert!(
            lib_flat.contains(&pci_tail),
            "lib.rs audit-pci-config END comment lost its successor_admits tail"
        );
    }

    /// F-ISWR-2 (n): `TimerEvent` carries (deadline, thread_idx,
    /// wait_seq) -- no generation -- and `drain_expired_timer_events`
    /// revalidates wait-instance fields only. A slot recycled and
    /// re-armed to the same seq + deadline inside one frozen tick
    /// can absorb a stale expiry's mark + Ready flip (the F-IE-1
    /// defect family on the timer path). Asserts the corrected
    /// shape: the event carries a `generation` field and the drain
    /// conjuncts the TCB generation against it.
    #[test]
    fn defect_n_iswr2_timer_event_generation() {
        let sched = read_anchor(SCHED_RS);
        // The TimerEvent decl window must carry the incarnation.
        let open = sched
            .find("pub struct TimerEvent {")
            .expect("TimerEvent decl");
        let close = sched[open..]
            .find("\n}")
            .map(|o| open + o)
            .expect("decl end");
        let decl = &sched[open..close];
        assert!(
            flat_has(decl, "generation"),
            "TimerEvent must carry the waiter's generation"
        );
        // The drain's survivor check must conjunct the generation.
        assert!(
            flat_has(&sched, "entry.tcb.generation == evt.generation")
                || flat_has(&sched, "entry.tcb.generation == evt_generation"),
            "the timer drain must revalidate the generation, not just wait-instance fields"
        );
    }
}
