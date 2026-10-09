//! Track U.7 (track-u/7-demos): the demo suite + the composition
//! manifest — the userland surface as one declared image.
//!
//! What the pins prove without booting:
//!
//!   * the manifest is a real declared roster: `manifest/userland.toml`
//!     parses under the restricted-TOML grammar it documents
//!     (`schema = "userland-1"`, `[[member]]` tables of string-valued
//!     keys only — no serde anywhere near a domain; the parser is the
//!     host tool `tools/manifest.py`), declares every expected member
//!     (init + the six services + the six programs), and binds every
//!     `program` member's `run` operand to its `user-<run>.elf`
//!     staging name (M-U-1a's operand bound made declarative);
//!   * the three new demo programs are real workspace members —
//!     `user/fetch`, `user/ask`, `user/bench` are all listed in the
//!     root members table with their own crates on `userland_rt` +
//!     `veridian-shared` + `libveridian`;
//!   * each demo is a correct spawned program: `domain_entry!()`,
//!     the `DDENV_MAP_VADDR` rdi/arg0 arm, `corroborate_ddenv_zero`,
//!     and a clean `SYS_PROCESS_EXIT` — and each carries its lane's
//!     wire legs (fetch: D3_VFS OPEN/READ/NEXT/CLOSE with the
//!     `[FETCH] ns=` provenance marker; ask: ASSIST HELLO/PROMPT/NEXT/
//!     CLOSE with `[ASK] emitted=`; bench: a bounded loop with
//!     `[BENCH] iters=` + `done`);
//!   * `tools/run-userland-tcg.sh` is manifest-driven (the tar member
//!     list is `manifest.py members`' output, not a hardcoded list),
//!     scripts the full surface (banner → help → ls → cat → the three
//!     runs → ps → write → typed refusals → quit), and asserts the
//!     demo chains' order — including the `cmd=run → [FETCH] alive →
//!     exit → [ASK] alive → exit → [BENCH] alive` sequencing edges.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const MANIFEST: &str = "manifest/userland.toml";
    const PARSER: &str = "tools/manifest.py";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const WORKSPACE: &str = "Cargo.toml";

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

    /// Minimal `[[member]]` table parse — the same restricted grammar
    /// `tools/manifest.py` enforces, re-expressed host-side so the
    /// roster claim is pinned in the suite, not just in the runner.
    /// Returns one `(name, kind, elf, run)` per member.
    fn parse_manifest(src: &str) -> Vec<(String, String, String, String)> {
        let mut members = Vec::new();
        let mut name = String::new();
        let mut kind = String::new();
        let mut elf = String::new();
        let mut run = String::new();
        let mut in_member = false;
        let mut saw_schema = false;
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
            let key = key.trim();
            let value = value.trim();
            assert!(
                value.len() >= 2 && value.starts_with('"') && value.ends_with('"'),
                "manifest value for {key:?} is not a string: {value:?}"
            );
            let value = &value[1..value.len() - 1];
            if !in_member {
                assert_eq!(key, "schema", "top-level key must be schema");
                assert_eq!(value, "userland-1");
                saw_schema = true;
                continue;
            }
            match key {
                "name" => name = value.to_string(),
                "kind" => kind = value.to_string(),
                "elf" => elf = value.to_string(),
                "run" => run = value.to_string(),
                "package" | "features" | "optional" | "note" => {}
                other => panic!("unrecognised member key {other:?}"),
            }
        }
        if in_member {
            members.push((name, kind, elf, run));
        }
        assert!(saw_schema, "manifest is missing schema = \"userland-1\"");
        members
    }

    /// The manifest parses under its documented grammar and declares
    /// the complete expected roster — every service the boot spawns
    /// and every program the pm door can RUN.
    #[test]
    fn u7_manifest_parses_and_declares_roster() {
        let src = read_anchor(MANIFEST);
        let members = parse_manifest(&src);
        let expected = [
            ("init", "init"),
            ("registry", "service"),
            ("virtio_blk_driver", "service"),
            ("vfs_server", "service"),
            ("tmpfs", "service"),
            ("console", "service"),
            ("shell", "service"),
            ("assistant", "service"),
            ("hello", "program"),
            ("bye", "program"),
            ("filereader", "program"),
            ("fetch", "program"),
            ("ask", "program"),
            ("bench", "program"),
        ];
        for (name, kind) in expected {
            let m = members
                .iter()
                .find(|(n, _, _, _)| n == name)
                .unwrap_or_else(|| panic!("manifest member {name:?} not declared"));
            assert_eq!(m.1, kind, "member {name:?} has kind {:?}, expected {kind:?}", m.1);
        }
        // M-U-1a declaratively bound: every program's elf is
        // `user-<run>.elf`; every service stages as a tar member name.
        for (name, kind, elf, run) in &members {
            match kind.as_str() {
                "program" => {
                    assert!(!run.is_empty(), "program {name:?} needs a run operand");
                    assert_eq!(
                        elf,
                        &format!("user-{run}.elf"),
                        "program {name:?}: elf must be user-<run>.elf"
                    );
                }
                "service" => assert!(
                    elf.ends_with(".elf") && !elf.contains('/'),
                    "service {name:?} must stage as an initramfs member name"
                ),
                "init" => assert!(
                    elf.contains('/'),
                    "init member stages at an ESP path, not a tar member"
                ),
                other => panic!("member {name:?}: bad kind {other:?}"),
            }
        }
        // No duplicate staging names — a colliding elf would shadow a
        // member in the tar.
        let mut elfs: Vec<&str> = members.iter().map(|m| m.2.as_str()).collect();
        elfs.sort();
        for pair in elfs.windows(2) {
            assert_ne!(pair[0], pair[1], "duplicate staged elf {:?}", pair[0]);
        }
    }

    /// The three demos are workspace members with real crates on the
    /// spawned-program runtime stack.
    #[test]
    fn u7_demo_crates_are_workspace_members() {
        let ws = flat(&read_anchor(WORKSPACE));
        for dir in ["user/fetch", "user/ask", "user/bench"] {
            assert!(
                ws.contains(&format!("\"{dir}\"")),
                "workspace Cargo.toml does not list {dir}"
            );
        }
        for (dir, pkg) in [
            ("user/fetch", "fetch"),
            ("user/ask", "ask"),
            ("user/bench", "bench"),
        ] {
            let toml = read_anchor(&format!("{dir}/Cargo.toml"));
            let f = flat(&toml);
            assert!(
                f.contains(&format!("name=\"{pkg}\"")),
                "{dir}: package name must be {pkg:?} (staged as user-{pkg}.elf)"
            );
            for dep in ["userland_rt", "veridian-shared", "libveridian"] {
                assert!(f.contains(dep), "{dir}: missing dependency {dep}");
            }
        }
    }

    /// Each demo is a correct spawned program: the domain arm, the
    /// DDENV corroboration, the exit path — plus its wire legs.
    #[test]
    fn u7_demo_program_shape() {
        for (dir, marker) in [
            ("user/fetch", "[FETCH]"),
            ("user/ask", "[ASK]"),
            ("user/bench", "[BENCH]"),
        ] {
            let src = read_anchor(&format!("{dir}/src/main.rs"));
            let f = flat(&src);
            for token in [
                "#![no_std]",
                "#![no_main]",
                "domain_entry!()",
                "DDENV_MAP_VADDR",
                "corroborate_ddenv_zero",
                "process_exit()",
                "panic_handler",
            ] {
                assert!(f.contains(token), "{dir}: missing spawned-program surface {token}");
            }
            assert!(
                f.contains(&format!("\"{marker}exit\\n\"")),
                "{dir}: missing the clean-exit marker {marker} exit"
            );
        }
        // fetch: a D3_VFS read client — OPEN/READ/NEXT-pull/CLOSE with
        // the provenance marker ahead of the content.
        let fetch = flat(&read_anchor("user/fetch/src/main.rs"));
        for token in [
            "D3_VFS_HELLO",
            "D3_VFS_OPEN",
            "D3_VFS_READ",
            "D3_OP_NEXT",
            "D3_VFS_CLOSE",
            "lookup_service",
        ] {
            assert!(fetch.contains(token), "fetch: missing wire leg {token}");
        }
        assert_in_order(
            &fetch,
            &["[FETCH]", "ns=", "path=", "bytes=", "[FETCH]", "done\\n\""],
        );
        // ask: an ASSIST client — HELLO → turn → CLOSE. Since G.14
        // the turn legs (PROMPT send, the bounded NEXT pull, the
        // lapsed-prompt settle machinery) live in the shared
        // `toolcall::assist_turn` path every client rides — the
        // demo's own main.rs keeps the session frame.
        let ask = flat(&read_anchor("user/ask/src/main.rs"));
        for token in [
            "ASSIST_OP_HELLO",
            "ASSIST_OP_CLOSE",
            "assist_reply_split",
            "toolcall::assist_turn(ep,sid,",
        ] {
            assert!(ask.contains(token), "ask: missing wire leg {token}");
        }
        // The moved legs still exist verbatim — in the shared turn.
        let urt = flat(&read_anchor("userland_rt/src/toolcall.rs"));
        for token in [
            "ASSIST_OP_PROMPT",
            "ASSIST_OP_NEXT",
            "ASK_SETTLE_SPINS",
            "ASK_STALE_MAX",
        ] {
            assert!(urt.contains(token), "toolcall: missing wire leg {token}");
        }
        assert!(ask.contains("[ASK]emitted=\""), "ask: missing the emitted marker");
        // bench: bounded deterministic loop — the declared iters + a
        // checksum print; TSC as information only.
        let bench = flat(&read_anchor("user/bench/src/main.rs"));
        for token in ["constITERS:u64", "kernel_pass", "rdtsc", "wrapping_mul"] {
            assert!(bench.contains(token), "bench: missing loop leg {token}");
        }
        assert_in_order(&bench, &["[BENCH]iters=", "[BENCH]done\\n\""]);
    }

    /// The runner is manifest-driven, scripts the whole userland
    /// surface in order, and pins the demo marker chains — this file
    /// is the quickstart's spine.
    #[test]
    fn u7_runner_is_manifest_driven_and_order_pinned() {
        let src = read_anchor(RUNNER);
        let f = flat(&src);
        // Re-aim (w25-manifest-fleet): the selected manifest reader now
        // lives in the shared preflight; pin the actual delegation.
        assert!(
            src.contains("source \"$project_root/tools/manifest-roster.sh\""),
            "runner does not source the shared manifest reader"
        );
        assert!(
            f.contains("manifest_roster_read\"$project_root\"\"$invocation_dir\"\"$manifest_path\"||exit1"),
            "runner does not pass its selected profile to preflight"
        );
        let preflight = read_anchor("tools/manifest-roster.sh");
        assert!(
            preflight.contains("python3 \"$manifest_tool\" members --manifest \"$selected_path\""),
            "preflight does not read the selected manifest members"
        );
        assert!(
            !f.contains("formemberinvirtio_blk_drivervfs_server"),
            "runner still carries a hardcoded member list"
        );
        // The scripted session: every surface command in order.
        assert_in_order(
            &f,
            &[
                "printf'help\\n'",
                "printf'ls\\n'",
                "printf'cathello.txt\\n'",
                "printf'runfetch\\n'",
                "printf'runask\\n'",
                "printf'runbench\\n'",
                "printf'ps\\n'",
                "printf'writetmp:hello.tmp",
                "printf'writeblk:ro.tmp",
                "printf'runmissing\\n'",
                "printf'quit\\n'",
            ],
        );
        // The demo chains assert order end-to-end: alive → corroborate
        // → wire marker → exit.
        for (chain, markers) in [
            (
                "CHAIN_D1",
                vec!["[FETCH]alive", "domain-armcorroborated", "ns=vfs", "[FETCH]done", "[FETCH]exit"],
            ),
            (
                "CHAIN_D2",
                vec!["[ASK]alive", "domain-armcorroborated", "[ASK]sid=", "[ASK]emitted=", "[ASK]exit"],
            ),
            (
                "CHAIN_D3",
                vec!["[BENCH]alive", "domain-armcorroborated", "[BENCH]iters=", "[BENCH]done", "[BENCH]exit"],
            ),
        ] {
            let start = f
                .find(&format!("{chain}=("))
                .unwrap_or_else(|| panic!("runner is missing {chain}"));
            let rest = &f[start..];
            let end = rest.find(')').expect("unterminated chain array");
            assert_in_order(&rest[..end], &markers);
        }
        // The run sequencing edges: fetch → ask → bench in injected
        // order, each exit observed before the next RUN.
        assert_in_order(
            &f,
            &[
                "[SHELL]cmd=run|[FETCH]alive",
                "[FETCH]exit|[ASK]alive",
                "[ASK]exit|[BENCH]alive",
            ],
        );
        // The designed exit is the timeout — never a silent pass.
        assert!(f.contains("124"), "runner lost the timeout-124 designed exit");
    }

    /// The manifest parser lives host-side and carries the same
    /// expected roster — no domain ever parses the manifest.
    #[test]
    fn u7_parser_is_host_side() {
        let src = read_anchor(PARSER);
        assert!(src.contains("userland-1"), "parser lost the schema pin");
        assert!(src.contains("def parse"), "parser lost its parse entry");
        for name in ["fetch", "ask", "bench", "filereader", "hello", "bye"] {
            assert!(
                src.contains(&format!("\"{name}\"")),
                "parser's expected roster is missing {name}"
            );
        }
        // The parser must never grow a serde/TOML dependency — the
        // grammar is deliberately hand-parseable.
        let f = flat(&src);
        assert!(!f.contains("importtomllib"), "parser grew a tomllib dependency");
        assert!(!f.contains("importtoml"), "parser grew a toml dependency");
        assert!(!f.contains("importserde"), "a manifest consumer pulled serde");
        assert!(!f.contains("useserde"), "a manifest consumer pulled serde");
    }
}
