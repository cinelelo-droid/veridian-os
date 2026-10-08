//! Lane `rev/tcg-gate-1` (r_rev_tcg_gate): hostile review of merged
//! `feat/tcg-gate` (`0f183f46`, merge `44d76cdb`; gate
//! `tools/check-boot-smoke.sh`, doc `docs/tracku/TCG-GATE.md`, pins
//! `r_tcg_gate.rs`; report `docs/audits/REV-TCG-GATE.md`).
//!
//! Verdict REVISE — `0c/1M/3m/7n`. The load-bearing machinery
//! verifies sound: pending→unclaimed mode detection fails closed
//! (never vacuous), the `ps` probe marker is ACK-gated, the
//! `[uart] claimed by` detector rides the ungateable emergency-write
//! path, the poll is deadline-bounded, FIFO/lifecycle/staging are
//! correct, and the gate is genuinely unwired from check-abi-freeze.
//! The headline defect: `PROBE_LS_MARKER="vfs:"` is satisfied by the
//! REFUSAL line `vfs: not registered` (observed live on this lane's
//! own gate run, serial line 425) — the documented "ls proves
//! registry + vfs + tmpfs serving" leg is void. Defect pins bind the
//! broken truth so a corrective must edit them out; sound pins hold
//! the verified machinery so it cannot silently rot.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const DOC: &str = "docs/tracku/TCG-GATE.md";
    const REV_DOC: &str = "docs/audits/REV-TCG-GATE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-tcg-gate-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ABI_GATE: &str = "tools/check-abi-freeze.sh";
    const SHELL: &str = "shell/src/main.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const KERN_MAIN: &str = "kernel/src/main.rs";

    /// M-TG-1: `PROBE_LS_MARKER="vfs:"` was satisfied by the refusal
    /// path — `cmd_ls` writes the namespace tag BEFORE the `fs_open`
    /// outcome is known, so `vfs: not registered` carried the marker
    /// verbatim. CLOSED by corr/tcg-gate-r1: the marker is now the
    /// namespace header as a SOLE line (`PROBE_LS_MARKERS` +
    /// `probe_ls_answered` anchored grep) — the refusal line still
    /// carries the substring but can never satisfy it.
    /* Re-aim (tcg-gate-r1): defect pin re-derived at merged truth —
    binds the FIXED shape; a bare-substring marker is a regression. */
    #[test]
    fn defect_ls_probe_marker_fires_on_refusal() {
        let script = read_anchor(SCRIPT);
        assert!(
            !script.contains("PROBE_LS_MARKER=\"vfs:\""),
            "bare-substring ls marker back — M-TG-1 regression"
        );
        assert!(
            script.contains("PROBE_LS_MARKERS=(\"vfs:\" \"tmpfs:\")"),
            "ls probe markers lost the namespace header set"
        );
        assert!(
            script.contains("probe_ls_answered()"),
            "anchored ls-answer helper gone"
        );
        assert!(
            script.contains("^${m}[[:space:]]*$"),
            "header-line anchor gone — refusals satisfy again"
        );
        let shell = read_anchor(SHELL);
        let ls = shell
            .find("for (svc, tag) in [(\"vfs\", \"vfs\"), (\"tmpfs\", \"tmpfs\")]")
            .expect("cmd_ls namespace loop gone");
        let window = &shell[ls..ls + 2000];
        // Ground truth unchanged: the tag prints unconditionally and
        // the success arm adds the header's own line — the marker is
        // that line, not the substring.
        assert!(
            window.contains("con_write(con, tag.as_bytes());"),
            "cmd_ls no longer emits the bare tag — re-derive M-TG-1"
        );
        assert!(
            window.contains("con_write(con, b\":\\r\\n\");"),
            "cmd_ls header line emission changed — re-derive M-TG-1"
        );
        assert!(
            window.contains("refuse_line(con, \": not registered\")"),
            "cmd_ls refusal arm changed — re-derive M-TG-1"
        );
        // The composed refusal line still carries the substring —
        // and still fails the anchored shape.
        let composed = format!("vfs{}", ": not registered");
        assert!(composed.contains("vfs:"));
        assert_ne!(composed.trim_end(), "vfs:");
    }

    /// m-TG-1: probes were one-shot — `probes_sent` latched 0→1 and
    /// nothing re-injected inside the window, so a TCG-slow (not
    /// wedged) service read as `probes-unanswered`. CLOSED by
    /// corr/tcg-gate-r1: bounded re-injection on `TCG_SMOKE_PROBE_RETRY`
    /// (30s) inside `probe_deadline`, re-asking only the still-
    /// unanswered probe; the first-injection latch still arms once.
    /* Re-aim (tcg-gate-r1): defect pin re-derived at merged truth. */
    #[test]
    fn defect_probes_are_one_shot() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("probes_sent=0"));
        assert!(
            script.contains("if [[ \"$all_seen\" -eq 1 && \"$probes_sent\" -eq 0 ]]"),
            "probe injection guard changed — re-derive m-TG-1"
        );
        assert!(script.contains("probe_retry_s=\"${TCG_SMOKE_PROBE_RETRY:-30}\""));
        assert!(script.contains("probe_next=$(( now_s + probe_retry_s ))"));
        assert!(
            script.contains("\"$now_s\" -ge \"$probe_next\" && \"$now_s\" -lt \"$probe_deadline\""),
            "retry not bounded by probe_deadline — re-derive m-TG-1"
        );
        assert!(script.contains("if ! probe_ls_answered; then"));
        assert!(script.contains("if ! wire_has \"$PROBE_PS_MARKER\"; then"));
        assert_eq!(
            script.matches("probes_sent=1").count(),
            1,
            "probes_sent latched more than once — re-derive m-TG-1"
        );
    }

    /// m-TG-2: `probes-unanswered` unconditionally recorded
    /// `rx_silent=1` — but the verdict keyed on marker absence alone,
    /// so an answered-but-marker-missing run was mislabeled as a silent
    /// RX path (observed live). CLOSED by corr/tcg-gate-r1: rx_silent
    /// fires only inside the zero-post-injection-growth arm
    /// (`log_now <= probe_rx_bytes`); the else-arm records
    /// `probe_answers_unmatched=1` and points at service readiness.
    /* Re-aim (tcg-gate-r1): defect pin re-derived at merged truth. */
    #[test]
    fn defect_rx_silent_mislabels_answered_probes() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("verdict=\"probes-unanswered\""));
        // Silence reference is snapshotted at first injection.
        assert!(script.contains("probe_rx_bytes=\"$(wc -c < \"$log_path\""));
        // rx_silent=1 must sit inside the byte-delta gate, before the
        // unmatched else-arm — an unconditional write is a regression.
        let gate = script
            .find("\"$log_now\" -le \"$probe_rx_bytes\"")
            .expect("rx_silent byte-delta gate gone");
        let after = &script[gate..];
        let rx = after
            .find("echo \"rx_silent=1\" >> \"$cmd_side\"")
            .expect("rx_silent sidecar write gone");
        let unmatched = after
            .find("probe_answers_unmatched=1")
            .expect("probe_answers_unmatched class gone — re-derive m-TG-2");
        assert!(rx < unmatched, "rx_silent must precede the unmatched arm");
        assert!(script.contains("guest UART RX path silent"));
        // The verdict is still armed by deadline+marker-absence; only
        // the sidecar classification gained the traffic check.
        assert!(
            script
                .contains("if [[ \"$probe_deadline\" -gt 0 && $(date +%s) -ge $probe_deadline ]]"),
            "probe deadline check changed — re-derive m-TG-2"
        );
    }

    /// m-TG-3: the forbidden set could not express the kernel-
    /// exception fatal class — `[EXCEPTION]` rides the unconditional
    /// int3 self-test benignly (cannot be added wholesale) and the
    /// only fatal discriminator was lowercase `This is fatal —
    /// halting.` CLOSED by corr/tcg-gate-r1: `exception_hit` scopes
    /// the token (any non-#BP exception line, or a SECOND #BP, is a
    /// forbidden hit) and `This is fatal` joined FORBIDDEN_PATTERNS.
    /* Re-aim (tcg-gate-r1): defect pin re-derived at merged truth —
    pins the scoped coverage; wholesale `"EXCEPTION"` stays banned. */
    #[test]
    fn defect_fatal_exception_vocabulary_escapes_scan() {
        let script = read_anchor(SCRIPT);
        let intr = read_anchor(INTERRUPTS);
        let main = read_anchor(KERN_MAIN);
        for pat in [
            "FATAL",
            "PANIC",
            "panic",
            "FAIL",
            "unhandled",
            "This is fatal",
        ] {
            assert!(
                script.contains(&format!("\"{pat}\"")),
                "FORBIDDEN_PATTERNS lost {pat}"
            );
        }
        // The scoped exception rule must exist and stay scoped.
        assert!(script.contains("exception_hit()"));
        assert!(script.contains("grep -avF \"[EXCEPTION] #BP\""));
        assert!(script.contains("\"${bp_count:-0}\" -gt 1"));
        // The escape shapes' SOURCE truth still lives here: halting
        // handlers + the fatal discriminator + the benign self-test
        // that blocks the naive wholesale fix.
        assert!(intr.contains("[EXCEPTION] #DE Division Error"));
        assert!(intr.contains("This is fatal — halting."));
        assert!(intr.contains("halt_loop();"));
        assert!(main.contains("[KERN] Testing breakpoint exception"));
        assert!(
            !script.contains("\"EXCEPTION\""),
            "EXCEPTION joined FORBIDDEN_PATTERNS — self-test false-positive risk"
        );
    }

    /// Claimed mode's eval asserts only spine + UART markers +
    /// probes; the pm trio, choreo arm, and presence set live only in
    /// the unclaimed else-branch — under claim they are held in the
    /// diverted ring, unasserted. Coverage-drop pin (documented for
    /// bootcheck; the vfs leg is M-TG-1).
    #[test]
    fn claimed_mode_drops_unclaimed_coverage() {
        let script = read_anchor(SCRIPT);
        let eval = script
            .find("if [[ \"$claim_mode\" == \"claimed\" ]]; then\n    scan_log presence \"${UART_MARKERS[@]}\"")
            .expect("claimed-mode eval branch gone");
        let tail = &script[eval..];
        let else_idx = tail.find("\nelse").expect("claimed eval else gone");
        let claimed_branch = &tail[..else_idx];
        assert!(!claimed_branch.contains("PM_CHAIN"));
        assert!(!claimed_branch.contains("CHOREO_EXPECT"));
        assert!(!claimed_branch.contains("SMOKE_PRESENCE"));
        assert!(!claimed_branch.contains("SMOKE_SPINE_EXT"));
        // And the unclaimed else still carries the full set.
        assert!(script.contains("${PM_CHAIN[@]}"));
        assert!(script.contains("${CHOREO_EXPECT[@]}"));
        assert!(script.contains("${SMOKE_PRESENCE[@]}"));
    }

    /// n-TG-1: `kill_qemu` was SIGTERM-only — a TERM-ignoring QEMU
    /// wedged `wait` forever, outside the `--timeout` bound. CLOSED by
    /// corr/tcg-gate-r1: bounded TERM grace (10×0.5s liveness poll)
    /// then `kill -9`.
    /* Re-aim (tcg-gate-r1): defect pin re-derived at merged truth. */
    #[test]
    fn defect_kill_qemu_lacks_escalation() {
        let script = read_anchor(SCRIPT);
        let start = script.find("kill_qemu() {").expect("kill_qemu gone");
        let body_end = start + script[start..].find("\n}").expect("kill_qemu body gone");
        let body = &script[start..body_end];
        assert!(body.contains("kill \"$qpid\""));
        assert!(body.contains("wait \"$qpid\""));
        assert!(
            body.contains("kill -0 \"$qpid\""),
            "bounded TERM grace gone"
        );
        assert!(
            body.contains("kill -9 \"$qpid\"") || body.contains("-KILL"),
            "kill_qemu lost SIGKILL escalation — n-TG-1 regression"
        );
    }

    /// n-TG-2 + n-TG-4: the gate diverged from the lane runner's IOMMU
    /// device model on QEMU ≥7 (`dma-translation` unprobed) and the
    /// sidecar's `BASE:` recorded the checked-out commit, not the
    /// tested tree. CLOSED by corr/tcg-gate-r1: `intel-iommu,help`
    /// probe identical to run-userland-tcg.sh; sidecar gains TREE
    /// dirty|clean (git porcelain) + FLAGS.
    /* Re-aim (tcg-gate-r1): defect pin re-derived at merged truth. */
    #[test]
    fn defect_iommu_unprobed_and_sidecar_provenance() {
        let runner = read_anchor(RUNNER);
        let script = read_anchor(SCRIPT);
        assert!(runner.contains("dma-translation"));
        assert!(script.contains("-device intel-iommu,help"));
        assert!(script.contains("dma-translation=on"));
        assert!(
            script.contains("-device \"intel-iommu,$iommu_props\""),
            "iommu device line not prop-driven — re-derive n-TG-2"
        );
        assert!(script.contains("BASE: $(git rev-parse HEAD"));
        assert!(script.contains("porcelain"), "dirty-tree provenance gone");
        assert!(script.contains("TREE: dirty"));
        assert!(script.contains("FLAGS:"));
    }

    /// Sound: the `ps` marker is ACK-gated (pm_ps prints
    /// `processes (pm door LIST):` only after SPAWN_OP_ACK), the claim
    /// marker rides the ungateable emergency-write path, and a
    /// never-firing claim fails closed against the FULL unclaimed set
    /// — mode detection cannot pass vacuously.
    #[test]
    fn sound_probe_ack_and_fail_closed_mode_detect() {
        let shell = read_anchor(SHELL);
        let ps = shell.find("fn pm_ps").expect("pm_ps gone");
        let w = &shell[ps..ps + 4000];
        let ack = w
            .find("if class != sc::SPAWN_OP_ACK")
            .expect("ps ACK gate gone");
        let marker = w
            .find("con_line(con, \"processes (pm door LIST):\")")
            .expect("ps marker print gone");
        assert!(ack < marker, "ps marker precedes its ACK gate");
        assert!(shell.contains("domains by registry probe (no thread door"));

        let serial = read_anchor(SERIAL);
        assert!(serial.contains("emergency_write_str(\"\\n[uart] claimed by \")"));

        let script = read_anchor(SCRIPT);
        assert!(script.contains("claim_mode=\"pending\""));
        assert!(script.contains("wire_has \"[uart] claimed by\""));
        // pending -> the unclaimed eval set incl. the prompt: a silent
        // claim arm can never shrink required evidence.
        assert!(script.contains("scan_log presence \"veridian> \""));
    }

    /// Sound: the gate stays OPTIONAL and keeps the documented
    /// exit-code split + TCG/manifest mechanics.
    #[test]
    fn sound_gate_unwired_and_exit_split() {
        let abi = read_anchor(ABI_GATE);
        assert!(
            !abi.contains("check-boot-smoke"),
            "tcg gate wired into check-abi-freeze — orchestrator decision violated"
        );
        let script = read_anchor(SCRIPT);
        for needle in [
            "-accel tcg",
            "-serial chardev:com1",
            "EXIT_PASS=0",
            "EXIT_BOOT_FAIL=2",
            "EXIT_HARNESS_FAIL=3",
            "manifest.py members",
            "build_d1_disk.py",
            "probes-unanswered",
            "probe_window_s=",
        ] {
            assert!(script.contains(needle), "script missing {needle:?}");
        }
        assert!(repo_root().join(SCRIPT).exists());
        let doc = read_anchor(DOC);
        for needle in ["OPTIONAL", "UART-claim", "TCG"] {
            assert!(doc.contains(needle), "TCG-GATE.md missing {needle}");
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_rev_tcg_gate;"), "MODS missing");
        assert!(successor_admits("| tcg-gate-rev-1 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_tcg_gate;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_tcg_gate must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| tcg-gate-rev-1 |"), "ledger row missing");
        let doc = read_anchor(REV_DOC);
        for needle in [
            "REV-TCG-GATE",
            "REVISE",
            "M-TG-1",
            "vfs: not registered",
            "rx_silent",
        ] {
            assert!(doc.contains(needle), "REV-TCG-GATE.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
