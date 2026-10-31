//! Pins for lane `rev-w17-cfg-decode-garbage` -- the hostile
//! independent review of `feat/w17-cfg-decode-garbage` (PR #234,
//! impl head `ddf47aba5ab691a5a13e5053f4e2d54be8e6dcef`; report
//! `kernel/logs/rev-w17-cfg-decode-garbage/REVIEW-W17-CFG-DECODE-GARBAGE.md`,
//! verdict **REVISE** -- 0c/0M/1m/3n). Every claim re-derived from
//! source and the canonical log independently of the impl lane's own
//! `r_w17_cfg_decode_garbage` table; note pins bind CURRENT truth;
//! the one defect pin asserts the corrected state and stays red on
//! this branch until the merge result carries
//! corr-w17-producer-absence's reply pair.
//!
//!   * cfg read sources re-derived -- every CFC byte comes from the
//!     function's image, the armed probe mask, the guest-written
//!     BAR3 shadow lanes, or the 0xFF dead-lane/dead-bus fill;
//!     nothing synthesizes a literal, so `0x83828e19` is
//!     unreachable on reads.
//!   * route decode re-derived -- `reg()` folds the type-1 ext-reg
//!     bits (`raw as u8 & 0xFC`), a clear enable routes Disabled,
//!     a nonzero bus/func or unmounted dev routes Absent,
//!     `off = reg() + cfc_off`, blk/net/host/rng -> slots 0..3.
//!   * BAR census re-derived -- BAR0 io 256B, BAR1 notify 64-bit
//!     owning BAR2 (`bar_owner`), BAR3 msix 0x1000 behind the w12
//!     shadow swap, BAR4/5 unimplemented (read 0 / write dropped);
//!     the host bridge carries no BARs.
//!   * 64-bit high-dword slot re-derived -- `bar_owner(2) = 1`,
//!     probe reads return the hi mask, writes store
//!     `value & (mask64 >> 32)` into the BAR2 image slot.
//!   * probe arm window re-derived -- arms only on a full-dword
//!     `value & field_mask == field_mask` write, disarms on the
//!     next full-dword write; partial writes byte-merge raw.
//!   * stale-RDX attribution re-derived -- the reply's own comment
//!     names the mechanism (`rdmsrq_safe` on an unmodeled MSR read
//!     the guest's stale RDX as the high dword, `stale_rdx << 32`
//!     parsed as a phys); `077a21112` is an ancestor of the lane
//!     base `f86b3ae70` and NOT of `794f28019`.
//!   * canonical log re-derived -- sha256 + 84,367 lines + zero
//!     ioremap-invalid/83828e19 hits + the pfprobe/userspace/w4
//!     frontier chain + the w13 pci census line, all at
//!     independent positions.
//!   * F-W17CG-REV-1 (m) -- the pinned reply shape truncates the
//!     modeled 64-bit MSR replies (fs/gs bases): RAX keeps v's
//!     high bits and RDX is zeroed, so `gs_base =
//!     0xffff88808c08c000` reads back `0x8c08c000` -- a live
//!     instance sits in the lane's own canonical log (L22578 ->
//!     L33225). Cross-filed F-W17PA-REV-1; corr-w17-producer-absence
//!     carries the pair shape on the merge target.
//!   * F-W17CG-REV-2 (n) -- the doc claims `Freeing unused kernel
//!     image` + the ptdump check passed; the cmdline boots
//!     `rodata=off` and neither literal is in the log.
//!   * F-W17CG-REV-3 (n) -- this lane's own integration merge
//!     `794a0ecaa` leaked a diff3 block into `.gitignore` (healed
//!     `7618c9ba7`); the lane's committed file is clean.
//!   * F-W17CG-REV-4 (n) -- a partial BAR write byte-merges raw
//!     into the image, bypassing the probe state machine (type
//!     bits clobberable); unreachable on evidence (`cfc_wr=0`,
//!     PCI probes are full-dword).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const VPCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOG: &str = "kernel/logs/w17-cfg-decode-garbage/carrier-release.host-smp1-m768.log";
    const REVIEW_DOC: &str =
        "kernel/logs/rev-w17-cfg-decode-garbage/REVIEW-W17-CFG-DECODE-GARBAGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w17-cfg-decode-garbage.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const IMPL_HEAD: &str = "ddf47aba5ab691a5a13e5053f4e2d54be8e6dcef";

    /// C-1/C-2: every CFC read lane resolves to a documented source
    /// (image bytes, armed probe mask, BAR3 shadow, all-ones fill)
    /// and `w11_cfg_decode` names every mounted function, with
    /// `usize::MAX` the sole non-function outcome -- no read path
    /// can emit `0x83828e19`.
    #[test]
    fn decode_read_sources_never_synthesize_verified() {
        let host = read_anchor(PCIHOST_RS);
        for needle in [
            "u16::from(self.raw as u8 & 0xFC)",
            "pub fn route(&self, cfc_off: u16) -> PciRoute",
            "return PciRoute::Disabled",
            "if self.bus() != 0 || self.func() != 0 {",
            "DEV_HOST_BRIDGE => PciRoute::Function(PciFunc::HostBridge, off)",
            "DEV_VIRTIO_BLK => PciRoute::Function(PciFunc::VirtioBlk, off)",
            "DEV_VIRTIO_NET => PciRoute::Function(PciFunc::VirtioNet, off)",
            "DEV_VIRTIO_RNG => PciRoute::Function(PciFunc::VirtioRng, off)",
            "_ => PciRoute::Absent",
        ] {
            assert!(host.contains(needle), "pcihost.rs lost {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "pcihost::PciRoute::Function(pcihost::PciFunc::VirtioBlk, off) => (0, off)",
            "pcihost::PciRoute::Function(pcihost::PciFunc::VirtioNet, off) => (1, off)",
            "pcihost::PciRoute::Function(pcihost::PciFunc::HostBridge, off) => (2, off)",
            "pcihost::PciRoute::Function(pcihost::PciFunc::VirtioRng, off) => (3, off)",
            "_ => (usize::MAX, 0)",
            "con::bus_in_default(u64::from(cfc_n))",
            "v |= w << (u64::from(lanes) * 8);",
            "(1u64 << (u32::from(dead_n) * 8)) - 1",
            "let (s, e) = w11_bar3_span(off, size);",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "pub fn bus_in_default(size: u64) -> u64 {",
            "1 => 0xFF,",
            "2 => 0xFFFF,",
            "4 => 0xFFFF_FFFF,",
            "_ => 0xFFFF_FFFF,",
        ] {
            assert!(con.contains(needle), "consumer.rs lost {needle}");
        }
    }

    /// C-3: the virtio BAR census is exactly IO=0 (256B, I/O),
    /// NOTIFY=1 (64-bit, multiplicative), MSIX=3 (0x1000), BAR4/5
    /// unimplemented; the host bridge ships a BAR-less type-0
    /// header whose 0x10..0x28 lanes read the zero image and drop
    /// writes into `ro_writes`.
    #[test]
    fn bar_slot_census_verified() {
        let pci = read_anchor(VPCI_RS);
        for needle in [
            "pub const IO_BAR: usize = 0;",
            "pub const IO_BAR_BYTES: u32 = 256;",
            "pub const NOTIFY_BAR: usize = 1;",
            "pub const MSIX_BAR: usize = 3;",
            "pub const MSIX_BAR_BYTES: u32 = 0x1000;",
            "pub const NOTIFY_MULTIPLIER: u32 = 0x1000;",
            "bar_size[IO_BAR] = IO_BAR_BYTES;",
            "bar_is_64[NOTIFY_BAR] = true;",
            "bar_size[MSIX_BAR] = MSIX_BAR_BYTES;",
            "cfg[CFG_BAR0 + 4 * IO_BAR] = 0x01;",
            "cfg[CFG_BAR0 + 4 * NOTIFY_BAR] = 0x04;",
            "cfg[CFG_BAR0 + 4 * MSIX_BAR] = 0x00;",
            "return Ok(false); // unimplemented BAR",
        ] {
            assert!(pci.contains(needle), "pci.rs lost {needle}");
        }
        // Unimplemented slots keep the zero image on reads: the
        // probe swap only fires under `Some(owner)`, and BAR4/5
        // never resolve an owner.
        let host = read_anchor(PCIHOST_RS);
        for needle in [
            "cfg: [u8; CFG_SPACE_BYTES]",
            "let mut cfg = [0u8; CFG_SPACE_BYTES];",
        ] {
            assert!(host.contains(needle), "host bridge lost {needle}");
        }
        // The host-bridge image wires no BAR dword: the identity,
        // revision, class, and subsystem writes all sit outside
        // 0x10..0x28.
        for off in [
            "cfg[0x10", "cfg[0x14", "cfg[0x18", "cfg[0x1C", "cfg[0x20", "cfg[0x24",
        ] {
            assert!(
                !host.contains(off),
                "host bridge gained a BAR write at {off} -- census drifted"
            );
        }
    }

    /// C-4: the 64-bit high-dword BAR slot is a real separate dword:
    /// `bar_owner` folds it onto the lo owner, probe reads return the
    /// mask's high half, and full-dword writes store the hi field.
    #[test]
    fn bar_high_dword_slot_verified() {
        let pci = read_anchor(VPCI_RS);
        for needle in [
            "fn bar_owner(&self, bar: usize) -> Option<usize> {",
            "self.bar_is_64[bar - 1] && self.bar_size[bar - 1] != 0",
            "Some(bar - 1)",
            "self.bar_is_64[owner] && bar == owner + 1",
            "(mask >> 32) as u32",
            "let mask64 = !(u64::from(self.bar_size[owner]) - 1);",
            "(mask64 >> 32) as u32",
            "if self.bar_probe[owner] {",
            "*b = self.bar_probe_value(bar, owner).to_le_bytes()[at % 4];",
        ] {
            assert!(pci.contains(needle), "pci.rs lost {needle}");
        }
    }

    /// C-5: the probe arms only inside a full-dword all-address-bits
    /// write, disarms on the next full-dword write, and the read swap
    /// applies only while armed.
    #[test]
    fn probe_arm_window_verified() {
        let pci = read_anchor(VPCI_RS);
        let write = pci
            .find("pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32)")
            .expect("cfg_write missing");
        let body = &pci[write..];
        for needle in [
            "if size == 4 {",
            "if field_mask != 0 && value & field_mask == field_mask {",
            "self.bar_probe[owner] = true;",
            "return Ok(false);",
            "self.bar_probe[owner] = false;",
            "(value & field_mask) | type_bits",
            "self.cfg[off..off + 4].copy_from_slice(&stored.to_le_bytes());",
            "// Partial BAR write: byte-merge into the field.",
            "self.cfg[off + i] = *b;",
        ] {
            assert!(body.contains(needle), "cfg_write lost {needle}");
        }
        // The read swap fires only while armed.
        let read = pci
            .find("pub fn cfg_read(&self, offset: u16, size: u8)")
            .expect("cfg_read missing");
        assert!(
            pci[read..].contains("if self.bar_probe[owner] {"),
            "read swap lost its arm gate"
        );
    }

    /// C-6: the stale-RDX mechanism is verbatim in the reply's own
    /// comment, fs/gs are modeled on the READ kind map, and the
    /// producer-absence fix is at the lane base but not at the
    /// inject-starvation impl tip.
    #[test]
    fn stale_rdx_attribution_verified() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "rdmsr lands EDX:EAX",
            "stale_rdx << 32",
            "if vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs lost {needle}");
        }
        let con = read_anchor(CONSUMER_RS);
        for needle in [
            "0xC000_0100 => MsrWrite::FsBase,",
            "0xC000_0101 => MsrWrite::GsBase,",
            "0xC000_0102 | 0xC000_0081 | 0xC000_0082 | 0xC000_0083 => MsrWrite::Unsupported,",
            "pub fn msr_read_kind(msr: u32) -> MsrWrite {",
            "    msr_write_kind(msr)",
        ] {
            assert!(con.contains(needle), "consumer.rs lost {needle}");
        }
        let root = repo_root();
        // The fix is at the lane base.
        let at_base = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "merge-base",
                "--is-ancestor",
                "077a2111224c8bd0c41bd7e05d5d789ee00c5f62",
                "f86b3ae70",
            ])
            .status()
            .expect("merge-base runs");
        assert!(at_base.success(), "RDX fix must be at the lane base");
        // ... and absent from the old log's tree.
        let at_old = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "merge-base",
                "--is-ancestor",
                "077a2111224c8bd0c41bd7e05d5d789ee00c5f62",
                "794f28019",
            ])
            .status()
            .expect("merge-base runs");
        assert_eq!(
            at_old.code(),
            Some(1),
            "RDX fix must NOT be in the old log's tree"
        );
    }

    /// C-7: the canonical log is byte-fresh (sha256), carries zero
    /// ioremap-invalid/`83828e19` lines, and the frontier chain lands
    /// in order at independent positions.
    #[test]
    fn canonical_log_verified() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.matches("ioremap: invalid physical address").count(),
            0,
            "ioremap-invalid must not appear"
        );
        assert_eq!(
            log.matches("83828e19").count(),
            0,
            "the garbage BAR must not appear"
        );
        assert_eq!(log.lines().count(), 84_367, "log line count drifted");
        // Frontier chain, strictly ordered.
        let mut pos = 0usize;
        for needle in [
            "w16 pfprobe begin",
            "w16 pfprobe touch va=",
            "w16 pfprobe touched wr",
            "w16 pfprobe read va=",
            "w16 pfprobe touch2 va=",
            "w16 pfprobe touched wr2",
            "w16 pfprobe sink=0",
            "w16 pfprobe continued",
            "w15 post-userspace bound: 8192 kernel exits, last user rip=0x479363",
            "w4 run done: exits=14012 guest_bytes=1625 unsupported_msrs=0",
            "w15 done: kernel_hi=1 user_exits=963 init_exits=963 first_rip=0x40216f @exit=3887 last_rip=0x479363 exc_lines=16",
            "w15net done: cfg=5,0 io=0,0 dfeat=0",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            let at = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("frontier lost {needle}"));
            pos += at + needle.len();
        }
        // The mechanism census line lands verbatim at both sites.
        assert_eq!(
            log.matches(
                "w13 pci done: cf8_wr=87 cf8_rd=2 cfc_wr=0 cfc_rd=84 hb=9 blk=6 net=5 rng=5 absent=59 dis=0 mal=0 ro=0"
            )
            .count(),
            2,
            "w13 pci census line drifted"
        );
        // sha256 pinned.
        let sum = Command::new("sha256sum")
            .arg(anchor_path(LOG))
            .output()
            .expect("sha256sum runs");
        assert!(sum.status.success(), "sha256sum failed");
        let text = String::from_utf8_lossy(&sum.stdout);
        assert!(
            text.starts_with("b185e28ad50c3a7f29c6317dca1e7aa5151676ce0738ed4e29bfd8e8548e6861"),
            "canonical log sha256 drifted: {text}"
        );
    }

    /// F-W17CG-REV-1 (m, expected-red until the merge result carries
    /// corr-w17-producer-absence): the pinned reply writes
    /// `VCPU_REG_RAX, v` + `VCPU_REG_RDX, 0` -- it truncates the
    /// modeled 64-bit replies (fs/gs bases) and leaves RAX's high
    /// bits set where hardware zeroes them. Correct shape: RAX takes
    /// the low dword, RDX the high dword (`v & 0xffff_ffff`, `v >>
    /// 32`), which also zeroes RDX for every <2^32 answer so the
    /// stale-RDX fix stands unchanged.
    #[test]
    fn defect_m_w17cg_rev1_rdmsr_reply_pair_shape() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "if vcpu_reg_write(vcpu_cptr, VCPU_REG_RAX, v & 0xffff_ffff).is_err() {",
            "if vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX, v >> 32).is_err() {",
        ] {
            assert!(leg.contains(needle), "rdmsr reply lost {needle}");
        }
        // Live evidence of the truncation sits in the lane's own
        // canonical log: gs_base written 0xffff88808c08c000, read
        // back through this arm.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w8 msr w0xc0000101=0xffff88808c08c000"),
            "gs_base write evidence missing"
        );
        assert!(
            log.contains("w8 msr r0xc0000101"),
            "gs_base read evidence missing"
        );
    }

    /// F-W17CG-REV-2 (n): the doc claims `Freeing unused kernel
    /// image` + the ptdump check passed -- the cmdline boots
    /// `rodata=off` and neither literal is in the log.
    #[test]
    fn n_w17cg_rev2_frontier_narrative_loose() {
        let log = read_anchor(LOG);
        assert!(
            log.contains("rodata=off"),
            "cmdline lost rodata=off -- context changed"
        );
        assert_eq!(
            log.matches("Freeing unused kernel image").count(),
            0,
            "log now carries the literal -- re-review the note"
        );
        // The real frontier markers stay bound.
        for needle in [
            "w15 post-userspace bound: 8192 kernel exits, last user rip=0x479363",
            "user_exits=963 init_exits=963",
        ] {
            assert!(log.contains(needle), "frontier marker lost {needle}");
        }
        let doc = read_anchor("docs/tracku/W17_CFG_DECODE_GARBAGE.md");
        assert!(
            doc.contains("Freeing unused kernel image"),
            "lane doc dropped the over-claimed line -- note resolved?"
        );
    }

    /// F-W17CG-REV-3 (n): this lane's integration merge `794a0ecaa`
    /// committed a diff3 block into `.gitignore` (lines 61-70,
    /// healed `7618c9ba7`); the lane's committed file is clean.
    #[test]
    fn n_w17cg_rev3_merge_leaked_diff3() {
        let clean = read_anchor(GITIGNORE);
        assert_eq!(
            clean
                .lines()
                .filter(|l| {
                    l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>") || l.starts_with("|||||||")
                })
                .count(),
            0,
            "HEAD .gitignore grew conflict markers"
        );
        let root = repo_root();
        let merged = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "show",
                "794a0ecaa05b47e1e7ff9798c56c12a98fb32517:.gitignore",
            ])
            .output()
            .expect("git show runs");
        assert!(merged.status.success(), "merge commit unreadable");
        let text = String::from_utf8_lossy(&merged.stdout);
        for marker in ["<<<<<<< HEAD", ">>>>>>> origin/feat/w17-cfg-decode-garbage"] {
            assert!(
                text.contains(marker),
                "merge commit lost marker {marker} -- note resolved?"
            );
        }
    }

    /// F-W17CG-REV-4 (n): a partial (size<4) write to an implemented
    /// BAR byte-merges `value` raw into the image, bypassing the
    /// probe state machine and able to clobber the hardwired type
    /// bits; unreachable on evidence (PCI probes are full-dword).
    #[test]
    fn n_w17cg_rev4_partial_bar_write_raw_merge() {
        let pci = read_anchor(VPCI_RS);
        let write = pci
            .find("pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32)")
            .expect("cfg_write missing");
        let body = &pci[write..];
        // The arm gate requires the full dword.
        assert!(
            body.contains("if size == 4 {"),
            "arm gate changed -- re-review the note"
        );
        // The byte-merge loop writes the image bytes verbatim.
        for needle in [
            "// Partial BAR write: byte-merge into the field.",
            "self.cfg[off + i] = *b;",
        ] {
            assert!(body.contains(needle), "byte-merge lost {needle}");
        }
        let log = read_anchor(LOG);
        assert!(
            log.contains("cfc_wr=0"),
            "canonical log now shows cfg writes -- reachability changed"
        );
    }

    /// Bookkeeping: review doc names the findings and carries the
    /// verdict, TRACK-U END row + lib.rs x3 admits + sidecar +
    /// gitignore negation for the review log dir + successor hatch.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "0c / 0M / 1m / 3n",
            "F-W17CG-REV-1",
            "F-W17CG-REV-2",
            "F-W17CG-REV-3",
            "F-W17CG-REV-4",
            "ddf47aba5ab691a5a13e5053f4e2d54be8e6dcef",
            "b185e28ad50c3a7f29c6317dca1e7aa5151676ce0738ed4e29bfd8e8548e6861",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w17-cfg-decode-garbage-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w17_cfg_decode_garbage\"",
            "\"| w17-cfg-decode-garbage-rev |\"",
            "pub mod r_rev_w17_cfg_decode_garbage;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w17-cfg-decode-garbage", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w17-cfg-decode-garbage/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w17_cfg_decode_garbage;"));
        assert!(successor_admits("| w17-cfg-decode-garbage-rev |"));
        // Read-only scope: the lane branches off the impl head
        // (ddf47aba5), so the impl's own bytes sit above any
        // wave1/integration merge-base -- diff against the impl
        // head itself to show only THIS lane's bytes.
        let root = repo_root();
        // Re-aim (merge rev-w17-cfg-decode-garbage): the review's bytes
        // are the recorded merge pair a8a9741e7^1..a8a9741e7; diffing
        // IMPL_HEAD..HEAD post-merge sees other lanes' production bytes.
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", "a8a9741e7^1", "a8a9741e7"])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "production byte touched: {line}"
            );
        }
    }
}
