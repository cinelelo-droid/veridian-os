// SPDX-License-Identifier: MIT
//
//! r_rev_corr_ipc_pairing -- record pins for lane
//! `rev-corr-ipc-pairing`: the hostile re-verification of the
//! corr-w25-ipc-pairing merge `95dfc054d` onto `wave1/integration`
//! (parents `67da4698b` integration-side, `23c5b7151` corr lane tip;
//! merge-base `a4e1f78b8` = the corr-w25-ipc-doors merge, PR #810),
//! reviewed at merged tip `ec562162a` (= this lane's base). Subject
//! heals: F-ITA-REV-1 (M, the rax==33 SYS_CALL fastpath pairing
//! installed reply_owed unconditionally -- the F-IT-2 busy-debt
//! clobber the audit's coverage missed), F-IT-REV-1 (m, the
//! displaced BlockedOnReceive waiter torn but never woken),
//! F-IT-REV-2 (m, the same ungated install from the fix-lane side),
//! F-IT-REV-4 (m, the displaced-debt resolve identified the client
//! by bare idx with no generation check). Review doc
//! docs/tracku/REV_CORR_IPC_PAIRING.md; subject reviews
//! docs/tracku/REV_AUDIT_IPC_THREADS.md +
//! docs/tracku/REV_FIX_IPC_THREADS.md; corr doc
//! docs/tracku/CORR_W25_IPC_PAIRING.md; sidecar
//! kernel/logs/solo-integration/rev-corr-ipc-pairing.cmd.txt;
//! evidence kernel/logs/rev-corr-ipc-pairing/.
//!
//! Re-derivations (all verified independently on the merged tree,
//! none trusted):
//!   MERGE-IDENTITY + UNION CLEAN: two-parent merge; the tip->merge
//!     kernel/src delta is EMPTY -- the lane's four heal files land
//!     byte-verbatim. Every other tip->merge delta (26 files) is a
//!     records union surface or a disclosed integrator re-aim;
//!     .gitignore/TRACK-U/lib.rs drop zero content lines; the
//!     ledger's only removals are the four `| F-` finding rows
//!     re-stamped MERGED; all 79 pin-file minus-lines are the
//!     disclosed re-aim classes.
//!   F-ITA-REV-1 + F-IT-REV-2 heals REAL: the fastpath CALL arm
//!     carries `if !receiver_entry.tcb.reply_owed.is_none() {
//!     return 0; }` inside the eligibility gauntlet -- after the
//!     BlockedOnReceive gate, before the queue try_lock + pop --
//!     so a busy debt defers to the slowpath CALL arm that runs
//!     gate_reply_owed + post-hold resolve; the install stamps
//!     the caller generation.
//!   F-IT-REV-1 heal REAL: resolve_displaced_reply_debt collects a
//!     BlockedOnReceive displaced waiter in-hold and unblocks
//!     post-hold via scheduler::unblock_thread_if_generation -- the
//!     wake_reply_waiters_of collect/unblock discipline, gen
//!     re-verified inside the hold that flips Ready.
//!   F-IT-REV-4 heal REAL: `pub reply_owed_gen: u64` in tcb.rs;
//!     every `.reply_owed = Some` install kernel-wide stamps the
//!     generation adjacent (gate_reply_owed both arms, the fastpath
//!     install, the chained install, both self-test seeds) -- only
//!     take/restore `Some(reply_idx)` preserves are stamp-free;
//!     the resolve re-verifies `tcb.generation == displaced_gen`.
//!   DEFECT FLIPS REAL: the subject pins' four defect asserts are
//!     verbatim and green on real literals (rev-fix 13/13,
//!     rev-audit 14/14 at tip).
//!   CENSUS HONEST: merge-time literals re-measured exactly at
//!     `95dfc054d` -- TRACK-U rows 1_225, `pub mod ` decls 1_439,
//!     defect-site census 1_450, kernel/src dir_loc 173_897, the
//!     15-file audit scope 22_102, syscall/mod.rs wc 9_872, ipc
//!     dir_loc 2_505, R0_14 fused cells 9_042/21_633/12_400/173_897.
//!   MERGE->TIP DISCLOSED: every kernel/src delta between the merge
//!     and the review tip is attributable to the disclosed heals of
//!     PRs #812/#813/#815/#816/#817 (vmx.rs, vmxrun.rs, space.rs,
//!     pmm.rs, vm.rs); the four heal files byte-identical.
//!   NEW-DEFECT SWEEP: the heal machinery introduces none -- no
//!     ungated install, no unstamped debt read, no commit-stranded
//!     displaced stash (the commit closure is terminal), wake
//!     discipline mirrors wake_reply_waiters_of.
//!
//! VERDICT: SOUND -- 0c/0M/0m/0n. No new findings; the ledger
//! section is a clean-records note.
//!
//! Lane contract: RECORD-ONLY. Zero kernel/src bytes. No `defect_*`
//! pins are armed (a SOUND verdict carries none); the green pins
//! re-derive the verified evidence.

#[cfg(test)]
mod r_rev_corr_ipc_pairing {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_corr_ipc_pairing.rs";
    const ARCH_SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const SYSMOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const SCHEDMOD_RS: &str = "kernel/src/sched/mod.rs";
    const TCB_RS: &str = "kernel/src/sched/tcb.rs";
    const CAPSPACE_RS: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/tracku/REV_CORR_IPC_PAIRING.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IPC_PAIRING.md";
    const SUBJ_AUDIT_DOC: &str = "docs/tracku/REV_AUDIT_IPC_THREADS.md";
    const SUBJ_FIX_DOC: &str = "docs/tracku/REV_FIX_IPC_THREADS.md";
    const R0_14_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_rev_audit_ipc_threads.rs";
    const REVFIX_PIN: &str = "kernel/tests/r01a-host/src/r_rev_fix_ipc_threads.rs";
    const CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_ipc_pairing.rs";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-corr-ipc-pairing.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/rev-corr-ipc-pairing";

