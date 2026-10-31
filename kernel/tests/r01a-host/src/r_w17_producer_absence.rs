//! Pins for lane `w17-producer-absence` -- the producer-absence
//! park root-caused and driven past. The nohz lane closed the
//! delivery door and the intx-isr lane proved the line->ISR
//! chain; this lane names what the parked guest actually waited
//! on and why nothing delivered:
//!
//! * the pre-park wedge: the RDMSR reply wrote RAX=0 for
//!   unmodeled MSRs but left RDX stale for every non-APIC read,
//!   so `rdmsrq_safe` callers saw `stale_rdx<<32|0` -- the
//!   guest's uncore discovery parsed a phys out of garbage and
//!   WARNed inside `__ioremap_caller` forever (the
//!   ioremap-WARN/TSCD-arm alternation loop). The reply now
//!   writes RDX=0 on every RAX answer.
//! * the park itself: pid1 slept in serial8250_init's
//!   `probe_irq_on` msleep with ioapic pin2 (vec 0x20) armed
//!   and an LVTT deadline already staged -- but the serviced
//!   pass committed that inject on the halt exit, and the
//!   parked poll loop never re-enters the vCPU, so the door's
//!   one slot stayed occupied and every fresh pick refused
//!   (`interrupt inject slot occupied` x2002 -> park bound).
//!   The park now resumes on `w15_inj_in_flight`
//!   (`w15_slot_drains`): the committed occupant IS the
//!   deliverable wake.
//! * instruments: `w17_halt_probe` (armed ioapic lines + the
//!   guest task walk -- comm/state/stack text words) at first
//!   park and at the downstream `w17 rodata bound`
//!   (W17_RODATA_WARN_BOUND = 2048 per-entry warns at
//!   note_page's WARN trap -- the `rodata=off` artifact).
//!
//! Canonical evidence:
//! `kernel/logs/w17-producer-absence/carrier-release.host-smp1-m768.log`
//! -- boot runs past the park: serial8250_init resolves, every
//!   remaining initcall completes, `Freeing unused kernel
//!   image` -> `x86/mm: Checking user space page tables`, where
//!   the rodata-check storm bound closes the run verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LINUX_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const NEW_LOG: &str = "kernel/logs/w17-producer-absence/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W17_PRODUCER_ABSENCE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w17-producer-absence.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// The RDMSR fix is verbatim in the leg: every RAX reply now
    /// writes RDX=0 on the same pass (rdmsr lands EDX:EAX), the
    /// uncore-discovery mechanism comment rides it, and the
    /// Apic-only RDX clear is gone -- the fix sits inside the
    /// RDMSR exit arm after the RAX write.
    #[test]
    fn rdmsr_rdx_zero_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "rdmsr lands EDX:EAX",
            // Re-aim (merge corr-w17-producer-absence): F-W17PA-REV-1
            // corrected the reply shape -- real 64-bit replies write
            // v>>32; only unmodeled MSRs read EDX=0. The stale-RDX
            // fix stands under the pair shape.
            "if vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX, v >> 32).is_err() {",
            "stale_rdx << 32",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The RDX write must sit inside the RDMSR service after
        // the RAX reply -- not gated on the msr kind. Anchor on
        // the fix's own comment (a second RAX-write site exists
        // in another exit arm).
        let comment = leg
            .find("rdmsr lands EDX:EAX")
            .expect("rdmsr RDX comment");
        let rax = leg[..comment]
            .rfind("VCPU_REG_RAX, v")
            .expect("RAX reply precedes the comment");
        assert!(comment - rax < 3000, "RAX reply too far ahead");
        let window = &leg[comment..comment + 3000];
        assert!(
            // Re-aim (merge corr-w17-producer-absence): the pair-shape
            // write, not the superseded unconditional 0.
            window.contains("VCPU_REG_RDX, v >> 32"),
            "RDX pair write must follow the RAX reply"
        );
    }

    /// The slot-drain mechanism is verbatim: the counter decl +
    /// comment, the in-flight check ahead of the deliverable pick,
    /// the resume arms (`w15_resume_pending`, `halt_streak = 0`),
    /// the `break`, and the census-tail print.
    #[test]
    fn slot_drain_mechanism_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "let mut w15_slot_drains = 0u64;",
            "w15_slot_drains += 1;",
            " slot_drains=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The drain check sits inside the park loop, after the
        // service debit and before the deliverable pick.
        let service = leg
            .find("w15_park_service(&mut park);")
            .expect("park service");
        let window = &leg[service..service + 4000];
        let in_flight = window
            .find("if w15_inj_in_flight {")
            .expect("drain check in park loop");
        let pick = window
            .find("let wake: Option<(u8, u8)> =")
            .expect("deliverable pick after drain check");
        assert!(
            pick > in_flight,
            "drain check must precede the deliverable pick"
        );
        let drain = &window[in_flight..in_flight + 400];
        for needle in [
            "w15_slot_drains += 1;",
            "w15_resume_pending = true;",
            "break;",
        ] {
            assert!(drain.contains(needle), "drain arm lost {needle}");
        }
    }

    /// The lane's instruments are verbatim: the halt probe
    /// (ioapic arm census + task walk), the uncore WARN-site
    /// dump, and the rodata-check storm bound.
    #[test]
    fn w17_instruments_verbatim() {
        let leg = read_anchor(LINUX_LEG);
        for needle in [
            "fn w17_halt_probe(",
            "w17 ioapic:",
            "w17 task pid=",
            "let mut w17_warn_exits = 0u64;",
            "0xffff_ffff_8120_5f43",
            "let mut w17_rodata_warns = 0u64;",
            "0xffff_ffff_812f_3695",
            "const W17_RODATA_WARN_BOUND: u64 = 2048;",
            "w17_rodata_warns += 1;",
            "[vmm_smoke] w17 rodata bound: ",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The canonical log records the whole lane: pre-park the
    /// uncore WARN site never recurs (the RDX fix held), the
    /// serial8250 msleep chain resolves past `Serial: 8250`, the
    /// LVTT vec=0xec commits + drains through the park's slot
    /// arm, boot reaches `x86/mm: Checking user space page
    /// tables`, and the rodata bound closes the run with every
    /// census tail.
    #[test]
    fn log_records_the_lane() {
        let log = read_anchor(NEW_LOG);
        for needle in [
            "Serial: 8250/16550 driver",
            "[vmm_smoke] w10 inject vec=0xec",
            "[vmm_smoke] w17 ioapic: p2=v0x20/eu",
            "[vmm_smoke] w17 task pid=",
            "Freeing unused kernel image",
            "x86/mm: Checking user space page tables",
            "[vmm_smoke] w17 rodata bound: 2048 ptdump warns",
            " slot_drains=",
            "[vmm_smoke] w16intx done: io_raise=",
            "[vmm_smoke] w4 run done: exits=",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // The uncore ioremap WARN site must not recur at all.
        assert!(
            !log.contains("invalid physical address"),
            "uncore WARN recurred"
        );
        // Order: serial initcall -> halt-exit LVTT commit -> the
        // first-park arm census -> deeper initcalls -> the rodata
        // bound -> run-done + census tails.
        let mut pos = 0usize;
        for needle in [
            "Serial: 8250/16550 driver",
            "w10 inject vec=0xec",
            "w17 ioapic:",
            "Freeing unused kernel image",
            "w17 rodata bound:",
            "w4 run done: exits=",
            "w15 done: halt_entries=",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        // The slot-drain arm fired -- the census field is present
        // and nonzero in the done line.
        let done = log
            .find("[vmm_smoke] w15 done: halt_entries=")
            .expect("w15 done line");
        let tail = &log[done..done + 300];
        let drains = tail
            .split("slot_drains=")
            .nth(1)
            .and_then(|s| {
                s.split_whitespace().next().and_then(|t| {
                    t.trim_matches(|c: char| !c.is_ascii_digit())
                        .parse::<u64>()
                        .ok()
                })
            })
            .expect("slot_drains field");
        assert!(drains >= 1, "slot_drains stayed zero");
    }

    /// Docs carry the mechanism + named bounds verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "VCPU_REG_RDX",
            "w15_inj_in_flight",
            "w15_slot_drains",
            "w17_halt_probe",
            "W17_RODATA_WARN_BOUND",
            "probe_irq_on",
            "vec=0xec",
            "w17 rodata bound",
            "rodata=off",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END row, MODS/ROWS sorted admits, END
    /// decl, sidecar, gitignore negation for the canonical log.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w17-producer-absence |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w17_producer_absence\"",
            "\"| w17-producer-absence |\"",
            "pub mod r_w17_producer_absence;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w17-producer-absence", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w17-producer-absence/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w17_producer_absence;"));
        assert!(successor_admits("| w17-producer-absence |"));
    }
}
