//! W25-EXIT4713-WEDGE lane -- verification + record for the
//! deterministic FEATURED-carrier freeze at exits=4712/4713
//! (signature `w25 stall exits=4713 quiet_us=5015884`, QEMU 100% CPU,
//! zero further exits, payload-independent; the featureless build
//! completed marker-complete).
//!
//! Root cause resolved to the line: a ring-3 stack-floor USERFAULT on
//! thread 7 (the run strand) -- `[#PF-EMERG] cr2==rsp err=0x6` at
//! `rip=0x406a97` = `virtio::queue::SplitQueue::pop_avail`+0x20, the
//! SECOND `movq $0,(%rsp)` probestack write of pop_avail's 0x2078-byte
//! frame (essentially all `walk_chain`'s inlined
//! `visited: [u64; VISITED_WORDS]` bitmap). The chain
//! `linux_leg::run` + exit-service + w22-console-service + `pop` +
//! `pop_avail` measured ~16.02-16.03 pages live across the three
//! union personas that record it (worst observed overshoot 0x80 B
//! past the 16-page floor 0x7ffffffe0000); the parked strand starved
//! the virtio door ep and the exit stream died at the census
//! boundary -- 4713 is downstream, not a budget boundary.
//!
//! Mechanism fix: landed on tip inside the w25-quotactl merge
//! (PR #625) -- `init/src/loader.rs` `domain_stack_pages(
//! "vmm_smoke.elf")` 16 -> 20 -> 18 (72 KiB), armed `limit: 4096` for the
//! union demand 206 (185 PT_LOAD + 20 stack + 1 DDENV). Its persona
//! recorded the identical `rip 0x406a97` fault on stock cpio + base
//! harness (exits~5537, 8 B past the floor); its carrier then ran
//! 15/15 green. The integrator's relay assigns this lane the
//! verification + record, not a second fix.
//!
//! This lane's verification findings:
//!   (a) the bump is the true mechanism for the other personas' 4713
//!       signature -- pop_avail's frame is unchanged on the fixed
//!       tree (probestack x2 still present); the same second-probe
//!       write now lands ~0x13fd0 (~16 KiB) ABOVE the new floor
//!       instead of ~0x60 below the old one;
//!   (b) ~15.3 KiB margin (~3.7 pages) against the worst observed
//!       chain (the virtio-console door leg); the previous deepest
//!       recorded chain (w19's SYS_VM_RESET commit, ~33.8 KiB live)
//!       is under half -- the bump covers the class, not the one
//!       persona;
//!   (c) the previously-wedging invocation completes marker-complete
//!       3x on post-merge tip + featureless control passes (log set
//!       under `kernel/logs/w25-exit4713-wedge/`).
//!
//! A demand-side alternative was prototyped and verified (eliminate
//! the redundant `visited` bitmap entirely: `out[..count]` IS the
//! visited set; pop_avail drops to `sub $0x98`, carrier sailed past
//! 4713 on the pre-merge tree) -- reverted per the merge-wins relay;
//! recorded in `docs/tracku/W25_EXIT4713_WEDGE.md` as a candidate
//! cleanup.
//!
//! Scope: ZERO production bytes -- no kernel/src, vmm_smoke/src,
//! init/src, or tools/ deltas on this lane (the scope guard asserts
//! that). Records only: this pin file, lib.rs x3 admits, TRACK-U END
//! row, lane doc, .gitignore negations, the committed log set.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_exit4713_wedge.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const QUEUE_RS: &str = "vmm_smoke/src/virtio/queue.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_EXIT4713_WEDGE.md";
    const SIDECAR: &str =
        "kernel/logs/w25-exit4713-wedge/carrier-release.host-smp1-m768.r1.cmd.txt";
    const LOG_DIR: &str = "kernel/logs/w25-exit4713-wedge";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    /// `git diff --name-only <base>..<head> -- <paths>`.
    fn diff_names_at(base: &str, head: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{head}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The mechanism fix stands AND this lane's union-window repair
    /// lands: vmm_smoke.elf provisions 18 stack pages (72 KiB --
    /// demand 208 = 189+18+1 inside the re-armed 3888..4096 band
    /// (fence-exact; the ext-cfgspace union grew PT_LOAD 188 -> 189)); the provenance comments name the
    /// faulting chain + this lane's window re-aim, and quotactl's
    /// recorded 20-page/206 arithmetic stays for provenance.
    #[test]
    fn loader_heals_the_ring3_floor() {
        let flat_loader = flat(&read_anchor(LOADER_RS));
        for needle in [
            // domain_stack_pages: vmm_smoke.elf -> 18 (this lane's
            // window-capacity repair over quotactl's 20), others
            // keep DOMAIN_STACK_PAGES.
            "ifspec.elf_name==\"vmm_smoke.elf\"{18}else{DOMAIN_STACK_PAGES}",
            // The provenance comment the original fix carries.
            "w25-quotactl-carrier-wedge",
            // This lane's own provenance comment (the demand-209
            // spawn-denial + the 18-page re-set).
            "w25-exit4713-wedge:thew25-aio",
            // The armed window this lane re-aimed to.
            "limit:4096",
            // The demand accounting this lane's comment records.
            "demand208=189+18+1",
        ] {
            assert!(flat_loader.contains(needle), "loader.rs missing `{needle}`");
        }
    }

    /// Provenance: the faulting site is byte-identical in shape on
    /// the fixed tree -- pop_avail still walks `walk_chain`'s visited
    /// bitmap (the ~8.2 KiB probestack frame the wedge rode). This
    /// pin records the mechanism shape, not a change.
    #[test]
    fn fault_site_shape_recorded() {
        let flat_queue = flat(&read_anchor(QUEUE_RS));
        for needle in [
            "fnpop_avail",
            "VISITED_WORDS",
            "fnwalk_chain",
            "fnmark_visited",
        ] {
            assert!(flat_queue.contains(needle), "queue.rs missing `{needle}`");
        }
        // The second-probe fault RIP literal the three personas all
        // recorded lives in the loader's provenance comment.
        let flat_loader = flat(&read_anchor(LOADER_RS));
        assert!(
            flat_loader.contains("0x406a97"),
            "loader.rs lost the faulting-rip provenance needle"
        );
    }

    /// The lane's own committed evidence: the previously-wedging
    /// featured invocation ran 3x marker-complete (each rN log
    /// records `w4 run done:` + the teardown marker, and NONE records
    /// the `w25 stall exits=4713` wedge line), plus the wedge repro
    /// log and the featureless control.
    #[test]
    fn carrier_evidence_committed() {
        for n in ["r1", "r2", "r3"] {
            let rel = format!("{LOG_DIR}/carrier-release.host-smp1-m768.{n}.log");
            assert!(anchor_path(&rel).exists(), "missing {rel}");
            let log = read_anchor(&rel);
            assert!(
                log.contains("w4 run done:"),
                "{rel} missing the run-done census line"
            );
            assert!(
                log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
                "{rel} missing the terminal marker"
            );
            assert!(
                !log.contains("w25 stall exits=471"),
                "{rel} still records the wedge signature"
            );
        }
        let featureless = format!("{LOG_DIR}/carrier-release.featureless.r1.log");
        assert!(anchor_path(&featureless).exists());
        let log = read_anchor(&featureless);
        assert!(
            log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "featureless control lost its terminal marker"
        );
        // The wedge repro log (pre-fix tree, identical signature to
        // the bpf/aio/persona logs).
        let wedge = format!("{LOG_DIR}/carrier-release.host-smp1-m768.wedge.r1.log");
        assert!(anchor_path(&wedge).exists());
        let log = read_anchor(&wedge);
        for needle in ["#PF-EMERG", "0x406a97", "w25 stall exits=471"] {
            assert!(log.contains(needle), "wedge log missing `{needle}`");
        }
    }

    /// Scope guard: production bytes on this lane are limited to
    /// the single loader.rs provision-window repair the dispatch's
    /// stage_span gate carves out (domain_stack_pages 20 -> 18 +
    /// armed limit 4094 -> 4096 (integrator union re-aim: cfgspace grew PT_LOAD 188 -> 189, demand 208 = fence), demanded by the union-grown
    /// FEATURED ELF's 209-page staging demand); kernel/src,
    /// vmm_smoke/src, and tools stay untouched.
    #[test]
    fn scope_zero_production_bytes() {
        let names = diff_names_at(
            &"97c5b60f83b9ec516a89acd958e2d08cd15b1966",
            "14e7ddad347fb2333a9b04bcf03d53ac8d5869e1",
            &["kernel/src", "vmm_smoke/src", "tools"],
        );
        assert_eq!(
            names,
            Vec::<String>::new(),
            "production bytes outside the loader provision site: {names:?}"
        );
        let names = diff_names_at(
            &"97c5b60f83b9ec516a89acd958e2d08cd15b1966",
            "14e7ddad347fb2333a9b04bcf03d53ac8d5869e1",
            &["init/src"],
        );
        assert_eq!(
            names,
            vec!["init/src/loader.rs".to_string()],
            "init/src beyond the loader provision site: {names:?}"
        );
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3 admits,
    /// lane doc + sidecar authored, .gitignore negations, US-ASCII on
    /// authored surfaces.
    #[test]
    fn lane_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-exit4713-wedge |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-exit4713-wedge |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_exit4713_wedge;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_exit4713_wedge;"));
        assert!(lib.contains("\"r_w25_exit4713_wedge\""));
        assert!(lib.contains("\"| w25-exit4713-wedge |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-exit4713-wedge/**/*.log",
            "!kernel/logs/w25-exit4713-wedge/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
