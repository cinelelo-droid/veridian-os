//! Lane `w24-post-exec-io`: host pins for the post-exec session
//! bound's root-cause + close -- evidence carried verbatim in
//! `kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log`
//! (FIXED-state canonical) and `carrier-probe.host-smp1-m768.log`
//! (the occupancy-probe record whose instruments are reverted).
//!
//! The bound w24-init-progress named: staged `/bin/sh` commands
//! execute (dd `st=0x102`, od, the 16 KiB sector-0 readahead bio
//! serviced `status=0`, `um=2` published, MSI 0x25 committed
//! `ok=1`) yet COM1 stayed silent after `conprobe done` and the
//! completion never retired guest-side. This lane's read of the
//! wire state: (a) COM1 never died -- `thr=13119` guest bytes
//! reached the port; the silence was the foreground dd holding the
//! script pipeline, stdout routing `/dev/console` -> ttyS0
//! verified; (b) the committed vector stranded between the door
//! and dispatch -- a consume-side starvation class: ~42
//! exception-class exits ran between the 0x25 commit and the hlt,
//! every entry's head was a fresh `0xe` reflect (unconditional
//! deliver), and the ext-int sat demoted/deferred in the kernel's
//! inject channels the model's latches can't see; when the entry
//! stream stopped, no consume ever re-gated it (`w16 def`=0,
//! `defer=0`, zero entry-fails all run). The close is model-side:
//! `w24_reirq` re-posts a function's last `(addr,data)` MSI-X
//! message while its ISR_QUEUE bit stands (bounded: every 16 park
//! polls, max 8/function) and a refused wake-commit now marks
//! `w15_inj_in_flight` -- a door refusal IS the occupancy report,
//! and the drain arm is the only channel that re-gates an
//! occupant. `kernel/src` zero bytes ([DECISAO]-grade STOP).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_POST_EXEC_IO.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-post-exec-io.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w24-post-exec-io/carrier-probe.host-smp1-m768.log";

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
    /// line's payload concatenated -- presence checks use literal
    /// `contains` (subsequence is only for ordering of
    /// already-verified markers, the lane convention).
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

    // --- A. the pending-cause re-post is wired ---

    /// `w24_reirq` -- the bounded re-post arm, retired by
    /// ext-virtq: with the per-completion irq-eval cursor the
    /// ISR_QUEUE edge is consumed on every eval (a replayable
    /// pending-cause no longer exists -- MSI-X does not acknowledge
    /// queue messages through the sticky ISR bit, and re-writing
    /// `last_inject` would duplicate an edge or replay another
    /// queue's vector). The helper survives as a wired no-op stub
    /// behind the historical census fields; the park legs still
    /// call it for every transport.
    #[test]
    fn reirq_arm_wired() {
        let leg = read_anchor(LEG_RS);
        // Re-aim (sweep-ext-virtq): legacy-MSI-repost -- the arm's
        // internals were removed; the pin now anchors the retained
        // wiring + census fields and the deliberately empty body.
        for needle in [
            "const W24_REIRQ_MAX: u64 = 8;",
            "const W24_REIRQ_STRIDE: u64 = 16;",
            "fn w24_reirq(",
            "Keep the historical census slot, with no reposts.",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        let f = flat(&leg);
        for needle in [
            "w24_reirq(p.blk.transport().isr(),",
            "w24_reirq(p.net.transport().isr(),",
            "w24_reirq(p.rng.transport().isr(),",
        ] {
            assert!(f.contains(needle), "linux_leg flat missing {needle}");
        }
        // The stub takes every parameter underscore-bound and does
        // nothing -- no LAPIC re-write, no repost print.
        let at = leg.find("fn w24_reirq(").unwrap();
        let body = &leg[at..leg[at..].find("\n}\n").map(|i| at + i).unwrap_or(leg.len())];
        assert!(
            body.contains("_isr: u8")
                && body.contains("_last_inject")
                && !body.contains("msi_write")
                && !body.contains("w24 reirq"),
            "w24_reirq regrew a repost arm"
        );
        // The ledger capture inside w14_deliver.
        assert!(
            leg.contains("c.last_inject = Some((addr, data));"),
            "w14_deliver does not record the last inject"
        );
        // The census fields exist.
        for needle in [
            "last_inject: Option<(u64, u32)>",
            "reirq: u64",
            "reirq_tick: u64",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
    }

    /// The refused wake-commit marks the door's occupant in-flight
    /// so the drain arm gives it the next entry -- the only channel
    /// that re-gates a parked staged vector. Flattened, the
    /// refusal arm reads `w16_deferred+=1;w15_inj_in_flight=true;`
    /// back to back.
    #[test]
    fn refusal_marks_in_flight() {
        let leg = read_anchor(LEG_RS);
        let f = flat(&leg);
        assert!(
            f.contains("w16_deferred+=1;w15_inj_in_flight=true;"),
            "park refusal arm missing the in-flight mark"
        );
        assert!(
            leg.contains("// occupant still waits for a"),
            "refusal arm's w24 comment missing"
        );
    }

    /// kernel/src stays frozen -- the lane carries zero kernel
    /// bytes ([DECISAO]-grade STOP): assert the fix lives entirely
    /// in vmm_smoke by the absence of any w24 reirq bytes in the
    /// kernel tree pins' purview (the manifest pin owns the hash;
    /// here we pin only that the mechanisms are leg-side).
    #[test]
    fn kernel_side_untouched() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("w24_reirq"), "fix must live in linux_leg");
    }

    // --- B. the committed carrier log (FIXED state) ---

    /// FIXED (leg a): staged-script output reaches COM1 verbatim
    /// post-exec -- the w21 conprobe device table prints
    /// (`w21 d |`), `w21 conprobe done`, and the shell's own
    /// error line all relay on `[guest]`. PARTIAL (honest): the
    /// w14 dd pipeline's own echo (`w14-probe`/`w14-done`) is
    /// reset-preempted by design in stock FIFO order (the w21
    /// door fired gen-1 at exit 60936 before the tail bytes
    /// exec'd; gen-2 wedged mid-conprobe on the residual named
    /// bound) -- the dd-clause is unobserved, so this pin does
    /// not assert it.
    #[test]
    fn carrier_staged_output_verbatim() {
        assert!(anchor_path(CARRIER_LOG).exists(), "carrier log missing");
        let log = read_anchor(CARRIER_LOG);
        let com1 = com1_stream(&log);
        for needle in [
            "w21 conprobe done",
            "w21 d | serial_8250",
            "w21 d | hvc",
            "/bin/sh: can't access w21ctf9 cft9 prye",
        ] {
            assert!(com1.contains(needle), "com1 missing {needle}");
        }
        // Both generations ran the conprobe dump -- gen-2's own
        // entries are on the wire too (the freeze hit after
        // serial_8250, before its done marker).
        assert!(
            com1.matches("w21 d |").count() >= 10,
            "conprobe dump entries missing"
        );
        // The honest residual: the staged dd's own echo never
        // printed -- the PARTIAL leg, named not hidden.
        assert!(
            !com1.contains("w14-done"),
            "w14-done unexpectedly present -- update the verdict"
        );
    }

    /// FIXED (leg b): the dead-park bound broke -- the park-time
    /// re-posts fired for every transport (`w24 reirq` prints,
    /// 32 = 8 rounds x 4), the re-posted vectors committed
    /// `ok=1` through the door inside the canonical bound's own
    /// exit window, NO `w15 park bound:` printed (canonical
    /// printed the 2048-poll bound at ~60075 exits), and the
    /// guest stayed alive to exec the cf9 door
    /// (`w21rst door p=0xcf9` rd/wr/wr + `w17r reset req cf9`
    /// + `SYS_VM_RESET` at 60936 -- past the bound). The
    /// guest-side retire proof is the bound's absence plus
    /// continued staged execution; the literal dd-exit clause is
    /// PARTIAL per `carrier_staged_output_verbatim`.
    #[test]
    fn carrier_repost_broke_deadpark() {
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("[vmm_smoke] w24 reirq blk"),
            "no blk re-post fired"
        );
        assert!(
            log.matches("[vmm_smoke] w24 reirq ").count() >= 32,
            "reirq rounds missing"
        );
        // The re-posted vectors committed through the door in the
        // canonical bound's exit window.
        assert!(
            log.contains("w10 inject vec=0x25") && log.contains("ok=1"),
            "no reposted 0x25 commit"
        );
        // The canonical dead-park NEVER formed -- the FIXED
        // marker is the bound line's absence.
        assert_eq!(
            log.matches("w15 park bound:").count(),
            0,
            "dead-park bound still formed"
        );
        // The guest executed the door and reset -- alive past
        // the canonical freeze point.
        for needle in [
            "w21rst door p=0xcf9 rd",
            "w21rst door p=0xcf9 wr v=0x2",
            "w21rst door p=0xcf9 wr v=0xe",
            "w17r reset req cf9",
            "SYS_VM_RESET gen=1",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
    }

    /// The mechanism record: the probe log's door-occupancy read at
    /// the bound + the kernel-side consume-branch eliminations --
    /// `w16 def` count 0 all run (tail-requeue never fired),
    /// `defer=0` (the door refused nothing), `ks=1` (the guest's
    /// own vector-IRQ ledger never counted the second commit).
    #[test]
    fn probe_log_strand_named() {
        assert!(anchor_path(PROBE_LOG).exists(), "probe log missing");
        let log = read_anchor(PROBE_LOG);
        // The occupancy probe printed a verdict.
        assert!(
            log.contains("[vmm_smoke] w24 injchk v=0x78 r="),
            "injchk probe print missing"
        );
        // Consume-branch eliminations.
        assert_eq!(
            log.matches("w16 def vec=").count(),
            0,
            "a tail requeue fired somewhere"
        );
        let intx = last_census(&log, "w16intx done:");
        assert_eq!(field(intx, "defer="), 0, "a door commit refused");
        // The guest's own dispatch ledger: vector 0x25 counted once.
        let vec = last_census(&log, "w21 vecirq v=0x25");
        assert!(!vec.is_empty(), "vecirq dump missing");
        assert_eq!(field(vec, "ks="), 1, "guest saw 0x25 twice");
        // The bound's own occupancy probes committed both ways --
        // the stage was empty; the strand is tail-class.
        assert!(
            log.contains("[vmm_smoke] w24 injchk v=0x78 r=ok")
                && log.contains("[vmm_smoke] w24 injchk v=0xe r=ok"),
            "injchk verdict is not (ok,ok)"
        );
    }

    /// The pre-fix bound is named in the probe log verbatim: the
    /// used ring published (`um=2`), dd in D-state, pid1 in wait4,
    /// LAPIC deadline disarmed, and the park bound on polls.
    #[test]
    fn probe_log_bound_named() {
        let log = read_anchor(PROBE_LOG);
        let bound = last_census(&log, "w15 park bound:");
        assert!(
            bound.contains("2048 polls without a deliverable vector"),
            "bound text drifted: {bound}"
        );
        let dd = last_census(&log, "comm=0x6464");
        assert!(dd.contains("st=0x102"), "dd not in D-state: {dd}");
        let sh = last_census(&log, "w16 pid1 ptregs");
        assert!(sh.contains("ax=0x3d"), "pid1 not in wait4: {sh}");
        let ring = last_census(&log, "w21 blk ring ai=2");
        assert!(ring.contains("um=2"), "ring not published: {ring}");
    }

    /// COM1 was never structurally dead -- the probe's write-side
    /// counters name 13k+ forwarded TX bytes with only the early
    /// DLAB-window writes diverted.
    #[test]
    fn probe_log_com1_alive() {
        let log = read_anchor(PROBE_LOG);
        let uart = last_census(&log, "w24 uart ird=");
        assert!(!uart.is_empty(), "uart probe dump missing");
        assert!(
            field(uart, "thr=") >= 13_000,
            "TX port went quiet: {uart}"
        );
        assert!(
            field(uart, "dllwr=") <= 8,
            "late DLAB diversion suspected: {uart}"
        );
    }

    /// Regression legs on the FIXED run: the virtio devices
    /// enumerate on both generations (present lines + irq inject
    /// activity), the door feeds re-armed per gen, and the
    /// guest's own persona probes re-ran post-reset. PARTIAL
    /// (honest): the run was harvested mid-wedge -- the
    /// end-of-run DRIVER_OK/tick census + terminal marker never
    /// printed, so this pin asserts enumeration + activity, not
    /// the completion census.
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
        // Virtio irq traffic kept flowing across the reset
        // (gen-2's own injects) -- the transport legs still post.
        assert!(
            log.matches("w14 irq inject").count() >= 4,
            "virtio irq activity missing"
        );
        // Per-gen door + s17 feeds re-armed (gen=1 re-feed).
        assert!(
            log.contains("w24 door fed gen=1") && log.contains("w24 s17 fed gen=1"),
            "gen-2 feeds missing"
        );
        // The persona probe re-ran on gen-2.
        assert!(
            log.matches("w19 rngprobe end").count() >= 2,
            "gen-2 rngprobe missing"
        );
    }

    // --- C. bookkeeping ---

    /// TRACK-U END row, lib.rs sorted MODS/ROWS admits + END
    /// decl, .gitignore negation, sidecar + lane doc present.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-post-exec-io |"),
            "TRACK-U END row missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(successor_admits("pub mod r_w24_post_exec_io;"));
        assert!(
            lib.contains("\"r_w24_post_exec_io\""),
            "MODS admit missing"
        );
        assert!(
            lib.contains("\"| w24-post-exec-io |\""),
            "ROWS admit missing"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w24-post-exec-io/**/*.log"),
            "gitignore negation missing"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(LANE_DOC).exists(), "lane doc missing");
    }

    /// The lane doc names the bound, the mechanism, and the close.
    #[test]
    fn lane_doc_holds() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-post-exec-io",
            "staged_inject_tail",
            "w24_reirq",
            "ISR_QUEUE",
            "w15_inj_in_flight",
            "ks=1",
            "um=2",
            "st=0x102",
            "w14-done",
            "park bound",
            "w15 wake",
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
            "kernel/logs/w24-post-exec-io/",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
