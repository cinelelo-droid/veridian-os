//! Lane `corr/tcg-gate-r1` (r_tcg_gate_r1): corrective for
//! `docs/audits/REV-TCG-GATE.md` (rev/tcg-gate-1, REVISE 0c/1M/3m/7n)
//! against the merged gate `tools/check-boot-smoke.sh`
//! (`docs/tracku/TCG-GATE.md`, pins `r_tcg_gate.rs`).
//!
//! Every fix pin asserts the NEW shape — each fails on the pre-fix
//! script exactly where the review's defect pins claimed (the bare
//! `vfs:` substring marker, the one-shot probe latch, the unconditional
//! `rx_silent=1`, the unscoped exception escape, the TERM-only
//! kill_qemu, the unprobed dma-translation, the provenance-free
//! sidecar). The rev lane's defect pins were re-derived in place at
//! merged truth (Re-aim tcg-gate-r1).
//!
//! Second-run shape (rev lane's live run: RX answered but pm/vfs/blk
//! absent at probe time): investigated live under this lane — TWO gate
//! artifacts, not a product bug and not mere TCG readiness skew.
//!   a) `-vga none` deleted the VGA PCI function, shifting every
//!      auto-assigned slot down one: virtio-blk landed at 00:02.0, so
//!      the DRIVER_DOMAINS inventory claim for BDF record 0x1800
//!      (00:03.0) could never resolve — `[loader] request does not
//!      resolve against inventory; spawn denied` for virtio_blk_driver
//!      cascades to blk absent -> vfs never mounts/registers -> pm
//!      never spawns. run-userland-tcg.sh keeps the VGA function
//!      (`-display none` only); the gate now matches that layout.
//!   b) spawn markers are composed from three print() calls and a
//!      racing domain's write can land between them — observed:
//!      `'vfs_server.elf[VBLK] boot arg0=...`. The `[loader] Spawning
//!      driver domain` entries are `|`-fragment encoded (one print()
//!      call per fragment, atomic on the wire) so an interleave cannot
//!      void the marker or starve probe injection.
//! Residual observed live: with (a)+(b) fixed, blk/vfs/console/shell/
//! tmpfs register and `ls` answers the real listing, but pm stayed
//! absent for a full 900s extended window — either deep TCG slowness
//! in the delegation-pack build / pm boot or a post-claim wedge whose
//! prints sit in the held ring; the wire cannot separate them
//! (documented + flagged for a follow-up lane, TCG-GATE.md). The gate
//! verdict stays `probe_answers_unmatched` BOOT-FAIL — correct either
//! way.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const DOC: &str = "docs/tracku/TCG-GATE.md";
    const REV_DOC: &str = "docs/audits/REV-TCG-GATE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcg-gate-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ABI_GATE: &str = "tools/check-abi-freeze.sh";
    const SHELL: &str = "shell/src/main.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const KERN_MAIN: &str = "kernel/src/main.rs";

    /// M-TG-1 closed: the ls probe marker is the namespace HEADER line —
    /// `PROBE_LS_MARKERS=("vfs:" "tmpfs:")` matched anchored
    /// (`^vfs:`/`^tmpfs:` + trailing whitespace only) via
    /// `probe_ls_answered`. The refusal line `vfs: not registered`
    /// carries the bare `vfs:` substring but can never satisfy the
    /// anchored shape; verified against cmd_ls's real emission: the
    /// tag+":\r\n" header prints ONLY on the fs_open success arm.
    #[test]
    fn fix_ls_probe_marker_is_success_only_line() {
        let script = read_anchor(SCRIPT);
        assert!(
            !script.contains("PROBE_LS_MARKER=\"vfs:\""),
            "bare-substring ls marker back — M-TG-1 regression"
        );
        assert!(
            script.contains("PROBE_LS_MARKERS=(\"vfs:\" \"tmpfs:\")"),
            "ls probe markers no longer the namespace header set"
        );
        assert!(script.contains("probe_ls_answered()"));
        assert!(
            script.contains("^${m}[[:space:]]*$"),
            "anchored header-line match gone — a refusal would satisfy"
        );
        // The eval leg asserts the probe helper, not the substring.
        let eval = script
            .find("if [[ \"$claim_mode\" == \"claimed\" ]]; then\n    scan_log presence \"${UART_MARKERS[@]}\"")
            .expect("claimed-mode eval branch gone");
        let tail = &script[eval..];
        let else_idx = tail.find("\nelse").expect("claimed eval else gone");
        let claimed_branch = &tail[..else_idx];
        assert!(claimed_branch.contains("probe_ls_answered"));
        assert!(claimed_branch.contains("$PROBE_PS_MARKER"));
        assert!(!claimed_branch.contains("wire_has \"$PROBE_LS"));
        // Ground truth in shell: header print sits on the success arm,
        // the refusal composes ": not registered" onto the tag's line.
        let shell = read_anchor(SHELL);
        let ls = shell
            .find("for (svc, tag) in [(\"vfs\", \"vfs\"), (\"tmpfs\", \"tmpfs\")]")
            .expect("cmd_ls namespace loop gone");
        let window = &shell[ls..ls + 2000];
        assert!(window.contains("con_write(con, tag.as_bytes());"));
        assert!(window.contains("con_write(con, b\":\\r\\n\");"));
        assert!(window.contains("refuse_line(con, \": not registered\")"));
        // The refusal line satisfies the substring but never the
        // anchored header shape (sole-line semantics).
        let refusal = format!("vfs{}", ": not registered");
        assert!(refusal.contains("vfs:"));
        assert_ne!(refusal.trim_end(), "vfs:");
    }

    /// m-TG-1 closed: probes re-inject on a bounded cadence —
    /// `TCG_SMOKE_PROBE_RETRY` (30s) inside `TCG_SMOKE_PROBE_TIMEOUT`
    /// (300s), gated by `probe_next`/`probe_deadline`, re-asking only
    /// the still-unanswered probe. The first-injection latch still arms
    /// exactly once; retries count into the sidecar.
    #[test]
    fn fix_probes_reinject_bounded() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("probes_sent=0"));
        assert!(script.contains("probe_retry_s=\"${TCG_SMOKE_PROBE_RETRY:-30}\""));
        assert!(script.contains("probe_next=$(( now_s + probe_retry_s ))"));
        assert!(
            script.contains("\"$now_s\" -ge \"$probe_next\" && \"$now_s\" -lt \"$probe_deadline\""),
            "retry not bounded by the probe deadline — re-derive m-TG-1"
        );
        assert!(script.contains("probe_retries=$(( probe_retries + 1 ))"));
        assert!(script.contains("probe_retry=$probe_retries"));
        // Re-injection targets only the unanswered probe.
        assert!(script.contains("if ! probe_ls_answered; then"));
        assert!(script.contains("if ! wire_has \"$PROBE_PS_MARKER\"; then"));
        // The first-injection latch still arms exactly once.
        assert_eq!(
            script.matches("probes_sent=1").count(),
            1,
            "probes_sent latch count drifted — re-derive m-TG-1"
        );
    }

    /// m-TG-2 closed: `rx_silent=1` fires only inside the zero-growth
    /// arm — the wire must have added ZERO bytes since first injection
    /// (`probe_rx_bytes` snapshot vs `log_now`). An answered-but-
    /// unmatched run records `probe_answers_unmatched=1` and names
    /// service readiness instead of the IRQ4→rx-drain path.
    #[test]
    fn fix_rx_silent_byte_delta_gated() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("verdict=\"probes-unanswered\""));
        // The silence reference is captured at first injection.
        assert!(script.contains("probe_rx_bytes=\"$(wc -c < \"$log_path\""));
        assert!(script.contains("rx_bytes=$probe_rx_bytes"));
        // rx_silent sits inside the byte-delta conditional, BEFORE the
        // unmatched else-arm — it is no longer unconditional.
        let gate = script
            .find("\"$log_now\" -le \"$probe_rx_bytes\"")
            .expect("rx_silent byte-delta gate gone");
        let after = &script[gate..];
        let rx = after
            .find("echo \"rx_silent=1\" >> \"$cmd_side\"")
            .expect("rx_silent sidecar write gone");
        let unmatched = after
            .find("probe_answers_unmatched=1")
            .expect("probe_answers_unmatched class gone");
        assert!(rx < unmatched, "rx_silent must precede the unmatched arm");
        // Deadline arming unchanged.
        assert!(script
            .contains("if [[ \"$probe_deadline\" -gt 0 && $(date +%s) -ge $probe_deadline ]]"));
    }

    /// m-TG-3 closed: the kernel-exception fatal class is covered by a
    /// SCOPED rule — `exception_hit` flags any `[EXCEPTION]` line that
    /// is not `#BP`, or a SECOND `#BP` (the int3 self-test fires exactly
    /// once) — plus the lowercase discriminator `This is fatal` joined
    /// FORBIDDEN_PATTERNS. The bare `"EXCEPTION"` token is still absent
    /// from the pattern list: a wholesale add would false-positive
    /// every healthy boot.
    #[test]
    fn fix_exception_scan_scoped_not_wholesale() {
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
        assert!(script.contains("exception_hit()"));
        assert!(
            script.contains("grep -avF \"[EXCEPTION] #BP\""),
            "non-#BP exception scoping gone"
        );
        assert!(
            script.contains("\"${bp_count:-0}\" -gt 1"),
            "second-#BP allowance bound gone"
        );
        // Source truth: halting handlers + the fatal prose + the benign
        // self-test that forbids the naive wholesale fix all still live.
        assert!(intr.contains("[EXCEPTION] #DE Division Error"));
        assert!(intr.contains("This is fatal — halting."));
        assert!(intr.contains("halt_loop();"));
        assert!(main.contains("[KERN] Testing breakpoint exception"));
        assert!(
            !script.contains("\"EXCEPTION\""),
            "EXCEPTION joined FORBIDDEN_PATTERNS wholesale — self-test false-positive"
        );
    }

    /// Live-run artifact (a): `-vga none` removed the VGA PCI
    /// function and shifted auto-assigned slots down one — virtio-blk
    /// landed at 00:02.0 while DRIVER_DOMAINS claims inventory record
    /// 0x1800 (00:03.0), so the blk spawn was DENIED and blk/vfs/pm
    /// never registered. The pin: headless mode adds `-display none`
    /// only (the reference runner's layout) — `-vga none` must never
    /// come back.
    #[test]
    fn fix_qemu_device_layout_matches_spec_bdfs() {
        let script = read_anchor(SCRIPT);
        let runner = read_anchor(RUNNER);
        assert!(
            !script.contains("-vga none"),
            "-vga none returns — virtio-blk leaves 00:03.0 and the 0x1800 inventory claim denies"
        );
        assert!(script.contains("qemu_args+=(-display none)"));
        // Parity with the reference runner: it also keeps the VGA
        // function (no -vga none) so q35 auto-assign yields
        // VGA@00:01.0 / e1000@00:02.0 / virtio-blk@00:03.0.
        assert!(
            !runner.contains("-vga none"),
            "run-userland-tcg.sh gained -vga none — device layouts diverge"
        );
        // The product-side spec the layout must satisfy.
        let loader = read_anchor("init/src/loader.rs");
        assert!(loader.contains("record_id: 0x1800"));
        assert!(loader.contains("elf_name: \"virtio_blk_driver.elf\""));
    }

    /// Live-run artifact (b): multi-print markers are fragment-encoded.
    /// `spawn_driver_domain` emits its line via three print() calls
    /// (`[loader] Spawning driver domain '` + elf + `'...`) and a
    /// racing domain's write can land between calls — each `|`-joined
    /// fragment is one atomic call, matched at non-decreasing line
    /// numbers by marker_span / wire_has_marker.
    #[test]
    fn fix_multi_print_markers_fragment_encoded() {
        let script = read_anchor(SCRIPT);
        for name in [
            "virtio_blk_driver.elf",
            "vfs_server.elf",
            "console.elf",
            "tmpfs.elf",
            "shell.elf",
            "bootcheck.elf",
            "pm.elf",
        ] {
            assert!(
                script.contains(&format!("[loader] Spawning driver domain '|{name}|'...")),
                "spawn marker for {name} is not fragment-encoded — an interleave voids it"
            );
        }
        assert!(script.contains("marker_span()"));
        assert!(script.contains("wire_has_marker()"));
        assert!(script.contains("local IFS='|'"));
        // The composite (unsplittable) form must be gone — it cannot
        // survive a mid-print interleave.
        for name in ["vfs_server.elf'\"", "virtio_blk_driver.elf'\""] {
            assert!(
                !script.contains(&format!("domain '{name}")),
                "composite spawn marker for {name} back"
            );
        }
        // The single-print markers stay unencoded (one call = atomic).
        assert!(script.contains("\"[init] Initramfs loaded successfully at ring 3!\""));
        assert!(script.contains("\"[SPAWN] pm delegated (pack + registry endpoint)\""));
    }

    /// n-TG-1 closed: `kill_qemu` escalates — bounded SIGTERM grace,
    /// then `kill -9`, so a TERM-ignoring QEMU cannot wedge `wait`
    /// outside the `--timeout` bound.
    #[test]
    fn fix_kill_qemu_escalates_sigkill() {
        let script = read_anchor(SCRIPT);
        let start = script.find("kill_qemu() {").expect("kill_qemu gone");
        let body_end = start + script[start..].find("\n}").expect("kill_qemu body gone");
        let body = &script[start..body_end];
        assert!(body.contains("kill \"$qpid\""));
        assert!(body.contains("wait \"$qpid\""));
        assert!(
            body.contains("kill -9 \"$qpid\"") || body.contains("-KILL"),
            "kill_qemu lost SIGKILL escalation — n-TG-1 regression"
        );
        // The TERM grace is bounded (fixed-iteration poll), not an
        // unbounded wait.
        assert!(body.contains("kill -0 \"$qpid\""));
    }

    /// n-TG-2 + n-TG-3 + n-TG-4 + n-TG-6 closed: the gate probes
    /// `dma-translation` exactly like the lane runner (QEMU ≥7.x
    /// device-model parity), init's features default to its manifest
    /// row, the sidecar records TREE dirty|clean + FLAGS provenance,
    /// and non-numeric tunables die as HARNESS-FAIL (3).
    #[test]
    fn fix_iommu_probe_features_provenance_exit_class() {
        let runner = read_anchor(RUNNER);
        let script = read_anchor(SCRIPT);
        // n-TG-2: parity with run-userland-tcg.sh's device probe.
        assert!(runner.contains("dma-translation"));
        assert!(script.contains("-device intel-iommu,help"));
        assert!(script.contains("dma-translation=on"));
        assert!(script.contains("-device \"intel-iommu,$iommu_props\""));
        // n-TG-3: init_features defaults to the manifest row's declared
        // features; the env override remains.
        assert!(script.contains("TCG_SMOKE_INIT_FEATURES"));
        // Re-aim (w25-smoke-manifest): the selected, checked snapshot
        // replaces the startup awk subprocess; the Cargo argument tests
        // verify feature precedence on the actual gate.
        assert!(script.contains("source \"$project_root/tools/manifest-roster.sh\""));
        assert!(script.contains(
            "manifest_roster_read \"$project_root\" \"$invocation_dir\" \"$manifest_path\""
        ));
        assert!(script.contains("\"$m_name\" == \"init\""));
        assert!(script.contains("init_features=\"$m_feats\""));
        let reader = read_anchor("tools/manifest-roster.sh");
        assert!(reader.contains(
            "python3 \"$manifest_tool\" members --manifest \"$selected_path\""
        ));
        // n-TG-4: provenance beyond the checked-out commit.
        assert!(script.contains("BASE: $(git rev-parse HEAD"));
        assert!(script.contains("porcelain"));
        assert!(script.contains("TREE: dirty"));
        assert!(script.contains("FLAGS:"));
        // n-TG-6: numeric tunables validate as HARNESS-FAIL.
        assert!(script.contains("=~ ^[0-9]+$"));
        assert!(script.contains("die_harness \"non-numeric"));
    }

    /// Sound pins carried forward: the gate stays OPTIONAL (unwired
    /// from check-abi-freeze), the claim detector still rides the
    /// emergency path, pending→unclaimed still fails closed, and the
    /// exit-code split is intact.
    #[test]
    fn sound_gate_invariants_held() {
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
            "claim_mode=\"pending\"",
            "wire_has \"[uart] claimed by\"",
            "scan_log presence \"veridian> \"",
            "probes-unanswered",
            "probe_window_s=",
        ] {
            assert!(script.contains(needle), "script missing {needle:?}");
        }
        assert!(repo_root().join(SCRIPT).exists());
        // The doc carries the second-run-shape disposition: RX answered
        // but pm/vfs/blk absent — root-caused to the -vga none PCI slot
        // shift (blk spawn denied) plus the marker-interleave artifact,
        // both gate-side; a never-registering service still fails.
        let doc = read_anchor(DOC);
        for needle in [
            "OPTIONAL",
            "probe_answers_unmatched",
            "TCG_SMOKE_PROBE_RETRY",
            "This is fatal",
            "dma-translation",
            "-vga none",
            "0x1800",
            "interleav",
        ] {
            assert!(doc.contains(needle), "TCG-GATE.md missing {needle:?}");
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_tcg_gate_r1;"), "MODS missing");
        assert!(successor_admits("| tcg-gate-r1 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_tcg_gate_r1;" || crate::successor_admits(last_mod.trim()),
            "r_tcg_gate_r1 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| tcg-gate-r1 |"), "ledger row missing");
        let doc = read_anchor(REV_DOC);
        for needle in ["REV-TCG-GATE", "M-TG-1", "vfs: not registered", "rx_silent"] {
            assert!(doc.contains(needle), "REV-TCG-GATE.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
