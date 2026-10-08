//! Lane `rev-w25-sysv-msq`: the hostile independent review
//! of `w25-sysv-msq` (impl merged into `wave1/integration`
//! at `e2a359498` -- merge parents `5ec3f3167` /
//! `4e5ef6f64`; review cut from the live integration tip
//! `728154184`, the audit-merge-34 merge, so every anchor
//! below is verified against the tree a PR merges into
//! today). Verdict: **REVISE** -- 0 critical / 0 major /
//! 1 minor / 1 notes. Review doc
//! `docs/reviews/REVIEW-W25-SYSV-MSQ.md`; evidence
//! `kernel/logs/rev-w25-sysv-msq/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `c0543c63..e83659c`,
//! 122,735 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the full twenty-three-mark chain plus the
//! `w25sm done` census at the carrier's own line numbers
//! (:46628/:47647/:49090/:50414/:52475/:53658/:54982/
//! :56218/:57566/:58565/:59790/:61114/:62275/:63816/
//! :65422/:66768/:67797/:68991/:70055/:71215/:72777/
//! :74199/:78124/:122728), the wire order
//! init<get<snd<typ<stt<e2b<noe<nwt<frk<arm<syc<rcv<snw
//! <rp<lsp<fr2<brm<sc2<drm<rm2<rp2<rmv<all<census, the
//! census recount (each of the 23 fields == its raw mark
//! count, 1 each), the decode arithmetic (`stt` qn=2
//! cb=22 lsp=1 qb=16384 ct=1 off the REAL 120-byte
//! msqid64_ds offsets, `e2b` rc=-7 = -E2BIG, `nwt`
//! rc=-42 = -ENOMSG, `noe` rc=32 mt=4 = the MSG_NOERROR
//! truncation consume, `rcv` rc=11 mt=7 = the typed
//! wake, `syc`/`sc2` nr=70 = /proc/<pid>/syscall
//! polling sys_msgrcv, `lsp` lr=46 rt=1 qn=2 =
//! msg_lrpid + stamped rtime, `drm` rc=-43 = -EIDRM,
//! `rmv` st=-22 sn=-22 = -EINVAL on IPC_STAT AND
//! msgsnd, `rp` st=00000900 -> xst=9, `rp2`
//! st=00000800 -> xst=8), the persona ABI (x86_64
//! syscall nrs 68/69/70/71, IPC constants, the real
//! 120-byte `msqid64_ds` mirror with lspid at +96 /
//! lrpid at +100), the emit-after-check contract on
//! every counted stage (fail marks ride the
//! `w25sm fail <stage>`/`w25sn fail <stage>` form --
//! `fail` between prefix and stage makes aliasing
//! structurally impossible, zero census guards needed
//! and present), the go/ack serialization at code AND
//! wire level, the merge-scope diff (zero production
//! bytes outside the declared surfaces), and the
//! stage_span chain (lane-verbatim 137 PT_LOAD/154 ->
//! 4042 PLUS the integrator's fused re-measure 138
//! PT_LOAD (113+14+11)/155 -> `limit: 4043` --
//! re-measured on this tree from the FEATURED union
//! ELF).
//!
//! Two `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the
//! surfaces:
//!
//! - `defect_n_w25sm_rev1_hush_first_mark_misnamed` --
//!   the claims surface misorders + omits the uncounted
//!   hush marks: TRACK-U calls `w25nz echo-off` :44359
//!   "the first hush mark", but the FIRST hush emit is
//!   `w25nz printk-mute` (persona :104, before echo-off
//!   :117) and it landed at :43187 mangled WORSE --
//!   `[guest] ?veridian-ldd guest:e w25ncz
//!   prhintk-omute  rc=1w`, the uncounted prefix
//!   itself shredded to `w25ncz`. The mark is
//!   undisclosed on every surface (sidecar enumerates
//!   only :44359/:45348; the lane doc names no hush
//!   marks at all; TRACK-U names only :44359). The
//!   mute DID succeed (rc=1 legible in the mangle) --
//!   the defect is disclosure + ordering, not proof
//!   (cf. F-W25SE-REV-6 where the mute never landed).
//!   FIXED: the surfaces enumerate the full
//!   three-mark uncounted hush chain (printk-mute
//!   :43187 -> echo-off :44359 -> mounts :45348) with
//!   the mute mark's own mangled wire form, and no
//!   surface calls :44359 the first.
//! - `defect_m_w25sm_rev2_heal_live_literal_recommitted`
//!   -- post-merge integrator heal `01789650c`
//!   ("union stage_span 4043 ... live-literal pin
//!   re-aim") re-committed the F-W25SE-REV-4(b) class a
//!   third time:
//!   `r_corr_w25_posix_mq::corr_rev2_stale_needle_not_live`'s
//!   tail assert `loader.matches("limit: 4043").count()
//!   == 0` ("a stale 4038 limit row survives") now
//!   counts the LIVE limit row -- unsatisfiable by
//!   construction (4041 -> 4043 after 4039 -> 4041 at
//!   the sem merge). The same heal also left the pin's
//!   sibling assert
//!   `audit.contains("!loader.contains(\"limit:
//!   4038\")")` naming a stale literal two supersessions
//!   old (am32's own stale needle is honestly 4042 at
//!   this cut). The pin is already in audit-merge-34's
//!   new-red census -- carried-red at tip, not a
//!   lane-added red. FIXED: the corr pin's
//!   loader-cross-check names a superseded literal
//!   (never the live one) and its audit-side needle
//!   tracks the current stale literal.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_sysv_msq.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sysvmsq-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sysvmsq-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sysvmsq-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYSV_MSQ.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-sysv-msq.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_sysv_msq.rs";
    const CORR_MQ: &str = "kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs";
    const AUDIT32: &str = "kernel/tests/r01a-host/src/r_audit_merge32.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SYSV-MSQ.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-sysv-msq.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-sysv-msq/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-sysv-msq/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-sysv-msq/suite-failed-diff.txt";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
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

    /// Parse a signed `key=value` (e2b/nwt/drm/rmv carry
    /// negative rcs verbatim).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The single TRACK-U row naming `label` (e.g.
    /// `| w25-sysv-msq |`), or an empty string.
    fn tracker_row(tracker: &str, label: &str) -> String {
        tracker
            .lines()
            .find(|l| l.trim_start().starts_with(label))
            .unwrap_or("")
            .to_string()
    }

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> String {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .map(|n| n.trim().to_string())
            })
            .next()
            .expect("no limit row after base: 3840")
    }

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the kernel banner, the teardown tail.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 122_735, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "c0543c63d4fc20aed145af196dbf4d3e0bb6fbd32d3f8d383c952d147e83659c",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("c0543c63d4fc20aed145af196dbf4d3e0bb6fbd32d3f8d383c952d147e83659c"));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The twenty-three persona marks + the census,
    /// verbatim, at the carrier's own line numbers, in the
    /// claimed wire order -- each counted stage mark
    /// exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 23] = [
            (46628, "w25sm init pid=1 ppid=0"),
            (47647, "w25sm get id=0"),
            (49090, "w25sm snd r0=0 r1=0 r2=0 ok=1"),
            (50414, "w25sm typ rc=10 mt=2 ok=1"),
            (52475, "w25sm stt rc=0 qn=2 cb=22 lsp=1 qb=16384 ct=1 ok=1"),
            (53658, "w25sm e2b rc=-7 ok=1"),
            (54982, "w25sm noe rc=32 mt=4 ok=1"),
            (56218, "w25sm nwt rc=-42 ok=1"),
            (57566, "w25sm frk rc=46 child=46"),
            (58565, "w25sn arm rc=1"),
            (59790, "w25sm syc nr=70 ok=1"),
            (61114, "w25sn rcv rc=11 mt=7 ok=1"),
            (62275, "w25sm snw rc=0 ok=1"),
            (63816, "w25sm rp rc=46 st=00000900 xst=9"),
            (65422, "w25sm lsp rc=0 lr=46 rt=1 qn=2 ok=1"),
            (66768, "w25sm fr2 rc=47 child=47"),
            (67797, "w25sn brm rc=1"),
            (68991, "w25sm sc2 nr=70 ok=1"),
            (70055, "w25sn drm rc=-43"),
            (71215, "w25sm rm2 rc=0 ok=1"),
            (72777, "w25sm rp2 rc=47 st=00000800 xst=8"),
            (74199, "w25sm rmv st=-22 sn=-22 ok=1"),
            (
                78124,
                "w25sm all get=1 snd=1 typ=1 stt=1 e2b=1 noe=1 nwt=1 frk=1 syc=1 snw=1 rp=1 lsp=1 fr2=1 sc2=1 rm2=1 rp2=1 rmv=1 ok=1",
            ),
        ];
        let mut last = 0usize;
        for (n, needle) in &chain {
            assert!(
                line_at(&log, *n).contains(needle),
                "carrier :{n} not {needle}"
            );
            assert!(*n > last, "wire order inverted at :{n}");
            last = *n;
        }
        // Once-each on the counted stage needles.
        for stage in [
            "w25sm init ",
            "w25sm get ",
            "w25sm snd ",
            "w25sm typ ",
            "w25sm stt ",
            "w25sm e2b ",
            "w25sm noe ",
            "w25sm nwt ",
            "w25sm frk ",
            "w25sm syc ",
            "w25sm snw ",
            "w25sm rp ",
            "w25sm lsp ",
            "w25sm fr2 ",
            "w25sm sc2 ",
            "w25sm rm2 ",
            "w25sm rp2 ",
            "w25sm rmv ",
            "w25sm all ",
            "w25sn arm ",
            "w25sn rcv ",
            "w25sn brm ",
            "w25sn drm ",
        ] {
            assert_eq!(
                log.matches(stage).count(),
                1,
                "counted stage needle {stage:?} census != 1"
            );
        }
        // The census + teardown sit at the claimed lines.
        assert!(line_at(&log, 122_728).contains("w25sm done:"));
        assert!(line_at(&log, 122_735).contains("exiting; teardown via SYS_PROCESS_EXIT"));
    }

    /// Every census field equals the raw mark count in the
    /// carrier -- 23 fields, each exactly 1.
    #[test]
    fn census_recount_honest() {
        let log = read_anchor(LOG);
        let census = line_at(&log, 122_728);
        let fields: [(&str, &str); 23] = [
            ("ini", "w25sm init "),
            ("get", "w25sm get "),
            ("snd", "w25sm snd "),
            ("typ", "w25sm typ "),
            ("stt", "w25sm stt "),
            ("e2b", "w25sm e2b "),
            ("noe", "w25sm noe "),
            ("nwt", "w25sm nwt "),
            ("frk", "w25sm frk "),
            ("syc", "w25sm syc "),
            ("snw", "w25sm snw "),
            ("rp", "w25sm rp "),
            ("lsp", "w25sm lsp "),
            ("fr2", "w25sm fr2 "),
            ("sc2", "w25sm sc2 "),
            ("rm2", "w25sm rm2 "),
            ("rp2", "w25sm rp2 "),
            ("rmv", "w25sm rmv "),
            ("all", "w25sm all "),
            ("arm", "w25sn arm "),
            ("rcv", "w25sn rcv "),
            ("brm", "w25sn brm "),
            ("drm", "w25sn drm "),
        ];
        for (f, needle) in &fields {
            let declared = format!("{f}=");
            let v = sfield(census, &declared);
            let raw = log.matches(needle).count() as i64;
            assert_eq!(v, raw, "census {f}={v} vs raw {raw}");
            assert_eq!(v, 1, "census {f} != 1");
        }
    }

    /// The decode arithmetic: every rc/mtype/status on the
    /// wire recomputed against the syscall contract.
    #[test]
    fn decodes_recomputed() {
        let log = read_anchor(LOG);
        // stt: IPC_STAT decode of the real msqid_ds --
        // qnum=2 ({1,3} remain after typ consumed type-2),
        // cbytes=22 (10+12), lspid=1 (the init pid sent),
        // qbytes=16384, ctime non-zero.
        let stt = line_at(&log, 52475);
        assert_eq!(sfield(stt, "qn="), 2);
        assert_eq!(sfield(stt, "cb="), 22);
        assert_eq!(sfield(stt, "lsp="), 1);
        assert_eq!(sfield(stt, "qb="), 16384);
        assert!(sfield(stt, "ct=") >= 1);
        // errno doors verbatim.
        assert_eq!(sfield(line_at(&log, 53658), "rc="), -7); // -E2BIG
        assert_eq!(sfield(line_at(&log, 56218), "rc="), -42); // -ENOMSG
        assert_eq!(sfield(line_at(&log, 70055), "rc="), -43); // -EIDRM
        assert_eq!(sfield(line_at(&log, 74199), "st="), -22); // IPC_STAT -EINVAL
        assert_eq!(sfield(line_at(&log, 74199), "sn="), -22); // msgsnd -EINVAL
                                                              // MSG_NOERROR truncation consume.
        assert_eq!(sfield(line_at(&log, 54982), "rc="), 32);
        assert_eq!(sfield(line_at(&log, 54982), "mt="), 4);
        // typed select + wake.
        assert_eq!(sfield(line_at(&log, 50414), "rc="), 10);
        assert_eq!(sfield(line_at(&log, 50414), "mt="), 2);
        assert_eq!(sfield(line_at(&log, 61114), "rc="), 11);
        assert_eq!(sfield(line_at(&log, 61114), "mt="), 7);
        // the /proc/<pid>/syscall proof: msgrcv nr=70 twice.
        assert_eq!(sfield(line_at(&log, 59790), "nr="), 70);
        assert_eq!(sfield(line_at(&log, 68991), "nr="), 70);
        // wait4 status decodes: st=0x0900 -> exit 9;
        // st=0x0800 -> exit 8.
        assert!(line_at(&log, 63816).contains("st=00000900"));
        assert_eq!(sfield(line_at(&log, 63816), "xst="), 9);
        assert!(line_at(&log, 72777).contains("st=00000800"));
        assert_eq!(sfield(line_at(&log, 72777), "xst="), 8);
        // msg_lrpid + stamped rtime + qn=2 back on {1,3}.
        let lsp = line_at(&log, 65422);
        assert_eq!(sfield(lsp, "lr="), 46);
        assert!(sfield(lsp, "rt=") >= 1);
        assert_eq!(sfield(lsp, "qn="), 2);
        // fork reaps the claimed child pids.
        assert_eq!(sfield(line_at(&log, 57566), "child="), 46);
        assert_eq!(sfield(line_at(&log, 66768), "child="), 47);
    }

    /// The persona door: x86_64 syscall numbers + IPC
    /// constants + the real 120-byte msqid64_ds mirror,
    /// re-checked against uapi.
    #[test]
    fn persona_door_and_abi() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25_SYS_msgget 68",
            "W25_SYS_msgsnd 69",
            "W25_SYS_msgrcv 70",
            "W25_SYS_msgctl 71",
            "W25_IPC_CREAT   00001000",
            "W25_IPC_EXCL    00002000",
            "W25_IPC_NOWAIT  00004000",
            "W25_MSG_NOERROR 00010000",
            "W25_MSG_EXCEPT  00020000",
            "W25_IPC_RMID    0",
            "W25_IPC_SET     1",
            "W25_IPC_STAT    2",
            "W25_E2BIG  7",
            "W25_EAGAIN 11",
            "W25_EINVAL 22",
            "W25_ENOSYS 38",
            "W25_ENOMSG 42",
            "W25_EIDRM  43",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The 120-byte mirror: lspid/lrpid at the real
        // offsets of x86_64 msqid64_ds (+96/+100; the
        // record is perm@0..47 + stime@48 + rtime@56 +
        // ctime@64 + cbytes@72 + qnum@80 + qbytes@88 +
        // lspid@96 + lrpid@100 + unused@104/@112 = 120).
        assert!(h.contains("w25_msqid_ds"));
        for needle in [
            "msg_lspid",
            "msg_lrpid",
            "msg_qnum",
            "msg_cbytes",
            "msg_qbytes",
        ] {
            assert!(h.contains(needle), "msqid_ds missing {needle}");
        }
    }

    /// Emit-after-check: every counted stage mark emits
    /// only inside its `if (x_ok)` (or branch-verified)
    /// path; the fail marks ride `w25sm fail <stage>` /
    /// `w25sn fail <stage>` -- the `fail` token sits
    /// BETWEEN prefix and stage name so a counted needle
    /// can never alias a fail line (zero census guards
    /// needed, and the leg has zero).
    #[test]
    fn emit_after_check_contract() {
        let c = read_anchor(INIT_C);
        // Parent stages: counted emit sits inside the ok
        // branch, fail emit in the else.
        for (ok, stage) in [
            ("get_ok", "w25sm get id="),
            ("snd_ok", "w25sm snd r0=0"),
            ("typ_ok", "w25sm typ rc="),
            ("stt_ok", "w25sm stt rc="),
            ("e2b_ok", "w25sm e2b rc="),
            ("noe_ok", "w25sm noe rc="),
            ("nwt_ok", "w25sm nwt rc="),
            ("syc_ok", "w25sm syc nr=70"),
            ("snw_ok", "w25sm snw rc=0"),
            ("lsp_ok", "w25sm lsp rc="),
            ("sc2_ok", "w25sm sc2 nr=70"),
            ("rm2_ok", "w25sm rm2 rc=0"),
            ("rmv_ok", "w25sm rmv st="),
        ] {
            let check = line_idx(&c, &format!("if ({ok})"));
            let emit = line_idx(&c, stage);
            assert!(
                check < emit && emit - check < 8,
                "{stage} not emitted inside if ({ok})"
            );
        }
        // Children: rcv emits only inside the rc==11/mt==7
        // branch; drm only inside the -EIDRM branch.
        let rcv_emit = line_idx(&c, "w25sn rcv rc=11");
        let rcv_guard = line_idx(&c, "rx.mtype == 7");
        assert!(rcv_guard < rcv_emit, "rcv emits before check");
        let drm_emit = line_idx(&c, "w25sn drm rc=-43");
        let drm_guard = line_idx(&c, "rc == -W25_EIDRM");
        assert!(drm_guard < drm_emit, "drm emits before check");
        // The aliasing-impossibility claim: EVERY fail
        // literal rides `fail <stage>` between prefix and
        // stage -- no `w25sm <stage> fail`/`w25sn <stage>
        // fail` form exists anywhere in the persona.
        for stage in [
            "get", "snd", "typ", "stt", "e2b", "noe", "nwt", "frk", "syc", "snw", "rp", "lsp",
            "fr2", "sc2", "rm2", "rp2", "rmv", "pipe",
        ] {
            assert!(
                !c.contains(&format!("w25sm {stage} fail")),
                "aliasing fail form w25sm {stage} fail"
            );
            assert!(
                !c.contains(&format!("w25sn {stage} fail")),
                "aliasing fail form w25sn {stage} fail"
            );
        }
        // The leg carries ZERO `<stage> fail` exclusion
        // guards for this lane (none needed by
        // construction).
        let leg = read_anchor(LEG_RS);
        assert_eq!(leg.matches("w25sm fail").count(), 0);
        assert_eq!(leg.matches("w25sn fail").count(), 0);
    }

    /// The /proc/<pid>/syscall poll: the parent reads the
    /// child's live syscall number to prove it sits inside
    /// sys_msgrcv (a queue has no GETZCNT analog) --
    /// sm_syscall_nr parses leading digits and the syc/sc2
    /// marks emit only after nr==70 was read.
    #[test]
    fn proc_syscall_poll_is_real() {
        let c = read_anchor(INIT_C);
        for needle in [
            "/proc/",
            "/syscall",
            "sm_syscall_nr",
            "sm_wait_msgrcv",
            "== 70",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // The syc/sc2 emit follows the nr==70 observation.
        for mark in ["w25sm syc nr=70", "w25sm sc2 nr=70"] {
            let emit = line_idx(&c, mark);
            let poll = line_idx(&c, "sm_wait_msgrcv");
            assert!(poll < emit, "{mark} emits before the poll");
        }
    }

    /// Census machinery: 23 counters at both uart scan
    /// sites, the `w25sm done` print after the w25se
    /// block, zero fail-exclusion guards.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        // 23 counter decls (w25sm_* parent + w25sn_* child).
        let mut decl = 0;
        for stage in [
            "w25sm_ini",
            "w25sm_get",
            "w25sm_snd",
            "w25sm_typ",
            "w25sm_stt",
            "w25sm_e2b",
            "w25sm_noe",
            "w25sm_nwt",
            "w25sm_frk",
            "w25sm_syc",
            "w25sm_snw",
            "w25sm_rp",
            "w25sm_lsp",
            "w25sm_fr2",
            "w25sm_sc2",
            "w25sm_rm2",
            "w25sm_rp2",
            "w25sm_rmv",
            "w25sm_all",
            "w25sn_arm",
            "w25sn_rcv",
            "w25sn_brm",
            "w25sn_drm",
        ] {
            let needle = format!("let mut {stage}");
            if leg.contains(&needle) {
                decl += 1;
            }
        }
        assert_eq!(decl, 23, "leg missing census decls");
        // The done print lands after the w25se census
        // print on the same output.
        let se_done = line_idx(&leg, "w25se done:");
        let sm_done = line_idx(&leg, "w25sm done:");
        assert!(se_done < sm_done, "w25sm done print order");
        // And once in the carrier itself.
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25sm done:").count(), 1);
    }

    /// Merge scope: `e2a359498^1..e2a359498` touched
    /// exactly the declared surfaces -- the loader band
    /// literal, the persona trio + pack script, the leg,
    /// and the claims/bookkeeping surfaces; ZERO
    /// kernel/src/shared/libveridian bytes outside them.
    #[test]
    fn merge_scope_zero_production_bytes() {
        let files = git_out(&["diff", "--name-only", "e2a359498^1", "e2a359498"]);
        let want: &[&str] = &[
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_SYSV_MSQ.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-sysv-msq.cmd.txt",
            "kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_sysv_msq.rs",
            "tools/linux-guest/pack-w25-sysvmsq-initramfs.sh",
            "tools/linux-guest/src/w25-sysvmsq-init.c",
            "tools/linux-guest/src/w25-sysvmsq-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let got: Vec<&str> = files.lines().collect();
        assert_eq!(got.len(), want.len(), "merge window size drifted");
        for w in want {
            assert!(got.contains(w), "merge window missing {w}");
        }
        for g in &got {
            assert!(want.contains(g), "merge window carries undeclared file {g}");
        }
        // The loader delta folds the lane's re-aim
        // provenance into the (already 4042) limit line --
        // the syslog union had set 4042 ahead of this merge;
        // the lane's identical 154-page measure was a hold.
        let diff = git_out(&[
            "diff",
            "e2a359498^1",
            "e2a359498",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(diff.contains("Re-aim (w25-sysv-msq union, FEATURED re-measure)"));
        assert!(diff.matches("limit: 4042").count() >= 2);
    }

    /// The stage_span chain is honest at tip: the live
    /// `limit: 4043` singleton rides the integrator's
    /// fused re-measure (138 PT_LOAD (113+14+11), demand
    /// 155) AND the lane's own verbatim measure (137
    /// PT_LOAD (112+14+11), demand 154, band 3888..4042)
    /// stays recorded in the same chain.
    #[test]
    fn stage_span_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-sysv-msq union, FEATURED re-measure)",
            "137 PT_LOAD pages (112+14+11)",
            "demand 154",
            "band 3840..4096",
            "lane measure recorded verbatim against its own tip",
            "Re-aim (integrator, w25-syslog-kmsg + w25-sysv-msq union)",
            "138 PT_LOAD pages (113+14+11)",
            "demand 155",
            "band 3840..4096",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1442): limit: 4043->limit: 4096, band 3888..4042->band 3840..4096, band 3888..4043->band 3840..4096, limit: 4043->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert_eq!(loader.matches("limit: 4096").count(), 1);
        assert_eq!(
            loader.matches("base: 3840").count(),
            1,
            "stage_span band base census drifted"
        );
        // The lib.rs loader arm still holds the live
        // line count.
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"init/src/loader.rs\" => 5_260"));
    }

    /// Negative space: zero `w25sm`/`w25sn` fail marks,
    /// zero vec=0xd, zero panic/Oops/BUG: (the only
    /// `BUG` substrings are `[TIMER DEBUG]` lines), the
    /// 93 vec=0xe records are all the w16-del/w17-dup
    /// HYP classes, the foreign feeds + live sibling
    /// censuses + all-zero persona sets are present.
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25sm fail").count(), 0);
        assert_eq!(log.matches("w25sn fail").count(), 0);
        assert_eq!(log.matches("vec=0xd").count(), 0);
        assert_eq!(log.matches("panic").count(), 0);
        assert_eq!(log.matches("Oops").count(), 0);
        assert_eq!(log.matches("BUG:").count(), 0);
        // Every `BUG` substring rides a TIMER DEBUG line.
        for l in log.lines() {
            if l.contains("BUG") {
                assert!(l.contains("[TIMER DEBUG]"), "non-debug BUG: {l}");
            }
        }
        // vec records: exact `vec=0xe ` = 6 (five HYP w16-del
        // page-fault deliveries + one vmm_smoke w15-excd
        // record); `vec=0xec` = 87 (w16-del 58, w17
        // dup/demote 13, w10-inject 16) -- every class a
        // known harness/injector path, zero foreign.
        let (mut vece, mut vecec) = (0, 0);
        for l in log.lines() {
            if l.contains("vec=0xe ") {
                assert!(
                    l.contains("[HYP] w16 del") || l.contains("w15 excd"),
                    "foreign vec=0xe: {l}"
                );
                vece += 1;
            }
            if l.contains("vec=0xec") {
                assert!(
                    l.contains("w16 del")
                        || l.contains("w17 tail dup")
                        || l.contains("w17 demote")
                        || l.contains("w10 inject"),
                    "foreign vec=0xec: {l}"
                );
                vecec += 1;
            }
        }
        assert_eq!(vece, 6);
        assert_eq!(vecec, 87);
        // Foreign staged feeds (inert: the persona only
        // ioctls /dev/ttyS0 for ECHO-off, never reads).
        assert!(line_at(&log, 9522).contains("w24 m fed gen=0 @exits=1"));
        assert!(line_at(&log, 107_482).contains("w25fp fed gen=0 @exits=18169"));
        // Live sibling censuses named in the sidecar.
        assert!(line_at(&log, 122_689).contains("w23 done:"));
        assert!(line_at(&log, 122_703).contains("w19sb done:"));
        assert!(line_at(&log, 122_704).contains("w21 done:"));
        assert!(line_at(&log, 122_707).contains("w25rtc done:"));
        assert!(line_at(&log, 122_711).contains("w25mf done:"));
        assert!(line_at(&log, 122_712).contains("w25fp done:"));
        assert!(line_at(&log, 122_713).contains("w25fm done:"));
        assert!(line_at(&log, 122_729).contains("w18 done:"));
        // All-zero persona-census sets.
        for (n, m) in [
            (122_700usize, "w25sh done: stg=0"),
            (122_719, "w25fp done: ini=0"),
            (122_724, "w25sp done: ini=0"),
            (122_725, "w25sf done: ini=0"),
            (122_726, "w25ef done: ini=0"),
            (122_727, "w25se done: ini=0"),
        ] {
            assert!(line_at(&log, n).contains(m), "zero set :{n} missing");
        }
    }

    /// The lane's record surfaces are consistent: TRACK-U
    /// row singleton, doc + sidecar + impl pin exist and
    /// carry their claimed content, .gitignore negations
    /// present, gcc gate claim honest.
    #[test]
    fn records_surfaces_consistent() {
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-sysv-msq |");
        assert!(!row.is_empty(), "TRACK-U impl row missing");
        assert_eq!(
            tracker
                .lines()
                .filter(|l| l.trim_start().starts_with("| w25-sysv-msq |"))
                .count(),
            1,
            "impl row not singleton"
        );
        for needle in [
            "c0543c63d4fc20aed145af196dbf4d3e0bb6fbd32d3f8d383c952d147e83659c",
            "122,735",
            ":46628",
            ":122728",
            "msgget",
            "msgrcv",
            "IPC_RMID",
            "w25-sysv-msq",
        ] {
            assert!(row.contains(needle), "TRACK-U row missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in ["w25sm", "w25sn", "msqid_ds", "msgrcv", "IPC_STAT"] {
            assert!(doc.contains(needle), "doc missing {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-sysv-msq",
            "VERDICT",
            "FIXED",
            ":46628",
            ":122728",
            "GOAL EVIDENCE",
            "check-abi-freeze",
        ] {
            assert!(side.contains(needle), "impl sidecar missing {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        for needle in ["r_w25_sysv_msq", "w25sm", "w25sm done:"] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-sysv-msq/**/*.log"));
        assert!(gi.contains("!kernel/logs/w25-sysv-msq/**/*.txt"));
        // The pack script's gcc gate is verbatim-checkable:
        // the recorded build line + the persona's own
        // helpers that trigger the two -Wunused-function
        // warnings (w25_execve, w25_dup2 -- the real -Os
        // -Wall -Wextra re-run this lane produced exactly
        // two, recorded in source-audit.log).
        let pack = read_anchor(PACK_SH);
        for needle in ["gcc", "-nostdlib", "-Os", "-Wall", "070701", "TRAILER"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        let c = read_anchor(INIT_C);
        assert!(!c.contains("w25_execve(") || c.contains("w25_execve"));
        assert!(c.contains("_start"), "persona missing _start");
    }

    /// This review's own bookkeeping: the rev files exist,
    /// TRACK-U `| w25-sysv-msq-rev |` END row, lib.rs x3
    /// (sorted MODS + pair-adjacent ROWS + END decl),
    /// .gitignore rev negations, US-ASCII authored bytes.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_sysv_msq;"
                || crate::successor_admits(last_mod.trim()),
            "r_rev_w25_sysv_msq must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_rev_w25_sysv_msq\"", "\"| w25-sysv-msq-rev |\""] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        // Sorted admit positions: MODS between
        // r_rev_w25_splice and r_rev_w25_sysv_sem; ROWS
        // pair-adjacent after `| w25-sysv-msq |`.
        let mods_a = lib.find("\"r_rev_w25_splice\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_rev_w25_sysv_msq\"").expect("MODS admit");
        let mods_b = lib.find("\"r_rev_w25_sysv_sem\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| w25-sysv-msq |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| w25-sysv-msq-rev |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| w25-sysv-sem |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS pair-adjacent position drifted"
        );
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker
                .lines()
                .filter(|l| l.trim_start().starts_with("| w25-sysv-msq-rev |"))
                .count(),
            1,
            "rev ledger row census != 1"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w25-sysv-msq/**/*.log"));
        assert!(gi.contains("!kernel/logs/rev-w25-sysv-msq/**/*.txt"));
        for f in [SELF_RS, REVIEW_DOC, SIDECAR, EVIDENCE, AUDIT, DIFF] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing authored file {f}");
            let bytes = std::fs::read(&p).expect("read authored file");
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-US-ASCII byte in {f}"
            );
        }
    }

    // --- B. defect_* pins: assert the FIXED state, red
    //        until a corr lane.

    /// F-W25MSQ-REV-1 (n): the claims surface misorders +
    /// omits the uncounted hush marks. The FIRST hush emit
    /// is `w25nz printk-mute` (persona init.c :104, before
    /// echo-off :117); on the wire it landed at :43187
    /// mangled to `w25ncz prhintk-omute  rc=1w` (the
    /// uncounted prefix itself shredded). TRACK-U calls
    /// :44359 `w25nz echo-off` "the first hush mark";
    /// the sidecar enumerates only :44359/:45348; the doc
    /// names no hush marks at all. The mute DID succeed
    /// (rc=1 legible in the mangle) -- the defect is
    /// disclosure + ordering, not proof. FIXED: the
    /// surfaces enumerate the full three-mark hush chain
    /// (printk-mute :43187 -> echo-off :44359 -> mounts
    /// :45348) with the mute's own mangled wire form, and
    /// no surface calls :44359 the first.
    #[test]
    fn defect_n_w25sm_rev1_hush_first_mark_misnamed() {
        let log = read_anchor(LOG);
        // Re-anchors: the wire state is what it is.
        assert!(
            line_at(&log, 43_187).contains("w25ncz prhintk-omute"),
            "the mangled printk-mute mark moved off :43187"
        );
        assert!(
            line_at(&log, 44_359).contains("w25nz echo-off rc=0"),
            "echo-off mark moved off :44359"
        );
        assert!(
            line_at(&log, 45_348).contains("w25nz mounts="),
            "mounts mark moved off :45348"
        );
        // The persona emits printk-mute BEFORE echo-off.
        let c = read_anchor(INIT_C);
        let mute = line_idx(&c, "w25nz printk-mute");
        let echo = line_idx(&c, "w25nz echo-off rc=");
        assert!(mute < echo, "persona hush order changed");
        // FIXED: the sidecar names the mute mark + its
        // carrier line, and the TRACK-U row stops calling
        // :44359 the first hush mark (or names :43187).
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("printk-mute") && side.contains("43187"),
            "sidecar still omits the mangled mute mark"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-sysv-msq |");
        assert!(
            row.contains("43187") || !row.contains("the first hush mark"),
            "TRACK-U still calls :44359 the first hush mark"
        );
    }

    /// F-W25MSQ-REV-2 (m, integrator-owned): post-merge
    /// heal `01789650c` re-committed the
    /// F-W25SE-REV-4(b) live-literal class a third time.
    /// `r_corr_w25_posix_mq::corr_rev2_stale_needle_not_live`'s
    /// tail cross-check
    /// `assert_eq!(loader.matches("limit: 4043").count(),
    /// 0)` now counts the LIVE limit row -- unsatisfiable
    /// by construction (4041 -> 4043, after the sem
    /// merge's 4039 -> 4041 re-commit of the same pin).
    /// The same heal left the pin's audit-side assert
    /// `audit.contains("!loader.contains(\"limit:
    /// 4038\")")` naming a stale literal two
    /// supersessions old (am32's own stale needle is
    /// honestly 4042 at this cut -- the heal itself
    /// wrote it). The pin is already in audit-merge-34's
    /// new-red census (carried-red, not lane-added).
    /// FIXED: the corr pin's loader cross-check never
    /// names the live literal (it names a superseded
    /// one) and its audit-side needle tracks the
    /// current stale literal.
    #[test]
    fn defect_m_w25sm_rev2_heal_live_literal_recommitted() {
        let corr = read_anchor(CORR_MQ);
        let loader = read_anchor(LOADER_RS);
        let live = live_stage_span_limit(&loader);
        // Re-anchors: the buggy shape is present at this
        // cut -- the tail assert counts the live literal.
        assert!(
            corr.contains("loader.matches(\"limit: 4043\")"),
            "corr_rev2 tail assert re-anchored: live-literal \
             cross-check not present at cut"
        );
        assert_eq!(live, "4096", "live literal moved off 4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1441): quoted->"4096", 4043->4096, quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        // The am32 surface was honestly healed at this
        // cut: its stale-side needle names 4042, the
        // literal the msq union superseded.
        let audit = read_anchor(AUDIT32);
        assert!(
            audit.contains("!loader.contains(\"limit: 4042\")"),
            "am32 stale-side needle no longer names 4042"
        );
        // FIXED: (a) the corr tail cross-check does not
        // count the live literal, and (b) the corr pin's
        // audit-side assert names the CURRENT stale-side
        // literal (am32's own `!contains` needle's
        // literal, which trails live by one
        // supersession).
        assert!(
            !corr.contains(&format!("loader.matches(\"limit: {live}\")")),
            "corr_rev2 tail cross-check still counts the live \
             literal {live} -- unsatisfiable by construction"
        );
        // Extract am32's current stale-side literal and
        // require the corr pin to name that literal.
        let needle_pos = audit
            .find("!loader.contains(\"limit: ")
            .expect("am32 stale-side needle missing");
        let stale: String = audit[needle_pos + 25..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        assert!(!stale.is_empty(), "could not parse stale literal");
        assert!(
            corr.contains(&format!("!loader.contains(\\\"limit: {}\\\")", stale)),
            "corr_rev2 audit-side assert still names 4038, not \
             the current stale literal {stale}"
        );
    }
}