    /// The merge under review (full sha).
    const CORR_MERGE: &str = "95dfc054d1535d72b113f5fcd65aeae0c25af0d6";
    /// The integration-side first parent.
    const FIRST_PARENT: &str = "67da4698b4bd9603714c23ff6e68cee4937c44de";
    /// The corr lane tip (merge second parent).
    const LANE_TIP: &str = "23c5b71513532df9a5461c1d379f7c4444a74759";
    /// The frozen merge-base -- the corr-w25-ipc-doors merge.
    const MERGE_BASE: &str = "a4e1f78b8301be2f5ea83862b033a3d8731ee0a3";
    /// The merged tip this re-verification ran at (= lane base).
    const MERGED_TIP: &str = "ec562162ad296821273cad9afbb1856660371f34";
    /// Lane base == reviewed merged tip; LANE_HEAD is filled after
    /// the content commit (records surfaces land first).
    const BASE: &str = MERGED_TIP;
    const LANE_HEAD: &str = "262d114a61173b4e8663af32a45549c4b1b43dc6";

    /// The lane's own kernel/src delta vs merge-base.
    const HEAL_FILES: &[&str] = &[
        "kernel/src/arch/x86_64/syscall.rs",
        "kernel/src/sched/mod.rs",
        "kernel/src/sched/tcb.rs",
        "kernel/src/syscall/mod.rs",
    ];
    /// Machinery the heals call (inherited from the ipc-doors
    /// merge-base; byte-identical through the merge and to tip).
    const MACHINERY_FILES: &[&str] = &[
        "kernel/src/sched/scheduler.rs",
        "kernel/src/ipc/endpoint.rs",
        "kernel/src/ipc/notification.rs",
    ];
    /// The disclosed merge->tip kernel/src set (PRs #813/#815/#816/#817).
    const TIP_WINDOW_DISCLOSED: &[&str] = &[
        "kernel/src/arch/x86_64/vmx.rs",
        "kernel/src/arch/x86_64/vmxrun.rs",
        "kernel/src/cap/space.rs",
        "kernel/src/mm/pmm.rs",
        "kernel/src/vm.rs",
    ];
    /// The audit pin's 15-file census scope (re-measured at merge).
    const SCOPE: &[&str] = &[
        "kernel/src/ipc/buffer.rs",
        "kernel/src/ipc/endpoint.rs",
        "kernel/src/ipc/message.rs",
        "kernel/src/ipc/mod.rs",
        "kernel/src/ipc/notification.rs",
        "kernel/src/sched/mod.rs",
        "kernel/src/sched/pi.rs",
        "kernel/src/sched/pi_selftest.rs",
        "kernel/src/sched/placement.rs",
        "kernel/src/sched/sc.rs",
        "kernel/src/sched/scheduler.rs",
        "kernel/src/sched/tcb.rs",
        "kernel/src/sched/timer_rearm.rs",
        "kernel/src/syscall/helpers.rs",
        "kernel/src/syscall/mod.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// dir_loc over .rs files (kernel/src carries one non-UTF-8 file
    /// -- read bytes and lossy-decode).
    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// The fn body enclosing byte offset `at`: from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = at + 3;
        let i = text[..upto].rfind("fn ").expect("enclosing fn");
        let fstart = text[..i].rfind('\n').map(|n| n + 1).unwrap_or(0);
        let j = text[at..].find("\n}").expect("fn close");
        &text[fstart..at + j + 2]
    }

