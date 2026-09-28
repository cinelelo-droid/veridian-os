//! Track U.10 (track-u/10-milestone): the "Recognizable OS" milestone —
//! one scripted TCG boot from banner to a live `veridian>` session, and
//! the run script made into the quickstart doc's core.
//!
//! What the pins prove without booting:
//!
//!   * `tools/run-userland-tcg.sh` exists, is executable, and is
//!     manifest-driven — the milestone's single evidence entry point;
//!   * `docs/QUICKSTART.md` names the runner path verbatim inside its
//!     one-command block, records the pinned toolchain channel + cargo
//!     targets, and carries the honest T-class boundary (scripted
//!     serial input, TCG-only, K stays K);
//!   * every member `manifest/userland.toml` declares is referenced by
//!     the runner's marker chains — services through their boot chains
//!     (A/R/B/V/G/C/P/X/T/S), programs through the session's `run`
//!     sends and their demo chains (D1..D3/Y/F/H + the K kill leg);
//!   * the runner scripts the milestone legs in row-U10 order: the
//!     shell-side `ask` after the spawned demos, `run registry` among
//!     the typed refusals, and the `run hello`/`kill`/`ps` lifecycle;
//!   * `README.md`'s Boot section resolves to the runner + the
//!     quickstart.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const RUNNER_CORR2: &str = "tools/run-u-corr2-tcg.sh";
    const RUNNER_U12: &str = "tools/run-u12-bulkread-tcg.sh";
    const QUICKSTART: &str = "docs/QUICKSTART.md";
    const README: &str = "README.md";
    const MANIFEST: &str = "manifest/userland.toml";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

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

    /// Parse the manifest's `[[member]]` tables into
    /// `(name, kind, elf, run)` — the same restricted grammar
    /// `tools/manifest.py` enforces, re-expressed host-side.
    fn parse_manifest(src: &str) -> Vec<(String, String, String, String)> {
        let mut members = Vec::new();
        let mut name = String::new();
        let mut kind = String::new();
        let mut elf = String::new();
        let mut run = String::new();
        let mut in_member = false;
        for raw in src.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line == "[[member]]" {
                if in_member {
                    members.push((
                        name.clone(),
                        kind.clone(),
                        elf.clone(),
                        run.clone(),
                    ));
                }
                in_member = true;
                name.clear();
                kind.clear();
                elf.clear();
                run.clear();
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                panic!("manifest line outside grammar: {line:?}");
            };
            let value = value.trim();
            assert!(
                value.len() >= 2 && value.starts_with('"') && value.ends_with('"'),
                "manifest value for {:?} is not a string: {value:?}",
                key.trim()
            );
            match key.trim() {
                "name" => name = value[1..value.len() - 1].to_string(),
                "kind" => kind = value[1..value.len() - 1].to_string(),
                "elf" => elf = value[1..value.len() - 1].to_string(),
                "run" => run = value[1..value.len() - 1].to_string(),
                "schema" | "package" | "features" | "optional" | "note" => {}
                other => panic!("unrecognised member key {other:?}"),
            }
        }
        if in_member {
            members.push((name, kind, elf, run));
        }
        members
    }

    /// The milestone's single evidence entry exists and is executable —
    /// a shebang'd script with its mode bit set.
    #[test]
    fn u10_runner_exists_and_is_executable() {
        let src = read_anchor(RUNNER);
        assert!(
            src.starts_with("#!/usr/bin/env bash"),
            "runner lost its bash shebang"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(anchor_path(RUNNER))
                .expect("runner must exist")
                .permissions()
                .mode();
            assert!(
                mode & 0o111 != 0,
                "runner is not executable (mode {mode:o})"
            );
        }
    }

    /// The quickstart names the runner path verbatim inside the one-
    /// command block, records the exact toolchain + targets, and
    /// carries the honest T-class boundary.
    #[test]
    fn u10_quickstart_names_runner_verbatim() {
        let src = read_anchor(QUICKSTART);
        // The runner path must appear verbatim — and inside a command
        // block (the quickstart's core IS the run).
        assert!(
            src.contains("tools/run-userland-tcg.sh --log"),
            "quickstart's one command does not invoke the runner verbatim"
        );
        for token in [
            "nightly-2026-09-02",     // the exact pinned channel
            "x86_64-unknown-none",    // kernel + userland cargo target
            "x86_64-unknown-uefi",    // bootloader cargo target
            "qemu-system-x86_64",
            "manifest/userland.toml",
            "veridian>",
            "TCG",
            "user-<name>.elf",
        ] {
            assert!(src.contains(token), "quickstart is missing {token}");
        }
        // The honesty boundary stays verbatim: scripted serial input —
        // no human typing — TCG-only, K-track items stay K.
        let f = flat(&src);
        for token in ["scripted", "nohardwareclaims", "K-track"] {
            assert!(
                f.contains(token),
                "quickstart lost the honest evidence boundary: {token}"
            );
        }
    }

    /// Every declared manifest member is referenced by the runner's
    /// chains — the boot services through their boot-chain markers, the
    /// programs through both the session's `run` sends and their own
    /// marker chains. The token binding per member is the lane's claim
    /// (the marker prefixes are not mechanically derivable —
    /// filereader is `[FR]`, not `[FILEREADER]`).
    #[test]
    fn u10_manifest_members_referenced_by_runner_chains() {
        // A member's chain tokens may live in any runner: the
        // milestone's `run-userland-tcg.sh`, the corrective evidence
        // runner `run-u-corr2-tcg.sh` (fsbind/fsprobe/pmprobe — the
        // death-blind sweep programs u-corr2 added to the manifest),
        // or the bulk-read lane's `run-u12-bulkread-tcg.sh`
        // (bulkread — the U12 evidence program u12 added).
        let src = read_anchor(RUNNER);
        let src_corr2 = read_anchor(RUNNER_CORR2);
        let src_u12 = read_anchor(RUNNER_U12);
        let f = flat(&src) + &flat(&src_corr2) + &flat(&src_u12);
        let members = parse_manifest(&read_anchor(MANIFEST));
        // Re-aim (wave-a-c1): the bootcheck service member makes 19.
        // Re-aim (pm-domain): the pm service member makes 20.
        // Re-aim (user-elf-args): the echo program member makes 21 —
        // the run-u-corr2 runner scripts `export ECHO_V=lit` +
        // `run echo a b` + `run echo`, so every program-member check
        // below binds to script tokens; on the claimed COM1 profile
        // the `[ECHO]` lines enter the held ring, while the exit-code
        // readback reaches the wire.
        assert_eq!(
            members.len(),
            21,
            "manifest roster changed — re-audit the milestone coverage"
        );
        let tokens: &[(&str, &[&str])] = &[
            ("init", &["[init]"]),
            ("registry", &["registry.elf", "[REG]"]),
            ("virtio_blk_driver", &["blk_driver.elf", "[VBLK]", "'blk'plumbed"]),
            ("vfs_server", &["vfs_server.elf", "[VFS]", "'vfs'plumbed"]),
            ("tmpfs", &["tmpfs.elf", "[TMPFS]", "'tmpfs'plumbed"]),
            ("console", &["console.elf", "[CONSOLE]", "'console'plumbed"]),
            ("shell", &["shell.elf", "[SHELL]", "'shell'plumbed"]),
            // Re-aim (wave-a-c1): bootcheck is service:None — no
            // plumbed marker exists for it; the milestone runner's
            // CHAIN_BC binds the skeleton's `[bootcheck] up`.
            ("bootcheck", &["bootcheck", "[bootcheck]up"]),
            // Re-aim (pm-domain): pm is service:None — the member-loop
            // staging token (` pm;` inside every service loop) + the
            // door's registration marker bind it.
            ("pm", &["pm;do", "[SPAWN]registeredaspm"]),
            ("assistant", &["assistant.elf", "[ASSIST]", "'assistant'plumbed"]),
            ("hello", &["[HELLO]", "runhello"]),
            ("bye", &["[BYE]", "runbye"]),
            ("filereader", &["[FR]", "runfilereader"]),
            ("fetch", &["[FETCH]", "runfetch"]),
            ("ask", &["[ASK]", "runask"]),
            ("bench", &["[BENCH]", "runbench"]),
            ("fsbind", &["[FSBIND]", "runfsbind"]),
            ("fsprobe", &["[FSPROBE]", "runfsprobe"]),
            ("pmprobe", &["[PMPROBE]", "runpmprobe"]),
            ("bulkread", &["[BR]", "runbulkread"]),
            // Re-aim (user-elf-args): echo rides the u-corr2 runner —
            // `export ECHO_V=lit` + `run echo a b` + `run echo` send
            // `runecho`, and `[ECHO] argv[0]=… argc=…`/`env[0]=…`
            // markers are present in runner detail probes but enter
            // the held ring when console claims COM1. CHAIN_Q binds
            // the wire-visible exit-code readback.
            ("echo", &["[ECHO]", "runecho"]),
        ];
        for (name, kind, _, run) in &members {
            let (_, expected) = tokens
                .iter()
                .find(|(n, _)| n == name)
                .unwrap_or_else(|| panic!("manifest member {name:?} has no chain-token binding"));
            for token in *expected {
                assert!(
                    f.contains(token),
                    "manifest {kind} member {name:?}: runner is missing {token}"
                );
            }
            if kind == "program" {
                // The milestone session runs it: `run <run>` is sent,
                // `run` names its user-<run>.elf binding.
                assert!(
                    f.contains(&format!("printf'run{run}\\n'")),
                    "program {name:?}: the scripted session never sends `run {run}`"
                );
            }
        }
    }

    /// The runner scripts the milestone legs in row-U10 order: the
    /// shell-side `ask` after the three spawned demos, `run registry`
    /// among the typed refusals, then `run bye`/`run filereader`/
    /// `run hello` → `ps` → `kill` → `ps` lifecycle → `quit`.
    #[test]
    fn u10_session_scripts_milestone_legs_in_order() {
        let src = read_anchor(RUNNER);
        let f = flat(&src);
        assert_in_order(
            &f,
            &[
                "printf'runbench\\n'",
                "printf'ask",
                "printf'ps\\n'",
                "printf'runmissing\\n'",
                "printf'runregistry\\n'",
                "printf'runbye\\n'",
                "printf'runfilereader\\n'",
                "printf'runhello\\n'",
                "printf'kill%s\\n'",
                "printf'quit\\n'",
            ],
        );
        // The lifecycle pid is read out of the log, never hardcoded.
        for token in ["pid=[0-9]+", "killedpid="] {
            assert!(f.contains(token), "runner lost the log-derived kill leg {token}");
        }
        // The new legs chain the same way the demos do.
        for (chain, markers) in [
            ("CHAIN_Y", vec!["[BYE]alive", "[BYE]registryblk=", "[BYE]exit"]),
            (
                "CHAIN_F",
                vec![
                    "[FR]alive",
                    "domain-armcorroborated",
                    "[FR]boundvfs=",
                    "[FR]vfshello.txtbytes=",
                    "epochs-held",
                ],
            ),
            ("CHAIN_H", vec!["[HELLO]alive", "domain-armcorroborated", "[HELLO]done"]),
            ("CHAIN_K", vec!["cmd=kill", "killedband", "killedpid=", "killhello"]),
        ] {
            let start = f
                .find(&format!("{chain}=("))
                .unwrap_or_else(|| panic!("runner is missing {chain}"));
            let rest = &f[start..];
            let end = rest.find(')').expect("unterminated chain array");
            assert_in_order(&rest[..end], &markers);
        }
        // The typed-refusal legs and every leg's done/exit markers are
        // gated on markers, not wall-clock.
        for token in [
            "wait_marker\"$iter_log\"\"[BYE]exit\"",
            "\"[FR]parkingepochs-held\"",
            "\"[HELLO]done\"",
            "\"killedpid=\"",
        ] {
            assert!(f.contains(token), "runner lost a milestone marker gate {token}");
        }
    }

    /// The README's Boot section resolves: a `## Boot it` section that
    /// invokes the runner verbatim and points at the quickstart.
    #[test]
    fn u10_readme_boot_section_resolves() {
        let src = read_anchor(README);
        let boot = src
            .find("## Boot it")
            .expect("README lost its Boot it section");
        let section = &src[boot..];
        let end = section.find("\n## ").map(|i| &section[..i]).unwrap_or(section);
        for token in [
            "tools/run-userland-tcg.sh",
            "docs/QUICKSTART.md",
            "veridian>",
        ] {
            assert!(
                end.contains(token),
                "README Boot section does not resolve {token}"
            );
        }
        // What the OS IS — one honest line, no marketing.
        assert!(
            src.contains("capability-based microkernel"),
            "README lost the capability-microkernel line"
        );
    }
}
