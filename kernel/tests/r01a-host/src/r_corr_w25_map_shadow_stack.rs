//! CORRECTIVE leg -- lane `corr-w25-map-shadow-stack` closing
//! the findings of the hostile review `rev-w25-map-shadow-stack`
//! (verdict REVISE -- 1C/1M/1m/1nn, report
//! `docs/tracku/reviews/w25-map-shadow-stack.md`; the review
//! merged at `27221cdce`; this lane branched off the
//! `origin/wave1/integration` tip `639cc995c`). The four
//! `defect_{C,M,m,n}_w25hs_rev{1..4}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_map_shadow_stack.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file, zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-map-shadow-stack)` section closes the report),
//! and zero edits to the rev evidence dir.
//!
//! Findings + closures:
//!  F-W25HS-REV-1 (C) -- the merge resolution dropped four
//!      closing braces at the w25cs_arm -> w25hs_arm graft
//!      boundary and `vmm_smoke` did not compile at `af1ce624a`:
//!      CLOSED integrator-side -- the chronological-union merge
//!      of `feat/w25-fchmodat2` (`cefc5ce29`, integrated at
//!      `dbf9a2e00`) restored the four closes verbatim, and the
//!      integrator re-scoped this pin's born-broken needle to
//!      the three closes (`d1c2f67ca`). Re-verified live: both
//!      tails sit verbatim in linux_leg.rs and `cargo check -p
//!      vmm_smoke --target x86_64-unknown-none` is clean
//!      (receipt kernel/logs/corr-w25-map-shadow-stack/
//!      cargo-check-vmm_smoke.txt).
//!  F-W25HS-REV-2 (M) -- the stage_span clause's "re-measured
//!      on this merged tree" record was falsified (BASELINE sha
//!      9391fc60.. = the merge-base ELF, GRAFTED sha 78c8243b../
//!      LOAD3 0xafb0 -> 0xb0c0 = the lane-tip ELF): CLOSED --
//!      the w25hs clause in init/src/loader.rs's mega-line now
//!      records the true four-way boundary (BASELINE =
//!      af1ce624a^1 sha 1ed43aca.., GRAFTED = healed-union
//!      sha 892f947e.., LOAD3 0xafe0 -> 0xb0f0, 191 -> 192
//!      PT_LOAD, demand 210 -> 211, band 3840..4096 holds with
//!      45 slots) plus the honest-provenance disclosure naming
//!      which tree each earlier sha came from.
//!  F-W25HS-REV-3 (m) -- the pack script's header narrated the
//!      corr-w25-restart-syscall persona (nr 219 door,
//!      restart_block): CLOSED -- the header now describes the
//!      w25hs persona (the nr 453 refusal ladder, the token
//!      arithmetic, the store-policy legs, the munmap
//!      teardown, the forked-child read); zero restart-persona
//!      literals remain.
//!  F-W25HS-REV-4 (nn) -- `unm` printed `rc=0 ok=1` under the
//!      eno family where no munmap ran: CLOSED -- the unm block
//!      carries the same `sk=eno` sentinel branch its siblings
//!      wrf/mpw/frk carry (persona compile receipt
//!      kernel/logs/corr-w25-map-shadow-stack/persona-gcc.txt).
//!
//! Scope: production heals --
//! init/src/loader.rs (the w25hs clause rewritten in place
//! inside the stage_span mega-line comment chain; the armed
//! `limit:` field stays ONE line, untouched),
//! tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh
//! (header comment only) and
//! tools/linux-guest/src/w25-map-shadow-stack-init.c (the unm
//! block only) -- plus the corr record surfaces (corr doc,
//! this pin, corr sidecar, TRACK-U END row, lib.rs admits,
//! .gitignore negations, the append-only review addendum,
//! kernel/logs/corr-w25-map-shadow-stack/ evidence). ZERO
//! kernel/src/shared/libveridian/pm/vmm_smoke bytes; zero
//! edits to the review pin, the review doc's findings, the
//! review sidecar, and the review evidence.
//!
//! Corr doc `docs/tracku/CORR_W25_MAP_SHADOW_STACK.md`;
//! sidecar `kernel/logs/solo-integration/
//! corr-w25-map-shadow-stack.cmd.txt`; paired suite + gate
//! logs `kernel/logs/corr-w25-map-shadow-stack/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_map_shadow_stack.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_map_shadow_stack.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-map-shadow-stack.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MAP_SHADOW_STACK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-map-shadow-stack.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-map-shadow-stack-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh";
    const CARGO_CHECK: &str = "kernel/logs/corr-w25-map-shadow-stack/cargo-check-vmm_smoke.txt";
    const GCC_RECEIPT: &str = "kernel/logs/corr-w25-map-shadow-stack/persona-gcc.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-map-shadow-stack";
    const MARK: &str = "corr-w25-map-shadow-stack";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`639cc995c` -- corr-w25-cachestat's
    /// own re-aim on the rev-w25-fchmodat2 union). Frozen --
    /// not the live merge-base -- so later union grafts
    /// cannot re-enter the lane's own window.
    const BASE_SHA: &str = "639cc995cdc0f0d1877ca4e0c1196be6b20f5d94" /* heal-revert (integrator, AMBIENT_RED L956): b1cec22c6 -> 639cc995c -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only
    /// fixes sit above it by the standing convention (frozen
    /// by the "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "9996543743d9e20750658879da85a3f631454e11";
    /// Live merge-base cross-check: 639cc995c at dispatch;
    /// re-aimed to the merged integration tip `9dbfa5809`
    /// (corr-w25-fchmodat2 + rev-w25-mount-setattr unions
    /// grafted onto this lane) by the standing re-aim
    /// convention -- the frozen `BASE_SHA..LANE_HEAD` window
    /// is unchanged.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6"; /* heal (integrator, merge-base-drift): re-anchored to the live merge-base at the w25-heal-mechanical union fuse (P1 686bc6b02) */
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`;
    /// a `base` containing `..` is used as the full range.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git diff <base>..HEAD -- <path>` (full text).
    fn diff_text(base: &str, path: &str) -> String {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let out = Command::new("git")
            .args(["diff", range.as_str(), "--", path])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Payload lines of a diff hunk for one sign (`+`/`-`),
    /// file-headers excluded.
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `git show <base>:<path>`.
    fn git_show(base: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{base}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show failed for {path}");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Parse `key: value` inside a clause window.
    fn parse_field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The armed vmm_smoke stage_span, re-parsed live from the
    /// loader's mega-line (the integrator-frozen fence window).
    fn armed_span(loader: &str) -> (u64, u64) {
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        (parse_field(span, "base: "), parse_field(span, "limit: "))
    }

    /// The w25hs clause window inside the loader mega-line:
    /// `Re-aim (w25-map-shadow-stack` through its `*/`.
    fn w25hs_clause(loader: &str) -> String {
        let start = loader
            .find("Re-aim (w25-map-shadow-stack")
            .expect("w25hs clause missing");
        let end = loader[start..]
            .find("*/")
            .map(|o| start + o + 2)
            .unwrap_or(loader.len());
        loader[start..end].to_string()
    }

    /// Brace depth delta of a byte window (the w25hs_arm graft
    /// region carries no `{`/`}` inside string literals).
    fn brace_delta(win: &str) -> i64 {
        win.bytes()
            .map(|b| match b {
                b'{' => 1,
                b'}' => -1,
                _ => 0,
            })
            .sum()
    }

    // === F-W25HS-REV-1 -- the dropped closing braces
    //        (healed integrator-side at the fchmodat2 union;
    //        this lane verifies, not re-edits)

    /// The cs/hs tails restored verbatim at the graft
    /// boundary, both arms still grafted and bare-called at
    /// both uart drain sites, the w25hs_arm region's braces
    /// balanced, and this lane's own `cargo check -p
    /// vmm_smoke` receipt committed.
    #[test]
    fn corr_rev1_braces_healed_verified() {
        let leg = read_anchor(LEG_RS);
        // Premises: both arms still grafted.
        assert!(leg.contains("fn w25cs_arm(line: &str)"), "w25cs_arm moved");
        assert!(leg.contains("fn w25hs_arm(line: &str)"), "w25hs_arm moved");
        // The restored closes sit verbatim after each arm's
        // last counter update.
        for (tail, name) in [
            (
                "W25CS_CTRS[41].fetch_add(w25qc_dec_field(line, \" ch=\") as u8, Ordering::Relaxed);\n            }\n        }\n    }",
                "w25cs_arm tail",
            ),
            (
                "W25HS_CTRS[23].fetch_add(w25qc_dec_field(line, \" ch=\"), Ordering::Relaxed);\n            }\n        }\n    }",
                "w25hs_arm tail",
            ),
        ] {
            assert!(leg.contains(tail), "F-1 heal lost: {name}");
        }
        // The w25hs_arm body is brace-balanced through to the
        // next graft comment (the w25-fchmodat2 graft).
        let arm_at = leg.find("fn w25hs_arm(line: &str)").unwrap();
        let next_graft = leg[arm_at..]
            .find("// W25 (fchmodat2)")
            .map(|o| arm_at + o)
            .expect("fchmodat2 graft comment after w25hs_arm");
        assert_eq!(
            brace_delta(&leg[arm_at..next_graft]),
            0,
            "w25hs_arm region braces unbalanced"
        );
        // Both arms fire at both uart drain sites.
        assert_eq!(
            find(&leg, "w25hs_arm(uart.line("),
            2,
            "w25hs_arm not armed at both uart sites"
        );
        // This lane's own compile receipt: vmm_smoke checks
        // clean at the healed tip.
        let receipt = read_anchor(CARGO_CHECK);
        assert!(
            receipt.contains("cargo check -p vmm_smoke")
                && receipt.contains("Finished `dev` profile"),
            "cargo-check receipt missing the clean verdict"
        );
        assert!(
            !receipt.contains("error") && !receipt.contains("unclosed delimiter"),
            "cargo-check receipt carries a compile error"
        );
    }

    // === F-W25HS-REV-2 -- the falsified merged-tip record

    /// The w25hs clause now records the true merged-tip
    /// numbers (BASELINE af1ce624a^1 sha 1ed43aca.., GRAFTED
    /// healed-union sha 892f947e.., LOAD3 0xafe0 -> 0xb0f0,
    /// 191 -> 192 PT_LOAD, demand 210 -> 211, the armed
    /// 3840..4096 band holding with 45 slots) plus the
    /// honest-provenance disclosure attributing the earlier
    /// shas to the merge-base and lane-tip trees.
    #[test]
    fn corr_rev2_clause_true_measure() {
        let loader = read_anchor(LOADER_RS);
        let clause = w25hs_clause(&loader);
        for needle in [
            "892f947ec284a142d124678e04822680deded104a6683da80f174a222dc1bae8",
            "0xafe0 -> 0xb0f0",
            "1ed43acae26629301e65b779af61e5b978400a71ae330fdd768465a0a1c0598f",
            "162+18+12",
            "demand 211",
            "3840..4096",
            "PT_LOAD DELTA +1",
        ] {
            assert!(clause.contains(needle), "healed clause lacks {needle}");
        }
        // The provenance disclosure attributes the earlier
        // record to the trees it actually measured.
        for needle in ["merge-base", "lane-tip", "460aa7232", "9a38f3f1b"] {
            assert!(clause.contains(needle), "clause lacks provenance {needle}");
        }
        // The falsified "BASELINE sha 9391fc60" attribution is
        // gone -- 9391fc60 remains only as the disclosed
        // merge-base ELF inside the provenance sentence.
        let baseline_claim = clause
            .find("BASELINE")
            .map(|o| &clause[o..o + 260])
            .unwrap_or("");
        assert!(
            baseline_claim.contains("1ed43aca"),
            "BASELINE still records the merge-base sha"
        );
        // The armed span + armed limit are untouched.
        assert_eq!(armed_span(&loader), (3840, 4096), "armed span moved");
        assert_eq!(find(&loader, "limit: 4096,"), 1, "armed limit not singular");
    }

    // === F-W25HS-REV-3 -- the pack script's wrong persona

    /// The header comment narrates the w25hs persona (the
    /// nr-453 refusal ladder, token arithmetic, store-policy
    /// legs, munmap teardown, forked-child read) and no
    /// restart-syscall literal survives anywhere in the
    /// script; the pack wiring is unchanged (init source name,
    /// newc cpio, w25hs banner).
    #[test]
    fn corr_rev3_pack_narrates_w25hs() {
        let sh = read_anchor(PACK_SH);
        // The defect literals are gone from the whole file.
        for falsified in [
            "restart_block",
            "nr 219",
            "restart-syscall",
            "SA_RESTART",
            "ERESTARTNOHAND",
            "nanosleep",
            "-EINTR",
        ] {
            assert!(
                !sh.contains(falsified),
                "pack script still narrates the restart persona: {falsified}"
            );
        }
        // The header narrates this lane's own persona.
        let header_end = sh
            .find("set -euo pipefail")
            .expect("pack script body marker");
        let header = &sh[..header_end];
        for needle in [
            "map_shadow_stack(2)",
            "nr 453",
            "refusal ladder",
            "token",
            "store-policy",
            "munmap",
            "forked-child",
        ] {
            assert!(
                header.contains(needle),
                "header lacks w25hs narration: {needle}"
            );
        }
        // The pack wiring is untouched.
        for needle in [
            "w25-map-shadow-stack-init.c",
            "initramfs.cpio",
            "newc",
            "/init",
            "w25hs",
        ] {
            assert!(sh.contains(needle), "pack wiring lost {needle}");
        }
    }

    // === F-W25HS-REV-4 -- the unm eno sentinel

    /// The unm block carries the same `sk=eno` sentinel branch
    /// its siblings carry: under the eno family the mark emits
    /// `sk=eno` + tail(1) and NO rc field; off eno it emits the
    /// verbatim ` rc=` + tail(rc == 0). The munmap leg itself
    /// is untouched.
    #[test]
    fn corr_rev4_unm_eno_sentinel() {
        let c = read_anchor(INIT_C);
        // Premise: the unm leg still guards the nt0 munmap.
        assert!(
            c.contains("w25hs_um(w25hs_m0, 4096)"),
            "F-4 premise gone: unm leg moved"
        );
        let unm_at = c
            .find("w25hs_head(l, \"unm\")")
            .unwrap_or_else(|| panic!("unm head missing"));
        let frk_at = c
            .find("w25hs_head(l, \"frk\")")
            .unwrap_or_else(|| panic!("frk head missing"));
        assert!(unm_at < frk_at, "unm/frk order drifted");
        let unm_block = &c[unm_at..frk_at];
        // The eno arm emits the sentinel and nothing else --
        // model the two arms off the if/else split.
        let if_at = unm_block
            .find("if (w25hs_eno) {")
            .expect("unm lost the eno branch");
        let else_at = unm_block[if_at..]
            .find("} else {")
            .map(|o| if_at + o)
            .expect("unm lost the else arm");
        let eno_arm = &unm_block[if_at..else_at];
        let else_arm = &unm_block[else_at..];
        assert!(
            eno_arm.contains("\" sk=eno\"") && eno_arm.contains("w25hs_tail(l, 1)"),
            "unm eno arm does not emit the sk=eno sentinel"
        );
        assert!(
            !eno_arm.contains("\" rc=\""),
            "unm eno arm still prints the initializer rc field"
        );
        assert!(
            else_arm.contains("\" rc=\"")
                && else_arm.contains("w25hs_i64(l, rc)")
                && else_arm.contains("w25hs_tail(l, rc == 0)"),
            "unm else arm lost the verbatim rc verdict"
        );
        // The sibling sentinel set grew by one: unm joins
        // tok/wrf/mpw/frk.
        assert!(
            find(&c, "\" sk=eno\"") >= 5,
            "sk=eno sentinels shrank: {}",
            find(&c, "\" sk=eno\"")
        );
        // This lane's own persona compile receipt (the pack
        // script's verbatim gcc flags).
        let gcc = read_anchor(GCC_RECEIPT);
        assert!(gcc.contains("gcc rc=0"), "persona gcc receipt missing rc=0");
    }

    // === The lone init/src byte -- the loader clause heal

    /// The loader delta over the frozen window is exactly the
    /// one mega-line (the w25hs clause rewritten in place);
    /// the added line carries the corr tag and still holds the
    /// single armed `limit:` field.
    #[test]
    fn corr_loader_clause_confined() {
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let loader_diff = diff_text(&window, LOADER_RS);
        let removed = diff_payload(&loader_diff, '-');
        let added = diff_payload(&loader_diff, '+');
        assert_eq!(removed.len(), 1, "loader delta beyond the mega-line");
        assert_eq!(added.len(), 1, "loader delta beyond the mega-line");
        assert!(
            removed[0].contains("limit: 4096,") && !removed[0].contains(MARK),
            "loader removed line is not the pre-heal mega-line"
        );
        assert!(
            added[0].contains(MARK) && find(&added[0], "limit: 4096,") == 1,
            "loader added line lacks the heal tag or broke the armed field"
        );
        let loader = read_anchor(LOADER_RS);
        assert_eq!(armed_span(&loader), (3840, 4096), "armed span moved");
    }

    // === The defect pins + finding ids are intact

    /// The four `defect_*_w25hs_rev*` pin names exist verbatim
    /// in the frozen review pin file (byte-identical to the
    /// base), the four finding ids exist in the review doc,
    /// and the append-only corrective addendum marks exactly
    /// the four CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let base_pin = git_show(BASE_SHA, REV_PIN);
        let head_pin = read_anchor(REV_PIN);
        assert_eq!(
            base_pin, head_pin,
            "the review pin moved -- defect assertions are frozen"
        );
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_C_w25hs_rev1_merge_dropped_braces",
            "defect_M_w25hs_rev2_stage_span_shas_not_merged_tip",
            "defect_m_w25hs_rev3_pack_script_wrong_persona",
            "defect_n_w25hs_rev4_unm_no_eno_sentinel",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25HS-REV-1",
            "F-W25HS-REV-2",
            "F-W25HS-REV-3",
            "F-W25HS-REV-4",
        ] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-map-shadow-stack)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25HS-REV-1",
            "F-W25HS-REV-2",
            "F-W25HS-REV-3",
            "F-W25HS-REV-4",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            4,
            "the addendum must close exactly the four findings"
        );
    }

    // === Scope

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// the two healed production files + the loader mega-line
    /// + the corr record surfaces; no foreign file enters the
    /// lane diff and the frozen zones carry zero bytes.
    #[test]
    fn corr_scope_declared_surfaces() {
        // The frozen base is the live merge-base at dispatch;
        // assert the cross-check so a later union graft is
        // caught rather than silently widening the window.
        assert_eq!(
            merge_base(),
            MERGE_BASE,
            "live merge-base drifted from the frozen base"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let mut declared: Vec<&str> = vec![
            GITIGNORE, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, SELF_RS, LOADER_RS, INIT_C,
            PACK_SH,
        ];
        declared.sort_unstable();
        let mut got: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| !f.starts_with("kernel/logs/corr-w25-map-shadow-stack/"))
            .collect();
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen zones carry zero diff.
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "vmm_smoke",
            "init/src/main.rs",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
        // The init/src delta is exactly the loader mega-line's
        // file; the tools delta is exactly the two healed
        // w25hs files.
        assert_eq!(
            diff_names(&window, &["init/src"]),
            vec![LOADER_RS.to_string()],
            "init/src delta beyond loader.rs"
        );
        let mut tools = diff_names(&window, &["tools"]);
        tools.sort_unstable();
        assert_eq!(
            tools,
            vec![PACK_SH.to_string(), INIT_C.to_string()],
            "tools delta beyond the two healed w25hs files"
        );
    }

    /// Per-file heal confinement: the review doc is
    /// append-only at END, the loader delta is exactly the
    /// one mega-line, the init.c delta is the unm block only,
    /// the pack.sh delta is header comments only, the TRACKER
    /// delta is the new corr END row, lib.rs admits are
    /// additions only, and .gitignore adds only the lane's
    /// negations.
    #[test]
    fn corr_scope_heal_confinement() {
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Review doc: append-only (zero removed payload) and
        // every added line lands under the END addendum.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-map-shadow-stack)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // init.c: every removed line is inside the unm block's
        // pre-heal shape; every added line is the healed
        // sentinel shape (comment or the if/else arms).
        let c_diff = diff_text(&window, INIT_C);
        for line in diff_payload(&c_diff, '-') {
            let t = line.trim_start();
            assert!(
                t.starts_with("/* unm")
                    || t.starts_with("* ")
                    || t.starts_with("*/")
                    || t.starts_with("w25_ln_str(l, \" rc=\")")
                    || t.starts_with("w25hs_i64(l, rc)")
                    || t.starts_with("w25hs_tail(l, w25hs_eno")
                    || t.starts_with("rc = w25hs_um")
                    || t.starts_with("if (!w25hs_eno)")
                    || t.starts_with("rc = 0")
                    || t.starts_with("}"),
                "init.c removed a line outside the unm heal: {line}"
            );
        }
        for line in diff_payload(&c_diff, '+') {
            let t = line.trim_start();
            assert!(
                t.starts_with("/*")
                    || t.starts_with("* ")
                    || t.starts_with("*/")
                    || t.starts_with("if (w25hs_eno)")
                    || t.starts_with("} else")
                    || t.starts_with("}")
                    || t.starts_with("w25_ln_str(l,")
                    || t.starts_with("w25hs_i64(l,")
                    || t.starts_with("w25hs_tail(l,")
                    || t.starts_with("w25hs_head(l,")
                    || t.starts_with("rc = w25hs_um")
                    || t.starts_with("if (!w25hs_eno)")
                    || t.starts_with("rc = 0")
                    || t.starts_with("w25hs_um(")
                    || t.is_empty(),
                "init.c added a line outside the unm heal: {line}"
            );
        }
        // pack.sh: comment lines only, both directions.
        let sh_diff = diff_text(&window, PACK_SH);
        for line in diff_payload(&sh_diff, '-') {
            assert!(
                line.trim_start().starts_with('#'),
                "pack.sh removed a non-comment line: {line}"
            );
        }
        for line in diff_payload(&sh_diff, '+') {
            let t = line.trim_start();
            assert!(
                t.starts_with('#'),
                "pack.sh added a non-comment line: {line}"
            );
        }
        // TRACKER: pure END append of this lane's row.
        let tr_diff = diff_text(&window, TRACKER);
        assert!(
            diff_payload(&tr_diff, '-').is_empty(),
            "TRACKER removed lines -- the corr row is an END append"
        );
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| corr-w25-map-shadow-stack |") || line.trim().is_empty(),
                "TRACKER added a line outside the corr row: {line}"
            );
        }
        // lib.rs: additions only -- the sorted MODS/ROWS
        // strings, the END comment block, and the decl.
        let lib_diff = diff_text(&window, LIB_RS);
        assert!(
            diff_payload(&lib_diff, '-').is_empty(),
            "lib.rs removed lines -- admits are additions only"
        );
        for line in diff_payload(&lib_diff, '+') {
            let t = line.trim_start();
            assert!(
                t.starts_with('"')
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod")
                    || t.is_empty(),
                "lib.rs added a non-admit line: {line}"
            );
        }
        // .gitignore: additions only, all inside the lane's
        // negation block.
        let gi_diff = diff_text(&window, GITIGNORE);
        assert!(
            diff_payload(&gi_diff, '-').is_empty(),
            ".gitignore removed lines"
        );
        for line in diff_payload(&gi_diff, '+') {
            let t = line.as_str();
            assert!(
                t.starts_with("!kernel/logs/corr-w25-map-shadow-stack/")
                    || t.starts_with('#')
                    || t.trim().is_empty(),
                ".gitignore added a foreign line: {line}"
            );
        }
        // Pin-file delta confined to this file + lib.rs.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names.iter().all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
    }

    // === Lane bookkeeping

    /// TRACK-U END row, lib.rs sorted MODS + sorted ROWS +
    /// END decl, corr doc + sidecar + evidence dir, review
    /// addendum marker, US-ASCII authored surfaces,
    /// `.gitignore` negations.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-map-shadow-stack |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-map-shadow-stack |"));
        assert!(
            tracker_row(&ledger, "corr-w25-map-shadow-stack").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_map_shadow_stack;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_map_shadow_stack;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_map_shadow_stack\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w25-map-shadow-stack |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir absent");
        assert!(
            anchor_path(CARGO_CHECK).exists(),
            "cargo-check receipt absent"
        );
        assert!(anchor_path(GCC_RECEIPT).exists(), "gcc receipt absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25HS-REV-1",
            "F-W25HS-REV-2",
            "F-W25HS-REV-3",
            "F-W25HS-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [TRACKER, LIB_RS, GITIGNORE, REVIEW_DOC, INIT_C, PACK_SH] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        // The loader heal is confined to the w25hs clause; that
        // graft is US-ASCII (the pre-existing mega-line bytes
        // outside my clause are not mine to sweep).
        let loader = read_anchor(LOADER_RS);
        assert!(
            w25hs_clause(&loader).is_ascii(),
            "the healed w25hs clause is non-ASCII"
        );
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr evidence dir + the sidecar are committable
        // via the .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-map-shadow-stack/**/*.log",
            "!kernel/logs/corr-w25-map-shadow-stack/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