    /// `git <args>` inside the pinned repo root; (success, stdout).
    fn git_out(args: &[&str]) -> (bool, String) {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
    fn git(args: &[&str]) -> String {
        let (ok, out) = git_out(args);
        assert!(ok, "git {args:?} failed");
        out
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Non-context minus lines of `git diff a b -- <f>` (unified).
    fn minus_lines(a: &str, b: &str, f: &str) -> Vec<String> {
        git(&["diff", a, b, "--", f])
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// A tip->merge minus line belongs to a disclosed re-aim class:
    /// census literals, OPEN/MERGED wants flips, doc-cell needles,
    /// Re-aim comments, END-decl hatches -- or a `*` comment
    /// continuation inside one of those blocks.
    fn is_reaim_line(l: &str) -> bool {
        l.trim_start().starts_with('*')
            || [
                "OPEN", "MERGED", "Re-aim", "dir_loc", "wc_loc", "pub mod", "live", "LoC", "**",
                "+ mine", "1_2", "1_3", "1_4", "1_5", "2_5", "9_8", "22_0", "12,3", "21,6",
                "173,8", "173_8", "END", "F-I", "| `",
            ]
            .iter()
            .any(|n| l.contains(n))
    }

    // ----- merge identity + union byte-honesty -----

    /// Merge identity: `95dfc054d` is a two-parent merge with first
    /// parent `67da4698b` (integration) and second `23c5b7151` (the
    /// corr lane tip); the merge-base is the corr-w25-ipc-doors
    /// merge `a4e1f78b8`. The tip->merge kernel/src delta is EMPTY
    /// (the four heal files land byte-verbatim); every other
    /// tip->merge delta is a records union surface or a disclosed
    /// integrator re-aim.
    #[test]
    fn merge_identity_and_window() {
        let parents = git(&["rev-list", "--parents", "-n1", CORR_MERGE]);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {CORR_MERGE} is not two-parent");
        assert_eq!(
            cols[1], FIRST_PARENT,
            "first parent not the integration tip"
        );
        assert_eq!(cols[2], LANE_TIP, "second parent not the corr lane tip");
        for sha in [CORR_MERGE, MERGED_TIP, MERGE_BASE] {
            assert!(
                git_out(&["merge-base", "--is-ancestor", sha, "HEAD"]).0,
                "{sha} not an ancestor of HEAD"
            );
        }
        let mb = git(&["merge-base", LANE_TIP, FIRST_PARENT]);
        assert_eq!(
            mb.trim(),
            MERGE_BASE,
            "merge-base is not the corr-w25-ipc-doors merge"
        );
        // The lane's kernel delta vs merge-base is exactly the four
        // heal files -- and the tip->merge kernel/src delta is EMPTY
        // (they land byte-verbatim).
        let lane_ksrc = git(&[
            "diff",
            "--name-only",
            MERGE_BASE,
            LANE_TIP,
            "--",
            "kernel/src/",
        ]);
        let mut lane_files: Vec<&str> = lane_ksrc.lines().collect();
        lane_files.sort_unstable();
        assert_eq!(
            lane_files, HEAL_FILES,
            "lane kernel/src delta is not the four heal files"
        );
        let ksrc = git(&[
            "diff",
            "--name-only",
            LANE_TIP,
            CORR_MERGE,
            "--",
            "kernel/src/",
        ]);
        assert!(
            ksrc.trim().is_empty(),
            "kernel/src graft in the merge delta: {ksrc}"
        );
        // Lane-authored surfaces untouched by the integrator are
        // byte-identical tip->merge (junction unions and the re-aimed
        // pin files are handled by union_junctions_byte_honest).
        for f in [CORR_DOC, SUBJ_AUDIT_DOC, SUBJ_FIX_DOC] {
            assert!(
                git_out(&["diff", "--quiet", LANE_TIP, CORR_MERGE, "--", f]).0,
                "lane surface {f} drifted tip->merge"
            );
        }
        // The corr lane's evidence dir + sidecar land verbatim too.
        assert!(
            git_out(&[
                "diff",
                "--quiet",
                LANE_TIP,
                CORR_MERGE,
                "--",
                "kernel/logs/corr-w25-ipc-pairing/",
                "kernel/logs/solo-integration/corr-w25-ipc-pairing.cmd.txt",
            ])
            .0,
            "corr evidence/sidecar drifted tip->merge"
        );
        // Every tip->merge delta is a records union surface: junctions,
        // docs, lane evidence, or pin files (re-aims / int-side landings).
        let all = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE]);
        for f in all.lines() {
            let ok = f == GITIGNORE
                || f == TRACKER
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/");
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
        assert_eq!(all.lines().count(), 26, "merge delta file census drifted");
    }

    /// Union byte-honesty on the junctions: .gitignore / TRACK-U /
    /// lib.rs drop ZERO content lines tip->merge (pure unions). The
    /// ledger's only removals are the four `| F-` finding rows
    /// re-resolved by the union (F-ITA-REV-1 + F-IT-REV-1/2/4 stamped
    /// MERGED). Every pin file's removals are the disclosed re-aim
    /// classes (79 minus-lines total); the R0_14 census doc drops
    /// only fused table cells.
    #[test]
    fn union_junctions_byte_honest() {
        for f in [GITIGNORE, TRACKER, LIB_RS] {
            let m = minus_lines(LANE_TIP, CORR_MERGE, f);
            assert!(
                m.iter().all(|l| l.trim().is_empty()),
                "junction {f} dropped content lines at merge: {m:?}"
            );
        }
        // Ledger removals confined to the four re-resolved finding
        // rows -- every one a `| F-` row, ids enumerated (the union
        // also dropped one blank spacer line beside them).
        let ledger_minus = minus_lines(LANE_TIP, CORR_MERGE, LEDGER);
        let resolved = ["F-ITA-REV-1", "F-IT-REV-1", "F-IT-REV-2", "F-IT-REV-4"];
        let content: Vec<&String> = ledger_minus
            .iter()
            .filter(|l| !l.trim().is_empty())
            .collect();
        assert_eq!(
            content.len(),
            4,
            "ledger removal census drifted: {ledger_minus:?}"
        );
        assert!(
            ledger_minus.len() <= 5,
            "unexpected blank-line drop census: {ledger_minus:?}"
        );
        for l in &content {
            assert!(l.starts_with("| F-"), "non-finding ledger removal: {l}");
            assert!(
                resolved.iter().any(|id| l.contains(&format!("| {id} |"))),
                "ledger removal outside the disclosed re-resolution set: {l}"
            );
        }
        // The corr pin's only removals are its four disclosed stale
        // literals (rows/decls/sites cells + the OPEN assert).
        let corr_minus = minus_lines(LANE_TIP, CORR_MERGE, CORR_PIN);
        assert_eq!(
            corr_minus.len(),
            4,
            "corr pin removals are not the four re-aims: {corr_minus:?}"
        );
        for l in corr_minus {
            assert!(
                l.contains("1_224")
                    || l.contains("1_438")
                    || l.contains("1_442")
                    || l.contains("OPEN"),
                "corr pin removal is not a disclosed re-aim literal: {l}"
            );
        }
        // Every pin file in the delta drops only disclosed re-aim
        // lines; the total pin minus census is 79.
        let pin_minus_total: usize = git(&["diff", "--name-only", LANE_TIP, CORR_MERGE])
            .lines()
            .filter(|f| {
                f.starts_with("kernel/tests/r01a-host/src/")
                    && f.ends_with(".rs")
                    && *f != LIB_RS /* junction handled above */
            })
            .map(|f| {
                let m = minus_lines(LANE_TIP, CORR_MERGE, f);
                for l in &m {
                    assert!(is_reaim_line(l), "non-re-aim removal in pin {f}: {l}");
                }
                m.len()
            })
            .sum();
        assert_eq!(pin_minus_total, 79, "pin-file removal census drifted");
        // The R0_14 census doc's only removals are the five fused
        // table cells the merge re-aimed (each a `|`-cell row).
        let r0_minus = minus_lines(LANE_TIP, CORR_MERGE, R0_14_DOC);
        assert_eq!(
            r0_minus.len(),
            5,
            "R0_14 removal census drifted: {r0_minus:?}"
        );
        for l in &r0_minus {
            assert!(
                l.contains("| `") || l.contains("| **"),
                "non-table-cell R0_14 removal: {l}"
            );
            assert!(
                l.contains("Re-aim") || l.contains(',') || l.contains("LoC"),
                "R0_14 removal is not a fused cell: {l}"
            );
        }
        // The heal files: zero tip->merge removals (lane blobs
        // verbatim -- diff --quiet already asserted; minus-empty is
        // the union shape).
        for f in HEAL_FILES.iter().chain(MACHINERY_FILES.iter()) {
            assert!(
                minus_lines(LANE_TIP, CORR_MERGE, f).is_empty(),
                "heal file {f} union dropped lane-side lines"
            );
        }
    }

    // ----- F-ITA-REV-1 + F-IT-REV-2: the fastpath busy-debt gate -----

    /// The rax==33 fastpath CALL arm gates on the standing debt:
    /// `if !receiver_entry.tcb.reply_owed.is_none() { return 0; }`
    /// sits AFTER the `state != BlockedOnReceive` gate and BEFORE
    /// the `CORE_QUEUES[cpu].try_lock()` + `pop_recv_already_locked`
    /// -- a busy receiver defers to the slowpath CALL arm, which is
    /// the leg that can run gate_reply_owed + the post-hold
    /// displaced resolve. The install downstream stamps the
    /// generation.
    #[test]
    fn heal_fastpath_busy_debt_gate_real() {
        let a = read_anchor(ARCH_SYSCALL_RS);
        let state_gate = pos(
            &a,
            "if receiver_entry.tcb.state != ThreadState::BlockedOnReceive {",
        );
        let debt_gate = pos(&a, "if !receiver_entry.tcb.reply_owed.is_none() {");
        let try_lock = pos(&a, "CORE_QUEUES[cpu as usize].try_lock()");
        let pop = pos(&a, "pop_recv_already_locked(");
        let install = pos(&a, "receiver_entry.tcb.reply_owed = Some(current_idx);");
        let stamp = pos(
            &a,
            "receiver_entry.tcb.reply_owed_gen = current_entry.tcb.generation;",
        );
        for (name, p) in [
            ("state gate", state_gate),
            ("debt gate", debt_gate),
            ("try_lock", try_lock),
            ("pop", pop),
            ("install", install),
            ("stamp", stamp),
        ] {
            assert_ne!(p, usize::MAX, "fastpath arm lost its {name}");
        }
        assert!(
            state_gate < debt_gate && debt_gate < try_lock && try_lock < pop && pop < install,
            "the busy-debt gate is not positioned inside the eligibility gauntlet"
        );
        assert_eq!(
            stamp,
            install + "receiver_entry.tcb.reply_owed = Some(current_idx);\n        ".len(),
            "the fastpath install does not stamp the caller generation adjacently"
        );
        // The gate returns before any state mutation (pure deferral).
        let gate_body = &a[debt_gate..install];
        assert!(
            gate_body.contains("return 0;"),
            "the busy-debt gate does not defer with return 0"
        );
        // The fastpath is real code wired into the syscall entry.
        assert!(
            a.contains("try_fastpath_lookup"),
            "fastpath unwired -- the finding would be dead"
        );
    }

    // ----- F-IT-REV-1: displaced waiter unblocked post-hold -----

    /// `resolve_displaced_reply_debt` (syscall/mod.rs) mirrors the
    /// `wake_reply_waiters_of` discipline: in-hold it tears the
    /// pairing under the reply_thread+generation identity check,
    /// collects the waiter when `state == BlockedOnReceive`, then
    /// unblocks post-hold via `unblock_thread_if_generation` -- a
    /// generation-exact deferred wake re-verified inside the THREADS
    /// hold that flips Ready.
    #[test]
    fn heal_displaced_waiter_unblock_real() {
        let m = read_anchor(SYSMOD_RS);
        let at = pos(&m, "fn resolve_displaced_reply_debt(");
        assert_ne!(at, usize::MAX, "resolve fn missing");
        let body = fn_body_at(&m, at);
        // In-hold: tear only under the identity + generation check.
        let ident = pos(
            body,
            "tcb.reply_thread == Some(server_idx) && tcb.generation == displaced_gen",
        );
        let tear = pos(body, "tcb.reply_thread = None;");
        let lost = pos(body, "tcb.ipc_reply_lost = true;");
        let collect = pos(body, "woken = Some((displaced_idx, tcb.generation));");
        let blocked = pos(body, "tcb.is_logically_waiting_in(ThreadState::BlockedOnReceive)");
        for (name, p) in [
            ("identity+gen check", ident),
            ("tear", tear),
            ("reply_lost arm", lost),
            ("woken collect", collect),
            ("BlockedOnReceive gate", blocked),
        ] {
            assert_ne!(p, usize::MAX, "resolve lost its {name}");
        }
        // Post-hold: unblock via the generation-checked wake.
        assert!(
            body.contains("scheduler::unblock_thread_if_generation(idx, generation)"),
            "resolve does not unblock post-hold generation-exact"
        );
        // The armed reply_lost is conditional on no standing pending
        // (a standing pending_ipc IS the reply).
        assert!(
            body.contains("tcb.pending_ipc.is_none()"),
            "reply_lost arm lost its pending gate"
        );
        // The wake helper is generation-exact inside the hold.
        let s = read_anchor(SCHED_RS);
        let wat = pos(&s, "pub fn unblock_thread_if_generation(");
        assert_ne!(wat, usize::MAX, "unblock_thread_if_generation missing");
        let wbody = fn_body_at(&s, wat);
        assert!(
            wbody.contains("unblock_thread_inner(thread_idx, Some(generation))"),
            "the generation wake does not ride unblock_thread_inner"
        );
        let inner_at = pos(&s, "fn unblock_thread_inner_pred(");
        let inner = fn_body_at(&s, inner_at);
        let hold = pos(inner, "let mut thread = THREADS[thread_idx].lock()");
        assert_ne!(hold, usize::MAX, "wake mutation hold missing");
        let guarded: String = inner[hold..].chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            guarded.contains("expected_generation.is_some_and(|generation|generation!=entry.tcb.generation)"),
            "the deferred wake does not re-verify generation inside the hold"
        );
        // All 9 resolve call sites are post-hold positions; the stash
        // cells carry the displaced pair typed (usize, u64).
        assert_eq!(
            m.matches("resolve_displaced_reply_debt(").count(),
            10,
            "resolve call-site census drifted (def + 9 sites)"
        );
        assert!(
            m.contains("displaced_reply_debt") && m.contains("Option<(usize, u64)>"),
            "displaced stash cells lost their (idx, gen) typing"
        );
        // The commit closure is terminal: ipc_deposit_commit_leg
        // returns Ok((slots, deposited, result)) as its last
        // expression, so no post-commit failure path can strand a
        // stashed displaced pair. (The leg is a 4-indent impl method;
        // its close is `\n    }`, not column-0.)
        let c = read_anchor(CAPSPACE_RS);
        let cat = pos(&c, "fn ipc_deposit_commit_leg<");
        assert_ne!(cat, usize::MAX, "commit leg missing");
        let cend = c[cat..].find("\n    }").expect("commit-leg close") + cat;
        let cbody = &c[cat..cend + 6];
        let tail = cbody.trim_end();
        assert!(
            tail.ends_with("Ok((slots, deposited, result))\n    }"),
            "commit closure is not terminal -- Err arms could strand a stash"
        );
    }

    // ----- F-IT-REV-4: generation stamp + resolve re-verify -----

    /// `pub reply_owed_gen: u64` names the debt's generation; every
    /// `.reply_owed = Some` install kernel-wide stamps it adjacent
    /// (gate_reply_owed both arms, both inline gate replicas, the
    /// fastpath install, the chained install, both self-test
    /// seeds) -- the only stamp-free writes are take/restore
    /// `Some(reply_idx)` preserves. The resolve re-verifies the
    /// occupant's generation; a same-idx re-pair reports no
    /// displacement.
    #[test]
    fn heal_generation_stamp_and_reverify_real() {
        let t = read_anchor(TCB_RS);
        assert!(
            t.contains("pub reply_owed_gen: u64"),
            "tcb.rs lost the reply_owed_gen field"
        );
        // gate_reply_owed stamps on both arms and same-idx re-pair
        // reports no displacement.
        let m = read_anchor(SYSMOD_RS);
        let gat = pos(&m, "fn gate_reply_owed(");
        assert_ne!(gat, usize::MAX, "gate_reply_owed missing");
        let gbody = fn_body_at(&m, gat);
        assert!(
            gbody.contains("tcb.reply_owed = Some(client_idx);")
                && gbody.contains("tcb.reply_owed_gen = client_gen;"),
            "fresh-install arm lost its gen stamp"
        );
        assert!(
            gbody.contains("tcb.reply_owed.replace(client_idx)")
                && gbody.matches("tcb.reply_owed_gen = client_gen;").count() == 2,
            "replace arm lost its gen stamp"
        );
        assert!(
            gbody.contains("Some(i) if i == client_idx => None"),
            "same-idx re-pair arm lost its no-displacement exit"
        );
        // Every `.reply_owed = Some` site kernel-wide is either a
        // take/restore preserve (reply_idx) or stamps gen within the
        // next 5 lines (a corr comment may sit between).
        let mut installs = 0usize;
        let mut restores = 0usize;
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = String::from_utf8_lossy(&fs::read(&p).unwrap()).into_owned();
                    let lines: Vec<&str> = body.lines().collect();
                    for (i, l) in lines.iter().enumerate() {
                        if l.contains("reply_owed = Some") {
                            let window: String = lines[i..(i + 5).min(lines.len())].join("\n");
                            if l.contains("reply_idx") {
                                restores += 1;
                            } else {
                                installs += 1;
                                assert!(
                                    window.contains("reply_owed_gen"),
                                    "unstamped reply_owed install at {p:?}:{li}",
                                    li = i + 1
                                );
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(installs, 7, "stamped-install census drifted");
        assert_eq!(restores, 22, "take/restore census drifted");
        // reply_owed_gen is confined to the four machinery files --
        // no unstamped debt read anywhere else.
        let files = git(&["grep", "-l", "reply_owed_gen", "--", "kernel/src/"]);
        let mut set: Vec<&str> = files.lines().collect();
        set.sort_unstable();
        assert_eq!(
            set,
            [
                "kernel/src/arch/x86_64/syscall.rs",
                "kernel/src/sched/mod.rs",
                "kernel/src/sched/tcb.rs",
                "kernel/src/syscall/mod.rs",
            ],
            "reply_owed_gen escaped the machinery set"
        );
        // `reply_owed = None` writes are all clears (scheduler +
        // sched/mod + syscall/mod only).
        let clears = git(&[
            "grep",
            "-c",
            "reply_owed = None",
            "HEAD",
            "--",
            "kernel/src/",
        ]);
        let total: usize = clears
            .lines()
            .filter_map(|l| l.rsplit(':').next().and_then(|n| n.parse::<usize>().ok()))
            .sum();
        assert_eq!(total, 7, "reply_owed clear census drifted");
    }

    /// Hostile sweep over the heal machinery: the fastpath install
    /// is the ONLY ungated-looking write and it rides the upstream
    /// gate; the reply leg's restores all re-seat the taken idx;
    /// resolve never strands a stashed pair.
    #[test]
    fn new_defect_sweep_clean() {
        let a = read_anchor(ARCH_SYSCALL_RS);
        // The reply leg: `reply_owed.take()` at the head, every
        // Some(reply_idx) write is a restore on a non-commit arm.
        let take = pos(&a, "current_entry.tcb.reply_owed.take()");
        assert_ne!(take, usize::MAX, "reply leg lost its take");
        assert_eq!(
            a.matches("reply_owed = Some(reply_idx)").count(),
            22,
            "reply-leg restore census drifted"
        );
        // The chained install stamps the chained client's generation
        // within the install window.
        let chained = pos(&a, "current_entry.tcb.reply_owed = Some(next_client_idx);");
        assert_ne!(chained, usize::MAX, "chained install missing");
        let w = &a[chained..(chained + 400).min(a.len())];
        assert!(
            w.contains("current_entry.tcb.reply_owed_gen = next_client_entry.tcb.generation;"),
            "chained install lost its gen stamp"
        );
        // gate_reply_owed call-site census: def + 7 calls; the two
        // inline replicas at :193/:1319 carry the same is_none ->
        // stamp / replace -> stamp shape.
        let m = read_anchor(SYSMOD_RS);
        assert_eq!(
            m.matches("gate_reply_owed(").count(),
            8,
            "gate call-site census drifted (def + 7)"
        );
        assert_eq!(
            m.matches("tcb.reply_owed.replace(").count(),
            3,
            "busy-arm replace census drifted (gate + 2 inline)"
        );
        // No early return between the fastpath gate and the install
        // that could skip the eligibility ordering: the whole region
        // gate->install is a straight-line `return 0` gauntlet (the
        // gate's purpose is deferral, verified positionally).
        let gate = pos(&a, "if !receiver_entry.tcb.reply_owed.is_none() {");
        let install = pos(&a, "receiver_entry.tcb.reply_owed = Some(current_idx);");
        let region = &a[gate..install];
        assert!(
            !region.contains("reply_owed ="),
            "a second reply_owed write slipped between gate and install"
        );
    }

    // ----- defect flips are real literals, census honest -----

    /// The subject pins' defect asserts are verbatim (names intact)
    /// and each asserts a REAL healed literal present in the live
    /// code -- the flips came from the mechanism, not edited asserts.
    #[test]
    fn defect_flips_via_real_literals() {
        let fix = read_anchor(REVFIX_PIN);
        for name in [
            "defect_rev1_displaced_waiter_never_woken",
            "defect_rev2_fastpath_install_ungated",
            "defect_rev4_displaced_resolve_no_generation",
        ] {
            assert!(
                fix.contains(&format!("fn {name}")),
                "rev-fix pin defect assert missing: {name}"
            );
        }
        for lit in ["unblock", "woken", "reply_owed.is_none()", "generation"] {
            assert!(fix.contains(lit), "rev-fix pin lost its {lit} needle");
        }
        let audit = read_anchor(AUDIT_PIN);
        assert!(
            audit.contains("fn defect_m_itarev1_fastpath_reply_owed_gated"),
            "audit pin defect assert missing"
        );
        assert!(
            audit.contains("reply_owed = Some(current_idx)")
                && audit.contains("reply_owed.is_none()"),
            "audit pin lost its fastpath needles"
        );
        // The healed literals the pins needle are live in the code
        // (re-derived in the heal tests above; asserted directly here
        // so a flip-by-pin-edit without the code fails too).
        let a = read_anchor(ARCH_SYSCALL_RS);
        assert!(a.contains("receiver_entry.tcb.reply_owed.is_none()"));
        let m = read_anchor(SYSMOD_RS);
        let body = fn_body_at(&m, pos(&m, "fn resolve_displaced_reply_debt("));
        assert!(body.contains("unblock_thread_if_generation") && body.contains("generation"));
        // The corr pin's own re-derivations stand verbatim.
        let corr = read_anchor(CORR_PIN);
        for name in ["fastpath_install_gated", "census_cells_live_at_tip"] {
            assert!(
                corr.contains(name),
                "corr pin's re-derivation missing: {name}"
            );
        }
    }

    /// The disclosed integrator edits are exactly what landed: the
    /// four finding rows carry the corr lane's assignee plus the
    /// stamped MERGED status, and the re-aimed census literals
    /// re-measure exactly AT the merge commit (rows/decls via
    /// `git show`, defect sites via `git grep`, kernel/src loc +
    /// scope + ipc dir_loc via per-file `git show` walks of the
    /// merge tree, R0_14 fused cells verbatim at merge).
    #[test]
    fn integrator_edits_disclosed_and_census_honest() {
        let ledger = read_anchor(LEDGER);
        for id in ["F-ITA-REV-1", "F-IT-REV-1", "F-IT-REV-2", "F-IT-REV-4"] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} ledger row missing"));
            assert!(
                row.contains("corr-w25-ipc-pairing") && row.contains("MERGED"),
                "{id} row not stamped by this merge: {row}"
            );
        }
        // Re-measure the census literals AT the merge commit.
        let track_at_merge = git(&["show", &format!("{CORR_MERGE}:{TRACKER}")]);
        let rows = track_at_merge
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_225, "merge-time TRACK-U row census disagrees");
        let lib_at_merge = git(&["show", &format!("{CORR_MERGE}:{LIB_RS}")]);
        let decls = lib_at_merge
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_439, "merge-time decl census disagrees");
        let grep = git(&[
            "grep",
            "-c",
            "fn defect_",
            CORR_MERGE,
            "--",
            "kernel/tests/r01a-host/src",
        ]);
        let sites: usize = grep
            .lines()
            .filter_map(|l| l.rsplit(':').next().and_then(|n| n.parse::<usize>().ok()))
            .sum();
        assert_eq!(sites, 1_450, "merge-time defect-site census disagrees");
        // dir_loc at merge: per-file wc over the merge tree's .rs
        // files under kernel/src (the lossy-decode + unterminated-tail
        // convention).
        let files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src"]);
        let mut loc = 0usize;
        for f in files.lines().filter(|f| f.ends_with(".rs")) {
            let body = git(&["show", &format!("{CORR_MERGE}:{f}")]);
            loc += wc_loc(&body);
        }
        assert_eq!(loc, 173_897, "merge-time kernel/src loc disagrees");
        // The audit scope + syscall/mod.rs wc + ipc dir_loc at merge.
        let scope: usize = SCOPE
            .iter()
            .map(|f| wc_loc(&git(&["show", &format!("{CORR_MERGE}:{f}")])))
            .sum();
        assert_eq!(SCOPE.len(), 15, "scope file count drifted");
        assert_eq!(scope, 22_102, "merge-time scope census disagrees");
        let sysmod = wc_loc(&git(&["show", &format!("{CORR_MERGE}:{SYSMOD_RS}")]));
        assert_eq!(sysmod, 9_872, "merge-time syscall/mod.rs wc disagrees");
        let ipc_files = git(&["ls-tree", "-r", "--name-only", CORR_MERGE, "kernel/src/ipc"]);
        let mut ipc = 0usize;
        for f in ipc_files.lines().filter(|f| f.ends_with(".rs")) {
            ipc += wc_loc(&git(&["show", &format!("{CORR_MERGE}:{f}")]));
        }
        assert_eq!(ipc, 2_505, "merge-time ipc dir_loc disagrees");
        // The R0_14 fused cells at merge (comma-forms verbatim).
        let r0 = git(&["show", &format!("{CORR_MERGE}:{R0_14_DOC}")]);
        for cell in ["9,042", "21,633", "12,400", "173,897"] {
            assert!(
                r0.contains(cell),
                "R0_14 fused cell missing at merge: {cell}"
            );
        }
    }

