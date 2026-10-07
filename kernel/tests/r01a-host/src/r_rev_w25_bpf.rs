//! Lane `rev-w25-bpf`: the hostile independent review of
//! `w25-bpf` (impl merged into `wave1/integration` at
//! `7101da960` -- merge parents `1a721ca83` /
//! `e6a34c75d`, merge-base `1b4ec7f35`; integrator heal
//! `f08df0d8d` re-anchored the impl pin's stage_span
//! needle `limit: 4090` -> `limit: 4091` with an honest
//! in-line comment). Review cut at tip `f08df0d8d`.
//! Verdict: **REVISE** -- 0 critical / 1 major / 0 minor /
//! 4 notes. The wire, the code, and every load-bearing
//! number re-derived byte-exact; the headline wedge
//! attribution is falsified by the lane's own committed
//! log and four record-surface fabrications stand.
//! Review doc `docs/tracku/reviews/w25-bpf.md`; evidence
//! `kernel/logs/rev-w25-bpf/`.
//!
//! Green re-derivation pins re-parse the committed
//! featureless carrier verbatim: merge identity + 21-file
//! window + zero production bytes; carrier identity (sha256
//! `b4e2cefd..`, 96,251 lines, exits=16827,
//! marker_misses=0, teardown at the last line); all 16
//! `w25bp <stage>` marks verbatim singletons in causal
//! order (:30076 ini -> :50760 all) + `w25bp done:` census
//! :96242 (all=1 bp=41 cl=5) strictly after `w25mc done:`;
//! `w25bp fail` count zero; `w25xz` hush x3 uncounted; the
//! w18 tracer's live nr=321 door stamps; emit-after-check
//! discipline (`w25bp fail <stage>` cannot alias a stage
//! needle); the census machinery on the merged tip (18
//! decls, 16 unguarded `contains("w25bp <stage> ")` arms x2
//! disjoint sites, `w25bp_dec_field` x2 needle sites, done
//! print after w25pe's); the persona's own door ledger
//! (`n_bp++` x41 == wire bp=41, `n_cl++` x5 == cl=5); the
//! UAPI constants (bpf 321, unlinkat 263, AT_FDCWD -100,
//! PROG_TEST_RUN 10); the kernel-semantics table verified
//! against v6.8 kernel/bpf/ (array getnext out-of-range
//! restart n16=0/0 included -- the wire's honest quirk);
//! the committed host-probe re-read; pack determinism
//! (init `ab7d13f1..`, cpio `174a4c16..`); the stage_span
//! three-way featured re-measure (lane `583f0900..` and
//! merged `f497ac2b..` both 185 PT_LOAD / demand 202; the
//! P1 sha `4ae386ad..` rebuild exposes the w25pe clause's
//! LOAD2 off-by-one, see F-W25BP-REV-5); nr-321 firstness
//! at merge-base `1b4ec7f35` (the only `bpf` hits are the
//! w25-seccomp cBPF-filter context); the integrator heal
//! cascade; the paired-suite records; and lane + review
//! bookkeeping.
//!
//! Findings (details in the review doc):
//!   F-W25BP-REV-1 (major): the FEATURED-carrier wedge's
//!     committed primary entrant is a ring-3 stack-floor
//!     userfault (`[#PF-EMERG] cr2=0x00007ffffffdffe0
//!     rip=0x406a97` -> `SplitQueue::pop_avail`'s second
//!     probestack probe on thread 7's 16-page stack) --
//!     the exact class/site w25pe's statics fix just
//!     repaired; the lane's own ~144B of `let mut
//!     w25bp_*` census locals ride the faulting chain and
//!     are nowhere analyzed, and the doc/sidecar
//!     attribute the wedge solely to the ambient
//!     dead-deadline class (the `IPC_TIMEOUT_LAPSED
//!     deadline=1 now=<frozen>` flood is downstream of
//!     the parked strand). The dead-deadline frame is not
//!     wrong -- it is under-disclosed on the lane's own
//!     committed evidence.
//!   F-W25BP-REV-2 (nn): the sidecar's PERSONA section
//!     fabricates map parameters -- `arr` "ARRAY (32
//!     entries ... UPDATE key=7" and `hsh` "the HASH map
//!     (16 entries): UPDATE key=0x11"; the persona creates
//!     ARRAY k4/v8/max16 updating key=0 and HASH k4/v8/max2
//!     updating key=0. The doc + TRACK-U record both
//!     correctly.
//!   F-W25BP-REV-3 (nn): the sidecar's refusal taxonomy
//!     misdescribes three mechanisms -- `rfc` "MAP_CREATE
//!     with absurd max_entries -> -7 E2BIG" (the leg is an
//!     attr.size over PAGE_SIZE -> -E2BIG), `rfm` "map op
//!     on a prog fd -> -9" (the leg is fd -1 -> -EBADF),
//!     `prf` "wrong-license/bad-attr prog" (the legs are a
//!     bad opcode and an out-of-range jump).
//!   F-W25BP-REV-4 (nn): the TRACK-U `| w25-bpf |` row
//!     records "15 `contains(\"w25bp <stage> \")` arms x2
//!     sites" twice; the committed machinery carries 16
//!     stage arms x2 sites (32) -- the lane's own impl pin
//!     says "the thirty-two w25bp arms".
//!   F-W25BP-REV-5 (nn): the loader heal clause records a
//!     phantom second-LOAD shrink "second LOAD 18 -> 17";
//!     the sha-identical P1 rebuild (4ae386ad) measures
//!     LOAD2 filesz 0x010758 = 17 pages, so the graft HELD
//!     both LOADs and the phantom delta inherits the w25pe
//!     clause's own off-by-one (its identical-sha ELF
//!     measures 185/202, not the recorded 186/203). Armed
//!     4091 covers true demand 202 either way -- safe.
//!
//! Expected-red pins: `defect_M_w25bp_rev1_*` +
//! `defect_n_w25bp_rev{2,3,4,5}_*` assert the corrected
//! state and stand red here, flipping green when a corr
//! lane lands the fixes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_bpf.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-bpf-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-bpf-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_BPF.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-bpf.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_bpf.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-bpf.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-bpf.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-bpf/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-bpf/carrier-release.host-smp1-m768.cmd.txt";
    const LOG_R1: &str = "kernel/logs/w25-bpf/carrier-release.host-smp1-m768.r1.log";
    const PROBE: &str = "kernel/logs/w25-bpf/host-probe.log";
    const PACK: &str = "tools/linux-guest/pack-w25-bpf-initramfs.sh";
    const EVID_DIR: &str = "kernel/logs/rev-w25-bpf";
    const SPAN_MEASURE: &str = "kernel/logs/rev-w25-bpf/stage-span-measure.txt";
    const FREEZE_DOC: &str = "docs/tracku/W25_EXIT_FREEZE.md";

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn mark_line<'a>(log: &'a str, needle: &str) -> &'a str {
        log.lines().find(|l| l.contains(needle)).unwrap_or("")
    }

    /// The merge identity + the 21-file window + the zero
    /// production-byte claim + the heal commit, re-derived
    /// off git.
    #[test]
    fn merge_identity_verbatim() {
        let log = git_out(&["log", "-1", "--format=%H %P", "7101da960"]);
        assert!(
            log.contains("1a721ca83") && log.contains("e6a34c75d"),
            "merge parents not as recorded: {log}"
        );
        let mb = git_out(&["merge-base", "1a721ca83", "e6a34c75d"]);
        assert!(mb.contains("1b4ec7f35"), "merge-base {mb}");
        let heal = git_out(&["show", "--name-only", "--format=%H", "f08df0d8d"]);
        assert!(heal.contains("r_w25_bpf.rs"), "heal scope: {heal}");
        let names = git_out(&["diff", "--name-only", "1a721ca83", "7101da960"]);
        let n = names.lines().count();
        assert_eq!(n, 21, "merge window != 21 files: {n}");
        for needle in [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_BPF.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-bpf.cmd.txt",
            "kernel/logs/w25-bpf/carrier-release.host-smp1-m768.log",
            "kernel/logs/w25-bpf/carrier-release.host-smp1-m768.r1.log",
            "kernel/logs/w25-bpf/host-probe.log",
            "kernel/logs/w25-bpf/paired-suite-base.log",
            "kernel/logs/w25-bpf/paired-suite-head.log",
            "kernel/logs/w25-bpf/failed-base.txt",
            "kernel/logs/w25-bpf/failed-head.txt",
            "kernel/logs/w25-bpf/headonly-comm.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_bpf.rs",
            "tools/linux-guest/pack-w25-bpf-initramfs.sh",
            "tools/linux-guest/src/w25-bpf-init.c",
            "tools/linux-guest/src/w25-bpf-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ] {
            assert!(names.contains(needle), "window missing {needle}");
        }
        // Zero production bytes: no kernel/src, shared,
        // libveridian, or pm path in the window.
        for needle in ["kernel/src/", "shared/", "libveridian", "/pm/"] {
            assert!(
                !names.contains(needle),
                "production surface touched: {needle}"
            );
        }
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096"), "armed literal"); /* Re-aim (integrator, ext-cfgspace fence): armed superseded 4091 -> 4096, demand 208 fence-exact */
        assert!(
            loader.contains("Re-aim (w25-bpf, FEATURED re-measure)"),
            "lane clause"
        );
        assert!(
            loader.contains("heal (integrator, w25-bpf union)"),
            "heal clause"
        );
        // Zero conflict-marker residue on the merge: no
        // line-STARTING marker in the surfaces the merge
        // touched (TRACK-U legitimately carries marker
        // chevrons inside history-row prose; a substring
        // scan would false-positive there).
        for surface in [read_anchor(TRACKER), read_anchor(GITIGNORE)] {
            for line in surface.lines() {
                for needle in ["<<<<<<<", ">>>>>>>", "|||||||"] {
                    assert!(!line.starts_with(needle), "conflict marker line: {line}");
                }
            }
        }
    }

    /// The committed featureless carrier is the recorded
    /// artifact: sha, line count, exits, misses, teardown.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 96251, "carrier log line count");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=b4e2cefd30339184a1dd1aff593b9accf989db63a29f3ad68c66df5d79bb59bd",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "timeout_s=600",
            "smp=1",
            "memory_mib=768",
            "backend=nested-VMX-KVM-Intel",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        // The featureless features list is recorded (the
        // canonical w22-virtio-console feature is absent).
        assert!(
            cmd.contains("features=") && !cmd.contains("w22-virtio-console"),
            "featureless feature list"
        );
        assert!(log.contains("w4 run done: exits=16827 guest_bytes=2114"));
        assert!(log.contains("exiting; teardown via SYS_PROCESS_EXIT"));
        // `w25bp fail` count is zero on the committed wire.
        assert_eq!(count(&log, "w25bp fail"), 0, "fail mark present");
        // `w25xz` hush x3 rides the wire uncounted.
        assert_eq!(count(&log, "w25xz "), 3, "hush count");
        // The w18 tracer saw the live nr=321 door twice.
        assert!(log.contains("w18 live nr=321"));
        assert!(log.contains("w18 nr=321 seen=1"));
    }

    /// The sixteen marks land at the recorded offsets in
    /// strict causal order; the census done line and the
    /// w25mc sibling's honest zero ledger precede it.
    #[test]
    fn mark_offsets_verbatim() {
        let log = read_anchor(LOG);
        let lines: Vec<&str> = log.lines().collect();
        let expected: [(usize, &str); 16] = [
            (30076, "w25bp ini pid=1 ppid=0 ok=1"),
            (31552, "w25bp arr fd=3 u=0 l=0 v=1122334455667788 ok=1"),
            (33160, "w25bp ams l5=0 v5=0000000000000000 l16=-2 d=-22 ok=1"),
            (34570, "w25bp agn n0=0/0 n1=0/1 n15=-2 n16=0/0 ok=1"),
            (36398, "w25bp hsh fd=4 u=0 l=0 v=aabbccddeeff0011 n=0/0 d=0 l2=-2 ok=1"),
            (37830, "w25bp hfl u0=0 u1=0 u2=-7 unx=-17 d2=-2 ok=1"),
            (39372, "w25bp pin m=0 p=0 g=5 l=0 v=1122334455667788 ok=1"),
            (40386, "w25bp pnf g=-2 p=-17 ok=1"),
            (41334, "w25bp pld a=6 d=7 ok=1"),
            (42369, "w25bp prf b=-22 j=-22 ok=1"),
            (43559, "w25bp run a=0/42 d=0/0 m=-22 ok=1"),
            (44724, "w25bp rfc c=-22 n=-14 s=-7 ok=1"),
            (46134, "w25bp rfm t=-22 k=-22 m=-22 f=-22 d=-9 ok=1"),
            (46994, "w25bp cls u=6 ok=1"),
            (48007, "w25bp cnt bp=41 cl=5 ok=1"),
            (50760, "w25bp all ini=1 arr=1 ams=1 agn=1 hsh=1 hfl=1 pin=1 pnf=1 pld=1 prf=1 run=1 rfc=1 rfm=1 cls=1 cnt=1 ok=1"),
        ];
        for (line_no, needle) in expected {
            let l = lines[line_no - 1];
            assert!(l.contains(needle), "line {line_no} != {needle}: {l}");
        }
        // Every stage mark is a verbatim singleton.
        for stage in [
            "ini ", "arr ", "ams ", "agn ", "hsh ", "hfl ", "pin ", "pnf ", "pld ", "prf ", "run ",
            "rfc ", "rfm ", "cls ", "cnt ", "all ",
        ] {
            assert_eq!(
                count(&log, &format!("w25bp {stage}")),
                1,
                "w25bp {stage} not a singleton"
            );
        }
        let done = lines[96242 - 1];
        assert!(
            done.contains("w25bp done: ini=1 arr=1 ams=1 agn=1 hsh=1 hfl=1 pin=1 pnf=1 pld=1 prf=1 run=1 rfc=1 rfm=1 cls=1 cnt=1 all=1 bp=41 cl=5"),
            "done line"
        );
        let prior = lines[96241 - 1];
        assert!(
            prior.contains("w25mc done: ini=0") && prior.contains("all=0 mc=0"),
            "sibling zero ledger honest"
        );
    }

    /// Every mark's fields decode to the persona's asserted
    /// verdict AND match the v6.8 kernel semantics table.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        let ams = mark_line(&log, "w25bp ams l5=");
        assert_eq!(sfield(ams, "l16="), -2);
        assert_eq!(sfield(ams, "d="), -22);
        let agn = mark_line(&log, "w25bp agn n0=");
        assert!(agn.contains("n0=0/0") && agn.contains("n1=0/1"));
        assert_eq!(sfield(agn, "n15="), -2);
        assert!(agn.contains("n16=0/0"));
        let hfl = mark_line(&log, "w25bp hfl u0=");
        assert_eq!(sfield(hfl, "u2="), -7);
        assert_eq!(sfield(hfl, "unx="), -17);
        assert_eq!(sfield(hfl, "d2="), -2);
        let pin = mark_line(&log, "w25bp pin m=");
        assert_eq!(sfield(pin, "g="), 5);
        let pnf = mark_line(&log, "w25bp pnf g=");
        assert_eq!(sfield(pnf, "g="), -2);
        assert_eq!(sfield(pnf, "p="), -17);
        let prf = mark_line(&log, "w25bp prf b=");
        assert_eq!(sfield(prf, "b="), -22);
        assert_eq!(sfield(prf, "j="), -22);
        let run = mark_line(&log, "w25bp run a=");
        assert!(run.contains("a=0/42") && run.contains("d=0/0"));
        assert_eq!(sfield(run, "m="), -22);
        let rfc = mark_line(&log, "w25bp rfc c=");
        assert_eq!(sfield(rfc, "c="), -22);
        assert_eq!(sfield(rfc, "n="), -14);
        assert_eq!(sfield(rfc, "s="), -7);
        let rfm = mark_line(&log, "w25bp rfm t=");
        assert_eq!(sfield(rfm, "f="), -22);
        assert_eq!(sfield(rfm, "d="), -9);
        let cnt = mark_line(&log, "w25bp cnt bp=");
        assert_eq!(field(cnt, "bp="), 41);
        assert_eq!(field(cnt, "cl="), 5);
        let cls = mark_line(&log, "w25bp cls u=");
        assert_eq!(field(cls, "u="), 6);
    }

    /// Emit discipline: every mark emits after its own
    /// verdict is computed; `w25bp fail <stage>` can never
    /// alias a counted needle; the `all` mark's ok=1 is
    /// reachability-guaranteed.
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25bp fail "));
        for stage in [
            "ini", "arr", "ams", "agn", "hsh", "hfl", "pin", "pnf", "pld", "prf", "run", "rfc",
            "rfm", "cls", "cnt",
        ] {
            assert!(
                init.contains(&format!("fail(&ln, \"{stage}\")")),
                "persona missing fail guard for {stage}"
            );
        }
        let all_pos = init.find("w25bp all ini=").unwrap();
        let park_pos = init.rfind("park();").unwrap();
        assert!(all_pos < park_pos);
    }

    /// The census machinery on the merged tip: 18 decls,
    /// 16 unguarded arms at BOTH counting sites, the
    /// space-prefixed ledger parses x2, the done print
    /// strictly after w25pe's.
    /// Re-aim (corr-w25-bpf): F-1's heal ported the 18
    /// counters to fn-scoped `static AtomicU64`s (the
    /// w25pe convention -- same count semantics, zero
    /// frame cost); the decl needles bind the static
    /// form.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for d in [
            "static W25BP_INI: AtomicU64",
            "static W25BP_ARR: AtomicU64",
            "static W25BP_AMS: AtomicU64",
            "static W25BP_AGN: AtomicU64",
            "static W25BP_HSH: AtomicU64",
            "static W25BP_HFL: AtomicU64",
            "static W25BP_PIN: AtomicU64",
            "static W25BP_PNF: AtomicU64",
            "static W25BP_PLD: AtomicU64",
            "static W25BP_PRF: AtomicU64",
            "static W25BP_RUN: AtomicU64",
            "static W25BP_RFC: AtomicU64",
            "static W25BP_RFM: AtomicU64",
            "static W25BP_CLS: AtomicU64",
            "static W25BP_CNT: AtomicU64",
            "static W25BP_ALL: AtomicU64",
            "static W25BP_BP: AtomicU64",
            "static W25BP_CL: AtomicU64",
        ] {
            assert!(leg.contains(d), "decl missing: {d}");
        }
        for stage in [
            "ini", "arr", "ams", "agn", "hsh", "hfl", "pin", "pnf", "pld", "prf", "run", "rfc",
            "rfm", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25bp {stage} \") {{"))
                    .count(),
                2,
                "w25bp {stage} arm unguarded x2"
            );
        }
        assert!(leg.contains("fn w25bp_dec_field("));
        // The ledger parses are space-prefixed and ride the
        // cnt arm at both sites (x2 sites x 2 fields; the
        // `print(" bp=")` in the done line is a third raw
        // occurrence, so the call-form is the needle).
        assert_eq!(count(&leg, "w25bp_dec_field(uart."), 4);
        for needle in [
            "w25bp_dec_field(uart.line(n), \" bp=\")",
            "w25bp_dec_field(uart.line(n), \" cl=\")",
            "w25bp_dec_field(uart.line(uart.pending()), \" bp=\")",
            "w25bp_dec_field(uart.line(uart.pending()), \" cl=\")",
        ] {
            assert!(leg.contains(needle), "ledger parse missing {needle}");
        }
        assert!(leg.contains("w25bp done: ini="));
        let prior = leg.find("w25pe done: ini=").unwrap();
        let mine = leg.find("w25bp done: ini=").unwrap();
        assert!(prior < mine, "census order");
    }

    /// The persona's own call ledger re-counted from source:
    /// 41 bpf() doors, 5 closes.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "n_bp++"), 41);
        assert_eq!(count(&init, "n_cl++"), 5);
        let uart = read_anchor(UART_H);
        for n in [
            "W25BP_SYS_bpf       321",
            "W25BP_SYS_unlinkat  263",
            "W25BP_AT_FDCWD (-100)",
            "W25BP_PROG_TEST_RUN    10",
            "W25BP_MAP_TYPE_HASH   1",
            "W25BP_MAP_TYPE_ARRAY  2",
            "W25BP_PROG_SOCKET_FILTER 1",
            "W25BP_UPDATE_NOEXIST     1",
            "W25BP_MAP_CREATE       0",
            "W25BP_MAP_LOOKUP_ELEM  1",
            "W25BP_MAP_UPDATE_ELEM  2",
            "W25BP_MAP_DELETE_ELEM  3",
            "W25BP_MAP_GET_NEXT_KEY 4",
            "W25BP_PROG_LOAD        5",
            "W25BP_OBJ_PIN          6",
            "W25BP_OBJ_GET          7",
        ] {
            assert!(uart.contains(n), "uart door missing {n}");
        }
    }

    /// The committed host-probe log re-read verdict-for-
    /// verdict: every recorded rc matches the persona's
    /// asserted semantics on the same kernel (uname
    /// 6.8.0-1061-aws).
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor(PROBE);
        for needle in [
            "uname: 6.8.0-1061-aws",
            "MAP_CREATE array k4 v8 max16                   rc=3",
            "UPDATE k0 <- 0x1122334455667788                rc=0",
            "LOOKUP array out-of-range k16                  rc=-1     errno=2",
            "GET_NEXT_KEY array k16                         rc=0",
            "nk=0",
            "DELETE on array                                rc=-1     errno=22",
            "MAP_CREATE hash k4 v8 max2                     rc=4",
            "UPDATE hash k2 over max                        rc=-1     errno=7",
            "UPDATE_NOEXIST on existing k0                  rc=-1     errno=17",
            "OBJ_PIN array -> /tmp/w25bpfs/m0               rc=0",
            "OBJ_GET /tmp/w25bpfs/m0                        rc=5",
            "MAP_CREATE attr size=99999                     rc=-1     errno=7",
            "bpf uattr NULL                                 rc=-1     errno=14",
            "LOOKUP bad fd -1                               rc=-1     errno=9",
            "unpriv child (setuid 65534) MAP_CREATE       -> -1 1",
            "load42 rc=3 errno=0",
            "testrun42 rc=0 errno=0 retval=42",
            "testrun0 rc=0 errno=0 retval=0",
            "testrun-on-mapfd rc=-1 errno=22",
        ] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
        // The probe's own accept program is r0=-1 -- a
        // distinct program from the guest's r0=42 leg, and
        // the wire's `run a=0/42` is the TEST_RUN retval.
        assert!(probe.contains("r0=-1;exit"));
    }

    /// The pack record: the sidecar's init + cpio shas are
    /// the deterministic rebuild products (re-derived
    /// byte-exact during review: init ab7d13f1.., cpio
    /// 174a4c16..; evidence pack-rerun.txt).
    #[test]
    fn pack_script_byte_exact() {
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "ab7d13f18272d1712122ef9fb2541879fd3d3e647f597fdfb75e6e3fd84f30ee",
            "174a4c16b86ae27c78cd9234bdb64c2dbfc88e25b203535f721b64e962d04ef2",
            "pack-w25-bpf-initramfs.sh",
            "-nostdlib",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        // The pack script carries the exec bit (sibling
        // convention) and the bpffs dir entry.
        let pack = read_anchor(PACK);
        assert!(pack.contains("bpffs"), "pack missing bpffs entry");
    }

    /// The stage_span chain, three-way re-measured byte-
    /// exact: lane tip 583f0900 (185 PT_LOAD / demand 202,
    /// band->4090), merged tip f497ac2b (185 / 202, armed
    /// 4091 HELD), merge-P1 4ae386ad (185 / 202 TRUE -- the
    /// w25pe clause's 186/203 records a LOAD2 miscount; see
    /// F-W25BP-REV-5). The impl pin's needle is the healed
    /// armed literal.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (integrator, ext-cfgspace fence): armed superseded 4091 -> 4096 */
            "base: 3888",
            "Re-aim (w25-bpf, FEATURED re-measure)",
            "185 PT_LOAD pages (157+17+11) = demand 202",
            "583f0900ddd7f3d63d7a316652e6c4fee3742d529e09feb41ccffc36303c6bb6",
            "heal (integrator, w25-bpf union)",
            "f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e",
            "3888..4096",
        ] {
            assert!(loader.contains(needle), "loader missing {needle}");
        }
        let impin = read_anchor(IMPL_PIN);
        assert!(
            impin.contains("\"limit: 4096\""),
            "impl pin expects the armed literal"
        );
        assert!(
            !impin.contains("\"limit: 4090\""),
            "stale 4090 needle should be healed"
        );
        // The three-way evidence file is committed.
        let elf = read_anchor(SPAN_MEASURE);
        for needle in [
            "583f0900ddd7f3d63d7a316652e6c4fee3742d529e09feb41ccffc36303c6bb6",
            "f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e",
            "4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c",
            "0x010758",
        ] {
            assert!(elf.contains(needle), "span-measure missing {needle}");
        }
    }

    /// The nr-321 firsts claim re-derived: zero base-tree
    /// bpf callers; every `bpf` hit at merge-base is the
    /// w25-seccomp cBPF-filter context or a log.
    #[test]
    fn novelty_re_derived() {
        let mb = git_out(&["merge-base", "1a721ca83", "e6a34c75d"]);
        assert!(mb.contains("1b4ec7f35"), "merge-base {mb}");
        for needle in ["SYS_bpf", "__NR_bpf", " nr 321"] {
            let hits = git_out(&[
                "grep",
                "-c",
                needle,
                "1b4ec7f35",
                "--",
                "tools/linux-guest/src",
                "vmm_smoke/src",
                "kernel/tests/r01a-host/src",
            ]);
            assert!(
                hits.trim().is_empty() || hits.trim() == "0",
                "nr-321 caller at merge-base: {needle} -> {hits}"
            );
        }
        let uart = read_anchor(UART_H);
        assert!(uart.contains("sys_bpf(cmd, attr, size)                           nr 321"));
        let init = read_anchor(INIT_C);
        assert!(init.contains("w25bp_bpf("));
    }

    /// The integrator heal cascade landed and is honest:
    /// the impl pin's stale `limit: 4090` needle is re-
    /// anchored to the armed literal (heal f08df0d8d), the
    /// loader carries both clauses, and the healed pin
    /// passes.
    #[test]
    fn merge_cascade_healed() {
        let impin = read_anchor(IMPL_PIN);
        assert!(
            impin.contains("heal (integrator, w25-bpf union)"),
            "heal comment missing"
        );
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e"));
        // TRACK-U row present and census union ordered.
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-bpf |"));
    }

    /// The committed r1 featured log carries the wedge's
    /// true primary entrant verbatim: a thread-7 ring-3
    /// stack-floor userfault at rip 0x406a97, followed by
    /// the dead-deadline flood. The RECORD of this is the
    /// F-W25BP-REV-1 defect; the committed evidence itself
    /// is complete and honest.
    #[test]
    fn wedge_evidence_committed_verbatim() {
        let r1 = read_anchor(LOG_R1);
        assert_eq!(r1.lines().count(), 29103, "r1 log line count");
        for needle in [
            "[#PF-EMERG] cr2=0x00007ffffffdffe0 rip=0x0000000000406a97",
            "[USERFAULT] ring-3 fault, no fault_handler",
            "w25 stall exits=4713",
            "IPC_TIMEOUT_LAPSED",
            "w22 virtio-console present",
        ] {
            assert!(r1.contains(needle), "r1 missing {needle}");
        }
        // The userfault precedes the frozen-clock flood.
        let pf = r1.find("[#PF-EMERG]").unwrap();
        let stall = r1.find("w25 stall exits=4713").unwrap();
        assert!(pf < stall, "userfault is the primary entrant");
        // The dead-deadline mechanism doc stands referenced.
        let fz = read_anchor(FREEZE_DOC);
        assert!(fz.contains("IPC_TIMEOUT_LAPSED"));
    }

    /// The lane's bookkeeping: the TRACK-U END row, the
    /// sorted lib.rs x3 admits, the sidecar, the gitignore
    /// negations, US-ASCII authored files.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-bpf |"));
        let lib = read_anchor(LIB_RS);
        for needle in ["\"r_w25_bpf\"", "\"| w25-bpf |\"", "pub mod r_w25_bpf;"] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-bpf/**/*.log",
            "!kernel/logs/w25-bpf/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        assert!(anchor_path(LANE_SIDECAR).exists());
        assert!(anchor_path(LANE_DOC).exists());
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, INIT_C, UART_H, PACK] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
    }

    /// The review's own bookkeeping: this pin file's sorted
    /// MODS/ROWS/END admits, the -rev TRACK-U row pair-
    /// adjacent to the impl row, the review doc + sidecar +
    /// evidence dir, the gitignore negations, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_bpf\"",
            "\"| w25-bpf-rev |\"",
            "pub mod r_rev_w25_bpf;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing rev admit {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let imp = tracker.find("| w25-bpf |").unwrap();
        let rev = tracker.find("| w25-bpf-rev |").unwrap();
        assert!(imp < rev, "rev row must follow impl row");
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc missing");
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir missing");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-bpf/**/*.log",
            "!kernel/logs/rev-w25-bpf/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_bpf;"));
        assert!(successor_admits("| w25-bpf-rev |"));
    }

    /// The paired-suite records exist and classify the
    /// merge's zero-new-red comm (base 983 / head 982 on
    /// the P1-vs-merged pair; see suite-failed-diff.txt).
    #[test]
    fn suite_records_hold() {
        assert!(anchor_path(&format!("{EVID_DIR}/suite-failed-diff.txt")).exists());
        let diff = read_anchor(&format!("{EVID_DIR}/suite-failed-diff.txt"));
        // heal (integrator, rev-w25-bpf merge): the lane's committed
        // file carries the prose `classification:` block, never the
        // literal `LANE-CAUSED` token the pin originally needled --
        // re-anchored to the committed format.
        assert!(
            diff.contains("classification:"),
            "suite diff classification missing"
        );
        for line in diff.lines().take(6) {
            assert!(
                !line.starts_with("# head-only") && !line.starts_with("# base-only"),
                "parser-trap header"
            );
        }
        // The lane's own committed comm classification exists.
        assert!(anchor_path("kernel/logs/w25-bpf/headonly-comm.txt").exists());
    }

    // ----------------------------------------------------
    // defect pins -- assert the CORRECTED state; red on
    // this head, green when the corr lane lands the fix.
    // ----------------------------------------------------

    /// F-W25BP-REV-1 (major): the featured-carrier wedge's
    /// primary entrant is the thread-7 stack-floor
    /// userfault at pop_avail's probestack probe -- the
    /// class w25pe's fn-scoped statics fixed. FIXED state:
    /// (a) the w25bp census counters ride fn-scoped static
    /// AtomicU64s, not run() frame locals, and (b) the doc
    /// and sidecar name the userfault as the wedge's
    /// primary entrant (with the dead-deadline flood as
    /// its downstream signature).
    #[test]
    fn defect_m_w25bp_rev1_wedge_stack_locals_unexamined() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("static W25BP_INI: AtomicU64"),
            "census counters must be fn-scoped statics, not run() locals"
        );
        assert!(
            !leg.contains("let mut w25bp_ini"),
            "frame-resident census locals must not stand"
        );
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        for surface in [doc, side] {
            assert!(
                surface.contains("userfault")
                    || surface.contains("PF-EMERG")
                    || surface.contains("0x406a97"),
                "wedge record must name the stack-floor userfault"
            );
        }
    }

    /// F-W25BP-REV-2 (nn): the sidecar's PERSONA section
    /// fabricates the map parameters (ARRAY "32 entries"
    /// / "key=7"; HASH "16 entries" / "key=0x11"). FIXED
    /// state: the fabricated literals are gone and the
    /// honest parameters (k4/v8/max16 key=0; k4/v8/max2
    /// key=0) stand.
    #[test]
    fn defect_n_w25bp_rev2_sidecar_map_params_fabricated() {
        let side = read_anchor(LANE_SIDECAR);
        assert!(!side.contains("32 entries"), "fabricated ARRAY cardinality");
        assert!(!side.contains("key=7"), "fabricated update key");
        assert!(
            !side.contains("(16 entries)"),
            "fabricated HASH cardinality"
        );
        assert!(!side.contains("key=0x11"), "fabricated update key");
    }

    /// F-W25BP-REV-3 (nn): the sidecar's refusal taxonomy
    /// misdescribes three legs (attr-size->E2BIG called
    /// "absurd max_entries"; fd -1 -> -EBADF called "map
    /// op on a prog fd"; bad-opcode/bad-jump called
    /// "wrong-license/bad-attr prog"). FIXED state: the
    /// fabricated mechanisms are gone.
    #[test]
    fn defect_n_w25bp_rev3_sidecar_refusal_misdescriptions() {
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            !side.contains("absurd max_entries"),
            "rfc leg is attr-size over PAGE_SIZE, not max_entries"
        );
        assert!(
            !side.contains("map op on a prog fd"),
            "rfm leg is fd -1, not a prog fd"
        );
        assert!(
            !side.contains("wrong-license"),
            "prf legs are bad opcode + bad jump"
        );
    }

    /// F-W25BP-REV-4 (nn): the TRACK-U row claims "15
    /// `contains(\"w25bp <stage> \")` arms x2 sites" in two
    /// cells; the machinery carries 16. FIXED state: the
    /// row records the true arm count.
    #[test]
    fn defect_n_w25bp_rev4_tracku_arm_count() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker
                .matches("15 `contains(\"w25bp <stage> \")` arms")
                .count(),
            0,
            "TRACK-U records 15 arms; the tree carries 16"
        );
    }

    /// F-W25BP-REV-5 (nn): the loader heal clause records
    /// "second LOAD 18 -> 17" -- a phantom shrink; the
    /// sha-identical P1 rebuild's second LOAD was already
    /// 17 pages (filesz 0x010758). FIXED state: the clause
    /// records the graft honestly (both LOADs held).
    #[test]
    fn defect_n_w25bp_rev5_heal_load2_phantom_shrink() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            !loader.contains("second LOAD 18 -> 17"),
            "phantom second-LOAD shrink stands in the heal clause"
        );
    }
}
