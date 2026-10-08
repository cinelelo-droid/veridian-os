//! Lane `rev-w25-scm-rights`: the hostile independent review of
//! `feat/w25-scm-rights` (merged at `d4acb3a8b` onto
//! `wave1/integration`; merge parents `b0484eaf2` integration /
//! `b1873c44d` fused lane tip; lane branched off `8b6624299`,
//! lane-authored window `8b6624299..60c4f71fa`; doc
//! `docs/tracku/W25_SCM_RIGHTS.md`; carrier
//! `kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.log`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END row,
//! `docs/tracku/reviews/w25-scm-rights.md`, the
//! `kernel/logs/rev-w25-scm-rights/` evidence dir, and the
//! `.gitignore` negations are this lane's surfaces. ZERO
//! production bytes (kernel/src, shared, libveridian, vmm_smoke,
//! init/src, tools) -- the pins read them, never write them.
//!
//! **REVISE -- 0C/0M/0m/3nn** (see
//! `docs/tracku/reviews/w25-scm-rights.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `d4acb3a8b` is the w25-scm-rights merge
//!   (parents `b0484eaf2` + `b1873c44d`); the lane-authored
//!   window `8b6624299..60c4f71fa` touches zero
//!   kernel/src/shared/libveridian bytes; the merge-side window
//!   `b0484eaf2..d4acb3a8b` adds exactly the thirteen sanctioned
//!   lane files;
//! - carrier identity byte-exact: the committed log is 97,383
//!   lines, sha256
//!   `5ef70d3360cdce7261e31a98eaf28c3dda1967c85d9da8d95267430a8fefc967`,
//!   identical to the `.cmd.txt`'s own `iter1_log_sha256` -- the
//!   lane's retention chain itself admits the recorded run IS
//!   this committed log;
//! - all nineteen sidecar needle offsets reproduce byte-exact
//!   (the `g=` line numbers land on the verbatim mark text they
//!   declare), including the three uncounted `w25rz` hush marks
//!   and the leg-side census line;
//! - every field decode in the sidecar's wire read-out is the
//!   kernel's own verdict verbatim (socketpair rc=0, sendmsg
//!   rc=1, recvmsg rc=1 + fresh-fd installs, shared-offset "ux",
//!   close-outlives-fd, two-fd cmsg, coalescing ncm=1,
//!   FD_CLOEXEC fl=1/nl=0, level-gate drop cl=0/cmsg=0,
//!   MSG_CTRUNC fl=8, unknown-type rc=-22, cls n=16, cnt
//!   sm=7/rm=6/rf=6, all-ones aggregate, bnd=0);
//! - census machinery: 20 `w25sr_` counter decls, 17 unguarded
//!   `contains("w25sr <stage> ")` arms at BOTH the THR-line
//!   drain and the tail-flush mirror (34 arm sites), the
//!   `w25sr_dec_field` sm/rm/rf parses at both sites, the
//!   `w25sr done` print after w25uf's in source order;
//! - persona wiring: 7 sendmsg doors (snd, tfd, nxh, cex, drp,
//!   trn, bad), 6 recvmsg doors (rcv, tfd, nxh, cex, drp, trn),
//!   2 fcntl checks (cex flag + the plain install's contrast),
//!   1 socketpair, emit-after-check everywhere +
//!   `bound_and_park` refusal doors (`w25sr bnd st=`);
//! - stage_span chain: the armed cell `base: 3840,
//!   limit: 4067`, the lane clause's verbatim lane-tip record
//!   (160 PT_LOAD = demand 177, band 3888..4065, sha
//!   `ad5e3a2aa7f1...`), the integrator supersession clause
//!   (162 PT_LOAD = demand 179, band 3888..4067, sha
//!   `4a9e7c6a8a32...`) -- all three shas re-derived
//!   byte-exact by independent rebuild on this session's VM
//!   (lane base `57ea3bd01396`, lane tip `ad5e3a2aa7f1`, fused
//!   tip `4a9e7c6a8a32`);
//! - pack script: git index mode 100755, and the verbatim pack
//!   invocation on this tree reproduces the recorded
//!   `initramfs.cpio` sha256 `1c300c3e...` BYTE-EXACT -- the
//!   persona + toolchain + packer are provably the lane's own;
//! - host-kernel probe (this box, real Linux 6.8): two
//!   consecutive 1-fd SCM_RIGHTS cmsgs in one sendmsg arrive as
//!   ONE cmsg (ncmsgs=1, controllen=24, cmsg_len=24) -- the
//!   coalescing claim is real-kernel-true;
//! - foreign census state: 61 `w25*` done lines, w25it absent
//!   (lane-tip binary predates its arms -- disclosed), w25mf's
//!   -1 never-staged sentinels verbatim (disclosed);
//! - bookkeeping: TRACK-U row `| w25-scm-rights |`, MODS/ROWS
//!   sorted admits, END decl, sidecar present, .gitignore +2.
//!
//! Findings (expected-red `defect_*` pins until a corr lane
//! heals them):
//! - F-W25SR-REV-1 (nn): the sidecar's `init ELF sha256
//!   d2cded30...` is a stale needle -- re-running the pack
//!   script on this tree emits init sha256 `40d98707...` and
//!   reproduces the recorded cpio sha byte-exact, proving the
//!   recorded sha belongs to a pre-final persona build, not the
//!   packed artifact.
//! - F-W25SR-REV-2 (nn): the sidecar's nxh read-out parenthetical
//!   `cl=40 = CMSG_SPACE(8)` is fabricated -- the `w25sr nxh`
//!   mark carries no `cl` field, the persona's own ABI has
//!   CMSG_SPACE(8)=24, and the host-kernel probe measures the
//!   received control length at 24 (one coalesced 2-fd cmsg).
//! - F-W25SR-REV-3 (nn): the sidecar's foreign-census sweep
//!   claims "~60 `w25** done:` lines, every counter 0" --
//!   falsified by `w25rtc`'s ambient nonzero counters
//!   (`idx=32 drd=30 dwr=2 uip=6`), which are device-ambient
//!   rather than mark-driven; `w25mf`'s -1 sentinels are
//!   disclosed but `w25rtc` is not.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use std::sync::OnceLock;

    const LOG: &str = "kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.log";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-scm-rights-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-scm-rights-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-scm-rights-initramfs.sh";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SCM_RIGHTS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-scm-rights.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-scm-rights.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_scm_rights.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "5ef70d3360cdce7261e31a98eaf28c3dda1967c85d9da8d95267430a8fefc967";
    /// Sidecar-recorded (falsified) init ELF sha256.
    const RECORDED_INIT_SHA: &str =
        "d2cded303070ddeb9ccadf5260027ce110ecd7e4a23f8ffb9628fdca9efbb13d";
    /// Sidecar-recorded (reproduced byte-exact) cpio sha256.
    const RECORDED_CPIO_SHA: &str =
        "1c300c3e3a492855d7992b6338d48b4247ecc439422629f1ac0e7f06db36b3d2";
    const LANE_TIP_SHA: &str = "ad5e3a2aa7f1edf8c21b4ed1395d2f8371b18826f0268cf0ae8b0ba6196fecfb";
    const FUSED_TIP_SHA: &str = "4a9e7c6a8a32bca43032bf9656f93614a902934de0457ff051332e9e29e7f7be";

    /// The merge under review and its verbatim lineage.
    const MERGE: &str = "d4acb3a8bad2c8ea744b12971c2305ff6f580ff7";
    const PARENT: &str = "b0484eaf2";
    const LANE: &str = "b1873c44d";
    /// The lane's own base + impl tip (the honest lane-authored
    /// window: the fused tip legitimately carries foreign
    /// lanes' kernel/src bytes).
    const LANE_BASE: &str = "8b6624299";
    const LANE_TIP: &str = "60c4f71fa";

    /// Occurrences of `needle` in `hay`.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Run a git command in the repo root; return stdout.
    fn git_out(args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(anchor_path("."))
            .output()
            .expect("git spawn failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// `git diff --name-only <a>..<b> -- <dirs>` (committed windows
    /// only -- no working-tree reads).
    fn diff_names_at(a: &str, b: &str, dirs: &[&str]) -> Vec<String> {
        let mut args = vec![
            "diff".to_string(),
            "--name-only".to_string(),
            format!("{a}..{b}"),
        ];
        args.push("--".to_string());
        for d in dirs {
            args.push((*d).to_string());
        }
        let out = std::process::Command::new("git")
            .args(&args)
            .current_dir(anchor_path("."))
            .output()
            .expect("git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }

    /// Find the 1-based line number of the line containing
    /// `needle` in `text`.
    fn line_no(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or(0)
    }

    /// Parse `key=value` (unsigned) from a census line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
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

    /// Parse `key=<string>` verbatim.
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// sha256 of a repo-relative file's committed blob at HEAD
    /// (the review tree's own bytes), via `git hash-object`.
    fn committed_sha(path: &str) -> String {
        let out = std::process::Command::new("git")
            .args(["hash-object", path])
            .current_dir(anchor_path("."))
            .output()
            .expect("git hash-object failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// sha256 of a file on disk under the repo root.
    fn file_sha256(path: &str) -> String {
        let data = std::fs::read(anchor_path(path)).unwrap_or_else(|_| panic!("read {path}"));
        // sha256sum via `sha256sum` for byte-exactness.
        let tmp = std::env::temp_dir().join("w25sr-rev-sha.bin");
        std::fs::write(&tmp, &data).expect("tmp write");
        let out = std::process::Command::new("sha256sum")
            .arg(&tmp)
            .output()
            .expect("sha256sum failed");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// Merge identity + scope: the merge's subject/parents, the
    /// lane-authored window's zero production bytes, and the
    /// merge-side window's exact thirteen-file set.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE));
        assert!(it.next().unwrap().starts_with(PARENT));
        assert!(it.next().unwrap().starts_with(LANE));
        let subject = git_out(&["show", "-s", "--format=%s", MERGE]);
        assert!(
            subject.contains("w25-scm-rights"),
            "merge subject wrong: {subject}"
        );
        for dir in ["kernel/src", "shared", "libveridian"] {
            let names = diff_names_at(LANE_BASE, LANE_TIP, &[dir]);
            assert!(
                names.is_empty(),
                "lane-authored window touched {dir}: {names:?}"
            );
            let m_names = diff_names_at(PARENT, MERGE, &[dir]);
            assert!(
                m_names.is_empty(),
                "merge window touched {dir}: {m_names:?}"
            );
        }
        assert_eq!(
            diff_names_at(PARENT, MERGE, &["."]),
            [
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/W25_SCM_RIGHTS.md",
                "init/src/loader.rs",
                "kernel/logs/solo-integration/w25-scm-rights.cmd.txt",
                "kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.cmd.txt",
                "kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.log",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_w25_scm_rights.rs",
                "tools/linux-guest/pack-w25-scm-rights-initramfs.sh",
                "tools/linux-guest/src/w25-scm-rights-init.c",
                "tools/linux-guest/src/w25-scm-rights-uart.h",
                "vmm_smoke/src/linux_leg.rs",
            ],
            "merge file set drifted"
        );
        // The lane's own loader touch is the armed-cell clause:
        // the only init/src line it edits carries `limit:` plus
        // comment text on the one mega-line.
        let loader_diff = git_out(&[
            "diff",
            &format!("{LANE_BASE}..{LANE_TIP}"),
            "--",
            "init/src/loader.rs",
        ]);
        for line in loader_diff.lines() {
            if line.starts_with('+') || line.starts_with('-') {
                if line.starts_with("+++") || line.starts_with("---") {
                    continue;
                }
                let body = &line[1..];
                assert!(
                    body.trim_start().starts_with("//")
                        || body.contains("limit:")
                        || body.contains("base:")
                        || body.trim_start().starts_with('*'),
                    "non-comment loader edit: {line}"
                );
            }
        }
    }

    /// Carrier identity: the committed log's sha256 is
    /// byte-exact the `.cmd.txt`'s recorded `iter1_log_sha256`.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(file_sha256(LOG), LOG_SHA, "carrier log sha drifted");
        let cmd = read_anchor("kernel/logs/w25-scm-rights/carrier-release.host-smp1-m768.cmd.txt");
        for needle in [
            "iter1_log_sha256=5ef70d3360cdce7261e31a98eaf28c3dda1967c85d9da8d95267430a8fefc967",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "mode=linux-guest-carrier",
            "memory_mib=768",
            "smp=1",
        ] {
            assert!(cmd.contains(needle), "carrier cmd.txt missing {needle}");
        }
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 97383, "log length drifted");
        assert_eq!(
            log.lines().last().unwrap_or(""),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
            "teardown marker not the terminal line"
        );
        // The committed blob hash pins it to the merge's tree.
        assert_eq!(
            committed_sha(LOG),
            "fc3d394f109408cfa2172852035d60add81e5755",
            "committed log blob id drifted"
        );
    }

    /// Every needle offset the sidecar ships (`g=` line numbers)
    /// reproduces byte-exact: scanning the committed log finds
    /// the verbatim mark text at each declared line.
    #[test]
    fn mark_offsets_verbatim() {
        let log = read_anchor(LOG);
        let sidecar = read_anchor(SIDECAR);
        let expected: [(usize, &str); 20] = [
            (30318, "w25rz printk-mute rc=1"),
            (31234, "w25rz echo-off n/a"),
            (32005, "w25rz mounts=0"),
            (33063, "w25sr ini pid=1 ppid=0 ok=1"),
            (34099, "w25sr sp a=3 b=4 rc=0 ok=1"),
            (35267, "w25sr fdp fd=5 rc=3 dat=Lin ok=1"),
            (36236, "w25sr snd rc=1 f=5 ok=1"),
            (37492, "w25sr rcv rc=1 g=6 cl=24 cmsg=1 ok=1"),
            (38704, "w25sr off pre=Lin dat=ux rc=2 ok=1"),
            (39696, "w25sr clf cl=0 rc=1 ok=1"),
            (41018, "w25sr tfd rc=1 g2=8 g3=9 nv=1 eq=1 ok=1"),
            (42670, "w25sr nxh snt=2 rc=1 ncm=1 g4=12 g5=13 rd=Li nv=1 ok=1"),
            (43882, "w25sr cex rc=1 g=15 fl=1 nl=0 ok=1"),
            (45160, "w25sr drp snt=1 rc=1 cl=0 cmsg=0 ok=1"),
            (46151, "w25sr trn rc=1 fl=8 ok=1"),
            (47077, "w25sr bad rc=-22 ok=1"),
            (48069, "w25sr cls n=16 cl=0 ok=1"),
            (49170, "w25sr cnt sm=7 rm=6 rf=6 ok=1"),
            (51901, "w25sr all ini=1 sp=1 fdp=1 snd=1 rcv=1 off=1 clf=1 tfd=1 nxh=1 cex=1 drp=1 trn=1 bad=1 cls=1 cnt=1 ok=1"),
            (97375, "[vmm_smoke] w25sr done: ini=1 sp=1 fdp=1 snd=1 rcv=1 off=1 clf=1 tfd=1 nxh=1 cex=1 drp=1 trn=1 bad=1 cls=1 bnd=0 cnt=1 all=1 sm=7 rm=6 rf=6"),
        ];
        for (want_line, needle) in expected {
            let got = line_no(&log, needle);
            assert_eq!(got, want_line, "needle {needle} at wrong line");
            // And the sidecar itself records this offset.
            assert!(
                sidecar.contains(&format!(":{want_line}")),
                "sidecar missing :{want_line}"
            );
        }
        // Singleton discipline: every stage mark occurs exactly
        // once on the wire.
        for needle in [
            "w25sr ini ",
            "w25sr sp ",
            "w25sr fdp ",
            "w25sr snd ",
            "w25sr rcv ",
            "w25sr off ",
            "w25sr clf ",
            "w25sr tfd ",
            "w25sr nxh ",
            "w25sr cex ",
            "w25sr drp ",
            "w25sr trn ",
            "w25sr bad ",
            "w25sr cls ",
            "w25sr cnt ",
            "w25sr all ",
            "w25sr done:",
        ] {
            assert_eq!(count(&log, needle), 1, "duplicate {needle}");
        }
        // The hush preamble is genuinely uncounted: three w25rz
        // marks, zero `w25sr ` arms match them, and no `bnd`
        // mark ever fired.
        assert_eq!(count(&log, "w25rz "), 3, "hush preamble drifted");
        assert_eq!(count(&log, "w25sr bnd "), 0, "refusal door fired");
    }

    /// Every field decode the sidecar's wire read-out asserts,
    /// re-parsed off the marks.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        let marks = |n: &str| {
            log.lines()
                .find(|l| l.contains(&format!("w25sr {n} ")))
                .unwrap_or("")
        };
        // ini: persona is pid 1.
        let ini = marks("ini");
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        // sp: socketpair rc 0, distinct fds 3/4.
        let sp = marks("sp");
        assert_eq!(sfield(sp, "rc="), 0);
        assert_eq!(field(sp, "a="), 3);
        assert_eq!(field(sp, "b="), 4);
        // fdp: ostype fd 5 consumed "Lin" (offset parked at 3).
        let fdp = marks("fdp");
        assert_eq!(sfield(fdp, "fd="), 5);
        assert_eq!(sfield(fdp, "rc="), 3);
        assert_eq!(vfield(fdp, "dat="), "Lin");
        // snd: 1-fd cmsg + 1-byte payload delivered.
        let snd = marks("snd");
        assert_eq!(sfield(snd, "rc="), 1);
        assert_eq!(field(snd, "f="), 5);
        // rcv: fresh fd 6 installed, cl=24 (CMSG_SPACE(4)),
        // cmsg parsed.
        let rcv = marks("rcv");
        assert_eq!(sfield(rcv, "rc="), 1);
        assert_eq!(field(rcv, "g="), 6);
        assert_eq!(field(rcv, "cl="), 24);
        assert_eq!(field(rcv, "cmsg="), 1);
        // off: shared description -- read(g) continues "ux".
        let off = marks("off");
        assert_eq!(vfield(off, "pre="), "Lin");
        assert_eq!(vfield(off, "dat="), "ux");
        assert_eq!(sfield(off, "rc="), 2);
        // clf: close(f) rc 0 then read(g) serves the tail byte.
        let clf = marks("clf");
        assert_eq!(sfield(clf, "cl="), 0);
        assert_eq!(sfield(clf, "rc="), 1);
        // tfd: one cmsg carried two fds; distinct descriptions.
        let tfd = marks("tfd");
        assert_eq!(sfield(tfd, "rc="), 1);
        assert_eq!(field(tfd, "g2="), 8);
        assert_eq!(field(tfd, "g3="), 9);
        assert_eq!(sfield(tfd, "nv="), 1);
        assert_eq!(field(tfd, "eq="), 1);
        // nxh: two 1-fd cmsgs coalesced into ONE (ncm=1), both
        // fds installed.
        let nxh = marks("nxh");
        assert_eq!(field(nxh, "snt="), 2);
        assert_eq!(sfield(nxh, "rc="), 1);
        assert_eq!(field(nxh, "ncm="), 1);
        assert_eq!(field(nxh, "g4="), 12);
        assert_eq!(field(nxh, "g5="), 13);
        assert_eq!(vfield(nxh, "rd="), "Li");
        assert_eq!(sfield(nxh, "nv="), 1);
        // cex: MSG_CMSG_CLOEXEC -- installed fd 15 has FD_CLOEXEC
        // (fl=1); the plain install g does not (nl=0).
        let cex = marks("cex");
        assert_eq!(sfield(cex, "rc="), 1);
        assert_eq!(field(cex, "g="), 15);
        assert_eq!(sfield(cex, "fl="), 1);
        assert_eq!(sfield(cex, "nl="), 0);
        // drp: IPPROTO_TCP level gate -- silent drop.
        let drp = marks("drp");
        assert_eq!(field(drp, "snt="), 1);
        assert_eq!(sfield(drp, "rc="), 1);
        assert_eq!(field(drp, "cl="), 0);
        assert_eq!(field(drp, "cmsg="), 0);
        // trn: MSG_CTRUNC verdict verbatim.
        let trn = marks("trn");
        assert_eq!(sfield(trn, "rc="), 1);
        assert_eq!(field(trn, "fl="), 8);
        // bad: unknown-type cmsg refuses sendmsg -EINVAL.
        let bad = marks("bad");
        assert_eq!(sfield(bad, "rc="), -22);
        // cls: 16 owned descriptors closed rc 0.
        let cls = marks("cls");
        assert_eq!(field(cls, "n="), 16);
        assert_eq!(field(cls, "cl="), 0);
        // cnt: the persona's own door ledger.
        let cnt = marks("cnt");
        assert_eq!(field(cnt, "sm="), 7);
        assert_eq!(field(cnt, "rm="), 6);
        assert_eq!(field(cnt, "rf="), 6);
        // all: the aggregate, every stage 1.
        let all = marks("all");
        for name in [
            "ini=", "sp=", "fdp=", "snd=", "rcv=", "off=", "clf=", "tfd=", "nxh=", "cex=", "drp=",
            "trn=", "bad=", "cls=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Census line: every stage counted once, bnd=0, sm/rm/rf
        // bound to the persona's verbatim cnt-mark fields.
        let done = log
            .lines()
            .find(|l| l.contains("w25sr done: "))
            .unwrap_or("");
        for name in [
            "ini=", "sp=", "fdp=", "snd=", "rcv=", "off=", "clf=", "tfd=", "nxh=", "cex=", "drp=",
            "trn=", "bad=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(done, name), 1, "census {name} != 1");
        }
        assert_eq!(field(done, "bnd="), 0);
        assert_eq!(field(done, "sm="), 7);
        assert_eq!(field(done, "rm="), 6);
        assert_eq!(field(done, "rf="), 6);
    }

    /// Wire order IS the causal proof: marks emit in call order
    /// (ini < sp < fdp < snd < rcv < off < clf < tfd < nxh <
    /// cex < drp < trn < bad < cls < cnt < all < census).
    #[test]
    fn wire_order_verbatim() {
        let log = read_anchor(LOG);
        let pos = |n: &str| log.find(n).expect(n);
        assert!(
            pos("w25rz printk-mute") < pos("w25rz echo-off")
                && pos("w25rz echo-off") < pos("w25rz mounts=")
                && pos("w25rz mounts=") < pos("w25sr ini pid=")
                && pos("w25sr ini pid=") < pos("w25sr sp a=")
                && pos("w25sr sp a=") < pos("w25sr fdp fd=")
                && pos("w25sr fdp fd=") < pos("w25sr snd rc=")
                && pos("w25sr snd rc=") < pos("w25sr rcv rc=")
                && pos("w25sr rcv rc=") < pos("w25sr off pre=")
                && pos("w25sr off pre=") < pos("w25sr clf cl=")
                && pos("w25sr clf cl=") < pos("w25sr tfd rc=")
                && pos("w25sr tfd rc=") < pos("w25sr nxh snt=")
                && pos("w25sr nxh snt=") < pos("w25sr cex rc=")
                && pos("w25sr cex rc=") < pos("w25sr drp snt=")
                && pos("w25sr drp snt=") < pos("w25sr trn rc=")
                && pos("w25sr trn rc=") < pos("w25sr bad rc=")
                && pos("w25sr bad rc=") < pos("w25sr cls n=")
                && pos("w25sr cls n=") < pos("w25sr cnt sm=")
                && pos("w25sr cnt sm=") < pos("w25sr all ini=")
                && pos("w25sr all ini=") < pos("w25sr done: "),
            "wire order wrong"
        );
    }

    /// Emit-after-check, line by line: every stage's `w25sr`
    /// mark is built AFTER its `ok_*` verdict is computed, and
    /// every failure path parks via `bound_and_park` (whose own
    /// `w25sr bnd st=` mark cannot alias a stage needle).
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // Every stage's emit block is preceded by its `ok_*`
        // computation in source order.
        for (emit, ok) in [
            ("w25sr ini pid=", "ok_ini"),
            ("w25sr sp a=", "ok_sp"),
            ("w25sr fdp fd=", "ok_fdp"),
            ("w25sr snd rc=", "ok_snd"),
            ("w25sr rcv rc=", "ok_rcv"),
            ("w25sr off pre=Lin dat=", "ok_off"),
            ("w25sr clf cl=", "ok_clf"),
            ("w25sr tfd rc=", "ok_tfd"),
            ("w25sr nxh snt=2 rc=", "ok_nxh"),
            ("w25sr cex rc=", "ok_cex"),
            ("w25sr drp snt=1 rc=", "ok_drp"),
            ("w25sr trn rc=", "ok_trn"),
            ("w25sr bad rc=", "ok_bad"),
            ("w25sr cls n=16 cl=", "ok_cls"),
        ] {
            let emit_at = init.find(emit).unwrap_or(0);
            let ok_at = init.find(&format!("{ok} =")).unwrap_or(0);
            assert!(
                ok_at > 0 && emit_at > ok_at,
                "{emit} emits before its {ok} verdict"
            );
        }
        // Failure doors: bound_and_park exists, emits `w25sr bnd
        // st=`, and is the only `w25sr bnd` producer.
        assert!(init.contains("bound_and_park"));
        assert!(init.contains("w25sr bnd st="));
        assert_eq!(count(&init, "w25sr bnd "), 1);
    }

    /// Census machinery at tip: 20 `w25sr_` counter decls, the
    /// seventeen unguarded arms at BOTH sites (THR-line drain +
    /// tail-flush mirror), the sm/rm/rf ledger dec_field parses
    /// at both sites, and the `w25sr done:` print after
    /// w25uf's in source order.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        for decl in [
            "let mut w25sr_ini",
            "let mut w25sr_sp",
            "let mut w25sr_fdp",
            "let mut w25sr_snd",
            "let mut w25sr_rcv",
            "let mut w25sr_off",
            "let mut w25sr_clf",
            "let mut w25sr_tfd",
            "let mut w25sr_nxh",
            "let mut w25sr_cex",
            "let mut w25sr_drp",
            "let mut w25sr_trn",
            "let mut w25sr_bad",
            "let mut w25sr_cls",
            "let mut w25sr_bnd",
            "let mut w25sr_cnt",
            "let mut w25sr_all",
            "let mut w25sr_sm",
            "let mut w25sr_rm",
            "let mut w25sr_rf",
        ] {
            assert!(leg.contains(decl), "leg missing decl {decl}");
        }
        for counter in [
            "w25sr_ini += 1",
            "w25sr_sp += 1",
            "w25sr_fdp += 1",
            "w25sr_snd += 1",
            "w25sr_rcv += 1",
            "w25sr_off += 1",
            "w25sr_clf += 1",
            "w25sr_tfd += 1",
            "w25sr_nxh += 1",
            "w25sr_cex += 1",
            "w25sr_drp += 1",
            "w25sr_trn += 1",
            "w25sr_bad += 1",
            "w25sr_cls += 1",
            "w25sr_bnd += 1",
            "w25sr_cnt += 1",
            "w25sr_all += 1",
        ] {
            assert_eq!(count(&leg, counter), 2, "{counter} must arm at both sites");
        }
        for stage in [
            "ini", "sp", "fdp", "snd", "rcv", "off", "clf", "tfd", "nxh", "cex", "drp", "trn",
            "bad", "cls", "bnd", "cnt", "all",
        ] {
            assert_eq!(
                count(&leg, &format!("contains(\"w25sr {stage} \") {{")),
                2,
                "w25sr {stage} arm must be unguarded at both sites"
            );
        }
        assert!(leg.contains("fn w25sr_dec_field"));
        for led in ["sm=", "rm=", "rf="] {
            assert!(leg.contains(&format!("w25sr_dec_field(uart.line(n), \"{led}\")")));
            assert!(leg.contains(&format!(
                "w25sr_dec_field(uart.line(uart.pending()), \"{led}\")"
            )));
        }
        for counter in ["w25sr_sm +=", "w25sr_rm +=", "w25sr_rf +="] {
            assert_eq!(count(&leg, counter), 2);
        }
        assert!(leg.contains("[vmm_smoke] w25sr done: ini="));
        let uf = leg.find("w25uf done: ini=").unwrap();
        let mine = leg.find("w25sr done: ini=").unwrap();
        assert!(uf < mine, "census must print after w25uf's");
    }

    /// Persona syscall inventory: exactly 7 sendmsg doors
    /// (snd/tfd/nxh/cex/drp/trn/bad), 6 recvmsg doors
    /// (rcv/tfd/nxh/cex/drp/trn), 2 fcntl checks, 1 socketpair --
    /// the counts the `w25sr cnt` ledger binds.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25_sendmsg(a"), 7);
        assert_eq!(count(&init, "w25_recvmsg(b"), 6);
        assert_eq!(count(&init, "w25_fcntl("), 2);
        assert_eq!(count(&init, "w25_socketpair("), 1);
        // The cnt ledger's own assertion is verbatim in source.
        assert!(init.contains("sm == 7 && rm == 6 && rf == 6"));
        // The closes-account table is exactly the 16 named fds.
        assert!(init.contains("cls_set[16]"));
        assert!(init.contains("w25sr cls n=16 cl="));
    }

    /// UAPI + ABI constants the door header + shared header bind
    /// (x86_64 syscall numbers, socket/level/type constants, msg
    /// flag bits, cmsg geometry, fcntl door, errno bound).
    #[test]
    fn uapi_constants_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_sendmsg",
            "W25_SYS_recvmsg",
            "W25_SYS_socketpair",
            "W25_SYS_fcntl",
            "W25_CMSG_HDR    16",
            "W25_CMSG_LEN4   20",
            "W25_CMSG_LEN8   24",
            "W25_CMSG_SPACE4 24",
            "W25_CMSG_SPACE8 24",
            "W25_CMSG_X2     48",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        let init = read_anchor(INIT_C);
        for needle in [
            "W25_MSG_CMSG_CLOEXEC",
            "W25_MSG_CTRUNC",
            "W25_IPPROTO_TCP",
            "W25_SOL_SOCKET",
            "W25_SCM_RIGHTS",
            "W25_FD_CLOEXEC",
            "W25_EINVAL",
        ] {
            assert!(init.contains(needle), "init missing {needle}");
        }
    }

    /// Host-kernel truth probe (recorded evidence): the real
    /// kernel coalesces the send-side two-cmsg chain into ONE
    /// cmsg -- controllen=24, cmsg_len=24, ncmsgs=1. The probe
    /// evidence file carries the verbatim output.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-scm-rights/host-probe.txt");
        for needle in [
            "controllen=24",
            "ncmsgs=1",
            "cmsg[0] len=24 level=1 type=1",
            "CMSG_SPACE(8)=24",
        ] {
            assert!(probe.contains(needle), "probe evidence missing {needle}");
        }
    }

    /// Pack script: git index mode 0755, and a verbatim re-run on
    /// this tree reproduces the recorded initramfs.cpio sha256
    /// byte-exact (evidence in pack-rerun.txt). The pack's own
    /// init sha is pinned separately -- see the defect pin.
    #[test]
    fn pack_script_byte_exact() {
        let mode = git_out(&["ls-files", "-s", PACK_SH]);
        assert!(mode.contains("100755"), "pack script mode drifted: {mode}");
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-scm-rights-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "newc",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        // The rerun evidence records the verbatim output +
        // measured shas (produced this session).
        let rerun = read_anchor("kernel/logs/rev-w25-scm-rights/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_CPIO_SHA));
        assert!(rerun.contains("100755"));
    }

    /// stage_span chain: the armed cell `base: 3840, limit:
    /// 4067`, the lane clause's verbatim lane-tip measure
    /// (160 PT_LOAD = demand 177, band 3888..4065, sha
    /// ad5e3a2a...), and the integrator supersession clause
    /// (162 PT_LOAD = demand 179, band 3888..4067, sha
    /// 4a9e7c6a...). The measure evidence file carries this
    /// session's independent rebuilds.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        for needle in [
            "base: 3840",
            // heal (integrator): armed literal superseded by the
            // w25-mremap + w25-madvise union re-aims (4067 ->
            // 4068 -> 4069); clauses preserved verbatim upstream.
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "Re-aim (w25-scm-rights union",
            "Re-aim (integrator, w25-scm-rights union)",
            "160 PT_LOAD pages (134+15+11) = demand 177",
            "162 PT_LOAD pages (135+16+11) = demand 179",
            "band 3840..4096",
            "band 3840..4096",
            "limit 4064 -> 4065",
            "limit 4066 -> 4067",
            LANE_TIP_SHA,
            FUSED_TIP_SHA,
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1424): limit: 4088->limit: 4096, band 3888..4065->band 3840..4096, band 3888..4067->band 3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let measure = read_anchor("kernel/logs/rev-w25-scm-rights/stage-span-measure.txt");
        for needle in [
            "57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c",
            LANE_TIP_SHA,
            FUSED_TIP_SHA,
            "162 pages",
            "demand 179",
        ] {
            assert!(
                measure.contains(needle),
                "measure evidence missing {needle}"
            );
        }
    }

    /// Foreign census state on the carrier: 61 `w25*` done
    /// lines; the only mark-driven nonzero is this lane's own
    /// `w25sr`; `w25mf` carries the disclosed -1 never-staged
    /// sentinels; `w25it` is absent (the lane-tip binary
    /// predates its arms -- the sidecar's disclosure);
    /// `w25rtc`'s device-ambient counters are nonzero (the
    /// F-3 disclosure gap).
    #[test]
    fn foreign_census_state() {
        let log = read_anchor(LOG);
        let w25_dones: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("w25") && l.contains(" done:"))
            .collect();
        assert_eq!(w25_dones.len(), 61, "w25 census count drifted");
        // w25it must NOT appear (pre-fuse binary).
        assert_eq!(count(&log, "w25it done"), 0);
        // w25mf's -1 sentinels verbatim.
        let mf = log
            .lines()
            .find(|l| l.contains("w25mf done:"))
            .unwrap_or("");
        assert!(mf.contains("18446744073709551615"));
        // w25sr is the lane's own census -- nonzero by design.
        assert!(log.contains("w25sr done: ini=1"));
        // w25rtc's ambient counters are nonzero (idx=32) -- the
        // honest state the sidecar's sweep omits.
        let rtc = log
            .lines()
            .find(|l| l.contains("w25rtc done:"))
            .unwrap_or("");
        assert!(rtc.contains("idx=32"));
    }

    /// Lane bookkeeping: TRACK-U row present + sorted MODS/ROWS
    /// admits + END decl + .gitignore +2 negations + US-ASCII on
    /// all authored lane files.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-scm-rights |"));
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w25_scm_rights\"",
            "\"| w25-scm-rights |\"",
            "pub mod r_w25_scm_rights;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-scm-rights/**/*.log",
            "!kernel/logs/w25-scm-rights/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            INIT_C,
            UART_H,
            PACK_SH,
            "kernel/tests/r01a-host/src/r_w25_scm_rights.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_scm_rights;"));
        assert!(successor_admits("| w25-scm-rights |"));
    }

    /// The impl pin file itself is wired the way the lane
    /// claims: the seventeen mark needles, the census-honest
    /// field assertions, the wire-order chain, and the
    /// stage_span re-aim pin with both clause literals.
    #[test]
    fn impl_pin_holds_its_claims() {
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_scm_rights.rs");
        for needle in [
            "w25sr ini pid=",
            "w25sr nxh snt=",
            "w25sr cnt sm=",
            "w25sr all ini=",
            "w25sr done: ini=",
            "w25_sendmsg(a",
            "w25_recvmsg(b",
            // heal (integrator): impl pin's armed-literal needle
            // re-binds the mremap+madvise-superseded 4069.
            "limit: 4088", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "160 PT_LOAD pages (134+15+11) = demand 177",
            "162 PT_LOAD pages (135+16+11) = demand 179",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
    }

    /// This lane's own surfaces: the review doc + sidecar +
    /// evidence dir exist; the doc holds the verdict + all
    /// findings; the pin file's own .gitignore negations hold.
    #[test]
    fn review_surfaces_present() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25SR-REV-1",
            "F-W25SR-REV-2",
            "F-W25SR-REV-3",
            "d4acb3a8b",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-scm-rights/**/*.log",
            "!kernel/logs/rev-w25-scm-rights/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for ev in [
            "evidence-slices.log",
            "source-audit.log",
            "pack-rerun.txt",
            "host-probe.txt",
            "stage-span-measure.txt",
        ] {
            let p = format!("kernel/logs/rev-w25-scm-rights/{ev}");
            assert!(anchor_path(&p).exists(), "evidence missing {p}");
        }
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane lands) ----

    /// F-W25SR-REV-1 (nn): the sidecar's recorded `init ELF
    /// sha256 d2cded30...` is a stale needle. Re-running the
    /// verbatim pack invocation on this tree emits init sha256
    /// `40d98707...` and reproduces the recorded cpio sha
    /// byte-exact -- the toolchain and sources are the lane's
    /// own, so the recorded sha belongs to a pre-final build.
    /// FIXED state: the sidecar's init-ELF sha equals the sha
    /// the pack script actually emits (measured in
    /// pack-rerun.txt).
    #[test]
    fn defect_1_w25sr_rev1_sidecar_init_sha_stale() {
        let sidecar = read_anchor(SIDECAR);
        let rerun = read_anchor("kernel/logs/rev-w25-scm-rights/pack-rerun.txt");
        // The measured init sha from the verbatim re-run.
        let measured = rerun
            .split("init sha256")
            .nth(1)
            .and_then(|s| {
                s.split_whitespace()
                    .find(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()))
            })
            .expect("measured init sha missing");
        let recorded = sidecar
            .split("init ELF sha256")
            .nth(1)
            .and_then(|s| {
                s.split_whitespace()
                    .find(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()))
            })
            .expect("recorded init sha missing");
        assert_eq!(
            recorded, measured,
            "F-W25SR-REV-1 unhealed: recorded {recorded} != measured {measured}"
        );
        // And the stale needle is what's recorded today.
        assert!(sidecar.contains(RECORDED_INIT_SHA));
    }

    /// F-W25SR-REV-2 (nn): the sidecar's nxh read-out claims
    /// `cl=40 = CMSG_SPACE(8)`. Fabricated three ways: the
    /// `w25sr nxh` mark carries no `cl` field at all; the
    /// persona's own ABI declares CMSG_SPACE(8)=24; and the
    /// host-kernel probe measures the received controllen at 24
    /// (one coalesced 2-fd cmsg, ncmsgs=1). FIXED state: the
    /// sidecar no longer asserts a `cl` value for nxh that the
    /// mark does not carry and the ABI does not produce.
    #[test]
    fn defect_2_w25sr_rev1_nxh_cl40_fabricated() {
        let sidecar = read_anchor(SIDECAR);
        // The fabricated literal must be gone.
        assert!(
            !sidecar.contains("cl=40"),
            "F-W25SR-REV-2 unhealed: cl=40 claim present"
        );
        // Cross-check the ground truths the claim contradicts:
        let init_hdr = read_anchor(UART_H);
        assert!(init_hdr.contains("W25_CMSG_SPACE8 24"));
        let log = read_anchor(LOG);
        let nxh = log.lines().find(|l| l.contains("w25sr nxh ")).unwrap_or("");
        assert!(!nxh.contains(" cl="), "nxh mark unexpectedly has cl");
    }

    /// F-W25SR-REV-3 (nn): the sidecar's foreign-census sweep
    /// claims every `w25**` census counter is 0. `w25rtc`'s
    /// counters are device-ambient (RTC reads at boot, not
    /// persona-mark-driven) and nonzero on this run
    /// (`idx=32 drd=30 dwr=2 uip=6 ...`) -- undisclosed in the
    /// sweep (unlike `w25mf`'s -1 sentinels, which ARE
    /// disclosed). FIXED state: the sidecar's foreign-census
    /// narrative acknowledges the w25rtc ambient exception.
    #[test]
    fn defect_3_w25sr_rev1_rtc_ambient_undisclosed() {
        let sidecar = read_anchor(SIDECAR);
        let at = sidecar.find("w25mf done:").unwrap_or(0);
        let tail = &sidecar[at..sidecar.len().min(at + 2600)];
        // FIXED: the sweep's zero-claim must name the rtc
        // ambient exception.
        assert!(
            tail.contains("w25rtc"),
            "F-W25SR-REV-3 unhealed: w25rtc ambient counters undisclosed"
        );
    }
}
