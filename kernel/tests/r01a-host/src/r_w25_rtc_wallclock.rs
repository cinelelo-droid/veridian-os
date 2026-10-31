//! Pins for lane `w25-rtc-wallclock` -- the first guest-visible
//! wall clock proved end to end: the guest reads the MC146818
//! RTC through the classic CMOS index/data door (0x70/0x71), the
//! same ports the kernel's `rtc_cmos` driver polls at boot to
//! seed `hctosys`. Jiffies were already proven (LAPIC
//! TSC-deadline), but WALL CLOCK was never exercised -- the door
//! hits fired as raw `[HYP]` exits with no decode, no census.
//!
//! Measure-first result (the honest answer to "does the IO door
//! exist? rtc model present or unhandled?"): BOTH. The MC146818
//! model shipped with w12-pit-rtc (`vmm_smoke/src/boot/rtc.rs`)
//! already implements the honest subset -- index/data regs
//! 0x00-0x0D + century at 0x32, reg-A UIP asserted inside
//! the last ~244 us warn window of each emulated second (the
//! ~1984 us update-transfer cycle is not held), BCD
//! vs binary decode per reg-B DM, 24/12-hour face per reg-B
//! bit 1, reg-C read-clears, reg-D VRT, and a fixed seed epoch
//! 2026-01-01 00:00:00 (NOT host-seeded -- stated in the model's
//! own SEED tuple). The door arms were already wired in the
//! leg's IO decode (write at `rtc::RTC_INDEX_PORT` /
//! `RTC_DATA_PORT`, read on the same pair) -- what was missing
//! was decode + census + a guest persona that reads the
//! registers, and the lane adds exactly that.
//!
//! Mechanism pinned here:
//!
//!   * MODEL (`vmm_smoke/src/boot/rtc.rs`, unchanged): ports
//!     0x70/0x71, the register file, UIP timing, BCD fields,
//!     century byte, RegC clear-on-read, RegD VRT, and the
//!     32768 Hz tick debit (`RTC_MILLITICKS_PER_EXIT` =
//!     327_680 milli-ticks -- ~10 ms per serviced exit).
//!     Periodic/UIE IRQ8 stays armed behind reg-B PIE/UIE --
//!     the guest's persona requests neither, so no interrupt
//!     evidence is claimed.
//!   * LEG (`vmm_smoke/src/linux_leg.rs`): census counters at
//!     both arms -- `w25r_idx` (index selects), `w25r_ird`
//!     (index reads), `w25r_drd` (data reads, split by the
//!     latched index into `w25r_uip` reg-A polls, `w25r_bcd`
//!     calendar/century fields, `w25r_sts` B/C/D status reads,
//!     `w25r_ram` the rest) and `w25r_dwr` (data writes) --
//!     plus a bounded decoded transcript under
//!     `W25RTC_LOG_BUDGET = 96` printing each hit as
//!     `w25rtc io 0x70 wr sel=<name> v=0xNN @exit=N` /
//!     `0x71 rd reg=<name> v=0xNN [uip=b]`, with the tail
//!     census `w25rtc done: idx= ird= drd= dwr= uip= bcd=
//!     sts= ram=`.
//!   * PERSONA (`tools/linux-guest/src/w25-rtc-init.c` packed
//!     by `pack-w25-rtc-initramfs.sh`): `veridian-ldd guest:
//!     w25rtc req`, ioperm on 0x70..0x71, a bounded UIP poll on
//!     reg A (the spec-safe read point), the raw calendar byte
//!     dump (`w25rtc regs`), then `w25rtc wall` /
//!     `w25rtc wall2` lines printing Y-M-D H:M:S parsed per
//!     reg-B DM/24H (never assuming BCD), `w25rtc date`
//!     decoding the kernel's own `time(2)` (the rtc_cmos
//!     hctosys seed), and the `w25rtc chk` cross-check:
//!     sysinfo.uptime + jiffies delta over a 1.2 s nanosleep
//!     vs `rtc_adv` -- the second wall read must have ticked.
//!   * Measure-first evidence: the baseline carrier on the
//!     merge tip (same persona, no leg decode) shows the
//!     kernel's rtc_cmos probe as raw
//!     `qual=0x700040/0x710048` exits with zero decoded lines
//!     and no census; the canonical carrier shows decoded door
//!     hits -> `w25rtc wall`/`date`/`chk` -> `w25rtc done:`
//!     census -> clean SYS_PROCESS_EXIT teardown.
//!   * stage_span re-aim (`init/src/loader.rs`): the union ELF
//!     re-measures 116 PT_LOAD pages at BOTH the merge tip and
//!     this lane's head (the leg's prints + census add zero
//!     pages; the +3 drift past the declared 130 band arrived
//!     with earlier merges) -- the loader's own denial line
//!     names demand 133, so the band re-aims to 3888..4021
//!     inside fence 4021..4096. The pre-reaim denial is kept
//!     as `baseline-staging-denied.host-smp1-m768.log`.
//!
//! Canonical evidence:
//! `kernel/logs/w25-rtc-wallclock/carrier-release.host-smp1-m768.log`
//! (+ `baseline-pre-census.host-smp1-m768.log` and
//! `baseline-staging-denied.host-smp1-m768.log`).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const RTC_RS: &str = "vmm_smoke/src/boot/rtc.rs";
    const RTC_INIT: &str = "tools/linux-guest/src/w25-rtc-init.c";
    const PACK: &str = "tools/linux-guest/pack-w25-rtc-initramfs.sh";
    const LOG: &str =
        "kernel/logs/w25-rtc-wallclock/carrier-release.host-smp1-m768.log";
    const BASELINE: &str =
        "kernel/logs/w25-rtc-wallclock/baseline-pre-census.host-smp1-m768.log";
    const DENIED: &str =
        "kernel/logs/w25-rtc-wallclock/baseline-staging-denied.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W25_RTC_WALLCLOCK.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/w25-rtc-wallclock.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_rtc_wallclock.rs";

    // ---- Model: the MC146818 subset the door serves ----------

    /// The model contract the guest's wall-clock read composes
    /// on: the two door ports, the register map, UIP warn-window
    /// timing, BCD-vs-binary decode per reg-B DM, the century byte
    /// at 0x32, and an honestly declared FIXED seed epoch
    /// (2026-01-01 00:00:00 -- never host-seeded).
    #[test]
    fn model_serves_the_calendar() {
        let rtc = read_anchor(RTC_RS);
        for needle in [
            "pub const RTC_INDEX_PORT: u16 = 0x70;",
            "pub const RTC_DATA_PORT: u16 = 0x71;",
            "pub const RTC_MILLITICKS_PER_EXIT: u64 = 327_680;",
            "pub const REG_SECONDS: u8 = 0x00;",
            "pub const REG_MINUTES: u8 = 0x02;",
            "pub const REG_HOURS: u8 = 0x04;",
            "pub const REG_DOW: u8 = 0x06;",
            "pub const REG_DOM: u8 = 0x07;",
            "pub const REG_MONTH: u8 = 0x08;",
            "pub const REG_YEAR: u8 = 0x09;",
            "pub const REG_A: u8 = 0x0A;",
            "pub const REG_B: u8 = 0x0B;",
            "pub const REG_C: u8 = 0x0C;",
            "pub const REG_D: u8 = 0x0D;",
            "pub const REG_CENTURY: u8 = 0x32;",
            "const REGA_UIP: u8 = 1 << 7;",
            "pub const REGB_DM_BINARY: u8 = 1 << 2;",
            "pub const REGB_24H: u8 = 1 << 1;",
            "const REGD_VRT: u8 = 1 << 7;",
        ] {
            assert!(rtc.contains(needle), "rtc.rs lost {needle}");
        }
        // The epoch is honest: a fixed seed, never host time.
        for needle in [
            "const SEED: (u8, u8, u8, u8, u8, u8) = (0, 0, 0, 4, 1, 1);",
            "const SEED_YEAR: u8 = 26;",
            "const SEED_CENTURY: u8 = 0x20;",
        ] {
            assert!(rtc.contains(needle), "rtc.rs lost {needle}");
        }
        // UIP asserts inside the last ~244 us of a second -- the
        // spec warn window at 32768 Hz (the ~1984 us
        // update-transfer cycle is not held).
        assert!(
            rtc.contains("self.sec_ticks >= 32760"),
            "rtc.rs lost the UIP timing bound"
        );
    }

    // ---- Leg: census + decoded transcript ---------------------

    /// The door census names every class the task demands:
    /// index selects, data reads split into UIP polls / BCD
    /// fields / status reads / plain RAM, data writes -- plus a
    /// bounded decoded transcript so the log proves regs, not
    /// raw port noise.
    #[test]
    fn door_census_and_decode() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25RTC_LOG_BUDGET: u64 = 96;",
            "fn w25rtc_reg_name(idx: u8) -> &'static str",
            "let mut w25r_idx = 0u64;",
            "let mut w25r_ird = 0u64;",
            "let mut w25r_drd = 0u64;",
            "let mut w25r_dwr = 0u64;",
            "let mut w25r_uip = 0u64;",
            "let mut w25r_bcd = 0u64;",
            "let mut w25r_sts = 0u64;",
            "let mut w25r_ram = 0u64;",
            "print(\"[vmm_smoke] w25rtc io 0x70 wr sel=\");",
            "print(\"[vmm_smoke] w25rtc io 0x71 wr reg=\");",
            "print(\"[vmm_smoke] w25rtc io 0x70 rd v=\");",
            "print(\"[vmm_smoke] w25rtc io 0x71 rd reg=\");",
            "print(\"[vmm_smoke] w25rtc done: idx=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The read census splits the latched index: reg-A ->
        // UIP polls, calendar+century -> BCD fields, B/C/D ->
        // status, the rest -> RAM.
        for needle in [
            "0x0a => w25r_uip += 1,",
            "0x00..=0x09 | 0x32 => {",
            "0x0b..=0x0d => w25r_sts += 1,",
            "_ => w25r_ram += 1,",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The census tail prints every field, in this order.
        let at = leg
            .find("w25rtc done: idx=")
            .expect("missing w25rtc census");
        let tail = &leg[at..at + 700];
        for field in [
            "ird=", "drd=", "dwr=", "uip=", "bcd=", "sts=", "ram=",
        ] {
            assert!(tail.contains(field), "census tail lost {field}");
        }
    }

    // ---- stage_span re-aim ------------------------------------

    /// The union ELF re-measured demand 133 at both tip and head
    /// -- the declared band re-aims to 3888..4021.
    #[test]
    fn stage_span_reaim_holds() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4021,",
            "w25-rtc-wallclock",
            "116 PT_LOAD",
        ] {
            assert!(loader.contains(needle), "loader.rs lost {needle}");
        }
    }

    // ---- Persona ----------------------------------------------

    /// The guest driver contract: ioperm on the door pair, the
    /// bounded UIP poll, B-aware decode, the parsed wall lines,
    /// and the uptime/jiffies cross-check.
    #[test]
    fn guest_persona_contract() {
        let init = read_anchor(RTC_INIT);
        for needle in [
            "veridian-ldd guest: w25rtc req",
            "ioperm(0x70, 2, 1)",
            "w25rtc ioperm miss",
            "rtc_read(0x0a)",
            "w25rtc uip polls=",
            "rtc_read(0x0b)",
            "w25rtc regs dm=",
            "w25rtc wall ",
            "w25rtc wall2 ",
            "w25rtc date ",
            "w25rtc chk up=",
            "rtc_adv=",
            "w25rtc done",
            "for (;;)",
            "pause();",
        ] {
            assert!(init.contains(needle), "w25-rtc-init.c missing {needle}");
        }
        let pack = read_anchor(PACK);
        for needle in [
            "gcc",
            "-static",
            "initramfs.cpio",
            "w25-rtc-init",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    // ---- Canonical log -----------------------------------------

    /// Field-extraction helper for `k=v` fields on a census line.
    fn field<'a>(line: &'a str, key: &str) -> u64 {
        let at = line.find(key).unwrap_or_else(|| panic!("no {key}"));
        line[at + key.len()..]
            .split(|c: char| !c.is_ascii_digit())
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The carrier log proves the chain verbatim: decoded door
    /// hits -> the persona's parsed wall lines -> the census --
    /// and the calendar the kernel read back is the seeded epoch
    /// ticking forward (year 0x26, century 0x20, seconds moving
    /// between `wall` and `wall2`).
    #[test]
    fn log_records_the_wall_clock() {
        let log = read_anchor(LOG);
        for needle in [
            "w25rtc io 0x70 wr sel=",
            "w25rtc io 0x71 rd reg=",
            "veridian-ldd guest: w25rtc req",
            "w25rtc uip polls=",
            "w25rtc regs dm=",
            "w25rtc wall ",
            "w25rtc wall2 ",
            "w25rtc date ",
            "w25rtc chk up=",
            "w25rtc done",
            "w25rtc done: idx=",
            "SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // The door transcript carries decoded register names and
        // UIP-decode on reg-A reads.
        assert!(
            log.contains("w25rtc io 0x71 rd reg=sec"),
            "no decoded seconds read"
        );
        assert!(
            log.contains(" uip="),
            "reg-A reads must decode the UIP bit"
        );
        // The census is non-trivial: index selects and data
        // reads both ran, UIP polls and BCD fields served.
        let census = log
            .lines()
            .find(|l| l.contains("w25rtc done: idx="))
            .expect("missing w25rtc census");
        assert!(field(census, "idx=") > 0, "no index selects");
        assert!(field(census, "drd=") > 0, "no data reads");
        assert!(field(census, "uip=") > 0, "no UIP polls");
        assert!(field(census, "bcd=") > 0, "no BCD fields");
        // The persona's parsed wall clock lands inside the
        // seeded year -- 2026 (`yr=0x26`, `cen=0x20`).
        let regs = log
            .lines()
            .find(|l| l.contains("w25rtc regs dm="))
            .expect("missing regs dump");
        assert!(
            regs.contains("yr=0x26") && regs.contains("cen=0x20"),
            "the served calendar is not the seeded 2026"
        );
        let wall = log
            .lines()
            .find(|l| l.contains("w25rtc wall "))
            .expect("missing parsed wall line");
        assert!(
            wall.contains("2026-01-"),
            "parsed wall line is not the seeded January 2026"
        );
        // The cross-check: rtc_adv=1 -- the second wall read
        // straddled an emulated second boundary.
        let chk = log
            .lines()
            .find(|l| l.contains("w25rtc chk up="))
            .expect("missing cross-check");
        assert_eq!(field(chk, "rtc_adv="), 1, "wall clock never ticked");
    }

    // ---- Baseline + denial -------------------------------------

    /// The measure-first baseline: the merge tip serves the door
    /// hits as raw exits -- the kernel's rtc_cmos probe reaches
    /// the model -- but nothing decodes them and no census
    /// exists. The persona's own port IO still lands (the door
    /// is real), so its parsed wall line is present too.
    #[test]
    fn baseline_records_the_undecoded_door() {
        let log = read_anchor(BASELINE);
        for needle in [
            "[HYP] VM-exit reason=0x1e qual=0x700040",
            "[HYP] VM-exit reason=0x1e qual=0x710048",
            "veridian-ldd guest: w25rtc req",
            "w25rtc wall ",
        ] {
            assert!(log.contains(needle), "baseline log missing {needle}");
        }
        // The pre-lane leg has no decoded transcript and no
        // census -- the door was exercised but unaccounted.
        assert!(
            !log.contains("w25rtc io 0x70"),
            "the baseline must show no decoded door transcript"
        );
        assert!(
            !log.contains("w25rtc done:"),
            "the baseline must show no census"
        );
        // The park is bounded -- the halt streak ends the run.
        let done = log
            .lines()
            .find(|l| l.contains("w4 run done: exits="))
            .expect("missing run census");
        let n = field(done, "exits=");
        assert!(n > 0 && n < 100_000, "the pre-lane park is bounded");
    }

    /// The merge tip could not stage vmm_smoke at all before the
    /// re-aim -- the loader's own denial names demand 133 over
    /// the declared 130 band. Kept verbatim as drift evidence.
    #[test]
    fn denied_log_names_the_drift() {
        let log = read_anchor(DENIED);
        assert!(
            log.contains("staging demand 133 exceeds declared span 3888..4018"),
            "denial log lost the loader's own demand line"
        );
    }

    // ---- Docs + bookkeeping -------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-rtc-wallclock",
            "MC146818",
            "0x70",
            "0x71",
            "UIP",
            "BCD",
            "century",
            "2026-01-01",
            "rtc_cmos",
            "hctosys",
            "w25rtc done:",
            "SYS_PROCESS_EXIT",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END row, MODS/ROWS sorted admits, END
    /// decl, sidecar, gitignore negation for the canonical log,
    /// US-ASCII authored bytes.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-rtc-wallclock |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_rtc_wallclock\"",
            "\"| w25-rtc-wallclock |\"",
            "pub mod r_w25_rtc_wallclock;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-rtc-wallclock", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-rtc-wallclock/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w25_rtc_wallclock;"));
        assert!(successor_admits("| w25-rtc-wallclock |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(RTC_INIT).is_ascii(), "persona US-ASCII");
        assert!(read_anchor(PACK).is_ascii(), "pack script US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "sidecar US-ASCII");
    }
}
