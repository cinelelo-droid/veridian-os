//! Lane `w24-init-progress`: host pins for the re-derived init
//! frontier on the merged tip (w24-guest-tick landed @f0dd1563e) --
//! evidence carried verbatim in
//! `kernel/logs/w24-init-progress/carrier-release.host-smp1-m768.log`.
//!
//! The two tick-bound wedges are dead on the merged tree: the staged
//! serial feed now drains END TO END (`w20 done: script=52/52`,
//! `w17r done: script=90/90`, `rx_delivered=583`, park-bound gate terms
//! `wire=0 dr=0 claimed=1` -- the old freeze was `script=28/52` with
//! `w17r reqs=0`), and the guest runs its whole init persona -- mount
//! fs, banner, `tickprobe` (`verdict jiffies=advancing
//! sleeps=waking` off 25,315 real TSC-deadline fires), `rngprobe`
//! (hwrng bound, 64 real bytes read), `pfprobe`, `conprobe`, then
//! `exec /bin/sh` (pid 1 = sh). The NEW honest bound is the post-exec
//! session: staged commands execute (dd + od spawned, dd's 16 KiB
//! sector-0 readahead bio serviced `status=0`, its used entry
//! guest-visible `um=2`, MSI 0x25 committed `ok=1`) yet the guest's
//! COM1 output is silent after `conprobe done` and dd's completion
//! never retires -- `st=0x102` dd, dead-park at 2048 polls, LAPIC
//! `pend=0x0 irr=0x0`. Both consumer legs live inside the guest; the
//! lane adds bound-side diagnostics only (`w15 park uart:` gate-term
//! dump + the `w21 blk ring` view re-used at the bound), zero
//! kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_INIT_PROGRESS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-init-progress.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-init-progress/carrier-release.host-smp1-m768.log";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Parse `key=value` from a census line (first comma element
    /// of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay
    /// line's payload concatenated -- markers pinned as ordered
    /// subsequences (the shared UART interleaves writers
    /// mid-line, the rng lane's convention).
    fn com1_stream(log: &str) -> String {
        let mut out = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                out.push_str(&l[i + 8..]);
                out.push('\n');
            }
        }
        out
    }

    /// `needle` appears in `hay` as an ordered subsequence.
    fn subseq_of(hay: &str, needle: &str) -> bool {
        let mut pos = 0usize;
        'outer: for c in needle.chars() {
            for h in hay[pos..].chars() {
                pos += h.len_utf8();
                if h == c {
                    continue 'outer;
                }
            }
            return false;
        }
        true
    }

    // --- A. the bound-side diagnostics are wired ---

    /// `w15 park uart:` -- at the park bound the leg prints the
    /// feed gate's five terms (IER, rdai_hold, wire, DR, over,
    /// edges, claimed), and the uart model carries the new
    /// getters it reads.
    #[test]
    fn park_uart_diag_wired() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "print(\"[vmm_smoke] w15 park uart: ier=0x\");",
            "park.uart_rx.ier()",
            "park.uart_rx.rdai_hold()",
            "park.uart_rx.wire_pending()",
            "park.uart_rx.rbr_full()",
            "park.uart_rx.overruns()",
            "park.uart_rx.irq_edges()",
            "park.uart_rx.rx_claimed()",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        let uart = read_anchor(UART_RS);
        for needle in [
            "pub fn ier(&self) -> u8",
            "pub fn rdai_hold(&self) -> u64",
            "pub fn rbr_full(&self) -> bool",
        ] {
            assert!(uart.contains(needle), "uart16550 missing {needle}");
        }
    }

    /// `w21_blk_ring_dump` -- the cf9-reset ring print factored out
    /// of the empty-stretch site and re-asked at the park bound, so
    /// the last svc's publish is checked against guest memory.
    #[test]
    fn blk_ring_dump_at_bound_wired() {
        let leg = read_anchor(LEG_RS);
        let legf = flat(&leg);
        for needle in [
            "fnw21_blk_ring_dump(dev:&blk::VirtioBlk,mem:&mutGuestMem)",
            "ifcen.empty%4096==0{w21_blk_ring_dump(dev,&mutmem);}",
            "letmutring_mem=GuestMem::new(ring_mem);w21_blk_ring_dump(&w11_blk,&mutring_mem);",
        ] {
            assert!(legf.contains(needle), "linux_leg missing {needle}");
        }
        // The bound-site call comes after the park-uart dump and
        // before the task census.
        let pu = leg.find("w15 park uart: ier=").expect("uart dump site");
        let bk = leg
            .rfind("w21_blk_ring_dump(&w11_blk")
            .expect("bound ring call site");
        let tc = leg[pu..]
            .find("w16_task_census(&gmap, vcpu_cptr)")
            .map(|i| pu + i)
            .expect("census site");
        assert!(pu < bk && bk < tc, "bound dump ordering broken");
    }

    /// The canonical cmdline carries all four probe gates -- this
    /// lane's evidence run is the canonical carrier, not a probe
    /// subset.
    #[test]
    fn cmdline_probes_intact() {
        let leg = flat(&read_anchor(LEG_RS));
        assert!(
            leg.contains("pfprobeconprobeloglevel=3nohz=offreboot=trngprobetickprobe"),
            "canonical cmdline lost a probe token"
        );
        assert!(
            !leg.contains("rodata=offloglevel=3"),
            "companion noprobes cmdline leaked into the final tree"
        );
    }

    // --- B. the committed carrier log ---

    /// FIXED: the staged feed drains end to end. The old bound
    /// froze the w20 script at 28/52 and typed zero w17 bytes;
    /// the merged-tip run lands `script=52/52`, `script=90/90`,
    /// `rx_delivered=583`, and the park-bound gate terms say the
    /// wire is EMPTY and the receiver was claimed -- the feed is
    /// no longer the frontier.
    #[test]
    fn carrier_feed_drains_end_to_end() {
        assert!(anchor_path(CARRIER_LOG).exists(), "carrier log missing");
        let log = read_anchor(CARRIER_LOG);
        let w20 = last_census(&log, "w20 done:");
        assert!(!w20.is_empty(), "w20 done census missing");
        assert!(
            w20.contains("script=52/52"),
            "w20 script did not fully drain: {w20}"
        );
        let w17 = last_census(&log, "w17r done:");
        assert!(!w17.is_empty(), "w17r done census missing");
        assert!(
            w17.contains("script=90/90"),
            "w17 reboot script did not fully drain: {w17}"
        );
        let rx = last_census(&log, "w13 done: rx_delivered=");
        assert!(!rx.is_empty(), "w13 rx census missing");
        assert_eq!(field(rx, "rx_delivered="), 583, "rx_delivered drifted");
        assert_eq!(field(rx, "oe="), 0, "uart overruns returned");
        // The gate terms at the bound -- verbatim:
        let uart = last_census(&log, "w15 park uart:");
        assert!(!uart.is_empty(), "park uart dump missing");
        for needle in ["wire=0", "dr=0", "claimed=1", "over=0"] {
            assert!(uart.contains(needle), "park uart missing {needle}: {uart}");
        }
    }

    /// FIXED: init runs its whole scripted persona -- every probe
    /// gate fires in order and the interactive shell execs. Guest
    /// bytes ride the interleaved COM1 stream; pinned as ordered
    /// subsequences plus the contiguous probe boundary lines.
    #[test]
    fn carrier_init_persona_completes() {
        let log = read_anchor(CARRIER_LOG);
        let com1 = com1_stream(&log);
        for needle in [
            "[tickprobe] begin",
            "[tickprobe] j0=",
            "[tickprobe] nsleep rc=0 dt_ms=",
            "[tickprobe] poll rc=0 dt_ms=",
            "[tickprobe] verdict jiffies=advancing sleeps=waking",
            "[tickprobe] done",
            "veridian-ldd guest: w19 rngprobe begin",
            "[rngprobe] pci 00:04.0",
            "[rngprobe] dd rc=",
            "veridian-ldd guest: w19 rngprobe end",
            "w16 pfprobe",
            "w21 conprobe begin",
            "w21 conprobe done",
            "/init reached",
        ] {
            assert!(subseq_of(&com1, needle), "com1 stream missing {needle}");
        }
        // The hwrng read itself -- 64 bytes of entropy returned.
        assert!(subseq_of(&com1, "bytes=64"), "hwrng 64-byte read missing");
        // The shell is pid 1 and alive at teardown.
        let sh = last_census(&log, "w16 task pid=1 ");
        assert!(sh.contains("comm=0x6873"), "pid 1 is not sh: {sh}");
    }

    /// FIXED: the staged commands execute inside the shell -- the
    /// w14 dd|od pipeline spawns as tasks and dd's bio posts to the
    /// blk req ring, is serviced status=0, and publishes its
    /// completion guest-side.
    #[test]
    fn carrier_staged_commands_execute() {
        let log = read_anchor(CARRIER_LOG);
        // dd (0x6464) + od (0x646f) tasks exist post-feed.
        let dd = last_census(&log, "comm=0x6464");
        let od = last_census(&log, "comm=0x646f");
        assert!(dd.contains("w16 task"), "dd task missing: {dd}");
        assert!(od.contains("w16 task"), "od task missing: {od}");
        // dd's bio serviced clean + its MSI committed.
        for needle in [
            "w11 svc type=0 sector=0x0 bytes=16384 status=0",
            "w14 irq inject addr=0xfee00000 data=0x25",
            "w10 inject vec=0x25",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        let inj = last_census(&log, "w10 inject vec=0x25");
        assert!(inj.contains("ok=1"), "blk MSI commit refused: {inj}");
        // Both chains posted and serviced.
        let blk = last_census(&log, "w14 done: q_live=");
        assert!(blk.contains("chains=2"), "blk chains drifted: {blk}");
        assert_eq!(field(blk, "ok="), 2, "blk svc ok count drifted");
        assert_eq!(field(blk, "ioerr="), 0, "blk ioerr appeared");
    }

    /// The NEW bound, named verbatim: the used ring is published
    /// guest-visible (`um=2`) yet dd never retires (st=0x102), the
    /// LAPIC holds nothing pending (`pend=0x0 irr=0x0x0`), the feed
    /// is empty (`wire=0`), and the park bound fires on polls.
    /// `script=` progress is feed-side; the bound sits in the
    /// guest's completion path, not in the model's.
    #[test]
    fn carrier_new_bound_named() {
        let log = read_anchor(CARRIER_LOG);
        let bound = last_census(&log, "w15 park bound:");
        assert!(!bound.is_empty(), "park bound missing");
        assert!(
            bound.contains("2048 polls without a deliverable vector"),
            "bound text drifted: {bound}"
        );
        let ring = last_census(&log, "w21 blk ring ai=2");
        assert!(!ring.is_empty(), "bound ring dump missing");
        for needle in ["last=2", "used=2", "um=2", "md=0x25", "ma=0xfee00000"] {
            assert!(ring.contains(needle), "ring dump missing {needle}: {ring}");
        }
        let dd = last_census(&log, "comm=0x6464");
        assert!(dd.contains("st=0x102"), "dd not in D-state: {dd}");
        let rte = last_census(&log, "w23 rte:");
        assert!(
            rte.contains("pend=0x0x0") && rte.contains("irr=0x0x0"),
            "lapic pending drifted: {rte}"
        );
        // Tick machinery stayed real throughout -- the bound is
        // not a no-jiffies wedge.
        let w23 = last_census(&log, "w23 done:");
        assert!(field(w23, "fires=") >= 1, "no real fires counted");
        assert_eq!(field(w23, "vec30="), 0, "vec30 fabrication returned");
        assert_eq!(field(w23, "wake="), 0, "fabricated wakes returned");
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
    }

    /// The silent leg: after `w21 conprobe done` the COM1 stream is
    /// silent -- the staged commands run (proven above) yet none of
    /// their echo/output markers appears. Pins the absence honestly:
    /// no w13-rx / w14-probe / w20-alive / w17-reboot literals in
    /// the post-conprobe stream.
    #[test]
    fn carrier_post_exec_output_silent() {
        let log = read_anchor(CARRIER_LOG);
        let com1 = com1_stream(&log);
        let idx = com1.rfind("w21 conprobe done").expect("conprobe done");
        let tail = &com1[idx + "w21 conprobe done".len()..];
        for banned in [
            "w13-rx",
            "w14-probe",
            "w14-done",
            "w20-alive",
            "w20-done",
            "w17-reboot",
            "w17-rb-miss",
        ] {
            assert!(
                !tail.contains(banned),
                "post-conprobe stream gained {banned}"
            );
        }
        // The whole post-exec output is under 64 bytes.
        assert!(
            tail.len() < 64,
            "post-exec stream grew: {} bytes",
            tail.len()
        );
    }

    /// Regression legs in the same boot: blk/rng/net DRIVER_OK,
    /// virtio-console present, and the tick census live.
    #[test]
    fn carrier_regression_legs() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w11 virtio-blk present: pci 00:02.0 id 0x1042",
            "w13 virtio-rng present: pci 00:04.0 id 0x1044",
            "w22 virtio-console present: pci 00:05.0 id 0x1043",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        let blk = last_census(&log, "w17 blk done:");
        assert_eq!(field(blk, "dok="), 1, "blk DRIVER_OK lost");
        let rng = last_census(&log, "w17 rng done:");
        assert_eq!(field(rng, "dok="), 1, "rng DRIVER_OK lost");
        let net = last_census(&log, "w15net done:");
        assert_eq!(field(net, "dok="), 1, "net DRIVER_OK lost");
        let w23 = last_census(&log, "w23 done:");
        let fires = field(w23, "fires=");
        let due = field(w23, "due=");
        assert!(fires >= 1 && due >= fires, "tick census regressed");
    }

    // --- C. bookkeeping ---

    /// TRACK-U END row, lib.rs sorted MODS/ROWS admits + END
    /// decl, .gitignore negation, sidecar + lane doc present.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-init-progress |"),
            "TRACK-U END row missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(successor_admits("pub mod r_w24_init_progress;"));
        assert!(
            lib.contains("\"r_w24_init_progress\""),
            "MODS admit missing"
        );
        assert!(
            lib.contains("\"| w24-init-progress |\""),
            "ROWS admit missing"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w24-init-progress/**/*.log"),
            "gitignore negation missing"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(LANE_DOC).exists(), "lane doc missing");
    }

    /// The lane doc names the progress, the bound, and the bound's
    /// two verified legs.
    #[test]
    fn lane_doc_holds() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-init-progress",
            "script=52/52",
            "script=90/90",
            "tickprobe",
            "jiffies=advancing",
            "rngprobe end",
            "conprobe done",
            "um=2",
            "st=0x102",
            "wire=0",
            "pend=0x0",
            "park bound",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// The sidecar carries the verbatim carrier invocation.
    #[test]
    fn sidecar_holds_invocation() {
        let sc = read_anchor(SIDECAR);
        for needle in [
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
            "kernel/logs/w24-init-progress/",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
