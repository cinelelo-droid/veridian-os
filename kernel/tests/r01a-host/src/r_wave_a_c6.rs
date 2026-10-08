//! `r_wave_a_c6` — lane `feat/wave-a-c6` (wave-a-c6): Wave A step 6
//! (final) of the init-slim map (`docs/plans/WAVE-A-INIT-SLIM-MAP.md`
//! §6 step 6) — the closing pin sweep + docs. No code motion: the
//! `r_wave_a_c1..c5` needle sweep found zero stale pins at merged tip
//! (host suite green at the lane base — every moved-surface needle was
//! already re-aimed by its successor lane); the one stale *source*
//! needle — spawn_door.rs's doc claim that init's main thread parks in
//! `sender_loop` — is re-derived in place (Re-aim (wave-a-c6),
//! 1312 -> 1314). The central census table gains the remaining init/src
//! per-file cells at final truth, the plan doc closes with the per-step
//! LoC table (6,156 → 4,514 → 1,035 → 1,040 → 452), `| wave-a-c6 |` is
//! the `## U-ledger` END row, and
//! `kernel/logs/solo-integration/wave-a-c6.cmd.txt` holds the verbatim
//! gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const PLAN: &str = "docs/plans/WAVE-A-INIT-SLIM-MAP.md";
    const DOC: &str = "docs/tracku/WAVE-A-C6.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave-a-c6.cmd.txt";

    /// The init/src tree at Wave-A-final shape: exactly these eight
    /// files, each pinned at its measured LoC through the central
    /// `expected_count` table — no `||`-joined history, no extra file
    /// (registry_srv.rs is gone; no new module may appear silently).
    // Re-aim (merge pm-domain): spawn authority moved to pm/src —
    // spawn_door/proc_table/loader/spawn_pool left init; pm_delegation
    // (the delegation-pack builder) is the new file.
    const INIT_SRC_FILES: [&str; 6] = [
        "init/src/loader.rs",
        "init/src/loader/claim_span.rs",
        "init/src/main.rs",
        "init/src/pm_delegation.rs",
        "init/src/runtime.rs",
        "init/src/tar.rs",
    ];

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Recursive .rs listing of a repo-relative dir (r_wave_a_c1 idiom).
    fn rs_files_under(rel_dir: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root().join(rel_dir)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") {
                    continue;
                }
                out.push(
                    p.strip_prefix(repo_root())
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
        out.sort();
        out
    }

    /// Final-state census: init/src carries exactly the eight production
    /// files at their Wave-A-terminal LoC, all via the central table.
    #[test]
    fn init_src_file_set_and_loc_final() {
        let mut found = rs_files_under("init/src");
        found.sort();
        let mut want: Vec<&str> = INIT_SRC_FILES.to_vec();
        want.sort();
        assert_eq!(found, want, "init/src file set drifted");
        for f in INIT_SRC_FILES {
            let n = read_anchor(f).lines().count();
            assert_eq!(n, crate::expected_count(f), "{f} LoC drifted ({n})");
        }
        // init/src total: 5,728 LoC (Re-aim (slot-498): +11 — doorbell
        // slot move to 499 + FATAL failure arms + provenance comment;
        // Re-aim (pm-domain-r1-corr): +18 — loud pack-build failure +
        // WRITE|GRANT sentinel mint + doc fixes in pm_delegation.rs;
        // Re-aim (merge pm-domain): spawn authority moved to pm/src —
        // 7,154 at the Wave-A close).
        let total: usize = INIT_SRC_FILES
            .iter()
            .map(|f| read_anchor(f).lines().count())
            .sum();
        // Re-aim (door-8-r1): +14 — sync mints ALL→RW + n-DOOR-8-2 comment.
        // Re-aim (pm-failure-domain): +157 — pm_delegation watch
        // machinery (+143), tcb_exit_status wrapper (+9), main tail
        // watch call (+5).
        // Re-aim (pm-failure-domain-r1): +39 — R-PFD-1 retry-per-yield
        // delete + PM_DELETED latch + doc-block nits in
        // pm_delegation.rs.
        // Re-aim (least-privilege): +19 — ten ALL-mint narrowings +
        // provenance comments in loader.rs.
        // Re-aim (pm-failure-domain-r2): +132 — R-PFD-R1-1 refusal
        // classification probe + bounded class prints in
        // pm_delegation.rs.
        // Re-aim (pm-failure-domain-r3): +40 — R-PFD-R2-1 presence-
        // proven permanent verdict + budgeted refusal prints in
        // pm_delegation.rs.
        // Re-aim (r3-nits): +2 — R-PFD-R3-2 doc line in pm_delegation.
        // Re-aim (pm-register): +9 — grant_untyped bootstrap untyped
        // re-derived to R|W|G + provenance comment in loader.rs.
        assert_eq!(
            total, 7_060, /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union 2): 6_971 -> 7_060 /* Re-aim (sweep-w16-census): init/src total -> 7_060 at sweep tip */ -- loader union recount +13 */ /* Re-aim (merge-w13-guest-oom union): 6_850 -> 6_971 */ /* Re-aim (w13-guest-oom): init/src recount 6,841 -> 6,850 -- lane legs loader.rs (grant band 72 slots + probe-and-stop carve) */ /* Re-aim (sweep-w13): init/src census 6,835 -> 6,841 — w10-guest-tick loader +6 */ /* Re-aim (merge-sweep-w12): init/src recount (+8 loader) at fused tip */ /* Re-aim (merge-corr-w11-virtio-blk): init/src recount (+3 loader) */ /* Re-aim (merge-corr-w11-hpet-ioapic): init/src recount (+3 loader) */
            "init/src total LoC drifted ({total})"
        ) /* Re-aim (w9-native-halt-console): init/src recount */
        /* Re-aim (merge-w4-bzimage-consumer): init/src recount */
        ; // Re-aim (w4-bzimage-consumer): +3 — loader staging trim // Re-aim (corr-w2-choreo-pool-headroom): +98 — loader.rs scoped RPC door + unwind + literal cross-ref // Re-aim (w2-choreo-pool-headroom): +108 — loader +35 (untyped_source field + routing), runtime +16 (_from retype variants), pm_delegation +1 // Re-aim (cnode-gates-d1): +1 — tcb_migrate gains the tcb_cptr param
          // Re-aim (w4-bzimage-consumer): +461 — loader payload-window staging + stage_span re-aim comment
          // staging (PayloadSkip/PayloadStage machinery), pm_delegation
          // payload-arm door, init main tar-handoff call.
        assert!(
            !repo_root().join("init/src/registry_srv.rs").exists(),
            "init/src/registry_srv.rs resurrected"
        );
    }

    /// init/src/main.rs item census at final shape: exactly six `fn`
    /// items (the df-gate probe, the two bootcheck provisioning fns,
    /// `_start`, `print_u64`, `panic`) and five `mod` decls — the slim
    /// contract of map §7, nothing else.
    #[test]
    fn init_main_item_census() {
        let main = read_anchor("init/src/main.rs");
        assert_eq!(
            main.matches("fn ").count(),
            6,
            "init/src/main.rs fn census drifted"
        );
        for f in [
            "fn df_gate_probe()",
            "fn provision_bootcheck_authority(",
            "fn signal_bootcheck_ready()",
            "pub extern \"C\" fn _start(",
            "fn print_u64(",
            "fn panic(",
        ] {
            assert!(main.contains(f), "init/src/main.rs lost `{f}`");
        }
        assert_eq!(
            main.matches("mod ").count(),
            4, // Re-aim (merge pm-domain): spawn_door/proc_table mods out, pm_delegation in
            "init/src/main.rs mod census drifted"
        );
        for m in [
            "mod runtime;",
            "mod loader;",
            "mod pm_delegation;",
            "mod tar;",
        ] {
            assert!(main.contains(m), "init/src/main.rs lost `{m}`");
        }
    }

    /// No payload left in init: the whole init/src tree carries none of
    /// the moved evidence needles — no payload sections/markers, no
    /// gauntlet fns, no probe plumbing, no feature flag.
    #[test]
    fn no_payload_left_in_init() {
        for f in INIT_SRC_FILES {
            let text = read_anchor(f);
            for gone in [
                "PAYLOAD_START",
                "PAYLOAD_END",
                "fn validate_multi_process(",
                "fn cleanup_multi_process_resources(",
                "fn reg_doomed_client_entry(",
                "fn reg_lookup_call(",
                "REG_DOOMED_TIMED_OUT",
                "REG_DOOMED_TCB_SLOT",
                "fn sender_loop(",
                "fn r01c2_sender_loop(",
                "fn receiver_loop(",
                "fn r01c2_receiver_loop(",
                "fn r01c2_worker_loop(",
                "mod registry_srv;",
                ".registry_srv.text",
                "INIT_IMAGE_BASE",
                "ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST",
                "fn ai_daemon_entry(",
                "fn demand_test_thread_entry(",
                "ioport_test_thread",
                "use bootcheck::",
            ] {
                assert!(!text.contains(gone), "{f} kept evidence `{gone}`");
            }
        }
        // init/linker.ld collects no payload sections at all.
        let init_ld = read_anchor("init/linker.ld");
        for gone in [
            ".echo_srv.text",
            ".shmem_srv.text",
            ".console_srv.text",
            ".shell.text",
            ".registry_srv.text",
        ] {
            assert!(
                !init_ld.contains(gone),
                "init/linker.ld kept payload section `{gone}`"
            );
        }
    }

    /// The moved surfaces live in bootcheck at their post-move homes —
    /// the c1..c5 pins' positive needles still bind there (sweep
    /// corroboration: gauntlet legs, choreo threads, payload twins).
    #[test]
    fn moved_surfaces_live_in_bootcheck() {
        let g = read_anchor("bootcheck/src/gauntlet.rs");
        for needle in [
            "fn sender_loop(",
            "fn validate_multi_process(",
            "fn validate_registry_reply_failure()",
            "fn reg_doomed_client_entry(",
            "\"[init-tx] sender online\\n\"",
        ] {
            assert!(g.contains(needle), "gauntlet lost `{needle}`");
        }
        let c = read_anchor("bootcheck/src/choreo.rs");
        for needle in [
            "fn tcg_choreo_thread() -> !",
            "fn svc_revoke_choreo_thread() -> !",
            "fn pt_choreo_thread() -> !",
        ] {
            assert!(c.contains(needle), "choreo lost `{needle}`");
        }
        for f in [
            "bootcheck/src/payload_echo.rs",
            "bootcheck/src/payload_shmem.rs",
            "bootcheck/src/payload_console.rs",
            "bootcheck/src/payload_shell.rs",
            "bootcheck/src/payload_common.rs",
            "bootcheck/src/payload_registry.rs",
        ] {
            assert!(repo_root().join(f).exists(), "{f} missing");
        }
    }

    /// The plan doc closes with the per-step LoC table — the pinned
    /// history of main.rs's slim-down plus the final per-file census.
    #[test]
    fn plan_closes_with_per_step_table() {
        let plan = read_anchor(PLAN);
        for needle in [
            "## 8. Close-out",
            "Wave A complete",
            "| pre-A | 6,156 |",
            "| A-c2 | 4,514 |",
            "| A-c3 | 1,035 |",
            "| A-c4 | 1,040 |",
            "| A-c5 | 452 |",
            "7,154",
        ] {
            assert!(plan.contains(needle), "plan close-out missing `{needle}`");
        }
        // The table's rows sit in step order.
        assert_in_order(
            &plan,
            &[
                "| pre-A | 6,156 |",
                "| A-c2 | 4,514 |",
                "| A-c3 | 1,035 |",
                "| A-c4 | 1,040 |",
                "| A-c5 | 452 |",
            ],
        );
    }

    /// The lane's own bookkeeping: doc, sidecar, ledger END row,
    /// lib.rs END decl, successor_admits MODS/ROWS.
    #[test]
    fn bookkeeping_and_ledger() {
        let doc = read_anchor(DOC);
        for needle in [
            "wave-a-c6",
            "pin sweep",
            "6156",
            "452",
            "sender_loop",
            "expected_count",
            "Step 6",
        ] {
            assert!(doc.contains(needle), "WAVE-A-C6.md missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result: ok"),
            "sidecar missing the host-suite tail"
        );
        let tracker = read_anchor(TRACKER);
        let last = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger has no rows");
        assert!(
            last.contains("| wave-a-c6 |") || successor_admits(last),
            "ledger END row is not wave-a-c6"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_wave_a_c6;" || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_wave_a_c6"
        );
        assert!(
            successor_admits("pub mod r_wave_a_c6;"),
            "MODS missing self"
        );
        assert!(successor_admits("| wave-a-c6 |"), "ROWS missing self");
    }

    /// The lane's re-aim census — every marker the lane planted in
    /// pre-existing pins, per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[
            ("kernel/tests/r01a-host/src/lib.rs", 4),
            ("kernel/tests/r01a-host/src/r_audit_door1.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge4.rs", 1),
        ];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (wave-a-c6)").count(),
                *n,
                "{path} Re-aim (wave-a-c6) count drifted"
            );
        }
    }
}
