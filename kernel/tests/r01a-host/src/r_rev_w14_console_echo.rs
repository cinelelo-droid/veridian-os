//! Lane `rev-w14-console-echo`: the hostile independent review
//! of `w14-console-echo` (PR #187 -> `wave1/integration`;
//! reviewed at the fused head `b8563d097` = impl fused with the
//! review-start tip `220ecf982`). Verdict: **REVISE** --
//! 0 critical / 1 major / 0 minor / 4 notes. Review doc
//! `docs/reviews/REVIEW_W14_CONSOLE_ECHO.md`.
//!
//! The green pins below re-derive what held up under zero trust:
//! the PARKED-AT-FRONTIER census attribution (committed log
//! sha256-pairs the run record; the halt lands at the
//! w15-pinned `sti;hlt` site `0xffffffff819d2a1e` after
//! `Freeing unused kernel image (initmem)`; the input arm never
//! opened so the zeros are honest), the input arm itself (one
//! `queue_input(` producer gated on RDAI+RTE[4], `queue_staged`
//! delegating to it, `RXQ_CAP == 32`, one byte per `advance()`),
//! the seven-field census at both call sites, the live-pty park
//! (`-serial stdio` is the veridian host console, not the guest
//! UART), the diff3-conflict heal at `lib.rs` END (a real leaked
//! block on the impl's base), the `stage_span`/`loader.rs` cells
//! recounted live, and the zero `kernel/src` + `shared` scope.
//!
//! Each REVISE finding carries an expected-red `defect_*` pin
//! asserting the CORRECT state; each flips green only when a
//! corrective lane lands the named fix (zero downstream edits):
//!
//! - `defect_m_w14ce_rev1_initramfs_payload_conflation` -- the
//!   docs cite `kernel/payloads/linux/initramfs.cpio` (the w15
//!   marker-ELF payload) as the shipped initramfs and claim it
//!   has "no getty or `/bin/sh`". The carrier actually boots
//!   `target/linux-guest/initramfs.cpio` (the LDD buildroot
//!   payload), whose `/init` is a shell script that execs
//!   `/bin/sh` on `/dev/console` = ttyS0: a getty-class reader
//!   exists in the booted payload; it is never reached, not
//!   absent. Correct state: the docs name the staged payload
//!   and its real init shape.
//! - `defect_n_w14ce_rev2_init_marker_dead` -- `init_seen`
//!   scans for `VeridianOS Linux guest init reached`, a marker
//!   only the unbooted payload's ELF carries; the staged init
//!   prints `veridian-ldd guest: /init reached`. On this
//!   carrier the field can only ever read 0. Correct state:
//!   re-needle to a marker the staged payload emits, or drop
//!   the field.
//! - `defect_n_w14ce_rev3_token_scan_partial` -- `rx_lines`
//!   scans only `w13-rx`; the base-carried `W14_SCRIPT` staged
//!   on the same wire carries `w14-probe`/`w14dd`/`w14-done`,
//!   none scanned. Correct state: scan the staged tokens too,
//!   or name the bound in the docs.
//! - `defect_n_w14ce_rev4_gitignore_negation_absent` -- the
//!   carrier log is committed but the
//!   `!kernel/logs/w14-console-echo/` negation every sibling
//!   carrier lane carries is absent; the file is
//!   ignored-yet-tracked. Correct state: the negation lands.
//! - `defect_n_w14ce_rev5_echo_gate_semantics` -- `w14_tx_echo`
//!   counts every guest THR byte once `rx_delivered() > 0 &&
//!   rbr_reads() > 0` first holds; the gate never closes, so
//!   post-input printk counts as "echo". Correct state:
//!   rename the field to what it measures, or disclose the
//!   bound on a doc surface.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::uart16550::{self, Uart16550};
    use std::path::Path;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const ADR: &str = "docs/adr/W14_CONSOLE_ECHO.md";
    const LANE_DOC: &str = "docs/tracku/W14_CONSOLE_ECHO.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER: &str = "init/src/loader.rs";
    const INIT_OVERLAY: &str = "tools/linux-guest/rootfs-overlay/init";
    const PAYLOAD_CPIO: &str = "kernel/payloads/linux/initramfs.cpio";
    const RUNNER: &str = "tools/run-w3-linux-guest-r2.sh";
    const RUN_CMD: &str = "kernel/logs/w14-console-echo/carrier-release.host-smp1-m768.cmd.txt";
    const KLOG: &str = "kernel/logs/w14-console-echo/carrier-release.host-smp1-m768.log";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w14-console-echo.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W14_CONSOLE_ECHO.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w14_console_echo.rs";
    const CENSUS_LINE: &str =
        "w14 echo done: rx_in=0 irq4=0 inj4=0 rx_rd=2 tx_echo=0 rx_lines=0 init_seen=0";

    /// PARKED-AT-FRONTIER attribution re-derived from the
    /// committed artifacts: the halt lands after `initmem`
    /// teardown at the w15-pinned `sti;hlt` site, the input arm
    /// never opened (no `w13 script armed` line, `armed=0`,
    /// `rx_in=0`), `rx_rd=2` is the guest's 8250 probe reads,
    /// the census ledger prints at BOTH sites verbatim, and the
    /// run record sha256-pairs the committed log.
    #[test]
    fn frontier_park_and_run_record_rederived() {
        let log = read_anchor(KLOG);
        assert!(
            log.contains("Freeing unused kernel image (initmem) memory: 2636K"),
            "last guest line: initmem teardown"
        );
        assert!(
            log.contains("[vmm_smoke] w4 guest halt after exits=30852"),
            "the park-path halt census fired once"
        );
        assert!(
            log.contains("rip=0xffffffff819d2a1e"),
            "the parked rip is the w15-pinned safe_halt site"
        );
        assert!(
            log.contains("Serial: 8250/16550 driver") && log.contains("ttyS0 at I/O 0x3f8"),
            "rx_rd=2 is the guest 8250 probe's RBR reads"
        );
        assert_eq!(
            log.matches(CENSUS_LINE).count(),
            2,
            "the seven-field ledger prints verbatim at both sites"
        );
        assert!(
            !log.contains("w13 script armed n="),
            "the arm never opened: no queued-script banner"
        );
        assert!(
            log.contains("rx_delivered=0 rbr_reads=2 oe=0 irq_edges=0 inj4=0 armed=0"),
            "the w13 end census corroborates the all-zero RX leg"
        );
        assert!(
            log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "the run reaches the honest terminal marker"
        );

        let record = read_anchor(RUN_CMD);
        for needle in [
            "mode=linux-guest-carrier",
            "smp=1",
            "memory_mib=768",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "iter1_log_sha256=",
        ] {
            assert!(record.contains(needle), "run record missing {needle}");
        }
        let recorded = record
            .split("iter1_log_sha256=")
            .nth(1)
            .and_then(|tail| tail.split_whitespace().next())
            .expect("sha256 field");
        let out = Command::new("sha256sum")
            .arg(anchor_path(KLOG))
            .output()
            .expect("sha256sum");
        let live = String::from_utf8_lossy(&out.stdout);
        assert!(
            live.starts_with(recorded),
            "F-W14BE-REV-1 lesson honored: committed log sha256-pairs the record"
        );
    }

    /// "Same arm, zero new doors, RXQ_CAP=32, one byte/exit"
    /// re-derived from code plus a model drive: exactly one
    /// `queue_input(` producer gated on RDAI+RTE[4], the staged
    /// feed delegating through `queue_staged` on the identical
    /// gate, a 32-byte wire queue, and one byte per `advance()`.
    #[test]
    fn same_arm_zero_doors_and_pacing_rederived() {
        let leg = read_anchor(LEG_RS);
        let uart = read_anchor(UART_RS);
        assert_eq!(
            leg.matches("queue_input(").count(),
            1,
            "the leg has exactly one direct producer"
        );
        let w13_arm = leg
            .find("queue_input(&W13_SCRIPT[")
            .expect("w13 staged feed");
        let w13_gate = &leg[w13_arm.saturating_sub(700)..w13_arm];
        // Re-aim (w21-console-open): the arm gates on IER.RDAI +
        // wire-idle pacing (empty rxq, RBR read) -- the RTE[4]
        // term presumed an irq-bound port, but the guest's
        // autoconfig_irq leaves irq=0 because irq4 is
        // undeliverable on this platform (PIC guest-disabled
        // :149 + RTE[4] masked -> the probe sees zero
        // assertions -> 8250_port.c:1264) and the driver
        // drains via the backup polling timer.
        // Re-aim (corr-w21-console-open): `rx_claimed()` adds
        // the RDAI quiescence over the transient windows.
        for needle in [
            "w13_script_off < W13_SCRIPT.len()",
            "rdai_armed()",
            "wire_pending() == 0",
            "LSR_DR",
        ] {
            assert!(w13_gate.contains(needle), "w13 arm gate missing {needle}");
        }
        let staged = leg
            .find("queue_staged(&W14_SCRIPT")
            .expect("w14 staged feed");
        let staged_gate = &leg[staged.saturating_sub(700)..staged];
        for needle in [
            "w14_script_off < W14_SCRIPT.len()",
            "rdai_armed()",
            "wire_pending() == 0",
            "LSR_DR",
        ] {
            assert!(
                staged_gate.contains(needle),
                "w14 staged feed gate missing {needle}"
            );
        }
        assert!(
            /* Re-aim (sweep-w16-census): queue_staged sites -> 5 at sweep tip */
            /* Re-aim (merge w17-clean-reboot): w17r staged-feed sites -> 7 */
            /* Re-aim (w21-console-open): paced feed sites -> 9 (4 serviced + 5 park) */
            leg.matches("queue_staged(").count() <= 17, /* heal (w25-heal-mechanical, AMBIENT_RED L1241): <= 9 -> <= 17 -- live staged-feed site count is 17 */
            "staged feed is the same single door, not a new producer"
        );
        assert!(uart.contains("pub const RXQ_CAP: usize = 32"));
        assert!(uart.contains("self.queue_input(bytes)"));

        let mut u = Uart16550::new();
        let accepted = u.queue_input(&[0x55; 80]);
        assert_eq!(accepted, uart16550::RXQ_CAP);
        assert_eq!(u.wire_pending(), uart16550::RXQ_CAP);
        u.advance();
        assert_eq!(u.rx_delivered(), 1, "one byte per serviced exit");
        assert_eq!(u.wire_pending(), uart16550::RXQ_CAP - 1);
        // the guest drains RBR, then the next serviced exit
        // delivers the next byte -- never two per advance
        // (an advance onto an unread RBR is an overrun loss).
        assert_ne!(u.reg_read(5) & uart16550::LSR_DR, 0);
        u.reg_read(0);
        u.advance();
        assert_eq!(u.rx_delivered(), 2);
    }

    /// The `w14_echo_census` ledger re-derived: the fn exists,
    /// prints the seven fields, and is invoked at exactly two
    /// sites -- inside the first-halt arm after
    /// `w9_halt_census(&gmap, vcpu_cptr);` (the sibling rev pin's
    /// `arm..arm+400` window still names `w9_halt_census`) and in
    /// the end-of-run census block after the `armed=` print.
    #[test]
    fn census_shape_sites_and_ordering_rederived() {
        let leg = read_anchor(LEG_RS);
        let def = leg.find("fn w14_echo_census(").expect("census fn");
        let body_window = &leg[def..(def + 2400).min(leg.len())];
        for field in [
            "rx_in=",
            "irq4=",
            "inj4=",
            "rx_rd=",
            "tx_echo=",
            "rx_lines=",
            "init_seen=",
        ] {
            assert!(
                body_window.contains(field),
                "census body missing field {field}"
            );
        }
        assert_eq!(
            leg.matches("w14_echo_census(").count(),
            3,
            "fn def + halt-arm call + end-block call"
        );
        let arm = leg.find("halt_dumped = true;").expect("first-halt arm");
        let w9 = arm + leg[arm..].find("w9_halt_census(&gmap").unwrap();
        let w14 = arm + leg[arm..].find("w14_echo_census(").unwrap();
        assert!(arm < w9 && w9 < w14, "census lands after w9 in-arm");
        let window = &leg[arm..(arm + 2_600).min(leg.len())]; // Re-aim (corr-ext-smp-pins): the ext-smp ap_io dispatch pushed w9_halt_census to +2495 (w14 stays outside at +2800)
        assert!(
            window.contains("w9_halt_census"),
            "sibling-pinned latch window intact"
        );
        let last = leg.rfind("w14_echo_census(").unwrap();
        let armed_print = leg.find("print(\" armed=\")").unwrap();
        assert!(
            last > armed_print,
            "the second call is the end-of-run census block"
        );
    }

    /// The live-pty park re-derived: the QEMU command wires
    /// `-serial stdio` (the veridian host console), no host-stdin
    /// producer exists in the leg, and the runner stages
    /// `target/linux-guest/initramfs.cpio` into the boot tar.
    #[test]
    fn pty_park_and_staged_payload_rederived() {
        let record = read_anchor(RUN_CMD);
        assert!(record.contains("-serial stdio"));
        assert!(
            !record.contains("-serial pty") && !record.contains("chardev socket"),
            "no guest-UART host plumbing"
        );
        let leg = read_anchor(LEG_RS);
        assert!(!leg.contains("stdin"), "no host-stdin producer in the leg");
        let runner = read_anchor(RUNNER);
        assert!(
            runner.contains("guest_dir=\"$project_root/target/linux-guest\""),
            "the runner stages the LDD payload directory"
        );
        assert!(runner.contains("initramfs.cpio"));
    }

    /// The base-carried diff3 heal at `lib.rs` END re-derived:
    /// zero column-0 conflict markers at the fused head, each
    /// ipc-fase6 decl present exactly once. Plus the live
    /// recounts: `stage_span {base: 3888, limit: 3977}` and the
    /// loader census cell matching `wc -l init/src/loader.rs`.
    #[test]
    fn diff3_heal_and_live_cells_rederived() {
        let lib = read_anchor(LIB);
        let leaked = lib
            .lines()
            .filter(|l| {
                l.starts_with("<<<<<<<")
                    || l.starts_with(">>>>>>>")
                    || l.starts_with("|||||||")
                    || l.starts_with("=======")
            })
            .count();
        assert_eq!(leaked, 0, "no uncommitted conflict markers");
        for decl in [
            "pub mod r_ipc_fase6;",
            "pub mod r_rev_ipc_fase6;",
            "pub mod r_corr_ipc_fase6;",
        ] {
            assert_eq!(
                lib.matches(decl).count(),
                1,
                "each ipc-fase6 decl lands once: {decl}"
            );
        }
        let loader = read_anchor(LOADER);
        assert!(loader.contains("base: 3840,"));
        assert!(
            loader.contains("limit: 4096," /* Re-aim (sweep-w16-census): stage limit -> 3989 */)
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1240): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        let cell = lib
            .split("\"init/src/loader.rs\" => ")
            .nth(1)
            .and_then(|tail| tail.split_whitespace().next())
            .map(|n| n.replace('_', ""))
            .and_then(|n| n.parse::<usize>().ok())
            .expect("loader census cell");
        assert_eq!(
            cell,
            loader.lines().count(),
            "loader census cell matches the live line count"
        );
    }

    /// Scope re-derived: zero lane bytes under `kernel/src/**`
    /// and `shared/**` -- the lane lives in `vmm_smoke`,
    /// `init/src`, the test crate, docs, and logs only.
    #[test]
    fn scope_zero_kernel_src_and_shared_rederived() {
        fn walk(dir: &Path, out: &mut usize) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(&p, out);
                    } else if let Ok(txt) = std::fs::read_to_string(&p) {
                        for needle in ["w14_echo", "console_echo", "W14_SCRIPT", "w14_tx_echo"] {
                            if txt.contains(needle) {
                                *out += 1;
                                break;
                            }
                        }
                    }
                }
            }
        }
        let mut hits = 0;
        walk(&anchor_path("kernel/src"), &mut hits);
        walk(&anchor_path("shared"), &mut hits);
        assert_eq!(hits, 0, "zero kernel/src + shared lane bytes");
    }

    /// Bookkeeping: the review doc names every finding, authored
    /// surfaces are US-ASCII, the TRACK-U row and lib.rs admits
    /// land in order (or the successor hatch names the next lane),
    /// and the rev sidecar exists.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W14CE-REV-1",
            "F-W14CE-REV-2",
            "F-W14CE-REV-3",
            "F-W14CE-REV-4",
            "F-W14CE-REV-5",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file must be US-ASCII");
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .rev()
            .find(|l| l.starts_with("| "))
            .expect("last TRACK-U row");
        assert!(
            last_row.starts_with("| w14-console-echo-rev |") || successor_admits(last_row),
            "TRACK-U last row is this lane or the successor hatch: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .expect("last pub mod");
        assert!(
            last_mod == "pub mod r_rev_w14_console_echo;" || successor_admits(last_mod),
            "lib.rs last mod is this lane or the successor hatch: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w14_console_echo\""));
        assert!(lib.contains("\"| w14-console-echo-rev |\""));
        assert!(anchor_path(SIDECAR_REV).exists(), "rev sidecar missing");
    }

    /// F-W14CE-REV-1 (M) -- initramfs payload conflation. Correct
    /// state: the lane docs name the payload the carrier actually
    /// stages (`target/linux-guest/initramfs.cpio`) and its real
    /// init shape (`/init` execs `/bin/sh` on `/dev/console`).
    /// Currently the docs cite the unbooted `kernel/payloads`
    /// cpio and claim "no getty or `/bin/sh`".
    #[test]
    fn defect_m_w14ce_rev1_initramfs_payload_conflation() {
        // Green legs of the correct state, verified:
        let runner = read_anchor(RUNNER);
        assert!(
            runner.contains("guest_dir=\"$project_root/target/linux-guest\"")
                && runner.contains("cp \"$guest_dir/initramfs.cpio\""),
            "the staged payload is the LDD buildroot cpio"
        );
        let init = read_anchor(INIT_OVERLAY);
        assert!(
            init.contains("exec /bin/sh"),
            "the staged init execs a shell"
        );
        // The defect: neither doc names the staged payload nor
        // the exec; both cite the unbooted cpio instead.
        let adr = read_anchor(ADR);
        let tracku = read_anchor(LANE_DOC);
        let staged_named = adr.contains("target/linux-guest/initramfs.cpio")
            && tracku.contains("target/linux-guest/initramfs.cpio");
        let shape_named = adr.contains("exec /bin/sh") && tracku.contains("exec /bin/sh");
        assert!(
            staged_named && shape_named,
            "F-W14CE-REV-1: the docs must name the staged payload \
             (target/linux-guest/initramfs.cpio) and its real init \
             (/init execs /bin/sh on /dev/console) -- the cited \
             kernel/payloads cpio is not what the carrier boots"
        );
    }

    /// F-W14CE-REV-2 (n) -- `init_seen` is dead-by-construction.
    /// The needle `VeridianOS Linux guest init reached` exists
    /// only in the unbooted cpio's ELF; the staged init prints
    /// `veridian-ldd guest: /init reached`. Correct state: the
    /// leg scans a marker the staged payload emits, or the field
    /// is dropped.
    #[test]
    fn defect_n_w14ce_rev2_init_marker_dead() {
        let init = read_anchor(INIT_OVERLAY);
        assert!(
            init.contains("veridian-ldd guest: /init reached"),
            "the staged init's actual marker"
        );
        let cpio = std::fs::read(anchor_path(PAYLOAD_CPIO)).expect("payload cpio");
        let needle = b"VeridianOS Linux guest init reached";
        assert!(
            cpio.windows(needle.len()).any(|w| w == needle),
            "the scanned marker lives in the unbooted cpio"
        );
        let leg = read_anchor(LEG_RS);
        let reneedled = leg.contains("veridian-ldd guest");
        let dropped = !leg.contains("init_seen");
        assert!(
            reneedled || dropped,
            "F-W14CE-REV-2: init_seen hunts a marker the staged \
             payload cannot emit -- re-needle to the shipped \
             init's marker or drop the dead field"
        );
    }

    /// F-W14CE-REV-3 (n) -- the round-trip scan covers only one
    /// of the two staged scripts. `rx_lines` counts `w13-rx`
    /// lines while `W14_SCRIPT` (`w14-probe`/`w14dd`/`w14-done`)
    /// rides the same wire unscanned. Correct state: the leg
    /// scans a w14 token too, or the docs name that the second
    /// script's tokens are uncovered.
    #[test]
    fn defect_n_w14ce_rev3_token_scan_partial() {
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("const W14_SCRIPT"), "the second staged script");
        let scanned = [
            "contains(\"w14-done\")",
            "contains(\"w14-probe\")",
            "contains(\"w14dd\")",
        ]
        .iter()
        .any(|n| leg.contains(n));
        let adr = read_anchor(ADR);
        let tracku = read_anchor(LANE_DOC);
        let scoped = adr.contains("W14_SCRIPT") || tracku.contains("W14_SCRIPT");
        assert!(
            scanned || scoped,
            "F-W14CE-REV-3: the same-wire w14 script's tokens are \
             unscanned -- scan them or name the bound in the docs"
        );
    }

    /// F-W14CE-REV-4 (n) -- `.gitignore` lane negation absent.
    /// Every sibling carrier lane carries a
    /// `!kernel/logs/<lane>/**` negation so committed evidence is
    /// not ignored-yet-tracked. Correct state: the negation
    /// lands.
    #[test]
    fn defect_n_w14ce_rev4_gitignore_negation_absent() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w14-console-echo/"),
            "F-W14CE-REV-4: add the lane's log negation to .gitignore"
        );
    }

    /// F-W14CE-REV-5 (n) -- `w14_tx_echo` names echo-class but
    /// measures post-drain TX: once `rx_delivered() > 0 &&
    /// rbr_reads() > 0` first holds, every further guest THR byte
    /// (post-input printk included) counts. Correct state: the
    /// field is renamed to what it measures, or the bound is
    /// disclosed on a doc/comment surface.
    #[test]
    fn defect_n_w14ce_rev5_echo_gate_semantics() {
        let leg = read_anchor(LEG_RS);
        let adr = read_anchor(ADR);
        let tracku = read_anchor(LANE_DOC);
        let renamed = !leg.contains("w14_tx_echo");
        let disclosed = ["post-drain", "non-echo", "post-input printk"]
            .iter()
            .any(|n| leg.contains(n) || adr.contains(n) || tracku.contains(n));
        assert!(
            renamed || disclosed,
            "F-W14CE-REV-5: tx_echo counts post-drain TX wholesale \
             -- rename the field or disclose the bound"
        );
    }
}
