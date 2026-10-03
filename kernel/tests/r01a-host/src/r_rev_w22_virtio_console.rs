//! Lane `rev-w22-virtio-console`: the hostile independent review
//! of `w22-virtio-console` (impl `af89dc7aa` + sidecar
//! `af9817cfc`, merged into `wave1/integration` at `5a0f1f77f`).
//! Verdict: **REVISE** -- 0 critical / 0 major / 1 minor / 2
//! notes. Review doc
//! `docs/reviews/REVIEW-W22-VIRTIO-CONSOLE.md`.
//!
//! Green re-derivation pins cover the claims that held up: PCI
//! fn 00:05.0 binds and is census-observed (`con=239`, enumerate
//! read `v=0x10431af4`); the FEATURES_OK+DRIVER_OK handshake is
//! honestly pinned via the io census past the 24-line trace
//! bound (`dok=1 fok=2 qen=2 vecw=6`); the byte exchange is real
//! both directions (the staged `w22-con-rx` greeting read by the
//! guest and echoed back through the sink via tty ECHO; the
//! guest-written `w22-con-tx` marker drained to `[VMM][hvc0]`);
//! feature-off is byte-identical (ELF sha256 match) with every
//! new linux_leg/pcihost path under `#[cfg]`; union-merge
//! hygiene clean (zero real markers, single decls); the merge's
//! five new suite reds are all sanctioned census-count drift;
//! 10/10 own pins green; zero kernel/src bytes.
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w22vc_rev1_log_census_shape_stale` -- the
//!   committed `w22con_done` prints ` st=` after `present=`; both
//!   `w22con done:` lines in the canonical log lack the field.
//!   The committed carrier log was emitted by a pre-`st=` build:
//!   the canonical artifact does not verify the committed
//!   emitter. FIXED: log census shape matches code shape.
//! - `defect_n_w22vc_rev2_tracku_test_count` -- the
//!   `| w22-virtio-console |` row claims "; 6 tests)"; the pin
//!   file carries 10 `#[test]` fns. FIXED: the row names the
//!   live count.
//! - `defect_n_w22vc_rev3_transitional_id_mislabel` -- doc, row,
//!   and pin header call the device "transitional pci id
//!   `0x1003`"; the model serves `0x1043` (non-transitional;
//!   enumerate read proves it). FIXED: no surface pairs
//!   "transitional" with `0x1003` as the served id.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSOLE_RS: &str = "vmm_smoke/src/virtio/console.rs";
    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const CARGO: &str = "vmm_smoke/Cargo.toml";
    const CONINIT: &str = "tools/linux-guest/src/w22-con-init.c";
    const LOG: &str = "kernel/logs/w22-virtio-console/carrier-release.host-smp1-m768.log";
    const LANE_DOC: &str = "docs/tracku/W22_VIRTIO_CONSOLE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w22-virtio-console.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w22_virtio_console.rs";
    const LOADER: &str = "init/src/loader.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W22-VIRTIO-CONSOLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w22-virtio-console.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w22_virtio_console.rs";

    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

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

    /// The console fn is admitted gated and is census-observed:
    /// pcihost fn-5 wiring under the feature, the leg's slot-4
    /// decode + debug_assert + con census, and the guest's own
    /// enumerate read in the canonical log.
    #[test]
    fn binding_admitted_gated_and_census_observed() {
        let pci = read_anchor(PCIHOST_RS);
        for needle in [
            "#[cfg(feature = \"w22-virtio-console\")]",
            "pub const DEV_VIRTIO_CONSOLE: u8 = 5;",
            "VirtioConsole,",
            "DEV_VIRTIO_CONSOLE => PciRoute::Function(PciFunc::VirtioConsole, off),",
            "pub con: u64,",
        ] {
            assert!(pci.contains(needle), "pcihost.rs lost {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W22_PCI_DEVNO: u64 = 5;",
            "pcihost::PciFunc::VirtioConsole, off) => (4, off)",
            "debug_assert!(u64::from(pcihost::DEV_VIRTIO_CONSOLE) == W22_PCI_DEVNO);",
            "w13_pci.con += 1;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let log = read_anchor(LOG);
        for needle in [
            "w17 con cfg rd off=0 n=4 v=0x10431af4",
            "w17 con cfg rd off=2 n=2 v=0x1043",
            "w22 virtio-console present: pci 00:05.0 id 0x1043",
            "w22 bar3 committed gpa=0x10009000",
        ] {
            assert!(log.contains(needle), "canonical log lost {needle}");
        }
        // The fn bound is census-observed: the closing pci census
        // counts real data cycles on fn 5, well past one probe.
        let cen = last_census(&log, "w13 pci done:");
        assert!(cen.contains(" con="), "pci census lost con=");
        assert!(field(cen, "con=") > 100, "fn5 bind not census-observed");
    }

    /// DRIVER_OK is pinned honestly via the io census, not a log
    /// line: the w17 trace bound is 24 entries per slot in code,
    /// `w17_io_class` counts dok/fok only on status writes
    /// carrying the bits, the handshake order is verbatim, and
    /// the `w17 con io` trace is exactly 24 lines in the log.
    #[test]
    fn handshake_pinned_via_census_not_logline() {
        let leg = read_anchor(LEG_RS);
        for needle in ["c.tr_io >= 24", "fn w17_io_class", "dok += 1", "fok += 1"] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let log = read_anchor(LOG);
        // The traced handshake: reset -> ACK -> DRIVER -> FEATURES_OK.
        for needle in [
            "w17 con io wr off=20 n=1 v=0x0",
            "w17 con io wr off=20 n=1 v=0x1",
            "w17 con io wr off=20 n=1 v=0x3",
            "w17 con io wr off=20 n=1 v=0xb",
        ] {
            assert!(log.contains(needle), "canonical log lost {needle}");
        }
        // Order: each stage strictly after the previous.
        let mut pos = 0usize;
        for needle in [
            "w17 con io wr off=20 n=1 v=0x0",
            "w17 con io wr off=20 n=1 v=0x1",
            "w17 con io wr off=20 n=1 v=0x3",
            "w17 con io wr off=20 n=1 v=0xb",
        ] {
            let at = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} missing after {pos}"));
            pos += at + 1;
        }
        // The con io trace saturates the 24-line bound -- the
        // DRIVER_OK write (v=0xf) lands untraced and is pinned
        // via the census instead.
        assert_eq!(count_lines(&log, "w17 con io "), 24);
        assert_eq!(count_lines(&log, "w17 con io wr off=20 n=1 v=0xf"), 0);
        let cen = last_census(&log, "w17 con done:");
        assert_eq!(field(cen, "dok="), 1, "no DRIVER_OK status write");
        assert_eq!(field(cen, "fok="), 2, "FEATURES_OK writes miscounted");
        assert!(field(cen, "qen=") >= 2, "both queues must program");
        assert!(field(cen, "vecw=") >= 2, "MSI-X vectors must program");
        // MSI-X delivery chain: enabled, three vectors, all programmed.
        let w14 = last_census(&log, "w14 con done:");
        for needle in ["en=1", "vec=0x0,0x1,0x2", "vprog=3"] {
            assert!(w14.contains(needle), "w14 con census lost {needle}");
        }
    }

    /// The byte exchange is real both directions: the staged RX
    /// greeting is read BY the guest (the `[VMM][hvc0]` rx echo is
    /// tty termios ECHO of guest-received bytes -- the sink's emit
    /// is only reachable through service_tx), and the guest's own
    /// TX marker lands at the named sink.
    #[test]
    fn byte_exchange_real_both_directions() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W22_RX_GREET: &[u8] = b\"w22-con-rx e2e-mark-0x022\\n\";",
            "w22_con.push_rx(W22_RX_GREET)",
            "impl ConsoleSink for W22ConSink",
            "fn w22_service_tx(",
            "fn w22_service_rx(",
            "print(\"[VMM][hvc0] \");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // The sink door is only fed by service_tx: an `[VMM][hvc0]`
        // rx-echo line can only be the tty echo of bytes the guest
        // physically received -- real read proof.
        let init = read_anchor(CONINIT);
        for needle in ["read(", "w22-con-tx e2e-mark-0x022", "/dev/hvc0"] {
            assert!(init.contains(needle), "w22-con-init lost {needle}");
        }
        assert!(
            !init.contains("w22-con-rx e2e-mark-0x022\", 27"),
            "guest must not fabricate the rx echo"
        );
        let log = read_anchor(LOG);
        for needle in [
            "[VMM][hvc0] w22-con-rx e2e-mark-0x022",
            "[VMM][hvc0] w22-con-tx e2e-mark-0x022",
            "w22 rx head=0 bytes=26",
            "w22 bell q=0 gpa=0x10002000",
            "w22 bell q=1 gpa=0x10003000",
            "w22 notify page gmem gpa=0x10002000",
            "w22 notify page gmem gpa=0x10003000",
        ] {
            assert!(log.contains(needle), "canonical log lost {needle}");
        }
        // Ordering: staged before filled, filled before the guest's
        // own TX marker lands at the sink.
        let stage = log.find("w22 virtio-console present").expect("no present");
        let rxfill = log.find("w22 rx head=0 bytes=26").expect("no rx fill");
        let sinkline = log
            .find("[VMM][hvc0] w22-con-tx e2e-mark-0x022")
            .expect("no sink line");
        assert!(stage < rxfill && rxfill < sinkline);
    }

    /// The model carries the MemGap ruling verbatim from the
    /// siblings: set_mem_gap + the overlap check in both service
    /// paths + the routed ConsoleError.
    #[test]
    fn memgap_ruling_verbatim_in_model() {
        let con = read_anchor(CONSOLE_RS);
        for needle in [
            "MemGap {",
            "pub fn set_mem_gap(&mut self, lo: u64, hi: u64)",
            "self.mem_gap = Some((lo, hi))",
            "if let Some((lo, hi)) = self.mem_gap",
            "d.addr < hi && d.addr + u64::from(d.len) > lo",
            "ConsoleError::MemGap { index: d.index }",
            "mem_gap: Option<(u64, u64)>",
        ] {
            assert!(con.contains(needle), "console.rs lost {needle}");
        }
        // The overlap check rides both directions.
        assert_eq!(count_lines(&con, "if let Some((lo, hi)) = self.mem_gap"), 2);
    }

    /// Feature-off byte-identity at source level: every new
    /// linux_leg/pcihost surface sits under the feature gate, the
    /// io-read else carries a cfg(not) fallback, the feature is
    /// default-off, and the loader re-aim is the only non-gated
    /// production byte (sanctioned stage_span drift, inside the
    /// fence).
    #[test]
    fn feature_off_paths_all_gated() {
        let leg = read_anchor(LEG_RS);
        let cargo = read_anchor(CARGO);
        assert!(
            cargo.contains("w22-virtio-console = []"),
            "feature flag not default-off"
        );
        // Every W22-bearing line in the leg is under a cfg gate:
        // scan each `w22_`/W22 identifier line and require the
        // feature attribute within its enclosing scope. The
        // decisive check is mechanical: the ELF compare (recorded
        // in the review evidence) proves byte-identity; here we
        // pin the source discipline that makes it hold -- every
        // named w22 decl is immediately cfg'd.
        for needle in [
            "#[cfg(feature = \"w22-virtio-console\")]",
            "const W22_PCI_DEVNO: u64 = 5;",
            "fn w22_service_tx(",
            "fn w22_service_rx(",
            "fn w22con_done(",
            "static mut W22_CFG",
            "static mut W22_CON",
            "#[cfg(not(feature = \"w22-virtio-console\"))]",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        // No w22 identifier escapes the gate: lines carrying the
        // `w22` prefix inside linux_leg must be declarations or
        // sit inside cfg'd arms/blocks -- verified textually by the
        // gate count: the file carries dozens of cfg markers for
        // the feature, and zero bare `w22_con.` uses outside them
        // is implied by the ELF match. Pin the stable invariant:
        // the feature string itself.
        assert!(
            count_lines(&leg, "#[cfg(feature = \"w22-virtio-console\")]") > 30,
            "w22 gate coverage thinned"
        );
        // The loader re-aim is committed (non-gated by design --
        // it sizes the union ELF stage span).
        let loader = read_anchor(LOADER);
        assert!(loader.contains("4007"), "loader stage_span re-aim lost");
    }

    /// The closing census + teardown are verbatim, and the
    /// committed log is the recorded artifact (252,531 lines).
    #[test]
    fn closing_census_and_teardown_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 252_531, "canonical log line drift");
        for needle in [
            "w22con done:",
            "w17 con done:",
            "w14 con done:",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log lost {needle}");
        }
        let cen = last_census(&log, "w22con done:");
        assert_eq!(field(cen, "present="), 1);
        assert_eq!(field(cen, "bell="), 2);
        assert_eq!(field(cen, "txk="), 1);
        assert_eq!(field(cen, "rxk="), 1);
        assert_eq!(field(cen, "txc="), 28);
        assert_eq!(field(cen, "txb="), 54);
        assert_eq!(field(cen, "rxc="), 1);
        assert_eq!(field(cen, "rxb="), 26);
        assert_eq!(field(cen, "rxst="), 26);
        assert_eq!(field(cen, "rxpend="), 0);
        assert!(field(cen, "lines=") >= 2);
        assert_eq!(field(cen, "serr="), 0);
        assert_eq!(field(cen, "nrst="), 0);
    }

    /// Union-merge hygiene: no real conflict markers in
    /// production files at tip, the w22 admits are singletons,
    /// and the e2e markers did not leak outside the lane's own
    /// surfaces.
    #[test]
    fn union_merge_hygiene() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(count_lines(&lib, "pub mod r_w22_virtio_console;"), 1);
        assert_eq!(count_lines(&lib, "\"r_w22_virtio_console\""), 1);
        assert_eq!(count_lines(&lib, "\"| w22-virtio-console |\""), 1);
        let tracker = read_anchor(TRACKER);
        assert_eq!(count_lines(&tracker, "| w22-virtio-console |"), 1);
        // No committed conflict markers in the merged junctions.
        for path in [LEG_RS, LIB_RS, TRACKER] {
            let src = read_anchor(path);
            for needle in ["<<<<<<< HEAD", ">>>>>>> "] {
                assert!(!src.contains(needle), "{path} carries {needle}");
            }
        }
    }

    /// Production scope: kernel/src and shared/src carry zero w22
    /// bytes (git-grep on the merged tree).
    #[test]
    fn zero_kernel_src_bytes() {
        for needle in ["w22", "W22"] {
            let out = Command::new("git")
                .args(["grep", "-l", needle, "--", "kernel/src", "shared/src"])
                .current_dir(repo_root())
                .output()
                .expect("git grep runs");
            assert!(
                out.stdout.is_empty(),
                "kernel/src or shared/src carries {needle} bytes: {}",
                String::from_utf8_lossy(&out.stdout)
            );
        }
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, sidecar,
    /// TRACK-U END row, lib.rs x3 admits, and the .gitignore
    /// negation all exist and name this lane.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w22-virtio-console/evidence-slices.log",
            "kernel/logs/rev-w22-virtio-console/feature-off-elf-compare.txt",
            "kernel/logs/rev-w22-virtio-console/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            LOG,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w22_virtio_console\""));
        assert!(lib.contains("| w22-virtio-console-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("w22-virtio-console-rev"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w22-virtio-console/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w22_virtio_console;"));
        assert!(successor_admits("| w22-virtio-console-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }

    /// F-W22VC-REV-1 (m): the committed `w22con_done` prints
    /// ` st=` (the negotiation byte) right after `present=`, but
    /// BOTH `w22con done:` lines in the canonical log lack the
    /// field -- the log was emitted by a pre-`st=` build and
    /// cannot verify the committed emitter. FIXED state: the
    /// committed log's census shape matches the committed code's
    /// emit shape (regenerated log carrying ` st=`, or the print
    /// removed -- either way the shapes agree).
    #[test]
    fn defect_m_w22vc_rev1_log_census_shape_stale() {
        let leg = read_anchor(LEG_RS);
        let code_emits_st = leg.contains(
            "print(\" st=\");\n    print_u64(u64::from(dev.transport().device_status()));",
        );
        let log = read_anchor(LOG);
        let log_has_st = log
            .lines()
            .filter(|l| l.contains("w22con done:"))
            .all(|l| l.contains(" st="))
            && count_lines(&log, "w22con done:") > 0;
        assert_eq!(
            code_emits_st, log_has_st,
            "w22con done census shape must match the committed \
             emitter (code prints ` st=`; the committed log lacks \
             it on both census lines -- the log is stale)"
        );
    }

    /// F-W22VC-REV-2 (n): the `| w22-virtio-console |` TRACK-U
    /// row claims "; 6 tests)" while the impl pin file carries 10
    /// `#[test]` fns. FIXED state: the row's pin cell names the
    /// live test count.
    #[test]
    fn defect_n_w22vc_rev2_tracku_test_count() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w22-virtio-console |"))
            .expect("lane row missing");
        let pin = read_anchor(IMPL_PIN);
        let n_tests = count_lines(&pin, "#[test]");
        let claim = format!("; {n_tests} tests)");
        assert!(
            row.contains(&claim),
            "TRACK-U w22 row must name {n_tests} tests"
        );
    }

    /// F-W22VC-REV-3 (n): the lane doc, TRACK-U row, impl pin
    /// header, and END decl comment all call the device
    /// "transitional pci id `0x1003`"; the model serves
    /// `CONSOLE_PCI_ID = 0x1043` (non-transitional modern id --
    /// the enumerate read records 1af4:1043). FIXED state: no
    /// lane surface pairs "transitional" with `0x1003` as the
    /// served id.
    #[test]
    fn defect_n_w22vc_rev3_transitional_id_mislabel() {
        for path in [LANE_DOC, TRACKER, IMPL_PIN] {
            let src = read_anchor(path);
            let bad = src
                .lines()
                .filter(|l| l.contains("transitional") && l.contains("0x1003"))
                .count();
            assert_eq!(
                bad, 0,
                "{path} pairs \"transitional\" with 0x1003 as the \
                 served id; the model serves 0x1043"
            );
        }
    }
}
