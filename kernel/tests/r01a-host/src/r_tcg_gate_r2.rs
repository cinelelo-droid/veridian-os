//! Lane `corr/tcg-gate-r2` (r_tcg_gate_r2): corrective closing the two
//! minors and disposing the three nits from `docs/audits/
//! REV-TCG-GATE-R1.md` (rev/tcg-gate-r1-1, SOUND `0c/0M/2m/3n`) against
//! the merged gate `tools/check-boot-smoke.sh`. Tools/gate lane only —
//! zero kernel/userland production bytes touched.
//!
//!   m-R1-1 CLOSED — the virtio-blk PCI slot is asserted, not emergent:
//!   `[PCI] device bdf=0000:00:03.0` leads the ordered SMOKE_SPINE. The
//!   kernel's enumeration print (one `serial_println!` in
//!   kernel/src/pci/ecam.rs) runs before init exists and long before
//!   any UART claim can bind, so the line is on the wire in BOTH claim
//!   modes — parity with run-userland-tcg.sh CHAIN_A's identical leg.
//!   A device/NIC/order drift now fails as a named missing ordered
//!   marker; a shifted-but-occupied slot additionally trips the new
//!   `spawn denied` forbidden token when the 0x1800 inventory claim
//!   denies. (The `addr=0x3` alternative was not taken: the marker arm
//!   matches how the runner already asserts the layout and leaves the
//!   QEMU invocation identical to the evidence runner's.)
//!   m-R1-2 CLOSED — `spawn denied` / `spawn deferred` / `claim failed`
//!   joined FORBIDDEN_PATTERNS (all three were already forbidden by
//!   run-userland-tcg.sh). The spine markers still print at
//!   `spawn_driver_domain` ENTRY and prove attempt only — but the
//!   denial itself is now a forbidden line in both modes instead of
//!   only surfacing as transitive downstream-marker starvation.
//!   n-R1-3 CLOSED — `marker_span` splits via `read -ra frags` under
//!   `local IFS='|'`: IFS splitting kept, pathname expansion gone (the
//!   unquoted `for frag in $marker` could glob `[loader]`/`[init]`-shaped
//!   fragments against the cwd).
//!   n-R1-1 DISPOSITION (recorded, not fixed) — `exception_hit`'s net
//!   deliberately also catches non-fatal print+return vectors
//!   (#DB/#OF/NMI): over-detection is the correct bias for a gate.
//!   TCG-GATE.md now records that framing plus the pre-claim-only
//!   window (post-claim prints are ring-diverted).
//!   n-R1-2 DISPOSITION (recorded, not fixed) — fragment matching stays
//!   non-decreasing-only; a cross-event composite would need shared
//!   frag1/frag3 plus a stray elf-name print — contrived today
//!   (every DRIVER_DOMAINS entry is attempted in sweep order and
//!   denials do not name the elf). TCG-GATE.md carries the fix
//!   direction (bound `last_line - first_line`, or a domain-unique
//!   frag1) if it ever matters. The n-R1-3 second half (header-only
//!   ls proof: fs_arm_err is typed but non-forbidden) is likewise
//!   carried as cosmetic.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const DOC: &str = "docs/tracku/TCG-GATE.md";
    const REV_DOC: &str = "docs/audits/REV-TCG-GATE-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcg-gate-r2.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ABI_GATE: &str = "tools/check-abi-freeze.sh";
    const LOADER: &str = "init/src/loader.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";

    /// m-R1-1 closed: the ordered spine opens with the PCI-enum BDF
    /// line, so a virtio-blk slot drift is a named missing marker.
    /// The marker is real kernel source (ecam.rs's per-device
    /// `serial_println!`, one atomic print, pre-init) and the runner
    /// asserts the identical line — gate/runner layouts cannot drift
    /// apart silently.
    #[test]
    fn fix_virtio_slot_bdf_pinned_in_spine() {
        let script = read_anchor(SCRIPT);
        let spine = script.find("SMOKE_SPINE=(").expect("SMOKE_SPINE gone");
        let spine_end = spine
            + script[spine..]
                .find("\n)")
                .expect("SMOKE_SPINE unterminated");
        let block = &script[spine..spine_end];
        let bdf = block
            .find("\"[PCI] device bdf=0000:00:03.0\"")
            .expect("BDF marker not an ordered-spine entry");
        // It leads the spine — enumeration precedes init's first print
        // on the wire, so ordering the spine asserts the true sequence.
        let initramfs = block
            .find("[init] Initramfs loaded successfully")
            .expect("initramfs marker gone");
        assert!(bdf < initramfs, "BDF marker must precede the init spine");
        // Not fragment-encoded: the kernel emits it as one print call,
        // so the marker sits in the spine as a single quoted entry.
        let eol = block[bdf..].find('\n').expect("marker line unterminated");
        assert!(block[bdf..bdf + eol].trim() == "\"[PCI] device bdf=0000:00:03.0\"");
        // Source truth: the print is a single serial_println over the
        // enumerated device's own bdf — the marker text is computed
        // from hardware truth, not a hard-coded expectation.
        let ecam = read_anchor(ECAM);
        assert!(ecam.contains("serial_println!"));
        assert!(ecam.contains("[PCI] device bdf={}"));
        // The gate keeps the `-display none`-only layout (the marker
        // assertion is what pins the slot, not a positional arg).
        assert!(script.contains("qemu_args+=(-display none)"));
        assert!(!script.contains("-vga none"));
        // Runner parity: CHAIN_A already asserts the same BDF line.
        let runner = read_anchor(RUNNER);
        assert!(runner.contains("\"[PCI] device bdf=0000:00:03.0\""));
        // The inventory record the layout must satisfy.
        let loader = read_anchor(LOADER);
        assert!(loader.contains("record_id: 0x1800"));
        assert!(loader.contains("elf_name: \"virtio_blk_driver.elf\""));
    }

    /// m-R1-2 closed: the three denial tokens sit inside the
    /// FORBIDDEN_PATTERNS table (runner parity), so a denied/deferred/
    /// claim-failed spawn is itself a forbidden line — the entry-printed
    /// spine marker can no longer read satisfied on a denied domain.
    #[test]
    fn fix_spawn_denial_tokens_forbidden() {
        let script = read_anchor(SCRIPT);
        let fp = script.find("FORBIDDEN_PATTERNS=(").expect("patterns gone");
        let fend = script[fp..].find("\n)").expect("patterns unterminated");
        let block = &script[fp..fp + fend];
        for tok in ["spawn denied", "spawn deferred", "claim failed"] {
            assert!(
                block.contains(&format!("\"{tok}\"")),
                "FORBIDDEN_PATTERNS missing {tok} — m-R1-2 regression"
            );
        }
        // The scan still feeds from the table verbatim.
        assert!(script.contains("printf '%s\\n' \"${FORBIDDEN_PATTERNS[@]}\""));
        // Source truth: the denial prints the tokens in loader source —
        // the scan is bound to real emission paths, not invented words.
        let loader = read_anchor(LOADER);
        assert!(loader.contains("spawn denied\\n"));
        assert!(loader.contains("device claim failed"));
        // The entry-printed marker that motivated the finding is still
        // present (attempt-marker shape is inherent; the tokens are the
        // direct denial evidence).
        assert!(loader.contains("print(\"[loader] Spawning driver domain '\")"));
        // Runner parity: it forbids all three tokens outright.
        let runner = read_anchor(RUNNER);
        for tok in ["spawn denied", "spawn deferred", "claim failed"] {
            assert!(runner.contains(tok), "runner lost {tok}");
        }
    }

    /// n-R1-3 closed: `marker_span` splits the `|`-encoded marker with
    /// `read -ra` under `local IFS='|'` — no unquoted word expansion,
    /// so bracketed fragments can never pathname-glob against cwd.
    #[test]
    fn fix_fragment_split_read_no_glob() {
        let script = read_anchor(SCRIPT);
        let ms = script.find("marker_span() {").expect("marker_span gone");
        let ms_end = ms + script[ms..].find("\n}").expect("marker_span body gone");
        let body = &script[ms..ms_end];
        assert!(body.contains("local IFS='|'"), "IFS split context gone");
        assert!(
            body.contains("read -ra frags"),
            "fragment split is not read-based"
        );
        assert!(
            !body.contains("for frag in $marker"),
            "unquoted fragment expansion back — n-R1-3 regression"
        );
        // The non-decreasing ordered match itself is unchanged.
        assert!(body.contains("$1>=p"));
    }

    /// Nit dispositions recorded, not silently changed: n-R1-1
    /// (exception_hit also covers non-fatal #DB/#OF/NMI vectors —
    /// deliberate over-detection, doc now says so) and n-R1-2
    /// (non-decreasing fragment order permits a contrived cross-event
    /// composite — fix direction documented) are carried open-shaped:
    /// the pins bind both the unchanged mechanism and the doc text.
    #[test]
    fn nit_dispositions_recorded_and_pinned() {
        let script = read_anchor(SCRIPT);
        // n-R1-1: the scoped rule's shape is unchanged — non-#BP lines
        // or a second #BP are hits; the non-fatal handlers still print
        // and return (the over-detection the review recorded).
        assert!(script.contains("grep -avF \"[EXCEPTION] #BP\""));
        assert!(script.contains("\"${bp_count:-0}\" -gt 1"));
        let intr = read_anchor(INTERRUPTS);
        for marker in [
            "[EXCEPTION] #DB Debug",
            "[EXCEPTION] NMI",
            "[EXCEPTION] #OF Overflow",
            "[EXCEPTION] #BP Breakpoint",
        ] {
            assert!(intr.contains(marker), "interrupts.rs lost {marker}");
        }
        // n-R1-2: marker_span still requires only non-decreasing line
        // numbers (no span bound) — documented residual, not a fix.
        let ms = script.find("marker_span() {").expect("marker_span gone");
        let ms_end = ms + script[ms..].find("\n}").expect("marker_span body gone");
        let body = &script[ms..ms_end];
        assert!(
            !body.contains("last_line - first_line"),
            "span bound appeared — re-derive n-R1-2"
        );
        // The doc records both dispositions plus the closed n-R1-3.
        let doc = read_anchor(DOC);
        for needle in [
            "n-R1-1",
            "n-R1-2",
            "n-R1-3",
            "spawn denied",
            "bdf=0000:00:03.0",
        ] {
            assert!(doc.contains(needle), "TCG-GATE.md missing {needle:?}");
        }
    }

    /// Sound invariants carried forward: the gate stays OPTIONAL and
    /// unwired, the exit-code split and both evidence modes are intact,
    /// and the new entries ride the existing machinery (no parallel
    /// scan path was invented).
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
            "EXIT_PASS=0",
            "EXIT_BOOT_FAIL=2",
            "EXIT_HARNESS_FAIL=3",
            "claim_mode=\"pending\"",
            "wire_has \"[uart] claimed by\"",
            "scan_log ordered \"${SMOKE_SPINE[@]}\"",
            "forbidden_hit()",
            "marker_span()",
        ] {
            assert!(script.contains(needle), "script missing {needle:?}");
        }
        assert!(repo_root().join(SCRIPT).exists());
        // The doc still names the reviewed findings this lane closed.
        let rev = read_anchor(REV_DOC);
        for needle in ["m-R1-1", "m-R1-2", "n-R1-3", "SOUND"] {
            assert!(
                rev.contains(needle),
                "REV-TCG-GATE-R1.md missing {needle:?}"
            );
        }
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_tcg_gate_r2;"), "MODS missing");
        assert!(successor_admits("| tcg-gate-r2 |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_tcg_gate_r2;" || crate::successor_admits(last_mod.trim()),
            "r_tcg_gate_r2 must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| tcg-gate-r2 |"), "ledger row missing");
        let doc = read_anchor(DOC);
        for needle in [
            "OPTIONAL",
            "probe_answers_unmatched",
            "This is fatal",
            "0x1800",
        ] {
            assert!(doc.contains(needle), "TCG-GATE.md missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
