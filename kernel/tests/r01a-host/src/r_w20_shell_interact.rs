//! Pins for lane `w20-shell-interact` -- the guest shell
//! interaction e2e: the buildroot initramfs `/init` ends
//! `exec /bin/sh < /dev/console > /dev/console 2>&1`, so a
//! busybox `ash` opens the console, arms the 16550's RDAI,
//! and emits its interactive prompt on ttyS0. This lane feeds
//! a probe script through the staged-input channel (the w14
//! `queue_staged` mechanism, gated on `rdai_armed()` and an
//! unmasked RTE[4]) and censuses the round-trip: staged bytes
//! in, RX drains, TX bytes out, the response line content.
//!
//! OUTCOME (named bound, committed): the shell spawns -- pid1's
//! task-walk comm reads "sh" parked in interruptible sleep --
//! but the guest's console-open path never engages the modeled
//! UART: zero non-THR register writes after exit 5568, RDAI
//! never latches, the 52-byte script stays queued (scq=0), and
//! /init's three sinks (/dev/console, /dev/ttyS0, /dev/kmsg)
//! all stay silent. Bound class: console-open gap --
//! discriminated against interrupt-class and wait-class in
//! docs/tracku/W20_SHELL_INTERACT.md. The committed carrier log
//! is the evidence; the carrier_log test pins its signature.
//!
//! MECHANISM (zero kernel/src bytes -- the w13 staged-input +
//! RDAI-intr doors are already provisioned; this lane is a
//! probe script + census):
//!
//! * `W20_SCRIPT` -- `echo w20-alive\n` + `cat /proc/version\n`
//!   + `ls /\n` + `echo w20-done\n`, queued behind the w15 net
//!   bytes in FIFO order and ahead of the w17 reboot driver
//!   (which is re-gated on `w20_script_off == len`) so the
//!   scripted reset doors stay the terminal command;
//! * two feed sites (the serviced-exit block and
//!   `w15_park_service` while pid-1 parks in `futex_wait`),
//!   both `queue_staged` one byte per pass under the same
//!   dual-door gate every console-RX staged input uses;
//! * `w20_script_off = 0` on the reset commit so the rebooted
//!   guest's own `/bin/sh` gets its own round-trip before the
//!   reboot bytes land;
//! * token scans in the TX line flush AND the `uart.pending()`
//!   tail flush count `[guest]` lines carrying `w20-alive` /
//!   `w20-done` (the staged bytes' guest-side execution
//!   evidence) and `/ #` prompt emissions (the interactive
//!   spawn's marker -- it never ends in a newline, so it
//!   prefixes the line it opens);
//! * the bound discriminators: a bounded `w20 uwr` non-THR
//!   register-write tracer (proves no read-side open ever ran)
//!   and the `urd` per-register read census (probe/printk
//!   polling shape vs a bound driver's RX/LSR reader profile);
//! * `w20_census_print` reports `scq` (uart-accepted staged
//!   bytes), `script` (cursor off/len), `rx_lines`, `prompt`,
//!   `ier` (traced write count), `urd` at the park-halt
//!   waypoint and the end-of-run census.
//!
//! The carrier log is the census: `[guest]` lines carry the
//! shell's own prompt and the probe commands' guest-side
//! output verbatim; every claim cites a committed line.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W20_SHELL_INTERACT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w20-shell-interact.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w20-shell-interact/carrier-release.host-smp1-m768.log";

    /// The feed mechanism: the script bytes, the dual-door
    /// gating (rdai_armed + unmasked RTE[4]) in the serviced
    /// exit block, the w17 reboot driver re-gated behind the
    /// probe so staged input stays FIFO-ordered (w14 -> w15 ->
    /// w20 -> w17), and the reset re-feed.
    #[test]
    fn probe_feed_mechanism() {
        let leg = read_anchor(LEG);
        for needle in [
            "const W20_SCRIPT: &[u8] =",
            "b\"echo w20-alive\\ncat /proc/version\\nls /\\necho w20-done\\n\";",
            "let mut w20_script_off = 0usize;",
            "let mut w20_scq = 0u64;",
            "let mut w20_rx_lines = 0u64;",
            "let mut w20_prompt = 0u64;",
            "w20_script_off < W20_SCRIPT.len()",
            "&& w15_script_off == W15_SCRIPT.len()",
            "&& w20_script_off == W20_SCRIPT.len()",
            "*p.w20_script_off < p.w20_script.len()",
            "&& *p.w15_script_off == p.w15_script.len()",
            "&& *p.w20_script_off == p.w20_script.len()",
            "w20_script_off = 0;",
            /* Re-aim (w21-console-open): paced one-byte slices */
            "uart_rx.queue_staged(&W20_SCRIPT[w20_script_off..w20_script_off + 1])",
            "w20_script: W20_SCRIPT,",
            "w20_script_off: &mut w20_script_off,",
            "w20_scq: &mut w20_scq,",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The census mechanism: the token/prompt scans on both the
    /// line flush and the `uart.pending()` tail, the census
    /// print fn (scq/script/rx_lines/prompt + the ier write-log
    /// count + the per-register read histogram), the bound
    /// tracers, and both call sites.
    #[test]
    fn census_mechanism() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w20_census_print(",
            "\"[vmm_smoke] w20 done: scq=\"",
            "\" rx_lines=\"",
            "\" prompt=\"",
            "\" ier=\"",
            "\" urd=\"",
            ".contains(\"w20-alive\")",
            ".contains(\"w20-done\")",
            ".contains(\"/ #\")",
            "w20_rx_lines += 1;",
            "w20_prompt += 1;",
            "let mut w20_urd = [0u64; 8];",
            "w20_urd[uoff & 7] += 1;",
            "[vmm_smoke] w20 uwr off=",
            "let mut w20_ier_log = 0u64;",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // The census prints at the park-halt waypoint AND the
        // end-of-run block -- two call sites minimum.
        assert!(
            leg.matches("w20_census_print(").count() >= 3,
            "w20 census print call sites missing"
        );
    }

    /// The committed carrier log carries the bound signature
    /// verbatim: /init completed (pfprobe continued), pid1's
    /// comm decodes "sh" parked interruptibly, the traced port
    /// writes exist but end at the boot phase, the staged ledger
    /// is all-zero, and the w20 census reports the honest
    /// named bound.
    #[test]
    fn carrier_log_bound_signature() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "pfprobe continued",
            "w15 excd vec=0xe rip=0x40216f",
            "w16 task pid=1 comm=0x68730x0 st=0x1",
            "w20 uwr off=1 v=0x0 @exit=5568",
            "w13 done: rx_delivered=0 rbr_reads=4 oe=0 irq_edges=0 inj4=0 armed=0",
            "w4 run done: exits=16429 guest_bytes=1713",
            "w20 done: scq=0 script=0/52 rx_lines=0 prompt=0 ier=48 urd=4,13,498,2,2,1725,3,3",
            "w18 nr=59 seen=2 done=0",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // The bound signature: the last traced register write is
        // boot-phase -- no `w20 uwr` line lands after pfprobe's
        // `continued` marker (the console-open gap).
        let last_uwr = log.rfind("w20 uwr off=").unwrap();
        let pf_done = log.find("pfprobe continued").unwrap();
        let last_uwr_exit = log[last_uwr..]
            .find("@exit=")
            .and_then(|i| {
                log[last_uwr + i + 6..]
                    .split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|s| s.parse::<u64>().ok())
            })
            .unwrap();
        assert!(last_uwr_exit < 8000, "post-boot uart write seen");
        assert!(pf_done > 0);
        // Zero post-init `[guest]` content: the pfprobe-continued
        // marker is the LAST guest line in the log.
        let last_guest = log.rfind("[guest]").unwrap();
        assert!(
            log[last_guest..last_guest + 200].contains("pfprobe continued"),
            "post-init console output appeared"
        );
    }

    /// Docs carry the staged-input mechanism, the probe script,
    /// the prompt evidence, and the census verbatim.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w20-shell-interact",
            "queue_staged",
            "W20_SCRIPT",
            "rdai_armed",
            "exec /bin/sh",
            "w20 done",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w20-shell-interact |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w20_shell_interact\"",
            "\"| w20-shell-interact |\"",
            "pub mod r_w20_shell_interact;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w20-shell-interact", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w20-shell-interact/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w20_shell_interact.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w20_shell_interact;"));
        assert!(successor_admits("| w20-shell-interact |"));
    }
}
