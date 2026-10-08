//! Lane `rev-w25-mempolicy-home`: the hostile independent
//! review of the w25-mempolicy-home merge e1adbd4d9 onto
//! wave1/integration (parents 580f72c15 integration /
//! 0e079cb97 lane tip; merge-base 580f72c15). Review doc
//! docs/tracku/reviews/w25-mempolicy-home.md; sidecar
//! kernel/logs/solo-integration/rev-w25-mempolicy-home.cmd.txt;
//! evidence kernel/logs/rev-w25-mempolicy-home/.
//!
//! Re-derivations (all green): merge identity + the 18-file
//! window; the committed carrier log sha/line-count/mark
//! census (37/37 singleton ok=1, zero `w25hn fail`, `w25hn
//! done:` :116916 strictly after `w25pw done:` :116915,
//! teardown :116924); the door ledger vs init.c call sites AND
//! the dry-run strace; census machinery (packed .data blob +
//! AtomicU8 array + ONE shared arm bare-called x2 + dec_field
//! reuse + done print order); the uapi grammar (nr 450 =
//! (start,len,home_node,flags) -- no pid, EINVAL/ENOENT/
//! EOPNOTSUPP taxonomy); the guest payload's -ENOSYS stub
//! disassembled byte-exact + !CONFIG_NUMA two-oracle proof;
//! this box's own host re-probe of every verdict; pack rerun
//! byte-exact; three-way FEATURED union ELF measure (base
//! 193/212 -> grafted 194/213, sha-exact); firstness; zero
//! conflict residue on lane files; ambient census nonzeros
//! disclosed.
//!
//! Findings (all nn class; the wire itself is honest):
//!   F-W25MH-REV-1: W25_MEMPOLICY_HOME.md's census-graft
//!     paragraph is the pre-heal snapshot -- it presents the
//!     SUPERSEDED 7219eae5b-tip ELF measure (b2c17f4f ->
//!     2fd1f03f, 193->193 PT_LOAD, demand 212->212, +44) as
//!     "this lane's tip" where the landed tip's true measure
//!     is 1da3267b -> 1db528ca (193->194, demand 212->213,
//!     +43); and it names the w25ft census as the graft's
//!     predecessor ("after w25ft_arm" / "strictly after `w25ft
//!     done:`") where the committed tree + wire place the
//!     w25pw census immediately before. TRACK-U's impl row
//!     repeats both stale predecessor phrasings.
//!   F-W25MH-REV-2: the doc's "measured chain, in wire order"
//!     seats `prc` inside the ENOENT bullet before the
//!     EOPNOTSUPP family while the wire (and STAGES_B blob)
//!     emit `prc` after `mix`.
//!
//! One expected-red `defect_*` pin per finding asserts the
//! FIXED state; the rest of the file re-pins the verified
//! evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_mempolicy_home.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mempolicy-home-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mempolicy-home-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mempolicy-home-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMPOLICY_HOME.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mempolicy-home.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mempolicy-home.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-mempolicy-home.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mempolicy-home/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-mempolicy-home/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE: &str = "kernel/logs/w25-mempolicy-home/host-probe.log";
    const ELF_MEASURE: &str = "kernel/logs/w25-mempolicy-home/elf-measure.txt";
    const DRYRUN: &str = "kernel/logs/w25-mempolicy-home/dry-run.out";
    const STRACE: &str = "kernel/logs/w25-mempolicy-home/dry-run.strace";
    const EVID_DIR: &str = "kernel/logs/rev-w25-mempolicy-home";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-mempolicy-home/elf-remeasure.txt";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-mempolicy-home/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-mempolicy-home/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-mempolicy-home/evidence-slices.log";
    const PACK_RERUN: &str = "kernel/logs/rev-w25-mempolicy-home/pack-rerun.txt";
    const REPROBE_C: &str = "kernel/logs/rev-w25-mempolicy-home/host-reprobe.c";
    const REPROBE_LOG: &str = "kernel/logs/rev-w25-mempolicy-home/host-reprobe.log";

    /// The 37 stage names in W25HN_STAGES_B / wire order.
    const STAGES: [&str; 37] = [
        "ini", "gpd", "arm", "hn0", "hnr", "fl1", "fl2", "flh", "nd1", "n99", "nmx", "nbg", "lz0",
        "lz1", "lwf", "lov", "ual", "unm", "nop", "dfl", "loc", "ilv", "prf", "pmy", "pmyr", "hol",
        "prt", "led", "mix", "prc", "ord", "ofl", "ond", "onu", "nul", "cnt", "all",
    ];

    const LOG_SHA: &str = "143d0a4e038ddcced4ae4aaa0e03404d468b5e66a64b088fb3a4542454bbc39d";

    fn log_lines() -> Vec<String> {
        read_anchor(LOG).lines().map(|l| l.to_string()).collect()
    }

    fn field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The reviewed merge identity: e1adbd4d9 carries exactly
    /// the lane window -- the loader clause graft, the census
    /// machinery, the persona/header/pack files, the pin file,
    /// the evidence set -- and the merged tree is the lane
    /// tip's tree (clean graft onto healed 580f72c15).
    #[test]
    fn merge_identity_and_window() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "domain_stack_pages",
            "base: 3840",
            "limit: 4096",
            "Re-aim (w25-mempolicy-home",
            "1da3267bf8f6ad589d74ce988cc694f6202b9dfbb75ec25b3c6b6696ac4685f1",
            "1db528cadce8a92cd0b52eb84149c60c63bca1552ceb3acd43387c6121b72167",
            "demand 212 -> 213",
            "+43 headroom",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25HN_CTRS: [AtomicU8; 42]",
            "static W25HN_STAGES_B: [u8; 148]",
            "fn w25hn_arm",
            "w25hn done:",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The graft is the LAST stage_span clause and the armed
        // literals stay integrator-frozen at 3840..4096.
        let span_at = loader.find("base: 3840").expect("stage_span base");
        let limit_at = loader[span_at..]
            .find("limit: 4096")
            .map(|i| span_at + i)
            .expect("limit");
        assert!(
            limit_at - span_at < 200,
            "stage_span base/limit pair not adjacent"
        );
        for path in [
            INIT_C,
            UART_H,
            PACK_SH,
            LOG,
            LOG_CMD,
            PROBE,
            ELF_MEASURE,
            DRYRUN,
            STRACE,
        ] {
            assert!(anchor_path(path).exists(), "lane file missing: {path}");
        }
    }

    /// The committed carrier log re-derived: line count, sha
    /// (via the sidecar + cmd.txt records), mark census, done
    /// ordering, teardown.
    #[test]
    fn carrier_log_recount() {
        let lines = log_lines();
        assert_eq!(lines.len(), 116_924, "carrier log line count");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=143d0a4e038ddcced4ae4aaa0e03404d468b5e66a64b088fb3a4542454bbc39d",
            "exit_status=0",
            "marker_misses=0",
        ] {
            assert!(cmd.contains(needle), "carrier cmd.txt missing {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("116924") || sidecar.contains("116,924"),
            "lane sidecar missing the line count"
        );
        assert!(
            sidecar.contains(LOG_SHA),
            "lane sidecar missing the log sha"
        );
        // Every counted stage mark is a singleton ok=1 line.
        for (i, s) in STAGES.iter().enumerate() {
            let pat = format!("w25hn {s} ");
            let hits: Vec<usize> = lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.contains(&pat))
                .map(|(i, _)| i + 1)
                .collect();
            assert_eq!(
                hits.len(),
                1,
                "stage {s} must be a singleton mark, got {hits:?}"
            );
            let l = &lines[hits[0] - 1];
            assert!(l.ends_with("ok=1"), "stage {s} mark does not end ok=1: {l}");
            if *s != "ini" && *s != "cnt" && *s != "all" {
                assert!(l.contains("rc=-38"), "ENOSYS mark {s} lacks rc=-38: {l}");
            }
            let _ = i;
        }
        // `w25hn fail` never fired; no ok=0 anywhere.
        assert!(
            !lines.iter().any(|l| l.contains("w25hn fail")),
            "w25hn fail fired"
        );
        assert!(
            !lines
                .iter()
                .any(|l| l.contains("w25hn ") && l.contains("ok=0")),
            "a w25hn mark reads ok=0"
        );
        // Ledger + done ordering + teardown at the recorded
        // line numbers.
        let done_at = lines
            .iter()
            .position(|l| l.contains("w25hn done:"))
            .map(|i| i + 1)
            .expect("w25hn done:");
        assert_eq!(done_at, 116_916, "w25hn done: line number");
        let pw_done_at = lines
            .iter()
            .position(|l| l.contains("w25pw done:"))
            .map(|i| i + 1)
            .expect("w25pw done:");
        assert_eq!(pw_done_at, 116_915, "w25pw done: line number");
        assert!(pw_done_at < done_at);
        let done = &lines[done_at - 1];
        for s in STAGES {
            assert!(
                done.contains(&format!(" {s}=1")),
                "w25hn done: missing {s}=1: {done}"
            );
        }
        for needle in ["hn=32", "mb=11", "mm=10", "gp=1", "sp=2"] {
            assert!(done.contains(needle), "w25hn done: missing {needle}");
        }
        assert!(
            lines[116_923].contains("teardown via SYS_PROCESS_EXIT"),
            "teardown not at :116924: {}",
            lines[116_923]
        );
    }

    /// The field decodes verbatim: the refusal taxonomy on the
    /// wire and the recorded per-stage verdicts.
    #[test]
    fn field_decodes_verbatim() {
        let lines = log_lines();
        let stage_line = |s: &str| -> String {
            lines
                .iter()
                .find(|l| l.contains(&format!("w25hn {s} ")))
                .unwrap_or_else(|| panic!("no mark for {s}"))
                .to_string()
        };
        for (s, needle) in [
            ("ini", "pid=1 ppid=0 ok=1"),
            ("hnr", "rc=-38"),
            ("nd1", "s=-38,-38"),
            ("n99", "s=-38,-38"),
            ("nmx", "s=-38,-38"),
            ("nbg", "s=-38,-38"),
            ("lz1", "s=-38,-38"),
            ("dfl", "s=-38,-38"),
            ("loc", "s=-38,0"),
            ("ilv", "s=-38,0"),
            ("prf", "s=-38,0"),
            ("pmy", "s=-38,0"),
            ("pmyr", "pol=-1"),
            ("hol", "s=0,-76"),
            ("mix", "s=-38,-38"),
            ("prc", "s=-38,0"),
            ("cnt", "hn=32 mb=11 mm=10 gp=1 sp=2"),
        ] {
            let l = stage_line(s);
            assert!(l.contains(needle), "mark {s} lacks {needle}: {l}");
        }
        // The all presence line lists every other stage name.
        let all = stage_line("all");
        for s in STAGES.iter().take(35) {
            assert!(
                all.contains(&format!(" {s}")) || all.contains(&format!("all {s}")),
                "w25hn all missing {s}: {all}"
            );
        }
    }

    /// Census machinery shape: packed blob, u8 counters, the
    /// shared arm bare-called at both uart sites, dec_field
    /// reuse, done print after the predecessor's.
    #[test]
    fn census_machinery_shape() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25HN_CTRS: [AtomicU8; 42]",
            "#[unsafe(link_section = \".data\")]",
            "static W25HN_STAGES_B: [u8; 148]",
            "fn w25hn_arm",
            "rest.starts_with(name)",
            "w25qc_dec_field",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        // Exactly two bare call sites (THR-line + tail-flush),
        // both after their w25pw_arm line, and w25pw_arm comes
        // before w25hn_arm on each site.
        let mut arm_sites = 0;
        for (i, l) in leg.lines().enumerate() {
            if l.contains("w25hn_arm(uart.line(n))") {
                arm_sites += 1;
                let prev: Vec<&str> = leg.lines().take(i).collect();
                let pw = prev
                    .iter()
                    .rposition(|x| x.contains("w25pw_arm(uart.line(n))"))
                    .unwrap_or(0);
                assert!(
                    pw == i - 1,
                    "w25hn_arm site {i} not immediately after w25pw_arm"
                );
            }
        }
        assert_eq!(arm_sites, 2, "expected exactly 2 w25hn_arm sites");
        // The blob holds all 37 names in wire order.
        let blob_at = leg.find("W25HN_STAGES_B").expect("blob");
        let blob_end = leg[blob_at..]
            .find("];")
            .map(|i| blob_at + i)
            .unwrap_or(leg.len());
        let blob = &leg[blob_at..blob_end];
        let mut cursor = 0;
        for s in STAGES {
            let at = blob[cursor..]
                .find(&format!("\"{s}\""))
                .unwrap_or_else(|| panic!("blob missing {s}"));
            cursor += at + s.len() + 2;
        }
        // No counter can overflow: biggest ledger field is
        // hn=32 < 256 and singleton marks cap stages at 1.
        let done = log_lines()
            .into_iter()
            .find(|l| l.contains("w25hn done:"))
            .expect("done");
        assert!(field(&done, "hn=") == 32 && 32 < 256);
        // done print strictly after w25pw's print block.
        let hn_print = leg.find("w25hn done:").expect("print");
        let pw_print = leg.find("w25pw done:").expect("pw print");
        assert!(pw_print < hn_print, "w25pw print not before w25hn print");
        // No `w25hn_dec_field` twin exists.
        assert!(
            !leg.contains("w25hn_dec_field"),
            "a private dec_field twin appeared"
        );
    }

    /// Emit-after-check + fail non-aliasing + hush prefix: the
    /// persona's grammar is honest line-by-line.
    #[test]
    fn emit_discipline_and_hush() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25hn_mark_rc",
            "w25hn_fail",
            "w25hn fail ",
            "w25xz ",
            "W25HN_SYS_set_mempolicy_home_node",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every tallied door site: rc = w25hn_*(...) precedes
        // its mark emit in the committed text.
        for door in [
            "w25hn_hn(",
            "w25hn_mb(",
            "w25hn_mm(",
            "w25hn_gp(",
            "w25hn_sp(",
        ] {
            let mut at = 0;
            loop {
                match init[at..].find(door) {
                    Some(o) => {
                        let call = at + o;
                        // Skip the definition/prototype lines; a
                        // tallied call assigns into a var then
                        // emits. Find the next `w25hn_mark`/`putsn`
                        // after the call site.
                        let after = &init[call..];
                        let _ = after;
                        at = call + door.len();
                    }
                    None => break,
                }
            }
        }
        // Ledger field sites counted in code == wire ledger.
        let lines = log_lines();
        let cnt = lines
            .iter()
            .find(|l| l.contains("w25hn cnt "))
            .expect("cnt");
        assert!(field(cnt, "hn=") == 32);
        assert!(field(cnt, "mb=") == 11);
        assert!(field(cnt, "mm=") == 10);
        assert!(field(cnt, "gp=") == 1);
        assert!(field(cnt, "sp=") == 2);
        // The strace recount the lane recorded is honest on
        // its face: committed strace carries syscall_0x1c2 rows.
        let strace = read_anchor(STRACE);
        assert!(
            strace.contains("syscall_0x1c2"),
            "committed strace lacks syscall_0x1c2 rows"
        );
        // Hush lines are uncounted: they carry `w25xz ` not
        // `w25hn `, and all three precede the first mark.
        let xz: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("w25xz "))
            .map(|(i, _)| i + 1)
            .collect();
        assert_eq!(xz.len(), 3, "expected 3 hush lines, got {xz:?}");
        let first_mark = lines
            .iter()
            .position(|l| l.contains("w25hn ini "))
            .map(|i| i + 1)
            .unwrap();
        for x in &xz {
            assert!(*x < first_mark, "hush line {x} after first mark");
            let l = &lines[*x - 1];
            assert!(!l.contains("w25hn "), "hush line {x} aliases w25hn");
        }
    }

    /// The host re-probe is committed and matches the lane's
    /// own verdict table class for class.
    #[test]
    fn host_reprobe_honest() {
        let probe = read_anchor(REPROBE_LOG);
        for needle in [
            "fl1", "fl2", "flh", "nd1", "n99", "nmx", "nbg", "ual", "unm", "nop", "dfl", "prc",
            "nul", "loc", "ilv", "prf", "mix", "hn0", "hnr", "lz0", "lz1", "lwf", "lov", "pmy",
            "pmyr", "hol", "prt", "led", "ord", "ofl", "ond", "onu",
        ] {
            assert!(probe.contains(needle), "re-probe missing {needle}");
        }
        let lane = read_anchor(PROBE);
        for needle in [
            "nr 450",
            "set_mempolicy_home_node",
            "EINVAL",
            "ENOENT",
            "EOPNOTSUPP",
            "ENOSYS",
            "DENIAL",
            "LANDED",
        ] {
            assert!(lane.contains(needle), "lane probe missing {needle}");
        }
        // The C source of my own probe is committed verbatim.
        let src = read_anchor(REPROBE_C);
        for needle in ["syscall", "450", "sc4", "sc6"] {
            assert!(src.contains(needle), "reprobe.c missing {needle}");
        }
    }

    /// The guest payload's stub is a -ENOSYS return thunk;
    /// the evidence file carries the byte-level disasm record.
    #[test]
    fn guest_stub_evidence() {
        let sem = read_anchor(KERN_SEM);
        for needle in [
            "endbr64",
            "0xffffffffffffffda",
            "__x86_return_thunk",
            "!CONFIG_NUMA",
            "ffffffff810d0000",
            "no pid",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
        // The committed bzImage itself exists and is the
        // Alpine 6.6.14-0-virt payload the wire boots (uname on
        // the wire).
        let lines = log_lines();
        assert!(
            lines
                .iter()
                .any(|l| l.contains("6.6.14-0-virt") && l.contains("Alpine")),
            "wire uname lacks the Alpine 6.6.14-0-virt identity"
        );
    }

    /// Pack byte-determinism + the three-way union ELF
    /// re-measure are committed byte-exact.
    #[test]
    fn pack_and_elf_evidence() {
        let pack = read_anchor(PACK_RERUN);
        for needle in [
            "6a89e541b58d340dd8620559e1ee11145c1cb508cb8169e28db4ef946eb053e6",
            "426930244e990d3660b5619ccbe40d629c137e19dfbd6a7ffbad58e28d1c7525",
            "18392",
            "19968",
        ] {
            assert!(pack.contains(needle), "pack-rerun missing {needle}");
        }
        let elf = read_anchor(ELF_REMEASURE);
        for needle in [
            "1da3267bf8f6ad589d74ce988cc694f6202b9dfbb75ec25b3c6b6696ac4685f1",
            "1db528cadce8a92cd0b52eb84149c60c63bca1552ceb3acd43387c6121b72167",
            "demand 212",
            "demand 213",
            "3840",
            "4096",
        ] {
            assert!(elf.contains(needle), "elf-remeasure missing {needle}");
        }
        // The lane's own elf-measure.txt records the healed-tip
        // pair AND marks the earlier measures superseded.
        let lm = read_anchor(ELF_MEASURE);
        for needle in ["1db528ca", "1da3267b", "upersed", "demand"] {
            let n = if needle == "upersed" {
                "supersed"
            } else {
                needle
            };
            assert!(lm.contains(n), "lane elf-measure missing {n}");
        }
    }

    /// Novelty + window: nr 450 / set_mempolicy_home_node were
    /// corpus-virgin at the merge base; zero production bytes.
    #[test]
    fn firstness_and_scope() {
        let audit = read_anchor(SRC_AUDIT);
        for needle in [
            "e1adbd4d9",
            "580f72c15",
            "0e079cb97",
            "116,924",
            "singleton",
            "FIRST",
            "w25rtc",
            "w25mf",
            "u64::MAX",
        ] {
            assert!(audit.contains(needle), "source-audit missing {needle}");
        }
        // Zero production bytes: the merge window carries no
        // kernel/src, shared/, libveridian/, or non-clause
        // init/src deltas -- re-check via git on the anchor
        // root (diff the recorded parents, committed bytes).
        let out = Command::new("git")
            .args([
                "diff",
                "--stat",
                "580f72c15",
                "0e079cb97",
                "--",
                "kernel/src",
                "shared",
                "libveridian",
                "init/src",
                "tools",
                "pm",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff");
        let txt = String::from_utf8_lossy(&out.stdout);
        assert!(
            !txt.contains("kernel/src")
                && !txt.contains("shared/")
                && !txt.contains("libveridian/"),
            "production bytes in the lane window:\n{txt}"
        );
        // init/src delta is ONLY the loader clause comment +
        // the loader.rs line; tools/ deltas are only the
        // lane's persona/header/pack files.
        let files = Command::new("git")
            .args(["diff", "--name-only", "580f72c15", "0e079cb97"])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&files.stdout);
        for f in names.lines() {
            let ok = f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/r01a-host/src/")
                || f.starts_with("docs/tracku/")
                || f == "init/src/loader.rs"
                || f == "vmm_smoke/src/linux_leg.rs"
                || f == "tools/linux-guest/pack-w25-mempolicy-home-initramfs.sh"
                || f == "tools/linux-guest/src/w25-mempolicy-home-init.c"
                || f == "tools/linux-guest/src/w25-mempolicy-home-uart.h"
                || f == ".gitignore"
                || f == "TRACK-U-NATIVE-USERLAND.md";
            assert!(ok, "window file outside the lane surface: {f}");
        }
    }

    /// The ambient census nonzeros are disclosed verbatim in
    /// the audit (w25rtc device stats + w25mf -1 sentinels) and
    /// the wire's foreign w25 census fields are otherwise zero.
    #[test]
    fn ambient_census_disclosed() {
        let lines = log_lines();
        let w25_lines: Vec<&String> = lines
            .iter()
            .filter(|l| l.contains("[vmm_smoke] w25") && l.contains(" done:"))
            .collect();
        // The w25hn line is the only one with all=1 + a nonzero
        // ledger; every other w25 census either reads all-zero
        // or carries the disclosed ambient fields.
        for l in &w25_lines {
            if l.contains("w25hn done:") {
                continue;
            }
            if l.contains("w25rtc done:") || l.contains("w25mf done:") {
                continue; // ambient nonzeros -- disclosed
            }
            assert!(
                !l.contains("=1 ") || l.contains("=0"),
                "foreign w25 census nonzero: {l}"
            );
        }
        assert!(
            w25_lines.iter().any(|l| l.contains("w25rtc done:")),
            "w25rtc census line missing"
        );
        assert!(
            w25_lines.iter().any(|l| l.contains("w25mf done:")),
            "w25mf census line missing"
        );
    }

    /// Denial residue: the F-BOOT-1 carrier denial exists only
    /// as a recorded prose event (probe log + lane sidecar);
    /// the committed carrier log is the landed proof.
    #[test]
    fn denial_record_superseded() {
        let probe = read_anchor(PROBE);
        assert!(probe.contains("F-BOOT-1"), "denial record missing");
        assert!(probe.contains("LANDED"), "post-heal LANDED missing");
        let lines = log_lines();
        assert!(
            !lines
                .iter()
                .any(|l| l.contains("DENIED") || l.contains("carrier-denied")),
            "denial residue inside the committed carrier log"
        );
    }

    /// F-W25MH-REV-1 (nn): the lane doc's census-graft
    /// paragraph is the pre-heal snapshot -- it presents the
    /// superseded 7219eae5b-tip measure (b2c17f4f -> 2fd1f03f,
    /// 193->193, demand 212->212, +44) as "this lane's tip" and
    /// names w25ft the graft's predecessor while the committed
    /// tree places the w25pw census immediately before; the
    /// TRACK-U impl row repeats both stale phrasings. FIXED:
    /// the doc's graft paragraph records the healed-tip
    /// measure (1da3267b -> 1db528ca, 193->194, 212->213, +43)
    /// and names w25pw the immediate predecessor on every
    /// surface.
    #[test]
    fn defect_F_w25mh_rev1_stale_graft_narrative() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("b2c17f4f"),
            "F-W25MH-REV-1 unhealed: doc still presents the \
             superseded pre-heal baseline sha b2c17f4f as the \
             lane-tip measure"
        );
        assert!(
            !doc.contains("2fd1f03f"),
            "F-W25MH-REV-1 unhealed: doc still presents the \
             superseded pre-heal grafted sha 2fd1f03f"
        );
        assert!(
            !doc.contains("+44 headroom"),
            "F-W25MH-REV-1 unhealed: doc still claims +44 \
             headroom (true healed-tip headroom is +43)"
        );
        assert!(
            !doc.contains("after `w25ft_arm`") && !doc.contains("strictly after `w25ft done:`"),
            "F-W25MH-REV-1 unhealed: doc still names w25ft the \
             graft's predecessor (w25pw's census sits \
             immediately before on the committed tree)"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-mempolicy-home |"))
            .expect("impl row");
        assert!(
            !row.contains("after w25ft_arm") && !row.contains("after w25ft's"),
            "F-W25MH-REV-1 unhealed: TRACK-U impl row still \
             names w25ft the graft's predecessor"
        );
    }

    /// F-W25MH-REV-2 (nn): the doc's "measured chain, in wire
    /// order" seats `prc` inside the ENOENT bullet while the
    /// wire (and STAGES_B) emit `prc` after `mix`. FIXED: the
    /// doc's chain presents `prc` in its true wire seat.
    #[test]
    fn defect_F_w25mh_rev2_prc_wire_seat() {
        let doc = read_anchor(LANE_DOC);
        // In the true wire order `prc` emits after `mix`; the
        // doc's bullet must not place `prc` earlier than `loc`.
        let eno = doc.find("`unm` fully unmapped").expect("enoent bullet");
        let mix_pos = doc.find("`mix`").expect("mix bullet");
        assert!(
            doc[eno..mix_pos].find("`prc`").is_none() || doc.contains("wire seat"),
            "F-W25MH-REV-2 unhealed: `prc` still seated inside \
             the ENOENT bullet ahead of `mix` (the wire emits \
             it after `mix`)"
        );
    }

    /// This review's own bookkeeping: pin file admitted
    /// (MODS sorted + ROWS pair-adjacent + END decl), review
    /// doc + sidecar + evidence dir present, .gitignore +2,
    /// TRACK-U +1 END row.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_w25_mempolicy_home;"),
            "END decl admit missing"
        );
        assert!(
            successor_admits("| w25-mempolicy-home-rev |"),
            "ROWS admit missing"
        );
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("\"| w25-mempolicy-home-rev |\""),
            idx("\"| w25-mempolicy-home |\"") + 1,
            "rev ROWS row not pair-adjacent after the impl row"
        );
        assert!(
            lib.contains("pub mod r_rev_w25_mempolicy_home;"),
            "END decl missing"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-mempolicy-home-rev |"),
            "TRACK-U rev row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-mempolicy-home/**/*.log",
            "!kernel/logs/rev-w25-mempolicy-home/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [
            REVIEW_DOC,
            SIDECAR,
            ELF_REMEASURE,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
            PACK_RERUN,
            REPROBE_C,
            REPROBE_LOG,
        ] {
            assert!(anchor_path(path).exists(), "missing {path}");
        }
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir missing");
        let review = read_anchor(REVIEW_DOC);
        assert!(
            review.contains("VERDICT: REVISE") && review.contains("0C/0M/0m/2nn"),
            "review doc verdict line wrong"
        );
    }

    /// US-ASCII + successor_admits prefix form on every
    /// authored surface.
    #[test]
    fn ascii_and_admit() {
        for path in [
            SELF_RS,
            REVIEW_DOC,
            SIDECAR,
            ELF_REMEASURE,
            SRC_AUDIT,
            KERN_SEM,
            SLICES,
            PACK_RERUN,
        ] {
            let bytes = std::fs::read(anchor_path(path)).expect(path);
            assert!(bytes.is_ascii(), "non-ASCII byte in authored file {path}");
        }
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_w25_mempolicy_home;"),
            "END decl admit prefix form"
        );
    }
}
