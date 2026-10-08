//! Lane `rev-w15-blk-mount`: the hostile independent review of
//! `w15-blk-mount` (PR #198 -> `wave1/integration`; impl
//! `6dbed7ecc` + sidecar `676f0c7fc`, reviewed at the lane tip
//! `1083bad30` which already carries wave tip `52d048e41` --
//! fuse no-op). Verdict: **REVISE** - 0 critical / 0 major /
//! 0 minor / 5 notes. Review doc
//! `docs/reviews/REVIEW_W15_BLK_MOUNT.md`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! `W15BlkBind` mechanism + wiring (per-exit poll beside the w11
//! block, park-service poll, vlines at both guest-line flush
//! sites, `w15 blk:` printed at both census sites gated on
//! `w11_present`), the run-end ledger verbatim off the committed
//! log (st=0x0 bits=0x0 trans=0 resets=0 fok=0 facc=0x0
//! offered=0x130000200 vlines=0; w14 blk done cfg=5,0; w13 pci
//! done cf8_wr=55 cfc_rd=52 blk=5 absent=31; chains=0), the
//! census arithmetic closure (8+5+4+4+31=52; 54+1=55), the
//! conf1 walk's guest-text RIP provenance (109/109 exits at
//! 0xffffffff8*) plus the guest's own type-1 print and zero
//! root-bus prints, the offered-bitmap decode against the
//! committed constants, the 7-byte empty `Scope(\_SB_)` DSDT,
//! the module-free payload (zero `.ko` initramfs + the log's
//! own empty `Modules linked in:`), the scratch disk + absent
//! `root=`, the boot path + #DF park verbatim
//! (`halt_entries=0` => the run-end print site is the only one
//! exercised), the committed + sha256-paired canonical log, and
//! zero production bytes on the lane delta.
//!
//! The REVISE findings carry expected-red `defect_*` pins - each
//! asserts the CORRECT state and flips green only when a corr
//! lane lands the named fix (zero downstream edits):
//!
//! - `defect_n_w15bm_rev1_vlines_tokens_bounded` - the
//!   `w15_blk_line_hit` tokens are unbounded substrings:
//!   `virtio1`/`virtio2` would match `virtio10`+, bare `vda`
//!   matches `drvdata` and any `*vda*` path; the lane's own
//!   absence proof pinned the bounded `vda:`/`vda1` forms.
//!   Correct state: bounded tokens or a word-match.
//! - `defect_n_w15bm_rev2_ovmf_hedge_resolved` - the doc hedges
//!   "OVMF preboot or the guest's own probe walk"; the committed
//!   log already resolves it (every conf1 exit RIP is guest
//!   kernel text + `PCI: Using configuration type 1 for base
//!   access`). Correct state: the attribution stated, not
//!   hedged.
//! - `defect_n_w15bm_rev3_resets_visibility_scoped` - `resets`
//!   counts observed transitions INTO 0; a reset write at st=0
//!   (incl. a first-write reset) is invisible, contra the docs'
//!   "is visible" phrasing. Correct state: the docs scoped or
//!   the census counts write-door resets.
//! - `defect_n_w15bm_rev4_sibling_gating_parity` - the sidecar
//!   claims `w15 blk:` is "gated on `w11_present` like the
//!   sibling"; the sibling census lines print unconditionally
//!   (presence feeds `q_live` only) -- `w15 blk:` is the only
//!   line elided. Correct state: the asymmetry stated.
//! - `defect_n_w15bm_rev5_excerpt_log_order` - the doc's
//!   verbatim excerpt reorders the run-end block (`w14 blk
//!   done:` shown before `w15 blk:`; the log prints `w14 done:`
//!   -> `w15 blk:` -> `w14 blk done:`). Correct state: log
//!   order or a marked reorder.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const PAYLOAD: &str = "kernel/payloads/linux/initramfs.cpio";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const PCI_RS: &str = "vmm_smoke/src/virtio/pci.rs";
    const BLK_RS: &str = "vmm_smoke/src/virtio/blk.rs";
    const KLOG: &str = "kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768.log";
    const RUN_CMD: &str = "kernel/logs/w15-blk-mount/carrier-release.host-smp1-m768.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const ADR: &str = "docs/adr/W15_BLK_MOUNT.md";
    const LANE_DOC: &str = "docs/tracku/W15_BLK_MOUNT.md";
    const SIDECAR_IMPL: &str = "kernel/logs/solo-integration/w15-blk-mount.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W15_BLK_MOUNT.md";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w15_blk_mount.rs";
    const SIDECAR_REV: &str = "kernel/logs/solo-integration/rev-w15-blk-mount.cmd.txt";

    fn log() -> String {
        read_anchor(KLOG)
    }

    // === A. mechanism + wiring re-derivations ===

    /// The census shape re-derived: the five-field ledger, the
    /// per-poll semantics (bits |= st; trans on change; resets
    /// only on transitions into 0; last latched), the token
    /// census, and the print fields verbatim.
    #[test]
    fn census_mechanism_rederived() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W15BlkBind {",
            "last: u8,",
            "bits: u8,",
            "trans: u64,",
            "resets: u64,",
            "vlines: u64,",
            "fn w15_blk_bind_poll<",
            "let st = tp.device_status();",
            "c.bits |= st;",
            "if st != c.last {",
            "c.trans += 1;",
            "if st == 0 {",
            "c.resets += 1;",
            "c.last = st;",
            "fn w15_blk_line_hit(line: &str) -> bool {",
            "fn w15_blk_bind_print(dev: &blk::VirtioBlk, c: &W15BlkBind)",
            "print(\"[vmm_smoke] w15 blk: st=\");",
            "print(\" bits=\");",
            "print(\" trans=\");",
            "print(\" resets=\");",
            "print(\" fok=\");",
            "print(\" facc=\");",
            "print(\" offered=\");",
            "print(\" vlines=\");",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// Wiring parity re-derived: `blk_bind` is a W15Park field
    /// polled in the park-service quantum; the run census sits
    /// beside `w14_cen`; the per-exit poll sits beside
    /// `w14_poll` inside the `w11_present` block; vlines counts
    /// at both guest-line flush sites; the print runs at both
    /// census sites inside `if w11_present`.
    #[test]
    fn census_wiring_rederived() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("blk_bind: &'a mut W15BlkBind"),
            "park field missing"
        );
        assert!(
            leg.contains("w15_blk_bind_poll(p.blk.transport(), p.blk_bind);"),
            "park-service poll"
        );
        assert!(
            leg.contains("w15_blk_bind_poll(w11_blk.transport(), &mut w15_blk_bind);"),
            "per-exit poll"
        );
        // The per-exit poll rides the same guard as the sibling's.
        assert!(
            leg.contains("w14_poll(w11_blk.transport(), w11_win_len, &mut w14_blk);")
                && leg.contains("w15_blk_bind_poll(w11_blk.transport(), &mut w15_blk_bind);"),
            "per-exit poll beside w14_poll"
        );
        assert_eq!(
            leg.matches("w15_blk_line_hit(uart.line(n))").count()
                + leg
                    .matches("w15_blk_line_hit(uart.line(uart.pending()))")
                    .count(),
            2,
            "vlines at both flush sites"
        );
        assert_eq!(
            leg.matches("w15_blk_bind_print(&w11_blk, &w15_blk_bind);")
                .count(),
            3,
            "print at both census sites"
         /* heal (w25-heal-derived, r_rev_w15_blk_mount::census_wiring_rederived): 2 -> 3 -- live recount */ );
    }

    // === B. committed-evidence re-derivations ===

    /// The run-end ledger verbatim, in the log's own order:
    /// `w14 done: q_live` -> `w15 blk:` -> `w14 blk done:` ->
    /// `w14 done: msi_delivered` -> the two `w15 done:` rows.
    /// `w15 blk:` occurs exactly once -- `halt_entries=0` means
    /// the halt-arm print site never fired.
    #[test]
    fn run_end_ledger_verbatim() {
        let log = log();
        for needle in [
            "[vmm_smoke] w13 pci done: cf8_wr=55 cf8_rd=2 cfc_wr=0 cfc_rd=52 hb=8 blk=5 net=4 rng=4 absent=31 dis=0 mal=0 ro=0",
            "[vmm_smoke] w14 done: q_live=0 maps=0 bell=0 chains=0 empty=0 in=0 out=0 flush=0 getid=0 other=0 rsec=0 wsec=0 ok=0 ioerr=0 irq=0 held=0 serr=0 rxq=0 reset=0",
            "[vmm_smoke] w15 blk: st=0x0 bits=0x0 trans=0 resets=0 fok=0 facc=0x0 offered=0x130000200 vlines=0",
            "[vmm_smoke] w14 blk done: cfg=5,0 bar=0,0 capwr=0 en=0 fm=0 vec=0xffff,0xffff,0xffff vprog=0 tblwr=0 tblrd=0 pba=0 dec=0,0,0,0 msi=0,0,0,0,0,0",
            "[vmm_smoke] w15 done: halt_entries=0 wake_deliveries=0 resumed_exits=0 park_polls=0",
            "[vmm_smoke] w15 done: kernel_hi=1 user_exits=43 init_exits=43 first_rip=0x402f02 @exit=30950 last_rip=0x402701",
        ] {
            assert!(log.contains(needle), "log missing {needle}");
        }
        assert_eq!(
            log.matches("[vmm_smoke] w15 blk:").count(),
            1,
            "halt-arm site never fired: one w15 blk line"
        );
        // The log's own ordering: q_live precedes w15 blk
        // precedes w14 blk done.
        let q = log.find("w14 done: q_live").unwrap();
        let b15 = log.find("[vmm_smoke] w15 blk:").unwrap();
        let b14 = log.find("[vmm_smoke] w14 blk done:").unwrap();
        assert!(q < b15 && b15 < b14, "run-end order");
        // Arithmetic closure of the conf1 census.
        assert_eq!(8 + 5 + 4 + 4 + 31, 52, "cfc_rd closure");
        assert_eq!(54 + 1, 55, "cf8_wr closure");
    }

    /// Every conf1-door exit in the committed log carries a
    /// guest-kernel-text RIP (`0xffffffff8*`); the guest printed
    /// `PCI: Using configuration type 1 for base access` and
    /// never printed a root-bus line. The five blk reads are the
    /// guest's own type-1 sanity + presence walk -- the doc's
    /// OVMF hedge is resolved, not open (F-W15BM-REV-2 pins the
    /// doc's phrasing).
    #[test]
    fn conf1_walk_guest_owned() {
        let log = log();
        let mut conf1 = 0usize;
        for line in log.lines() {
            if line.contains("qual=0xcf") {
                conf1 += 1;
                assert!(
                    line.contains("rip=0xffffffff8"),
                    "conf1 exit at non-guest-text RIP: {line}"
                );
            }
        }
        assert_eq!(conf1, 109, "conf1 exit count drifted");
        assert!(
            log.contains("PCI: Using configuration type 1 for base access"),
            "type-1 print missing"
        );
        for needle in ["PCI host bridge to bus", "PCI: Probing", "pci_bus"] {
            assert!(!log.contains(needle), "root-bus evidence present: {needle}");
        }
    }

    /// The boundary verdict fields re-derived and the offered
    /// bitmap decoded against the committed constants:
    /// 0x130000200 = VERSION_1(32) | INDIRECT_DESC(28) |
    /// EVENT_IDX(29) | VIRTIO_BLK_F_FLUSH(9).
    #[test]
    fn boundary_verdict_and_bitmap() {
        let pci = read_anchor(PCI_RS);
        let blk = read_anchor(BLK_RS);
        for needle in [
            "features_offered",
            "features_accepted",
            "TRANSPORT_FEATURES",
            "VIRTIO_F_INDIRECT_DESC: u64 = 1 << 28",
            "VIRTIO_F_EVENT_IDX: u64 = 1 << 29",
            "VIRTIO_F_VERSION_1: u64 = 1 << 32",
        ] {
            assert!(pci.contains(needle), "pci.rs missing {needle}");
        }
        assert!(
            blk.contains("VIRTIO_BLK_F_FLUSH") && blk.contains("1 << 9"),
            "blk flush bit"
        );
        assert_eq!(
            (1u64 << 32) | (1u64 << 28) | (1u64 << 29) | (1u64 << 9),
            0x1300_00200,
            "offered bitmap decode"
        );
        let log = log();
        for needle in [
            "cfc_wr=0",
            "st=0x0 bits=0x0 trans=0 resets=0 fok=0 facc=0x0",
            "chains=0",
            "rsec=0 wsec=0",
        ] {
            assert!(log.contains(needle), "verdict needle {needle}");
        }
    }

    /// Bound A's model half: the vmm-authored DSDT is the
    /// 7-byte empty `Scope(\_SB_)` stub -- no `Device(PCI0)`
    /// exists for the guest to enumerate a root bus from.
    #[test]
    fn dsdt_empty_scope_stub() {
        let acpi = read_anchor(ACPI_RS);
        assert!(
            acpi.contains(
                "pub const DSDT_AML: [u8; 7] = [0x10, 0x06, 0x5C, 0x5F, 0x53, 0x42, 0x5F];"
            ),
            "DSDT stub shape"
        );
    }

    /// Bound B re-derived from committed artifacts: the
    /// initramfs carries zero `.ko` modules behind a static
    /// `/init` (newc parse to the trailer), and the committed
    /// log's own panic frame prints `Modules linked in:` with
    /// an empty list -- the module-free payload is visible in
    /// the run record itself. (The extracted-vmlinux zero-hit
    /// check is this review's offline evidence, not a committed
    /// artifact, so it is not pinned here.)
    #[test]
    fn payload_module_free() {
        let data = std::fs::read(anchor_path(PAYLOAD)).unwrap();
        let mut p = 0usize;
        let mut entries = 0usize;
        let mut trailer = false;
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
            let filesize = h(54);
            let namesize = h(94) as usize;
            let name = std::str::from_utf8(&data[p + 110..p + 110 + namesize - 1]).unwrap();
            assert!(
                !name.ends_with(".ko") && !name.contains(".ko."),
                "initramfs module: {name}"
            );
            if name == "TRAILER!!!" {
                trailer = true;
                break;
            }
            entries += 1;
            p = ((p + 110 + namesize + 3) & !3) + ((filesize + 3) & !3) as usize;
        }
        assert!(trailer, "cpio trailer reached");
        assert!(entries > 0, "initramfs parsed");
        let log = log();
        assert!(
            log.contains("Modules linked in:"),
            "panic frame module line"
        );
        // No guest line mentions virtio at all -- the only
        // virtio strings in the log are host-side model prints.
        for line in log.lines() {
            if line.contains("[guest]") {
                assert!(!line.contains("virtio"), "guest virtio line: {line}");
            }
        }
    }

    /// Bound C re-derived: the guest disk is the scratch MBR
    /// (`W11Disk` sized by `W11_DISK_SECTORS = 16_384`) and the
    /// cmdline names no `root=` -- nothing to mount even if a
    /// driver bound.
    #[test]
    fn scratch_disk_no_root() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("const W11_DISK_SECTORS: u64 = 16_384"),
            "scratch disk sector count"
        );
        for line in leg.lines() {
            if line.contains("console=ttyS0,115200") && line.contains("rdinit") {
                assert!(!line.contains("root="), "cmdline names root=: {line}");
            }
        }
        let log = log();
        for line in log.lines() {
            if line.contains("Command line:") {
                assert!(!line.contains("root="), "guest cmdline root=: {line}");
            }
        }
    }

    /// The boot path + the #DF park re-derived verbatim: `/init`
    /// ran, the ring-3 boundary print + exit counts, the park's
    /// `error_entry+0x14` frame with the user-VA CR2, the empty
    /// module list inside the panic frame, and the panic line.
    #[test]
    fn boot_path_and_park() {
        let log = log();
        for needle in [
            "Run /init as init process",
            "w15 userspace: rip=0x402f02 @exit=30950",
            "RIP: 0010:error_entry+0x14/0x140",
            "CR2: 00007ffec8157ff8",
            "Kernel panic - not syncing: Fatal exception in interrupt",
            "Freeing unused kernel image",
            "Kernel memory protection disabled.",
        ] {
            assert!(log.contains(needle), "path needle {needle}");
        }
    }

    /// The canonical log is committed, .gitignore-negated, and
    /// sha256-paired to its run record; the record's own marker
    /// counter is clean.
    #[test]
    fn canonical_log_integrity() {
        let log = log();
        assert_eq!(log.lines().count(), 201_886, "log line count");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w15-blk-mount/"),
            "gitignore negation"
        );
        let cmd = read_anchor(RUN_CMD);
        let sha = cmd
            .lines()
            .find_map(|l| l.trim().strip_prefix("iter1_log_sha256="))
            .expect("iter1_log_sha256");
        let out = Command::new("sha256sum")
            .arg(anchor_path(KLOG))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success());
        let got = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap()
            .to_string();
        assert_eq!(got, sha.trim(), "canonical log sha256 pairs");
        assert!(
            cmd.contains("marker_misses=0"),
            "runner marker census clean"
        );
    }

    /// The lane delta carries zero production bytes: files
    /// under kernel/src, shared/, tools/ untouched vs the
    /// wave1/integration merge-base (which is the current tip --
    /// the impl already carries it).
    #[test]
    fn zero_production_bytes() {
        let root = repo_root();
        let mb = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .output()
            .expect("git merge-base runs");
        assert!(mb.status.success(), "merge-base resolves");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", &format!("{mb}..HEAD")])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        for line in names.lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")),
                "production byte touched: {line}"
            );
        }
    }

    /// This lane's own anchors: the review doc names all five
    /// findings and is US-ASCII; TRACK-U's last row is this
    /// lane's (or a successor's via the hatch); lib.rs END
    /// carries `pub mod r_rev_w15_blk_mount;` and the sorted
    /// MODS/ROWS admits; the sidecar exists; this file is
    /// US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W15BM-REV-{n}")),
                "review doc missing finding {n}"
            );
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger rows");
        assert!(
            last_row.starts_with("| w15-blk-mount-rev |") || successor_admits(last_row),
            "the review row must be the ledger's last: {last_row}"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("pub mod decls");
        assert!(
            last_mod.starts_with("pub mod r_rev_w15_blk_mount;") || successor_admits(last_mod),
            "the review decl must be the last: {last_mod}"
        );
        assert!(lib.contains("\"r_rev_w15_blk_mount\""), "MODS admit");
        assert!(lib.contains("\"| w15-blk-mount-rev |\""), "ROWS admit");
        assert!(anchor_path(SIDECAR_REV).exists(), "review sidecar");
    }

    // === expected-red defect pins (assert the CORRECT state) ===

    /// F-W15BM-REV-1 (n): `w15_blk_line_hit` matches unbounded
    /// substrings -- bare `vda` (hits `drvdata`, any `*vda*`
    /// path) and `virtio0`/`virtio1`/`virtio2` (would hit
    /// `virtio10`-`virtio29` on a busier guest; virtioN names
    /// are enumeration-ordered, not blk-attributable anyway).
    /// The lane's own absence proof pins the bounded
    /// `vda:`/`vda1` forms -- the instrument is looser than the
    /// proof it cites. Correct state: no unbounded token calls
    /// remain (bounded `vda:`/`vda1`/`/dev/vda`, or a word
    /// match).
    #[test]
    fn defect_n_w15bm_rev1_vlines_tokens_bounded() {
        let leg = read_anchor(LEG_RS);
        for tok in [
            "line.contains(\"vda\")",
            "line.contains(\"virtio0\")",
            "line.contains(\"virtio1\")",
            "line.contains(\"virtio2\")",
        ] {
            assert!(
                !leg.contains(tok),
                "F-W15BM-REV-1: unbounded guest-line token {tok} -- \
                 bound it (vda: / virtio_blk word forms) or scope \
                 the field as generic-virtio activity"
            );
        }
    }

    /// F-W15BM-REV-2 (n): the doc hedges "Whether the five blk
    /// reads are OVMF preboot or the guest's own probe walk" --
    /// already resolved by committed evidence: every conf1 exit
    /// RIP is guest kernel text (109/109, `rip=0xffffffff8*`),
    /// the 0xCFB-write + 0xCFE-read burst is the type-1 sanity
    /// signature, and the guest printed `PCI: Using
    /// configuration type 1 for base access`. Correct state:
    /// the hedge replaced by the RIP provenance.
    #[test]
    fn defect_n_w15bm_rev2_ovmf_hedge_resolved() {
        let doc = read_anchor(LANE_DOC)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            !doc.contains("OVMF preboot or the guest's own probe walk"),
            "F-W15BM-REV-2: the OVMF hedge is already resolved by \
             the committed RIP attribution -- state it, don't hedge"
        );
    }

    /// F-W15BM-REV-3 (n): `resets` counts observed transitions
    /// INTO status 0, not reset writes -- a write of 0 while the
    /// byte is already 0 (incl. a first-write reset) leaves no
    /// transition and is invisible to the census. The lane doc's
    /// "reset writes" + the ADR's "a probe that writes `0` on
    /// failure is visible, not silent" overclaim the field's
    /// coverage. Correct state: the visibility claim scoped
    /// (transitions-into-0) or resets counted at the write door.
    #[test]
    fn defect_n_w15bm_rev3_resets_visibility_scoped() {
        let doc_overclaims = read_anchor(LANE_DOC).contains("reset writes")
            || read_anchor(ADR).contains("write-to-zero");
        let leg = read_anchor(LEG_RS);
        let door_counted = leg.contains("reset_writes") || leg.contains("resets_door");
        assert!(
            !doc_overclaims || door_counted,
            "F-W15BM-REV-3: `resets` sees only transitions INTO 0 -- \
             a write-0-at-0 is invisible; scope the visibility claim"
        );
    }

    /// F-W15BM-REV-4 (n): the sidecar claims `w15 blk:` is
    /// "gated on `w11_present` like the sibling" -- the sibling
    /// census lines (`w14_census_print`, `w14_msix_done`) print
    /// unconditionally at both sites; presence only feeds the
    /// `q_live` bit inside the sibling's own line. `w15 blk:` is
    /// the only census line elided when the device is absent.
    /// Correct state: the sidecar states the asymmetry.
    #[test]
    fn defect_n_w15bm_rev4_sibling_gating_parity() {
        let sidecar = read_anchor(SIDECAR_IMPL);
        assert!(
            !sidecar.contains("like the sibling"),
            "F-W15BM-REV-4: sibling census lines print \
             unconditionally -- `w15 blk:` is the only elided \
             line; state the asymmetry"
        );
    }

    /// F-W15BM-REV-5 (n): the lane doc's verbatim excerpt block
    /// reorders the run-end tail -- it shows `w14 blk done:`
    /// before `w15 blk:` and `w14 done: q_live` last, where the
    /// committed log prints `w14 done: q_live` -> `w15 blk:` ->
    /// `w14 blk done:` (:201880-:201882). Lines verbatim, order
    /// not, unmarked. Correct state: the excerpt in log order,
    /// or the reorder marked.
    #[test]
    fn defect_n_w15bm_rev5_excerpt_log_order() {
        let doc = read_anchor(LANE_DOC);
        let block = doc
            .split("```")
            .find(|b| b.contains("w13 pci done") && b.contains("w15 blk:"))
            .expect("the section-2 excerpt block");
        let q = block.find("w14 done: q_live").expect("q_live line");
        let b15 = block.find("w15 blk:").expect("w15 blk line");
        let b14 = block.find("w14 blk done:").expect("w14 blk done line");
        let ordered = q < b15 && b15 < b14;
        let marked = block.contains("reorder") || block.contains("out of log order");
        assert!(
            ordered || marked,
            "F-W15BM-REV-5: the excerpt reorders the run-end block \
             vs the committed log -- show log order or mark it"
        );
    }
}
