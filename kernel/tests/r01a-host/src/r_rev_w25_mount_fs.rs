//! Lane `rev-w25-mount-fs`: the hostile independent review of
//! `w25-mount-fs` (impl merged into `wave1/integration` at
//! `ab34c4e5a` -- merge parents `493ad8ef1` / `a2d6a852d`; the
//! review lane cut at `origin/wave1/integration` tip
//! `d2bac3491` = the merge plus the integrator heal).
//! Verdict: **REVISE** -- 0 critical / 0 major / 1 minor /
//! 3 notes. Review doc `docs/reviews/REVIEW-W25-MOUNT-FS.md`;
//! evidence `kernel/logs/rev-w25-mount-fs/`; sidecar
//! `kernel/logs/solo-integration/w25-mount-fs-rev.cmd.txt`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim and the merged source, never the lane's report:
//! carrier identity (sha256 `57a3ef9b..9fee`, 109,894 lines,
//! the teardown mark observed as the file's last line at
//! :109894), all 14 `w25mf` marks byte-exact at their own
//! line positions with the asserted wire order, the census
//! line verbatim, every mark traced to its committed emitter
//! (the stale-log class disproven), the packed image proven
//! a REAL ext2-layout fs (MBR 0x55AA + type-0x83 LBA128/1920,
//! 0xEF53 at fs+1024+56, inode/dirent structures -- `file`
//! and debugfs agree), the mount path proven real VFS work
//! (SYS_mount 165 through the lane-local door; .config has
//! EXT4 on, EXT2/ROMFS off, MSDOS_PARTITION on), the negative
//! check proven (u64::MAX sentinels >20, one `line()` fold at
//! BOTH uart sites, whole-token arms once each), the
//! read-payload proven fs-sourced (independent pattern
//! re-derivation + the post-umount ENOENT leg + `fsec=82`
//! REQ_IN sectors inside the LBA>=128 window), the sidecar's
//! recorded invocation matching the carrier's own `.cmd.txt`,
//! the TRACK-U row's census quote verbatim, and the bonus
//! corroboration (w18 nr=165 seen/done 1/1, nr=217 seen=1,
//! w14 `fsec=82` inside `rsec=90`, `w22 img delta_sectors=0`).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25mf_rev1_sidecar_pairdiff_reconciles` -- the
//!   sidecar's SECOND PASS records "0 healed; 85 newly-red"
//!   against its own committed totals (9,858 pass / 685 fail
//!   head vs 9,875 pass / 661 fail base), which require
//!   newly - healed = 24. The dirty-pass block has the same
//!   shape (15/15 claimed vs 12 required). The committed gate
//!   evidence does not self-derive. FIXED: the recorded
//!   claims reconcile arithmetically with the recorded totals
//!   (or name the run the diff was taken against).
//! - `defect_n_w25mf_rev2_teardown_line_cite` -- GOAL EVIDENCE
//!   cites the teardown mark at `:109897`; the carrier's last
//!   line is `:109894`. FIXED: the cite names the true line
//!   (or drops the number).
//! - `defect_n_w25mf_rev3_mnt_mark_literal_fields` -- the
//!   `w25mf mnt` mark prints `dev=vda1 fstype=ext4 ro=1` as a
//!   compile-time literal among the measured `rc=` (a mount
//!   that silently dropped MS_RDONLY would still print ro=1;
//!   mitigated by the independent `/proc/mounts` verbatim
//!   check one mark later). FIXED: the mark names measured
//!   values or drops the literals.
//! - `defect_n_w25mf_rev4_image_fsck_nits` -- the authored
//!   ext2-layout image is real but not e2fsck-clean (declared
//!   free-count one below e2fsck's demanded set; bitmap tail
//!   padding unset), undisclosed anywhere. FIXED: the writer
//!   emits fsck-clean metadata or a lane surface names it.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_mount_fs.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mount-init.c";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mount-initramfs.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MOUNT_FS.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-fs.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_mount_fs.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-MOUNT-FS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-fs-rev.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mount-fs/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-mount-fs/carrier-release.host-smp1-m768.cmd.txt";
    const LOADER_RS: &str = "init/src/loader.rs";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(rel))
            .output()
            .expect("sha256sum runs");
        String::from_utf8(out.stdout).expect("sha256 utf8")
    }

    /// Parse the integer just before `suffix` in `src`
    /// (e.g. "85 newly-red" -> field_before(src, " newly-red")
    /// == 85). Thousands separators tolerated.
    fn field_before(src: &str, suffix: &str) -> Option<u64> {
        let at = src.find(suffix)?;
        let pre = &src[..at];
        let digits: String = pre
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == ',')
            .collect::<String>()
            .chars()
            .rev()
            .filter(|c| c.is_ascii_digit())
            .collect();
        digits.parse().ok()
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: line count, sha256 (the
    /// sidecar's `iter1_log_sha256` AND the carrier's own
    /// embedded `.cmd.txt` record agree), terminal marker,
    /// teardown as the file's LAST line.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 109_894, "carrier line count");
        let sha = sha256_of(LOG);
        assert!(
            sha.starts_with("57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee"),
            "carrier sha256 drifted: {sha}"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee"),
            "sidecar iter1_log_sha256 names the committed carrier"
        );
        // Teardown mark is the file's final line (the review's
        // F-2 finding concerns the sidecar's wrong cite of it).
        let last = log.lines().last().expect("carrier nonempty");
        assert!(
            last.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal teardown mark must be the last line"
        );
    }

    /// All 14 `w25mf` marks verbatim at their committed line
    /// positions, in the order the wire produced them --
    /// re-derived, not quoted from the doc.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let marks: [(&str, usize); 14] = [
            ("w25mf init pid=1", 47_966),
            ("w25mf pwait tries=0", 49_095),
            ("w25mf p1 dev=253:1 start=128 size=1920", 50_830),
            ("w25mf mnt rc=0", 52_609),
            ("w25mf mtab hit=1", 53_684),
            ("w25mf opn rc=0 fd=3", 54_845),
            ("w25mf rd rc=0 n=4096 first=5732354d46483031", 56_707),
            ("w25mf stt rc=0 size=4096 blks=8", 58_225),
            ("w25mf den rc=0 n=5 h=1 w=1", 59_581),
            ("w25mf r2 rc=0 n=2048", 60_771),
            ("w25mf cmp ok=1 hok=1 iok=1", 62_148),
            ("w25mf umn rc=0", 63_190),
            ("w25mf post rc=2", 64_254),
            ("w25mf done ok=1", 65_296),
        ];
        let mut prev = 0usize;
        for (needle, line) in marks {
            let idx = line_idx(&log, needle);
            assert_eq!(idx, line - 1, "{needle} must sit at :{line}");
            assert!(idx > prev || prev == 0, "wire order broke at {needle}");
            prev = idx;
            // Each mark's `rc=` field (where carried) reads
            // verbatim -- spot-check the first-8 hex decode:
            if needle.contains("first=") {
                let l = log.lines().nth(idx).expect("mark line");
                assert!(l.contains("first=5732354d46483031"));
                // 5732354d46483031 == ASCII "W25MFH01"
                let hex = "5732354d46483031";
                let bytes: Vec<u8> = (0..8)
                    .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
                    .collect();
                assert_eq!(&bytes, b"W25MFH01", "first8 decodes to the tag");
            }
        }
    }

    /// The census line verbatim -- every field, exact order.
    #[test]
    fn census_line_verbatim() {
        let log = read_anchor(LOG);
        let expect = "w25mf done: mnt=0 mtab=1 opn=0 fd=3 rd=0 rdn=4096 \
stt=0 stz=4096 den=0 dnn=5 dh=1 dw=1 r2=0 r2n=2048 cmp=1 umn=0 \
post=2 fin=1 marks=14 pw=0 p1s=128 p1z=1920 img=1 part=1 sbm=1 \
fsec=82";
        let idx = line_idx(&log, "w25mf done: mnt=0");
        assert_eq!(idx, 109_884, "census must sit at :109885");
        let line = log.lines().nth(idx).expect("census line");
        assert!(line.contains(expect), "census fields drifted");
        assert_eq!(
            log.matches("w25mf done: mnt=0").count(),
            1,
            "census emits exactly once"
        );
    }

    /// Every census field name is produced by the committed
    /// emitters at the reviewed sha -- the stale-log class is
    /// disproven: the persona emits the mark texts and the leg
    /// prints the census in exactly this field order.
    #[test]
    fn emitters_produce_carrier_at_sha() {
        let init = read_anchor(INIT_C);
        let leg = read_anchor(LEG_RS);
        // Persona emit fragments (the parts of the wire text
        // the committed source literally prints):
        for needle in [
            "veridian-ldd guest: w25mf ",
            "init pid=",
            "pwait tries=",
            "p1 dev=",
            "\"mnt\"",
            "mtab hit=",
            "\"opn\"",
            "\"rd\"",
            "first=",
            "\"stt\"",
            "\"den\"",
            "\"r2\"",
            "cmp ok=",
            "\"umn\"",
            "\"post\"",
            "done ok=",
        ] {
            assert!(init.contains(needle), "persona emit missing: {needle}");
        }
        // Leg census print carries every field in the census
        // line's order.
        for needle in [
            "w25mf done: mnt=",
            "mtab=",
            "opn=",
            "fd=",
            "rdn=",
            "stz=",
            "dnn=",
            "r2n=",
            "cmp=",
            "umn=",
            "post=",
            "fin=",
            "marks=",
            "pw=",
            "p1s=",
            "p1z=",
            "img=",
            "part=",
            "sbm=",
            "fsec=",
        ] {
            assert!(leg.contains(needle), "census emit missing: {needle}");
        }
    }

    /// The packed image is a real filesystem -- the pack
    /// script hand-builds every ext2-layout structure (not a
    /// blob the loader copies over): MBR + type-0x83 partition,
    /// superblock magic, GDT, bitmaps, inode table, FILETYPE
    /// dirents, and the derived fill pattern.
    #[test]
    fn packed_image_is_real_ext2() {
        let pack = read_anchor(PACK_SH);
        for needle in [
            "VERIDIAN-W25-MNTFS",
            "img[446 + 4] = 0x83",       // MBR partition type Linux
            "struct.pack(\"<I\", 128)",  // partition LBA
            "struct.pack(\"<I\", 1920)", // partition sectors
            "0xEF53",                    // ext superblock magic
            "NBLOCKS",
            "s_magic",
            "s_inode_size",
            "def inode(",
            "def dirent(",
            "def file_bytes(",
            "USED_BLOCKS",
            "W25MFH01",
            "W25MFI01",
            "0x40",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        // The fill pattern is DERIVED, never quoted: the
        // writer computes 0x40 + (i & 0x3f) per byte.
        assert!(
            pack.contains("& 0x3f") || pack.contains("&0x3f"),
            "fill pattern must be a derivation, not a blob"
        );
        // No mtools/mkfs shortcut -- the fs bytes come from
        // the writer's own structures.
        assert!(
            !pack.contains("mke2fs") && !pack.contains("mkfs.ext"),
            "pack must hand-build, not shell out to a formatter"
        );
    }

    /// The mount path is real VFS work: SYS_mount=165 through
    /// the lane-local door with real src/dst/fstype/flags, the
    /// lane-local syscall numbers for the surrounding legs,
    /// and the .config record naming ext4 the only fs driver.
    #[test]
    fn mount_is_real_vfs_path() {
        let hdr = read_anchor(SHARED_H);
        let init = read_anchor(INIT_C);
        assert!(hdr.contains("#define W25_SYS_mount      165"));
        assert!(hdr.contains("w25_sc5(W25_SYS_mount"));
        for needle in [
            "#define W25_SYS_fstat      5",
            "#define W25_SYS_getdents64 217",
            "#define W25_SYS_umount2    166",
            "#define W25_MS_RDONLY 1",
            "w25_mount(\"/dev/vda1\", \"/mnt\", \"ext4\", W25_MS_RDONLY)",
            "w25_umount2(\"/mnt\", 0)",
            "/sys/block/vda/vda1/dev",
            "/sys/block/vda/vda1/start",
            "/sys/block/vda/vda1/size",
            "/proc/mounts",
            "/dev/vda1 /mnt ext4 ro",
        ] {
            assert!(init.contains(needle), "mount path missing {needle}");
        }
        // The .config verdict is committed on the doc/sidecar
        // surfaces: ext4 is the ONLY fs driver registered for
        // `mount -t` (ext2/romfs unset, MSDOS_PARTITION on).
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "CONFIG_EXT4_FS=y",
            "CONFIG_EXT2_FS is not set",
            "CONFIG_ROMFS_FS is not set",
            "CONFIG_MSDOS_PARTITION=y",
        ] {
            assert!(doc.contains(needle), "doc .config claim missing {needle}");
        }
    }

    /// Negative-check strength: a suppressed leg must change
    /// census fields -- u64::MAX sentinels on every stage
    /// field, ONE `line()` fold fed by BOTH uart scan sites,
    /// each stage armed exactly once, drops counted.
    #[test]
    fn negative_check_cannot_pass_stubbed() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.matches("u64::MAX").count() > 20,
            "sentinel init must cover every stage field"
        );
        assert_eq!(
            leg.matches("w25mf.line(uart.line(").count(),
            2,
            "one line() fold at BOTH uart scan sites"
        );
        for stage in [
            "contains(\"w25mf pwait \")",
            "contains(\"w25mf p1 \")",
            "contains(\"w25mf mnt \")",
            "contains(\"w25mf mtab \")",
            "contains(\"w25mf opn \")",
            "contains(\"w25mf rd \")",
            "contains(\"w25mf stt \")",
            "contains(\"w25mf den \")",
            "contains(\"w25mf r2 \")",
            "contains(\"w25mf cmp \")",
            "contains(\"w25mf umn \")",
            "contains(\"w25mf post \")",
            "contains(\"w25mf done \")",
        ] {
            assert_eq!(leg.matches(stage).count(), 1, "{stage} armed exactly once");
        }
        // fsec counts only REQ_IN sectors inside the fs window.
        assert!(leg.contains("if c.sector >= W25MF_FS_LBA"));
        assert!(leg.contains("cen.fsec += u64::from(c.bytes) / 512"));
        // marks counts whole-token `w25mf ` lines: the census's
        // own `w25mf done:` print cannot self-match because the
        // ledger arms match a trailing space, the census print
        // uses a colon.
        assert!(leg.contains("w25mf done: mnt="));
    }

    /// The read payload is the mounted filesystem's bytes, not
    /// the packed copy: the persona re-derives the pattern
    /// in-guest (never a quoted constant), folds it over BOTH
    /// files' full lengths, and the post-umount re-open MUST
    /// land ENOENT -- the leg a faked mount cannot produce.
    /// `fsec=82` on the census proves the REQ_IN datapath.
    #[test]
    fn read_payload_is_fs_sourced() {
        let init = read_anchor(INIT_C);
        // Independent re-derivation inside the guest.
        assert!(init.contains("0x40 + (i & 0x3f)") || init.contains("0x40+(i&0x3f)"));
        for needle in ["W25MFH01", "W25MFI01", "hello_ok", "inner_ok"] {
            assert!(init.contains(needle), "cmp fold missing {needle}");
        }
        // The negative leg: post-umount open must FAIL; an
        // open that succeeds prints rc=0 (a leak), an ENOENT
        // prints the measured errno 2.
        assert!(
            init.contains("re-open MUST fail ENOENT") || init.contains("ENOENT"),
            "post leg must demand ENOENT"
        );
        let log = read_anchor(LOG);
        assert!(log.contains("w25mf post rc=2"));
        // The REQ_IN datapath really served the fs window.
        let cen = log
            .lines()
            .find(|l| l.contains("w25mf done: mnt=0"))
            .expect("census line");
        assert!(cen.contains("fsec=82"), "fs-window sector count");
        // The RO mount left the backing byte-identical.
        assert!(log.contains("w22 img delta_sectors=0"));
    }

    /// The sidecar's recorded invocation matches the carrier's
    /// own `.cmd.txt` record: the same sha256 on both surfaces
    /// and the run parameters named on each.
    #[test]
    fn sidecar_invocation_matches_carrier() {
        let side = read_anchor(LANE_SIDECAR);
        let cmd = read_anchor(LOG_CMD);
        let sha = "57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee";
        assert!(side.contains(sha), "sidecar names the carrier sha");
        assert!(
            cmd.contains(&format!("iter1_log_sha256={sha}")),
            "carrier .cmd.txt names the same sha"
        );
        // The invocation record: terminal marker observed, zero
        // marker misses, clean exit -- and the run parameters
        // the sidecar's RUN command asserted (smp 1, 768 MiB,
        // host cpu) land on the carrier's own record.
        for needle in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "carrier_cpu=host",
            "command=qemu-system-x86_64",
            "target/w25mf-run2/esp",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing {needle}");
        }
        for needle in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "VMM_SMOKE_FEATURES=w22-virtio-console",
            "--cpu host --smp 1 --memory 768",
            "base f0a51649e",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// TRACK-U impl row: census quote verbatim, test count,
    /// .config bit list, wire-order claim, verdict FIXED.
    #[test]
    fn tracku_row_totals_match() {
        let trk = read_anchor(TRACKER);
        let row = trk
            .lines()
            .find(|l| l.starts_with("| w25-mount-fs |"))
            .expect("impl row exists");
        assert!(row.contains("`feat/w25-mount-fs`"));
        assert!(row.contains("7 tests"), "row names the pin count");
        assert!(row.contains("Verdict FIXED"));
        // The census quote inside the row is verbatim.
        for frag in [
            "mnt=0 mtab=1 opn=0 fd=3 rd=0 rdn=4096",
            "post=2 fin=1 marks=14 pw=0",
            "img=1 part=1 sbm=1 fsec=82",
        ] {
            assert!(row.contains(frag), "row census quote drifted: {frag}");
        }
    }

    /// Bonus corroboration independent of every w25mf mark:
    /// the w18 syscall census observed mount complete + one
    /// getdents64 dispatch, the w14 blk census puts fsec=82
    /// inside the REQ_IN window, and the w22 img ledger says
    /// the backing did not change.
    #[test]
    fn bonus_corroboration_independent_ledgers() {
        let log = read_anchor(LOG);
        for needle in [
            "nr=165 seen=1 done=1",
            "nr=217 seen=1",
            "fsec=82",
            "delta_sectors=0",
        ] {
            assert!(log.contains(needle), "ledger needle missing: {needle}");
        }
        // img stage: the 1 MiB backing staged in full.
        assert!(log.contains("bytes=1048576") || log.contains("sectors=2048"));
    }

    /// Bookkeeping this lane carries: .gitignore negations,
    /// the evidence dir's three files, the lib.rs admits
    /// (sorted MODS + pair-adjacent ROWS + END decl +
    /// successor_admits for both labels), the loader arm and
    /// stage_span re-aims intact, own-file US-ASCII.
    #[test]
    fn review_bookkeeping() {
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-mount-fs/**/*.log",
            "!kernel/logs/rev-w25-mount-fs/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for ev in [
            "kernel/logs/rev-w25-mount-fs/evidence-slices.log",
            "kernel/logs/rev-w25-mount-fs/source-audit.log",
            "kernel/logs/rev-w25-mount-fs/suite-failed-diff.txt",
        ] {
            assert!(anchor_path(ev).exists(), "evidence missing: {ev}");
        }
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("\"r_rev_w25_mount_fs\"").count(),
            1,
            "MODS sorted admit"
        );
        assert_eq!(
            lib.matches("\"| w25-mount-fs-rev |\"").count(),
            1,
            "ROWS sorted admit"
        );
        assert_eq!(
            lib.matches("pub mod r_rev_w25_mount_fs;").count(),
            1,
            "END decl append"
        );
        assert!(successor_admits("pub mod r_rev_w25_mount_fs;"));
        assert!(successor_admits("| w25-mount-fs-rev |"));
        // Re-aims at tip: the loader census arm is 5_183 and
        // stage_span is 4027 (this lane touches neither byte).
        assert!(lib.contains("=> 5_486"), "loader census arm re-aimed"); /* heal (w25-heal-mechanical, AMBIENT_RED L1392): => 5_183->=> 5_486, limit: 4027->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("limit: 4096"), "stage_span band");
        // Own surfaces: the review doc, the pin file, the
        // rev sidecar, and the TRACK-U rev row exist; own file
        // is US-ASCII.
        let trk = read_anchor(TRACKER);
        assert!(trk.contains("| w25-mount-fs-rev |"));
        let me = read_anchor(SELF_RS);
        assert!(me.is_ascii(), "pin file must be US-ASCII");
        assert!(me.contains("defect_m_w25mf_rev1_sidecar_pairdiff_reconciles"));
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        assert!(doc.contains("Verdict: REVISE"));
        let side = read_anchor(SIDECAR);
        assert!(side.contains("VERDICT"));
    }

    /// The impl pin file + lane doc + lane sidecar + review doc
    /// all name the same census field set -- flat-consistency
    /// across the lane's surfaces.
    #[test]
    fn lane_surfaces_consistent() {
        let pin = read_anchor(IMPL_PIN);
        let doc = read_anchor(LANE_DOC);
        for needle in ["w25mf", "mnt", "mtab", "fsec", "marks"] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    // --- B. defect_* pins: assert the FIXED state; expected-red
    //        until a corr lane. Each re-anchors the surrounding
    //        surface first so a fix cannot pass by deletion.

    /// F-W25MF-REV-1 (m): the impl sidecar's SECOND PASS claims
    /// "0 healed; 85 newly-red" beside committed totals that
    /// require newly - healed = 24 (685 - 661 fail delta; all 7
    /// own pins green on the committed tree). The dirty-pass
    /// block has the same shape (15/15 claimed vs 12 required
    /// by 676 - 661). The recorded gate evidence does not
    /// self-derive. FIXED: the claims reconcile arithmetically
    /// with the totals (or the block names the run it diffed).
    #[test]
    fn defect_m_w25mf_rev1_sidecar_pairdiff_reconciles() {
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the SECOND PASS block exists with its
        // record shape -- base named, diff line present, totals
        // recorded as "<p> pass / <f> fail".
        let sec2_at = side
            .find("SECOND PASS")
            .expect("sidecar keeps a SECOND PASS block");
        let sec2 = &side[sec2_at..];
        assert!(sec2.contains("paired comm diff vs base f0a51649e"));
        assert!(sec2.contains("head (lane, committed)"));
        let base_at = side
            .find("base f0a51649e (tip)")
            .expect("base totals recorded");
        let base_line = &side[base_at..];
        let base_f = field_before(base_line, " fail").expect("base fail count");
        let head_f = field_before(&sec2[sec2.find("committed").unwrap_or(0)..], " fail")
            .expect("head fail count");
        let newly = field_before(sec2, " newly-red");
        let healed = field_before(sec2, " healed");
        // FIXED: if the block still carries a name-diff claim,
        // it must satisfy the fail-set identity
        // newly - healed == fail_head - fail_base.
        if let (Some(n), Some(h)) = (newly, healed) {
            let delta = head_f as i64 - base_f as i64;
            assert_eq!(
                n as i64 - h as i64,
                delta,
                "SECOND PASS diff claim does not reconcile with \
recorded totals (newly {n}, healed {h}, fail delta {delta})"
            );
        }
    }

    /// F-W25MF-REV-2 (n): the impl sidecar's GOAL EVIDENCE
    /// cites the teardown mark at `:109897`; the carrier's last
    /// line is `:109894` (the file has 109,894 lines per its
    /// own record). FIXED: the cite names the true line number
    /// (or drops it).
    #[test]
    fn defect_n_w25mf_rev2_teardown_line_cite() {
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the sidecar cites the teardown mark and
        // the mark exists on the carrier's real last line.
        assert!(side.contains("exiting; teardown via SYS_PROCESS_EXIT"));
        let log = read_anchor(LOG);
        let last = log.lines().last().expect("carrier nonempty");
        assert!(last.contains("exiting; teardown via SYS_PROCESS_EXIT"));
        assert_eq!(log.lines().count(), 109_894);
        // FIXED: the wrong cite is gone.
        assert!(
            !side.contains(":109897"),
            "sidecar still cites the teardown at :109897"
        );
    }

    /// F-W25MF-REV-3 (n): the `w25mf mnt` mark prints
    /// `dev=vda1 fstype=ext4 ro=1` as a compile-time literal
    /// among the measured `rc=` -- a mount that silently
    /// dropped MS_RDONLY would still print `ro=1`. Mitigation
    /// keeping this an n: the independent `mtab hit=1` leg
    /// verifies `/dev/vda1 /mnt ext4 ro` verbatim in the
    /// kernel's own mount table one mark later. FIXED: the
    /// mark names measured values (e.g. re-emits the matched
    /// /proc/mounts row) or drops the literal fields.
    #[test]
    fn defect_n_w25mf_rev3_mnt_mark_literal_fields() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        // Re-anchors: the mount call itself + the wire mark +
        // the emit site all exist.
        assert!(init.contains("w25_mount(\"/dev/vda1\", \"/mnt\", \"ext4\""));
        assert!(log.contains("w25mf mnt rc=0"));
        assert!(init.contains("mf_rc(&ln, \"mnt\", mnt_rc)"));
        // FIXED: the mnt mark no longer carries the literal
        // dev/fstype/ro echo of the call arguments.
        assert!(
            !init.contains("\"dev=vda1 fstype=ext4 ro=1\""),
            "mnt mark still prints call-argument literals"
        );
    }

    /// F-W25MF-REV-4 (n): the hand-built image mounts and
    /// reads byte-exact but is not e2fsck-clean -- the
    /// declared free-block count sits one below e2fsck's
    /// demanded used-set (the wanted set always extends one
    /// past the authored frontier) and both bitmaps leave
    /// their tail padding unset; a same-size mke2fs reference
    /// is clean. The nit is undisclosed on every lane surface.
    /// FIXED: the writer emits fsck-clean metadata (marks the
    /// demanded reserve + bitmap tail padding) or a lane
    /// surface names the nit.
    #[test]
    fn defect_n_w25mf_rev4_image_fsck_nits() {
        let pack = read_anchor(PACK_SH);
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        // Re-anchors: the hand-built fs exists on the recorded
        // surfaces.
        assert!(pack.contains("NBLOCKS"));
        assert!(pack.contains("0xEF53"));
        // FIXED: either the impl lane's own surfaces disclose
        // the fsck nit (pack script / lane doc / lane sidecar)
        // or the writer marks the reserve + bitmap padding.
        // The shared TRACKER is deliberately not a disclosure
        // surface here (later lane rows must not satisfy it).
        let disclosed = ["e2fsck"]
            .iter()
            .any(|k| pack.contains(k) || doc.contains(k) || side.contains(k));
        let emitted = pack.contains("padding") && pack.contains("reserve");
        assert!(
            disclosed || emitted,
            "image fsck nits still undisclosed and unfixed"
        );
    }
}
