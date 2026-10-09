//! Lane `feat/tcg-gate` (r_tcg_gate): the runtime TCG boot-smoke gate.
//!
//! Every prior gate in the program — the r01a-host pin suite,
//! `check-abi-freeze`, `cargo check`/`test` — validates *source shape*.
//! Three consecutive critical findings (PM_PACK_SCRATCH_SLOT collision,
//! GRANT-less sentinel, slot-498 dual claim) were runtime-only and
//! invisible to all of them. `tools/check-boot-smoke.sh` closes the gap:
//! a headless QEMU TCG boot of the default manifest profile asserting
//! the serial bring-up marker chain plus a forbidden-line scan
//! (`FATAL`/`PANIC`/`panic`/`FAIL`/`unhandled`) that fails even a
//! fully-markered boot.
//!
//! Two marker modes, auto-detected on the wire: the kernel's claimed-
//! UART print gate (`kernel/src/serial.rs`, u4 `n-U-2`) diverts
//! SYS_PRINT to a held ring once a live thread binds COM1 — the console
//! domain holds that range for life, so on the default profile the
//! post-claim debug stream is unobservable and the gate proves bring-up
//! via the console's UART-direct bytes (`U3WIRE`, `veridian> `, and the
//! injected `ls`/`ps` probe answers — `vfs:` proves registry+vfs+tmpfs
//! serving, `processes (pm door LIST):` proves the pm door serves). On
//! a profile where COM1 is never granted the gate asserts the full
//! SYS_PRINT set: extended init spine, the pm trio (pack mapped ->
//! door armed -> registered as pm), profile-conditional choreo
//! markers, and the racing-domain presence set.
//!
//! These pins bind the script's marker list to the real boot strings in
//! init/pm/bootcheck/vfs_server/console/shell source so the two cannot
//! silently drift, pin the FATAL-print census (the wedge paths the
//! forbidden scan guards), and pin the gate's OPTIONAL status: it must
//! never be wired into `check-abi-freeze` or required CI without an
//! orchestrator decision (`docs/tracku/TCG-GATE.md` carries the
//! observability caveats: UART-claim serial diversion, blk-conf-profile
//! choreo suppression, TCG timing).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SCRIPT: &str = "tools/check-boot-smoke.sh";
    const DOC: &str = "docs/tracku/TCG-GATE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/tcg-gate.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ABI_GATE: &str = "tools/check-abi-freeze.sh";

    const MAIN: &str = "init/src/main.rs";
    const LOADER: &str = "init/src/loader.rs";
    const PM_DELEGATION: &str = "init/src/pm_delegation.rs";
    const PM_PACK: &str = "pm/src/pack.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const BOOTCHECK: &str = "bootcheck/src/main.rs";
    const CHOREO: &str = "bootcheck/src/choreo.rs";
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const CONSOLE: &str = "console/src/main.rs";
    const SHELL: &str = "shell/src/main.rs";
    const SERIAL: &str = "kernel/src/serial.rs";
    const PANIC_RS: &str = "kernel/src/panic.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";

    /// Marker -> [(source file, needle)] — each marker the script greps
    /// must appear verbatim in the script AND be constructible from the
    /// named source's prints. Composite markers (loader's
    /// `print("[loader] Spawning driver domain '") + spec.elf_name`)
    /// pin both halves so a renamed elf or moved print both fail.
    /// Re-aim (tcg-gate-r1): multi-print markers are `|`-fragment
    /// encoded in the script — each fragment is one print() call and
    /// therefore atomic on the wire (a racing domain's write can land
    /// between calls; observed as `'vfs_server.elf[VBLK] boot arg0=`).
    /// The pin splits on '|' and asserts every fragment verbatim.
    const MARKERS: &[(&str, &[(&str, &str)])] = &[
        /* Re-aim (tcg-gate-r1) */
        // init spine (program order).
        (
            "[init] Initramfs loaded successfully at ring 3!",
            &[(MAIN, "[init] Initramfs loaded successfully at ring 3!")],
        ),
        (
            "[init] Found and spawning 'registry.elf' (Naming Server)...",
            &[(
                MAIN,
                "[init] Found and spawning 'registry.elf' (Naming Server)...",
            )],
        ),
        (
            "[loader] Spawning driver domain '|virtio_blk_driver.elf|'...",
            &[
                (LOADER, "[loader] Spawning driver domain '"),
                (LOADER, "elf_name: \"virtio_blk_driver.elf\""),
            ],
        ),
        (
            "[loader] Spawning driver domain '|vfs_server.elf|'...",
            &[
                (LOADER, "[loader] Spawning driver domain '"),
                (LOADER, "elf_name: \"vfs_server.elf\""),
            ],
        ),
        (
            "[loader] Spawning driver domain '|console.elf|'...",
            &[
                (LOADER, "[loader] Spawning driver domain '"),
                (LOADER, "elf_name: \"console.elf\""),
            ],
        ),
        (
            "[loader] Spawning driver domain '|tmpfs.elf|'...",
            &[
                (LOADER, "[loader] Spawning driver domain '"),
                (LOADER, "elf_name: \"tmpfs.elf\""),
            ],
        ),
        (
            "[loader] Spawning driver domain '|shell.elf|'...",
            &[
                (LOADER, "[loader] Spawning driver domain '"),
                (LOADER, "elf_name: \"shell.elf\""),
            ],
        ),
        (
            "[loader] Spawning driver domain '|bootcheck.elf|'...",
            &[
                (LOADER, "[loader] Spawning driver domain '"),
                (LOADER, "elf_name: \"bootcheck.elf\""),
            ],
        ),
        (
            "[init] Found and spawning 'pm.elf' (process manager)...",
            &[(
                PM_DELEGATION,
                "[init] Found and spawning 'pm.elf' (process manager)...",
            )],
        ),
        (
            "[loader] Spawning driver domain '|pm.elf|'...",
            &[
                (LOADER, "[loader] Spawning driver domain '"),
                (PM_DELEGATION, "elf_name: \"pm.elf\""),
            ],
        ),
        (
            "[SPAWN] delegation pack delivered",
            &[(PM_DELEGATION, "[SPAWN] delegation pack delivered")],
        ),
        (
            "[SPAWN] pm delegated (pack + registry endpoint)",
            &[(
                PM_DELEGATION,
                "[SPAWN] pm delegated (pack + registry endpoint)",
            )],
        ),
        // pm trio (pm main is serial: pack::mount -> spawn_door::serve).
        (
            "[SPAWN] delegation pack mapped (frames+seeds)",
            &[(PM_PACK, "[SPAWN] delegation pack mapped (frames+seeds)")],
        ),
        (
            "[SPAWN] door thread armed",
            &[(PM_DOOR, "[SPAWN] door thread armed")],
        ),
        (
            "[SPAWN] registered as pm",
            &[(PM_DOOR, "[SPAWN] registered as pm")],
        ),
        // racing domains (presence-only).
        ("[bootcheck] up", &[(BOOTCHECK, "[bootcheck] up")]),
        (
            "[REG] reply-failure tolerated: PASS",
            &[(GAUNTLET, "[REG] reply-failure tolerated: PASS")],
        ),
        (
            "[D3] vfs server: mount ok",
            &[(VFS, "[D3] vfs server: mount ok")],
        ),
        ("[VFS] serving", &[(VFS, "[VFS] serving")]),
        (
            "[CONSOLE] provider ready",
            &[(CONSOLE, "[CONSOLE] provider ready")],
        ),
        ("[SHELL] prompt up", &[(SHELL, "[SHELL] prompt up")]),
        // choreo arm — both profile arms pinned so the conditional in
        // the script tracks the real prints either way.
        (
            "[init-svc] svc choreo suppressed (blk-conf profile)",
            &[(
                LOADER,
                "[init-svc] svc choreo suppressed (blk-conf profile)",
            )],
        ),
        (
            "[bootcheck] choreo: no doorbell cap - no program pending",
            &[(
                CHOREO,
                "[bootcheck] choreo: no doorbell cap - no program pending",
            )],
        ),
        ("bundle installed", &[(LOADER, " bundle installed")]),
        ("[init-svc] choreo up", &[(CHOREO, "[init-svc] choreo up")]),
        // UART-direct markers (claimed mode): console writes COM1 via
        // ioport ops, not SYS_PRINT — these survive the claim.
        ("U3WIRE", &[(CONSOLE, "U3WIRE")]),
        ("veridian> ", &[(SHELL, "veridian> ")]),
        // Injected-probe answers: `ls` proves registry+vfs+tmpfs
        // serving (the ("vfs", "vfs") namespace row via fs_open), `ps`
        // proves the pm door LIST path serves.
        ("vfs:", &[(SHELL, "(\"vfs\", \"vfs\")")]),
        (
            "processes (pm door LIST):",
            &[(SHELL, "processes (pm door LIST):")],
        ),
        // Mode detector: the claim marker itself rides the emergency
        // path and must exist in kernel serial source.
        ("[uart] claimed by", &[(SERIAL, "[uart] claimed by")]),
    ];

    /// Every marker the script asserts is a real boot string in the
    /// source it claims — the list cannot silently drift.
    #[test]
    fn markers_match_source_strings() {
        let script = read_anchor(SCRIPT);
        for (marker, needles) in MARKERS {
            // Re-aim (tcg-gate-r1): `|`-joined entries are checked per
            // atomic fragment; plain entries check whole as before.
            for frag in marker.split('|') {
                assert!(
                    script.contains(frag),
                    "script missing marker fragment {frag:?} of {marker:?}"
                );
            }
            for (file, needle) in *needles {
                let src = read_anchor(file);
                assert!(
                    src.contains(needle),
                    "{file} missing source string {needle:?} for marker {marker:?}"
                );
            }
        }
    }

    /// The FATAL census: every `FATAL`/`[FATAL]` print in the bring-up
    /// path is counted and verbatim-pinned, and the script's forbidden
    /// scan must subsume them all (each contains `FATAL`).
    #[test]
    fn fatal_census_and_forbidden_coverage() {
        let script = read_anchor(SCRIPT);
        assert!(
            script.contains("\"FATAL\""),
            "script FORBIDDEN list lost FATAL"
        );

        let cases: &[(&str, &str, &str)] = &[
            (LOADER, "census:fatal_loader", "FATAL:"),
            (PM_DELEGATION, "census:fatal_pm_delegation", "FATAL:"),
            (PM_PACK, "census:fatal_pm_pack", "FATAL:"),
            (PANIC_RS, "census:fatal_kernel_panic", "[FATAL]"),
            (INTERRUPTS, "census:fatal_kernel_interrupts", "[FATAL]"),
        ];
        for (file, key, needle) in cases {
            let src = read_anchor(file);
            // Re-aim (tcg-gate): FATAL-print censuses live in the
            // central table — a moved arm re-derives in place.
            let want: usize = crate::current_value(key)
                .parse()
                .expect("census key is not a number");
            assert_eq!(
                src.matches(needle).count(),
                want,
                "{file} FATAL census drifted ({key})"
            );
        }

        // The exact wedge prints — each must exist verbatim so a reworded
        // or dropped FATAL arm fails loudly.
        for (file, line) in [
            (LOADER, "[init-choreo] FATAL: doorbell retype failed - pending choreo program undelivered; sync-parked drivers wedge"),
            (LOADER, "[init-choreo] FATAL: doorbell copy failed - choreo program undelivered; sync-parked drivers wedge"),
            (PM_DELEGATION, "[SPAWN] FATAL: delegation pack undeliverable; pm unprovisioned"),
            (PM_DELEGATION, "[SPAWN] FATAL: pm registry delegation failed; door unprovisioned"),
            (PM_PACK, "[SPAWN] FATAL: delegation sentinel absent; pm unprovisioned"),
            (PM_PACK, "[SPAWN] FATAL: delegation pack absent after sentinel"),
            (PM_PACK, "[SPAWN] FATAL: delegation pack header map failed"),
            (PM_PACK, "[SPAWN] FATAL: delegation pack malformed"),
            (PM_PACK, "[SPAWN] FATAL: delegation pack frame map failed"),
            (PANIC_RS, "[FATAL] System halted. Reset required."),
            (INTERRUPTS, "[FATAL] Double Fault is unrecoverable"),
            // Re-aim (w25-release-pipeline late integration): the incoming
            // IRQ correction adds lock-free GP/PF fatal prints. Preserve
            // exact-message and forbidden-scan coverage for both paths.
            (INTERRUPTS, "[FATAL] General Protection Fault is unrecoverable"),
            (INTERRUPTS, "[FATAL] Page Fault is unrecoverable"),
            (INTERRUPTS, "[FATAL] Machine Check"),
        ] {
            let src = read_anchor(file);
            assert!(src.contains(line), "{file} lost FATAL print {line:?}");
            assert!(line.contains("FATAL"), "marker not covered by forbidden scan");
        }
    }

    /// The gate is standalone, TCG-only, manifest-driven, bounded, and
    /// distinguishes boot-fail (2) from harness-fail (3) — and is NOT
    /// wired into check-abi-freeze (orchestrator decision, documented).
    #[test]
    fn script_is_standalone_optional_gate() {
        assert!(repo_root().join(SCRIPT).exists(), "script missing");
        let script = read_anchor(SCRIPT);
        for needle in [
            "-accel tcg",
            "-serial chardev:com1",
            "-chardev \"pipe,id=com1",
            "timeout_s=",
            "manifest.py members",
            "build_d1_disk.py",
            "EXIT_BOOT_FAIL=2",
            "EXIT_HARNESS_FAIL=3",
            "FORBIDDEN_PATTERNS=",
            "probe_window_s=",
            "probes-unanswered",
            "rx_silent=1",
        ] {
            assert!(script.contains(needle), "script missing {needle:?}");
        }
        // OPTIONAL: the abi-freeze gate must not call it.
        let abi = read_anchor(ABI_GATE);
        assert!(
            !abi.contains("check-boot-smoke"),
            "tcg gate wired into check-abi-freeze — that decision belongs to the orchestrator"
        );
    }

    /// The script and doc carry the UART-claim caveat: kernel serial
    /// diverts to the held ring once a COM1-intersecting io range is
    /// claimed — the gate detects `[uart] claimed` and switches to the
    /// UART-direct evidence set rather than reporting a phantom wedge.
    #[test]
    fn uart_claim_mode_switch_pinned() {
        let serial = read_anchor(SERIAL);
        for needle in ["[uart] claimed by", "[uart] released,"] {
            assert!(serial.contains(needle), "serial.rs lost {needle:?}");
        }
        let script = read_anchor(SCRIPT);
        for needle in [
            "[uart] claimed by",
            "claim_mode=",
            "\"claimed\"",
            "\"unclaimed\"",
        ] {
            assert!(
                script.contains(needle),
                "script lost mode-switch {needle:?}"
            );
        }
        let doc = read_anchor(DOC);
        assert!(doc.contains("UART-claim"), "doc lost the diversion caveat");
    }

    /// Doc + ledger + END admission per lane convention.
    #[test]
    fn lane_bookkeeping() {
        assert!(successor_admits("pub mod r_tcg_gate;"), "MODS missing");
        assert!(successor_admits("| tcg-gate |"), "ROWS missing");
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        /* Re-aim (merge rev/pm-failure-domain-r1-1): later lanes admit via successor_admits */
        /* Re-aim (merge corr/uart-rx): END decl admits a successor
        through the MODS hatch (r_uart_rx now holds END). */
        assert!(
            last_mod.trim() == "pub mod r_tcg_gate;" || crate::successor_admits(last_mod.trim()),
            "r_tcg_gate must be the lib.rs END decl or a successor"
        );
        let ledger = read_anchor(TRACK_U);
        assert!(ledger.contains("| tcg-gate |"), "ledger row missing");
        let doc = read_anchor(DOC);
        for needle in ["OPTIONAL", "host gate", "TCG"] {
            assert!(doc.contains(needle), "TCG-GATE.md missing {needle}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
