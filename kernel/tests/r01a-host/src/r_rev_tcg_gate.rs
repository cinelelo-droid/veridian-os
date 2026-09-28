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

    /// M-TG-1: `PROBE_LS_MARKER="vfs:"` is satisfied by the refusal
    /// path — `cmd_ls` writes the namespace tag BEFORE the `fs_open`
    /// outcome is known, so `vfs: not registered` carries the marker
    /// verbatim. The gate can PASS with vfs/tmpfs unregistered.
    /// Defect pin: binds the current broken emission shape.
    #[test]
    fn defect_ls_probe_marker_fires_on_refusal() {
        let script = read_anchor(SCRIPT);
        assert!(
            script.contains("PROBE_LS_MARKER=\"vfs:\""),
            "ls probe marker changed — re-derive M-TG-1"
        );
        let shell = read_anchor(SHELL);
        let ls = shell
            .find("for (svc, tag) in [(\"vfs\", \"vfs\"), (\"tmpfs\", \"tmpfs\")]")
            .expect("cmd_ls namespace loop gone");
        let window = &shell[ls..ls + 2000];
        // The tag hits the console unconditionally; only the SUFFIX
        // differs between a live provider and a refusal — and both
        // suffixes contain "vfs:" once composed onto one line.
        assert!(
            window.contains("con_write(con, tag.as_bytes());"),
            "cmd_ls no longer emits the bare tag — re-derive M-TG-1"
        );
        assert!(
            window.contains("refuse_line(con, \": not registered\")"),
            "cmd_ls refusal arm changed — re-derive M-TG-1"
        );
        // The composed refusal line satisfies the marker.
        let composed = format!("vfs{}", ": not registered");
        assert!(composed.contains("vfs:"));
    }

    /// m-TG-1: probes are one-shot — `probes_sent` latches 0→1 behind
    /// the `-eq 0` guard and nothing re-injects inside the probe
    /// window, so a TCG-slow (not wedged) service reads as
    /// `probes-unanswered`. Defect pin on the one-shot shape.
    #[test]
    fn defect_probes_are_one_shot() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("probes_sent=0"));
        assert!(
            script.contains("if [[ \"$all_seen\" -eq 1 && \"$probes_sent\" -eq 0 ]]"),
            "probe injection guard changed — re-derive m-TG-1"
        );
        assert_eq!(
            script.matches("probes_sent=1").count(),
            1,
            "probes_sent latched more than once — re-arm landed? re-derive m-TG-1"
        );
    }

    /// m-TG-2: `probes-unanswered` unconditionally records
    /// `rx_silent=1` + "suspect the IRQ4 -> rx-thread drain path" —
    /// but the verdict keys on expected-marker absence alone; an
    /// answered-but-marker-missing run (service absent, fallback
    /// taken, marker renamed) is mislabeled as a silent RX path.
    /// Observed live: this lane's run echoed ls/ps answers AND still
    /// wrote rx_silent=1. Defect pin on the unconditional write.
    #[test]
    fn defect_rx_silent_mislabels_answered_probes() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("verdict=\"probes-unanswered\""));
        assert!(
            script.contains("echo \"rx_silent=1\" >> \"$cmd_side\""),
            "rx_silent sidecar write moved — re-derive m-TG-2"
        );
        assert!(script.contains("guest UART RX path silent"));
        // The verdict is armed by deadline+marker-absence only — no
        // post-injection traffic check stands between it and the
        // rx_silent diagnosis.
        assert!(
            script.contains("if [[ \"$probe_deadline\" -gt 0 && $(date +%s) -ge $probe_deadline ]]"),
            "probe deadline check changed — re-derive m-TG-2"
        );
    }

    /// m-TG-3: the forbidden set cannot express the kernel-exception
    /// fatal class. Halting handlers print `[EXCEPTION] #XX` (14
    /// sites) — but `[EXCEPTION]` also rides the unconditional int3
    /// self-test on every healthy boot (main.rs `Testing breakpoint
    /// exception`), so it cannot be added without false-positiving
    /// every pass — and the only fatal discriminator, `This is fatal
    /// — halting.`, is lowercase prose outside the uppercase set.
    /// Defect pin: both escape shapes must stay visible in the tree.
    #[test]
    fn defect_fatal_exception_vocabulary_escapes_scan() {
        let script = read_anchor(SCRIPT);
        let intr = read_anchor(INTERRUPTS);
        let main = read_anchor(KERN_MAIN);
        for pat in ["FATAL", "PANIC", "panic", "FAIL", "unhandled"] {
            assert!(
                script.contains(&format!("\"{pat}\"")),
                "FORBIDDEN_PATTERNS lost {pat}"
            );
            // Neither exception-line shape matches any forbidden
            // pattern — the escape.
            assert!(!"[EXCEPTION] #DE Division Error".contains(pat));
            assert!(!"This is fatal — halting.".contains(pat));
        }
        // The escape exists in source: halting handlers + the fatal
        // discriminator + the benign self-test that blocks the naive
        // fix all still live here.
        assert!(intr.contains("[EXCEPTION] #DE Division Error"));
        assert!(intr.contains("This is fatal — halting."));
        assert!(intr.contains("halt_loop();"));
        assert!(main.contains("[KERN] Testing breakpoint exception"));
        assert!(
            !script.contains("\"EXCEPTION\""),
            "EXCEPTION joined FORBIDDEN_PATTERNS — re-derive m-TG-3 (self-test false-positive risk)"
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

    /// n-TG-1: `kill_qemu` is SIGTERM-only — no `-9`/`-KILL`
    /// escalation; a TERM-ignoring QEMU wedges `wait` forever,
    /// outside the `--timeout` bound. Defect pin.
    #[test]
    fn defect_kill_qemu_lacks_escalation() {
        let script = read_anchor(SCRIPT);
        let start = script.find("kill_qemu() {").expect("kill_qemu gone");
        let body_end = start + script[start..].find("\n}").expect("kill_qemu body gone");
        let body = &script[start..body_end];
        assert!(body.contains("kill \"$qpid\""));
        assert!(body.contains("wait \"$qpid\""));
        assert!(
            !body.contains("-9") && !body.contains("-KILL"),
            "kill_qemu gained escalation — re-derive n-TG-1"
        );
    }

    /// n-TG-2 + n-TG-4: the gate diverges from the lane runner's IOMMU
    /// device model on QEMU ≥7 (`dma-translation` unprobed) and the
    /// sidecar's `BASE:` records the checked-out commit, not the
    /// tested tree (no dirty-tree bit, no flag record). Defect pins.
    #[test]
    fn defect_iommu_unprobed_and_sidecar_provenance() {
        let runner = read_anchor(RUNNER);
        let script = read_anchor(SCRIPT);
        assert!(runner.contains("dma-translation"));
        assert!(script.contains("-device intel-iommu,intremap=on,caching-mode=on"));
        assert!(
            !script.contains("dma-translation"),
            "gate started probing dma-translation — re-derive n-TG-2"
        );
        assert!(script.contains("BASE: $(git rev-parse HEAD"));
        assert!(
            !script.contains("porcelain"),
            "dirty-tree provenance landed — re-derive n-TG-4"
        );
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
