//! CORRECTIVE leg -- lane `corr-e2e-svc3` closing `F-E2E-SVC-3`
//! ("post-claim IRQ4 never delivers (platform regression)"), minted
//! by `docs/tracku/E2E_USERLAND_SERVICES.md` at PR #895 and carried
//! `| fix lane pending | OPEN |` in `docs/tracku/AUDIT_FINDINGS.md`.
//! This lane branched off the `wave1-integration` tip `a653081bc`.
//!
//! Root cause (a false dead-cap verdict, not cap-tree death):
//! `cap_still_live` -- the verdict F-EXPIRQ-REV-2's
//! `reap_dead_bound_interrupts` consults on the binding's handler --
//! is `CapabilitySpace::cap_usable`, whose object leg ran through
//! `slot_matches_handle(cap_type, object_handle)`: a registry-slot
//! matcher whose `None` arm refuses every non-registry `CapType`
//! (`Interrupt`, `IoPort`, `VSpace`, `Policy`, `Authority`,
//! `VirtioDevice`, `Null`). The IrqHandler the IRQ doors mint is a
//! `CapType::Interrupt` singleton (its "object" is the packed line
//! range -- no registry slot exists to match), so every bound
//! handler was born dead to the reap: the first `SYS_CNODE_REVOKE`
//! post-bind (pm's `PROBE_SLOT` cleanup inside the delegation
//! window) reaped the armed IRQ4 binding and masked the line.
//! `irq4 fired`/`rx drained`/`read byte` never delivered; the
//! evidence client's unbounded READ poll then held the console door
//! epoch, every later `CONSOLE_OP_HELLO` answered `reason=busy`
//! ~400k times, and `veridian> ` never reached the wire. Latent
//! since REV-01: every prior `cap_usable`/`slot_matches_handle`
//! caller is registry-typed or registry-rooted, so the `None =>
//! false` arm never fired until the reap's handler consult.
//!
//! Heal: `cap_usable`'s object leg is `cap_names_live_object(cap)`
//! -- `registry_table() == None` caps are live iff
//! `object_gen == GEN_NONE` (the stamp `Capability::new` always
//! produces); its registry arms are identical to
//! `slot_matches_handle`'s `matches` per table, and it is the
//! predicate `lookup_slot_cap_coords`'s live-object arm already
//! uses. Companion heals in the same wedge: shell's `stage_span`
//! extends one slot `1340..1434` -> `1340..1435` (the e2e-svc wave's
//! shared/libveridian growth carried shell's demand to 95 = 90
//! PT_LOAD + 4 stack + DDENV, one page past the declared span --
//! `staging demand 95 exceeds declared span` refused the spawn
//! outright); `tools/run-userland-tcg.sh` restores `nxt` (the
//! inject chain calls it ~40x but the merged script never defined
//! it -- bash aborted right after `help`) and seeds `w` (the
//! `wait pid=` verdict counter was unbound at the first sustained
//! leg, truncating every post-`help` iteration under `set -u`).
//!
//! Pinned here: the defect-literal re-derivation (the healed
//! literals + the surrounding mechanism), the lane window's exact
//! scope, the records surfaces, and the live census cells.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_e2e_svc3.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "3d944516e";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`a653081bc`, the PR #895
    /// e2e-userland-services merge that minted the finding).
    const LANE_FORK: &str = "a653081bc";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const RUNNER: &str = "tools/run-userland-tcg.sh";
    const DEFECT_PIN: &str = "kernel/tests/r01a-host/src/r_e2e_userland_services.rs";
    const DEFECT_DOC: &str = "docs/tracku/E2E_USERLAND_SERVICES.md";
    const CORR_DOC: &str = "docs/tracku/CORR_E2E_SVC3.md";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-e2e-svc3.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-e2e-svc3";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-e2e-svc3";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-e2e-svc3";
    /// Frozen pins of the cap/irq needle family -- byte-verbatim
    /// inside the lane window (zero needle drift: no pin names the
    /// removed `slot_matches_handle(cap.cap_type, ...)` call leg or
    /// `limit: 1434`).
    const FROZEN_PINS: &[&str] = &[
        DEFECT_PIN,
        "kernel/tests/r01a-host/src/r20_f20_2.rs",
        "kernel/tests/r01a-host/src/r24_8a.rs",
        "kernel/tests/r01a-host/src/r26_9.rs",
        "kernel/tests/r01a-host/src/r_class2_corr.rs",
        "kernel/tests/r01a-host/src/r_class_audit1.rs",
        "kernel/tests/r01a-host/src/r_class_audit2.rs",
        "kernel/tests/r01a-host/src/r_class_rev1.rs",
        "kernel/tests/r01a-host/src/r_cnode_rev1.rs",
        "kernel/tests/r01a-host/src/r_corr_w25_fix_cap_lifecycle_rev.rs",
        "kernel/tests/r01a-host/src/r_door_3_l1.rs",
        "kernel/tests/r01a-host/src/r_e2e_platform.rs",
        "kernel/tests/r01a-host/src/r_e2e_vfs_storage.rs",
        "kernel/tests/r01a-host/src/r_fix_w25_cap_lifecycle.rs",
        "kernel/tests/r01a-host/src/r_ipc_fase1.rs",
        "kernel/tests/r01a-host/src/r_plat_rev1.rs",
    ];

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file
    /// is non-empty and lacks a trailing newline -- the dir_loc
    /// recipe the frozen pins assert (`test.rs` edge included).
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX when absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base a b` -- the frozen window's durable
    /// base-consistency anchor.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The substring of `text` from `start` to `end` (both markers).
    fn region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text
            .find(start)
            .unwrap_or_else(|| panic!("{start} missing"));
        let b = text[a..]
            .find(end)
            .map(|i| a + i)
            .unwrap_or_else(|| panic!("{end} missing"));
        &text[a..b]
    }

    /// The healed literals -- the defect's own words, re-derived.
    /// `cap_usable` consults `cap_names_live_object` (never
    /// `slot_matches_handle`) for the object leg; shell's stage
    /// band admits the measured 95-page demand; the runner's `nxt`
    /// helper and `w` seed exist so the scripted session runs to
    /// the prompt.
    #[test]
    fn healed_literal_rederivation() {
        let space = read_anchor(SPACE_RS);
        let loader = read_anchor(LOADER_RS);
        let runner = read_anchor(RUNNER);

        // The heal literal: cap_usable's object leg is the
        // canonical live-object predicate -- edge-validity leg
        // verbatim.
        let usable = region(&space, "pub(crate) fn cap_usable", "insert_cap_slot");
        assert!(usable.contains("self.cap_names_live_object(cap) && Self::cap_edge_valid(cap)"));
        assert!(!usable.contains("self.slot_matches_handle(cap.cap_type, cap.object_handle())"));
        assert!(space.contains("Re-aim (corr-e2e-svc3)"));

        // The stage band admits the measured demand.
        assert!(loader.contains("limit: 1445,")); /* Re-aim (architect batch7): 1435 -> 1445, merged shell demand 96 */
        assert!(!loader.contains("limit: 1434,"));
        assert!(loader.contains("Re-aim (corr-e2e-svc3)"));

        // The runner's inject machinery is defined: `nxt` (the
        // auto-incremented reprompt helper) and the `w` seed.
        assert!(runner.contains("nxt() { nxt_n=$((nxt_n + 1)); next_prompt \"$nxt_n\"; }"));
        assert!(runner.contains("nxt_n=1"));
        assert!(runner.contains("w=$(grep -acF 'wait pid=' \"$iter_log\""));
        assert!(runner.contains("Re-aim (corr-e2e-svc3)"));

        // The sustained legs precede the epoch's honest close: a
        // single `quit` survives, at the post-storm close, and the
        // parked markers ride it.
        assert_eq!(runner.matches("printf 'quit\\n' >&8").count(), 1);
        assert!(runner.contains("sustained legs"));
        assert!(runner.contains("wait_marker \"$iter_log\" \"[SHELL] parked\""));
        assert!(pos(&runner, "sustained legs") < pos(&runner, "post-storm park"));
    }

    /// The mechanisms each heal feeds stay verbatim: the
    /// non-registry live-object arm, the edge-validity pair, the
    /// registry matcher (kept for its own callers), the domain
    /// spec's own anchors, and the runner's receipt machinery.
    #[test]
    fn healed_mechanism_rederivation() {
        let space = read_anchor(SPACE_RS);
        let loader = read_anchor(LOADER_RS);
        let runner = read_anchor(RUNNER);

        // cap_names_live_object's own arms are verbatim -- the
        // `None => object_gen == GEN_NONE` verdict the heal now
        // consults for non-registry caps.
        let cnlo = region(&space, "fn cap_names_live_object", "/// allocated yet");
        assert!(cnlo.contains("None => cap.object_gen == GEN_NONE"));
        // cap_edge_valid's own pair is verbatim (the CDT edge leg
        // the heal keeps).
        assert!(space.contains("fn cap_edge_valid(cap: &Capability) -> bool"));
        assert!(space.contains("fn cap_edge_valid_with("));
        // slot_matches_handle still stands for its explicit-typed
        // callers -- the heal re-points the use site, never the
        // matcher.
        assert!(space.contains("fn slot_matches_handle("));
        // The binding-family helpers the reap consumes are
        // verbatim.
        assert!(space.contains("pub(crate) fn cap_usable(&self, cap: &Capability) -> bool"));

        // The domain spec's anchors around the re-banded span are
        // verbatim.
        assert!(loader.contains("anchor_base: 943,"));
        assert!(loader.contains("stage_span: SlotSpan {"));
        assert!(loader.contains("base: 1340,"));
        assert!(loader.contains("grant_untyped: true,"));

        // The runner's receipt machinery is verbatim: the prompt
        // counter, the reprompt helper, the verdict counter and
        // the door-receipt needles.
        for needle in [
            "next_prompt() {",
            "wait_count() {",
            "cmd_count() {",
            "e2e_send() {",
            "veridian> ",
            "wait pid=",
            "bands used=4/4",
            "U3WIRE",
        ] {
            assert!(runner.contains(needle), "runner lost `{needle}`");
        }
    }

    /// The lane window's exact scope: kernel/src delta is the one
    /// heal file; init/src the band extension; tools the runner;
    /// kernel/tests only lib.rs admits + this pin; docs/tracku the
    /// three records files.
    #[test]
    fn heal_scope_diff() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(ksrc, [SPACE_RS], "kernel/src delta outside space.rs");
        let mut isrc = diff_names(LANE_FORK, &["init/src"]);
        isrc.sort();
        assert_eq!(isrc, [LOADER_RS], "init/src delta outside loader.rs");
        let mut tsrc = diff_names(LANE_FORK, &["tools"]);
        tsrc.sort();
        assert_eq!(tsrc, [RUNNER], "tools delta outside the runner");
        let mut pins = diff_names(LANE_FORK, &["kernel/tests"]);
        pins.sort();
        assert_eq!(
            pins,
            [LIB_RS, SELF_RS],
            "kernel/tests delta outside admits + this pin"
        );
        let mut docs = diff_names(LANE_FORK, &["docs/tracku"]);
        docs.sort();
        assert_eq!(
            docs,
            [LEDGER, CORR_DOC, DEFECT_DOC],
            "docs/tracku delta outside the three records"
        );
        let mut top = diff_names(LANE_FORK, &[TRACKER, GITIGNORE]);
        top.sort();
        assert_eq!(top, [GITIGNORE, TRACKER], "top-level records delta drifted");
        // Every added non-comment line inside the heal files must
        // be heal-family: the re-pointed predicate call, the band
        // literal, the restored helpers, or a continuation of
        // those same lines.
        let heal_line = |t: &str| -> bool {
            t.starts_with("self.cap_names_live_object")
                || t.starts_with("limit:")
                || t.starts_with("nxt")
                || t.starts_with("w=")
                || t.starts_with("w=$(")
        };
        for file in [SPACE_RS, LOADER_RS, RUNNER] {
            let diff = git(&[
                "diff",
                "--unified=0",
                &format!("{LANE_FORK}..{LANE_HEAD}"),
                "--",
                file,
            ]);
            for l in diff.lines() {
                if l.starts_with('+') && !l.starts_with("+++") {
                    let t = l[1..].trim();
                    if !t.is_empty() && !t.starts_with("//") && !t.starts_with('#') {
                        assert!(heal_line(t), "added non-heal line in {file}: {t}");
                    }
                }
            }
        }
    }

    /// The frozen lane window: zero edits to every frozen needle
    /// file and this lane's Re-aim tag appears in none of them.
    #[test]
    fn frozen_surfaces_verbatim() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        for &frozen in FROZEN_PINS {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
            let body = read_anchor(frozen);
            assert!(
                !body.contains(&format!("Re-aim ({MARK})")),
                "{frozen} carries this lane's re-aim tag"
            );
        }
        // The defect-minting pin still arms its own healed literals
        // (the SVC-1/2 closure surface -- never weakened).
        let dp = read_anchor(DEFECT_PIN);
        for needle in [
            "ipc_deadline_after(budget_us: u64) -> u64",
            "irq_line_still_bound(irq: u16) -> bool",
            "F-E2E-SVC-3",
        ] {
            assert!(dp.contains(needle), "defect pin lost `{needle}`");
        }
    }

    /// The `| F-E2E-SVC-3 |` ledger row carries this lane's
    /// assignee cell and flips to `MERGED` -- the row id and
    /// severity cell are verbatim.
    #[test]
    fn ledger_row_wants() {
        let ledger = read_anchor(LEDGER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| F-E2E-SVC-3 |"))
            .expect("F-E2E-SVC-3 row missing");
        assert!(
            row.contains(&format!("| {MARK} |")),
            "F-E2E-SVC-3 row missing the corr assignee: {row}"
        );
        assert!(row.contains("MERGED"), "F-E2E-SVC-3 row not MERGED: {row}");
        assert!(row.is_ascii(), "non-ASCII F-E2E-SVC-3 row: {row}");
        assert!(
            row.contains("| m |"),
            "F-E2E-SVC-3 severity cell drifted: {row}"
        );
    }

    /// The defect doc carries the in-place status flip (the doc's
    /// own convention: findings-table status cells flip, like
    /// F-E2E-SVC-1/2 before it) plus the corrective detail section;
    /// the frozen evidence-trail text stays verbatim and the
    /// ledger delta is exactly the one row flip.
    #[test]
    fn defect_doc_detail() {
        let doc = read_anchor(DEFECT_DOC);
        assert!(
            doc.contains("| F-E2E-SVC-3 | HEALED |"),
            "findings row not flipped to HEALED"
        );
        assert!(
            doc.contains("### F-E2E-SVC-3 detail (corr-e2e-svc3 heal)"),
            "corrective detail section absent"
        );
        let detail = &doc[pos(&doc, "### F-E2E-SVC-3 detail (corr-e2e-svc3 heal)")..];
        for needle in [
            "cap_usable",
            "cap_names_live_object",
            "slot_matches_handle",
            "Interrupt",
            "stage_span",
            "nxt",
        ] {
            assert!(detail.contains(needle), "detail missing {needle}");
        }
        // The frozen findings text stays verbatim: the trail and
        // the SVC-1/2 detail sections still stand.
        for needle in [
            "### F-E2E-SVC-1 detail",
            "### F-E2E-SVC-2 detail",
            "### F-E2E-SVC-3 evidence trail (HEALED)",
            "reason=busy",
            "irq4 fired",
        ] {
            assert!(doc.contains(needle), "defect doc lost {needle}");
        }
        // The ledger delta is the one row flip, nothing else.
        let led = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            LEDGER,
        ]);
        let removed = led
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let added = led
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        assert_eq!(
            (removed, added),
            (1, 1),
            "ledger delta beyond the F-E2E-SVC-3 row flip"
        );
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-pin sites across the suite, `dir_loc` kernel/src +
    /// init/src -- all re-derived at the lane head (this lane adds
    /// one row, one decl, zero defect sites of its own (the needle
    /// is assembled), and the heal's +N comment lines inside
    /// kernel/src + init/src).
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(rows, 1_307 /* Re-aim (lane8): 1_306 -> 1_307 */, "TRACK-U row census drifted"); /* Re-aim (corr-e2e-svc3 + merge-corr-e2e-svc3 integrator): +1 this lane's END row, +2 successor END rows (e2e-shell-lifecycle, e2e-lifecycle-soak) */
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(decls, 1_530 /* Re-aim (lane8): 1_521 -> 1_530 */, "lib.rs decl census drifted"); /* Re-aim (corr-e2e-svc3 + merge-corr-e2e-svc3 integrator): +1 r_corr_e2e_svc3 END decl, +2 successor END decls */
        let mut sites = 0usize;
        let mut stack = vec![anchor_path("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = std::fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body)
                        .matches(concat!("fn ", "defect_"))
                        .count();
                }
            }
        }
        let mine = read_anchor(SELF_RS)
            .matches(concat!("fn ", "defect_"))
            .count();
        assert_eq!(sites, 1_728 + mine, "defect-site census drifted"); /* Re-aim (corr-e2e-svc3): live 1_728 at lane head -- the needle is built indirectly so this pin adds zero occurrences */
        assert_eq!(dir_loc("kernel/src"), 177_554 /* Re-aim (lane8): 176_296 -> 177_554 */, "kernel/src dir_loc drifted");
        /* Re-aim (corr-e2e-svc3 + merge-corr-e2e-svc3 integrator): live 176_296 at merged tip (lane head 176_249, +47 successor-merge drift) */
        assert_eq!(dir_loc("init/src"), 7_694 /* Re-aim (lane8): 7_635 -> 7_694 */, "init/src dir_loc drifted");
        /* Re-aim (corr-e2e-svc3): live 7_635 at lane head (+5 provenance block) */
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, sorted ROWS,
    /// END decl + successor_admits hatch), corr doc + sidecar
    /// present, .gitignore negations, gate evidence files, and
    /// ASCII on every authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        assert!(
            corr_row.contains("cap_usable"),
            "corr row does not name the healed site"
        );
        // END-appended chronologically: the corr row lands after
        // the defect-minting lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |"))
                > line_idx(&ledger, "| e2e-userland-services |"),
            "corr row not END-appended after the defect lane's row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_e2e_svc3;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_e2e_svc3;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_e2e_svc3\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat: r_corr_deep_audit2 < r_corr_e2e_svc3
        // < r_corr_echo_gate_defaults.
        let mine_idx = line_idx(&lib, "\"r_corr_e2e_svc3\"");
        let prev = line_idx(&lib, "\"r_corr_deep_audit2\"");
        let next = line_idx(&lib, "\"r_corr_echo_gate_defaults\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Sorted ROWS seat: | corr-deep-audit-2 | < | corr-e2e-svc3 |
        // < | corr-echo-gate-defaults |.
        let prev_row = line_idx(&lib, "\"| corr-deep-audit-2 |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        let next_row = line_idx(&lib, "\"| corr-echo-gate-defaults |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in [
            "F-E2E-SVC-3",
            "cap_usable",
            "cap_names_live_object",
            "stage_span",
            "veridian> ",
        ] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored
        // (TRACKER/LIB/runner/loader carry pre-existing non-ASCII
        // bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_e2e_svc3") || l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.contains("F-E2E-SVC-3") && l.contains(ROW))
        {
            assert!(line.is_ascii(), "non-ASCII F-E2E-SVC-3 row in ledger");
        }
        for line in read_anchor(SPACE_RS)
            .lines()
            .filter(|l| l.contains("cap_names_live_object(cap) && Self::cap_edge_valid"))
        {
            assert!(line.is_ascii(), "non-ASCII heal line in space.rs");
        }
        for line in read_anchor(LOADER_RS)
            .lines()
            .filter(|l| l.contains("limit: 1445")) /* Re-aim (architect batch7) */
        {
            assert!(line.is_ascii(), "non-ASCII band line in loader.rs");
        }
        for line in read_anchor(RUNNER)
            .lines()
            .filter(|l| l.contains("corr-e2e-svc3") || l.starts_with("nxt() {"))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in runner");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-e2e-svc3/**/*.{log,txt}",
            "!kernel/logs/corr-e2e-svc3/**/*.log",
            "!kernel/logs/corr-e2e-svc3/**/*.txt",
            "!kernel/logs/solo-integration/corr-e2e-svc3.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
