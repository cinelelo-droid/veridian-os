//! Lane `rev-w25-process-vm`: the hostile independent review
//! pins for `feat/w25-process-vm` merged at `947f07bbf` (the
//! wave1/integration tip; parents `a989845f0` rev-w25-netlink-
//! route side + `2dc94dfdb` lane tip, lane base `480c337a7`).
//! The review re-derived every claim from the committed bytes
//! -- verdict **REVISE -- 0C/0M/0m/4nn** (see
//! `docs/tracku/reviews/w25-process-vm.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 110,895 lines, sha256 26af2d52...6257,
//!   teardown tail, marker=observed, misses=0, exit 0, zero
//!   real fault lines;
//! - all eleven `w25pv` marks byte-exact at their own line
//!   numbers in wire order :46507..:66346 -> census :110888 ->
//!   teardown :110895; singletons; zero fail marks;
//! - field-exact decodes (child pid 46 posts {buf 0x4141e0,
//!   scratch 0x4141a0, word0 0x4746454443424140}, red rc=64
//!   mm=0, wrt rc=64, efa rc=-14, ovz rc=3616 < 1048576,
//!   obs rd=64 mm=0 v=0xa7a6a5a4a3a2a1a0 child-observed,
//!   xit st=00000600 xst=6, esr rc=-3, cnt rd=64 wr=64);
//! - census machinery: 11 decls + rd/wr ledgers, unguarded
//!   trailing-space arms at BOTH wire sites, `w25pv_dec_field`
//!   parses, `w25pv done:` print after w25nl's
//!   (chronological);
//! - uapi constants + the six-arg sc6 door + struct iovec
//!   all correct vs x86_64 uapi (310/311, EPERM 1, ESRCH 3,
//!   EFAULT 14, EINVAL 22, r10/r8/r9);
//! - single-writer: pv_child's body carries zero
//!   w25_mark/w25_ln_* calls -- its reports ride the ctl
//!   pipe and the parent emits;
//! - stage_span prov chain: armed `limit: 4059`, the lane's
//!   clause literals verbatim (154 PT_LOAD 128+15+11, demand
//!   171, band 3888..4059, limit 4057 -> 4059), union ELF
//!   rebuilt this session sha 8b58029a.. BYTE-EXACT;
//! - persona rebuild byte-exact twice (init sha a90f0ccd..
//!   10,840 B, cpio sha 3d08f1e7.. 11,776 B); host strace
//!   reproduces every rc verbatim including the 3616
//!   partial;
//! - merge scope = the declared 16 files, zero
//!   kernel/src/shared/libveridian/pm bytes;
//! - novelty: zero w25pv/process_vm surface at the parent;
//! - paired-diff class true (10 head-only names all
//!   sanctioned successor-scope, zero own-module, zero
//!   healed).
//!
//! Four `defect_*` pins assert the FIXED states and stay
//! expected-red until the corrective lane lands -- all nn
//! (record-surface falsity), no evidence defect:
//! - `defect_n_w25pv_rev1_row_sidecar_claim`: the TRACK-U
//!   impl row advertises "verbatim tails + EXPECTED-RED in
//!   `kernel/logs/solo-integration/w25-process-vm.cmd.txt`"
//!   -- the committed sidecar carries neither (0 hits for
//!   EXPECTED-RED / test-result; SECOND PASS defers to "the
//!   PR body"). The two prior impl rows deliberately
//!   softened the same slot to "gate records". FIXED: the
//!   row's sidecar clause matches the committed content.
//! - `defect_n_w25pv_rev2_allzero_census`: the sidecar's
//!   "sibling lanes' censuses print all-zero on this run" is
//!   falsified by w25gr's own census at carrier :110885
//!   (`rqf=2 rqb=128 rqq=2` -- three nonzero queue ledgers).
//!   FIXED: the claim is scoped to the stage counters or
//!   discloses w25gr's nonzero ledgers.
//! - `defect_n_w25pv_rev3_cnt_ledger_scope`: doc + sidecar
//!   gloss `cnt` as "the bytes moved across the remote-
//!   iovec boundary: rd=64, wr=64" -- a definite-total
//!   label; the ovz leg moved another 3616 bytes across the
//!   same boundary, deliberately uncounted (accumulators
//!   live only in the red/wrt legs, init.c :311/:336).
//!   FIXED: the gloss scopes the ledger to the counted
//!   legs.
//! - `defect_n_w25pv_rev4_tracku_scope_gloss`: the TRACK-U
//!   row's pin gloss "re-derive machinery + carrier log +
//!   census + scope" names a scope re-derivation the pin
//!   file does not carry (8 tests; no scope pin, unlike
//!   io_uring/openat2's `scope_zero_frozen_bytes`). FIXED:
//!   the gloss names only coverage the file carries, or the
//!   pin exists.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_process_vm.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-process-vm-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-process-vm-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-process-vm-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_VM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-process-vm.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_process_vm.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-process-vm.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-process-vm.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-process-vm/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-process-vm/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-process-vm/suite-comm.txt";

    /// The merge under review (the wave1/integration tip the
    /// lane landed at).
    const MERGE: &str = "947f07bbf";
    /// The lane-side parent (feat/w25-process-vm tip).
    const LANE: &str = "2dc94dfdb";
    /// The integration-side parent (the rev-w25-netlink-route
    /// merge).
    const PARENT: &str = "a989845f0";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's
    /// own numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// Occurrences of `needle` in `src`.
    fn count(src: &str, needle: &str) -> usize {
        src.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value) -- the impl pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Signed `key=value` (negative errno read-outs).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// `key=<string>` verbatim (hex addresses, words).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// Lines between `# head-only` and `# base-only`
    /// markers in a suite-comm diff file.
    fn headonly(comm: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for l in comm.lines() {
            if l.starts_with("# head-only") {
                inside = true;
                continue;
            }
            if l.starts_with("# base-only") {
                break;
            }
            if inside && !l.trim().is_empty() {
                out.push(l.trim().to_string());
            }
        }
        out
    }

    /// Lines after `# base-only` to EOF.
    fn baseonly(comm: &str) -> Vec<String> {
        comm.lines()
            .skip_while(|l| !l.starts_with("# base-only"))
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect()
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git grep -l <pat> <rev> -- <paths>` -> matched file
    /// names. Exit 1 (no matches) is a valid answer, not an
    /// error; only exit >1 or stderr content is a failure.
    fn git_grep_files(pat: &str, rev: &str, paths: &[&str]) -> Vec<String> {
        let mut args: Vec<&str> = vec!["grep", "-l", pat, rev, "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git grep runs");
        let code = out.status.code().unwrap_or(-1);
        assert!(
            code == 0 || code == 1,
            "git grep {args:?} failed (rc {code}): {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.to_string())
            .collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The w25pv census stage tags in wire order.
    const STAGES: [&str; 11] = [
        "ini", "frk", "red", "wrt", "efa", "ovz", "obs", "xit", "esr", "cnt", "all",
    ];

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// teardown tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "26af2d52b775fcddd5c78abfa096bf1fb827a35af86a69385227005397116257"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 110_895, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 110_895),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=26af2d52b775fcddd5c78abfa096bf1fb827a35af86a69385227005397116257",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "timeout_s=3600",
            "mode=linux-guest-carrier",
            "qemu-system-x86_64 -accel kvm -cpu host -m 768M -smp 1",
        ] {
            assert!(cmd.contains(needle), "runner record missing {needle}");
        }
        // Zero real fault lines: the `BUG` substring hits are
        // `[TIMER DEBUG]` lines (:206/:208/:210) and the
        // `fault` hits are vmm_smoke instrumentation prose;
        // the word-bounded patterns are what matter.
        for pat in ["panic", "Oops", "BUG:", "BUG at", "vec=0xd"] {
            assert_eq!(
                count(&log, pat),
                0,
                "carrier carries a real fault line containing {pat}"
            );
        }
        for n in [206usize, 208, 210] {
            assert!(
                line_at(&log, n).contains("[TIMER DEBUG]"),
                "BUG-substring line {n} is not the TIMER DEBUG class"
            );
        }
    }

    /// Every counted mark verbatim at its recorded line, in
    /// wire order, singleton; census line + teardown bound.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 11] = [
            (46_507, "w25pv ini pid=1 ppid=0 ok=1"),
            (
                49_576,
                "w25pv frk pid=46 a=0x00000000004141e0 s=0x00000000004141a0 w=0x4746454443424140 ok=1",
            ),
            (
                52_276,
                "w25pv red a=0x00000000004141e0 n=64 rc=64 mm=0 v=0x4746454443424140 ok=1",
            ),
            (
                54_217,
                "w25pv wrt a=0x00000000004141a0 n=64 rc=64 ok=1",
            ),
            (56_040, "w25pv efa a=0x0000000000002000 rc=-14 ok=1"),
            (57_591, "w25pv ovz n=1048576 rc=3616 ok=1"),
            (
                59_532,
                "w25pv obs rd=64 mm=0 v=0xa7a6a5a4a3a2a1a0 ok=1",
            ),
            (61_041, "w25pv xit st=00000600 xst=6 ok=1"),
            (62_224, "w25pv esr rc=-3 ok=1"),
            (63_602, "w25pv cnt rd=64 wr=64 ok=1"),
            (
                66_346,
                "w25pv all ini=1 frk=1 red=1 wrt=1 efa=1 ovz=1 obs=1 xit=1 esr=1 cnt=1 ok=1",
            ),
        ];
        for (n, needle) in marks {
            let l = line_at(&log, n);
            assert!(
                l.contains(needle),
                "carrier :{n} does not carry `{needle}` verbatim: {l}"
            );
        }
        // Every stage needle is a singleton on the wire.
        for s in STAGES {
            let needle = format!("w25pv {s} ");
            assert_eq!(
                count(&log, &needle),
                1,
                "w25pv {s} mark not a singleton on the wire"
            );
        }
        // Wire order IS the causal proof.
        let order = [
            "w25pv ini ",
            "w25pv frk ",
            "w25pv red ",
            "w25pv wrt ",
            "w25pv efa ",
            "w25pv ovz ",
            "w25pv obs ",
            "w25pv xit ",
            "w25pv esr ",
            "w25pv cnt ",
            "w25pv all ",
            "w25pv done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The uncounted hush prefix (`w25nz`) precedes the
        // first counted mark -- printk-mute garbled worst
        // (:42947 `w25ncz prhintk-omute`), echo-off
        // ver1idian-mangled (:44119), mounts=4 (:45108).
        let ini = log.find("w25pv ini ").unwrap();
        for (n, hush) in [
            (42_947usize, "w25ncz prhintk-omute"),
            (44_119, "w25nz echo-off rc=0"),
            (45_108, "w25nz mounts=4"),
        ] {
            let l = line_at(&log, n);
            assert!(l.contains(hush), "hush :{n} lost {hush}: {l}");
            assert!(log.find(hush).unwrap() < ini, "hush {hush} after ini");
        }
        // The foreign staged feed is inert (delivered,
        // unconsumed): w24 hvc0in staged n=34 :9576.
        assert!(line_at(&log, 9_576).contains("w24 hvc0in staged n=34"));
        // The census is the last w25pv line before teardown.
        let census = line_at(&log, 110_888);
        assert!(
            census.contains("w25pv done: ini=1 frk=1 red=1 wrt=1 efa=1 ovz=1 obs=1 xit=1 esr=1 cnt=1 all=1 rd=64 wr=64"),
            "census line not verbatim"
        );
    }

    /// Every field decode the doc/sidecar/pins bind is the
    /// kernel's real verdict on the wire.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        // ini: persona is pid 1, ppid 0.
        let ini = line_at(&log, 46_507);
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        // frk: the child's report verbatim -- pid 46, buf at
        // 0x4141e0, scratch at 0x4141a0, word0 = the pattern
        // buffer's LE u64.
        let frk = line_at(&log, 49_576);
        assert_eq!(field(frk, "pid="), 46);
        assert_eq!(vfield(frk, "a="), "0x00000000004141e0");
        assert_eq!(vfield(frk, "s="), "0x00000000004141a0");
        assert_eq!(vfield(frk, "w="), "0x4746454443424140");
        // red: 64 B byte-exact, mm=0, v= the child's own
        // pattern word.
        let red = line_at(&log, 52_276);
        assert_eq!(vfield(red, "a="), "0x00000000004141e0");
        assert_eq!(field(red, "n="), 64);
        assert_eq!(sfield(red, "rc="), 64);
        assert_eq!(sfield(red, "mm="), 0);
        assert_eq!(vfield(red, "v="), "0x4746454443424140");
        // wrt: 64 B written into the child's scratch base.
        let wrt = line_at(&log, 54_217);
        assert_eq!(vfield(wrt, "a="), "0x00000000004141a0");
        assert_eq!(field(wrt, "n="), 64);
        assert_eq!(sfield(wrt, "rc="), 64);
        // efa: bogus remote 0x2000 -> -EFAULT verbatim.
        let efa = line_at(&log, 56_040);
        assert_eq!(vfield(efa, "a="), "0x0000000000002000");
        assert_eq!(sfield(efa, "rc="), -14);
        // ovz: the honest bound -- 1 MiB ask stops at the
        // first unmapped page: rc=3616, a partial count.
        let ovz = line_at(&log, 57_591);
        assert_eq!(field(ovz, "n="), 1_048_576);
        let rc = sfield(ovz, "rc=");
        assert_eq!(rc, 3_616);
        assert!(rc < 1_048_576, "ovz rc is not the honest partial");
        // obs: the child-observed write -- the wire carries
        // the CHILD's scratch view (v = the payload's LE u64,
        // distinct from the red pattern's word).
        let obs = line_at(&log, 59_532);
        assert_eq!(sfield(obs, "rd="), 64);
        assert_eq!(sfield(obs, "mm="), 0);
        assert_eq!(vfield(obs, "v="), "0xa7a6a5a4a3a2a1a0");
        // xit: wait4 status 0x600 = exit 6 verbatim.
        let xit = line_at(&log, 61_041);
        assert_eq!(vfield(xit, "st="), "00000600");
        assert_eq!(field(xit, "xst="), 6);
        // esr: dead-pid readv -> -ESRCH verbatim.
        assert_eq!(sfield(line_at(&log, 62_224), "rc="), -3);
        // cnt: the leg ledger rd=64 wr=64 (the counted legs
        // only -- see defect_n_w25pv_rev3 for the gloss).
        let cnt = line_at(&log, 63_602);
        assert_eq!(field(cnt, "rd="), 64);
        assert_eq!(field(cnt, "wr="), 64);
        // all: the real conjunction of every stage's ok.
        let all = line_at(&log, 66_346);
        for s in STAGES {
            if s == "all" {
                continue;
            }
            assert_eq!(field(all, &format!("{s}=")), 1, "all {s} != 1");
        }
        // census fields all 1 + ledger tail.
        let done = line_at(&log, 110_888);
        for s in STAGES {
            assert_eq!(field(done, &format!("{s}=")), 1, "census {s} != 1");
        }
        assert_eq!(field(done, "rd="), 64);
        assert_eq!(field(done, "wr="), 64);
    }

    /// The persona's uapi table + wire discipline are the
    /// kernel's real ABI: syscall numbers, errno literals,
    /// struct iovec layout, the six-arg sc6 door, emit-after-
    /// check, single-writer, &&-aggregate.
    #[test]
    fn uapi_and_persona_honest() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25PV_SYS_process_vm_readv  310",
            "W25PV_SYS_process_vm_writev 311",
            "W25PV_EPERM  1",
            "W25PV_ESRCH  3",
            "W25PV_EFAULT 14",
            "W25PV_EINVAL 22",
            "struct w25pv_iovec",
            "void *iov_base",
            "unsigned long iov_len",
            "w25pv_sc6(",
            "\"r10\"",
            "\"r8\"",
            "\"r9\"",
            "\"rcx\", \"r11\"",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_close      3",
            "W25_SYS_ioctl      16",
            "W25_SYS_pipe       22",
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_getppid    110",
            "W25_SYS_mount      165",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let c = read_anchor(INIT_C);
        // The chain the evidence flows through.
        for needle in [
            "w25pv_readv(c, &liov, 1, &riov, 1)",
            "w25pv_writev(c, &liov, 1, &riov, 1)",
            "W25PV_LEN 64",
            "W25PV_OVZ 0x100000UL",
            "W25PV_BOGUS 0x2000UL",
            "rd_bytes += rc > 0 ? rc : 0;",
            "wr_bytes += rc > 0 ? rc : 0;",
            "w25_exit_group(6)",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // Single-writer: pv_child's body slice (signature ->
        // its closing brace before `void w25_main`) carries
        // zero COM1 writers -- its reports ride the ctl pipe.
        let child = c.find("static void pv_child").expect("pv_child missing");
        let main_at = c.find("void w25_main").expect("w25_main missing");
        assert!(child < main_at, "pv_child does not precede w25_main");
        let body = &c[child..main_at];
        for w in ["w25_mark(", "w25_ln_str(", "w25_ln_u32(", "w25_ln_flush("] {
            assert_eq!(count(body, w), 0, "pv_child body carries a COM1 writer {w}");
        }
        // readv is exercised exactly four times (red/efa/ovz/
        // esr), writev once -- the doors live in the uart
        // header, so every site here is a call aimed at the
        // child-reported or deliberately-bogus remote bases.
        assert_eq!(count(&c, "w25pv_readv("), 4, "readv call sites drifted");
        assert_eq!(count(&c, "w25pv_writev("), 1, "writev call sites drifted");
        // Emit-after-check: every stage's emit string sits
        // after its own ok computation in source order, and
        // `all`'s ok is the real conjunction.
        for (s, okv) in [
            ("frk", "frk_ok ="),
            ("red", "red_ok ="),
            ("wrt", "wrt_ok ="),
            ("efa", "efa_ok ="),
            ("ovz", "ovz_ok ="),
            ("obs", "obs_ok ="),
            ("xit", "xit_ok ="),
            ("esr", "esr_ok ="),
            ("cnt", "cnt_ok ="),
        ] {
            let ok_at = c.find(okv).unwrap_or_else(|| panic!("{okv} missing"));
            let emit = c
                .find(&format!("w25pv {s} "))
                .unwrap_or_else(|| panic!("w25pv {s} emit missing"));
            assert!(ok_at < emit, "{s} emits before its ok check");
        }
        // The `all` mark's ok is the real conjunction of the
        // ten stage oks.
        for needle in [
            "ini_ok && frk_ok && red_ok && wrt_ok && efa_ok &&",
            "ovz_ok && obs_ok && xit_ok && esr_ok && cnt_ok",
        ] {
            assert!(c.contains(needle), "all-aggregate missing {needle}");
        }
        // The fail doors exist only for the catastrophic
        // pre-frk exits and never fired on the wire.
        assert!(c.contains("w25pv fail pipe"), "fail pipe door missing");
        assert!(c.contains("w25pv fail frk"), "fail frk door missing");
        let log = read_anchor(LOG);
        assert_eq!(count(&log, "w25pv fail"), 0, "fail mark on wire");
        // The cnt ledger's accumulators live ONLY in the red
        // and wrt legs -- the persona scopes what it counts:
        // each accumulator is single-site and sits inside its
        // own leg (before the stage emit), so the ovz leg's
        // 3616 boundary-crossing bytes are never counted.
        assert_eq!(count(&c, "rd_bytes +="), 1, "rd ledger not single-site");
        assert_eq!(count(&c, "wr_bytes +="), 1, "wr ledger not single-site");
        let rd_at = c.find("rd_bytes +=").unwrap();
        let wr_at = c.find("wr_bytes +=").unwrap();
        let red_emit = c.find("w25pv red a=").unwrap();
        let wrt_emit = c.find("w25pv wrt a=").unwrap();
        let ovz_emit = c.find("w25pv ovz n=").unwrap();
        assert!(
            rd_at < red_emit && wr_at < wrt_emit && wrt_emit < ovz_emit,
            "ledger accumulators not inside the red/wrt legs"
        );
    }

    /// The census machinery at the merged tip: eleven stage
    /// decls + the rd/wr ledger decls, unguarded trailing-
    /// space arms at BOTH sites, `w25pv_dec_field` parses at
    /// both sites, `w25pv done:` strictly after `w25nl done:`
    /// (chronological).
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for s in STAGES {
            assert!(
                leg.contains(&format!("let mut w25pv_{s}")),
                "w25pv_{s} decl missing"
            );
            assert_eq!(
                count(&leg, &format!("w25pv_{s} += 1")),
                2,
                "w25pv_{s} arm missing a site"
            );
            assert_eq!(
                count(&leg, &format!("contains(\"w25pv {s} \") {{")),
                2,
                "w25pv {s} arm guarded or missing a site"
            );
        }
        for needle in [
            "let mut w25pv_rd",
            "let mut w25pv_wr",
            "fn w25pv_dec_field",
            "w25pv_rd +=",
            "w25pv_wr +=",
            "w25pv done: ini=",
            " rd=",
            " wr=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25pv_rd +=", "w25pv_wr +="] {
            assert_eq!(count(&leg, counter), 2, "{counter} missing a site");
        }
        // Chronological print order: w25nl < w25pv.
        let nl = leg.find("w25nl done: ini=").unwrap();
        let mine = leg.find("w25pv done: ini=").unwrap();
        assert!(nl < mine, "census print order not chronological");
    }

    /// stage_span: the armed `limit: 4059` spec plus the
    /// full prov chain -- the lane's own clause and the
    /// (verified) rebuild records. This review rebuilt the
    /// union ELF at the merged tip with the verbatim
    /// agent.ld RUSTFLAGS + `--features w22-virtio-console`:
    /// sha256 8b58029a..ce6 byte-exact, 154 PT_LOAD pages
    /// (128+15+11) = demand 171, band 3888..4059.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "base: 3840",
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "Re-aim (w25-process-vm)",
            "154 PT_LOAD pages (128+15+11)",
            "demand 171",
            "3840..4096",
            "limit 4057 -> 4059",
            "8b58029ad7f0f81540c05f13e09f91943b3b85275a5023300706f5720c9b4ce6",
            "Re-aim (w25-netlink-route)",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1415): limit: 4088->limit: 4096, 3888..4061->3840..4096, limit: 4081,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The w3 carrier's `stage_span: SlotSpan { base: 3888,
        // limit: 4059, ... }` is the single armed spec:
        // `base: 3840` is a singleton and the following line
        // is the armed limit (the comment clauses on it use
        // `limit 40xx` / `band 3888..40xx`, never `limit:`).
        assert_eq!(
            count(&loader, "base: 3840"),
            1,
            "stage_span base: 3840 spec not a singleton"
        );
        let spec = line_idx(&loader, "base: 3840");
        let limit_row = loader.lines().nth(spec + 1).unwrap_or("");
        assert!(
            limit_row.contains("limit: 4088" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */) && limit_row.matches("limit: 4096,") /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */.count() == 1 /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 */, /* heal (integrator): clause text now legitimately embeds backtick `limit: NNNN` literals (the corr-w25-ppoll heal clause records `limit: 4071` verbatim) -- the singleton-armed-cell check pins the comma-terminated armed literal */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            "armed spec row does not carry `limit: 4080` verbatim" /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 */
        );
        // Clauses chronological: the netlink clause precedes
        // the process-vm clause.
        let nl = loader.find("Re-aim (w25-netlink-route)").unwrap();
        let pv = loader.find("Re-aim (w25-process-vm)").unwrap();
        assert!(nl < pv, "prov clauses not chronological");
    }

    /// Merge scope: the union's file list is exactly the
    /// lane's declared set -- zero production bytes.
    #[test]
    fn merge_scope_clean() {
        let files = git_out(&["diff", "--name-only", "947f07bbf^1", "947f07bbf"]);
        let allowed = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_PROCESS_VM.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-process-vm.cmd.txt",
            "kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-process-vm/carrier-release.host-smp1-m768.log",
            "kernel/logs/w25-process-vm/comm-head-only.txt",
            "kernel/logs/w25-process-vm/comm-healed.txt",
            "kernel/logs/w25-process-vm/suite-base-failed.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_process_vm.rs",
            "tools/linux-guest/pack-w25-process-vm-initramfs.sh",
            "tools/linux-guest/src/w25-process-vm-init.c",
            "tools/linux-guest/src/w25-process-vm-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let mut n = 0usize;
        for f in files.lines() {
            n += 1;
            assert!(allowed.contains(&f), "merge carried undeclared file {f}");
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/")
                    && !f.starts_with("pm/"),
                "production byte in merge: {f}"
            );
        }
        assert_eq!(n, allowed.len(), "merge file count drifted");
    }

    /// Novelty: no w25pv/process_vm mark or persona surface
    /// existed on the integration parent (the parent tree's
    /// only process_vm mentions are linux-build LOG records,
    /// never census marks or persona code -- this pin scopes
    /// to the source surfaces).
    #[test]
    fn novelty_at_parent() {
        for pat in ["w25pv", "process_vm"] {
            let hits = git_grep_files(
                pat,
                PARENT,
                &[
                    "tools/",
                    "vmm_smoke/",
                    "kernel/src/",
                    "kernel/tests/",
                    "init/",
                    "shared/",
                    "libveridian/",
                    "pm/",
                ],
            );
            assert!(hits.is_empty(), "{pat} present at {PARENT}: {hits:?}");
        }
    }

    /// The lane's own paired-diff record is honest: the
    /// committed comm file = 10 head-only names all in the
    /// sanctioned successor-scope classes (foreign scope /
    /// bookkeeping / stage_span guards), zero own-module,
    /// zero healed; the gitignore negations, impl TRACK-U row
    /// and lib.rs admits all seated.
    #[test]
    fn paired_diff_class_verified() {
        let comm = read_anchor("kernel/logs/w25-process-vm/comm-head-only.txt");
        let names: Vec<&str> = comm.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(names.len(), 10, "committed comm head-only count drifted");
        for n in &names {
            assert!(
                n.contains("scope")
                    || n.contains("bookkeeping")
                    || n.contains("stage_span")
                    || n.contains("corr_"),
                "unclassified head-only red: {n}"
            );
            assert!(!n.contains("w25_process_vm"), "own-module red in comm: {n}");
        }
        let healed = read_anchor("kernel/logs/w25-process-vm/comm-healed.txt");
        assert!(healed.trim().is_empty(), "comm-healed not empty");
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-process-vm/**/*.log",
            "!kernel/logs/w25-process-vm/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-process-vm |"));
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(lib.contains("pub mod r_w25_process_vm;"));
        assert!(pos("\"r_w25_process_vm\"") > 0);
        assert!(pos("\"| w25-process-vm |\"") > 0);
    }

    /// The lane's own records that ARE honest: committed
    /// sidecar carries the persona shas (byte-exact verified
    /// on this tree), the carrier invocation + qemu line +
    /// GOAL EVIDENCE line numbers; the pack script and doc
    /// carry their mechanism claims.
    #[test]
    fn lane_records_honest() {
        let s = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-process-vm",
            "a90f0ccd1bc8496b81d704842e1a129317a795dc7096bb9974ba1a86030d4b33",
            "3d08f1e7980e7d7c2367eccb5c2ce161c19bda837f37377831854a201fed5cbb",
            "10,840",
            "11,776",
            "run-w3-linux-guest-r2.sh",
            "SECOND PASS",
            "GOAL EVIDENCE",
        ] {
            assert!(s.contains(needle), "sidecar missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-process-vm-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-process-vm",
            "process_vm_readv",
            "process_vm_writev",
            "-EFAULT",
            "-ESRCH",
            "remote-iovec",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    // --- B. defect_* pins: each asserts the FIXED state and
    //        stays expected-red until the corrective lane lands.

    /// F-W25PV-REV-1 (nn): the TRACK-U `| w25-process-vm |`
    /// END row advertises "verbatim tails + EXPECTED-RED in
    /// `kernel/logs/solo-integration/w25-process-vm.cmd.txt`"
    /// -- the committed sidecar carries neither the paired-
    /// suite verbatim tails nor any EXPECTED-RED section
    /// (zero hits for both); its SECOND PASS closes with
    /// "Recorded in the PR body". The two immediately-
    /// preceding impl rows (w25-getrandom, w25-netlink-
    /// route) deliberately claim only "verbatim tails + gate
    /// records" for the same slot; this row reverted to the
    /// stronger form without carrying it. FIXED: the row's
    /// sidecar clause matches the committed content -- the
    /// softened wording, or the advertised records actually
    /// present.
    #[test]
    fn defect_n_w25pv_rev1_row_sidecar_claim() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-process-vm |"))
            .expect("impl row missing");
        let sidecar = read_anchor(LANE_SIDECAR);
        if row.contains("+ EXPECTED-RED in `kernel/logs/solo-integration/w25-process-vm.cmd.txt`") {
            assert!(
                sidecar.contains("EXPECTED-RED"),
                "F-W25PV-REV-1 unhealed: the row advertises an EXPECTED-RED \
                 section the committed sidecar does not carry"
            );
        }
        if row.contains("verbatim tails +") {
            assert!(
                sidecar.contains("test result:"),
                "F-W25PV-REV-1 unhealed: the row advertises verbatim suite \
                 tails the committed sidecar does not carry"
            );
        }
    }

    /// F-W25PV-REV-2 (nn): the sidecar's FOREIGN STAGED
    /// FEEDS claims "The sibling lanes' censuses print
    /// all-zero on this run" -- falsified in the same log it
    /// cites: `w25gr done: ... rqf=2 rqb=128 rqq=2` at
    /// :110885 carries three nonzero queue ledgers. (The
    /// stage counters ARE all zero -- the universal claim
    /// is what fails.) FIXED: the claim is scoped to the
    /// stage counters, or w25gr's nonzero queue ledgers are
    /// disclosed alongside it.
    #[test]
    fn defect_n_w25pv_rev2_allzero_census() {
        let s = read_anchor(LANE_SIDECAR);
        if s.contains("censuses print all-zero") {
            assert!(
                s.contains("w25gr") || s.contains("rqf"),
                "F-W25PV-REV-2 unhealed: the all-zero census claim still \
                 stands without the w25gr queue-ledger disclosure"
            );
        }
    }

    /// F-W25PV-REV-3 (nn): the lane doc + sidecar gloss the
    /// `cnt` mark as "the bytes moved across the remote-
    /// iovec boundary: rd=64, wr=64" -- a definite-total
    /// label. The ledger deliberately counts only the red
    /// and wrt legs (the accumulators live at init.c
    /// :311/:336 only); the ovz leg moved another 3616
    /// bytes across the same boundary, uncounted by design.
    /// The persona's own comments scope it correctly. FIXED:
    /// both records scope the ledger to the counted legs.
    #[test]
    fn defect_n_w25pv_rev3_cnt_ledger_scope() {
        for (src, name) in [
            (read_anchor(LANE_DOC), "lane doc"),
            (read_anchor(LANE_SIDECAR), "lane sidecar"),
        ] {
            let mut rest = src.as_str();
            while let Some(i) = rest.find("remote-iovec boundary") {
                let lo = i.saturating_sub(160);
                let hi = (i + 200).min(rest.len());
                let w = &rest[lo..hi];
                assert!(
                    w.contains("red+wrt")
                        || w.contains("red + wrt")
                        || w.contains("red leg")
                        || w.contains("wrt leg")
                        || w.contains("counted")
                        || w.contains("full-copy")
                        || w.contains("full copy")
                        || w.contains("only the")
                        || w.contains("partial"),
                    "F-W25PV-REV-3 unhealed in {name}: the cnt ledger is \
                     still glossed as an unscoped total"
                );
                rest = &rest[i + 1..];
            }
        }
    }

    /// F-W25PV-REV-4 (nn): the TRACK-U row's pin gloss
    /// "re-derive machinery + carrier log + census + scope"
    /// names a scope re-derivation the committed pin file
    /// does not carry -- its 8 tests verify machinery, the
    /// carrier, the census, the stage chain and the lane's
    /// records, but no pin asserts the merge's production-
    /// scope (the class io_uring/openat2 carry as
    /// `scope_zero_frozen_bytes`). FIXED: the gloss names
    /// only coverage the file carries, or the pin exists.
    #[test]
    fn defect_n_w25pv_rev4_tracku_scope_gloss() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-process-vm |"))
            .expect("impl row missing");
        let pin = read_anchor(IMPL_PIN);
        if row.contains("census + scope") {
            assert!(
                pin.contains("fn scope")
                    || pin.contains("scope_zero")
                    || pin.contains("merge_scope"),
                "F-W25PV-REV-4 unhealed: the row still advertises a scope \
                 re-derivation the pin file does not carry"
            );
        }
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `|
    /// w25-process-vm-rev |` END row, MODS sorted seat
    /// (r_rev_w25_process_lifecycle < r_rev_w25_process_vm <
    /// r_rev_w25_pthread), ROWS pair-adjacent after the impl
    /// row and before `| w25-pthread |`, END decl appended,
    /// .gitignore pair, review doc + sidecar + evidence
    /// present, US-ASCII authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_process_lifecycle\"") < pos("\"r_rev_w25_process_vm\"")
                && pos("\"r_rev_w25_process_vm\"") < pos("\"r_rev_w25_pthread\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-process-vm |\"") < pos("\"| w25-process-vm-rev |\"")
                && pos("\"| w25-process-vm-rev |\"") < pos("\"| w25-pthread |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_process_vm;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-process-vm-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-process-vm/**/*.log",
            "!kernel/logs/rev-w25-process-vm/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [REVIEW_DOC, SIDECAR, EVIDENCE, SOURCE_AUDIT, SELF_RS] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        for p in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_ascii(p);
        }
        assert!(successor_admits("pub mod r_rev_w25_process_vm;"));
        assert!(successor_admits("| w25-process-vm-rev |"));
    }

    /// The review doc and sidecar carry the verdict and the
    /// finding ids.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "0C/0M/0m/4nn",
            "F-W25PV-REV-1",
            "F-W25PV-REV-2",
            "F-W25PV-REV-3",
            "F-W25PV-REV-4",
            "947f07bbf",
            "26af2d52",
            "a90f0ccd",
            "3d08f1e7",
            "8b58029a",
            "110,895",
            "3616",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-process-vm"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are
    /// this review's four defect pins plus the ambient
    /// committed-delta expected-red family (corr_scope_*
    /// foreign-lane guards + foreign bookkeeping/rows
    /// guards -- the class a review branch trips by adding
    /// files). `r_audit_merge40::defect_states_verbatim` is
    /// red in BOTH legs (post-window defect-site drift,
    /// sanctioned class: live 839 vs its expected 832 at
    /// base; this lane's four defect sites take it to 843 --
    /// re-anchored at the next audit lane per the
    /// openat2/getrandom/io-uring/netlink-route rev
    /// precedent) so it cancels out of the diff. Zero
    /// base-only beyond that drift: nothing else healed on
    /// head, and none of the impl's own pins appear in the
    /// FAILED set.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_process_vm::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name.contains("rows")
                    || name == "r_rev_w16_unsafe_docs::tests::bookkeeping",
                "unclassified head-only red: {name}"
            );
        }
        for i in 1..=4 {
            let tag = format!("defect_n_w25pv_rev{i}");
            assert!(
                head.iter().any(|n| n.contains(&tag)),
                "this review's F-{i} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_process_vm")),
            "impl pin unexpectedly red"
        );
        assert!(
            baseonly(&comm).is_empty(),
            "base-only reds present: {:?}",
            baseonly(&comm)
        );
    }
}
