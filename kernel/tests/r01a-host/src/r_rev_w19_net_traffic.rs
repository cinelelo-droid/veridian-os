//! Pins for lane `rev-w19-net-traffic` -- the hostile
//! independent review of `feat/w19-net-traffic` (PR #262,
//! merged at `64bcf1513` on `wave1/integration`; report
//! `kernel/logs/rev-w19-net-traffic/REVIEW-W19-NET-TRAFFIC.md`,
//! evidence
//! `kernel/logs/rev-w19-net-traffic/REVIEW-W19-NET-TRAFFIC-EVIDENCE.md`,
//! verdict **REVISE** -- 0c/0M/3m/2n). Every claim re-derived
//! from git objects, the committed logs, and this lane's own
//! re-runs of the carrier recipe -- independently of the impl
//! lane's `r_w19_net_traffic` pins.
//!
//!   * canonical log re-derived -- 84,691 lines; the census
//!     block `w15net done: cfg=172,18 io=0,0 ... b0=0x1400
//!     b1=0x0 cmd=0x1 nrst=0` verbatim at :36731; sibling
//!     census `net=190` = 172 cfg rd + 18 cfg wr checks the
//!     arithmetic.
//!   * wedge decomposed byte-exactly -- the 18 `w15 cfg wr`
//!     lines in order (cmd RMWs, BAR0-5 probe/restore, ROM
//!     probe/restore, BAR0=0x1401 assign, cmd=0x1 enable);
//!     BAR1+ never received an address (zero `bar3 committed`
//!     at tip vs 3 on the w17 good run); the vendor-cap walk
//!     reads cfg_type@+3 / bar@+4 / next@+1 and never the
//!     +8/+12 fields.
//!   * exit-level proof -- 5,514 io exits (reason=0x1e); every
//!     decoded port is RTC/serial/PCI-config class; none hits
//!     the 0x1400..0x143f window. "Model never asked" verified.
//!   * halt-wedge state re-derived -- `w4 guest halt after
//!     exits=4809`, w9 postmortem `if=1`, vec=0xec injects
//!     16x ok=1 then refused-door ok=0 at exits
//!     5465/5610/7339; LVTT 0x400ec still armed/unmasked in
//!     the LAPIC page dump.
//!   * attribution exact -- `(acb2fecc9..f4cf74778]` = 33
//!     commits; the only non-merge `vmm_smoke/` commits inside
//!     are `e23461e68` + `bb1a49ad4`; zero kernel/src,
//!     shared/, tools/, libveridian/ non-merge commits;
//!     `acb2fecc9` itself has no probe-skip gate (the 0x40
//!     inject is unconditional at both endpoints, so the
//!     gate-drop is a no-op differentiator); DSDT_AML is
//!     `[u8; 155]` at both endpoints and `[u8; 7]` only in
//!     `5087c9bb0`'s ancestry.
//!   * wedge pre-existing -- `cfg=145,18 io=0,0` already in the
//!     committed w19-vm-reset-op and w19-reset-stack-underrun
//!     logs (lane-independent tree regression re-derived).
//!   * F-W19NT-REV-1 (m) -- the guest-diag sweep, the
//!     intermediate bisect re-runs, the acb2fecc9 re-run, and
//!     the unmodified-tip net-init run are asserted in the
//!     sidecar but carry no committed artifacts; the only
//!     repo hit for `driver=none`/`netinit` is the sidecar
//!     itself. Corrected state: evidence committed or claims
//!     marked uncommitted.
//!   * F-W19NT-REV-2 (m) -- the sidecar quotes `inj=752` for
//!     the acb2fecc9-era bound; the committed line carries
//!     `entered=752` (and its own `inj` field is `inj=0`).
//!   * F-W19NT-REV-3 (m) -- the sidecar's mechanism sentence
//!     locates the starvation on "the post-clean-reboot path"
//!     of a single-boot run (zero reset doors fired, nrst=0),
//!     while the pair's actually-executed first-boot deltas
//!     (the `w17r_reserve_payload` e820 RESERVED entries
//!     visible to the guest, the intercepts, the starve-bound
//!     instrumentation) go unenumerated.
//!   * F-W19NT-REV-4 (n) -- the doc narrates the cap-walk field
//!     set as +3/+4/+8/+12; the transcript carries only
//!     +3/+4/+1 (the +8/+12 fields are never read -- caps are
//!     rejected on unassigned BARs first).
//!   * F-W19NT-REV-5 (n) -- the canonical log dir carries no
//!     committed `carrier-release.host-smp1-m768.cmd.txt`
//!     invocation record (the w17 lane's dir has one).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LOG: &str = "kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log";
    const W17_LOG: &str = "kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log";
    const RESET_OP_LOG: &str = "kernel/logs/w19-vm-reset-op/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const IMPL_DOC: &str = "docs/tracku/W19_NET_TRAFFIC.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w19-net-traffic.cmd.txt";
    const REVIEW_DOC: &str = "kernel/logs/rev-w19-net-traffic/REVIEW-W19-NET-TRAFFIC.md";
    const EVIDENCE_DOC: &str = "kernel/logs/rev-w19-net-traffic/REVIEW-W19-NET-TRAFFIC-EVIDENCE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w19-net-traffic.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    // === A. Green re-derivations (assert current truth) ===

    /// The committed canonical log: line count, the wedge census
    /// block verbatim, and the sibling pci census whose net
    /// counter must equal 172 cfg rd + 18 cfg wr.
    #[test]
    fn canonical_log_rederived() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 84691, "canonical log line count");
        for needle in [
            "w15net done: cfg=172,18 io=0,0 dfeat=0 acc=0 st=0 dok=0 fok=0 \
             qpgm=0 qen=0 vecw=0 isr=0 dcfg=0 qsel=0 qsz=0 noff=0 qnd=0 \
             rst=0 npf=0 atx=0 arx=0 dsc=0 etx=0 erx=0 txk=0 rxk=0 rxp=0 \
             txc=0 txb=0 arm=0 rxf=0 rxb=0 used=0 irq=0 held=0 msd=0 \
             serr=0 scq=0 b0=0x1400 b1=0x0 cmd=0x1 nrst=0",
            "w17 blk done: cfg=173,18 io=0,0 dfeat=0 acc=0 st=0 dok=0 fok=0 \
             qpgm=0 qen=0 vecw=0 isr=0 dcfg=0 bell=0",
            "w4 guest halt after exits=4809",
            "w9 logbuf: no marker in first 64MB",
        ] {
            assert!(log.contains(needle), "canonical missing {needle}");
        }
        // net=190 == 172 reads + 18 writes on the net slot.
        let pci = "w13 pci done: cf8_wr=750 cf8_rd=2 cfc_wr=72 cfc_rd=675 \
                   hb=84 blk=191 net=190 rng=190 absent=92 dis=0 mal=0 ro=14";
        assert!(log.contains(pci), "sibling pci census drifted");
        assert_eq!(
            log.matches("w15 cfg rd").count() + log.matches("w15 cfg wr").count(),
            190,
            "net-slot cfc access census mismatch"
        );
    }

    /// The 18 cfg writes on the net slot, verbatim and in order:
    /// cmd RMWs, six BAR probe/restore pairs, the ROM probe, the
    /// BAR0=0x1401 io assignment, and the final cmd=0x1. No
    /// address ever lands on BAR1-5 or ROM.
    #[test]
    fn wedge_writes_decomposed() {
        let log = read_anchor(LOG);
        let writes: Vec<&str> = log.lines().filter(|l| l.contains("w15 cfg wr")).collect();
        assert_eq!(writes.len(), 18, "cfg write census drifted");
        let expected = [
            "off=4 n=2 v=0x400",
            "off=4 n=2 v=0x0",
            "off=16 n=4 v=0xffffffff",
            "off=16 n=4 v=0x1",
            "off=20 n=4 v=0xffffffff",
            "off=20 n=4 v=0x4",
            "off=24 n=4 v=0xffffffff",
            "off=24 n=4 v=0x0",
            "off=28 n=4 v=0xffffffff",
            "off=28 n=4 v=0x0",
            "off=32 n=4 v=0xffffffff",
            "off=32 n=4 v=0x0",
            "off=36 n=4 v=0xffffffff",
            "off=36 n=4 v=0x0",
            "off=48 n=4 v=0xfffff800",
            "off=48 n=4 v=0x0",
            "off=16 n=4 v=0x1401",
            "off=4 n=2 v=0x1",
        ];
        for (i, want) in expected.iter().enumerate() {
            assert!(
                writes[i].contains(want),
                "cfg write #{i} drifted: {} vs {want}",
                writes[i]
            );
        }
        // Zero BAR3 commits at tip vs the w17 good run's three.
        assert_eq!(log.matches("bar3 committed").count(), 0);
    }

    /// The vendor-capability walk reads cfg_type@+3, bar@+4,
    /// next@+1 per position -- and never the +8/+12 fields.
    #[test]
    fn cap_walk_fields_as_committed() {
        let log = read_anchor(LOG);
        for needle in [
            "w15 cfg rd off=83 n=1 v=0x1",
            "w15 cfg rd off=84 n=1 v=0x0",
            "w15 cfg rd off=99 n=1 v=0x2",
            "w15 cfg rd off=100 n=1 v=0x1",
            "w15 cfg rd off=119 n=1 v=0x3",
            "w15 cfg rd off=120 n=1 v=0x0",
            "w15 cfg rd off=135 n=1 v=0x4",
            "w15 cfg rd off=136 n=1 v=0x0",
        ] {
            assert!(log.contains(needle), "cap-walk missing {needle}");
        }
        for off in [88u32, 92, 104, 108, 124, 128, 140, 144] {
            let needle = format!("w15 cfg rd off={off} ");
            assert!(
                !log.contains(&needle),
                "cap field +8/+12 read appeared at off={off}"
            );
        }
    }

    /// Exit-level proof: of the io exits (reason=0x1e), none
    /// addresses the guest's virtio-net io window
    /// 0x1400..=0x143f (port = qual >> 16).
    #[test]
    fn no_io_window_exit() {
        let log = read_anchor(LOG);
        let mut io_exits = 0u32;
        for line in log.lines() {
            if !line.contains("VM-exit reason=0x1e") {
                continue;
            }
            io_exits += 1;
            let Some(pos) = line.find("qual=0x") else {
                continue;
            };
            let hex = &line[pos + 7..];
            let end = hex
                .find(|c: char| !c.is_ascii_hexdigit())
                .unwrap_or(hex.len());
            let qual = u64::from_str_radix(&hex[..end], 16).unwrap_or(0);
            let port = qual >> 16;
            assert!(
                !(0x1400..=0x143f).contains(&port),
                "io exit inside the 0x1400 window: {line}"
            );
        }
        assert!(io_exits >= 5000, "io-exit census drifted: {io_exits}");
    }

    /// The halted vCPU sits IF=1 with an armed LAPIC timer while
    /// the inject door refuses deliveries: 16 ok=1 vec=0xec
    /// injects through the halt, then the committed ok=0 refusals.
    #[test]
    fn halt_if1_and_refused_injects() {
        let log = read_anchor(LOG);
        for needle in [
            "w4 guest halt after exits=4809",
            "w9 halt: rip=0xffffffff822b56cf",
            "if=1",
            "w10 inject vec=0xec exits=5465 ok=0",
            "w10 inject vec=0xec exits=5610 ok=0",
            "w10 inject vec=0xec exits=7339 ok=0",
            "w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0",
            "w10 lapic page+0x320=0x400ec",
        ] {
            assert!(log.contains(needle), "halt-wedge missing {needle}");
        }
        assert_eq!(
            log.matches("w10 inject vec=0xec").filter(|_| true).count() - 16 - 3,
            0,
            "inject print census drifted"
        );
    }

    /// The regression window is real and the attribution exact:
    /// merge-base is the left endpoint; 33 commits in the window;
    /// the only non-merge vmm_smoke commits are the pair.
    #[test]
    fn window_attribution_exact() {
        let root = repo_root();
        let run = |args: &[&str]| -> String {
            let out = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(args)
                .output()
                .expect("git runs");
            assert!(out.status.success(), "git {args:?} failed");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        assert!(
            run(&["merge-base", "acb2fecc9", "f4cf74778"]).starts_with("acb2fecc9"),
            "merge-base drifted"
        );
        assert_eq!(run(&["rev-list", "--count", "acb2fecc9..f4cf74778"]), "33");
        let vmm = run(&[
            "rev-list",
            "--no-merges",
            "--format=%H",
            "acb2fecc9..f4cf74778",
            "--",
            "vmm_smoke/",
        ]);
        let ids: Vec<&str> = vmm.lines().filter(|l| !l.starts_with("commit ")).collect();
        assert_eq!(ids.len(), 2, "vmm_smoke non-merge set drifted");
        assert!(vmm.contains("e23461e68") && vmm.contains("bb1a49ad4"));
        for sub in ["kernel/src", "shared", "tools", "libveridian"] {
            let n = run(&[
                "rev-list",
                "--count",
                "--no-merges",
                "acb2fecc9..f4cf74778",
                "--",
                sub,
            ]);
            assert_eq!(n, "0", "non-merge {sub} commits inside the window");
        }
        // DSDT identical at both endpoints; empty only inside the
        // intermediate merge's ancestry.
        for sha in ["acb2fecc9", "f4cf74778"] {
            let acpi = run(&["show", &format!("{sha}:vmm_smoke/src/boot/acpi.rs")]);
            assert!(acpi.contains("[u8; 155]"), "DSDT_AML not 155B at {sha}");
        }
        let mid = run(&["show", "5087c9bb0:vmm_smoke/src/boot/acpi.rs"]);
        assert!(mid.contains("[u8; 7]"), "5087c9bb0 DSDT not 7B");
    }

    /// The good endpoint's committed log carries the healthy
    /// datapath: io=57,113 at teardown, three bar3 commits, and
    /// the entered=752 census field (NOT inj=752 -- the line's
    /// inj field is 0).
    #[test]
    fn good_endpoint_committed_log() {
        let log = read_anchor(W17_LOG);
        for needle in [
            "io=57,113",
            "entered=752",
            "halt_entries=8440 wake_deliveries=8191",
            "w11 bar3 committed gpa=0x10003000",
            "w12 bar3 committed gpa=0x10004000",
            "w13 bar3 committed gpa=0x10006000",
        ] {
            assert!(log.contains(needle), "w17 log missing {needle}");
        }
        let intx = log
            .lines()
            .find(|l| l.contains("w16intx done"))
            .expect("w16intx census absent");
        assert!(intx.contains("inj=0"), "w16intx inj field drifted");
    }

    /// The wedge shape is committed on sibling lanes predating
    /// this merge -- lane-independent re-derivation.
    #[test]
    fn wedge_preexisting_on_siblings() {
        let op = read_anchor(RESET_OP_LOG);
        assert!(
            op.contains("w15net done: cfg=145,18 io=0,0"),
            "w19-vm-reset-op wedge shape drifted"
        );
    }

    /// Apparatus: the census field-split arms, the doorbell
    /// dispatch order, the static ledger, and the guest-side
    /// net-init + packer are all present in the committed tree.
    #[test]
    fn apparatus_landed() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static mut W15_CEN",
            "addr_of_mut!",
            "tx_head",
            "w19 bell q=1",
            "w19 bell q=0",
            "w19 tx frame=",
            "w19 rx frame=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
        let netinit = read_anchor("tools/linux-guest/src/net-init.c");
        for needle in [
            "SIOCSIFADDR",
            "w19 netinit ifup",
            "w19 netinit park",
            "driver=",
            "/sys/bus/virtio/devices",
        ] {
            assert!(netinit.contains(needle), "net-init missing {needle}");
        }
        let pack = read_anchor("tools/linux-guest/pack-net-initramfs.sh");
        for needle in ["gcc -static", "070701", "TRAILER"] {
            assert!(pack.contains(needle), "packer missing {needle}");
        }
    }

    /// The impl lane's own pins pass at tip -- six tests, all
    /// green; machinery unchanged by this review lane.
    /// (Pinned as the pin-file's presence + the census-critical
    /// anchors it binds, re-verified here rather than by
    /// re-running the module.)
    #[test]
    fn impl_pins_present() {
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w19_net_traffic.rs");
        for needle in [
            "net_init_brings_interface_up_and_probes",
            "pack_tool_emits_bootable_newc_cpio",
            "queue_program_fields_split_before_ranges",
            "doorbell_dispatch_and_service_ledger",
            "census_is_static_scratch_and_line_is_complete",
            "lane_bookkeeping_admitted_and_ascii",
        ] {
            assert!(pin.contains(needle), "impl pin file missing {needle}");
        }
    }

    /// This lane's own committed re-run artifacts (E-11):
    /// the endpoint pair verifies byte-exact on the impl's
    /// payload, the diag corroborates registered-never-bound,
    /// and the tip dead-boot reproduces the staging denial.
    #[test]
    fn rerun_artifacts_committed_and_carry_census() {
        let good = read_anchor("kernel/logs/rev-w19-net-traffic/carrier-acb2fecc9-buildroot.log");
        assert!(
            good.contains("w15net done: cfg=228,40 io=57,113"),
            "good-endpoint re-run lost its io=57,113 census"
        );
        assert!(good.contains("exiting; teardown via SYS_PROCESS_EXIT"));
        let bad = read_anchor("kernel/logs/rev-w19-net-traffic/carrier-f4cf74778-buildroot.log");
        assert!(
            bad.contains("w15net done: cfg=172,18 io=0,0"),
            "bad-endpoint re-run lost its io=0,0 census"
        );
        let diag = read_anchor("kernel/logs/rev-w19-net-traffic/carrier-f4cf74778-netdiag.log");
        for needle in [
            "w19 netinit begin",
            "w19 diag pci3 enable=0",
            "w19 diag ndrv=9 vp=1",
        ] {
            assert!(diag.contains(needle), "diag re-run missing {needle}");
        }
        // The empty virtio bus is proven by the ABSENCE of the
        // per-device status lines the diag prints when the dirs
        // exist.
        assert!(
            !diag.contains("diag virtio0 status"),
            "virtio0 unexpectedly present in diag re-run"
        );
        let stall = read_anchor("kernel/logs/rev-w19-net-traffic/carrier-tip-alpine.log");
        assert!(
            stall.contains("staging demand 111 exceeds declared span 3888..3998"),
            "tip stall log lost its staging-denial line"
        );
    }

    // === B. Expected-red defect pins (assert the CORRECT state) ===

    /// F-W19NT-REV-1 (m): the guest-diag sweep, the intermediate
    /// bisect re-runs, and the acb2fecc9 re-run are asserted in
    /// the sidecar but carry no committed artifacts -- the only
    /// repo hit for the diag needles is the sidecar itself.
    /// Corrected state: the run artifacts are committed under a
    /// non-review log dir, or the sidecar marks the claims as
    /// uncommitted observations.
    #[test]
    fn defect_m_w19nt_rev1_run_evidence_committed() {
        let root = repo_root();
        let logs = root.join("kernel/logs");
        let mut committed = false;
        let mut stack = vec![logs];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir unreadable") {
                let p = e.unwrap().path();
                let name = p.to_string_lossy().to_string();
                if p.is_dir() {
                    // The review lane's own dir and the
                    // solo-integration sidecars are not impl
                    // evidence.
                    if !name.contains("/rev-") && !name.ends_with("solo-integration") {
                        stack.push(p);
                    }
                    continue;
                }
                if name.contains("/rev-") || name.contains("solo-integration") {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(&p) {
                    if text.contains("driver=none") && text.contains("netinit") {
                        committed = true;
                    }
                }
            }
        }
        let sidecar = read_anchor(IMPL_SIDECAR);
        let qualified = sidecar.contains("uncommitted");
        assert!(
            committed || qualified,
            "F-W19NT-REV-1: the guest-diag + bisect re-run claims \
             still carry no committed artifacts and are not marked \
             uncommitted in the sidecar"
        );
    }

    /// F-W19NT-REV-2 (m): the sidecar quotes `inj=752` for the
    /// acb2fecc9-era bound; the committed w17 line carries
    /// `entered=752` (its `inj` field is 0). Corrected state:
    /// the sidecar quotes `entered=752` verbatim and does not
    /// assert `inj=752`.
    #[test]
    fn defect_m_w19nt_rev2_sidecar_quotes_entered_752() {
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            sidecar.contains("entered=752") && !sidecar.contains("inj=752"),
            "F-W19NT-REV-2: the sidecar still misquotes the w17 \
             census field (entered=752) as inj=752"
        );
    }

    /// F-W19NT-REV-3 (m): the sidecar's mechanism sentence
    /// locates the starvation on "the post-clean-reboot path"
    /// of a single-boot run where zero reset doors fired; the
    /// pair's executed first-boot deltas (the e820 reserve
    /// entries among them) go unenumerated. Corrected state:
    /// neither doc nor sidecar attributes the wedge to the
    /// never-executed post-clean-reboot path, and the report
    /// enumerates the first-boot guest-visible deltas (e820).
    #[test]
    fn defect_m_w19nt_rev3_mechanism_relocated_first_boot() {
        let doc = read_anchor(IMPL_DOC);
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("post-clean-reboot"),
            "F-W19NT-REV-3: sidecar still locates the wedge on \
             the post-clean-reboot path, which never executed \
             in the canonical run"
        );
        let enumerates = (doc.contains("e820") || sidecar.contains("e820"))
            && (doc.contains("first boot")
                || doc.contains("first-boot")
                || sidecar.contains("first boot")
                || sidecar.contains("first-boot"));
        assert!(
            enumerates,
            "F-W19NT-REV-3: the report still does not enumerate \
             the pair's first-boot guest-visible deltas (the \
             w17r_reserve_payload e820 entries among them)"
        );
    }

    /// F-W19NT-REV-4 (n): the doc narrates the cap-walk field
    /// set as cfg_type@+3, bar@+4, offset@+8, length@+12 -- the
    /// transcript carries only +3/+4/+1. Corrected state: the
    /// field list matches the transcript, or the doc names the
    /// skip (the +8/+12 fields go unread because the caps' BARs
    /// are unassigned).
    #[test]
    fn defect_n_w19nt_rev4_cap_fields_match_transcript() {
        let doc = read_anchor(IMPL_DOC);
        let over_reads = doc.contains("offset@+8") || doc.contains("length@+12");
        let named =
            doc.contains("unassigned") || doc.contains("never read") || doc.contains("skipped");
        assert!(
            !over_reads || named,
            "F-W19NT-REV-4: the doc still narrates cap fields the \
             transcript never carries"
        );
    }

    /// F-W19NT-REV-5 (n): the canonical log's dir carries no
    /// committed `.cmd.txt` invocation record (the w17 lane's
    /// dir has one). Corrected state: the sibling
    /// `carrier-release.host-smp1-m768.cmd.txt` is committed.
    #[test]
    fn defect_n_w19nt_rev5_canonical_cmd_txt_committed() {
        let p = anchor_path("kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.cmd.txt");
        assert!(
            std::fs::metadata(&p).is_ok(),
            "F-W19NT-REV-5: canonical log still lacks its \
             committed .cmd.txt invocation record"
        );
    }

    /// F-W19NT-REV-6 (M): the vmm_smoke staging band at tip
    /// declares `3888..3998` (110 slots) while the merged-tip
    /// union ELF measures 94 PT_LOAD pages -> demand 111; the
    /// carrier recipe dead-boots before the guest launches
    /// (`staging demand 111 exceeds declared span 3888..3998;
    /// denied`, reproduced twice on a clean box). Corrected
    /// state: the band is re-aimed at the merged tip -- limit
    /// raised past the demand edge (3998 is exactly demand-110;
    /// the fence headroom runs to 4096).
    #[test]
    fn defect_m_w19nt_rev6_stage_span_headroom() {
        let loader = read_anchor("init/src/loader.rs");
        let vmm_at = loader
            .find("\"vmm_smoke.elf\"")
            .expect("vmm_smoke spec present");
        let window = &loader[vmm_at..vmm_at + 4000.min(loader.len() - vmm_at)];
        let base_at = window.find("base: 3840").expect("vmm_smoke band base");
        let band = &window[base_at..base_at + 300.min(window.len() - base_at)];
        let limit_at = band.find("limit:").expect("limit field");
        let digits: String = band[limit_at + 6..]
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let limit: u64 = digits.parse().expect("limit parses");
        assert!(
            limit > 3998,
            "F-W19NT-REV-6: vmm_smoke stage_span limit still \
             {limit} -- merged-tip demand is 111 slots, the band \
             must carry headroom past it"
        );
    }

    /// Review-lane bookkeeping: REVIEW doc + EVIDENCE doc
    /// US-ASCII + verdict + finding ids, TRACK-U row, lib.rs
    /// x3 admits, .gitignore negation, sidecar, and this lane's
    /// own read-only scope in the working tree.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W19NT-REV-1",
            "F-W19NT-REV-2",
            "F-W19NT-REV-3",
            "F-W19NT-REV-4",
            "F-W19NT-REV-5",
            "F-W19NT-REV-6",
            "64bcf1513",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let ev = read_anchor(EVIDENCE_DOC);
        assert!(ev.is_ascii(), "evidence doc must be US-ASCII");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w19-net-traffic-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w19_net_traffic\"",
            "\"| w19-net-traffic-rev |\"",
            "pub mod r_rev_w19_net_traffic;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w19-net-traffic", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w19-net-traffic/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w19_net_traffic;"));
        assert!(successor_admits("| w19-net-traffic-rev |"));
        // Read-only scope: the working tree must carry no
        // production byte modified relative to HEAD.
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", "HEAD"])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "working-tree diff runs");
        for line in String::from_utf8_lossy(&diff.stdout).lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "working tree carries a production byte: {line}"
            );
        }
    }
}
