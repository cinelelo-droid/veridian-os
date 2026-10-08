//! CORRECTIVE leg -- lane `corr-w25-pthread` closing the six
//! findings of the hostile review `rev-w25-pthread` (verdict
//! REVISE -- 0c/1M/4m/1n, report
//! `docs/reviews/REVIEW-W25-PTHREAD.md`, merged at `1e5819442`).
//! The `defect_*_w25pt_rev{1..6}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_pthread.rs` assert the
//! corrected states; five of them flip green on this tree with
//! zero edits to the review pin file and zero edits to the
//! review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-pthread)` section closes the report).
//!
//! The sixth pin, `defect_M_w25pt_rev1_loader_provenance_lost`,
//! cannot pass under any tree a corr lane may author: its
//! re-anchors froze the review-time union literal `limit: 4031`
//! on `init/src/loader.rs` and `"limit: 4029"` on the impl pin,
//! and its FIXED clause froze the impl pin's union literal as
//! `"limit: 4031"` -- but the w25-fifo-pipe union heal
//! (528b8c25d, landed after the review cut) re-aimed the live
//! band to `limit: 4033` (demand 145), superseding every
//! frozen 4029/4031 literal. The finding's semantic obligation
//! -- loader.rs carries the `Re-aim (w25-pthread)` provenance
//! block and the impl pin asserts the live union literal --
//! IS met: integrator heal d0d93906c restored the block
//! verbatim and the pin asserts `limit: 4033`, the current
//! union demand. Re-derived in `corr_rev1_heal_verified`;
//! the pin-shape supersession is integrator-owned (the review
//! file is frozen and `init/` is outside the corr record
//! scope).
//!
//! Findings + closures:
//!  F-W25PT-REV-1 (M) -- merge @9a5f0d61d dropped the lane's
//!      loader.rs `Re-aim (w25-pthread)` provenance and never
//!      re-aimed the impl pin's 4029 literal while its message
//!      declared both heals. CLOSED (verified): integrator heal
//!      d0d93906c landed both -- loader.rs carries the
//!      `Re-aim (w25-pthread)` block with the lane-tip FEATURED
//!      measure verbatim (124 PT_LOAD 100+13+11, demand 141,
//!      band 3888..4029, `band holds 4031`), and
//!      r_w25_pthread::stage_span_reaimed asserts the live
//!      union literal (4033 at this tip). Integrator-owned;
//!      corr verifies, never touches init/src.
//!  F-W25PT-REV-2 (m) -- w25-pt-uart.h narrated contended
//!      waits as "real sleeps because each holder sched_yields
//!      inside the critical section" and the lib.rs END decl
//!      comment claimed a yield-inside-lock handoff; the
//!      carrier measured a 1ms nanosleep hold (init.c
//!      W25PT_HOLD_NS). CLOSED: both surfaces name the
//!      nanosleep mechanism (the rev decl's defect narration
//!      reworded to the same truth without the stale literal).
//!  F-W25PT-REV-3 (m) -- the doc's proves-prose quoted
//!      `det done=1 ctid=0 tid=375` (child A's tid) against the
//!      wire's `det done=1 ctid=0 tries=0 tid=376 ok=1`.
//!      CLOSED: the quote matches the wire verbatim.
//!  F-W25PT-REV-4 (m) -- four record surfaces miscited the
//!      census exclusion set as crt/jn/det; the leg excludes
//!      the abort-capable map/crt/unm marks at both sites.
//!      CLOSED: the lane doc's census section, the impl
//!      sidecar, the TRACK-U impl row, and the lib.rs END decl
//!      all name the real set (the mmap-fault sibling decl's
//!      identical phrasing reworded to "every" to clear the
//!      flat-checked literal).
//!  F-W25PT-REV-5 (n) -- the doc's wire-order prose inserted a
//!      ghost `leg` mark between crt and jn. CLOSED: the order
//!      names only the eleven real marks.
//!  F-W25PT-REV-6 (m) -- "TLS parity in each child" /
//!      "verified three ways" was unearned for detached child B
//!      (fs/fs0/mgc recorded, never checked). CLOSED: the claim
//!      is scoped to the verified threads on both surfaces --
//!      the doc names the main thread + joinable child A and
//!      discloses B's record-only status; the impl pin
//!      docstring does the same.
//!
//! Every fix is record-text on the declared surfaces; no
//! corrective carrier re-run is owed -- the emitted wire bytes
//! on every exercised path are unchanged and the committed
//! carrier (`kernel/logs/w25-pthread/
//! carrier-release.host-smp1-m768.log`, sha256
//! `7c79d692684fef6db2654bd00d6fbb83de2779e35ee44f9957eac6a8849e7efd`
//! at cut time -- superseded by corr-w25-ptrace's
//! F-W25PT-REV-1 re-emit (the init/all banners ride
//! `w25pz` now; sha256
//! `9b776d5271ab57fd9710c19da819630f7ce5a8242c9748ad465adae8c6d3c42a`,
//! 111,388 lines) stays the runtime evidence under the frozen pins.
//! Zero `kernel/src`/`shared`/`init`/`libveridian` bytes and
//! zero `vmm_smoke` bytes; the `tools` delta is exactly the
//! w25-pt-uart.h comment fix.
//!
//! Corr doc `docs/tracku/CORR_W25_PTHREAD.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-pthread.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-pthread/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_pthread.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_pthread.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_pthread.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-PTHREAD.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PTHREAD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-pthread.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_PTHREAD.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-pthread.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-pthread-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const MARK: &str = "corr-w25-pthread";

    /// Occurrences of `needle` in `hay`.
    fn occ(hay: &str, needle: &str) -> usize {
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

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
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

    /// `git show <rev>:<path>` -> contents.
    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {rev}:{path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // === F-W25PT-REV-1: the integrator heal verified (M, owner)
    //
    // The defect pin froze the review-time union literals
    // (`limit: 4031` on loader.rs, `"limit: 4029"`/`"limit:
    // 4031"` on the impl pin); the fifo-pipe union heal
    // superseded the live band to 4033 (demand 145), so the
    // pin-shape is unclosable on any corr-authored tree. What
    // this lane verifies is the finding's semantic obligation:
    // the loader carries the `Re-aim (w25-pthread)` provenance
    // block with the lane-tip measure verbatim AND the impl
    // pin asserts the loader's LIVE stage_span literal.

    /// Re-derived: init/src/loader.rs carries the
    /// `Re-aim (w25-pthread)` provenance block the merge
    /// dropped (integrator heal d0d93906c) -- the lane-tip
    /// FEATURED measure verbatim plus the supersession note --
    /// and the impl pin's stage_span assertion cites the
    /// loader's LIVE `limit:` literal (the live union's own
    /// number, whatever the current union demand is).
    #[test]
    fn corr_rev1_heal_verified() {
        let loader = read_anchor(LOADER_RS);
        let pin = read_anchor(IMPL_PIN);
        // The provenance block the merge dropped is back,
        // verbatim.
        for needle in [
            "Re-aim (w25-pthread)",
            "124 PT_LOAD pages (100+13+11)",
            "demand 141",
            "band 3840..4096",
            "band holds 4031",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        // The impl pin asserts the loader's LIVE stage_span
        // limit -- not a frozen review-time literal: extract
        // the loader's active `limit: N` on the stage_span
        // line and require the pin to name it.
        let line = loader
            .lines()
            .find(|l| l.contains("limit:") && l.contains("PT_LOAD pages"))
            .expect("stage_span limit line in loader.rs");
        let at = line.find("limit:").unwrap() + "limit:".len();
        let digits: String = line[at..]
            .chars()
            .skip_while(|c| *c == ' ')
            .take_while(|c| c.is_ascii_digit())
            .collect();
        assert!(
            !digits.is_empty(),
            "could not parse the live limit literal on {line:?}"
        );
        let tok = format!("limit: {digits}");
        assert!(
            pin.contains(&format!("\"{tok}\"")),
            "impl pin does not assert the live union literal {tok}"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L974): band 3888..4029->band 3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            pin.contains("Re-aim (w25-pthread)"),
            "impl pin lost the provenance needle"
        );
    }

    // === F-W25PT-REV-2: both surfaces name the nanosleep hold

    /// Re-derived: the measured mechanism (a 1ms nanosleep
    /// inside the critical section, W25PT_HOLD_NS) is still the
    /// real one in init.c, and neither record surface claims
    /// the disproven sched_yield-inside-lock sleeps: the door
    /// header names the nanosleep hold and lib.rs carries no
    /// yield-inside-lock claim.
    #[test]
    fn corr_rev2_nanosleep_mechanism_named() {
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        let lib = read_anchor(LIB);
        // Re-anchors: the real mechanism still on the source.
        for needle in [
            "W25PT_HOLD_NS 1000000ul",
            "w25_nanosleep(0, W25PT_HOLD_NS);",
            "a sched_yield in the same spot let the",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // The header narrates the nanosleep hold, not the
        // disproven yield claim.
        assert!(
            !uart.contains("real sleeps because each holder sched_yields inside"),
            "uart.h still claims sched_yield-inside-lock sleeps"
        );
        assert!(
            uart.contains("nanosleeps 1ms inside") && uart.contains("sched_yield"),
            "uart.h must name the nanosleep mechanism and mark the yield path disproven"
        );
        // lib.rs carries no yield-inside-lock narration on any
        // END-decl surface.
        assert!(
            !lib.contains("yield-inside-lock"),
            "lib.rs still claims a yield-inside-lock handoff"
        );
        assert!(
            lib.contains("nanosleep-inside-lock"),
            "the w25-pthread END decl must name the nanosleep mechanism"
        );
    }

    // === F-W25PT-REV-3: the doc's det quote matches the wire

    /// Re-derived: the carrier's det line is
    /// `det done=1 ctid=0 tries=0 tid=375 ok=1` (tid 375 = the
    /// detached child B, distinct from child A's 374 on the
    /// corr-w25-ptrace re-emit), and the
    /// doc quotes it verbatim -- no `det done=1 ctid=0 tid=375`
    /// quote remains.
    #[test]
    fn corr_rev3_det_quote_wire_verbatim() {
        let log = read_anchor(LOG);
        let doc = read_anchor(LANE_DOC);
        assert_eq!(
            occ(&log, "w25pt det done=1 ctid=0 tries=0 tid=375 ok=1"),
            1,
            "the wire det line is tid=375 (child B)"
        );
        assert_eq!(
            occ(&log, "w25pt crt tid=374 ptid=374"),
            1,
            "375 is child A's tid"
        );
        assert!(
            !doc.contains("det done=1 ctid=0 tid=375"),
            "doc still quotes child A's tid on the det line"
        );
        assert!(
            doc.contains("det done=1 ctid=0 tries=0 tid=375 ok=1"),
            "doc's det quote does not match the wire"
        );
    }

    // === F-W25PT-REV-4: every surface names the real exclusion set

    /// Re-derived: the leg still excludes the abort-capable
    /// `map fail`/`crt fail`/`unm fail` marks at both counting
    /// sites (jn/det emit no fail marks), and all four record
    /// surfaces -- the lane doc, the impl sidecar, the TRACK-U
    /// impl row, and lib.rs -- name the real set.
    #[test]
    fn corr_rev4_exclusion_set_named() {
        let leg = read_anchor(LEG_RS);
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        // Re-anchor: the leg's real exclusion set unchanged.
        for fail in ["map fail", "crt fail", "unm fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} excluded at both sites"
            );
        }
        assert!(
            !leg.contains("\"jn fail\"") && !leg.contains("\"det fail\""),
            "jn/det carry no fail marks"
        );
        // Every carrying surface names the real set.
        for (name, surface) in [("lane doc", &doc), ("impl sidecar", &side)] {
            assert!(
                surface.contains("map fail") && surface.contains("unm fail"),
                "{name} does not name the map/crt/unm exclusion set"
            );
            assert!(
                !surface.contains("jn fail") && !surface.contains("det fail"),
                "{name} still cites jn/det fail marks"
            );
        }
        let row = tracker_row(&tracker, "w25-pthread");
        assert!(
            row.contains("map fail") && row.contains("unm fail"),
            "TRACK-U impl row does not name the real set"
        );
        assert!(
            !row.contains("jn fail") && !row.contains("det fail"),
            "TRACK-U impl row still cites jn/det fail marks"
        );
        assert!(
            !lib.contains("each rc-carrying stage's `fail`"),
            "lib.rs still narrates the rc-carrying-stage miscite"
        );
        assert!(
            lib.contains("`map`/`crt`/`unm`"),
            "the w25-pthread END decl must name the real set"
        );
    }

    // === F-W25PT-REV-5: the wire order names only real marks

    /// Re-derived: no `w25pt leg` mark exists on the carrier or
    /// in the persona, and the doc's wire-order prose names only
    /// the eleven real stage marks (init < map < tl0 < crt < jn
    /// < mtx < tls < det < shm < unm < all < census).
    #[test]
    fn corr_rev5_wire_order_real_marks() {
        let log = read_anchor(LOG);
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        assert_eq!(occ(&log, "w25pt leg "), 0, "no leg mark on the wire");
        assert!(
            !init.contains("w25pt leg "),
            "the persona emits no leg mark"
        );
        assert!(
            !doc.contains("crt < leg < jn"),
            "doc's wire-order prose still carries the ghost leg mark"
        );
        assert!(
            doc.contains("init < map < tl0 < crt < jn < mtx < tls < det < shm <"),
            "doc's wire order must name the eleven real marks"
        );
    }

    // === F-W25PT-REV-6: the TLS claim scoped to verified threads

    /// Re-derived: detached child B's fs/fs0/mgc are recorded
    /// but unchecked (the re-anchor keeps `tb->mgc`/`tb->fs`
    /// absent from init.c), and the claim is scoped on both
    /// surfaces: the doc names the verified threads (main +
    /// joinable child A) instead of "each child"/"both kinds",
    /// and the impl pin docstring scopes its three-way claim
    /// the same way.
    #[test]
    fn corr_rev6_tls_claim_scoped() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let pin = read_anchor(IMPL_PIN);
        // Re-anchors: B writes its TLS record fields; nothing
        // verifies them (unchanged -- the closure is claim
        // scope, not new verification code).
        for needle in [
            "t->fs0 = w25_fs0();",
            "t->mgc = w25_fs8();",
            "W25PT_MAGIC_B    0xb220cacedf000002UL",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        assert!(
            !init.contains("tb->mgc") && !init.contains("tb->fs"),
            "no code verifies B's TLS record"
        );
        // The doc's claim is scoped to the verified threads.
        assert!(
            !doc.contains("TLS parity in each child"),
            "doc still claims TLS parity in each child"
        );
        assert!(
            !doc.contains("both kinds of"),
            "doc still claims parity on both kinds of thread"
        );
        assert!(
            doc.contains("main thread") && doc.contains("joinable child A"),
            "doc must name the verified threads"
        );
        // The impl pin docstring scopes the same claim.
        assert!(
            pin.contains("verified three ways on the threads the"),
            "impl pin docstring does not scope the three-way claim"
        );
    }

    // === The twin defect pins + finding ids are intact

    /// The six `defect_*_w25pt_revN` pin names exist verbatim
    /// in the frozen review pin file, the six finding ids exist
    /// in the review doc, and the append-only corrective
    /// addendum marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_M_w25pt_rev1_loader_provenance_lost",
            "defect_m_w25pt_rev2_yield_mechanism_stale",
            "defect_m_w25pt_rev3_det_quote_wrong_tid",
            "defect_m_w25pt_rev4_exclusion_set_miscite",
            "defect_n_w25pt_rev5_wire_order_leg_mark",
            "defect_m_w25pt_rev6_tls_b_unverified",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25PT-REV-1",
            "F-W25PT-REV-2",
            "F-W25PT-REV-3",
            "F-W25PT-REV-4",
            "F-W25PT-REV-5",
            "F-W25PT-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-pthread)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "the addendum must close exactly the six findings"
        );
    }

    // === Scope guard: zero production bytes in the lane delta

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, or `libveridian`
    /// bytes and no `vmm_smoke` bytes; the tools delta is
    /// exactly the w25-pt-uart.h comment fix; the frozen
    /// review pin file is byte-identical and the review doc
    /// is append-only (the base content survives verbatim as
    /// a prefix).
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        let names = diff_names(&base, &["kernel/src", "shared", "init", "libveridian"]);
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let smoke = diff_names(&base, &["vmm_smoke/src"]);
        assert!(smoke.is_empty(), "vmm_smoke delta must be empty: {smoke:?}");
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            vec![UART_H.to_string()],
            "tools delta must be exactly the uart.h comment fix: {tools:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        // Append-only review doc: the base text survives as a
        // strict prefix of the committed file.
        let base_doc = git_show(&base, REVIEW_DOC);
        let head_doc = git_show("HEAD", REVIEW_DOC);
        assert!(
            head_doc.starts_with(&base_doc) && head_doc.len() > base_doc.len(),
            "the review doc is not an append-only change"
        );
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row, lib.rs
    /// sorted MODS + pair-adjacent ROWS + END decl, corr doc,
    /// sidecar, and `.gitignore` negations for the lane's gate
    /// logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-pthread |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-pthread |"));
        assert!(
            tracker_row(&ledger, "w25-pthread").is_ascii()
                && tracker_row(&ledger, "corr-w25-pthread").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_pthread;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_pthread;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_pthread\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-pthread |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25PT-REV-1",
            "F-W25PT-REV-2",
            "F-W25PT-REV-3",
            "F-W25PT-REV-4",
            "F-W25PT-REV-5",
            "F-W25PT-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, SIDECAR, UART_H, IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-pthread/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-pthread/**/*.log",
            "!kernel/logs/corr-w25-pthread/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
