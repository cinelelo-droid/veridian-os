//! Pins for lane `w25-guest-shell` -- the FIRST interactive
//! getty/login shell session on the virtio-console port. Prior
//! lanes proved the console byte exchange (w22 output, w24 staged
//! input into a dup2'd `sh -i`); this lane proves the port becomes
//! a real controlling-tty session: busybox init respawns getty on
//! hvc0, getty+login emit `veridian-ldd login:` on the wire, the
//! host-side feed answers `root` over the input door only after
//! the prompt lands, the login shell spawns (no "can't access tty"
//! fallback -- the w24 lane's verdict this session is not), and
//! the canned `id`/`uname -a`/`echo` commands pace one per `# `
//! prompt tail with their stdout riding the transmitq back
//! verbatim. `poweroff -f` closes the session through the S5 door
//! the acpi-poweroff lane armed.
//!
//!   * STAGE (`vmm_smoke/src/linux_leg.rs`): `W25_SH_*` script
//!     consts (user/pass/script lines) pushed through the ONE
//!     `push_rx` door by `W25ShFeed`/`w25_sh_step` -- every push
//!     keys on fresh output observed in the sink's new rolling
//!     `tail[128]` window (`tail_has`/`tail_ends`; the `mark`
//!     byte-count gate means a static tail never re-fires);
//!     `w25sh done:` census at every `w22con done:` site.
//!   * GUEST (`tools/linux-guest/src/w25-shell-init.c`, uclibc
//!     static via `pack-w25-guest-shell-initramfs.sh`): /init
//!     member-swap drains the boot-time staged bytes (w22 greeting
//!     + w24 script share the rx FIFO -- left queued they would
//!     reach getty's username read as bogus logins), closes the
//!     port, execs /sbin/init; the packed /etc/inittab respawns
//!     `getty -L hvc0 0 vt100` (stock GETTY_PORT=console would bind
//!     ttyS0 -- /dev/console is the 16550 UART here, not hvc0).
//!   * Evidence: `[VMM][hvc0] veridian-ldd login: ` -> `root` echo
//!     -> `# id` -> `uid=0(root) gid=0(root)` -> `uname -a`/`echo
//!     w25sh-shell-ok` answers -> `# poweroff -f` -> `w25 s5 door
//!     wr`; closing census `stg=4 seq=4 fed=49`.
//!
//! Canonical evidence:
//! `kernel/logs/w25-guest-shell/carrier-release.host-smp1-m768.log`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const SHELL_INIT: &str = "tools/linux-guest/src/w25-shell-init.c";
    const PACK: &str = "tools/linux-guest/pack-w25-guest-shell-initramfs.sh";
    const LOG: &str = "kernel/logs/w25-guest-shell/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W25_GUEST_SHELL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-guest-shell.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_guest_shell.rs";

    // ---- Model: the feed rides the one staged-input door ----------

    /// Every session byte goes through `push_rx` -- the lane adds
    /// ZERO console.rs bytes; the feed is a leg-side caller of the
    /// channel w22/w24 already proved.
    #[test]
    fn feed_is_the_single_push_rx_door() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25_SH_USER: &[u8] = b\"root\\n\";",
            "const W25_SH_PASS: &[u8] = b\"veridian\\n\";",
            "const W25_SH_SCRIPT: &[&[u8]] = &[",
            "b\"id\\n\",",
            "b\"uname -a\\n\",",
            "b\"echo w25sh-shell-ok\\n\",",
            "b\"poweroff -f\\n\",",
            "con.push_rx(offer)",
            "[vmm_smoke] w25sh feed stg=",
            "[vmm_smoke] w25sh feed push_rx refused",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The merged lanes' staged bytes still ride untouched --
        // the persona drains them at init level, nothing re-aims.
        assert_eq!(
            leg.matches("w22_con.push_rx(W22_RX_GREET)").count(),
            1,
            "the greeting must stage through the single w22 door"
        );
        assert_eq!(
            leg.matches("w22_con.push_rx(W24_HVC0_CMD)").count(),
            1,
            "the w24 script must stage exactly once"
        );
    }

    /// The tail window: the sink keeps the trailing 128 TX bytes so
    /// the feed can key pushes on observed wire text -- `tail_has`
    /// (mid-window context) and `tail_ends` (the freshest bytes,
    /// the prompt checks).
    #[test]
    fn sink_tail_window_present() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "tail: [u8; 128],",
            "tail_len: usize,",
            "fn tail_has(&self, needle: &[u8]) -> bool {",
            "fn tail_ends(&self, needle: &[u8]) -> bool {",
            "self.tail.copy_within(1.., 0);",
            "tail: [0; 128],",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
    }

    /// The feed state machine + callsites: step after the serviced
    /// exit block's tx/rx polls, after the doorbell service, and on
    /// the park polls; census at every `w22con_done` site.
    #[test]
    fn feed_steps_and_census_sites() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W25ShFeed {",
            "mark: u64,",
            "fn w25_sh_step(feed: &mut W25ShFeed, con: &mut console::VirtioConsole, sink: &W22ConSink)",
            "sink.txb == feed.mark",
            "sink.tail_ends(b\"login:\")",
            "sink.tail_has(b\"Password:\")",
            "sink.tail_ends(b\"# \")",
            "sink.tail_has(b\"ncorrect\")",
            "fn w25sh_done(feed: &W25ShFeed)",
            "print(\"[vmm_smoke] w25sh done: stg=\");",
            "con_feed: &'a mut W25ShFeed,",
            "w25_sh_step(&mut w25_sh_feed, w22_con, &w22_sink);",
            "w25_sh_step(p.con_feed, p.con, p.con_sink);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // Three step callsites: serviced exits, the doorbell arm,
        // the park poll.
        assert_eq!(
            leg.matches("w25_sh_step(").count() - 1, // minus the def
            3,
            "the feed must step at every service site"
        );
        assert_eq!(
            leg.matches("w25sh_done(&w25_sh_feed);").count(),
            3,
            "the lane census must print at every w22con_done site"
        );
    }

    // ---- Guest persona --------------------------------------------

    /// The static /init persona: com1_raw markers first, bounded
    /// O_NONBLOCK hvc0 open, the staged-byte drain (the w22+w24
    /// bytes reach the port before getty would), close + exec of
    /// the real /sbin/init -- never a dup2'd shell shortcut.
    #[test]
    fn guest_persona_contract() {
        let init = read_anchor(SHELL_INIT);
        for needle in [
            "w25 shellinit begin",
            "w25 shellinit mounts=%d",
            "com1_raw",
            "ioperm(0x3f8, 8, 1)",
            "O_RDWR | O_NOCTTY | O_NONBLOCK",
            "w25 shellinit hvc0 open",
            "w25 shellinit drain n=%d lines=%d",
            "makedev(229, 0)",
            "close(hvc);",
            "w25 shellinit init exec",
            "execl(\"/sbin/init\", \"init\", (char *)NULL)",
            "w25 shellinit park",
        ] {
            assert!(init.contains(needle), "w25-shell-init.c missing {needle}");
        }
        let pack = read_anchor(PACK);
        for needle in [
            "w25-shell-init.c",
            "uclibc",
            "radix-12",
            "/init",
            "etc/inittab",
            "hvc0::respawn:/sbin/getty -L hvc0 0 vt100",
            "swapped init + etc/inittab members",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    // ---- Canonical log evidence -----------------------------------

    /// The committed carrier log records the whole session
    /// verbatim: staged bytes echoed, persona markers on the serial
    /// door, the drain census, getty's prompt on the wire, the
    /// username echo, the shell's `# ` prompt, every command's
    /// prompt+echo+answer, the poweroff's S5 door, and the closing
    /// census pinning stage+freshness+delivery.
    #[test]
    fn log_records_the_session() {
        let log = read_anchor(LOG);
        for needle in [
            "[vmm_smoke] w24 hvc0in staged n=34",
            "[vmm_smoke] w22 virtio-console present: pci 00:05.0 id 0x1043",
            "[VMM][hvc0] w22-con-rx e2e-mark-0x022",
            "[VMM][hvc0] echo w24hvc0-ok",
            "[VMM][hvc0] cat /proc/version",
            // The drain census rides hvc0 itself -- the serial-door
            // `veridian-ldd guest:` marks byte-interleave with the
            // kernel's console=ttyS0 printk stream on this UART.
            "[VMM][hvc0] w25 shellinit drain n=60 lines=3",
            "[VMM][hvc0] VeridianOS LDD guest",
            "[vmm_smoke] w25sh feed stg=1 seq=0 n=5",
            // getty's own \r line discipline prefixes this line on
            // the wire -- the verbatim text is `] \rveridian-ldd
            // login: root\r\r`, so the needle drops the prefix.
            "veridian-ldd login: root",
            "[vmm_smoke] w25sh feed stg=3 seq=1 n=3",
            "[VMM][hvc0] # id",
            "[VMM][hvc0] uid=0(root) gid=0(root)",
            "[VMM][hvc0] # uname -a",
            "[VMM][hvc0] Linux veridian-ldd 7.1.13",
            "[VMM][hvc0] # echo w25sh-shell-ok",
            "[VMM][hvc0] w25sh-shell-ok",
            "[VMM][hvc0] # poweroff -f",
            "[vmm_smoke] w25 s5 door wr",
            "[vmm_smoke] w22con done:",
            "[vmm_smoke] w25sh done: stg=4 seq=4 tries=1 fed=49",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
        // The controlling-tty proof: this session never prints the
        // w24 lane's job-control fallback -- getty handed the port
        // over as a real ctty.
        assert!(
            !log.contains("can't access tty"),
            "a getty/login session owns its controlling tty"
        );
        // Ordering on the wire: the staged bytes' ldisc echoes ->
        // the persona's drain census -> the issue banner -> the
        // username push -> the prompt+echo fusion -> the answers ->
        // the S5 door -> the lane census.
        let greet = log.find("e2e-mark-0x022").expect("no greeting echo");
        let drain = log.find("w25 shellinit drain n=60").expect("no drain");
        let banner = log.find("VeridianOS LDD guest").expect("no issue banner");
        let fed = log.find("w25sh feed stg=1").expect("no user feed");
        let login = log.find("veridian-ldd login: root").expect("no login");
        let answer = log.find("uid=0(root)").expect("no id answer");
        let door = log.find("w25 s5 door wr").expect("no S5 door");
        let done = log.find("w25sh done: stg=4").expect("no census");
        assert!(greet < drain, "staged bytes echo before the drain");
        assert!(drain < banner, "the drain precedes getty's banner");
        assert!(banner < fed, "getty runs before the feed answers");
        assert!(fed < login, "the echoed username follows the push");
        assert!(login < answer, "the answers follow the login");
        assert!(answer < door, "the session completes before poweroff");
        assert!(door < done, "the S5 door precedes the census");
    }

    // ---- Docs + bookkeeping ----------------------------------------

    /// The lane doc names the mechanism + evidence verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "virtio-console",
            "push_rx",
            "getty",
            "login",
            "hvc0",
            "inittab",
            "com1_raw",
            "uclibc",
            "[VMM][hvc0]",
            "w25sh-shell-ok",
            "fed=",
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
            tracker.contains("| w25-guest-shell |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_guest_shell\"",
            "\"| w25-guest-shell |\"",
            "pub mod r_w25_guest_shell;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-guest-shell", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-guest-shell/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w25_guest_shell;"));
        assert!(successor_admits("| w25-guest-shell |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(LANE_DOC).is_ascii(), "lane doc US-ASCII");
        assert!(read_anchor(SHELL_INIT).is_ascii(), "shell-init US-ASCII");
        assert!(read_anchor(PACK).is_ascii(), "pack script US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "sidecar US-ASCII");
    }
}
