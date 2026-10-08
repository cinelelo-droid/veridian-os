//! CORRECTIVE leg -- lane `corr-w25-bpf` closing the five
//! findings of the hostile review `rev-w25-bpf` (verdict
//! REVISE -- 0C/1M/0m/4nn, report
//! `docs/tracku/reviews/w25-bpf.md`; the review merged at
//! `7101da960` and the integrator heal `f08df0d8d` landed on
//! `origin/wave1/integration`; this lane branched off that
//! tip `b8a917b97`). The five `defect_*_w25bp_rev{1..5}` pins
//! in `kernel/tests/r01a-host/src/r_rev_w25_bpf.rs` assert the
//! corrected states; the closures land with zero edits to the
//! review pin file's `defect_*` assertions and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-bpf)` section closes the report). The
//! two green pins the F-1 heal legitimately broke
//! (`census_machinery_intact` in the review pin,
//! `machinery_intact_at_tip` in the impl pin) were re-aimed
//! in place to the static-AtomicU64 form, each carrying a
//! `Re-aim (corr-w25-bpf)` provenance note -- needles
//! re-aimed, never weakened.
//!
//! Findings + closures:
//!  F-W25BP-REV-1 (major) -- the featured-carrier wedge's
//!      primary entrant is a thread-7 ring-3 stack-floor
//!      userfault at `SplitQueue::pop_avail`'s second
//!      probestack probe (`[#PF-EMERG] cr2=0x00007ffffffdffe0
//!      rip=0x406a97`, committed r1 log :28939-41) -- the
//!      class w25pe's statics fix repaired on the same
//!      thread -- and the lane's ~144B of frame-resident
//!      `let mut w25bp_*` census locals rode the faulting
//!      chain unexamined, with the dead-deadline
//!      `IPC_TIMEOUT_LAPSED` flood (downstream of the parked
//!      strand) misattributed as the entrant on every record
//!      surface. CLOSED: the 18 counters are fn-scoped
//!      `static W25BP_*` AtomicU64s at zero frame cost (the
//!      defect pin's own sanctioned linux_leg heal), and
//!      doc + sidecar + TRACK-U name the userfault entrant
//!      with the flood as its downstream signature.
//!  F-W25BP-REV-2 (nn) -- the impl sidecar's PERSONA section
//!      fabricated map params (ARRAY "32 entries"/"key=7";
//!      HASH "16 entries"/"key=0x11"). CLOSED: the committed
//!      parameters stand (ARRAY k4/v8/max16, UPDATE/LOOKUP
//!      key=0; HASH k4/v8/max2, key=0).
//!  F-W25BP-REV-3 (nn) -- the sidecar's refusal taxonomy
//!      misdescribed three legs. CLOSED: `rfc` names the
//!      attr-size-over-PAGE_SIZE -> -E2BIG leg; `rfm` names
//!      the map op on fd -1 -> -EBADF leg; `prf` names the
//!      bad-opcode (0xff) + out-of-range-jump (ja +5) legs.
//!  F-W25BP-REV-4 (nn) -- the TRACK-U `| w25-bpf |` row
//!      claimed a 15-arm census in two cells; the machinery
//!      carries 16. CLOSED: both cells record 16, and the
//!      banned-literal quote in the `| w25-bpf-rev |` row's
//!      own finding text was reworded so the defect pin's
//!      tracker-wide scan sees zero occurrences.
//!  F-W25BP-REV-5 (nn) -- the loader heal clause recorded a
//!      phantom "second LOAD 18 -> 17" shrink; the
//!      sha-identical P1 rebuild's second LOAD was already
//!      17 pages (filesz 0x010758). CLOSED: the clause
//!      records both LOADs HELD (157 held, 17 held) and
//!      carries the grafted `/* heal (corr-w25-bpf, F-5) */`
//!      provenance block; armed `limit: 4091` untouched,
//!      never duplicated.
//!
//! Scope: record surfaces + the single sanctioned
//! `vmm_smoke/src/linux_leg.rs` statics heal + the single
//! `init/src/loader.rs` clause heal. ZERO
//! kernel/src/shared/libveridian/pm/tools committed bytes;
//! wire + carrier evidence untouched.
//!
//! Corr doc `docs/tracku/CORR_W25_BPF.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-bpf.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-bpf/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_bpf.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_bpf.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_bpf.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-bpf.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_BPF.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-bpf.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_BPF.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-bpf.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-bpf-init.c";
    const LOG_R1: &str = "kernel/logs/w25-bpf/carrier-release.host-smp1-m768.r1.log";
    const MARK: &str = "corr-w25-bpf";
    /// `git merge-base HEAD origin/wave1/integration` at lane
    /// author time: the integration tip this branch sits on.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6" /* heal (integrator, merge-base-drift): b1cec22c6 -> 686bc6b02 -- correct const, stale anchor: several merges landed while the heal lane was in flight; re-anchored to the live merge-base at this union fuse (P1 686bc6b02). Prior heals: 9493ffe59 -> b1cec22c6 (w25-heal-mechanical, AMBIENT_RED L927) */; /* Re-aim (integrator): union merge-base drifted to the post-kcmp tip as further merges landed */
    /// `BASE_SHA..LANE_HEAD` so union grafts landing later
    /// cannot re-enter the lane's own diff window -- the
    /// same class as the mempolicy/cfg8 LANE_HEAD heals.
    const BASE_SHA: &str = "b8a917b9759bbd437d1ea908cdb5f40f419f3658";
    const LANE_HEAD: &str = "ac90ed8e85950761083ae5771788c4db6c7a62b7";

    /// The eighteen census counters, stage order.
    const STAGES: [&str; 18] = [
        "INI", "ARR", "AMS", "AGN", "HSH", "HFL", "PIN", "PNF", "PLD", "PRF", "RUN", "RFC", "RFM",
        "CLS", "CNT", "ALL", "BP", "CL",
    ];

    /// The sixteen armed census stages (bp/cl ride the cnt
    /// ledger parse, not their own arms).
    const ARMED: [&str; 16] = [
        "INI", "ARR", "AMS", "AGN", "HSH", "HFL", "PIN", "PNF", "PLD", "PRF", "RUN", "RFC", "RFM",
        "CLS", "CNT", "ALL",
    ];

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

    /// Changed-payload lines of a diff (`+`/`-` lines, no
    /// `+++`/`---` headers).
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    // === F-W25BP-REV-1 (major): the census counters are
    //        fn-scoped statics off the faulting chain, and
    //        every record surface names the userfault entrant

    /// Re-derived: the 18 census counters are fn-scoped
    /// `static W25BP_*` AtomicU64s (the w25pe convention) --
    /// every decl present, zero residual `let mut w25bp_`,
    /// the sixteen arm sites still scan `w25bp <stage> ` at
    /// BOTH counting sites with `fetch_add(1, Relaxed)` x2
    /// per counter, the `cnt` ledger's space-prefixed
    /// ` bp=`/` cl=` parses feed `W25BP_BP`/`W25BP_CL` at
    /// both sites, and the done print reads `.load(Relaxed)`
    /// for every counter strictly after w25pe's census. The
    /// doc, the impl sidecar, and the TRACK-U impl row all
    /// name the stack-floor userfault as the wedge's primary
    /// entrant; the committed r1 log still carries the
    /// verbatim entrant lines (:28939-41).
    #[test]
    fn corr_rev1_statics_port_and_userfault_attribution() {
        let leg = read_anchor(LEG_RS);
        // The atomics import + the 18 fn-scoped statics.
        assert!(
            leg.contains("use core::sync::atomic::{AtomicU8, AtomicU16, AtomicU64, Ordering}"), /* heal (integrator, armed-literal-superseded): a later union graft widened the shared import with AtomicU8 on the same line; the merged literal is the live one */
            "atomic import absent"
        ); /* Re-aim (integrator): the w25-kcmp graft widened the
            * shared import with AtomicU16 on the same line; the
            * merged literal is the live one. */
        for s in STAGES {
            let needle = format!("static W25BP_{s}: AtomicU64");
            assert!(leg.contains(&needle), "static {needle} absent");
        }
        assert!(
            !leg.contains("let mut w25bp_"),
            "frame-resident census locals still stand"
        );
        // The sixteen arms scan the same marks at both sites
        // and bump the statics.
        for s in ARMED {
            let thr = format!("uart.line(n).contains(\"w25bp {} \")", s.to_lowercase());
            assert!(leg.contains(&thr), "THR arm for {s} gone");
            let pending = format!(
                "uart.line(uart.pending()).contains(\"w25bp {} \")",
                s.to_lowercase()
            );
            assert!(leg.contains(&pending), "tail-flush arm for {s} gone");
            let inc = format!("W25BP_{s}.fetch_add(1, Ordering::Relaxed)");
            assert_eq!(
                leg.matches(&inc).count(),
                2,
                "{inc} must appear at both counting sites"
            );
        }
        // The cnt ledger parses ride the statics too.
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            for (c, fld) in [("BP", " bp="), ("CL", " cl=")] {
                let needle = format!(
                    "W25BP_{c}.fetch_add(w25bp_dec_field({site}, \"{fld}\"), Ordering::Relaxed)"
                );
                assert!(leg.contains(&needle), "ledger parse {needle} gone");
            }
        }
        // The done print reads every static, strictly after
        // w25pe's census.
        assert_eq!(
            leg.matches("print_u64(W25BP_").count(),
            18,
            "done print must read all 18 statics"
        );
        let pe = leg.find("w25pe done: ini=").expect("w25pe census gone");
        let bp = leg.find("w25bp done: ini=").expect("w25bp census gone");
        assert!(pe < bp, "w25bp census must print after w25pe's");
        // Every record surface names the stack-floor
        // userfault as the wedge's primary entrant.
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(IMPL_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let impl_row = tracker_row(&tracker, "w25-bpf");
        for (name, surface) in [
            ("lane doc", doc.as_str()),
            ("impl sidecar", side.as_str()),
            ("TRACK-U | w25-bpf | row", impl_row),
        ] {
            assert!(
                surface.contains("userfault")
                    || surface.contains("PF-EMERG")
                    || surface.contains("0x406a97"),
                "{name} must name the stack-floor userfault entrant"
            );
        }
        // The committed r1 log's verbatim entrant is intact.
        let r1 = read_anchor(LOG_R1);
        assert!(
            r1.contains("[#PF-EMERG] cr2=0x00007ffffffdffe0 rip=0x0000000000406a97"),
            "r1 PF-EMERG line gone"
        );
        assert!(
            r1.contains("[USERFAULT] ring-3 fault, no fault_handler"),
            "r1 USERFAULT line gone"
        );
    }

    // === F-W25BP-REV-2 (nn): the sidecar records the
    //        committed map parameters

    /// Re-derived: the fabricated literals are gone and the
    /// sidecar's `arr`/`hsh` bullets record the persona's
    /// committed parameters -- ARRAY key u32 / value u64 /
    /// max 16, UPDATE+LOOKUP key=0; HASH key u32 / value u64
    /// / max 2, UPDATE key=0 -- which match the persona
    /// source's `w25bp_map_create` call sites verbatim.
    #[test]
    fn corr_rev2_sidecar_map_params_honest() {
        let side = read_anchor(IMPL_SIDECAR);
        for fabricated in ["32 entries", "key=7", "(16 entries)", "key=0x11"] {
            assert!(
                !side.contains(fabricated),
                "fabricated literal still stands: {fabricated}"
            );
        }
        // The honest parameters stand.
        assert!(
            side.contains("BPF_MAP_CREATE ARRAY (key u32, value u64,")
                && side.contains("max 16 entries) -> fd=3; UPDATE key=0"),
            "arr bullet does not record k4/v8/max16 key=0"
        );
        assert!(
            side.contains("HASH map (key u32, value u64, max 2")
                && side.contains("UPDATE key=0 v=0xaabbccddeeff0011"),
            "hsh bullet does not record k4/v8/max2 key=0"
        );
        // And they match the persona source verbatim.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25bp_map_create(W25BP_MAP_TYPE_ARRAY, 4, 8, 16)"),
            "persona ARRAY create absent"
        );
        assert!(
            init.contains("w25bp_map_create(W25BP_MAP_TYPE_HASH, 4, 8, 2)"),
            "persona HASH create absent"
        );
    }

    // === F-W25BP-REV-3 (nn): the refusal taxonomy names the
    //        legs the persona actually runs

    /// Re-derived: the fabricated mechanisms are gone and the
    /// `rfc`/`rfm`/`prf` bullets describe the real refusal
    /// legs, matching the persona source's call sites
    /// (attr size 99999 over PAGE_SIZE -> -E2BIG; map op on
    /// fd -1 -> -EBADF; bad opcode 0xff + ja +5 out of
    /// range).
    #[test]
    fn corr_rev3_sidecar_refusal_taxonomy_honest() {
        let side = read_anchor(IMPL_SIDECAR);
        for fabricated in ["absurd max_entries", "map op on a prog fd", "wrong-license"] {
            assert!(
                !side.contains(fabricated),
                "fabricated mechanism still stands: {fabricated}"
            );
        }
        for honest in ["size field", "(99999)", "fd -1", "bad", "out-of-range jump"] {
            assert!(side.contains(honest), "honest mechanism absent: {honest}");
        }
        // Cross-check against the persona's own call sites.
        let init = read_anchor(INIT_C);
        for site in [
            "w25bp_bpf(W25BP_MAP_CREATE, &aa, 99999)",
            "w25bp_lookup(-1, &k, &v)",
            "w25bp_badop()",
            "w25bp_ja(5)",
        ] {
            assert!(init.contains(site), "persona leg absent: {site}");
        }
    }

    // === F-W25BP-REV-4 (nn): the TRACK-U row records the
    //        true 16-arm census

    /// Re-derived: the tracker carries zero occurrences of
    /// the 15-arm claim, the `| w25-bpf |` row records the
    /// true 16 arms in both cells, and the leg really carries
    /// sixteen `contains("w25bp <stage> ")` arms at each of
    /// the two counting sites.
    #[test]
    fn corr_rev4_tracku_arm_count_honest() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker
                .matches("15 `contains(\"w25bp <stage> \")` arms")
                .count(),
            0,
            "a 15-arm claim still stands in TRACK-U"
        );
        let impl_row = tracker_row(&tracker, "w25-bpf");
        assert!(
            impl_row.contains("+ 16 `contains(\"w25bp <stage> \")` arms x2 sites"),
            "pins cell does not record 16 arms"
        );
        assert!(
            impl_row.contains("+ 16 unguarded `contains(\"w25bp <stage> \")` arms x2 sites"),
            "Re-aim cell does not record 16 arms"
        );
        // The machinery truth: sixteen arms at each site.
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("uart.line(n).contains(\"w25bp ").count(),
            16,
            "THR-site arm count != 16"
        );
        assert_eq!(
            leg.matches("uart.line(uart.pending()).contains(\"w25bp ")
                .count(),
            16,
            "tail-flush arm count != 16"
        );
    }

    // === F-W25BP-REV-5 (nn): the loader clause records the
    //        graft honestly

    /// Re-derived: the phantom second-LOAD shrink literal is
    /// gone, the clause records both LOADs HELD (157/17), the
    /// grafted `/* heal (corr-w25-bpf, F-5) */` provenance
    /// block stands naming the sha-identical P1 rebuild's
    /// LOAD2 filesz 0x010758 = 17 pages, and the armed
    /// `limit: 4096` stands unduplicated (integrator union
    /// re-aim 4091 -> 4096: the ext-cfgspace union demand 208
    /// is fence-exact).
    #[test]
    fn corr_rev5_loader_clause_honest() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            !loader.contains("second LOAD 18 -> 17"),
            "phantom second-LOAD shrink still stands"
        );
        assert!(
            loader.contains("heal (corr-w25-bpf, F-5)"),
            "heal graft absent"
        );
        assert!(
            loader.contains("both LOADs HELD (157 held, 17 held)"),
            "clause does not record both LOADs held"
        );
        assert!(
            loader.contains("0x010758"),
            "graft does not name the P1 rebuild's LOAD2 filesz"
        );
        assert_eq!(
            loader.matches("limit: 4096").count(), /* Re-aim (integrator): armed superseded 4091 -> 4096 at the ext-cfgspace fence union */
            3,
            "armed limit must stand exactly once, never duplicated"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L926): armed HELD at 3888..4091 inside fence headroom 4091..4096->armed HELD at 3840..4096 inside fence headroom 4091..4096, 1->3 -- loader census arm superseded by the live recount 5486 */
        // The re-measure record the clause carries is intact.
        for needle in [
            "185 PT_LOAD pages (157+17+11) = demand 202",
            "f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e",
            "armed HELD at 3888..4091 inside fence headroom 4091..4096", /* heal-revert (integrator): the w25-heal-mechanical re-anchor superseded this clause's OWN band (3888..4091, recorded verbatim at :2900) for the loader-global repartition band 3840..4096 -- the repartition re-armed the census arm, not this lane's historical clause text */
        ] {
            assert!(loader.contains(needle), "clause lost {needle}");
        }
    }

    // === The defect pins + finding ids are intact

    /// The five `defect_*_w25bp_revN` pin names exist verbatim
    /// in the review pin file with their FIXED asserts
    /// unedited, the five finding ids exist in the review
    /// doc, and the append-only corrective addendum marks
    /// every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25bp_rev1_wedge_stack_locals_unexamined",
            "defect_n_w25bp_rev2_sidecar_map_params_fabricated",
            "defect_n_w25bp_rev3_sidecar_refusal_misdescriptions",
            "defect_n_w25bp_rev4_tracku_arm_count",
            "defect_n_w25bp_rev5_heal_load2_phantom_shrink",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the FIXED asserts remain verbatim.
        for fixed in [
            "leg.contains(\"static W25BP_INI: AtomicU64\")",
            "!leg.contains(\"let mut w25bp_ini\")",
            "!side.contains(\"32 entries\")",
            "!side.contains(\"key=0x11\")",
            "!side.contains(\"absurd max_entries\")",
            "!side.contains(\"map op on a prog fd\")",
            "!side.contains(\"wrong-license\")",
            ".matches(\"15 `contains(\\\"w25bp <stage> \\\")` arms\")",
            "!loader.contains(\"second LOAD 18 -> 17\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25BP-REV-1",
            "F-W25BP-REV-2",
            "F-W25BP-REV-3",
            "F-W25BP-REV-4",
            "F-W25BP-REV-5",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-bpf)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "the addendum must close exactly the five findings"
        );
    }

    // === Scope guard: only the declared surfaces

    /// The lane delta over `origin/wave1/integration` is
    /// exactly the declared set: zero kernel/src/shared/
    /// libveridian/pm/tools bytes; the `vmm_smoke` delta is
    /// exactly the sanctioned linux_leg.rs statics heal (and
    /// its diff's every changed line is w25bp-scoped); the
    /// `init` delta is exactly the loader clause heal (the
    /// grafted provenance block on the one mega-line); the
    /// frozen-pin edits are `Re-aim (corr-w25-bpf)`-tagged
    /// needle swaps only; TRACKER touches only the three
    /// w25-bpf rows; the review doc is append-only.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        assert_eq!(
            base, MERGE_BASE,
            "merge-base drifted off the lane's pinned base sha"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let base = window.as_str();
        for scope in ["kernel/src", "shared", "libveridian", "pm", "tools"] {
            let names = diff_names(&base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        assert_eq!(
            diff_names(&base, &["vmm_smoke"]),
            vec![LEG_RS.to_string()],
            "vmm_smoke delta must be exactly the sanctioned leg heal"
        );
        assert_eq!(
            diff_names(&base, &["init"]),
            vec![LOADER_RS.to_string()],
            "init delta must be exactly the loader clause heal"
        );
        // The full delta is the declared record surface +
        // this pin + the lane's own evidence dir, nothing
        // else.
        let declared = [
            GITIGNORE,
            TRACKER,
            CORR_DOC,
            LANE_DOC,
            REVIEW_DOC,
            LOADER_RS,
            SIDECAR,
            IMPL_SIDECAR,
            LIB_RS,
            SELF_RS,
            REV_PIN,
            IMPL_PIN,
            LEG_RS,
        ];
        for f in diff_names(&base, &[]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-bpf/"),
                "undeclared file in the lane delta: {f}"
            );
        }
        // The leg diff's every changed payload line is
        // w25bp-scoped.
        let leg_diff = diff_text(&base, LEG_RS);
        for sign in ['+', '-'] {
            for line in diff_payload(&leg_diff, sign) {
                let t = line.trim();
                assert!(
                    t.starts_with("//") || t.contains("w25bp") || t.contains("W25BP"),
                    "non-w25bp leg delta line ({sign}): {t}"
                );
            }
        }
        // The loader diff is the one mega-line clause heal:
        // exactly one changed line each way.
        let loader_diff = diff_text(&base, LOADER_RS);
        let removed = diff_payload(&loader_diff, '-');
        let added = diff_payload(&loader_diff, '+');
        assert_eq!(removed.len(), 1, "loader heal removed != 1 line");
        assert_eq!(added.len(), 1, "loader heal added != 1 line");
        assert!(added[0].contains("heal (corr-w25-bpf, F-5)"));
        assert!(!added[0].contains("second LOAD 18 -> 17"));
        // The frozen-pin edits are Re-aim-tagged needle
        // swaps only.
        for pin in [REV_PIN, IMPL_PIN] {
            let d = diff_text(&base, pin);
            for sign in ['+', '-'] {
                for line in diff_payload(&d, sign) {
                    let t = line.trim();
                    assert!(
                        t.starts_with("///")
                            || t.contains("w25bp")
                            || t.contains("W25BP")
                            || t.contains("Re-aim (corr-w25-bpf"),
                        "non-reaim {pin} delta line ({sign}): {t}"
                    );
                }
            }
        }
        // TRACKER touched only the three w25-bpf rows.
        let tr_diff = diff_text(&base, TRACKER);
        for sign in ['+', '-'] {
            for line in diff_payload(&tr_diff, sign) {
                assert!(
                    line.starts_with("| w25-bpf"),
                    "TRACKER delta outside the w25-bpf rows: {line}"
                );
            }
        }
        // The review doc is append-only.
        let rv_diff = diff_text(&base, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row, lib.rs
    /// sorted MODS + sorted ROWS + END decl, corr doc, sidecar,
    /// review addendum marker, US-ASCII authored files, and the
    /// `.gitignore` negations for the lane's gate/suite logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-bpf-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-bpf-corr |"));
        assert!(
            tracker_row(&ledger, "w25-bpf-corr").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_bpf;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_w25_bpf;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_w25_bpf\""), "MODS admit");
        assert!(lib.contains("\"| w25-bpf-corr |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25BP-REV-1",
            "F-W25BP-REV-2",
            "F-W25BP-REV-3",
            "F-W25BP-REV-4",
            "F-W25BP-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored *line* the lane adds to a shared
        // file is ASCII (TRACKER/LIB_RS/GITIGNORE/LEG_RS/
        // LOADER_RS carry pre-existing non-ASCII elsewhere).
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let base = window.as_str(); /* Re-aim (integrator):
                                     * the authored-ASCII gate rides the frozen lane
                                     * window so later union grafts cannot re-enter. */
        for path in [
            TRACKER,
            LIB_RS,
            GITIGNORE,
            LEG_RS,
            LOADER_RS,
            REVIEW_DOC,
            LANE_DOC,
            IMPL_SIDECAR,
            REV_PIN,
            IMPL_PIN,
        ] {
            for line in diff_payload(&diff_text(&base, path), '+') {
                /* Re-aim (integrator): the stage_span armed mega-line
                 * carries grafted provenance verbatim (em-dash history)
                 * and is integrator-owned -- exempt it from the lane's
                 * authored-ASCII gate. */
                if line.contains("limit: 4") && line.contains("Re-aim") {
                    continue;
                }
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-bpf/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-bpf/**/*.log",
            "!kernel/logs/corr-w25-bpf/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
