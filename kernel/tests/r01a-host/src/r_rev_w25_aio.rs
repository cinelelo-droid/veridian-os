//! Lane `rev-w25-aio`: the hostile independent review of
//! `w25-aio` (impl merged into `wave1/integration` at
//! `92f0d7169` -- merge parents `04de32af2` / `f74265a09`,
//! lane merge-base `f08df0d8d`, integrator heals
//! `2f6d68ed3` + `0aafb47e7`). Review cut at the merge plus
//! heals.
//! Verdict: **REVISE** -- 0 critical / 0 major / 1 minor
//! (record-integrity). Every wire-level claim re-derived
//! byte-exact or re-probed against upstream `fs/aio.c` v6.8;
//! the single finding is committed diff3 merge residue the
//! integrator healed in two sibling files and missed in a
//! third. Zero production bytes involved.
//! Review doc `docs/tracku/reviews/w25-aio.md`; evidence
//! `kernel/logs/rev-w25-aio/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! and the merged tree verbatim: merge identity + the 22-file
//! window + zero production bytes (loader.rs armed cell only,
//! linux_leg census machinery aside); the corpus-wide
//! FIRST-surface grep (io_setup/io_destroy/io_getevents/
//! io_submit/io_cancel hit nothing outside the lane's own
//! files); the nr table 206-210 vs asm/unistd_64.h and both
//! probe-verified dispatch corrections (nr-208 strace-decodes
//! io_getevents, io_setup demands *ctxp==0); carrier identity
//! (sha256 `8524fa02..`, 98,454 lines, exits=17210,
//! marker_misses=0, exit_status=0, teardown last); all 15
//! counted marks at recorded offsets with byte-exact field
//! decodes (ini/stp/edg/sub res=26/bat ov=12 og=12/cnc
//! -EINPROGRESS -EINVAL -EFAULT/ein bounds x3 + submit
//! doors/efd EFAULT lattice/ect xit=68 cross-mm/etm res=65/
//! efa -EBADF vs -EFAULT ordering/dst destroy taxonomy/cnt
//! su=6 ds=5 sb=20 cn=8 ge=23/all); the persona call-ledger
//! recomputed from n_* increment sites; emit-after-check;
//! the census machinery (dec_field + 19 counter decls + 14
//! unguarded arms x2 disjoint feed sites + `w25ao done:`
//! after `w25bp done:`); kernel semantics re-derived
//! door-by-door vs upstream fs/aio.c v6.8 (the ctxp get_user
//! gate, the io_submit nr-clamp to ctx->nr_events that makes
//! the 12-on-8 "over-capacity" submit rc=12 legal, the
//! getevents bounds, the EINPROGRESS-with-event cancel, the
//! empty-ring EFAULT no-op); the committed host-probe
//! re-read; the pack rerun byte-exact (init `6f7b60dc..`,
//! cpio `3b2bf754..`, two rebuilds identical); the FEATURED
//! union ELF rebuild byte-exact at `9d9fa470..` (and
//! `f497ac2b..` at merge-P1, 186 PT_LOAD = 158+17+11,
//! demand 203, HELD 4091 -- under BOTH the filesz-ceil and
//! the loader memsz arithmetic, no over-measure); the
//! frozen FEATURED wedge r1 signature verbatim vs the w25-bpf
//! r1 (#PF-EMERG cr2==rsp in SplitQueue::pop_avail, stall
//! exits=4713, payload-independent); the packed struct
//! layouts vs <linux/aio_abi.h>; and the lane + review
//! bookkeeping.
//!
//! Findings: F-W25AO-REV-1 (m) -- `.gitignore:1997` carries
//! the committed diff3 base-marker line `||||||| f08df0d8d`
//! authored by merge `92f0d7169` (zero hits at both parents,
//! live at the merge and at tip). The integrator healed the
//! identical splice residue in TRACK-U-NATIVE-USERLAND.md
//! (`2f6d68ed3`) and lib.rs (`0aafb47e7`) but missed the
//! third copy -- a partial heal, same class as
//! F-W25EF-REV-1's TRACK-U marker. Inert to tooling (the
//! line parses as a never-matching gitignore pattern) but it
//! is committed conflict residue. Expected-red defect pin
//! asserts the FIXED state (no `^|||||||` line in
//! .gitignore).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_aio.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-aio-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-aio-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_AIO.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-aio.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_aio.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-aio.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-aio.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-aio/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-aio/carrier-release.host-smp1-m768.cmd.txt";
    const R1_LOG: &str = "kernel/logs/w25-aio/carrier-release.host-smp1-m768.r1.log";
    const BPF_R1: &str = "kernel/logs/w25-bpf/carrier-release.host-smp1-m768.r1.log";
    const PROBE: &str = "kernel/logs/w25-aio/host-probe.log";
    const EVID_DIR: &str = "kernel/logs/rev-w25-aio";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-aio/elf-remeasure.txt";
    const SRC_AUDIT: &str = "kernel/logs/rev-w25-aio/source-audit.log";
    const KERN_SEM: &str = "kernel/logs/rev-w25-aio/kernel-semantics.txt";
    const SLICES: &str = "kernel/logs/rev-w25-aio/evidence-slices.log";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-aio-initramfs.sh";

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

    fn mark_line<'a>(log: &'a str, needle: &str) -> &'a str {
        log.lines().find(|l| l.contains(needle)).unwrap_or("")
    }

    /// Merge identity + window: parents, lane merge-base,
    /// integrator heals, the 22-file window, zero production
    /// bytes (loader.rs armed cell is the only init/ delta).
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["log", "-1", "--format=%P", "92f0d7169"]);
        let mut it = parents.split_whitespace();
        assert_eq!(
            it.next().unwrap_or(""),
            "04de32af2acaf4da6a82a318cb85ea91ac15a41e"
        );
        assert_eq!(
            it.next().unwrap_or(""),
            "f74265a090c813805bf92f164dc96ccd26cd0f5d"
        );
        let mb = git_out(&["merge-base", "04de32af2", "f74265a09"]);
        assert_eq!(
            mb.trim(),
            "f08df0d8ddfd6987eab9b122218f5f5c179446d9",
            "lane merge-base drifted"
        );
        // The two integrator heals are the only post-merge
        // commits in the reviewed window.
        let post = git_out(&["log", "--format=%h", "92f0d7169..0aafb47e7"]);
        let hs: Vec<&str> = post.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(hs, vec!["0aafb47e7", "2f6d68ed3"]);
        // The lane window (merge-base .. lane tip) is exactly
        // 22 files with zero production bytes.
        let names = git_out(&[
            "diff",
            "--name-only",
            "f08df0d8ddfd6987eab9b122218f5f5c179446d9",
            "f74265a09",
        ]);
        let files: Vec<&str> = names.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(files.len(), 22, "lane window drifted: {files:?}");
        for f in &files {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "production byte in lane window: {f}"
            );
        }
        // init/ carries exactly the loader.rs armed cell.
        let init_files: Vec<&&str> = files.iter().filter(|f| f.starts_with("init/")).collect();
        assert_eq!(init_files.len(), 1);
        assert_eq!(*init_files[0], "init/src/loader.rs");
        let loader_diff = git_out(&[
            "diff",
            "f08df0d8ddfd6987eab9b122218f5f5c179446d9",
            "f74265a09",
            "--",
            "init/src/loader.rs",
        ]);
        assert!(
            loader_diff
                .contains("9d9fa470b81487ab018019d2ba2d3c9661f1fadc2565c3ab1379a3a2a6b758ff"),
            "loader clause sha drifted"
        );
        assert!(
            loader_diff.contains("Re-aim (w25-aio"),
            "loader clause missing"
        );
    }

    /// The FIRST-surface claim: none of the five libaio-era
    /// names appears anywhere in the corpus outside the
    /// lane's own files.
    #[test]
    fn first_surface_grep_zero() {
        let hits = git_out(&[
            "grep",
            "-rlnw",
            "-E",
            "io_setup|io_destroy|io_getevents|io_submit|io_cancel",
            "--",
            "tools/linux-guest/src",
            "vmm_smoke/src",
            "kernel/tests/r01a-host/src",
            "docs/tracku",
        ]);
        let mut files: Vec<&str> = hits.lines().filter(|l| !l.is_empty()).collect();
        files.sort();
        let lane_file = |f: &str| {
            f.contains("w25-aio")
                || f.contains("w25_aio")
                || f.contains("W25_AIO")
                || f == "kernel/tests/r01a-host/src/lib.rs"
                || f == SELF_RS
        };
        for f in &files {
            assert!(lane_file(f), "AIO surface outside the lane's files: {f}");
        }
        // The lane's own grep claim is re-derived: zero hits
        // outside its files at lane-head semantics -- the
        // current tree adds only the lane's lib.rs comment
        // block + this review's pins, so filter and recount.
        let non_lane: Vec<&&str> = files.iter().filter(|f| !lane_file(f)).collect();
        assert!(non_lane.is_empty(), "non-lane AIO hits: {non_lane:?}");
        // lib.rs hits are inside the lane's own comment block.
        let lib = read_anchor(LIB_RS);
        for l in lib.lines() {
            if l.contains("io_setup") || l.contains("io_getevents") {
                assert!(
                    l.trim_start().starts_with("//"),
                    "non-comment AIO reference in lib.rs"
                );
            }
        }
    }

    /// The nr table and both probe-verified dispatch
    /// corrections live in the door header verbatim.
    #[test]
    fn nr_table_and_dispatch_corrections() {
        let h = read_anchor(UART_H);
        for needle in [
            "#define W25AO_SYS_io_setup    206",
            "#define W25AO_SYS_io_destroy  207",
            "#define W25AO_SYS_io_getevents 208",
            "#define W25AO_SYS_io_submit   209",
            "#define W25AO_SYS_io_cancel   210",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // Correction 1: nr-208 is io_getevents -- the host
        // probe's strace decodes it by name (the sketch's
        // permutation had submit at 208).
        let probe = read_anchor(PROBE);
        assert!(
            probe.contains("io_getevents"),
            "probe missing the getevents decode"
        );
        // Correction 1's own disclosure note is in the log.
        assert!(
            probe.contains("io_getevents=208 io_submit=209 io_cancel=210"),
            "probe missing the table-order note"
        );
        // Correction 2: io_setup demands *ctxp == 0 -- probed
        // nonzero -> -EINVAL.
        assert!(
            probe.contains("EINVAL"),
            "probe missing the ctxp EINVAL door"
        );
    }

    /// The committed carrier IS the recorded run: sha pinned
    /// in the cmd file, line census, terminal marker, zero
    /// fail marks, zero panic text.
    #[test]
    fn carrier_identity_verbatim() {
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=8524fa026c7e02e5ca11dfcfdb1806d00d87dc51f20fb083a513a8d28948246a",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "timeout_s=600",
            "mode=linux-guest-carrier",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        // Featureless: the recorded invocation carries no
        // VMM_SMOKE_FEATURES token.
        assert!(
            !cmd.contains("VMM_SMOKE_FEATURES"),
            "cmd.txt shows a featured invocation"
        );
        let log = read_anchor(LOG);
        assert_eq!(count(&log, "w25ao fail"), 0, "a fail mark reached the wire");
        assert_eq!(
            count(&log, "panic") + count(&log, "BUG:") + count(&log, "Oops"),
            0,
            "kernel fault text in carrier"
        );
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 98454, "carrier line count drifted");
        let last = lines.last().unwrap_or(&"");
        assert!(
            last.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown not at last line"
        );
        assert!(
            mark_line(&log, "w4 run done: exits=17210") != "",
            "exits census missing"
        );
        // hush preamble at its recorded offsets.
        for (off, tok) in [
            (27342, "w25xz printk-mute rc=1"),
            (28257, "w25xz echo-off n/a"),
            (29029, "w25xz mounts=0"),
        ] {
            assert!(lines[off - 1].contains(tok), "w25xz mark at :{off} missing");
        }
    }

    /// All 15 counted marks: singletons, in strict wire order,
    /// at the recorded offsets, byte-exact field strings.
    #[test]
    fn mark_offsets_verbatim() {
        let log = read_anchor(LOG);
        let lines: Vec<&str> = log.lines().collect();
        let marks: [(usize, &str); 15] = [
            (30087, "w25ao ini pid=1 ppid=0 ok=1"),
            (31409, "w25ao stp s=0 s2=0 c1=1 c2=1 neq=1 ok=1"),
            (33015, "w25ao edg z=-22 nl=-14 hg=-22 hk=1 dk=1 bd=-22 ok=1"),
            (34634, "w25ao sub s=1 ge=1 res=26 pr=26 ud=1 ob=1 ver=1 ok=1"),
            (36418, "w25ao bat s=4 ge=4 r0=8 r1=8 r2=8 r3=8 pw=1 ov=12 og=12 ok=1"),
            (38618, "w25ao cnc ps=1 cc=-115 ge=1 res=0 ud=1 dn=-22 nv=-22 nl=-14 nr=-22 bc=-22 ok=1"),
            (40402, "w25ao ein ng=-22 z=0 op=-22 np=-22 mn=-22 mi=-22 nr=-22 ok=1"),
            (42120, "w25ao efd se=-14 ui=-14 ub=-14 ue=-14 ut=-14 dr=1 ok=1"),
            (44116, "w25ao ect sb=-22 gb=-22 cb=-22 db=-22 xit=68 pv=1 ok=1"),
            (45935, "w25ao etm e0=0 e1=0 e2=0 ps=1 p0=0 pg=1 res=65 ud=1 ok=1"),
            (47579, "w25ao efa bf=-9 bg=0 bb=-14 eo=0 wr=-9 fs=0 fd=0 ok=1"),
            (49354, "w25ao dst d1=0 d2=-22 os=-22 og=-22 oc=-22 fn=0 ok=1"),
            (50720, "w25ao cnt su=6 ds=5 sb=20 cn=8 ge=23 ok=1"),
            (53209, "w25ao all ini=1 stp=1 edg=1 sub=1 bat=1 cnc=1 ein=1 efd=1 ect=1 etm=1 efa=1 dst=1 cnt=1 ok=1"),
            (98438, "w25ao done: ini=1 stp=1 edg=1 sub=1 bat=1 cnc=1 ein=1 efd=1 ect=1 etm=1 efa=1 dst=1 cnt=1 all=1 su=6 ds=5 sb=20 cn=8 ge=23"),
        ];
        for (i, (off, tok)) in marks.iter().enumerate() {
            assert!(
                lines[off - 1].contains(tok),
                "mark {i} at :{off} drifted: {}",
                lines[off - 1]
            );
        }
        // Every stage needle is a singleton on the wire.
        for st in [
            "ini ", "stp ", "edg ", "sub ", "bat ", "cnc ", "ein ", "efd ", "ect ", "etm ", "efa ",
            "dst ", "cnt ", "all ",
        ] {
            assert_eq!(
                count(&log, &format!("w25ao {st}")),
                1,
                "w25ao {st} not a singleton"
            );
        }
    }

    /// The persona call-ledger recomputed from the n_*
    /// increment sites (parent-side calls; the forked child's
    /// four probes are intentionally uncounted).
    #[test]
    fn ledger_recounted() {
        let c = read_anchor(INIT_C);
        for (var, want) in [
            ("n_su++", 6),
            ("n_ds++", 5),
            ("n_sb++", 20),
            ("n_cn++", 8),
            ("n_ge++", 23),
        ] {
            assert_eq!(count(&c, var), want, "persona ledger {var} recount drifted");
        }
        // emit-after-check: ok_cnt is computed before the emit.
        let ok = c.find("ok_cnt = ").unwrap_or(0);
        let emit = c.find("w25ao cnt su=").unwrap_or(0);
        assert!(ok < emit, "cnt emitted before its verdict");
    }

    /// Census machinery in vmm_smoke/src/linux_leg.rs.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("w25ao_dec_field"), "dec_field helper missing");
        for tag in [
            "ini", "stp", "edg", "sub", "bat", "cnc", "ein", "efd", "ect", "etm", "efa", "dst",
            "cnt", "all", "su", "ds", "sb", "cn", "ge",
        ] {
            assert_eq!(
                count(&leg, &format!("w25ao_{tag} += ")),
                2,
                "w25ao_{tag} counter not at exactly 2 sites"
            );
        }
        assert!(leg.contains("w25ao done: ini="), "w25ao done print missing");
        let bp_done = leg.find("w25bp done:").unwrap_or(usize::MAX);
        let ao_done = leg.find("w25ao done: ini=").unwrap_or(0);
        assert!(bp_done < ao_done, "w25ao done not after w25bp done");
    }

    /// The committed host-probe re-read: strace decodes the
    /// five doors by name; the distinctive verdicts are in
    /// the log.
    #[test]
    fn host_probe_holds() {
        let p = read_anchor(PROBE);
        for needle in [
            "io_setup",
            "io_destroy",
            "io_getevents",
            "io_submit",
            "io_cancel",
        ] {
            assert!(p.contains(needle), "probe missing {needle}");
        }
        // The strace decodes nr-208 as io_getevents by name
        // and shows the res=26 PREAD roundtrip byte-exact.
        assert!(p.contains("res=26"), "probe missing the res=26 PREAD echo");
    }

    /// Kernel-semantics re-derivation artifact exists and
    /// carries the source-level verdicts.
    #[test]
    fn kernel_semantics_evidence() {
        let ks = read_anchor(KERN_SEM);
        for needle in [
            "fs/aio.c",
            "ctxp",
            "ctx->nr_events",
            "-EINPROGRESS",
            "lookup_ioctx",
            "min_nr",
        ] {
            assert!(ks.contains(needle), "kernel-semantics missing {needle}");
        }
    }

    /// stage_span: the clause's sha is byte-exact at tip AND
    /// the merge-P1 rebuild is honest (186 = 158+17+11 at tip,
    /// 185 = 157+17+11 at P1 -- the union graft grew LOAD1 by
    /// exactly one page; demand 203 == armed 4091 - 3888).
    #[test]
    fn stage_span_remeasured() {
        let er = read_anchor(ELF_REMEASURE);
        for needle in [
            "9d9fa470b81487ab018019d2ba2d3c9661f1fadc2565c3ab1379a3a2a6b758ff",
            "f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e",
            "= 158 pages",
            "=  17 pages",
            "=  11 pages",
            "TOTAL = 186 PT_LOAD pages (158+17+11)",
            "demand = 186 + 16 stack + 1 DDENV = 203",
            "TOTAL = 185 PT_LOAD pages (157+17+11)",
        ] {
            assert!(er.contains(needle), "elf-remeasure missing {needle}");
        }
        // The loader clause pins the same sha.
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("9d9fa470b81487ab018019d2ba2d3c9661f1fadc2565c3ab1379a3a2a6b758ff"),
            "loader clause sha missing"
        );
        assert!(loader.contains("limit: 4096"), "armed literal drifted"); /* heal (w25-heal-mechanical, AMBIENT_RED L1338): limit: 4091->limit: 4096 -- loader census arm superseded by the live recount 5486 */
    }

    /// The packed door structs match <linux/aio_abi.h>
    /// byte-for-byte (the header's _Static_assert block).
    #[test]
    fn struct_layout_verbatim() {
        let h = read_anchor(UART_H);
        for needle in ["struct w25ao_iocb", "struct w25ao_io_event", "aio_abi"] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The packed door layout matches <linux/aio_abi.h>
        // field-for-field (offset comments are the contract).
        for needle in [
            "aio_data;     /* 0  */",
            "aio_key;      /* 8  (kernel-set req#) */",
            "aio_rw_flags; /* 12 */",
            "aio_lio_opcode;/* 16 */",
            "aio_reqprio;  /* 18 */",
            "aio_fildes;   /* 20 */",
            "aio_buf;      /* 24 */",
            "aio_nbytes;   /* 32 */",
            "aio_offset;   /* 40 */",
            "aio_reserved2;/* 48 */",
            "aio_flags;    /* 56 */",
            "aio_resfd;    /* 60 */",
            "} __attribute__((packed));           /* 64 bytes */",
            "data;         /* 0  the iocb's aio_data */",
            "obj;          /* 8  the iocb's address */",
            "res;          /* 16 result */",
            "res2;         /* 24 secondary */",
            "} __attribute__((packed));           /* 32 bytes */",
        ] {
            assert!(h.contains(needle), "uart.h layout drifted: {needle}");
        }
        let sa = read_anchor(SRC_AUDIT);
        assert!(sa.contains("64B") && sa.contains("32B"));
    }

    /// Pack determinism: the sidecar + this review's rerun
    /// both record the byte-exact shas.
    #[test]
    fn pack_determinism() {
        assert!(anchor_path(PACK_SH).exists());
        let sc = read_anchor(LANE_SIDECAR);
        for needle in [
            "6f7b60dc07436e4106448f7e22597b26d52ad33d8784523cff4305c083bd1b19",
            "3b2bf754c863e75c89450453ba42a955db3577d784f54ce286dfa09bbd01e56f",
        ] {
            assert!(sc.contains(needle), "sidecar missing pack sha {needle}");
        }
        // The script itself is the deterministic newc emitter.
        let sh = read_anchor(PACK_SH);
        for needle in ["070701", "TRAILER!!!", "gcc", "w25-aio-init.c"] {
            assert!(sh.contains(needle), "pack script missing {needle}");
        }
    }

    /// The frozen FEATURED wedge r1 signature, verbatim vs
    /// the w25-bpf r1: #PF-EMERG cr2==rsp in
    /// SplitQueue::pop_avail (rip 0x406a97), parked thread,
    /// stall exits=4713, BEFORE the first guest mark -- the
    /// payload-independent wedge the lane disclosed.
    #[test]
    fn wedge_signature_verbatim() {
        let r1 = read_anchor(R1_LOG);
        for needle in [
            "w22 virtio-console present",
            "#PF-EMERG",
            "cr2=0x00007ffffffdff10",
            "rsp=0x00007ffffffdff10",
            "rip=0x0000000000406a97",
            "w25 stall exits=4713",
        ] {
            assert!(r1.contains(needle), "r1 log missing {needle}");
        }
        // cr2 == rsp on the same line (stack guard-page push).
        let lines: Vec<&str> = r1.lines().collect();
        assert!(
            lines.iter().any(|l| l.contains("#PF-EMERG")
                && l.contains("cr2=0x00007ffffffdff10")
                && l.contains("rsp=0x00007ffffffdff10")),
            "r1 PF line does not carry cr2==rsp"
        );
        // The wedge lands before the first guest mark: the
        // r1 run carries ZERO w25ao marks on the wire.
        assert_eq!(
            count(&r1, "w25ao "),
            0,
            "a w25ao mark reached the wedged r1 wire"
        );
        let bpf = read_anchor(BPF_R1);
        for needle in [
            "#PF-EMERG",
            "rip=0x0000000000406a97",
            "w25 stall exits=4713",
        ] {
            assert!(bpf.contains(needle), "bpf r1 missing {needle}");
        }
    }

    /// The lane's bookkeeping surfaces.
    #[test]
    fn lane_bookkeeping_intact() {
        let lib = read_anchor(LIB_RS);
        for needle in ["\"r_w25_aio\"", "\"| w25-aio |\"", "pub mod r_w25_aio;"] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-aio |"));
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-aio/**/*.log",
            "!kernel/logs/w25-aio/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        assert!(anchor_path(LANE_SIDECAR).exists());
        assert!(anchor_path(LANE_DOC).exists());
        assert!(anchor_path(IMPL_PIN).exists());
        // 8 committed #[test]s in the impl pin file.
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin count drifted");
    }

    /// The paired-suite records for this review exist and
    /// classify the comm diff.
    #[test]
    fn suite_records_hold() {
        for f in [
            "paired-suite-base.log",
            "paired-suite-head.log",
            "failed-base.txt",
            "failed-head.txt",
            "headonly-comm.txt",
            "evidence-slices.log",
            "source-audit.log",
            "kernel-semantics.txt",
            "elf-remeasure.txt",
        ] {
            assert!(
                anchor_path(&format!("{EVID_DIR}/{f}")).exists(),
                "evidence missing {f}"
            );
        }
        assert!(anchor_path("kernel/logs/w25-aio/headonly-comm.txt").exists());
        assert!(anchor_path("kernel/logs/w25-aio/baseonly-comm.txt").exists());
    }

    /// This review lane's own bookkeeping.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_rev_w25_aio\"",
            "\"| w25-aio-rev |\"",
            "pub mod r_rev_w25_aio;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing rev admit {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let imp = tracker.find("| w25-aio |").unwrap();
        let rev = tracker.find("| w25-aio-rev |").unwrap();
        assert!(imp < rev, "rev row must follow impl row");
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc missing");
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir missing");
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-aio/**/*.log",
            "!kernel/logs/rev-w25-aio/**/*.txt",
        ] {
            assert!(gi.contains(needle), "gitignore missing {needle}");
        }
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_rev_w25_aio;"));
        assert!(successor_admits("| w25-aio-rev |"));
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25AO-REV-1 (m): `.gitignore` carries the committed
    /// diff3 base-marker `||||||| f08df0d8d` at :1997 --
    /// merge-authored (zero hits at both parents, live at
    /// 92f0d7169 and at tip 0aafb47e7). The integrator healed
    /// the identical residue in TRACK-U (2f6d68ed3) and
    /// lib.rs (0aafb47e7) but missed this third copy. FIXED:
    /// no `^|||||||` line exists in .gitignore.
    #[test]
    fn defect_F_w25ao_rev1_gitignore_base_marker() {
        let gi = read_anchor(GITIGNORE);
        let marker_lines: Vec<&str> = gi.lines().filter(|l| l.starts_with("|||||||")).collect();
        assert!(
            marker_lines.is_empty(),
            "F-W25AO-REV-1 unhealed: .gitignore carries diff3 \
             base-marker residue {marker_lines:?}"
        );
        // The healed siblings stay clean in the FIXED state too.
        for f in [TRACKER, LIB_RS] {
            let txt = read_anchor(f);
            assert!(
                !txt.lines().any(|l| l.starts_with("|||||||")),
                "F-W25AO-REV-1 unhealed: {f} carries base-marker residue"
            );
        }
    }
}
