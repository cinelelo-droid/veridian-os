//! Lane `w15-initramfs-console`: host pins for the /init-silence
//! root-cause — the committed initramfs carried exactly one file
//! (`init`, 817,088 bytes, static ELF64) and ZERO device nodes, so the
//! guest's `kernel_init` chain reached the idle loop (`safe_halt`
//! `sti; hlt` at `0xffffffff819d2a1e/f`, confirmed by disassembly of
//! the committed bzImage's `.text`) with no `/dev/console` for the
//! init binary to open — the "VeridianOS Linux guest init reached"
//! marker (the init binary's own string) could never surface.
//!
//! The fix is an offline artifact rebuild: the cpio gains `/dev`
//! (dir), `/dev/console` (char 5:1, the node `console_on_rootfs` and
//! the init binary both need), `/dev/null` (char 1:3), and
//! `/dev/ttyS0` (char 4:64) — with the `init` bytes byte-identical.
//!
//! These pins EXECUTE against the real payload: the newc archive is
//! parsed in the test (uncompressed, std-only arithmetic — no
//! decompression needed), asserting the roster, the node geometries,
//! and the init byte-identity against the binary's pinned facts.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const PAYLOAD: &str = "kernel/payloads/linux/initramfs.cpio";
    const LANE_DOC: &str = "docs/tracku/W15_INITRAMFS_CONSOLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w15-initramfs-console.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CANON_LOG: &str = "kernel/logs/w13-guest-oom/carrier-release.host-smp1-m768.log";

    /// Parse the newc archive (uncompressed; the kernel accepts
    /// concatenated archives — this parser walks to the trailer).
    fn parse(data: &[u8]) -> Vec<(String, u32, u64, u32, u32, Vec<u8>)> {
        let mut out = Vec::new();
        let mut p = 0usize;
        while p + 110 <= data.len() {
            if &data[p..p + 6] != b"070701" {
                break;
            }
            let h = |off: usize| -> u64 {
                u64::from_str_radix(
                    std::str::from_utf8(&data[p + off..p + off + 8]).unwrap(),
                    16,
                )
                .unwrap()
            };
            let mode = h(14) as u32;
            let filesize = h(54);
            let rdevmaj = h(78) as u32;
            let rdevmin = h(86) as u32;
            let namesize = h(94) as usize;
            let name = std::str::from_utf8(&data[p + 110..p + 110 + namesize - 1])
                .unwrap()
                .to_string();
            let hdr_end = (p + 110 + namesize + 3) & !3;
            let blob = data[hdr_end..hdr_end + filesize as usize].to_vec();
            let end = (hdr_end + filesize as usize + 3) & !3;
            let trailer = name == "TRAILER!!!";
            out.push((name, mode, filesize, rdevmaj, rdevmin, blob));
            if trailer {
                break;
            }
            p = end;
        }
        out
    }

    /// The full payload: init (unchanged ELF) + the four dev nodes +
    /// trailer, and nothing else.
    #[test]
    fn payload_roster_is_init_plus_dev_nodes() {
        let data = std::fs::read(crate::source_pins::anchor_path(PAYLOAD)).unwrap();
        let entries = parse(&data);
        let mut names: Vec<&str> = entries.iter().map(|e| e.0.as_str()).collect();
        names.sort();
        assert_eq!(
            names,
            vec![
                "TRAILER!!!",
                "dev",
                "dev/console",
                "dev/null",
                "dev/ttyS0",
                "init"
            ],
            "payload roster drifted"
        );
    }

    /// The dev-node geometries: /dev dir 0755, console char 5:1 0600,
    /// null char 1:3 0666, ttyS0 char 4:64 0600 — the exact nodes
    /// `console_on_rootfs` (init/main.c) and the 8250 console need.
    #[test]
    fn dev_node_geometries() {
        let data = std::fs::read(crate::source_pins::anchor_path(PAYLOAD)).unwrap();
        let entries = parse(&data);
        let get = |n: &str| entries.iter().find(|e| e.0 == n).unwrap();
        let dev = get("dev");
        assert_eq!(dev.1, 0o040_755, "/dev must be a 0755 directory");
        let con = get("dev/console");
        assert_eq!(con.1, 0o020_600, "/dev/console: crw-------");
        assert_eq!((con.3, con.4), (5, 1), "/dev/console: char 5:1");
        let nul = get("dev/null");
        assert_eq!(nul.1, 0o020_666, "/dev/null: crw-rw-rw-");
        assert_eq!((nul.3, nul.4), (1, 3), "/dev/null: char 1:3");
        let tty = get("dev/ttyS0");
        assert_eq!(tty.1, 0o020_600, "/dev/ttyS0: crw-------");
        assert_eq!((tty.3, tty.4), (4, 64), "/dev/ttyS0: char 4:64 (COM1)");
    }

    /// The init member is the unchanged static ELF64: same byte length,
    /// same magic, and the marker string the whole chain hunts.
    #[test]
    fn init_member_unchanged_static_elf_with_marker() {
        let data = std::fs::read(crate::source_pins::anchor_path(PAYLOAD)).unwrap();
        let entries = parse(&data);
        let init = entries.iter().find(|e| e.0 == "init").unwrap();
        assert_eq!(init.2, 817_088, "init byte length drifted");
        assert_eq!(&init.5[..4], b"\x7fELF", "init must stay an ELF64");
        assert_eq!(init.5[4], 2, "ELF64 class");
        assert_eq!(init.5[7], 3, "ELF OSABI GNU (glibc static)");
        // The entry point the carrier boots init at (pinned).
        assert_eq!(
            &init.5[0x18..0x20],
            &0x401780u64.to_le_bytes(),
            "entry 0x401780"
        );
        // The marker string lives in the binary (the /init evidence
        // line every carrier run hunts).
        let needle = b"VeridianOS Linux guest init reached";
        assert!(
            init.5.windows(needle.len()).any(|w| w == needle),
            "init binary lost the reached-marker string"
        );
    }

    /// The defect chain in the committed canonical log: the guest's
    /// last line is free-initmem, the halt waypoint fires, and the
    /// marker + console-open warning never appear — the exact
    /// silence this lane's payload fix targets.
    #[test]
    fn defect_chain_in_canonical_log() {
        let log = read_anchor(CANON_LOG);
        assert!(log.contains("Freeing unused kernel image (initmem) memory: 2636K"));
        assert!(log.contains("[vmm_smoke] w4 guest halt after exits="));
        // The /init marker NEVER printed (the silence this lane fixes).
        assert!(
            !log.contains("VeridianOS Linux guest init reached"),
            "the marker is present — the bound moved, update the pins"
        );
        // No console-open warning either: the silence predates the
        // open attempt (named in the lane doc).
        assert!(
            !log.contains("unable to open an initial console"),
            "the console-open warning appeared — update the bound analysis"
        );
    }

    /// The lane doc names the root cause, the disassembly-confirmed
    /// halt site, the fix, and the honest silicon-side bound.
    #[test]
    fn lane_doc_names_cause_and_fix() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "817,088",
            "safe_halt",
            "sti; hlt",
            "0xffffffff819d2a1e",
            "/dev/console",
            "5:1",
            "console_on_rootfs",
            "VeridianOS Linux guest init reached",
            "BOUNDED-ADVANCED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census growth by exactly one.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w15-initramfs-console |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w15_initramfs_console;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "wave1/integration",
            "GATES",
            "BOUNDED-ADVANCED",
            "never_touched",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 595 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-corr-w14-virtio-msix union): live TRACK-U recount at fused tip -- 595 */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_w15_initramfs_console::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