    /// The merge->tip kernel/src window is fully disclosed: every file
    /// in the delta is attributable to the subsequent documented heals
    /// (PR #813 corr-w25-pmm-freedoc: mm/pmm.rs; PR #815
    /// corr-w25-vcpu-pending-relatch: vm.rs; PR #816
    /// corr-w25-space-doors: cap/space.rs; PR #817
    /// corr-w25-vmx-rip-order: vmx.rs + vmxrun.rs). The four heal
    /// files (and the three machinery files) are byte-identical
    /// merge->tip.
    #[test]
    fn merge_to_tip_window_disclosed() {
        let names = git(&[
            "diff",
            "--name-only",
            CORR_MERGE,
            MERGED_TIP,
            "--",
            "kernel/src/",
        ]);
        let mut got: Vec<&str> = names.lines().collect();
        got.sort_unstable();
        assert_eq!(
            got, TIP_WINDOW_DISCLOSED,
            "merge->tip kernel/src delta outside the disclosed set"
        );
        for f in HEAL_FILES.iter().chain(MACHINERY_FILES.iter()) {
            assert!(
                git_out(&["diff", "--quiet", CORR_MERGE, MERGED_TIP, "--", f]).0,
                "heal file {f} drifted after the merge under review"
            );
        }
    }

    /// Census cells are LIVE values at this lane's head: TRACK-U
    /// `| ` rows and lib.rs `pub mod ` decls each gain exactly +1
    /// from this lane's records; the defect-site census gains this
    /// pin's own occurrences; kernel/src loc is unchanged (record-only).
    #[test]
    fn census_cells_live() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 1_232, /* +1 rev-corr-ipc-pairing row over base 1_231 */
            "TRACK-U row census drifted -- expected +1 rev-corr row"
        );
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decls, 1_446, /* +1 r_rev_corr_ipc_pairing decl over base 1_445 */
            "lib.rs decl census drifted -- expected +1 rev-corr decl"
        );
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(
            mine, 6,
            "six `fn defect_` occurrences in this file: the defect-flips \
             re-verifier name + the audit-pin defect-name needle + the \
             sites-loop needle + the git-grep needle + the self-count \
             needle + this assert's message literal"
        );
        assert_eq!(sites, 1_473 + mine, "defect-site census drifted");
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(
            loc, 174_754,
            "kernel/src loc census drifted (record-only lane)"
        );
    }

    /// Zero production bytes changed: this lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (review doc +
    /// findings ledger + pin + tracker + lib.rs + .gitignore +
    /// evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let names = git(&["diff", "--name-only", BASE, LANE_HEAD]);
        for line in names.lines() {
            assert!(
                line == REVIEW_DOC
                    || line == LEDGER
                    || line == TRACKER
                    || line == SELF_RS
                    || line == LIB_RS
                    || line == GITIGNORE
                    || line.starts_with(&format!("{EVID_DIR}/"))
                    || line == SIDECAR,
                "production byte drifted into the review window: {line}"
            );
        }
    }

    /// Bookkeeping: sorted MODS seat + pair-adjacent ROWS + END decl
    /// with the successor_admits hatch + TRACK-U END row + .gitignore
    /// negations + review doc + ledger section + sidecar + evidence
    /// dir; every authored surface US-ASCII.
    #[test]
    fn rev_corr_bookkeeping_and_ascii() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_corr_ipc_pairing;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-corr-ipc-pairing |"),
            "ROWS admit missing"
        );
        // Sorted MODS seat: r_rev_corr_cap_lifecycle_rev <
        // r_rev_corr_ipc_pairing < r_rev_corr_pmm_cdt.
        let mine = line_idx(&lib, "\"r_rev_corr_ipc_pairing\"");
        let prev = line_idx(&lib, "\"r_rev_corr_cap_lifecycle_rev\"");
        let next = line_idx(&lib, "\"r_rev_corr_pmm_cdt\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the corr row.
        let corr_row = line_idx(&lib, "\"| corr-w25-ipc-pairing |\"");
        let my_row = line_idx(&lib, "\"| rev-corr-ipc-pairing |\"");
        assert_eq!(
            my_row,
            corr_row + 1,
            "rev-corr row not pair-adjacent to the corr row"
        );
        assert!(
            lib.contains("pub mod r_rev_corr_ipc_pairing;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_corr_ipc_pairing;" || successor_admits(last_decl),
            "rev-corr decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker
                .lines()
                .last()
                .map(|l| l.starts_with("| rev-corr-ipc-pairing |") || successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-corr-ipc-pairing/**/*.{log,txt}",
            "!kernel/logs/rev-corr-ipc-pairing/**/*.log",
            "!kernel/logs/rev-corr-ipc-pairing/**/*.txt",
            "!kernel/logs/solo-integration/rev-corr-ipc-pairing.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let findings = read_anchor(LEDGER);
        assert!(
            findings.contains("### rev-corr-ipc-pairing findings"),
            "ledger section missing"
        );
        // SOUND lane: the section is a clean-records note -- no new
        // finding ids were minted by this review.
        let section_at = pos(&findings, "### rev-corr-ipc-pairing findings");
        let section = &findings[section_at..];
        assert!(
            section.contains("SOUND") && !section.contains("| F-RCIP-"),
            "ledger section must record the clean verdict"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("VERDICT:") && doc.contains("SOUND"));
        for id in [
            "F-ITA-REV-1",
            "F-IT-REV-1",
            "F-IT-REV-2",
            "F-IT-REV-3",
            "F-IT-REV-4",
            "F-IT-REV-5",
        ] {
            assert!(doc.contains(id), "review doc missing {id}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
        assert!(
            repo_root().join(EVID_DIR).is_dir(),
            "evidence dir missing: {EVID_DIR}"
        );
        // Whole-file ASCII on authored surfaces; TRACKER/LIB carry
        // pre-existing non-ASCII bytes (line-level check there).
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let bytes = fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_rev_corr_ipc_pairing") || l.contains("rev-corr-ipc-pairing"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in lib.rs");
        }
        for line in tracker
            .lines()
            .filter(|l| l.contains("rev-corr-ipc-pairing"))
        {
            assert!(line.is_ascii(), "non-ASCII rev-corr line in TRACK-U");
        }
        for line in findings
            .lines()
            .filter(|l| l.contains("rev-corr-ipc-pairing"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in ledger");
        }
    }

    /// The abi-freeze gate as observed at this lane's head: either
    /// green (amendment-backed/no surface drift) or the
    /// stale-manifest class with every printed diff line confined to
    /// record shapes.
    #[test]
    fn abi_freeze_gate_observed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo_root())
            .output()
            .expect("abi-freeze run");
        let txt = String::from_utf8_lossy(&out.stdout);
        if out.status.success() {
            assert!(
                txt.contains("amendment-backed") || txt.contains("no surface drift"),
                "abi-freeze output shape: {txt}"
            );
            return;
        }
        assert!(
            txt.contains("FAIL: committed manifest is stale"),
            "abi-freeze failed for a non-staleness reason:\n{txt}"
        );
        for l in txt.lines() {
            if (l.starts_with('+') || l.starts_with('-'))
                && !l.starts_with("+++")
                && !l.starts_with("---")
            {
                let body = l[1..].trim();
                assert!(
                    body.is_empty()
                        || body.matches('|').count() >= 3
                        || body.starts_with('[')
                        || body.starts_with("sha256:"),
                    "abi-freeze red diff carries a non-record line: {l}"
                );
            }
        }
    }
}
