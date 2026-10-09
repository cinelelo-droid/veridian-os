//! CORRECTIVE leg -- lane `corr-w25-madvise` closing the
//! three findings of the hostile review `rev-w25-madvise`
//! (verdict REVISE -- 0C/0M/0m/3nn, report
//! `docs/tracku/reviews/w25-madvise.md`; this lane
//! branched off `origin/wave1/integration` tip
//! `89de722c5` -- the tip carrying this review's own
//! merge). Two findings are record-honesty nits on the
//! impl sidecar
//! `kernel/logs/solo-integration/w25-madvise.cmd.txt`
//! (a fabricated eiu offset literal and an unqualified
//! foreign-census zero-claim) and one is a lib.rs ROWS
//! admit parked pair-adjacent after `| w25-mremap |`
//! instead of its sorted slot (the F-W15ED-REV-6 class --
//! the pair reseated as a unit). The frozen
//! `defect_*_w25mad_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_madvise.rs`
//! assert the corrected states and this module re-derives
//! the healed states host-side: the committed persona's
//! eiu door is re-read off `w25-madvise-init.c` and the
//! unaligned-addr door is re-probed on this box's real
//! kernel, the frozen carrier's `w25rtc done:` /
//! `w25mf done:` lines are re-parsed verbatim, and the
//! ROWS table's reseated order is re-asserted
//! positionally. Zero edits to the review pin file, the
//! impl pin, and every production surface (kernel/src,
//! shared, libveridian, vmm_smoke, init, pm, tools); the
//! review doc's findings stand verbatim (an append-only
//! `## Corrective addendum (corr-w25-madvise)` section
//! closes the report).
//!
//! Findings + closures:
//!  F-W25MAD-REV-1 (nn) -- the sidecar's eiu bullet
//!      glossed the unaligned-addr door as
//!      `madvise(map+0x123, ...)`; the committed persona
//!      calls `w25mad_madvise(map + 1, 8192,
//!      W25MAD_MADV_DONTNEED)` verbatim. CLOSED: the
//!      bullet records `madvise(map + 1, 8K, DONTNEED)`
//!      with an explicit correction note, the fabricated
//!      literal fully gone.
//!  F-W25MAD-REV-2 (nn) -- the sidecar's foreign-census
//!      sweep claimed "the `[vmm_smoke] w25** done:` lines
//!      zeroed" on this run, falsified by `w25rtc`'s
//!      device-ambient nonzero counters (`idx=32 drd=30
//!      dwr=2 uip=6 bcd=19 sts=5` verbatim) and `w25mf`'s
//!      u64::MAX never-staged sentinels. CLOSED: the sweep
//!      scopes its zero-claim to mark-driven counters and
//!      names both exceptions verbatim in-window.
//!  F-W25MAD-REV-3 (nn) -- the `| w25-madvise |` /
//!      `| w25-madvise-rev |` ROWS pair sat pair-adjacent
//!      after `| w25-mremap |` (splitting that pair)
//!      instead of the sorted slot before
//!      `| w25-memfd-seal |`. CLOSED: the pair moved to
//!      its sorted slot as a unit under a bracket Re-aim
//!      comment, the mremap pair contiguous again, and
//!      this lane's `| corr-w25-madvise |` row takes the
//!      pair-adjacent slot after the review row.
//!
//! Corr doc `docs/tracku/CORR_W25_MADVISE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-madvise.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-madvise/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_madvise.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_madvise.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_madvise.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-madvise.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MADVISE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-madvise.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-madvise.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_MADVISE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-madvise/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-madvise/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-madvise-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-madvise-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-madvise-initramfs.sh";
    const HOST_PROBE: &str = "kernel/logs/rev-w25-madvise/host-probe.txt";
    const DIFF: &str = "kernel/logs/corr-w25-madvise/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-madvise/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-madvise/head-failed.txt";
    const MARK: &str = "corr-w25-madvise";

    /// 1-based index of the first line containing `needle`.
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

    /// Parse `key=value` (signed) from a census line.
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`89de722c5`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `487b25b25`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "378c6608b9c6ceab48a1d53060fe625e5958ceee";
    fn merge_base() -> String {
        "89de722c504ac892f89cac2c49ce47622d8baad9".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The host-kernel madvise door probe re-compiled and
    /// re-run on this box: the unaligned-addr door, the
    /// unmapped door, the bad-advice door, private-anon
    /// DONTNEED zeroing, and shared-file DONTNEED keeping
    /// dirty map-writes (page cache). Mirrors the review's
    /// host-probe.txt source shape line for line.
    fn host_probe() -> &'static String {
        static OUT: OnceLock<String> = OnceLock::new();
        OUT.get_or_init(|| {
            let dir = repo_root().join("target/corr-w25-madvise-host");
            std::fs::create_dir_all(&dir).expect("host out dir");
            let src = dir.join("probe.c");
            let bin = dir.join("probe");
            std::fs::write(
                &src,
                r#"
#include <sys/mman.h>
#include <unistd.h>
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <fcntl.h>
#include <stdlib.h>

int main(void) {
    char *map = mmap(NULL, 8192, PROT_READ | PROT_WRITE,
                     MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (map == MAP_FAILED) return 2;
    memset(map, 0x5a, 8192);
    errno = 0;
    int r = madvise(map + 1, 8192, MADV_DONTNEED);
    printf("unaligned(map+1): r=%d errno=%d\n", r, errno);
    errno = 0;
    r = madvise((void *)0x700000000000UL, 8192, MADV_DONTNEED);
    printf("unmapped(0x700000000000): r=%d errno=%d\n", r, errno);
    errno = 0;
    r = madvise(map, 8192, 99);
    printf("advice=99: r=%d errno=%d\n", r, errno);
    errno = 0;
    r = madvise(map, 8192, MADV_DONTNEED);
    printf("DONTNEED: r=%d errno=%d zeroed=%d\n",
           r, errno, map[0] == 0 && map[4096] == 0);
    char tmpl[] = "/tmp/corr_w25mad_probeXXXXXX";
    int fd = mkstemp(tmpl);
    if (fd < 0) return 3;
    unlink(tmpl);
    if (ftruncate(fd, 8192) != 0) return 4;
    char *sh = mmap(NULL, 8192, PROT_READ | PROT_WRITE,
                    MAP_SHARED, fd, 0);
    if (sh == MAP_FAILED) return 5;
    sh[0] = 0x7b;
    sh[4096] = 0x7c;
    errno = 0;
    r = madvise(sh, 8192, MADV_DONTNEED);
    printf("shared DONTNEED: r=%d errno=%d dirty_kept=%d\n",
           r, errno, sh[0] == 0x7b && sh[4096] == 0x7c);
    return 0;
}
"#,
            )
            .expect("probe.c write");
            let build = Command::new("gcc")
                .args(["-O2", "-o"])
                .arg(&bin)
                .arg(&src)
                .current_dir(repo_root())
                .output()
                .expect("gcc runs");
            assert!(
                build.status.success(),
                "probe build failed: {}",
                String::from_utf8_lossy(&build.stderr)
            );
            let run = Command::new(&bin)
                .current_dir(repo_root())
                .output()
                .expect("probe runs");
            assert!(run.status.success(), "probe exited nonzero");
            String::from_utf8(run.stdout).expect("probe stdout utf8")
        })
    }

    // === F-W25MAD-REV-1 (nn): the eiu bullet records the
    //        persona's verbatim `map + 1` offset.

    /// The committed persona's unaligned-addr door calls
    /// `w25mad_madvise(map + 1, 8192, W25MAD_MADV_DONTNEED)`
    /// verbatim -- byte `+1` off the page base, between the
    /// eib emit and the eiu emit in the file's own order --
    /// and the frozen carrier carries the wire verdict
    /// `w25mad eiu rc=-22 ok=1`. The review's recorded host
    /// probe measured `unaligned(map+1): r=-1 errno=22`;
    /// re-compiled and re-run on this box the real kernel
    /// answers the same. The sidecar's eiu bullet now names
    /// `map + 1` and the fabricated `map+0x123` offset is
    /// fully gone from the record.
    #[test]
    fn corr_rev1_eiu_offset_verbatim() {
        // Ground truth in the committed persona source: the
        // eiu leg is the `map + 1` call between the eib and
        // eiu emits, and no `0x123` offset exists anywhere.
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25mad_madvise(map + 1, 8192"));
        assert!(!init.contains("map+0x123") && !init.contains("map + 0x123"));
        let eib_emit = line_idx(&init, "w25mad eib rc=");
        let call = line_idx(&init, "w25mad_madvise(map + 1, 8192");
        let eiu_emit = line_idx(&init, "w25mad eiu rc=");
        assert!(
            eib_emit < call && call < eiu_emit,
            "the map + 1 call is not the eiu leg"
        );
        // The frozen carrier's eiu mark records -EINVAL.
        let log = read_anchor(LOG);
        let eiu = log
            .lines()
            .find(|l| l.contains("w25mad eiu "))
            .expect("eiu mark missing");
        assert!(eiu.contains("rc=-22") && eiu.contains("ok=1"));
        // The review's recorded host probe measured
        // r=-1 errno=22 on the unaligned door; re-compiled
        // and re-run on this box the verdict is identical.
        let recorded = read_anchor(HOST_PROBE);
        assert!(recorded.contains("unaligned(map+1): r=-1 errno=22"));
        let probe = host_probe();
        assert!(
            probe.contains("unaligned(map+1): r=-1 errno=22"),
            "host probe unaligned door moved: {probe}"
        );
        assert!(
            probe.contains("unmapped(0x700000000000): r=-1 errno=12")
                && probe.contains("advice=99: r=-1 errno=22")
                && probe.contains("DONTNEED: r=0 errno=0 zeroed=1")
                && probe.contains("shared DONTNEED: r=0 errno=0 dirty_kept=1"),
            "host probe doors moved: {probe}"
        );
        // The corrected sidecar names the real offset; the
        // fabricated one is gone.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("map+0x123"),
            "the fabricated offset survives"
        );
        let at = sidecar.find("eiu  --").expect("eiu bullet missing");
        let para = &sidecar[at..sidecar.len().min(at + 700)];
        assert!(
            para.contains("map + 1"),
            "the eiu bullet does not record the map + 1 offset"
        );
        assert!(
            para.contains("8192"),
            "the eiu bullet does not record the 8192 length"
        );
    }

    // === F-W25MAD-REV-2 (nn): the foreign-census sweep
    //        discloses the ambient + sentinel exceptions.

    /// The frozen carrier's `w25rtc done:` line carries
    /// device-ambient nonzero counters (the kernel's own
    /// rtc_cmos boot probe hits the emulated RTC door -- no
    /// persona marks needed): `idx=32 drd=30 dwr=2 uip=6
    /// bcd=19 sts=5` verbatim off this run; `w25mf done:`
    /// prints u64::MAX never-staged sentinels; the named
    /// examples w25ma/w25mr ARE honest zeros. The sidecar's
    /// sweep now scopes its zero-claim to mark-driven
    /// counters and names both exceptions verbatim inside
    /// the sweep window.
    #[test]
    fn corr_rev2_foreign_sweep_disclosed() {
        let log = read_anchor(LOG);
        // The named honest-zero examples stay true.
        for needle in [
            "[vmm_smoke] w25ma done: ini=0",
            "[vmm_smoke] w25mr done: ini=0",
        ] {
            let l = log
                .lines()
                .find(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{needle} missing"));
            assert!(l.contains("all=0"), "{needle} not zeroed");
        }
        // w25rtc's ambient counters are nonzero, verbatim.
        let rtc = log
            .lines()
            .find(|l| l.contains("w25rtc done:"))
            .expect("w25rtc census missing from the carrier");
        assert_eq!(sfield(rtc, "idx="), 32, "w25rtc idx moved");
        assert_eq!(sfield(rtc, "drd="), 30, "w25rtc drd moved");
        assert_eq!(sfield(rtc, "dwr="), 2, "w25rtc dwr moved");
        assert_eq!(sfield(rtc, "uip="), 6, "w25rtc uip moved");
        assert_eq!(sfield(rtc, "bcd="), 19, "w25rtc bcd moved");
        assert_eq!(sfield(rtc, "sts="), 5, "w25rtc sts moved");
        // w25mf's -1 sentinels stay the second exception.
        let mf = log
            .lines()
            .find(|l| l.contains("w25mf done:"))
            .expect("w25mf census missing");
        assert!(mf.contains("18446744073709551615"));
        assert!(mf.contains("marks=0"));
        // The corrected sweep: the zero-claim is scoped to
        // mark-driven counters and both exceptions are
        // named verbatim inside the sweep window (the same
        // window the frozen defect pin greps).
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("print all-zero"),
            "the unqualified zero-claim survives"
        );
        let at = sidecar
            .find("w25** done:` lines zeroed")
            .expect("sweep clause moved");
        let tail = &sidecar[at..sidecar.len().min(at + 2600)];
        assert!(tail.contains("w25rtc"), "the sweep still omits w25rtc");
        assert!(tail.contains("w25mf"), "the sweep still omits w25mf");
        assert!(
            tail.contains("idx=32") && tail.contains("drd=30"),
            "the sweep does not carry w25rtc's verbatim fields"
        );
        assert!(
            tail.contains("AMBIENT") || tail.contains("ambient"),
            "the sweep does not mark w25rtc ambient"
        );
        assert!(
            sidecar.contains("mark-driven counter"),
            "the zero-claim is not scoped to mark-driven counters"
        );
    }

    // === F-W25MAD-REV-3 (nn): the `| w25-madvise |` pair
    //        reseated to its sorted slot.

    /// The ROWS table now carries `| w25-madvise |`,
    /// `| w25-madvise-rev |`, `| corr-w25-madvise |` at the
    /// sorted seat -- after the `| corr-w25-landlock |`
    /// row and before `| w25-memfd-seal |` -- with the
    /// bracket Re-aim comment between the moved impl row
    /// and the moved review row (the F-W15ED-REV-6
    /// precedent). The `| w25-mremap |` /
    /// `| w25-mremap-rev |` pair is contiguous again, and
    /// the defect pin's own FIXED condition (`impl row
    /// position < memfd-seal row position`) holds on the
    /// text.
    #[test]
    fn corr_rev3_rows_reseated_sorted() {
        let lib = read_anchor(LIB_RS);
        // The defect pin's FIXED condition, re-derived.
        let rows_at = lib.find("\"| w25-madvise |\"").expect("impl row");
        let memfd_at = lib.find("\"| w25-memfd-seal |\"").expect("memfd row");
        let mremap_at = lib.find("\"| w25-mremap |\"").expect("mremap row");
        assert!(rows_at < memfd_at, "impl row not at the sorted slot");
        // The reseated seat: after the landlock triple,
        // before memfd-seal, with the review row and this
        // lane's corr row trailing it.
        let land_at = lib
            .find("\"| corr-w25-landlock |\"")
            .expect("landlock corr row");
        let rev_at = lib.find("\"| w25-madvise-rev |\"").expect("rev row");
        let corr_at = lib.find("\"| corr-w25-madvise |\"").expect("corr row");
        assert!(
            land_at < rows_at && rows_at < rev_at && rev_at < corr_at && corr_at < memfd_at,
            "the madvise triple is not seated sorted"
        );
        // The pair-move is bracketed verbatim between the
        // moved impl row and the moved review row.
        let between = &lib[rows_at..rev_at];
        assert!(
            between.contains("pair moved to sorted position (F-W25MAD-REV-3)"),
            "the pair-move bracket comment is missing"
        );
        // The mremap pair is contiguous again (the
        // interleaved madvise rows are gone from it).
        let mremap_rev_at = lib.find("\"| w25-mremap-rev |\"").expect("mremap rev row");
        assert!(
            mremap_at < mremap_rev_at && mremap_rev_at < rows_at || mremap_at > corr_at,
            "mremap pair interleaved with the madvise pair"
        );
        let impl_line = line_idx(&lib, "\"| w25-mremap |\"");
        let rev_line = line_idx(&lib, "\"| w25-mremap-rev |\"");
        assert_eq!(rev_line, impl_line + 1, "the mremap pair is not contiguous");
        // The lane's own impl/rev rows now carry sorted
        // re-aim comments, not the old pair-adjacent gloss.
        assert!(
            !lib.contains("w25-madvise): this lane's ledger row admitted pair-adjacent"),
            "the old pair-adjacent gloss survives"
        );
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes exactly the three.

    /// Every `defect_*_w25mad_rev*` pin exists verbatim in
    /// the frozen review pin file, every finding id is
    /// verbatim in the review doc, and the addendum marks
    /// exactly the three CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_1_w25mad_rev1_eiu_offset_fabricated",
            "defect_2_w25mad_rev2_foreign_sweep_ambient",
            "defect_3_w25mad_rev3_rows_unsorted",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25MAD-REV-1", "F-W25MAD-REV-2", "F-W25MAD-REV-3"] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-madvise)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25MAD-REV-1", "F-W25MAD-REV-2", "F-W25MAD-REV-3"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes; the frozen pins + impl doc +
    //        carrier + evidence untouched; the review doc
    //        append-only; the impl sidecar delta confined to
    //        the two fix sites; the TRACKER delta the new
    //        END row alone; the lib.rs delta the sanctioned
    //        pair reseat plus add-only admits; .gitignore
    //        add-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `init`, `pm`, or `tools` bytes; the
    /// frozen review pin, impl pin, impl doc, carrier pair,
    /// and both `kernel/logs/{w25,rev-w25}-madvise/` dirs
    /// are byte-identical; the review doc delta is
    /// append-only; the impl sidecar delta's removed lines
    /// are confined to the two fix sites (the fabricated
    /// eiu offset gloss and the unqualified foreign-census
    /// zero-claim); the TRACKER delta adds only the
    /// `| corr-w25-madvise |` END row; the lib.rs delta is
    /// the sanctioned `| w25-madvise |` pair reseat (the
    /// only removed lines name the moved rows) plus
    /// add-only admits; the .gitignore delta is add-only;
    /// everything else sits on declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "pm",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LANE_DOC,
            LOG,
            LOG_CMD,
            HOST_PROBE,
            "kernel/logs/w25-madvise",
            "kernel/logs/rev-w25-madvise",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // merge base -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The impl sidecar delta's removed lines are
        // confined to the two fix sites: the fabricated
        // `map+0x123` eiu gloss and the unqualified
        // foreign-census zero-claim (the sweep's re-flowed
        // lines).
        let fix_sites = [
            "map+0x123",
            "unaligned-addr",
            "print all-zero",
            "w25** done:",
            "w25mr done:",
            "counter convention",
        ];
        for l in diff_text(&base, LANE_SIDECAR).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    fix_sites.iter().any(|n| b.contains(n)),
                    "impl sidecar delta exceeded the fix sites: {b:?}"
                );
            }
        }
        // The TRACKER delta adds only this lane's END row
        // (plus the blank separator the append carries).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-madvise |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // .gitignore is add-only; the lib.rs delta is the
        // sanctioned pair reseat plus add-only admits --
        // every removed line names a moved `| w25-madvise` row
        // and every added line is a madvise admit or a lane
        // comment (the F-W15ED-REV-6-class reseat).
        for l in diff_text(&base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
        }
        for l in diff_text(&base, LIB_RS).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if l.starts_with('-') {
                assert!(
                    body.contains("| w25-madvise"),
                    "lib.rs delta removed a non-madvise line: {body:?}"
                );
            } else {
                let t = body.trim_start();
                assert!(
                    t.contains("madvise") || t.starts_with("//") || t.starts_with("/*"),
                    "lib.rs delta added an unrelated line: {body:?}"
                );
            }
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-madvise/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, the review
    /// addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-madvise |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-madvise");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-madvise").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_madvise;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_madvise;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_madvise\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-madvise |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_landlock <
        // r_corr_w25_madvise < r_corr_w25_memfd_seal.
        let mine = line_idx(&lib, "\"r_corr_w25_madvise\"");
        let prev = line_idx(&lib, "\"r_corr_w25_landlock\"");
        let next = line_idx(&lib, "\"r_corr_w25_memfd_seal\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-madvise-rev |.
        let rev_row = line_idx(&lib, "\"| w25-madvise-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-madvise |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25MAD-REV-1", "F-W25MAD-REV-2", "F-W25MAD-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, LANE_SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_madvise") || l.contains("corr-w25-madvise"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-madvise/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-madvise/**/*.log",
            "!kernel/logs/corr-w25-madvise/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
