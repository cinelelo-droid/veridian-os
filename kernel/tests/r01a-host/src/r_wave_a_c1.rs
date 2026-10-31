//! `r_wave_a_c1` — lane `feat/wave-a-c1` (wave-a-c1): Wave A step 1 of
//! the init-slim map (`docs/plans/WAVE-A-INIT-SLIM-MAP.md`, PLAN-TRACKU
//! -NEXT ruling 1c — the boot-evidence stack extracts to a dedicated
//! `bootcheck` service domain). A-c1 lands the skeleton only:
//!   * a new `bootcheck` crate (workspace member, same
//!     no_std + `userland_rt::domain_entry!` + `rust_entry` shape as
//!     console/shell) that corroborates the claims-free DDENV,
//!     announces `[bootcheck] up`, and parks;
//!   * a claims-free `DRIVER_DOMAINS` spec appended at table END
//!     (spawn-last: the domain verifies the result of boot), carrying
//!     NO authority beyond the uniform domain machinery — every cap
//!     the real gauntlet needs is enumerated with its first-consuming
//!     step in `docs/tracku/WAVE-A-C1.md`, nothing minted ahead of
//!     its consumer;
//!   * initramfs/manifest packing (member + roster expectation) and
//!     the milestone runner's CHAIN_BC presence check;
//!   * init behavior otherwise byte-unchanged — `init/src` outside
//!     `loader.rs` names `bootcheck` zero times, and the spawn loop /
//!     proc-table / spawn-door surfaces are untouched.
//! `| wave-a-c1 |` is the `## U-ledger` END row and
//! `kernel/logs/solo-integration/wave_a_c1.cmd.txt` holds the
//! verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const MANIFEST: &str = "manifest/userland.toml";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const DOC: &str = "docs/tracku/WAVE-A-C1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave_a_c1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    fn between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let i = src.find(start_marker).expect("start marker missing");
        let rest = &src[i + start_marker.len()..];
        let j = rest.find(end_marker).expect("end marker missing");
        rest[..j].to_string()
    }

    /// The crate exists with the domain skeleton's exact shape.
    #[test]
    fn bootcheck_crate_shape() {
        let cargo = read_anchor("bootcheck/Cargo.toml");
        assert!(cargo.contains("name = \"bootcheck\""), "crate name");
        for dep in ["libveridian", "veridian-shared", "userland_rt"] {
            assert!(
                cargo.contains(&format!("{dep} = {{ path =")),
                "bootcheck Cargo.toml missing dep {dep}"
            );
        }
        let ws = read_anchor("Cargo.toml");
        assert!(
            ws.contains("\"bootcheck\","),
            "bootcheck not a workspace member"
        );
        let main = read_anchor("bootcheck/src/main.rs");
        for needle in [
            "#![no_std]",
            "#![no_main]",
            "userland_rt::domain_entry!();",
            "pub extern \"C\" fn rust_entry() -> !",
            "corroborate_ddenv_zero(entry_rdi)",
            "\"[bootcheck] up\\n\"",
            "\"[BOOTCHECK] PANIC\\n\"",
            "DDENV_MAP_VADDR",
            "park()",
            "halt()",
        ] {
            assert!(
                main.contains(needle),
                "bootcheck skeleton missing `{needle}`"
            );
        }
        // No service/registry door use yet — the skeleton must not
        // mint authority it does not consume.
        for absent in [
            "register_service",
            "lookup_service",
            "DOMAIN_SERVICE_",
            "ioport_enable",
            "interrupt_bind",
        ] {
            assert!(
                !main.contains(absent),
                "skeleton carries unused authority surface: {absent}"
            );
        }
    }

    /// The DRIVER_DOMAINS spec: exact slot declaration, claims-free,
    /// every authority field None/false, appended at table END.
    #[test]
    fn driver_domain_spec_exact() {
        let table = flat(&between(
            &read_anchor(LOADER),
            "pub static DRIVER_DOMAINS:",
            "P26-R8: does a `DRIVER_DOMAINS` spec claim",
        ));
        let spec = between(
            &table,
            "elf_name:\"bootcheck.elf\"",
            "];",
        );
        // The declared numbers — one occurrence each in the spec.
        for needle in [
            "registry_door:false",
            "cnode_slot:944",
            "tcb_slot:945",
            "anchor_base:946",
            "stage_span:SlotSpan{base:947,limit:987,}",
            "grant_untyped:true",
            "claim_span:SlotSpan::EMPTY",
            "reserved_slot:None",
            "requests:&[]",
            "sync:None",
            "service:None",
            "mem_grant:None",
            "platform_claim:None",
            "aux_tcb:None",
        ] {
            assert!(
                spec.contains(needle),
                "bootcheck spec missing `{needle}`"
            );
        }
        // Spawn-last: the bootcheck spec's elf_name is the table's last.
        assert_eq!(
            table.rfind("elf_name:\"bootcheck.elf\""),
            table.rfind("elf_name:"),
            "bootcheck is the last DRIVER_DOMAINS entry (spawn-last)"
        );
        assert_eq!(
            table.matches("elf_name:").count(),
            10,
            "ten-spec table"
        );
    }

    /// init behavior unchanged except packing: outside loader.rs no
    /// init/src file names `bootcheck` at all; inside loader.rs the
    /// only occurrence is the spec block. The spawn loop, spawn door,
    /// proc table, and choreography surfaces carry no delta.
    #[test]
    fn init_unchanged_except_packing() {
        let root = repo_root().join("init/src");
        let mut stack = vec![root];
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
                let text = std::fs::read_to_string(&p).unwrap();
                let rel = p
                    .strip_prefix(repo_root())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if rel == LOADER {
                    assert_eq!(
                        text.matches("bootcheck.elf").count(),
                        1,
                        "loader.rs must name bootcheck.elf exactly once (the spec)"
                    );
                    // Re-aim (wave-a-c4): loader.rs keeps the
                    // doorbell sweep — BOOTCHECK_* slot refs,
                    // `deliver_bootcheck_choreo`, and their comments —
                    // plus the spec's `bootcheck.elf` row.
                    assert_eq!(
                        text.matches("bootcheck").count(),
                        26, /* Re-aim (corr-w2-choreo-pool-headroom): +1 — F-6 literal cross-ref names the bootcheck twin */ /* Re-aim (w2-choreo-pool-headroom): +3 — untyped_source doc + the custody RPC door's bootcheck-side mint literals */
                        "loader.rs names bootcheck only in the doorbell sweep + spec"
                    );
                } else if rel == "init/src/main.rs" {
                    // Re-aim (wave-a-c2): main.rs imported the moved
                    // payload twins from the bootcheck lib.
                    // Re-aim (wave-a-c3): the gauntlet moved out — the
                    // only `bootcheck` mentions left are the parked
                    // multi-process leg's payload_echo import, the
                    // provisioning/sentinel fns, and their comments.
                    // Re-aim (wave-a-c4): +1 — the provision leg ends on
                    // `deliver_bootcheck_choreo` (the choreo doorbell).
                    // Re-aim (wave-a-c5): the bootcheck lib edge dropped
                    // with the parked leg — the import assert is gone;
                    // +1 over the c4 count for the probe-delivery comment
                    // inside the registry-spawn branch.
                    assert!(
                        !text.contains("use bootcheck::"),
                        "init/src/main.rs still links the bootcheck lib"
                    );
                    assert!(
                        text.contains("spec.elf_name == \"bootcheck.elf\""),
                        "init lost the bootcheck provisioning site"
                    );
                    assert_eq!(
                        text.matches("bootcheck").count(),
                        15,
                        "{rel} names bootcheck beyond the wave-a-c5 set"
                    );
                    for banned in [
                        "use bootcheck::payload_common::*;",
                        "use bootcheck::payload_console::*;",
                        "use bootcheck::payload_shmem::*;",
                        "use bootcheck::payload_shell::*;",
                    ] {
                        assert!(
                            !text.contains(banned),
                            "{rel} re-imported `{banned}` — its callers moved to bootcheck"
                        );
                    }
                } else {
                    assert_eq!(
                        text.matches("bootcheck").count(),
                        0,
                        "{rel} names bootcheck — init/src edits beyond packing"
                    );
                }
            }
        }
        // The spawn loop itself is untouched — same skeleton needles.
        let main = read_anchor("init/src/main.rs");
        assert!(
            main.contains("for spec in crate::loader::DRIVER_DOMAINS"),
            "domain spawn loop shape drifted"
        );
        // Re-aim (spawn-runv): the call gained the `args` param and
        // wrapped multi-line — pin the call site + the boot-arm's
        // argv-less `None` tail.
        assert!(
            main.contains("crate::loader::spawn_driver_domain(")
                && main.contains("&mut boot_tid,")
                && main.contains("None,\n"),
            "domain spawn call drifted"
        );
    }

    /// Manifest + roster + runner coverage.
    #[test]
    fn manifest_and_runner_packing() {
        let m = read_anchor(MANIFEST);
        let member = between(&m, "name = \"bootcheck\"", "[[member]]");
        for needle in [
            "kind = \"service\"",
            "elf = \"bootcheck.elf\"",
            "package = \"bootcheck\"",
        ] {
            assert!(
                member.contains(needle),
                "manifest bootcheck member missing `{needle}`"
            );
        }
        let mp = read_anchor("tools/manifest.py");
        assert!(
            mp.contains("\"bootcheck\": \"service\""),
            "EXPECTED roster does not require bootcheck"
        );
        let runner = read_anchor(RUNNER);
        for needle in [
            "CHAIN_BC=(",
            "\"[bootcheck] up\"",
            "scan_chain \"BC\"",
            "bc_ok=1",
            "$bc_ok\" -eq 1",
            "echo -n BC",
        ] {
            assert!(
                runner.contains(needle),
                "run-userland-tcg.sh missing `{needle}`"
            );
        }
        // release.sh stays manifest-derived — no script-local member
        // name. Re-aim (wave-a-c3): the package name (never the .elf)
        // appears once in the r01c2-runtime feature forwarding arm.
        let release = read_anchor("tools/release.sh");
        assert!(
            !release.contains("bootcheck.elf"),
            "release.sh hard-codes the bootcheck .elf member"
        );
        assert!(
            release.contains("\"$m_package\" == \"bootcheck\""),
            "release.sh lost the bootcheck r01c2-runtime forwarding"
        );
    }

    /// The lane's own bookkeeping: doc, sidecar, ledger END row,
    /// lib.rs END decl, successor_admits MODS/ROWS.
    #[test]
    fn bookkeeping_and_ledger() {
        let doc = read_anchor(DOC);
        for needle in [
            "bootcheck",
            "944",
            "947",
            "987",
            "A-c1",
            "ruling 1",
            "grant_untyped",
            "registry_door",
            "A-c2",
        ] {
            assert!(doc.contains(needle), "WAVE-A-C1.md missing `{needle}`");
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
            last.contains("| wave-a-c1 |") || successor_admits(last),
            "ledger END row is not wave-a-c1"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_wave_a_c1;"
                || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_wave_a_c1"
        );
        assert!(
            successor_admits("pub mod r_wave_a_c1;"),
            "MODS missing self"
        );
        assert!(successor_admits("| wave-a-c1 |"), "ROWS missing self");
    }

    /// The lane's re-aim census — every marker the lane planted in
    /// pre-existing pins, per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[
            ("kernel/tests/r01a-host/src/r29_5.rs", 3),
            ("kernel/tests/r01a-host/src/r28_1.rs", 5),
            ("kernel/tests/r01a-host/src/r36_2.rs", 5),
            ("kernel/tests/r01a-host/src/r_mm_audit1.rs", 1),
            ("kernel/tests/r01a-host/src/g4_staging.rs", 2),
            ("kernel/tests/r01a-host/src/r27_3.rs", 1),
            ("kernel/tests/r01a-host/src/track_u10.rs", 2),
            ("kernel/tests/r01a-host/src/lib.rs", 3),
        ];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (wave-a-c1)").count(),
                *n,
                "{path} Re-aim (wave-a-c1) count drifted"
            );
        }
    }
}
