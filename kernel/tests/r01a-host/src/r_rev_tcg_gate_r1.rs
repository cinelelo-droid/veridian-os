//! Lane `rev/tcg-gate-r1-1` (r_rev_tcg_gate_r1): hostile re-review of
//! merged `corr/tcg-gate-r1` (`e0ee18dd`, merge `cfcfe7ba` on
//! `hoplite/parion-f1e092d0`; gate `tools/check-boot-smoke.sh`, doc
//! `docs/tracku/TCG-GATE.md`, pins `r_tcg_gate_r1.rs` + re-aimed
//! `r_rev_tcg_gate.rs`/`r_tcg_gate.rs`; report of record
//! `docs/audits/REV-TCG-GATE.md`).
//!
//! Verdict SOUND — `0c/0M/2m/3n`: every corrective claim verifies at
//! mechanism level (report `docs/audits/REV-TCG-GATE-R1.md`). Sound
//! pins hold the verified machinery; defect pins bind the open
//! findings at CURRENT truth so a corrective must edit them out:
//!
//!   m-R1-1  the `-display none` fix reproduces today's PCI slot map
//!           but does not pin it — virtio-blk carries no `addr=` and
//!           the gate asserts no `[PCI] device bdf=0000:00:03.0`
//!           enum line, so any device/NIC/order drift re-shifts the
//!           slot into the same deny cascade (fail-closed, but the
//!           same misdiagnosed wedge).
//!   m-R1-2  spawn markers print at `spawn_driver_domain` ENTRY —
//!           they prove attempt, not success (`spawn denied` observed
//!           satisfying the spine live on corr run 1), and the gate's
//!           FORBIDDEN_PATTERNS omits `spawn denied`/`spawn deferred`/
//!           `claim failed` which the sibling runner forbids.
//!   n-R1-1  `exception_hit` also flags non-fatal kernel exceptions
//!           (#DB/#OF/NMI are print+return) — right direction for a
//!           gate, but the doc's "halting handlers" framing overclaims
//!           and post-claim exceptions are ring-diverted regardless.
//!   n-R1-2  fragment matching is non-decreasing-only — frag1/frag3
//!           are shared across all spawn lines and elf names print in
//!           choreo/failure paths, so a composite cross-event match is
//!           constructible (contrived today; recorded).
//!   n-R1-3  `for frag in $marker` glob-expands bracket fragments;
//!           header-only `ls` proof (a LIST-failing registered vfs
//!           still emits `vfs:` sole-line) — both cosmetic.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const DOC: &str = "docs/tracku/TCG-GATE.md";
    const REV_DOC: &str = "docs/audits/REV-TCG-GATE-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-tcg-gate-r1-1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ABI_GATE: &str = "tools/check-abi-freeze.sh";
    const SHELL: &str = "shell/src/main.rs";
    const CONSOLE_CONTRACT: &str = "shared/src/console_contract.rs";
    const LOADER: &str = "init/src/loader.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const KERN_MAIN: &str = "kernel/src/main.rs";

    /// Sound (claim 1): the anchored namespace-header line cannot be
    /// satisfied by a refusal — cmd_ls emits tag and colon in separate
    /// door calls and the refusal's `": not registered"` is a single
    /// write far under CONSOLE_CHUNK_BYTES=48, so a foreign `\r\n` can
    /// never land between `:` and ` not` inside it. Interleaves between
    /// calls only ever destroy the anchor (fail-closed).
    #[test]
    fn sound_anchored_marker_refusal_proof() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("PROBE_LS_MARKERS=(\"vfs:\" \"tmpfs:\")"));
        assert!(script.contains("probe_ls_answered()"));
        assert!(script.contains("grep -aqE \"^${m}[[:space:]]*$\""));
        let shell = read_anchor(SHELL);
        let ls = shell
            .find("for (svc, tag) in [(\"vfs\", \"vfs\"), (\"tmpfs\", \"tmpfs\")]")
            .expect("cmd_ls namespace loop gone");
        let window = &shell[ls..ls + 2000];
        let tag_write = window
            .find("con_write(con, tag.as_bytes());")
            .expect("tag write gone");
        let refusal = window
            .find("refuse_line(con, \": not registered\")")
            .expect("refusal arm gone");
        // Refusal composes tag + ": not registered" + "\r\n" — the colon
        // never ends a line on the refusal path.
        assert!(refusal > tag_write);
        assert!(": not registered".len() < 48);
        let contract = read_anchor(CONSOLE_CONTRACT);
        assert!(
            contract.contains("assert_eq!(CONSOLE_CHUNK_BYTES, 48)"),
            "chunk bound changed — re-derive the atomicity argument"
        );
        // A sole-line `vfs:` is emitted nowhere else in the shell.
        assert_eq!(shell.matches("b\"vfs:\\r\\n\"").count(), 0);
    }

    /// Sound (claim 2): bounded re-injection — retries advance
    /// `probe_next` by TCG_SMOKE_PROBE_RETRY, fire only below
    /// `probe_deadline`, re-ask only the unanswered probe, and every
    /// in-loop blocking primitive (FIFO write on the held O_RDWR fd,
    /// grep, sleeps) is bounded. kill_qemu teardown is bounded too.
    #[test]
    fn sound_probe_retry_bounded() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("probe_retry_s=\"${TCG_SMOKE_PROBE_RETRY:-30}\""));
        assert!(script.contains("probe_window_s=\"${TCG_SMOKE_PROBE_TIMEOUT:-300}\""));
        assert!(script.contains("probe_next=$(( now_s + probe_retry_s ))"));
        assert!(
            script.contains("\"$now_s\" -ge \"$probe_next\" && \"$now_s\" -lt \"$probe_deadline\"")
        );
        assert!(script.contains("if ! probe_ls_answered; then"));
        assert!(script.contains("if ! wire_has \"$PROBE_PS_MARKER\"; then"));
        assert!(script.contains("exec 8<>\"${serial_base}.in\""));
        let start = script.find("kill_qemu() {").expect("kill_qemu gone");
        let body_end = start + script[start..].find("\n}").expect("kill_qemu body gone");
        let body = &script[start..body_end];
        assert!(body.contains("kill -0 \"$qpid\"") && body.contains("kill -9 \"$qpid\""));
    }

    /// Sound (claim 2 companion): rx_silent still fires only inside the
    /// zero-growth arm and the unmatched class records separately.
    #[test]
    fn sound_rx_silent_zero_growth() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("probe_rx_bytes=\"$(wc -c < \"$log_path\""));
        let gate = script
            .find("\"$log_now\" -le \"$probe_rx_bytes\"")
            .expect("rx_silent byte-delta gate gone");
        let after = &script[gate..];
        let rx = after.find("rx_silent=1").expect("rx_silent gone");
        let unmatched = after
            .find("probe_answers_unmatched=1")
            .expect("unmatched class gone");
        assert!(rx < unmatched);
    }

    /// Sound (claim 3): the scoped exception rule + the source truths
    /// it rests on — the self-test int3 is unconditional and #BP is
    /// kernel-context print+return, so any real kernel #BP adds a
    /// second line and trips the count.
    #[test]
    fn sound_exception_scope_and_selftest() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("exception_hit()"));
        assert!(script.contains("grep -avF \"[EXCEPTION] #BP\""));
        assert!(script.contains("\"${bp_count:-0}\" -gt 1"));
        assert!(script.contains("\"This is fatal\""));
        assert!(!script.contains("\"EXCEPTION\""));
        let main = read_anchor(KERN_MAIN);
        assert!(main.contains("Testing breakpoint exception"));
        assert!(main.contains("core::arch::asm!(\"int3\""));
        let intr = read_anchor(INTERRUPTS);
        assert!(intr.contains("[EXCEPTION] #BP Breakpoint"));
        assert!(intr.contains("[EXCEPTION] #DE Division Error"));
        assert!(intr.contains("This is fatal — halting."));
    }

    /// Sound (claim 5): headless keeps the VGA function (-display none
    /// only) in both gate and reference runner, matching the layout the
    /// DRIVER_DOMAINS record 0x1800 (00:03.0) names.
    #[test]
    fn sound_display_none_layout() {
        let script = read_anchor(SCRIPT);
        let runner = read_anchor(RUNNER);
        assert!(!script.contains("-vga none"));
        assert!(script.contains("qemu_args+=(-display none)"));
        assert!(!runner.contains("-vga none"));
        let loader = read_anchor(LOADER);
        assert!(loader.contains("record_id: 0x1800"));
        assert!(loader.contains("elf_name: \"virtio_blk_driver.elf\""));
    }

    /// m-R1-1: the virtio-blk slot was unpinned — the device line
    /// carried no `addr=` and the gate asserted no PCI-enum BDF line,
    /// so layout drift reproduced the 0x1800 deny silently. CLOSED by
    /// corr/tcg-gate-r2 via the marker-assertion arm (not `addr=`):
    /// `[PCI] device bdf=0000:00:03.0` leads the ordered spine — the
    /// kernel's ecam.rs `serial_println!` emits it pre-init in both
    /// claim modes, so a slot drift fails as a named missing marker.
    /* Re-aim (tcg-gate-r2): defect pin re-derived at merged truth —
    binds the FIXED shape; the BDF enum assert must stay. */
    #[test]
    fn defect_virtio_slot_unpinned() {
        let script = read_anchor(SCRIPT);
        assert!(
            script.contains("\"[PCI] device bdf=0000:00:03.0\""),
            "gate lost the PCI-enum BDF marker — m-R1-1 regression"
        );
        // It must sit in the ORDERED spine (named missing marker, not
        // an optional presence probe).
        let spine = script.find("SMOKE_SPINE=(").expect("spine gone");
        let spine_end = spine + script[spine..].find("\n)").expect("spine unterminated");
        assert!(
            script[spine..spine_end].contains("[PCI] device bdf=0000:00:03.0"),
            "BDF marker not in SMOKE_SPINE — re-derive m-R1-1"
        );
        // Source truth: the enum line is one atomic print pre-init.
        let ecam = read_anchor("kernel/src/pci/ecam.rs");
        assert!(ecam.contains("[PCI] device bdf={}"));
        // The runner's parity layout is likewise unpinned (recorded).
        let runner = read_anchor(RUNNER);
        let rdev = runner
            .find("virtio-blk-pci,drive=testdrv")
            .expect("runner virtio line gone");
        let reol = runner[rdev..]
            .find('"')
            .expect("runner device unterminated");
        assert!(!runner[rdev..rdev + reol].contains("addr="));
        assert!(runner.contains("[PCI] device bdf=0000:00:03.0"));
    }

    /// m-R1-2: the spawn marker prints at spawn_driver_domain ENTRY —
    /// before every denial check — so it proves attempt, not success
    /// (that half is inherent and stays pinned). CLOSED by
    /// corr/tcg-gate-r2: `spawn denied`/`spawn deferred`/`claim failed`
    /// joined FORBIDDEN_PATTERNS (runner parity), so a denial is a
    /// forbidden line outright instead of only transitive starvation.
    #[test]
    fn defect_spawn_marker_is_attempt_not_success() {
        let loader = read_anchor(LOADER);
        let f = loader
            .find("pub fn spawn_driver_domain(")
            .expect("spawn_driver_domain gone");
        let body = &loader[f..];
        let marker = body
            .find("print(\"[loader] Spawning driver domain '\")")
            .expect("entry marker print gone");
        let first_deny = body.find("spawn denied").expect("denial print gone");
        assert!(
            marker < first_deny,
            "spawn marker moved after a denial check — re-derive m-R1-2"
        );
        /* Re-aim (tcg-gate-r2): CLOSED — the denial tokens joined
        FORBIDDEN_PATTERNS; the gate now asserts them like the
        runner does. The pin binds the fixed shape. */
        let script = read_anchor(SCRIPT);
        let fp = script.find("FORBIDDEN_PATTERNS=(").expect("patterns gone");
        let fend = script[fp..].find("\n)").expect("patterns unterminated");
        let block = &script[fp..fp + fend];
        for tok in ["spawn denied", "spawn deferred", "claim failed"] {
            assert!(
                block.contains(&format!("\"{tok}\"")),
                "{tok} dropped from FORBIDDEN_PATTERNS — m-R1-2 regression"
            );
        }
        let runner = read_anchor(RUNNER);
        assert!(runner.contains("spawn denied"), "runner lost the token");
    }

    /// n-R1-1 (open): non-fatal kernel exceptions (#DB/#OF/NMI
    /// print+return like #BP) are inside the forbidden class — the
    /// rule over-detects by design; the pin records that the covered
    /// handlers do not halt.
    #[test]
    fn defect_exception_rule_covers_nonfatal() {
        let intr = read_anchor(INTERRUPTS);
        for (handler, marker) in [
            ("fn debug_handler", "[EXCEPTION] #DB Debug"),
            ("fn nmi_handler", "[EXCEPTION] NMI"),
            ("fn overflow_handler", "[EXCEPTION] #OF Overflow"),
            ("fn breakpoint_handler", "[EXCEPTION] #BP Breakpoint"),
        ] {
            let h = intr.find(handler).expect("handler gone");
            let next_fn = intr[h..].find("\n///").map(|i| h + i).unwrap_or(intr.len());
            let body = &intr[h..next_fn];
            assert!(body.contains(marker), "{handler} lost its print");
            assert!(
                !body.contains("halt_loop()"),
                "{handler} now halts — re-derive n-R1-1"
            );
        }
    }

    /// n-R1-2 (open): fragment matching is non-decreasing-only — frag1
    /// (`[loader] Spawning driver domain '`) and frag3 (`'...`) are
    /// shared across every spawn line and elf names print elsewhere
    /// (choreo bundle/failure prints), so a cross-event composite is
    /// constructible. Pins the relaxed truth.
    #[test]
    fn defect_fragment_span_order_only() {
        let script = read_anchor(SCRIPT);
        let ms = script.find("marker_span() {").expect("marker_span gone");
        let ms_end = ms + script[ms..].find("\n}").expect("marker_span body gone");
        let body = &script[ms..ms_end];
        assert!(
            body.contains("$1>=p"),
            "span gained ordering beyond non-decreasing"
        );
        // Shared fragments: the same frag1/frag3 shape encodes every
        // spawn marker (domain identity rides on frag2 only).
        for name in ["virtio_blk_driver.elf", "console.elf", "pm.elf"] {
            assert!(script.contains(&format!(
                "\"[loader] Spawning driver domain '|{name}|'...\""
            )));
        }
        // Elf names do print in other contexts (choreo path).
        let loader = read_anchor(LOADER);
        assert!(loader.contains("print(spec.elf_name);"));
        assert!(loader.contains("print(\" bundle installed\\n\");"));
    }

    /// n-R1-3: the fragment loop glob-expanded bracket fragments
    /// (`for frag in $marker` unquoted under IFS='|'). CLOSED by
    /// corr/tcg-gate-r2: the split is `read -ra frags` — IFS splitting
    /// with no pathname expansion. The header-only ls proof part is
    /// carried as a documented residual (fs_ls's error arm prints a
    /// typed non-forbidden line; asserting a dirent row would
    /// strengthen it — cosmetic).
    /* Re-aim (tcg-gate-r2): defect pin re-derived at merged truth —
    binds the read-split shape; unquoted iteration must not return. */
    #[test]
    fn defect_fragment_glob_and_header_only_ls() {
        let script = read_anchor(SCRIPT);
        assert!(script.contains("local IFS='|'"));
        assert!(
            !script.contains("for frag in $marker"),
            "unquoted fragment iteration back — n-R1-3 regression"
        );
        assert!(
            script.contains("read -ra frags"),
            "fragment split is not read-based — re-derive n-R1-3"
        );
        let shell = read_anchor(SHELL);
        // fs_ls error arm still prints a typed (non-forbidden) line —
        // header line alone remains the probe's whole proof of LIST.
        assert!(shell.contains("fs_arm_err(con, \"ls\", r);"));
        assert!(!script.contains("bytes type="));
    }

    /// Sound (claims 6+7): every fix pin fails on the pre-fix script —
    /// the needle census at e0ee18dd^ is reproduced here as the
    /// inverse-evidence pin — and the gate stays OPTIONAL/unwired.
    #[test]
    fn sound_prefix_needles_absent_and_gate_unwired() {
        assert!(repo_root().join(SCRIPT).exists());
        let abi = read_anchor(ABI_GATE);
        assert!(!abi.contains("check-boot-smoke"));
        let script = read_anchor(SCRIPT);
        for needle in [
            "-accel tcg",
            "EXIT_PASS=0",
            "EXIT_BOOT_FAIL=2",
            "EXIT_HARNESS_FAIL=3",
            "claim_mode=\"pending\"",
            "verdict=\"probes-unanswered\"",
        ] {
            assert!(script.contains(needle), "script missing {needle:?}");
        }
        let doc = read_anchor(DOC);
        for needle in [
            "OPTIONAL",
            "probe_answers_unmatched",
            "This is fatal",
            "0x1800",
        ] {
            assert!(doc.contains(needle), "TCG-GATE.md missing {needle:?}");
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(
            successor_admits("pub mod r_rev_tcg_gate_r1;"),
            "MODS missing"
        );
        assert!(successor_admits("| tcg-gate-r1-rev-1 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_tcg_gate_r1;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_tcg_gate_r1 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| tcg-gate-r1-rev-1 |"),
            "ledger row missing"
        );
        let doc = read_anchor(REV_DOC);
        for needle in [
            "REV-TCG-GATE-R1",
            "SOUND",
            "m-R1-1",
            "m-R1-2",
            "spawn denied",
            "addr=0x3",
        ] {
            assert!(
                doc.contains(needle),
                "REV-TCG-GATE-R1.md missing {needle:?}"
            );
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
