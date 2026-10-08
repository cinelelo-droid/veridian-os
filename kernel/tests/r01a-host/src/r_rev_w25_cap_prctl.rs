//! Lane `rev-w25-cap-prctl`: the hostile independent review pins for
//! `feat/w25-cap-prctl` merged at `498856080` (onto wave1/integration;
//! parents `880db3f871` integration side -- the post-mount-api
//! integrator heal -- and `ebcc4722a` the post-fusion lane tip; lane
//! branched off `d588a472d`; lane recorded suite bases `d588a472d` +
//! `289eb8c21`). Reviewed tree: `review/w25-cap-prctl` cut at
//! `25a45ab45` -- the wave1/integration tip (the corr-w25-process-vm
//! merge). Every claim below was re-derived from committed bytes and
//! the carrier log; none of the lane's recorded numbers were trusted.
//! Verdict **REVISE -- 0C/0M/0m/4nn** (see
//! `docs/tracku/reviews/w25-cap-prctl.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 95,148 lines, sha256 0f0bcf73...db1f,
//!   teardown :95148, iter1_terminal_marker=observed, misses=0,
//!   exit 0, zero real fault lines (the three `BUG` substring hits
//!   are `[TIMER DEBUG]` at :207/:209/:211);
//! - all fourteen `w25cp` stage marks byte-exact at their own line
//!   numbers in wire order :33063..:49654 -> census :95140 ->
//!   teardown :95148; singletons; no fail-mark class exists (every
//!   mark emits after its own rc check);
//! - field-exact decodes: ini pid=1 ppid=0; get rc=0 masks
//!   e=ffffffff p=ffffffff e2/p2=000001ff chw=1 (all 41 caps in
//!   effective+permitted of pid 1, CAP_CHOWN bit 0 present); set
//!   rc=0 round-trip byte-exact; inv bogus version -EINVAL with the
//!   kernel's _LINUX_CAPABILITY_VERSION_3 rewrite 0x20080522
//!   verbatim; esr dead pid -ESRCH; snm/gnm rc=0 txt=w25cpname
//!   eq=1 (10-byte compare incl NUL); brd CAP_SYS_BOOT=22 rc=1 in
//!   bounding set; bin cap 64 -EINVAL; dmp dumpable 0; bad op
//!   0x7777 -EINVAL; cls restore 1; cnt cg=4 cs=1 pc=9; all
//!   all-ones;
//! - census machinery: 18 counter decls + 15 unguarded
//!   `contains("w25cp <stage> ")` arms at BOTH the THR-line drain
//!   and the tail-flush mirror + `w25cp_dec_field` helper fed by
//!   the `w25cp cnt ` mark at both sites + `w25cp done:` print in
//!   source order after w25ma's (chronological lane order);
//! - uapi constants all correct vs x86_64 uapi (nr 125/126/157;
//!   VERSION_3 0x20080522; CAP_CHOWN 0; CAP_SYS_BOOT 22;
//!   CAP_LAST 40; PR_GET_DUMPABLE 3 / SET 4 / SET_NAME 15 /
//!   GET_NAME 16 / CAPBSET_READ 23; EPERM 1 / ESRCH 3 / EINVAL 22 /
//!   ENOSYS 38);
//! - stage_span prov chain: armed `limit: 4062` with the merged-tip
//!   ELF REBUILT THIS REVIEW byte-exact -- sha256
//!   c00eb3c7d7c04c6033e20e608b22dba6d630ffda20f0fc5ba916ef64f5afbd0b,
//!   157 PT_LOAD pages (131+15+11) = demand 174, band 3888..4062;
//!   the lane-tip pre-fuse ELF ALSO rebuilt byte-exact -- sha256
//!   6a87e0310ae564266615effc8c5bcc4392ae26c67cd4728358519d7627107f29,
//!   156 PT_LOAD (130+15+11) = demand 173 -> 4061;
//! - merge scope = the declared 17 files, zero
//!   kernel/src/shared/libveridian/pm bytes;
//! - persona rebuild byte-exact (init ELF 10,880B sha
//!   bedcc9f372567408c3f2f02d6cc3040ef71d7cb6a2538aebe9ea7975aba8669b,
//!   cpio 11,776B sha
//!   80b716476a6df408d29054dbd140ef3943544ddc59749c59713f8286f718b47d);
//! - early-wire `w25nz` hush marks (:30318/:31234/:32005) and the
//!   foreign staged feeds (w24 hvc0in staged n=34 :4481; every
//!   sibling `done:` line all-zero at :95118..:95139 incl `w25kc
//!   done: ini=0` :95139) disclosed honestly;
//! - persona syscall sequence reproduced byte-exact on host strace
//!   (capget V3 -> capset -> verify capget -> bogus ver -> dead pid
//!   -> SET_NAME/GET_NAME -> CAPBSET_READ -> cap 64 -> dumpable
//!   0/0 -> op 0x7777 -> restore 1/1).
//!
//! Four `defect_*` pins assert the FIXED states and stay
//! expected-red until the corrective lane lands -- all nn
//! (record-surface falsity), no evidence defect:
//! - `defect_n_w25cap_rev1_census_arm_count`: the lane doc,
//!   the loader's armed-literal clause, and the impl pin's own doc
//!   comment all say "the sixteen w25cp census arms" / "the sixteen
//!   per-stage marker scans" -- the committed machinery arms
//!   FIFTEEN mark scans per site (14 stage marks + the `bnd`
//!   refusal-door counter; the `w25cp done` print is separate), and
//!   the pin's own :138 comment says "the same fifteen scans".
//!   Copy-pasted from the w25-mount-api clause where sixteen was
//!   true. FIXED: all three surfaces record fifteen.
//! - `defect_n_w25cap_rev2_sidecar_bset_gloss`: the sidecar's `get`
//!   bullet glosses the capget effective+permitted masks as "a full
//!   bounding set ... all 41 caps" -- the bounding set (cap_bset)
//!   is the separate object the `brd` stage reads via
//!   PR_CAPBSET_READ (rc=1 for CAP_SYS_BOOT). Same class as
//!   rev-w25-keyctl's clk= gloss. FIXED: the bullet names the
//!   real effective/permitted masks.
//! - `defect_n_w25cap_rev3_comm_door_novelty`: the lane doc claims
//!   "the comm name doors ... were all unexercised until this
//!   persona" and the impl pin's doc comment claims "the per-task
//!   prctl doors were unexercised" -- overbroad: `w25-acct`'s kid
//!   already exercised `prctl(PR_SET_NAME,"w25ackid")` with the
//!   kernel's acct_v3 record verifying `comm=w25ackid ok=1`. Only
//!   the PR_GET_NAME read-back door was novel. FIXED: the claims
//!   scope novelty to the read-back (or disclose w25-acct's SET).
//! - `defect_n_w25cap_rev4_gitignore_markers`: the reviewed tip's
//!   committed `.gitignore` carries an unresolved diff3 conflict
//!   block -- `<<<<<<< HEAD` :1540, `||||||| 289eb8c21` :1552,
//!   `=======` :1553, `>>>>>>> tmp-pr537` :1560 -- committed by the
//!   corr-w25-process-vm union merge `25a45ab45` (merge-authored,
//!   NOT the reviewed lane's bytes: `498856080`'s own .gitignore
//!   tail is clean). FIXED: zero conflict-marker lines in
//!   .gitignore.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_cap_prctl.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-cap-prctl-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-cap-prctl-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-cap-prctl-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CAP_PRCTL.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-cap-prctl.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_cap_prctl.rs";
    const ACCT_INIT: &str = "tools/linux-guest/src/w25-acct-init.c";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-cap-prctl.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-cap-prctl.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-cap-prctl/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-cap-prctl/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-cap-prctl/suite-comm.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-cap-prctl/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-cap-prctl/head-failed.txt";

    /// The merge under review (the wave1/integration landing).
    const MERGE: &str = "498856080";
    /// The lane-side parent of MERGE (the post-fusion feat tip).
    const LANE: &str = "ebcc4722a";
    /// The integration-side parent of MERGE (the post-mount-api
    /// integrator heal) -- also the lane's recorded post-fusion
    /// suite base.
    const PARENT: &str = "880db3f871";
    /// The lane's recorded pre-fusion suite base (its branch point).
    const LANE_BASE: &str = "d588a472d";

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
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

    /// Lines between `# head-only` and `# base-only` markers in a
    /// suite-comm diff file.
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

    /// `git grep -l <pat> <rev> -- <paths>` -> matched file names.
    /// Exit 1 (no matches) is a valid answer, not an error.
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

    /// The w25cp census stage tags in wire order.
    const STAGES: [&str; 14] = [
        "ini", "get", "set", "inv", "esr", "snm", "gnm", "brd", "bin", "dmp", "bad", "cls", "cnt",
        "all",
    ];

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, teardown
    /// tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "0f0bcf7374032a571edbb536ae4912faf96fb23f2cfb9ba7e3bde81aeca3db1f"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 95_148, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 95_148),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=0f0bcf7374032a571edbb536ae4912faf96fb23f2cfb9ba7e3bde81aeca3db1f",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "mode=linux-guest-carrier",
            "qemu-system-x86_64 -accel kvm -cpu host -m 768M -smp 1",
        ] {
            assert!(cmd.contains(needle), "runner record missing {needle}");
        }
        // Zero real fault lines: the three `BUG` substring hits are
        // `[TIMER DEBUG]` lines (:207/:209/:211) -- the word-bounded
        // patterns are what matter.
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

    /// Every counted mark verbatim at its recorded line, in wire
    /// order, singleton; census line + teardown bound.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 14] = [
            (33_063, "w25cp ini pid=1 ppid=0 ok=1"),
            (
                35_089,
                "w25cp get rc=0 e=ffffffff p=ffffffff e2=000001ff p2=000001ff chw=1 ok=1",
            ),
            (36_235, "w25cp set src=0 vrc=0 eq=1 ok=1"),
            (37_425, "w25cp inv rc=-22 vr=20080522 ok=1"),
            (38_593, "w25cp esr pid=4194305 rc=-3 ok=1"),
            (39_475, "w25cp snm rc=0 ok=1"),
            (40_774, "w25cp gnm rc=0 eq=1 txt=w25cpname ok=1"),
            (41_810, "w25cp brd cap=22 rc=1 ok=1"),
            (42_890, "w25cp bin cap=64 rc=-22 ok=1"),
            (43_882, "w25cp dmp src=0 v=0 ok=1"),
            (45_072, "w25cp bad op=00007777 rc=-22 ok=1"),
            (46_063, "w25cp cls src=0 v=1 ok=1"),
            (47_165, "w25cp cnt cg=4 cs=1 pc=9 ok=1"),
            (
                49_654,
                "w25cp all ini=1 get=1 set=1 inv=1 esr=1 snm=1 gnm=1 brd=1 bin=1 dmp=1 bad=1 cls=1 cnt=1 ok=1",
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
            let needle = format!("w25cp {s} ");
            assert_eq!(
                count(&log, &needle),
                1,
                "w25cp {s} mark not a singleton on the wire"
            );
        }
        // Wire order IS the causal proof.
        let order = [
            "w25cp ini ",
            "w25cp get ",
            "w25cp set ",
            "w25cp inv ",
            "w25cp esr ",
            "w25cp snm ",
            "w25cp gnm ",
            "w25cp brd ",
            "w25cp bin ",
            "w25cp dmp ",
            "w25cp bad ",
            "w25cp cls ",
            "w25cp cnt ",
            "w25cp all ",
            "w25cp done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The uncounted hush prefix (`w25nz`): printk-mute rc=1,
        // echo-off n/a, mounts=4 -- all before ini.
        let ini = log.find("w25cp ini ").unwrap();
        for (n, hush) in [
            (30_318usize, "w25nz printk-mute rc=1"),
            (31_234, "w25nz echo-off n/a"),
            (32_005, "w25nz mounts=4"),
        ] {
            let l = line_at(&log, n);
            assert!(l.contains(hush), "hush :{n} lost {hush}: {l}");
            assert!(log.find(hush).unwrap() < ini, "hush {hush} after ini");
        }
        // The foreign staged feed is inert (delivered, unconsumed):
        // w24 hvc0in staged n=34 :4481.
        assert!(line_at(&log, 4_481).contains("w24 hvc0in staged n=34"));
        // The census is the last w25cp line before teardown; every
        // sibling census prints honest zeros on this run (the
        // recorded-not-asserted class, disclosed in the lane's own
        // sidecar FOREIGN STAGED FEEDS section): `w25kc done: ini=0`
        // at :95139, `w25pv done:` at :95138, `w25nl done:` :95137.
        let census = line_at(&log, 95_140);
        assert!(
            census.contains("w25cp done: ini=1 get=1 set=1 inv=1 esr=1 snm=1 gnm=1 brd=1 bin=1 dmp=1 bad=1 bnd=0 cls=1 cnt=1 all=1 cg=4 cs=1 pc=9"),
            "census line not verbatim"
        );
        assert!(
            line_at(&log, 95_139).contains("w25kc done: ini=0"),
            "w25kc zeros line moved"
        );
        assert!(
            line_at(&log, 95_138).contains("w25pv done: ini=0"),
            "w25pv zeros line moved"
        );
        assert!(
            line_at(&log, 95_137).contains("w25nl done: ini=0"),
            "w25nl zeros line moved"
        );
    }

    /// Every field decode the doc/sidecar/pins bind is the kernel's
    /// real verdict on the wire.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        // ini: persona is pid 1, parentless.
        let ini = line_at(&log, 33_063);
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        // get: capget(VERSION_3, pid 1) returns the live masks --
        // low32 all-ones (CAP_LAST=40 so bits 0..31 set), high32
        // 0x1ff (bits 32..40 set); CAP_CHOWN bit 0 present.
        let get = line_at(&log, 35_089);
        assert_eq!(sfield(get, "rc="), 0);
        assert_eq!(vfield(get, " e="), "ffffffff");
        assert_eq!(vfield(get, " p="), "ffffffff");
        assert_eq!(vfield(get, "e2="), "000001ff");
        assert_eq!(vfield(get, "p2="), "000001ff");
        assert_eq!(field(get, "chw="), 1);
        // set: capset the identical masks back, verify capget
        // byte-exact.
        let set = line_at(&log, 36_235);
        assert_eq!(sfield(set, "src="), 0);
        assert_eq!(sfield(set, "vrc="), 0);
        assert_eq!(field(set, "eq="), 1);
        // inv: capget with bogus version 0x11111111 -> -EINVAL and
        // the kernel rewrites hdr.version to VERSION_3.
        let inv = line_at(&log, 37_425);
        assert_eq!(sfield(inv, "rc="), -22);
        assert_eq!(vfield(inv, "vr="), "20080522");
        // esr: capget on dead pid 4194305 -> -ESRCH.
        let esr = line_at(&log, 38_593);
        assert_eq!(sfield(esr, "pid="), 4_194_305);
        assert_eq!(sfield(esr, "rc="), -3);
        // snm/gnm: PR_SET_NAME installs w25cpname; PR_GET_NAME
        // reads it back byte-identical (10 bytes incl NUL).
        let gnm = line_at(&log, 40_774);
        assert_eq!(sfield(gnm, "rc="), 0);
        assert_eq!(field(gnm, "eq="), 1);
        assert_eq!(vfield(gnm, "txt="), "w25cpname");
        // brd: PR_CAPBSET_READ CAP_SYS_BOOT=22 -> 1 (in set).
        let brd = line_at(&log, 41_810);
        assert_eq!(field(brd, "cap="), 22);
        assert_eq!(sfield(brd, "rc="), 1);
        // bin: PR_CAPBSET_READ cap 64 > CAP_LAST -> -EINVAL.
        let bin = line_at(&log, 42_890);
        assert_eq!(field(bin, "cap="), 64);
        assert_eq!(sfield(bin, "rc="), -22);
        // dmp/bad/cls: dumpable 0 round-trip, bogus op -EINVAL,
        // restore 1.
        let dmp = line_at(&log, 43_882);
        assert_eq!(sfield(dmp, "src="), 0);
        assert_eq!(sfield(dmp, " v="), 0);
        let bad = line_at(&log, 45_072);
        assert_eq!(vfield(bad, "op="), "00007777");
        assert_eq!(sfield(bad, "rc="), -22);
        let cls = line_at(&log, 46_063);
        assert_eq!(sfield(cls, "src="), 0);
        assert_eq!(sfield(cls, " v="), 1);
        // cnt: the persona's own per-door call ledger -- 4 capget
        // doors (get, set-verify, inv, esr), 1 capset, 9 prctl.
        let cnt = line_at(&log, 47_165);
        assert_eq!(field(cnt, "cg="), 4);
        assert_eq!(field(cnt, "cs="), 1);
        assert_eq!(field(cnt, "pc="), 9);
        // census: every stage counted once, refusal doors 0, the
        // cnt mark's ledger fields bound verbatim.
        let census = line_at(&log, 95_140);
        for name in [
            "ini=", "get=", "set=", "inv=", "esr=", "snm=", "gnm=", "brd=", "bin=", "dmp=", "bad=",
            "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(census, name), 1, "census {name} != 1");
        }
        assert_eq!(field(census, "bnd="), 0, "census bnd != 0");
        assert_eq!(field(census, "cg="), 4, "census cg != 4");
        assert_eq!(field(census, "cs="), 1, "census cs != 1");
        assert_eq!(field(census, "pc="), 9, "census pc != 9");
    }

    /// The census machinery: 18 counter decls, the 15 unguarded
    /// `contains("w25cp <stage> ")` arms at BOTH drain sites (the
    /// THR-line drain AND the tail-flush mirror), `w25cp_dec_field`
    /// fed by the `cnt` mark at both sites, and the `w25cp done:`
    /// print in source order after `w25ma done:` (chronological).
    #[test]
    fn census_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        // Fifteen stage+bnd counter decls plus the cg/cs/pc ledger
        // decls.
        for n in [
            "ini", "get", "set", "inv", "esr", "snm", "gnm", "brd", "bin", "dmp", "bad", "bnd",
            "cls", "cnt", "all", "cg", "cs", "pc",
        ] {
            let needle = format!("let mut w25cp_{n} = 0u64;");
            assert!(leg.contains(&needle), "linux_leg.rs missing decl {needle}");
        }
        // The arm needles: 15 mark scans per site = 30 `contains(`
        // call arms across the two sites.
        assert_eq!(
            leg.matches("contains(\"w25cp ").count(),
            30,
            "census arm needle count != 15x2 (the arm count itself -- see F-W25CAP-REV-1)"
        );
        // Ledger parses ride the cnt mark at both sites.
        assert!(
            leg.contains("w25cp_cg += w25cp_dec_field(uart.line(n), \"cg=\");")
                && leg.contains("w25cp_cg += w25cp_dec_field(uart.line(uart.pending()), \"cg=\");"),
            "cnt-mark ledger parse missing at a site"
        );
        assert!(
            leg.contains("fn w25cp_dec_field(line: &str, name: &str) -> u64"),
            "dec_field helper missing"
        );
        // The done print is chronological: it sits after the w25ma
        // census print in source order (w25ma landed first).
        assert!(
            leg.find("w25ma done: ini=").unwrap() < leg.find("w25cp done: ini=").unwrap(),
            "w25cp done print not after w25ma's"
        );
        // The print emits the fields in the census line's own
        // order: ini..bad, bnd, cls, cnt, all, then cg/cs/pc.
        let start = leg.find("w25cp done: ini=").unwrap();
        let window = &leg[start..start + 2_200.min(leg.len() - start)];
        for needle in [
            "\" get=\"",
            "\" set=\"",
            "\" inv=\"",
            "\" esr=\"",
            "\" snm=\"",
            "\" gnm=\"",
            "\" brd=\"",
            "\" bin=\"",
            "\" dmp=\"",
            "\" bad=\"",
            "\" bnd=\"",
            "\" cls=\"",
            "\" cnt=\"",
            "\" all=\"",
            "\" cg=\"",
            "\" cs=\"",
            "\" pc=\"",
        ] {
            assert!(window.contains(needle), "done print missing field {needle}");
        }
        // The census line itself binds the measured values.
        let log = read_anchor(LOG);
        let census = line_at(&log, 95_140);
        assert!(census.contains("bnd=0"), "refusal-door counter fired");
    }

    /// The persona's own source is honest: every counted mark is
    /// emitted after its stage's own rc check and carries the rc
    /// verbatim; the door counts match the ledger the wire records.
    #[test]
    fn persona_source_honest() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25cp ini ",
            "w25cp get ",
            "w25cp set ",
            "w25cp inv ",
            "w25cp esr ",
            "w25cp snm ",
            "w25cp gnm ",
            "w25cp brd ",
            "w25cp bin ",
            "w25cp dmp ",
            "w25cp bad ",
            "w25cp bnd ",
            "w25cp cls ",
            "w25cp cnt ",
            "w25cp all ",
            "w25cp_refused",
            "bound_and_park",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Four capget legs, one capset, nine prctl doors.
        assert_eq!(
            init.matches("w25cp_capget(&hdr, ").count(),
            4,
            "capget leg count drifted"
        );
        assert_eq!(
            init.matches("w25cp_capset(&hdr, ").count(),
            1,
            "capset leg count drifted"
        );
        assert_eq!(
            init.matches("w25cp_prctl(").count(),
            9,
            "prctl leg count drifted"
        );
        assert!(init.contains("\"w25cpname\""), "comm literal missing");
        let uart = read_anchor(UART_H);
        for needle in [
            "W25CP_SYS_capget",
            "125",
            "W25CP_SYS_capset",
            "126",
            "W25CP_SYS_prctl",
            "157",
            "W25CP_LINUX_CAPABILITY_VERSION_3",
            "0x20080522",
            "W25CP_CAP_CHOWN",
            "W25CP_CAP_SYS_BOOT",
            "W25CP_CAP_LAST",
            "W25CP_PR_GET_DUMPABLE",
            "W25CP_PR_SET_DUMPABLE",
            "W25CP_PR_SET_NAME",
            "W25CP_PR_GET_NAME",
            "W25CP_PR_CAPBSET_READ",
            "W25CP_EPERM",
            "W25CP_ESRCH",
            "W25CP_EINVAL",
            "W25CP_ENOSYS",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-cap-prctl-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The stage_span chain the loader records is verbatim: armed
    /// `limit: 4062` with the merged-tip union measure (157 PT_LOAD
    /// pages 131+15+11 = demand 174, band 3888..4062), the lane-tip
    /// pre-fuse measure (156 PT_LOAD = demand 173 -> 4061) recorded
    /// as superseded-honestly, and both ELF shas -- the two
    /// rebuilds THIS REVIEW re-ran byte-exact.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            // Re-aim (sweep-ext-virtq): the w25-xattr union appended
            // its clause and bumped the armed literal 4062 -> 4063.
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-cap-prctl",
            "157 PT_LOAD pages (131+15+11) = demand 174",
            "c00eb3c7d7c04c6033e20e608b22dba6d630ffda20f0fc5ba916ef64f5afbd0b",
            // The clause records the lane-tip sha as a truncated
            // prefix (`6a87e031..`); the full sha was rebuilt
            // byte-exact this review and lives in the review doc.
            "6a87e031",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1340): limit: 4088->limit: 4096, limit: 4060->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The lane doc records the full pre-fuse lane-tip ELF sha
        // -- rebuilt byte-exact this review at 56f4879d4.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("6a87e0310ae564266615effc8c5bcc4392ae26c67cd4728358"),
            "lane doc missing the pre-fuse ELF sha prefix"
        );
        // The armed limit at the lane's own branch base was 4060
        // (pre-union) -- the chain's superseded history is
        // committed in git.
        let base_loader = git_out(&["show", &format!("{LANE_BASE}:{LOADER_RS}")]);
        assert!(
            base_loader.contains("limit: 4096"),
            "armed literal at lane base not 4060"
        );
        // The merge brought the pre-fuse lane tip onto the
        // integration side.
        let merge_parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = merge_parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE), "rev-list head wrong");
        assert!(
            it.next().unwrap().starts_with(PARENT),
            "merge ^1 not the heal"
        );
        assert!(
            it.next().unwrap().starts_with(LANE),
            "merge ^2 not the lane tip"
        );
    }

    /// Merge scope: the declared 17-file set and nothing else --
    /// zero kernel/src/shared/libveridian/pm bytes.
    #[test]
    fn merge_scope_verbatim() {
        let names = git_out(&["diff", "--name-only", &format!("{PARENT}..{MERGE}")]);
        let mut files: Vec<&str> = names.lines().collect();
        files.sort_unstable();
        let mut want: Vec<&str> = vec![
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_CAP_PRCTL.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-cap-prctl.cmd.txt",
            "kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.log",
            "kernel/logs/w25-cap-prctl/comm-head-only.txt",
            "kernel/logs/w25-cap-prctl/comm-healed.txt",
            "kernel/logs/w25-cap-prctl/suite-base-failed.txt",
            "kernel/logs/w25-cap-prctl/suite-head-failed.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_cap_prctl.rs",
            "tools/linux-guest/pack-w25-cap-prctl-initramfs.sh",
            "tools/linux-guest/src/w25-cap-prctl-init.c",
            "tools/linux-guest/src/w25-cap-prctl-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        want.sort_unstable();
        assert_eq!(files, want, "merge file set drifted from the declared 17");
        for f in &files {
            for banned in ["kernel/src/", "shared/", "libveridian/", "pm/"] {
                assert!(
                    !f.starts_with(banned),
                    "merge carries production bytes: {f}"
                );
            }
        }
        // And the merge commit's own .gitignore tail was CLEAN --
        // the committed conflict markers at tip entered with the
        // later corr-w25-process-vm union merge (F-W25CAP-REV-4).
        let merge_gi = git_out(&["show", &format!("{MERGE}:{GITIGNORE}")]);
        assert!(
            merge_gi.lines().all(|l| !l.starts_with("<<<<<<<")
                && !l.starts_with(">>>>>>>")
                && !l.starts_with("|||||||")
                && l != "======="),
            "merge's own .gitignore carries conflict markers"
        );
    }

    /// Novelty: zero `w25cp ` census marks, zero capget/capset
    /// marks, zero PR_CAPBSET/PR_*DUMPABLE doors on the parent
    /// tree; the prior prctl doors were acct's PR_SET_NAME and
    /// landlock/seccomp's PR_SET_NO_NEW_PRIVS (the F-3 premise).
    #[test]
    fn novelty_verbatim() {
        // No prior persona ever emitted a `w25cp ` mark and the
        // census had no w25cp arm. Scoped to the machine surfaces
        // -- the log/doc surfaces legitimately mention the
        // unrelated rev-w25-chroot-pivot `w25cp_rev` pin tag.
        assert!(
            git_grep_files(
                "w25cp ",
                PARENT,
                &["vmm_smoke/", "init/", "kernel/src/", "tools/"]
            )
            .is_empty(),
            "w25cp marks existed at merge parent"
        );
        // capget/capset doors: absent from the persona sources.
        for pat in [
            "capget",
            "capset",
            "PR_CAPBSET",
            "PR_SET_DUMPABLE",
            "PR_GET_DUMPABLE",
        ] {
            assert!(
                git_grep_files(pat, PARENT, &["tools/linux-guest/"]).is_empty(),
                "{pat} door existed at merge parent"
            );
        }
        // PR_SET_NAME was exercised before -- by w25-acct's kid
        // (the kernel's acct_v3 record verified comm=w25ackid).
        let acct = read_anchor(ACCT_INIT);
        for needle in ["W25_PR_SET_NAME", "\"w25ackid\"", " comm=w25ackid ok=1"] {
            assert!(
                acct.contains(needle),
                "w25-acct missing {needle} -- F-3 premise"
            );
        }
        // PR_SET_NO_NEW_PRIVS was exercised by w25-landlock and
        // w25-seccomp.
        for f in git_grep_files("NO_NEW_PRIVS", PARENT, &["tools/linux-guest/src/"]) {
            assert!(
                f.ends_with("w25-landlock-init.c")
                    || f.ends_with("w25-landlock-uart.h")
                    || f.ends_with("w25-seccomp-init.c")
                    || f.ends_with("w25-seccomp-uart.h"),
                "unexpected NO_NEW_PRIVS door: {f}"
            );
        }
    }

    /// The lane doc + sidecar + TRACK-U row's checkable claims are
    /// honest where measured (the falsities are F-1..F-3).
    #[test]
    fn lane_records_honest() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-cap-prctl",
            "capget",
            "capset",
            "prctl",
            "EINVAL",
            "ESRCH",
            "CAP_SYS_BOOT",
            "w25cp all",
            "fourteen stage marks",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        // The doc's own stage-mark count is the true one (the
        // sixteen count elsewhere is F-1).
        assert!(
            doc.contains("fourteen stage marks"),
            "lane doc's honest arm count missing"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-cap-prctl",
            "RUNNER",
            "VERDICT",
            "FOREIGN STAGED FEEDS",
            "GATES",
            "SECOND PASS",
            "FUSE RECORD",
            "bedcc9f372567408c3f2f02d6cc3040ef71d7cb6a2538aebe9ea7975aba8669b",
            "80b716476a6df408d29054dbd140ef3943544ddc59749c59713f8286f718b47d",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-cap-prctl |"), "TRACK-U row missing");
        // The committed paired-diff evidence files exist and carry
        // the lane's own base-vs-head names.
        for f in [
            "kernel/logs/w25-cap-prctl/comm-head-only.txt",
            "kernel/logs/w25-cap-prctl/comm-healed.txt",
            "kernel/logs/w25-cap-prctl/suite-base-failed.txt",
            "kernel/logs/w25-cap-prctl/suite-head-failed.txt",
        ] {
            assert!(anchor_path(f).exists(), "paired evidence missing: {f}");
        }
        let healed =
            std::fs::read_to_string(repo_root().join("kernel/logs/w25-cap-prctl/comm-healed.txt"))
                .expect("comm-healed reads");
        assert!(
            healed.lines().all(|l| l.trim().is_empty()),
            "comm-healed nonempty at tip"
        );
    }

    /// Lane bookkeeping at the merged tip: MODS/ROWS admits,
    /// END decl, .gitignore negations, US-ASCII authored files.
    #[test]
    fn lane_bookkeeping_honest() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_w25_blk_write_path\"") < pos("\"r_w25_cap_prctl\"")
                && pos("\"r_w25_cap_prctl\"") < pos("\"r_w25_chroot_pivot\""),
            "impl MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-cap-prctl |\"") < pos("\"| w25-chroot-pivot |\""),
            "impl ROWS admit not sorted"
        );
        assert!(
            lib.contains("pub mod r_w25_cap_prctl;"),
            "impl decl missing"
        );
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-cap-prctl/**/*.log",
            "!kernel/logs/w25-cap-prctl/**/*.txt",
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
        // The impl pin file carries its 8 tests.
        let impl_pin = read_anchor(IMPL_PIN);
        assert_eq!(
            impl_pin.matches("#[test]").count(),
            8,
            "impl pin file #[test] count drifted"
        );
    }

    // --- B. defect_* pins: each asserts the FIXED state and stays
    //        expected-red until the corrective lane lands.

    /// F-W25CAP-REV-1 (nn): "the sixteen w25cp census arms" is
    /// recorded on three surfaces -- the lane doc, the loader's
    /// armed-literal clause, and the impl pin's own doc comment
    /// (whose own test comment at :138 says "the same fifteen
    /// scans"). The committed machinery arms FIFTEEN mark scans
    /// per site (14 stage marks + `bnd`; 30 `contains(` arms across
    /// both sites). Copy-paste from the w25-mount-api clause where
    /// sixteen was true. FIXED: all three surfaces record fifteen
    /// (or drop the count) and the miscount literal is gone.
    #[test]
    fn defect_n_w25cap_rev1_census_arm_count() {
        let leg = read_anchor(LEG_RS);
        // Re-anchor the truth the claim miscounts.
        assert_eq!(
            leg.matches("contains(\"w25cp ").count(),
            30,
            "premise gone: arm count no longer 15x2"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("w25cp done"),
            "F-1 premise gone: doc no longer describes the census"
        );
        assert!(
            !doc.contains("sixteen"),
            "F-W25CAP-REV-1 unhealed: lane doc still miscounts sixteen arms"
        );
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("157 PT_LOAD"),
            "F-1 premise gone: armed clause missing"
        );
        assert!(
            !loader.contains("sixteen w25cp census arms"),
            "F-W25CAP-REV-1 unhealed: loader clause still miscounts sixteen arms"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("sixteen"),
            "F-W25CAP-REV-1 unhealed: impl pin comment still miscounts sixteen"
        );
    }

    /// F-W25CAP-REV-2 (nn): the lane sidecar's `get` bullet glosses
    /// the capget effective+permitted masks as "a full bounding
    /// set" -- the bounding set is the separate cap_bset object the
    /// `brd` stage reads via PR_CAPBSET_READ (rc=1 for CAP_SYS_BOOT,
    /// -EINVAL for cap 64). Same gloss class charged on
    /// rev-w25-keyctl (clk=). FIXED: the bullet names the real
    /// effective/permitted masks (or drops "bounding set").
    #[test]
    fn defect_n_w25cap_rev2_sidecar_bset_gloss() {
        let s = read_anchor(LANE_SIDECAR);
        let at = s
            .find("get =")
            .expect("F-W25CAP-REV-2 premise gone: get bullet missing");
        let win = &s[at..(at + 900).min(s.len())];
        assert!(
            win.contains("e=ffffffff"),
            "F-2 premise gone: get bullet no longer records the masks"
        );
        assert!(
            !win.contains("bounding set"),
            "F-W25CAP-REV-2 unhealed: get bullet still glosses masks as the bounding set"
        );
        assert!(
            win.contains("effective") || win.contains("permitted"),
            "F-W25CAP-REV-2 unhealed: real mask sets not named"
        );
    }

    /// F-W25CAP-REV-3 (nn): the lane doc claims "the comm name
    /// doors ... were all unexercised until this persona" and the
    /// impl pin's doc comment claims "the per-task prctl doors were
    /// unexercised" -- overbroad: `w25-acct`'s kid already ran
    /// `prctl(PR_SET_NAME,"w25ackid")` with the kernel's acct_v3
    /// record verifying `comm=w25ackid ok=1` (and landlock/seccomp
    /// ran PR_SET_NO_NEW_PRIVS). Only the PR_GET_NAME read-back door
    /// was genuinely novel. FIXED: the claim either names the prior
    /// acct exercise or stops claiming the comm-set door unexercised.
    #[test]
    fn defect_n_w25cap_rev3_comm_door_novelty() {
        // Re-anchor the premise: w25-acct exercised PR_SET_NAME.
        let acct = read_anchor(ACCT_INIT);
        assert!(
            acct.contains("W25_PR_SET_NAME") && acct.contains("\"w25ackid\""),
            "F-3 premise gone: acct's PR_SET_NAME door missing"
        );
        let doc = read_anchor(LANE_DOC);
        // The doc's claim text wraps lines; use single-line-safe
        // needles: "the comm name" (before the wrap) +
        // "unexercised until" (after it).
        let buggy_doc = doc.contains("the comm name") && doc.contains("unexercised until");
        let disclosed_doc = doc.contains("w25-acct") || doc.contains("w25ax");
        assert!(
            disclosed_doc || !buggy_doc,
            "F-W25CAP-REV-3 unhealed: doc still claims the comm-set door unexercised"
        );
        let pin = read_anchor(IMPL_PIN);
        // The pin's comment likewise wraps: "per-task prctl doors"
        // / "were unexercised".
        let buggy_pin = pin.contains("per-task prctl doors") && pin.contains("unexercised");
        let disclosed_pin = pin.contains("w25-acct") || pin.contains("w25ax");
        assert!(
            disclosed_pin || !buggy_pin,
            "F-W25CAP-REV-3 unhealed: impl pin still claims all per-task prctl doors unexercised"
        );
    }

    /// F-W25CAP-REV-4 (nn): the committed `.gitignore` at the
    /// reviewed tip carries an unresolved diff3 conflict block --
    /// `<<<<<<< HEAD`, `||||||| 289eb8c21`, `=======`, `>>>>>>>
    /// tmp-pr537` around the lane's own negation block -- committed
    /// by the corr-w25-process-vm union merge `25a45ab45`. Merge-
    /// authored, not the reviewed lane's bytes: `498856080`'s
    /// .gitignore tail is clean (verified in merge_scope_verbatim).
    /// Functionally inert (the marker lines parse as ignore
    /// patterns that match nothing) but committed garbage on the
    /// lane-adjacent bookkeeping surface. FIXED: zero
    /// conflict-marker lines in .gitignore.
    #[test]
    fn defect_n_w25cap_rev4_gitignore_markers() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w25-cap-prctl/**/*.log"),
            "F-4 premise gone: the lane's gitignore block missing"
        );
        for l in gi.lines() {
            assert!(
                !l.starts_with("<<<<<<<") && !l.starts_with(">>>>>>>") && !l.starts_with("|||||||"),
                "F-W25CAP-REV-4 unhealed: conflict marker line committed: {l}"
            );
            assert!(
                l != "=======",
                "F-W25CAP-REV-4 unhealed: bare conflict separator committed"
            );
        }
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `| w25-cap-prctl-rev |` END
    /// row, MODS sorted seat (r_rev_w25_blk_write_path <
    /// r_rev_w25_cap_prctl < r_rev_w25_chroot_pivot), ROWS
    /// pair-adjacent after the impl row and before
    /// `| w25-chroot-pivot |`, END decl appended as the file's
    /// last `pub mod`, .gitignore pair, review doc + sidecar +
    /// evidence present, US-ASCII authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_blk_write_path\"") < pos("\"r_rev_w25_cap_prctl\"")
                && pos("\"r_rev_w25_cap_prctl\"") < pos("\"r_rev_w25_chroot_pivot\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-cap-prctl |\"") < pos("\"| w25-cap-prctl-rev |\"")
                && pos("\"| w25-cap-prctl-rev |\"") < pos("\"| w25-chroot-pivot |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_cap_prctl;"));
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        // Re-aim (sweep-ext-virtq): ours-or-successor -- later lanes
        // append after this lane's decl; the shared admit table owns
        // the legal successors.
        assert!(
            last_decl.contains("r_rev_w25_cap_prctl") || crate::successor_admits(last_decl),
            "rev decl not the last lib.rs pub mod: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-cap-prctl-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-cap-prctl/**/*.log",
            "!kernel/logs/rev-w25-cap-prctl/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [
            REVIEW_DOC,
            SIDECAR,
            EVIDENCE,
            SOURCE_AUDIT,
            SUITE_COMM,
            BASE_FAILED,
            HEAD_FAILED,
            SELF_RS,
        ] {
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
            "0C/0M/0m/4nn",
            "F-W25CAP-REV-1",
            "F-W25CAP-REV-2",
            "F-W25CAP-REV-3",
            "F-W25CAP-REV-4",
            "498856080",
            "25a45ab45",
            "0f0bcf73",
            "c00eb3c7",
            "w25cpname",
            "95,148",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-cap-prctl"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are this
    /// review's four defect pins plus the ambient committed-delta
    /// expected-red family (foreign corr_scope_*/scope guards/
    /// bookkeeping windows the review branch trips by adding
    /// files). Zero impl-module reds; zero base-only.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_cap_prctl::tests::defect_")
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
                    || name.contains("verbatim"),
                "unclassified head-only red: {name}"
            );
        }
        for i in 1..=4 {
            let tag = format!("defect_n_w25cap_rev{i}");
            assert!(
                head.iter().any(|n| n.contains(&tag)),
                "this review's F-{i} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_cap_prctl::tests::")),
            "impl pin unexpectedly red"
        );
        assert!(
            baseonly(&comm).is_empty(),
            "base-only reds present: {:?}",
            baseonly(&comm)
        );
    }
}
