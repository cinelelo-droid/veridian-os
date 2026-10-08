//! Pins for lane `w24-hvc0-input` -- the virtio-console INPUT
//! direction proved end to end: bytes fed into the console from
//! the host side reach the guest's hvc0 shell, are echoed by the
//! line discipline, execute, and produce answers the wire carries
//! back to the `[VMM][hvc0]` sink verbatim. w22-virtio-console
//! proved OUTPUT (guest hvc0 writes -> sink); the input direction
//! beyond the one-shot greeting was untested.
//!
//! Finding pinned here: the input channel was already wired
//! virtio-faithfully (`push_rx` -> `rx_pending` FIFO ->
//! `service_rx` fills guest-posted rxq chains -> used buffers +
//! MSI-X) -- zero console.rs model bytes; the missing piece was a
//! guest consumer that turns input into output.
//!
//!   * STAGE (`vmm_smoke/src/linux_leg.rs`): `W24_HVC0_CMD`
//!     (`echo w24hvc0-ok\ncat /proc/version\n`, 34 B) push_rx-staged
//!     right behind `W22_RX_GREET` (26 B) on the same FIFO -- one
//!     staged-input door; `w24 hvc0in staged n=` announce;
//!     `w24hvc0 done: cmdst=` census at each `w22con done:` site;
//!     `w22_sink.flush()` before the final census emits the prompt
//!     tail. In-lane compile heal: `w22_bar3_pin_slot` (the
//!     w21-cf9-reset signature drift, featured E0061 at tip).
//!   * GUEST (`tools/linux-guest/src/w24-hvc0-init.c`, uclibc
//!     static via `pack-w24-hvc0-initramfs.sh` /init member-swap):
//!     com1_raw markers; bounded O_NONBLOCK /dev/hvc0 open;
//!     byte-wise one-line greeting read (`w24 hvc0init rx n=26
//!     data=w22-con-rx e2e-mark-0x022`); `dup2` hvc0 -> 0/1/2 +
//!     `execl /bin/sh -i`.
//!   * Evidence: `[VMM][hvc0] w24hvc0-ok` + the `/proc/version`
//!     banner line + trailing `~ #` prompt; closing census
//!     `rxb=60 rxpend=0 txb=366 lines=9 cmdst=34`.
//!
//! Canonical evidence:
//! `kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSOLE_RS: &str = "vmm_smoke/src/virtio/console.rs";
    const HVC0INIT: &str = "tools/linux-guest/src/w24-hvc0-init.c";
    const PACK: &str = "tools/linux-guest/pack-w24-hvc0-initramfs.sh";
    const LOG: &str = "kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W24_HVC0_INPUT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-hvc0-input.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w24_hvc0_input.rs";

    // ---- Model: the input channel already exists -----------------

    /// The spec-faithful input path the lane rides: host bytes
    /// staged on the rx_pending FIFO fill guest-posted rxq chains
    /// and complete as used buffers + queue interrupt. The lane
    /// adds ZERO console.rs bytes -- these pins guard the channel
    /// it proved, not code it wrote.
    #[test]
    fn input_channel_is_the_push_rx_door() {
        let con = read_anchor(CONSOLE_RS);
        for needle in [
            "pub fn push_rx(&mut self",
            "rx_pending",
            "pub fn service_rx(",
            "complete_and_raise(Q_RX",
            "raise_queue_irq",
            "pub fn rx_pending_len(&self)",
        ] {
            assert!(con.contains(needle), "console.rs lost {needle}");
        }
    }

    /// One staged-input door: the command script queues on the
    /// same `push_rx` right behind the greeting -- never a second
    /// inject site -- and the stage announces itself.
    #[test]
    fn staging_is_one_door() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W24_HVC0_CMD: &[u8] = b\"echo w24hvc0-ok\\ncat /proc/version\\n\";",
            "match w22_con.push_rx(W24_HVC0_CMD)",
            "Ok(n) => w24_hvc0in += n as u64,",
            "print(\"[vmm_smoke] w24 hvc0in staged n=\");",
            "print(\"[vmm_smoke] w24 hvc0in push_rx refused at stage\\n\");",
            "let mut w24_hvc0in = 0u64;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The greeting is still staged exactly once ahead of the
        // script -- the lane rides the w22 door, never forks it.
        assert_eq!(
            leg.matches("w22_con.push_rx(W22_RX_GREET)").count(),
            1,
            "the greeting must stage through the single w22 door"
        );
        assert_eq!(
            leg.matches("push_rx(W24_HVC0_CMD)").count(),
            1,
            "the command script must stage exactly once"
        );
    }

    /// The lane census: `w24hvc0 done: cmdst=` at every
    /// `w22con_done` site, plus the teardown sink flush that emits
    /// the buffered prompt tail as the wire's last line.
    #[test]
    fn census_and_teardown_flush() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w24hvc0_done(cmdst: u64)",
            "print(\"[vmm_smoke] w24hvc0 done: cmdst=\");",
            "w22_sink.flush();",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        assert_eq!(
            leg.matches("w24hvc0_done(w24_hvc0in);").count(),
            3,
            "the lane census must print at every w22con_done site"
        );
        // The flush precedes the FINAL census only -- the
        // mid-run sites keep their unflushed count.
        let flush = leg.find("w22_sink.flush();").expect("no flush");
        let last = leg
            .rfind("w22con_done(w22_present, w22_con, &w22_sink, &w22_led);")
            .expect("no final census");
        assert!(flush < last, "the flush must precede the final census");
    }

    /// The in-lane compile heal: `w12_cfg_write`'s `pin_slot`
    /// param (added at w21-cf9-reset) reached the console call
    /// site; the slot persists across resets like the siblings'.
    #[test]
    fn pin_slot_heal_holds() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w22_bar3_pin_slot = 0u64;",
            "&mut w22_bar3_pin_slot,",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The sanctioned loader re-aim: on the merged union the
    /// staging demand is 130 pages (113 PT_LOAD + 16 stack +
    /// DDENV, re-measured on this tree -- the lane adds zero
    /// PT_LOAD pages over the union); the band's limit
    /// carries 4018.
    #[test]
    fn stage_span_reaim_holds() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["base: 3840,", "limit: 4096,", "w24-hvc0-input"] {
            assert!(loader.contains(needle), "loader.rs lost {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1649): limit: 4018,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    // ---- Guest persona -------------------------------------------

    /// The static /init persona: com1_raw markers first (the
    /// lane's serial lesson -- ttyS0 output stops landing post-
    /// earlycon), bounded O_NONBLOCK hvc0 open, byte-wise
    /// greeting-line read, then dup2 + interactive shell exec.
    #[test]
    fn guest_persona_contract() {
        let init = read_anchor(HVC0INIT);
        for needle in [
            "w24 hvc0init begin",
            "w24 hvc0init mounts=%d",
            "com1_raw",
            "ioperm(0x3f8, 8, 1)",
            "O_RDWR | O_NOCTTY | O_NONBLOCK",
            "w24 hvc0init hvc0 open",
            "w24 hvc0init rx n=%d data=%s",
            "makedev(229, 0)",
            "dup2(hvc, STDIN_FILENO)",
            "dup2(hvc, STDOUT_FILENO)",
            "dup2(hvc, STDERR_FILENO)",
            "w24 hvc0init shell exec",
            "execl(\"/bin/sh\", \"sh\", \"-i\", (char *)NULL)",
            "w24 hvc0init park",
        ] {
            assert!(init.contains(needle), "w24-hvc0-init.c missing {needle}");
        }
        let pack = read_anchor(PACK);
        for needle in [
            "w24-hvc0-init.c",
            "uclibc",
            "radix-12",
            "/init",
            "swapped init member",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    // ---- Canonical log evidence ----------------------------------

    /// The committed carrier log records the full round trip
    /// verbatim: staged bytes announced, all three lines
    /// ldisc-echoed pre-userspace, the persona's com1 markers on
    /// the serial door, the shell's job-control note, both
    /// commands' prompt+echo+answer, the trailing prompt, and the
    /// closing census pinning delivery + drain + clean state.
    /// (Guest serial text interleaves mid-line -- persona needles
    /// assert the `[guest]` fragments' content, which is intact.)
    #[test]
    fn log_records_the_exchange() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w24 hvc0in staged n=34",
            "[vmm_smoke] w22 virtio-console present: pci 00:05.0 id 0x1043",
            "[VMM][hvc0] w22-con-rx e2e-mark-0x022",
            "[VMM][hvc0] echo w24hvc0-ok",
            "[VMM][hvc0] cat /proc/version",
            "veridian-ldd guest: w24 hvc0init mounts=0",
            "veridian-ldd guest: w24 hvc0init hvc0 open",
            "veridian-ldd guest: w24 hvc0init rx n=26 data=w22-con-rx e2e-mark-0x022",
            "veridian-ldd guest: w24 hvc0init shell exec",
            "[VMM][hvc0] sh: can't access tty; job control turned off",
            "[VMM][hvc0] ~ # echo w24hvc0-ok",
            "[VMM][hvc0] w24hvc0-ok",
            "[VMM][hvc0] ~ # cat /proc/version",
            "[VMM][hvc0] Linux version 7.1.13 (buildroot@buildroot)",
            "[VMM][hvc0] ~ # ",
            "[vmm_smoke] w22con done:",
            "[vmm_smoke] w24hvc0 done: cmdst=34",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // The closing census carries the exchange counters --
        // all 60 staged bytes delivered and drained.
        let census = log
            .lines()
            .filter(|l| l.contains("w22con done:"))
            .last()
            .expect("missing w22con census");
        let field = |line: &str, name: &str| -> u64 {
            let at = line
                .find(name)
                .unwrap_or_else(|| panic!("census missing {name}"));
            line[at + name.len()..]
                .split(|c: char| c == ',' || c == ' ')
                .find(|s| !s.is_empty())
                .unwrap_or("0")
                .parse()
                .unwrap_or(0)
        };
        assert_eq!(field(census, "present="), 1, "console fn never presented");
        assert_eq!(field(census, "rxst="), 26, "the 26-byte greeting staged");
        assert_eq!(
            field(census, "rxb="),
            60,
            "all 60 staged bytes (greeting + script) must deliver"
        );
        assert_eq!(
            field(census, "rxpend="),
            0,
            "staged RX bytes must fully drain"
        );
        assert!(
            field(census, "rxk=") >= 1,
            "no RX doorbell -- guest never posted buffers"
        );
        assert!(
            field(census, "txk=") >= 1,
            "no TX doorbell -- guest never wrote hvc0"
        );
        assert!(
            field(census, "txb=") >= 366,
            "guest TX bytes must cover echoes + answers + prompt"
        );
        assert!(
            field(census, "lines=") >= 9,
            "[VMM][hvc0] lines must cover echoes + job note + answers"
        );
        assert_eq!(field(census, "serr="), 0, "service errors must be zero");
        assert_eq!(field(census, "nrst="), 0, "NEEDS_RESET must not latch");
        // The staged-input census: the script's 34 bytes.
        let cmd = log
            .lines()
            .filter(|l| l.contains("w24hvc0 done:"))
            .last()
            .expect("missing w24hvc0 census");
        assert_eq!(field(cmd, "cmdst="), 34, "the 34-byte script staged");
        // Ordering: stage -> ldisc echo -> open -> read marker ->
        // shell -> answer.
        let stage = log.find("w24 hvc0in staged n=34").expect("no stage");
        let echo = log.find("[VMM][hvc0] echo w24hvc0-ok").expect("no echo");
        let open = log.find("w24 hvc0init hvc0 open").expect("no open marker");
        let answer = log.find("[VMM][hvc0] w24hvc0-ok").expect("no answer");
        assert!(stage < echo, "the script must stage before it echoes");
        assert!(echo < open, "input lands before the persona opens");
        assert!(open < answer, "the shell's answer follows the open");
    }

    // ---- Docs + bookkeeping --------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "virtio-console",
            "push_rx",
            "rxq",
            "hvc0",
            "com1_raw",
            "uclibc",
            "radix-12",
            "[VMM][hvc0]",
            "w24hvc0-ok",
            "cmdst=34",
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
            tracker.contains("| w24-hvc0-input |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w24_hvc0_input\"",
            "\"| w24-hvc0-input |\"",
            "pub mod r_w24_hvc0_input;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-hvc0-input", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-hvc0-input/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w24_hvc0_input;"));
        assert!(successor_admits("| w24-hvc0-input |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(HVC0INIT).is_ascii(), "hvc0-init US-ASCII");
        assert!(read_anchor(PACK).is_ascii(), "pack script US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "sidecar US-ASCII");
    }
}
