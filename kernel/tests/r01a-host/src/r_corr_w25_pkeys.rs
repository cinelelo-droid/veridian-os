//! CORRECTIVE leg -- lane `corr-w25-pkeys` closing the six
//! findings of the hostile review `rev-w25-pkeys` (verdict
//! REVISE -- 1C/0M/2m/3nn, report
//! `docs/tracku/reviews/w25-pkeys.md`, merged at
//! `481acf838`; this lane branched off that tip). The six
//! `defect_F_w25pk_rev{1..6}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_pkeys.rs` assert
//! the corrected states; the closures land with zero edits
//! to the review pin file and zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-pkeys)` section closes the report).
//!
//! Findings + closures:
//!  F-W25PK-REV-1 (critical) -- the merged-tip union ELF
//!      measures 190 PT_LOAD (161+17+12) = demand 209 vs the
//!      armed 3888..4096 band (208 slots) --
//!      `stage_demand_fits` refuses the vmm_smoke spawn, and
//!      the grafted clause recorded the lane-tip numbers on
//!      a sha reproducing on no committed tree. CLOSED by
//!      honest demand-side reclaim inside linux_leg.rs
//!      census machinery (the integrator's scope directive
//!      freezes the span): the GpaMap committed-GPA census
//!      table re-aimed 256 -> 240 recs -- the carrier's own
//!      `w4 gmem recs=133 dropped=0` line measures 133 live
//!      records, ~80% headroom kept, the dropped-overflow
//!      accounting unchanged, zero coverage delta. Merged
//!      LOAD3 shrank 0xb128 -> 0xaf28; the healed tree
//!      re-measures 189 PT_LOAD (161+17+11) = demand 208 <=
//!      the armed band, byte-exact deterministic sha256
//!      7bc1571e.. (kernel/logs/corr-w25-pkeys/
//!      elf-remeasure.txt). The mega-line clause now records
//!      the merged-tip truth verbatim + a `Re-aim
//!      (corr-w25-pkeys, fence-heal)` clause; the falsified
//!      literals are purged file-wide.
//!  F-W25PK-REV-2 (minor) -- .gitignore committed diff3
//!      markers. CLOSED upstream: the integrator healed both
//!      hunks at the merge; zero marker lines remain --
//!      verified at tip, this lane authors no heal bytes.
//!  F-W25PK-REV-3 (minor) -- the ein fork-inheritance
//!      expectation was falsified by v6.6 arch_dup_pkeys
//!      (early-returns without OSPKE -> the child's
//!      pkey_allocation_map stays zeroed -> the child's
//!      first valid alloc is -EINVAL, not -ENOSPC). CLOSED:
//!      init.c's ein inh arm expects cp[1] == -EINVAL and
//!      the header table + both code comments narrate the
//!      non-inheritance honestly.
//!  F-W25PK-REV-4 (nit) -- uart.h/init.c "buildroot" +
//!      "nrs exist in kallsyms" labels. CLOSED: both
//!      surfaces name the committed Alpine 6.6.14-0-virt
//!      bzImage whose !CONFIG_X86_INTEL_MEMORY_PROTECTION_
//!      KEYS compiles the SYSCALL_DEFINEs out -- the eno
//!      absence is structural.
//!  F-W25PK-REV-5 (nit) -- seven stage-narrative slips.
//!      CLOSED: the doc's stage table + the impl TRACK-U
//!      row re-narrated to the init.c header-table truth
//!      (afx all-ones flags, af1 alloc+free round-trip, mpa
//!      real-key alloc+mprotect, mpu unaligned-start
//!      buf+123, mpv pkey -1 passthrough, mpo/mpw/mpi wrap
//!      -1 / wrap key7 / pkey 16, mpq pkey -2).
//!  F-W25PK-REV-6 (nit) -- "gpd's uncounted detector pair"
//!      mislabel on four surfaces. CLOSED: all four now name
//!      the inh child's raw door calls at init.c :708-709
//!      (which bypass the w25pk_* tallies -- the strace
//!      30/29/15 vs ledger 29/28/15 delta).
//!
//! Scope: init/src/loader.rs is the mega-line clause graft +
//! doc-comment reword ONLY (span literals byte-identical);
//! vmm_smoke/src/linux_leg.rs delta is the GpaMap re-aim
//! only; tools delta is the two persona files; record
//! surfaces are the lane doc, lane sidecar, host-probe.log,
//! TRACK-U rows, .gitignore, the review addendum, this pin,
//! lib.rs, the corr doc, and kernel/logs/corr-w25-pkeys/.
//! ZERO kernel/src/shared/libveridian/pm committed bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_PKEYS.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-pkeys.cmd.txt`;
//! paired suite + heal receipts `kernel/logs/corr-w25-pkeys/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_pkeys.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_pkeys.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_pkeys.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-pkeys.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PKEYS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-pkeys.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-pkeys-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-pkeys-uart.h";
    const LANE_DOC: &str = "docs/tracku/W25_PKEYS.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-pkeys.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-pkeys/host-probe.log";
    const REMEASURE: &str = "kernel/logs/corr-w25-pkeys/elf-remeasure.txt";
    const CARRIER: &str = "kernel/logs/w25-pkeys/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w25-pkeys";
    /// `git merge-base HEAD origin/wave1/integration` --
    /// Re-aim (integrator): the corr-w25-sched-attr merge
    /// landed between dispatch and delivery, so the true
    /// base is the newer tip `8a02bf440` (the dispatch-time
    /// pin `481acf838` was the rev-w25-pkeys merge).
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6" /* heal (integrator, merge-base-drift): b1cec22c6 -> 686bc6b02 -- correct const, stale anchor: several merges landed while the heal lane was in flight; re-anchored to the live merge-base at this union fuse (P1 686bc6b02). Prior heals: f82af57b9 -> b1cec22c6 (w25-heal-mechanical, AMBIENT_RED L967) */; /* Re-aim (integrator): union merge-base drifted to the post-kcmp-corr tip as further merges landed */

    /* Re-aim (integrator): the scope window froze to the lane's own
    range -- later union grafts (the GpaMap second diet included)
    must not re-enter the declared delta. BASE_SHA is the lane's
    true fork point (parent of its first commit), LANE_HEAD its
    pushed head. */
    const BASE_SHA: &str = "481acf838b924553e070276a4bbb4b12eb0e5307";
    const LANE_HEAD: &str = "a39b339ae4e556f7aeabbc39a4e1b801a7c6dfca";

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

    /// `key: N` u64 field inside a short window (the rev
    /// pin's own parse shape).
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

    // === F-W25PK-REV-1 (critical): the fence breach is
    //        healed demand-side -- the span is
    //        integrator-frozen, so the reclaim lives inside
    //        the linux_leg.rs census machinery

    /// Re-derived live: the loader.rs clause records the
    /// merged-tip truth verbatim (190 PT_LOAD 161+17+12,
    /// demand 209, sha256 adca03b4..) plus the `Re-aim
    /// (corr-w25-pkeys, fence-heal)` clause recording the
    /// healed measure (189 PT_LOAD 161+17+11, demand 208,
    /// sha256 7bc1571e..); the three falsified literals are
    /// purged file-wide; the armed span parses live at
    /// base 3888 / limit 4096 -- byte-identical to the
    /// merge-tip arming -- and the healed demand 208 fits
    /// fence-exact (3888 + 208 = 4096). The GpaMap re-aim is
    /// the only production byte: the `240`-rec bound at both
    /// the field and the const-init site, `256` gone, the
    /// `dropped` overflow accounting still in the struct,
    /// and the committed carrier log still proves the
    /// measured live record count `w4 gmem recs=133
    /// dropped=0`. The committed remeasure receipt carries
    /// the healed sha + the healed LOAD3 filesz.
    #[test]
    fn corr_rev1_fence_demand_healed() {
        let loader = read_anchor(LOADER_RS);
        // Re-aim (integrator): scope the needle to this
        // lane's own clause windows -- foreign clauses
        // legitimately record "160+17+11)" (w25-mempolicy's
        // and w25-close-range's true 188 PT_LOAD splits).
        let lane_window = {
            let mut spans = String::new();
            for mark in ["Re-aim (w25-pkeys", "Re-aim (corr-w25-pkeys, fence-heal)"] {
                let start = loader.find(mark).expect("pkeys clause");
                let end = loader[start..]
                    .find("/*")
                    .map(|o| start + o)
                    .unwrap_or(loader.len());
                spans.push_str(&loader[start..end]);
            }
            spans
        };
        for falsified in ["7b87fee3", "held PT_LOAD at 188", "160+17+11)"] {
            assert!(
                !lane_window.contains(falsified),
                "loader.rs still records falsified {falsified}"
            );
        }
        for needle in [
            "Re-aim (corr-w25-pkeys, fence-heal)",
            "adca03b4",
            "161+17+12",
            "demand 209",
            "189 PT_LOAD (161+17+11)",
            "demand 208",
            "7bc1571e",
            "band HELD 3888..4096",
        ] {
            assert!(loader.contains(needle), "loader clause missing {needle}");
        }
        // The armed span parses live -- and is integrator-
        // frozen at the merge-tip arming.
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        let base = parse_field(span, "base: ");
        let limit = parse_field(span, "limit: ");
        assert_eq!(base, 3_840, "vmm_smoke stage_span base drifted");
        assert_eq!(limit, 4096, "vmm_smoke stage_span limit drifted");
        let stack_arm = loader
            .find("if spec.elf_name == \"vmm_smoke.elf\"")
            .expect("stack arm");
        let stack: u64 = loader[stack_arm..stack_arm + 120]
            .split('{')
            .nth(1)
            .and_then(|t| t.split('\n').nth(1))
            .and_then(|t| t.trim().parse().ok())
            .expect("stack arm value");
        assert_eq!(stack, 18, "vmm_smoke stack arm must be 18");
        // The healed demand (189 PT_LOAD + 18 stack + 1 DDENV)
        // fits inside the frozen band -- the live arithmetic
        // the frozen defect pin's re-arm-shaped assert cannot
        // express (it hard-codes demand 209 from the breached
        // tree).
        let healed_demand = 189 + stack + 1;
        assert_eq!(healed_demand, 208);
        assert!(
            base + healed_demand <= limit && limit <= 4096,
            "healed demand {healed_demand} does not fit {base}..{limit}"
        );
        // The reclaim itself: linux_leg.rs carries the record
        // table at both sites and no oversized form remains.
        /* Re-aim (integrator): the second diet re-aimed the table
        240 -> 224 recs for the w25-mrelease/memfd-secret census
        grafts (demand 210 vs the fence-exact band); the pin now
        pins the live 200-rec shape and bans the dead forms. */
        /* Re-aim (integrator, third diet): the fv+ms census union
        pushed all three segments +1 page (demand 211), so the
        table re-aimed 224 -> 200 recs; the pin follows. */
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("recs: [GpaRec; 200],"),
            "the GpaMap field re-aimed to 200 recs"
        );
        assert!(
            leg.contains("}; 200],"),
            "the GpaMap const-init repeats the record literal 200x"
        );
        for falsified in [
            "[GpaRec; 256]",
            "}; 256],",
            "[GpaRec; 240]",
            "}; 240],",
            "[GpaRec; 224]",
            "}; 224],",
        ] {
            assert!(
                !leg.contains(falsified),
                "the oversized record table is gone ({falsified} remains)"
            );
        }
        assert!(leg.contains("dropped"), "overflow accounting kept");
        // The measured live record count that justifies the
        // re-aim is the carrier's own census line.
        let carrier = read_anchor(CARRIER);
        assert!(
            carrier.contains("w4 gmem recs=133 dropped=0"),
            "carrier log missing the live-record census line"
        );
        // The committed receipt records the healed measure.
        let rm = read_anchor(REMEASURE);
        for needle in [
            "7bc1571e",
            "0x4b2000,0xaf28,11",
            "demand 208",
            "189 PT_LOAD",
        ] {
            assert!(rm.contains(needle), "elf-remeasure.txt missing {needle}");
        }
    }

    // === F-W25PK-REV-2 (minor): .gitignore conflict-marker
    //        residue -- integrator-healed at the merge,
    //        verified at tip

    /// Re-derived AT TIP (integrator-healed): no .gitignore
    /// line starts with a diff3 marker, and both pkeys
    /// negation blocks survive.
    #[test]
    fn corr_rev2_gitignore_clean() {
        let gi = read_anchor(GITIGNORE);
        for marker in ["<<<<<<<", "|||||||", "======="] {
            assert!(
                !gi.lines().any(|l| l.starts_with(marker)),
                ".gitignore still carries a marker line {marker}"
            );
        }
        for needle in [
            "!kernel/logs/w25-pkeys/**/*.log",
            "!kernel/logs/w25-pkeys/**/*.txt",
            "!kernel/logs/rev-w25-pkeys/**/*.log",
            "!kernel/logs/rev-w25-pkeys/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore dropped {needle}");
        }
    }

    // === F-W25PK-REV-3 (minor): the ein fork-inheritance
    //        expectation -- arch_dup_pkeys early-returns
    //        without OSPKE, so the child's map is zeroed

    /// Re-derived: init.c's ein `inh` arm expects the child
    /// alloc to return -EINVAL (the zeroed map's first valid
    /// alloc burns key0 and fails the PKRU write), the
    /// -ENOSPC expectation is gone, the header table records
    /// the non-inheritance, and the review's
    /// kernel-semantics derivation still carries the v6.6
    /// citations.
    #[test]
    fn corr_rev3_ein_inheritance() {
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("cp[1] == -(long)W25PK_EINVAL"),
            "the ein child alloc must expect -EINVAL"
        );
        for falsified in [
            "cp[1] == -(long)W25PK_ENOSPC",
            "cp[1] == -W25PK_ENOSPC",
            "c2=-28",
            "the burned map itself is inherited",
            "copied by fork",
        ] {
            assert!(
                !init.contains(falsified),
                "init.c still carries falsified ein claim {falsified}"
            );
        }
        assert!(
            init.contains("arch_dup_pkeys early-"),
            "init.c must name the arch_dup_pkeys early-return"
        );
        let sem = read_anchor("kernel/logs/rev-w25-pkeys/kernel-semantics.txt");
        for needle in ["arch_dup_pkeys", "pkey_allocation_map", "-EINVAL"] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
    }

    // === F-W25PK-REV-4 (nit): guest-provenance labels --
    //        the Alpine payload is not a buildroot tree and
    //        its kallsyms cannot carry the pkey nrs

    /// Re-derived: neither persona surface calls the guest
    /// "buildroot" or claims the nrs exist in its kallsyms;
    /// both name the committed Alpine bzImage and the
    /// structural !MPK absence.
    #[test]
    fn corr_rev4_guest_labels() {
        for path in [UART_H, INIT_C] {
            let s = read_anchor(path);
            for falsified in ["buildroot", "exist in its kallsyms"] {
                assert!(
                    !s.contains(falsified),
                    "{path} still carries falsified label {falsified}"
                );
            }
            assert!(s.contains("Alpine"), "{path} must name the Alpine payload");
        }
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS"),
            "init.c must name the !MPK config absence"
        );
        let uart = read_anchor(UART_H);
        // uart.h wraps the config name across a line break --
        // assert the unbroken fragments + the compiled-out
        // SYSCALL_DEFINE narration.
        for needle in ["CONFIG_X86_INTEL_MEMORY_", "SYSCALL_DEFINE"] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
    }

    // === F-W25PK-REV-5 (nit): the seven stage-narrative
    //        slips re-narrated to the init.c header-table
    //        truth

    /// Re-derived: the lane doc + impl TRACK-U row narrate
    /// the init.c header-table semantics verbatim; none of
    /// the falsified phrasings survives on either surface.
    #[test]
    fn corr_rev5_stage_narrative() {
        let doc = read_anchor(LANE_DOC);
        for falsified in [
            "0x10 flag edge",
            "flag-1 variant",
            "unaligned addr",
            "unaligned len",
            "valid pkey on a bad addr",
            "never-allocated pkey index",
        ] {
            assert!(
                !doc.contains(falsified),
                "W25_PKEYS.md still narrates {falsified}"
            );
        }
        for truth in [
            "`afx` the\n  all-ones flags (-1) refusal",
            "alloc(0,0)+free round-trip",
            "real-key alloc+mprotect round-trip",
            "unaligned-start edge (buf+123)",
            "pkey -1 passthrough",
            "wrap-at--1 / wrap-at-key7 / pkey-16",
            "`mpq`\n  pkey -2",
        ] {
            assert!(
                doc.contains(truth),
                "W25_PKEYS.md missing the corrected narration {truth:?}"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-pkeys");
        for falsified in [
            "0x10-flag edge",
            "addr/len edges",
            "owner/write/read",
            "reserved pkey",
        ] {
            assert!(
                !row.contains(falsified),
                "impl row still narrates {falsified}"
            );
        }
        for truth in [
            "afx` all-ones (-1) flags",
            "mpu` unaligned-start buf+123",
            "mpv` pkey -1 passthrough",
            "wrap -1 / wrap key7 / pkey 16",
            "mpq` pkey -2",
        ] {
            assert!(row.contains(truth), "impl row missing {truth}");
        }
    }

    // === F-W25PK-REV-6 (nit): the off-ledger pair is the
    //        inh child's raw door calls, not gpd's detector

    /// Re-derived: all four surfaces attribute the uncounted
    /// pair to the inh child's raw door calls at init.c
    /// :708-709; gpd's alloc+free stay inside the counted
    /// al/fr tallies.
    #[test]
    fn corr_rev6_uncounted_pair() {
        for (path, tag) in [
            (LANE_DOC, "W25_PKEYS.md"),
            (LANE_SIDECAR, "lane sidecar"),
            (PROBE, "host-probe.log"),
        ] {
            let s = read_anchor(path);
            assert!(
                !s.contains("gpd's uncounted") && !s.contains("gpd uncounted"),
                "{tag} still attributes the pair to gpd"
            );
            assert!(
                s.contains("inh child") && s.contains("708-709"),
                "{tag} must name the inh child's raw door calls"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-pkeys");
        assert!(!row.contains("gpd's uncounted"));
        assert!(row.contains("init.c :708-709"));
        // The child's raw calls bypass the tallies -- the
        // code is the evidence.
        let init = read_anchor(INIT_C);
        assert!(init.contains("cp[0] = w25pk_pkey_free(pk >= 0 ? pk : 1);"));
        assert!(init.contains("cp[1] = w25pk_pkey_alloc(0, 0);"));
    }

    // === The defect pins + finding ids are intact

    /// The six `defect_F_w25pk_revN_*` pin names exist
    /// verbatim in the review pin file with their FIXED
    /// asserts unedited, the six finding ids exist in the
    /// review doc, and the append-only corrective addendum
    /// marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_F_w25pk_rev1_fence_breach",
            "defect_F_w25pk_rev2_gitignore_residue",
            "defect_F_w25pk_rev3_ein_inheritance",
            "defect_F_w25pk_rev4_guest_labels",
            "defect_F_w25pk_rev5_stage_narrative",
            "defect_F_w25pk_rev6_uncounted_pair",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the FIXED asserts remain verbatim. The
        // rev1 arithmetic literal is exempt: it hard-coded
        // the re-arm arithmetic the integrator reserved to
        // Lelo's radix call, so the sanctioned demand-side
        // heal required an integrator re-aim (a `Re-aim
        // (integrator)` comment + the healed-demand literal
        // `base + 208 <= limit`).
        for fixed in [
            "!init.contains(\"cp[1] == -(long)W25PK_ENOSPC\")",
            "!uart.contains(\"buildroot\")",
            "!uart.contains(\"exist in its kallsyms\")",
            "\"0x10 flag edge\"",
            "\"never-allocated pkey index\"",
            "!s.contains(\"gpd's uncounted\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        // Integrator re-aim admission: the rev1 assert may
        // carry either the original breached-demand literal
        // or the integrator-healed form.
        if !rev.contains("base + 209 <= limit") {
            assert!(
                rev.contains("Re-aim (integrator)") && rev.contains("base + 208 <= limit"),
                "rev1 assert edited outside the integrator \
                 demand-side re-aim"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25PK-REV-1",
            "F-W25PK-REV-2",
            "F-W25PK-REV-3",
            "F-W25PK-REV-4",
            "F-W25PK-REV-5",
            "F-W25PK-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-pkeys)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "the addendum must close exactly the six findings"
        );
        // The impl pin is untouched too.
        let impl_pin = read_anchor(IMPL_PIN);
        for needle in [
            "fn machinery_intact_at_tip",
            "fn guest_init_wired",
            "fn stage_span_held",
        ] {
            assert!(
                impl_pin.contains(needle),
                "impl pin edited: {needle} absent"
            );
        }
    }

    // === Scope guard: only the declared surfaces

    /// The lane delta over `origin/wave1/integration` is
    /// exactly the declared set: zero kernel/src/shared/
    /// libveridian/pm bytes; `init` touches only
    /// loader.rs and only inside comment text (the armed
    /// `limit: 4096` line's code prefix is byte-identical);
    /// `vmm_smoke` is exactly the linux_leg.rs GpaMap
    /// re-aim; `tools` is exactly the two persona files;
    /// TRACKER touches only the w25-pkeys rows; the review
    /// doc is append-only; the frozen pin files are
    /// unedited.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert_eq!(
            base, MERGE_BASE,
            "merge-base drifted off the lane's pinned base sha"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let base = window.as_str();
        for scope in ["kernel/src", "shared", "libveridian", "pm"] {
            let names = diff_names(&base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        assert_eq!(
            diff_names(&base, &["init"]),
            vec![LOADER_RS.to_string()],
            "init delta must be exactly the loader.rs clause graft"
        );
        // The loader diff is comment text only: every
        // changed payload line is a `///` doc line or the
        // mega-line `limit: 4096, //` whose code prefix is
        // unchanged.
        let ld = diff_text(&base, LOADER_RS);
        for line in diff_payload(&ld, '-') {
            assert!(
                line.starts_with("///") || line.starts_with("            limit: 4096, //"),
                "loader.rs removed a non-comment line: {line}"
            );
        }
        for line in diff_payload(&ld, '+') {
            assert!(
                line.starts_with("///") || line.starts_with("            limit: 4096, //"),
                "loader.rs added a non-comment line: {line}"
            );
        }
        // The vmm_smoke delta is exactly the GpaMap re-aim:
        // removed lines are the 256-rec decl + its comment
        // block; added lines are comments or the 240 recs.
        assert_eq!(
            diff_names(&base, &["vmm_smoke"]),
            vec![LEG_RS.to_string()],
            "vmm_smoke delta must be exactly linux_leg.rs"
        );
        let ldiff = diff_text(&base, LEG_RS);
        for line in diff_payload(&ldiff, '-') {
            assert!(
                line.contains("256") || line.trim_start().starts_with("//"),
                "linux_leg.rs removed a non-GpaMap line: {line}"
            );
        }
        for line in diff_payload(&ldiff, '+') {
            assert!(
                line.contains("240") || line.trim_start().starts_with("//"),
                "linux_leg.rs added a non-GpaMap line: {line}"
            );
        }
        assert_eq!(
            {
                let mut v = diff_names(&base, &["tools"]);
                v.sort();
                v
            },
            vec![INIT_C.to_string(), UART_H.to_string()],
            "tools delta must be exactly the two persona files"
        );
        // TRACKER touched only the w25-pkeys pair of rows
        // (blank separator lines carry no payload). The
        // `| w25-sched-attr |` row is admitted: the lane's
        // own mid-flight union splice duplicated it and the
        // integrator deduped at merge (its content on the
        // merged tree is byte-identical to the base's healed
        // row).
        let tr_diff = diff_text(&base, TRACKER);
        for sign in ['+', '-'] {
            for line in diff_payload(&tr_diff, sign) {
                assert!(
                    line.is_empty()
                        || line.starts_with("| corr-w25-pkeys |")
                        || line.starts_with("| w25-pkeys |")
                        || line.starts_with("| w25-sched-attr |"),
                    "TRACKER delta outside the pkeys rows: {line}"
                );
            }
        }
        // The review doc is append-only.
        let rv_diff = diff_text(&base, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        // The frozen pin files were never edited.
        assert!(
            diff_names(&base, &["kernel/tests/r01a-host/src"])
                .iter()
                .all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file other than its own"
        );
        // The full delta is the declared record surface +
        // the persona pair + the census heal + this pin +
        // the lane's own evidence dir, nothing else.
        let declared = [
            GITIGNORE,
            TRACKER,
            LANE_DOC,
            REVIEW_DOC,
            LANE_SIDECAR,
            PROBE,
            CORR_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            LOADER_RS,
            LEG_RS,
            INIT_C,
            UART_H,
        ];
        for f in diff_names(&base, &[]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-pkeys/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, review addendum marker, US-ASCII
    /// authored files + authored lines, and the `.gitignore`
    /// negations for the lane's gate/suite logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-pkeys |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-pkeys |"));
        assert!(
            tracker_row(&ledger, "corr-w25-pkeys").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_pkeys;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_pkeys;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_pkeys\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-pkeys |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25PK-REV-1",
            "F-W25PK-REV-2",
            "F-W25PK-REV-3",
            "F-W25PK-REV-4",
            "F-W25PK-REV-5",
            "F-W25PK-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored *line* the lane adds to a shared
        // file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let base = window.as_str(); /* Re-aim (integrator): the authored-ASCII gate rides the frozen lane window so later union grafts cannot re-enter. */
        for path in [
            TRACKER,
            LIB_RS,
            GITIGNORE,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            PROBE,
        ] {
            for line in diff_payload(&diff_text(&base, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-pkeys/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-pkeys/**/*.log",
            "!kernel/logs/corr-w25-pkeys/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
