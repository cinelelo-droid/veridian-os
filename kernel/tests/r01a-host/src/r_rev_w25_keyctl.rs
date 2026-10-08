//! Lane `rev-w25-keyctl`: the hostile independent review pins for
//! `feat/w25-keyctl` merged at `5b54774c5` (the wave1/integration
//! tip; parents `947f07bbf` w25-process-vm side + `5ca957cec`
//! lane tip, lane base `6a03d73a6`). The review re-derived every
//! claim from the committed bytes -- verdict
//! **REVISE -- 0C/0M/0m/5nn** (see
//! `docs/tracku/reviews/w25-keyctl.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 116,078 lines, sha256 e8c4c8ce...4f8a,
//!   teardown tail, marker=observed, misses=0, exit 0, zero
//!   real fault lines (the three `BUG` substring hits are
//!   `[TIMER DEBUG]` at :207/:209/:211);
//! - all sixteen `w25kc` marks byte-exact at their own line
//!   numbers in wire order :46536..:71530 -> census :116071 ->
//!   teardown :116078; singletons; no fail-mark class exists
//!   (every mark emits after its own rc check);
//! - field-exact decodes: ini pid=1 ppid=0 clk=0 (the
//!   clock_gettime SYSCALL RC -- the persona's variable is
//!   `crc`); adk/ad2/sea/req all return serial 120361348 (the
//!   same-desc second add echoes it, same=1 -- honest
//!   update-in-place); adb a distinct serial 889210947; red
//!   rc=19 bok=1 srd=19 tch=0 (the short-buffer probe buflen
//!   is `kc_len(P2)-1` = 18, returns datalen, copies nothing);
//!   dsc rc=30 `user;0;0;3f010000;w25kc-alpha` (29 chars + NUL);
//!   upd rc=0 rr=17 (P3 len); unl rc=0 re=-2; inv rc=0 re=-126;
//!   bad rc=-95; cls rc=0; cnt adds=3 srch=2 reads=3 upds=1
//!   reqs=2 ring=6; all all-ones;
//! - census machinery: 16 stage decls + 3 ledger decls + 16
//!   unguarded arms x2 sites + `w25kc_dec_field` fed by the
//!   `w25kc cnt ` mark at both sites + `w25kc done:` printed
//!   after w25nl's and w25pv's (source order);
//! - uapi constants all correct vs x86_64 uapi (nr
//!   248/249/250/228; KEYCTL_* ops; KEY_SPEC selectors; errno
//!   literals);
//! - stage_span prov chain: armed `limit: 4060` with the
//!   merged-tip ELF REBUILT THIS REVIEW byte-exact -- sha256
//!   67bf908f588229ffabfb019cda6cda5b6cac2ba4dcf0437f5bc2b92341bdab16,
//!   155 PT_LOAD pages (129+15+11) = demand 172, band
//!   3888..4060; the sibling re-anchors (r_w25_netlink_route +
//!   r_w25_process_vm armed-limit literals -> 4060) are
//!   single-literal swaps, sanctioned class;
//! - merge scope = the declared 15 files, zero
//!   kernel/src/shared/libveridian/pm bytes;
//! - persona rebuild byte-exact (init sha a308e85d..., cpio
//!   sha 1ba2b4fb..., pack 100755);
//! - novelty: zero `w25kc ` stage marks on the parent tree
//!   (the one `w25kcz` hush substring in an old sibling log is
//!   a different prefix);
//! - early-wire `w25kcz` hush class disclosed honestly
//!   (:42954 garbled mark + ver1idian echo-off + mounts=4);
//! - stale-carrier state honest: the run predates the
//!   w25-process-vm fusion, so `w25pv done:` is absent and
//!   `w25nl done:` prints all-zero -- the family's
//!   recorded-not-asserted class (undisclosed in the lane
//!   sidecar, F-5).
//!
//! Five `defect_*` pins assert the FIXED states and stay
//! expected-red until the corrective lane lands -- all nn
//! (record-surface falsity), no evidence defect:
//! - `defect_n_w25kc_rev1_sidecar_clk_gloss`: the lane
//!   sidecar's ini bullet glosses `clk=0` as
//!   "clock_gettime(CLOCK_MONOTONIC) reads 0 ms at wire time
//!   (clk=0 -- guest monotonic clock epoch)". `clk=` is the
//!   syscall's return code -- the persona stores the call's
//!   rc in `crc`, prints the rc, and the lane's own doc
//!   (`clk=<rc>`) and impl pin (`"clock_gettime rc != 0"`)
//!   say so. Same class charged on rev-w25-getrandom. FIXED:
//!   the ini bullet names clk= the clock_gettime syscall rc.
//! - `defect_n_w25kc_rev2_sidecar_read_buflen`: the sidecar's
//!   red bullet fabricates `keyctl(KEYCTL_READ=11, k1, buf,
//!   4096)` -- the committed call reads `rbuf` with
//!   `sizeof(rbuf)` = 256 (init.c :181/:280). FIXED: the
//!   bullet records the real 256-byte buffer.
//! - `defect_n_w25kc_rev3_sidecar_short_buflen`: the sidecar
//!   fabricates "the poisoned short-buffer probe (buflen 4,
//!   ...)" -- the committed probe buflen is `kc_len(P2)-1`
//!   = 18 (init.c :286). FIXED: the bullet records the real
//!   buflen.
//! - `defect_n_w25kc_rev4_disclosed_red_members`: the lane's
//!   "+34 newly-red" member record names
//!   `r_audit_merge40::mods_rows_sortedness_documented` an
//!   END-tail-census member -- that pin was ALREADY RED at
//!   the paired suite base `947f07bbf` (the `pub mod
//!   r_audit_merge40;` decl sat 94 lines before EOF, outside
//!   the pin's `lines().rev().take(16)` window), so it can
//!   never appear in a head-only diff. FIXED: the committed
//!   record names only verified head-only members.
//! - `defect_n_w25kc_rev5_sidecar_gate_sections`: the lane's
//!   TRACK-U gate cell claims "verbatim tails + gate records"
//!   live in `kernel/logs/solo-integration/w25-keyctl.cmd.txt`
//!   -- the sidecar carries NONE of the family's three
//!   committed sections (no FOREIGN STAGED FEEDS, no GATES,
//!   no SECOND PASS): the w24 hvc0in staged feed (:9577) and
//!   the sibling censuses' all-zero/absent lines (w25nl
//!   zeros :116070, w25pv absent -- pre-fusion run) are
//!   undisclosed, and no gate tails exist. FIXED: the
//!   sidecar carries the three sections.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_keyctl.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-keyctl-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-keyctl-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-keyctl-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_KEYCTL.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-keyctl.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_keyctl.rs";
    const AUDIT40: &str = "kernel/tests/r01a-host/src/r_audit_merge40.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-keyctl.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-keyctl.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-keyctl/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-keyctl/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-keyctl/suite-comm.txt";

    /// The merge under review (the wave1/integration tip the
    /// lane landed at).
    const MERGE: &str = "5b54774c5";
    /// The lane-side parent (feat/w25-keyctl tip, post-fusion).
    const LANE: &str = "5ca957cec";
    /// The integration-side parent (the w25-process-vm merge)
    /// -- also the suite-pairing base the lane recorded.
    const PARENT: &str = "947f07bbf";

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

    /// `key=<string>` verbatim.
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

    /// The w25kc census stage tags in wire order.
    const STAGES: [&str; 16] = [
        "ini", "adk", "ad2", "sea", "red", "dsc", "upd", "req", "adb", "lnk", "unl", "inv", "bad",
        "cls", "cnt", "all",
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
            "e8c4c8ce7d4ea3e1be32093409c9075ff10f58149c5b796b65c780218f764f8a"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 116_078, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 116_078),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=e8c4c8ce7d4ea3e1be32093409c9075ff10f58149c5b796b65c780218f764f8a",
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
        // Zero real fault lines: the three `BUG` substring
        // hits are `[TIMER DEBUG]` lines (:207/:209/:211) --
        // the word-bounded patterns are what matter.
        for pat in ["panic", "Oops", "BUG:", "BUG at", "vec=0xd"] {
            assert_eq!(
                count(&log, pat),
                0,
                "carrier carries a real fault line containing {pat}"
            );
        }
        for n in [207usize, 209, 211] {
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
        let marks: [(usize, &str); 16] = [
            (46_536, "w25kc ini pid=1 ppid=0 clk=0"),
            (47_935, "w25kc adk rc=120361348 ok=1"),
            (49_519, "w25kc ad2 rc=120361348 same=1 ok=1"),
            (51_178, "w25kc sea rc=120361348 enk=-126 ok=1"),
            (52_903, "w25kc red rc=19 bok=1 srd=19 tch=0 ok=1"),
            (
                55_083,
                "w25kc dsc rc=30 txt=user;0;0;3f010000;w25kc-alpha ok=1",
            ),
            (56_407, "w25kc upd rc=0 rr=17 ok=1"),
            (58_013, "w25kc req rc=120361348 absc=-2 ok=1"),
            (59_412, "w25kc adb rc=889210947 ok=1"),
            (60_573, "w25kc lnk rc=0 ok=1"),
            (61_897, "w25kc unl rc=0 re=-2 ok=1"),
            (63_297, "w25kc inv rc=0 re=-126 ok=1"),
            (64_502, "w25kc bad rc=-95 ok=1"),
            (65_663, "w25kc cls rc=0 ok=1"),
            (
                67_908,
                "w25kc cnt adds=3 srch=2 reads=3 upds=1 reqs=2 ring=6 ok=1",
            ),
            (
                71_530,
                "w25kc all ini=1 adk=1 ad2=1 sea=1 red=1 dsc=1 upd=1 req=1 adb=1 lnk=1 unl=1 inv=1 bad=1 cls=1 cnt=1 ok=1",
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
            let needle = format!("w25kc {s} ");
            assert_eq!(
                count(&log, &needle),
                1,
                "w25kc {s} mark not a singleton on the wire"
            );
        }
        // Wire order IS the causal proof.
        let order = [
            "w25kc ini ",
            "w25kc adk ",
            "w25kc ad2 ",
            "w25kc sea ",
            "w25kc red ",
            "w25kc dsc ",
            "w25kc upd ",
            "w25kc req ",
            "w25kc adb ",
            "w25kc lnk ",
            "w25kc unl ",
            "w25kc inv ",
            "w25kc bad ",
            "w25kc cls ",
            "w25kc cnt ",
            "w25kc all ",
            "w25kc done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The uncounted hush prefix (`w25kz`): the first mark
        // garbled worst (:42954 `?veridian-ldd guest:e w25kcz
        // prhintk-omute  rc=1w`), echo-off ver1idian-mangled
        // (:44126), mounts clean (:45115, sysfs -ENOENT -- no
        // /sys is packed).
        let ini = log.find("w25kc ini ").unwrap();
        for (n, hush) in [
            (42_954usize, "w25kcz prhintk-omute"),
            (44_126, "w25kz echo-off rc=0"),
            (45_115, "w25kz mounts=4"),
        ] {
            let l = line_at(&log, n);
            assert!(l.contains(hush), "hush :{n} lost {hush}: {l}");
            assert!(log.find(hush).unwrap() < ini, "hush {hush} after ini");
        }
        // The foreign staged feed is inert (delivered,
        // unconsumed): w24 hvc0in staged n=34 :9577.
        assert!(line_at(&log, 9_577).contains("w24 hvc0in staged n=34"));
        // The census is the last w25kc line before teardown;
        // the sibling w25nl census prints honest zeros
        // (stale-carrier class -- this run predates the
        // process-vm fusion, so `w25pv done:` is absent).
        let census = line_at(&log, 116_071);
        assert!(
            census.contains("w25kc done: ini=1 adk=1 ad2=1 sea=1 red=1 dsc=1 upd=1 req=1 adb=1 lnk=1 unl=1 inv=1 bad=1 cls=1 cnt=1 all=1 adds=3 srch=2 reads=3"),
            "census line not verbatim"
        );
        assert!(
            line_at(&log, 116_070).contains("w25nl done: ini=0"),
            "sibling census zeros line moved"
        );
        assert_eq!(
            count(&log, "w25pv done:"),
            0,
            "w25pv census arm did not exist on the run tree"
        );
    }

    /// Every field decode the doc/sidecar/pins bind is the
    /// kernel's real verdict on the wire.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        // ini: persona is pid 1; clk=0 is the clock_gettime
        // syscall RETURN CODE (the persona's variable is
        // `crc`), not a millisecond reading.
        let ini = line_at(&log, 46_536);
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        assert_eq!(sfield(ini, "clk="), 0);
        // adk: session-ring add_key -- serial 120361348.
        let adk = line_at(&log, 47_935);
        assert_eq!(sfield(adk, "rc="), 120_361_348);
        // ad2: same desc -> SAME serial (update-in-place).
        let ad2 = line_at(&log, 49_519);
        assert_eq!(sfield(ad2, "rc="), 120_361_348);
        assert_eq!(field(ad2, "same="), 1);
        // sea: SEARCH returns the serial; bogus desc -ENOKEY.
        let sea = line_at(&log, 51_178);
        assert_eq!(sfield(sea, "rc="), 120_361_348);
        assert_eq!(sfield(sea, "enk="), -126);
        // red: READ returns plen 19 byte-identical; the
        // buflen-18 short probe returns datalen 19 and copies
        // nothing (tch=0).
        let red = line_at(&log, 52_903);
        assert_eq!(sfield(red, "rc="), 19);
        assert_eq!(field(red, "bok="), 1);
        assert_eq!(sfield(red, "srd="), 19);
        assert_eq!(field(red, " tch="), 0);
        // dsc: DESCRIBE returns 30 = the 29-char
        // type;uid;gid;perm;desc string + its NUL.
        let dsc = line_at(&log, 55_083);
        assert_eq!(sfield(dsc, "rc="), 30);
        assert_eq!(vfield(dsc, "txt="), "user;0;0;3f010000;w25kc-alpha");
        // upd: UPDATE rc 0; the re-read returns P3's len 17.
        let upd = line_at(&log, 56_407);
        assert_eq!(sfield(upd, "rc="), 0);
        assert_eq!(sfield(upd, "rr="), 17);
        // req: request_key returns the resident serial; the
        // absent desc WITH callout answers -ENOENT (no
        // /sbin/request-key in this initramfs).
        let req = line_at(&log, 58_013);
        assert_eq!(sfield(req, "rc="), 120_361_348);
        assert_eq!(sfield(req, "absc="), -2);
        // adb: the second desc's serial is DISTINCT.
        let adb = line_at(&log, 59_412);
        assert_eq!(sfield(adb, "rc="), 889_210_947);
        assert_ne!(sfield(adb, "rc="), sfield(adk, "rc="));
        // lnk/unl/inv: process-ring ops + honest repeats.
        assert_eq!(sfield(line_at(&log, 60_573), "rc="), 0);
        let unl = line_at(&log, 61_897);
        assert_eq!(sfield(unl, "rc="), 0);
        assert_eq!(sfield(unl, " re="), -2);
        let inv = line_at(&log, 63_297);
        assert_eq!(sfield(inv, "rc="), 0);
        assert_eq!(sfield(inv, " re="), -126);
        // bad: opcode 0x7777 -> -EOPNOTSUPP verbatim.
        assert_eq!(sfield(line_at(&log, 64_502), "rc="), -95);
        // cls: CLEAR the session ring rc 0.
        assert_eq!(sfield(line_at(&log, 65_663), "rc="), 0);
        // cnt: the persona's own ledger -- 3 add_key (adk +
        // ad2 + adb), 2 searches (hit + bogus), 3 reads (full
        // + short + post-update re-read), 1 update, 2
        // request_key (hit + absent+callout), 6 ring ops
        // (lnk + unl + unl-repeat + inv + inv-repeat + cls).
        let cnt = line_at(&log, 67_908);
        assert_eq!(field(cnt, "adds="), 3);
        assert_eq!(field(cnt, "srch="), 2);
        assert_eq!(field(cnt, "reads="), 3);
        assert_eq!(field(cnt, "upds="), 1);
        assert_eq!(field(cnt, "reqs="), 2);
        assert_eq!(field(cnt, "ring="), 6);
        // all: every per-stage verdict 1.
        let all = line_at(&log, 71_530);
        for name in [
            "ini=", "adk=", "ad2=", "sea=", "red=", "dsc=", "upd=", "req=", "adb=", "lnk=", "unl=",
            "inv=", "bad=", "cls=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
    }

    /// The `w25kc done` census fields are the honest tally --
    /// one of each stage mark; the adds/srch/reads ledgers
    /// bind the persona's verbatim cnt fields.
    #[test]
    fn census_honest() {
        let log = read_anchor(LOG);
        let line = line_at(&log, 116_071);
        for name in [
            "ini=", "adk=", "ad2=", "sea=", "red=", "dsc=", "upd=", "req=", "adb=", "lnk=", "unl=",
            "inv=", "bad=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        assert_eq!(field(line, "adds="), 3);
        assert_eq!(field(line, "srch="), 2);
        assert_eq!(field(line, "reads="), 3);
    }

    /// The leg-side census machinery is all present at tip:
    /// sixteen stage decls + three ledger decls + sixteen
    /// unguarded arms at BOTH sites (THR-line drain and the
    /// tail-flush mirror), `w25kc_dec_field` fed by the
    /// `w25kc cnt ` mark at both sites, and the `w25kc done`
    /// print AFTER w25nl's and w25pv's (source order).
    #[test]
    fn census_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        for s in STAGES {
            assert!(
                leg.contains(&format!("let mut w25kc_{s}")),
                "linux_leg.rs missing decl w25kc_{s}"
            );
            assert_eq!(
                leg.matches(&format!("contains(\"w25kc {s} \") {{")).count(),
                2,
                "w25kc {s} arm must be unguarded at both sites"
            );
            assert_eq!(
                leg.matches(&format!("w25kc_{s} += 1")).count(),
                2,
                "w25kc_{s} missing a site"
            );
        }
        // The three ledger decls + both-site field feeds.
        for needle in [
            "let mut w25kc_adds",
            "let mut w25kc_srch",
            "let mut w25kc_reads",
            "fn w25kc_dec_field",
            "w25kc_adds += w25kc_dec_field(uart.line(n), \"adds=\")",
            "w25kc_adds += w25kc_dec_field(uart.line(uart.pending()), \"adds=\")",
            "w25kc_srch += w25kc_dec_field(uart.line(n), \"srch=\")",
            "w25kc_reads += w25kc_dec_field(uart.line(n), \"reads=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25kc_adds +=", "w25kc_srch +=", "w25kc_reads +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Source order: w25nl's print < w25pv's print <
        // w25kc's print -- appended chronologically.
        let nl = leg.find("w25nl done: ini=").unwrap();
        let pv = leg.find("w25pv done: ini=").unwrap();
        let kc = leg.find("w25kc done: ini=").unwrap();
        assert!(nl < pv && pv < kc, "census print order wrong");
        // The print names every counter + ledger.
        for needle in [
            "print(\"[vmm_smoke] w25kc done: ini=\")",
            "print(\" adds=\");",
            "print(\" srch=\");",
            "print(\" reads=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The persona source is what the sidecar SHOULD have
    /// described: the real buffer sizes, the real probe
    /// buflen, `clk=` the syscall rc, emit-after-check.
    #[test]
    fn persona_source_verbatim() {
        let init = read_anchor(INIT_C);
        for needle in [
            "static char rbuf[256], sbuf[64];",
            "(unsigned long)rbuf, sizeof(rbuf), 0);",
            "(unsigned long)sbuf, kc_len(P2) - 1, 0);",
            "sbuf[i] = (char)0xa5;",
            "tch = sbuf[0] != (char)0xa5;",
            "long crc = w25kc_clock_mono(&t0);",
            "\"veridian-ldd guest: w25kc ini pid=\"",
            "W25KC_KEY_SPEC_SESSION_KEYRING",
            "W25KC_KEY_SPEC_PROCESS_KEYRING",
            "w25kc_keyctl(0x7777",
        ] {
            assert!(init.contains(needle), "w25-keyctl-init.c missing {needle}");
        }
        // clk= prints the RC variable -- never a time read.
        assert!(
            init.contains("kc_ln_long(&ln, crc)"),
            "persona does not print the clock syscall rc"
        );
        // Emit-after-check: every counted mark emits after
        // its own ok ASSIGNMENT (no fail-mark class).
        for s in STAGES {
            let ok = if s == "all" {
                "all_ok = ".to_string()
            } else {
                format!("ok_{s} = ")
            };
            let mark = format!("w25kc {s} ");
            let okp = init
                .find(&ok)
                .unwrap_or_else(|| panic!("{ok} assignment missing"));
            let mkp = init.find(&mark).unwrap_or_else(|| panic!("{mark} missing"));
            assert!(okp < mkp, "w25kc {s}: mark must emit after its rc check");
        }
        // uapi constants in the door header.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25KC_SYS_add_key          248",
            "W25KC_SYS_request_key      249",
            "W25KC_SYS_keyctl           250",
            "W25KC_SYS_clock_gettime    228",
            "W25KC_KEYCTL_UPDATE         2",
            "W25KC_KEYCTL_DESCRIBE       6",
            "W25KC_KEYCTL_CLEAR          7",
            "W25KC_KEYCTL_LINK           8",
            "W25KC_KEYCTL_UNLINK         9",
            "W25KC_KEYCTL_SEARCH        10",
            "W25KC_KEYCTL_READ          11",
            "W25KC_KEYCTL_INVALIDATE    21",
            "W25KC_KEY_SPEC_PROCESS_KEYRING (-2)",
            "W25KC_KEY_SPEC_SESSION_KEYRING (-3)",
            "W25KC_KEY_SPEC_USER_KEYRING    (-4)",
            "W25KC_ENOKEY     126",
            "W25KC_ENOENT       2",
            "W25KC_EOPNOTSUPP  95",
            "W25KC_EPERM        1",
            "W25KC_EINVAL      22",
        ] {
            assert!(uart.contains(needle), "w25-keyctl-uart.h missing {needle}");
        }
    }

    /// The sidecar's quoted wire lines are byte-exact at
    /// their recorded line numbers (the falsities are in
    /// the narrative bullets only).
    #[test]
    fn sidecar_quotes_verbatim() {
        let s = read_anchor(LANE_SIDECAR);
        let log = read_anchor(LOG);
        // Every line the sidecar quotes lands verbatim at its
        // recorded line number: the 16 counted marks + the
        // three hush lines + census + teardown.
        for n in [
            42_954usize,
            44_126,
            45_115,
            46_536,
            47_935,
            49_519,
            51_178,
            52_903,
            55_083,
            56_407,
            58_013,
            59_412,
            60_573,
            61_897,
            63_297,
            64_502,
            65_663,
            67_908,
            71_530,
            116_071,
            116_078,
        ] {
            let wire = line_at(&log, n).trim();
            assert!(
                s.contains(wire),
                "sidecar does not quote :{n} verbatim: {wire}"
            );
        }
    }

    /// stage_span prov chain: the armed `limit: 4060` is what
    /// THIS REVIEW rebuilt byte-exact (sha + page span) -- and
    /// the lane's re-anchors on both sibling pins assert only
    /// the superseded literal (sanctioned class).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-keyctl",
            "129+15+11",
            "67bf908f588229ffabfb019cda6cda5b6cac2ba4dcf0437f5bc2b92341bdab16",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1382): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The live limit literal is unique on the mega-line.
        assert_eq!(
            count(
                &loader,
                "limit: 4088" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            ),
            1,
            "limit: 4062 not unique in loader.rs"
        );
        // The sanctioned re-anchors: both sibling pins assert
        // the live literal (re-anchored to 4061 at the
        // mount-api union's re-aim).
        for pin in [
            "kernel/tests/r01a-host/src/r_w25_netlink_route.rs",
            "kernel/tests/r01a-host/src/r_w25_process_vm.rs",
        ] {
            let body = read_anchor(pin);
            assert!(
                body.contains("\"limit: 4062\""),
                "{pin} re-anchor not at the live literal"
            );
        }
    }

    /// Merge scope = the declared 15 files; zero
    /// kernel/src/shared/libveridian/pm bytes; the only
    /// non-additive edits are the loader mega-line literal +
    /// the two sanctioned re-anchors.
    #[test]
    fn merge_scope_clean() {
        let names = git_out(&["diff", "--name-only", &format!("{PARENT}..{MERGE}")]);
        let mut files: Vec<&str> = names.lines().collect();
        files.sort_unstable();
        let expected = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_KEYCTL.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-keyctl.cmd.txt",
            "kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_keyctl.rs",
            "kernel/tests/r01a-host/src/r_w25_netlink_route.rs",
            "kernel/tests/r01a-host/src/r_w25_process_vm.rs",
            "tools/linux-guest/pack-w25-keyctl-initramfs.sh",
            "tools/linux-guest/src/w25-keyctl-init.c",
            "tools/linux-guest/src/w25-keyctl-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        assert_eq!(files, expected, "merge scope drifted: {files:?}");
        for banned in ["kernel/src/", "shared/", "libveridian", "pm/"] {
            assert!(
                !files.iter().any(|f| f.starts_with(banned)),
                "production byte in merge scope: {banned}"
            );
        }
        // The loader delta is exactly the one armed literal.
        let diff = git_out(&["diff", &format!("{PARENT}..{MERGE}"), "--", LOADER_RS]);
        assert!(diff.contains("-            limit: 4059"));
        assert!(diff.contains("+            limit: 4060"));
    }

    /// Novelty: no `w25kc ` stage marks, no add_key /
    /// request_key / keyctl machinery anywhere on the parent
    /// tree (the one `w25kcz` substring in an old sibling log
    /// is the shared hush prefix, not a keyctl mark).
    #[test]
    fn novelty_first_keyctl() {
        for (pat, paths) in [
            (
                "w25kc ",
                vec!["tools", "vmm_smoke", "kernel/tests", "init", "kernel/src"],
            ),
            (
                "add_key",
                vec![
                    "tools/linux-guest/src",
                    "vmm_smoke",
                    "kernel/tests",
                    "kernel/src",
                ],
            ),
            (
                "request_key",
                vec![
                    "tools/linux-guest/src",
                    "vmm_smoke",
                    "kernel/tests",
                    "kernel/src",
                ],
            ),
            (
                "W25KC_",
                vec!["tools", "vmm_smoke", "kernel/tests", "kernel/src"],
            ),
        ] {
            let hits = git_grep_files(pat, PARENT, &paths);
            assert!(
                hits.is_empty(),
                "{pat} already present on parent tree: {hits:?}"
            );
        }
    }

    /// The persona build artifacts the sidecar records are
    /// what THIS REVIEW rebuilt byte-exact; the pack recipe
    /// is mode 100755 and names only the authored sources.
    #[test]
    fn persona_rebuild_recorded() {
        let s = read_anchor(LANE_SIDECAR);
        for needle in [
            "a308e85d1f8a1a3ca2729e7c4587a4d523627e8c9f8c9ae1649408524fd786d6",
            "1ba2b4fb5548c48ac8e3dea01936271d674a248a9a2f58332109bb62a6e21ef7",
            "11,328",
            "12,288",
        ] {
            assert!(s.contains(needle), "sidecar missing rebuilt sha {needle}");
        }
        let pack_mode = git_out(&["ls-tree", MERGE, "--", PACK_SH]);
        assert!(
            pack_mode.starts_with("100755"),
            "pack script not 0755: {pack_mode}"
        );
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-keyctl-init.c", "-nostdlib", "initramfs.cpio"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The lane's own bookkeeping claims re-derived: TRACK-U
    /// row + "8 tests" literal matching the impl pin file's
    /// `#[test]` count, lib.rs sorted MODS/ROWS + END decl,
    /// .gitignore pair, US-ASCII authored files.
    #[test]
    fn lane_bookkeeping_honest() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-keyctl |"))
            .expect("impl row missing");
        assert!(row.contains("8 tests"), "impl row does not claim 8 tests");
        let impl_pin = read_anchor(IMPL_PIN);
        assert_eq!(
            impl_pin.matches("#[test]").count(),
            8,
            "impl pin file #[test] count drifted"
        );
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_w25_io_uring\"") < pos("\"r_w25_keyctl\"")
                && pos("\"r_w25_keyctl\"") < pos("\"r_w25_landlock\""),
            "impl MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-keyctl |\"") < pos("\"| w25-landlock |\""),
            "impl ROWS admit not sorted"
        );
        // The impl decl WAS the file's last `pub mod` line at
        // merge; this lane's own decl is appended directly
        // after it. Successor lanes append after ours -- the
        // positional claim is ours-or-a-successor, not a
        // frozen last-place assertion (integrator re-anchor,
        // head-relative class).
        assert!(lib.contains("pub mod r_w25_keyctl;"), "impl decl missing");
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap_or_else(|| panic!("no pub mod lines"));
        assert!(
            last_decl == "pub mod r_rev_w25_keyctl;" || crate::successor_admits(last_decl),
            "last END decl is {last_decl:?}; ours must append"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-keyctl/**/*.log",
            "!kernel/logs/w25-keyctl/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [
            INIT_C,
            UART_H,
            PACK_SH,
            LANE_DOC,
            IMPL_PIN,
            LANE_SIDECAR,
            LOG_CMD,
        ] {
            assert_ascii(p);
        }
    }

    /// The lane doc is honest where the sidecar is not:
    /// `clk=<rc>`, READ semantics, the wire-order block.
    #[test]
    fn lane_doc_honest() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-keyctl",
            "clk=<rc>",
            "w25kc all",
            "KEYCTL_READ",
            "session keyring",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        assert!(
            !doc.contains("reads 0 ms") && !doc.contains("buf, 4096"),
            "lane doc carries the sidecar's fabrications"
        );
    }

    /// F-W25KC-REV-4's premise re-derived green: the named
    /// member `r_audit_merge40::mods_rows_sortedness_documented`
    /// was ALREADY RED at the suite-pairing base `947f07bbf`
    /// -- the `pub mod r_audit_merge40;` decl sat 94 lines
    /// before EOF, outside the pin's `lines().rev().take(16)`
    /// window, so it can never be a head-only name.
    #[test]
    fn audit40_member_red_at_base() {
        let pin = read_anchor(AUDIT40);
        assert!(
            pin.contains("lines().rev().take(16)"),
            "audit40 pin no longer asserts the 16-line tail"
        );
        let base_lib = git_out(&["show", &format!("{PARENT}:{LIB_RS}")]);
        let total = base_lib.lines().count();
        let decl = base_lib
            .lines()
            .position(|l| l.contains("pub mod r_audit_merge40;"))
            .expect("decl missing at base");
        let from_eof = total - decl - 1;
        assert!(
            from_eof >= 16,
            "decl {from_eof} lines from EOF -- inside take(16), premise broken"
        );
        let tail_has = base_lib
            .lines()
            .rev()
            .take(16)
            .any(|l| l.contains("pub mod r_audit_merge40;"));
        assert!(
            !tail_has,
            "decl inside the tail -- member could be head-only"
        );
    }

    // --- B. defect_* pins: each asserts the FIXED state and
    //        stays expected-red until the corrective lane lands.

    /// F-W25KC-REV-1 (nn): the lane sidecar's ini bullet
    /// glosses `clk=0` as "clock_gettime(CLOCK_MONOTONIC)
    /// reads 0 ms at wire time (clk=0 -- guest monotonic
    /// clock epoch; recorded, never asserted)". `clk=` is
    /// the syscall's return code -- the persona stores the
    /// rc in `crc` and prints it; the lane's own doc says
    /// `clk=<rc>` and its own pin's assert message names it
    /// the rc. Same class charged on rev-w25-getrandom.
    /// FIXED: the ini bullet names clk= the clock_gettime
    /// syscall rc -- the "0 ms"/"epoch" gloss is gone.
    #[test]
    fn defect_n_w25kc_rev1_sidecar_clk_gloss() {
        let s = read_anchor(LANE_SIDECAR);
        let ini = s.find("ini =").expect("ini bullet missing");
        let win = &s[ini..(ini + 700).min(s.len())];
        assert!(
            !win.contains("0 ms") && !win.contains("clock epoch"),
            "F-W25KC-REV-1 unhealed: clk= still glossed as a ms reading"
        );
        assert!(
            win.contains("rc") || win.contains("return code") || win.contains("syscall rc"),
            "F-W25KC-REV-1 unhealed: ini bullet does not name clk= the syscall rc"
        );
    }

    /// F-W25KC-REV-2 (nn): the sidecar's red bullet records
    /// `keyctl(KEYCTL_READ=11, k1, buf, 4096)` -- the
    /// committed call reads `rbuf` with `sizeof(rbuf)` = 256
    /// (init.c :181 declares `rbuf[256]`; :280 passes
    /// `sizeof(rbuf)`). FIXED: the bullet records the real
    /// 256-byte buffer.
    #[test]
    fn defect_n_w25kc_rev2_sidecar_read_buflen() {
        let s = read_anchor(LANE_SIDECAR);
        let red = s.find("red =").expect("red bullet missing");
        let win = &s[red..(red + 900).min(s.len())];
        assert!(
            !win.contains("buf, 4096"),
            "F-W25KC-REV-2 unhealed: READ still recorded with buflen 4096"
        );
        assert!(
            win.contains("256") || win.contains("sizeof(rbuf)") || win.contains("rbuf"),
            "F-W25KC-REV-2 unhealed: real rbuf[256] not recorded"
        );
    }

    /// F-W25KC-REV-3 (nn): the sidecar records "the
    /// poisoned short-buffer probe (buflen 4, ...)" -- the
    /// committed probe buflen is `kc_len(P2) - 1` = 18
    /// (init.c :286). FIXED: the bullet records the real
    /// buflen 18.
    #[test]
    fn defect_n_w25kc_rev3_sidecar_short_buflen() {
        let s = read_anchor(LANE_SIDECAR);
        let red = s.find("red =").expect("red bullet missing");
        let win = &s[red..(red + 900).min(s.len())];
        assert!(
            !win.contains("buflen 4") && !win.contains("4, buffer primed"),
            "F-W25KC-REV-3 unhealed: short probe still recorded at buflen 4"
        );
        assert!(
            win.contains("18") || win.contains("kc_len(P2)"),
            "F-W25KC-REV-3 unhealed: real buflen 18 not recorded"
        );
    }

    /// F-W25KC-REV-4 (nn): the lane's "+34 newly-red" member
    /// record (the PR body -- never committed) names
    /// `r_audit_merge40::mods_rows_sortedness_documented` an
    /// END-tail-census member; that pin was already red at
    /// the suite's base `947f07bbf` (decl 94 lines before
    /// EOF, outside `take(16)`), so it can never be head-only.
    /// The durable committed surface for the correction is
    /// the sidecar's SECOND PASS section (missing today --
    /// F-5). FIXED: the sidecar's SECOND PASS names a
    /// committed head-only diff record and does not name
    /// the red-at-base pin a member.
    #[test]
    fn defect_n_w25kc_rev4_disclosed_red_members() {
        let s = read_anchor(LANE_SIDECAR);
        let sp = s
            .find("SECOND PASS")
            .expect("F-W25KC-REV-4 unhealed: no SECOND PASS section");
        let win = &s[sp..];
        assert!(
            win.contains("head-only") || win.contains("comm"),
            "F-W25KC-REV-4 unhealed: no committed head-only record bound"
        );
        assert!(
            !win.contains("r_audit_merge40::mods_rows_sortedness_documented"),
            "F-W25KC-REV-4 unhealed: red-at-base pin still named a member"
        );
    }

    /// F-W25KC-REV-5 (nn): the lane's TRACK-U gate cell
    /// claims "verbatim tails + gate records" live in the
    /// sidecar -- the file carries none of the family's
    /// three committed sections: no FOREIGN STAGED FEEDS
    /// (the w24 hvc0in feed :9577 + the w25nl all-zero
    /// census :116070 + the absent w25pv print -- all
    /// undisclosed), no GATES, no SECOND PASS. FIXED: the
    /// sidecar carries the three sections.
    #[test]
    fn defect_n_w25kc_rev5_sidecar_gate_sections() {
        let s = read_anchor(LANE_SIDECAR);
        for section in ["FOREIGN STAGED FEEDS", "GATES", "SECOND PASS"] {
            assert!(
                s.contains(section),
                "F-W25KC-REV-5 unhealed: sidecar lacks {section}"
            );
        }
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `| w25-keyctl-rev |`
    /// END row, MODS sorted seat (r_rev_w25_ipv6 <
    /// r_rev_w25_keyctl < r_rev_w25_landlock), ROWS
    /// pair-adjacent after the impl row and before
    /// `| w25-landlock |`, END decl appended with the hatch
    /// comment, .gitignore pair, review doc + sidecar +
    /// evidence present, US-ASCII authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_ipv6\"") < pos("\"r_rev_w25_keyctl\"")
                && pos("\"r_rev_w25_keyctl\"") < pos("\"r_rev_w25_landlock\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-keyctl |\"") < pos("\"| w25-keyctl-rev |\"")
                && pos("\"| w25-keyctl-rev |\"") < pos("\"| w25-landlock |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_keyctl;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-keyctl-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-keyctl/**/*.log",
            "!kernel/logs/rev-w25-keyctl/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [REVIEW_DOC, SIDECAR, EVIDENCE, SOURCE_AUDIT, SELF_RS] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        for p in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_ascii(p);
        }
    }

    /// The review doc and sidecar carry the verdict and the
    /// finding ids.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "0C/0M/0m/5nn",
            "F-W25KC-REV-1",
            "F-W25KC-REV-2",
            "F-W25KC-REV-3",
            "F-W25KC-REV-4",
            "F-W25KC-REV-5",
            "5b54774c5",
            "e8c4c8ce",
            "120361348",
            "116,078",
            "67bf908f",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-keyctl"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are
    /// this review's five defect pins plus the ambient
    /// committed-delta expected-red family (foreign
    /// corr_scope_*/zero_(unowned_)production_bytes/
    /// impl_scope_*/lane_scope_* window guards +
    /// r_rev_w16_unsafe_docs::bookkeeping +
    /// r_rev_w1*::review_bookkeeping + defect_states_verbatim
    /// census drift) -- the class a review branch trips by
    /// adding files. Zero impl-module reds; zero base-only.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_keyctl::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name.contains("rows")
                    || name.contains("bookkeeping")
                    || name.contains("production_bytes")
                    || name.contains("stage_span")
                    || name.contains("frozen")
                    || name.contains("defect_states")
                    || name.contains("verbatim")
                    || name == "r_rev_w16_unsafe_docs::tests::bookkeeping",
                "unclassified head-only red: {name}"
            );
        }
        for i in 1..=5 {
            let tag = format!("defect_n_w25kc_rev{i}");
            assert!(
                head.iter().any(|n| n.contains(&tag)),
                "this review's F-{i} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_keyctl::tests::")),
            "impl pin unexpectedly red"
        );
        assert!(
            baseonly(&comm).is_empty(),
            "base-only reds present: {:?}",
            baseonly(&comm)
        );
    }
}
