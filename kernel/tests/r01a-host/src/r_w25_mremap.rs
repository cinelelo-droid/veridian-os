//! Lane `w25-mremap`: host pins for the guest's mremap(2)
//! surface proven end to end as the measured object for the
//! first time -- the full resize loop on the anonymous-map
//! surfaces w25-mmap-fault and w25-file-mmap already proved:
//! grow-in-place at the same VA, MAYMOVE relocation with
//! byte-exact contents at the new VA and the old VA faulting,
//! shrink, MREMAP_DONTUNMAP's same-size move semantics, and
//! the -ENOMEM/-EINVAL/-EFAULT refusal doors -- all verified
//! inside the guest's own Linux kernel under the carrier.
//! Evidence carried verbatim in
//! `kernel/logs/w25-mremap/carrier-release.host-smp1-m768.log`.
//!
//! The guest's Linux carrier had never seen an mremap mark
//! anywhere in the tree -- the grow/relocate/shrink/dontunmap
//! chain and every refusal door were unexercised. This lane's
//! persona (one static binary packed as a standalone
//! initramfs, -nostdlib, no busybox -- the w25 family pack
//! shape) drives the chain deterministically: a 4 MiB
//! PROT_NONE reservation plus a head-carve mints a known free
//! hole above the base map, so grow-in-place is decided by
//! construction rather than the kernel's next-free-slot pick;
//! a blocker VMA parked flush against the grown map turns the
//! MAYMOVE leg into a real relocation (the kernel only moves
//! when growth is actually blocked); the old VA's unmapping is
//! proven by read(2)-from-/dev/zero earning -EFAULT into the
//! dead range (write() to /dev/null never dereferences the
//! buffer and cannot probe); DONTUNMAP's same-size move leaves
//! the old VMA mapped and re-faulting zero pages. Every mark
//! emits AFTER its own rc check carrying the rc verbatim. The
//! leg's new `w25mr done` census counts the twenty-two stage
//! markers plus the cnt mark's mr/mm/um/ef per-syscall ledger
//! fields.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mremap-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mremap-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mremap-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MREMAP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mremap.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-mremap/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: `mm=`/`um=` are suffix-collided by `dmm=`/`eum=`
    /// on the done line -- the ledger parses ride the
    /// space-prefixed needles.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-12).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the twenty-two per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25mr done` census print naming every counter --
    /// printing strictly after w25-itimer's own `w25it done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25mr_ini",
            "let mut w25mr_rsv",
            "let mut w25mr_map",
            "let mut w25mr_fil",
            "let mut w25mr_gip",
            "let mut w25mr_zfi",
            "let mut w25mr_blk",
            "let mut w25mr_enm",
            "let mut w25mr_mov",
            "let mut w25mr_old",
            "let mut w25mr_shr",
            "let mut w25mr_sht",
            "let mut w25mr_dmm",
            "let mut w25mr_dtm",
            "let mut w25mr_eif",
            "let mut w25mr_eib",
            "let mut w25mr_eiu",
            "let mut w25mr_eid",
            "let mut w25mr_eum",
            "let mut w25mr_unm",
            "let mut w25mr_cnt",
            "let mut w25mr_all",
            "let mut w25mr_mr",
            "let mut w25mr_mm",
            "let mut w25mr_um",
            "let mut w25mr_ef",
            "contains(\"w25mr ini \")",
            "contains(\"w25mr rsv \")",
            "contains(\"w25mr map \")",
            "contains(\"w25mr fil \")",
            "contains(\"w25mr gip \")",
            "contains(\"w25mr zfi \")",
            "contains(\"w25mr blk \")",
            "contains(\"w25mr enm \")",
            "contains(\"w25mr mov \")",
            "contains(\"w25mr old \")",
            "contains(\"w25mr shr \")",
            "contains(\"w25mr sht \")",
            "contains(\"w25mr dmm \")",
            "contains(\"w25mr dtm \")",
            "contains(\"w25mr eif \")",
            "contains(\"w25mr eib \")",
            "contains(\"w25mr eiu \")",
            "contains(\"w25mr eid \")",
            "contains(\"w25mr eum \")",
            "contains(\"w25mr unm \")",
            "contains(\"w25mr cnt \")",
            "contains(\"w25mr all \")",
            "w25mr done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-two scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25mr_ini += 1",
            "w25mr_rsv += 1",
            "w25mr_map += 1",
            "w25mr_fil += 1",
            "w25mr_gip += 1",
            "w25mr_zfi += 1",
            "w25mr_blk += 1",
            "w25mr_enm += 1",
            "w25mr_mov += 1",
            "w25mr_old += 1",
            "w25mr_shr += 1",
            "w25mr_sht += 1",
            "w25mr_dmm += 1",
            "w25mr_dtm += 1",
            "w25mr_eif += 1",
            "w25mr_eib += 1",
            "w25mr_eiu += 1",
            "w25mr_eid += 1",
            "w25mr_eum += 1",
            "w25mr_unm += 1",
            "w25mr_cnt += 1",
            "w25mr_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "rsv", "map", "fil", "gip", "zfi", "blk", "enm", "mov", "old", "shr", "sht",
            "dmm", "dtm", "eif", "eib", "eiu", "eid", "eum", "unm", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25mr {stage} \") {{"))
                    .count(),
                2,
                "w25mr {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-itimer's `w25it done: ini=` line.
        let it = leg.find("w25it done: ini=").unwrap();
        let mine = leg.find("w25mr done: ini=").unwrap();
        assert!(it < mine, "mremap census must print after itimer's");
        // The dispatch's per-syscall call ledger: a decimal
        // field parser fed from the `w25mr cnt ` mark at BOTH
        // arm sites, printed on the done line.
        for needle in [
            "fn w25mr_dec_field",
            "w25mr_dec_field(uart.line(n), \"mr=\")",
            "w25mr_dec_field(uart.line(uart.pending()), \"mr=\")",
            "print(\" mr=\");",
            "print(\" mm=\");",
            "print(\" um=\");",
            "print(\" ef=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25mr_mr +=", "w25mr_mm +=", "w25mr_um +=", "w25mr_ef +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the mremap chain the evidence flows
    /// through: the reservation + head-carve -> the 8 KiB base
    /// map + fill -> grow-in-place with the grown half's
    /// zero-fill -> the blocker VMA -> the -ENOMEM door -> the
    /// MAYMOVE relocation -> the old VA's -EFAULT probes ->
    /// shrink -> the tail's -EFAULT -> the DONTUNMAP map and
    /// same-size move -> the four -EINVAL doors -> the -EFAULT
    /// unmapped-old door -> teardown -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25mr_mremap(map, 8192, 16384, 0, 0)",
            "w25mr_mremap(map, 16384, 32768, 0, 0)",
            "w25mr_mremap(map, 16384, 32768, W25MR_MREMAP_MAYMOVE, 0)",
            "w25mr_mremap(nva, 32768, 8192, 0, 0)",
            "w25mr_mremap(dmm, 8192, 8192,",
            "W25MR_MREMAP_DONTUNMAP",
            "w25mr_mremap(nva, 8192, 16384, W25MR_MREMAP_FIXED, 0)",
            "w25mr_mremap(nva, 8192, 16384, 0x8, 0)",
            "w25mr_mremap(nva + 1, 8192, 16384, 0, 0)",
            "w25mr_mremap(W25MR_RESV_VA + W25MR_RESV_LEN, 4096, 8192",
            "w25mr_mmap(W25MR_RESV_VA, W25MR_RESV_LEN, W25MR_PROT_NONE",
            "w25mr_mmap(map + 16384, 4096, W25MR_PROT_NONE",
            "w25mr_probe_efault(zfd, map)",
            "w25mr_probe_efault(zfd, map + 4096)",
            "w25mr_probe_efault(zfd, nva + 16384)",
            "w25mr_fnv",
            "w25mr_fill",
            "w25mr_all_zero",
            "w25mr ini pid=",
            "w25mr rsv ptr=",
            "w25mr map ptr=",
            "w25mr fil ck=",
            "w25mr gip ptr=",
            "w25mr zfi z=",
            "w25mr blk ptr=",
            "w25mr enm rc=",
            "w25mr mov ptr=",
            "w25mr old p0=",
            "w25mr shr ptr=",
            "w25mr sht p=",
            "w25mr dmm ptr=",
            "w25mr dtm ptr=",
            "w25mr eif rc=",
            "w25mr eib rc=",
            "w25mr eiu rc=",
            "w25mr eid rc=",
            "w25mr eum rc=",
            "w25mr unm u=",
            "w25mr cnt mr=",
            "w25mr all ini=",
            "w25mr fail ",
        ] {
            assert!(init.contains(needle), "w25-mremap-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: ten mremap legs (gip, enm, mov, shr,
        // dtm, eif, eib, eiu, eid, eum), four mmaps (rsv, map,
        // blk, dmm), six munmaps (the head-carve + five
        // teardown), three -EFAULT read-probes (old's two +
        // sht) -- the persona's own ledger counts them.
        assert_eq!(
            init.matches("w25mr_mremap(").count(),
            10,
            "expected 10 mremap legs"
        );
        assert_eq!(
            init.matches("w25mr_mmap(").count(),
            4,
            "expected 4 mmap legs"
        );
        assert_eq!(
            init.matches("w25mr_munmap(").count(),
            6,
            "expected 6 munmap legs"
        );
        assert_eq!(
            init.matches("w25mr_probe_efault(").count(),
            3,
            "expected 3 EFAULT probes"
        );
        // The literals the wire records byte-exact.
        for needle in [
            "16384",
            "32768",
            "8192",
            "0x8",
            "-W25MR_ENOMEM",
            "-W25MR_EINVAL",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the mremap syscall number,
        // the MREMAP_ flag words, the reservation VA, and the
        // errnos the refusal doors ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MR_SYS_mremap 25",
            "W25MR_MREMAP_MAYMOVE   1",
            "W25MR_MREMAP_FIXED     2",
            "W25MR_MREMAP_DONTUNMAP 4",
            "W25MR_PROT_NONE",
            "W25MR_MAP_ANONYMOUS",
            "W25MR_ENOMEM 12",
            "W25MR_EFAULT 14",
            "W25MR_EINVAL 22",
            "0x600000000000UL",
            "w25mr_sc6",
            "w25mr_mmap",
            "w25mr_mremap",
            "w25mr_munmap",
            "w25mr_probe_efault",
            "w25-proc-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-mremap-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-mremap-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/zero",
            "w25-mremap-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated mremap surface -- the
    /// reservation-carved hole, the grow-in-place at the same
    /// VA with the grown half zero-filling, the blocked
    /// -ENOMEM refusal, the MAYMOVE relocation with the full
    /// 16 KiB landing byte-exact at the new VA while the old
    /// VA faults, the shrink releasing the tail, the
    /// DONTUNMAP same-size move leaving the old VMA mapped and
    /// zero-refaulting, the four -EINVAL doors and the -EFAULT
    /// unmapped-old door -- with the aggregate, the census,
    /// and the wire order asserted.
    #[test]
    fn carrier_log_mremap_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25mr ini pid=",
            "w25mr rsv ptr=",
            "w25mr map ptr=",
            "w25mr fil ck=",
            "w25mr gip ptr=",
            "w25mr zfi z=",
            "w25mr blk ptr=",
            "w25mr enm rc=",
            "w25mr mov ptr=",
            "w25mr old p0=",
            "w25mr shr ptr=",
            "w25mr sht p=",
            "w25mr dmm ptr=",
            "w25mr dtm ptr=",
            "w25mr eif rc=",
            "w25mr eib rc=",
            "w25mr eiu rc=",
            "w25mr eid rc=",
            "w25mr eum rc=",
            "w25mr unm u=",
            "w25mr cnt mr=",
            "w25mr all ini=",
            "w25mr done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25mr ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // rsv: the reservation + head-carve at the fixed VA --
        // the hole-minting munmap returned rc 0.
        let rsv = log
            .lines()
            .find(|l| l.contains("w25mr rsv ptr="))
            .unwrap_or("");
        assert!(
            rsv.contains("ptr=0000600000000000"),
            "rsv not at the fixed VA"
        );
        assert_eq!(sfield(rsv, "uhr="), 0, "head-carve munmap rc != 0");
        assert_eq!(field(rsv, " ok="), 1, "rsv stage verdict != 1");
        // map + fil: the 8 KiB base map landed at the hole's
        // base; the fill read back a nonzero checksum.
        let map = log
            .lines()
            .find(|l| l.contains("w25mr map ptr="))
            .unwrap_or("");
        assert!(map.contains("ptr=0000600000000000"), "map not at hole base");
        assert_eq!(field(map, " ok="), 1, "map stage verdict != 1");
        let fil = log
            .lines()
            .find(|l| l.contains("w25mr fil ck="))
            .unwrap_or("");
        assert!(fil.contains("ck=9dd1080e82d90383"), "fill checksum drifted");
        assert_eq!(field(fil, " ok="), 1, "fil stage verdict != 1");
        // gip: grow 8K -> 16K WITHOUT MAYMOVE -- the same VA
        // (the hole admits the growth) and the first 8 KiB
        // intact (pv=1).
        let gip = log
            .lines()
            .find(|l| l.contains("w25mr gip ptr="))
            .unwrap_or("");
        assert!(gip.contains("ptr=0000600000000000"), "gip relocated");
        assert_eq!(field(gip, "same="), 1, "gip not in place");
        assert_eq!(field(gip, "pv="), 1, "gip contents changed");
        assert_eq!(field(gip, " ok="), 1, "gip stage verdict != 1");
        // zfi: the grown half [8K,16K) read zero-fill (z=1)
        // and took the second pattern (wr=1).
        let zfi = log
            .lines()
            .find(|l| l.contains("w25mr zfi z="))
            .unwrap_or("");
        assert_eq!(field(zfi, "z="), 1, "grown half not zero-fill");
        assert_eq!(field(zfi, "wr="), 1, "grown half not writable");
        assert!(zfi.contains("ck=22a58e916c7a4383"), "16K checksum drifted");
        assert_eq!(field(zfi, " ok="), 1, "zfi stage verdict != 1");
        // blk: the blocker VMA flush at map+16K.
        let blk = log
            .lines()
            .find(|l| l.contains("w25mr blk ptr="))
            .unwrap_or("");
        assert!(blk.contains("ptr=0000600000004000"), "blocker misplaced");
        assert_eq!(field(blk, " ok="), 1, "blk stage verdict != 1");
        // enm: growth past the blocker without MAYMOVE earns
        // -ENOMEM verbatim.
        let enm = log
            .lines()
            .find(|l| l.contains("w25mr enm rc="))
            .unwrap_or("");
        assert_eq!(sfield(enm, "rc="), -12, "enm door != -ENOMEM");
        assert_eq!(field(enm, " ok="), 1, "enm stage verdict != 1");
        // mov: the same growth WITH MAYMOVE relocates the VMA;
        // the full 16 KiB lands byte-exact at the new VA
        // (pv=1 against the zfi checksum), and the new VA is
        // NOT the reserved band.
        let mov = log
            .lines()
            .find(|l| l.contains("w25mr mov ptr="))
            .unwrap_or("");
        assert!(!mov.contains("ptr=0000600000000000"), "mov stayed in place");
        assert_eq!(field(mov, "moved="), 1, "mov not relocated");
        assert_eq!(field(mov, "pv="), 1, "mov contents not byte-exact");
        assert_eq!(field(mov, " ok="), 1, "mov stage verdict != 1");
        // old: both read-probes into the old VA range earn
        // -EFAULT -- the range is unmapped.
        let old = log
            .lines()
            .find(|l| l.contains("w25mr old p0="))
            .unwrap_or("");
        assert_eq!(sfield(old, "p0="), -14, "old VA probe 0 != -EFAULT");
        assert_eq!(sfield(old, "p1="), -14, "old VA probe 1 != -EFAULT");
        assert_eq!(field(old, " ok="), 1, "old stage verdict != 1");
        // shr: shrink 32K -> 8K at the same VA (kernels never
        // relocate a shrink), first 8 KiB preserved.
        let shr = log
            .lines()
            .find(|l| l.contains("w25mr shr ptr="))
            .unwrap_or("");
        assert_eq!(field(shr, "same="), 1, "shr relocated");
        assert_eq!(field(shr, "pv="), 1, "shr contents changed");
        assert_eq!(field(shr, " ok="), 1, "shr stage verdict != 1");
        // sht: the released tail faults -- read into nva+16K
        // earns -EFAULT.
        let sht = log
            .lines()
            .find(|l| l.contains("w25mr sht p="))
            .unwrap_or("");
        assert_eq!(sfield(sht, "p="), -14, "shrunk tail probe != -EFAULT");
        assert_eq!(field(sht, " ok="), 1, "sht stage verdict != 1");
        // dmm: the DONTUNMAP leg's own map + fill.
        let dmm = log
            .lines()
            .find(|l| l.contains("w25mr dmm ptr="))
            .unwrap_or("");
        assert!(dmm.contains("ck=a507f9ed4c78c383"), "dmm checksum drifted");
        assert_eq!(field(dmm, " ok="), 1, "dmm stage verdict != 1");
        // dtm: MAYMOVE|DONTUNMAP same-size move -- the pages
        // land at the new VA (pv=1) and the OLD VMA stays
        // mapped, re-faulting zero pages (zr=1): the
        // DONTUNMAP semantics verbatim.
        let dtm = log
            .lines()
            .find(|l| l.contains("w25mr dtm ptr="))
            .unwrap_or("");
        assert_eq!(field(dtm, "moved="), 1, "dtm not relocated");
        assert_eq!(field(dtm, "pv="), 1, "dtm contents not byte-exact");
        assert_eq!(field(dtm, "zr="), 1, "old VMA not zero-refaulted");
        assert_eq!(field(dtm, " ok="), 1, "dtm stage verdict != 1");
        // eif/eib/eiu/eid: the four -EINVAL refusal doors
        // verbatim -- FIXED without MAYMOVE, unknown flag bit
        // 0x8, unaligned old_address, DONTUNMAP on a grow.
        for (mk, st) in [
            ("w25mr eif rc=", "eif"),
            ("w25mr eib rc=", "eib"),
            ("w25mr eiu rc=", "eiu"),
            ("w25mr eid rc=", "eid"),
        ] {
            let l = log.lines().find(|l| l.contains(mk)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), -22, "{st} door != -EINVAL");
            assert_eq!(field(l, " ok="), 1, "{st} stage verdict != 1");
        }
        // eum: a never-mapped old_address earns -EFAULT.
        let eum = log
            .lines()
            .find(|l| l.contains("w25mr eum rc="))
            .unwrap_or("");
        assert_eq!(sfield(eum, "rc="), -14, "eum door != -EFAULT");
        assert_eq!(field(eum, " ok="), 1, "eum stage verdict != 1");
        // unm: all five teardown munmaps returned rc 0.
        let unm = log
            .lines()
            .find(|l| l.contains("w25mr unm u="))
            .unwrap_or("");
        assert_eq!(field(unm, "u="), 5, "teardown count != 5");
        assert_eq!(field(unm, " ok="), 1, "unm stage verdict != 1");
        // cnt: the leg ledger -- 10 mremap doors, 4 mmaps, 6
        // munmaps, 3 EFAULT read-probes.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25mr cnt mr="))
            .unwrap_or("");
        assert_eq!(field(cnt, "mr="), 10, "cnt mr ledger != 10");
        assert_eq!(field(cnt, "mm="), 4, "cnt mm ledger != 4");
        assert_eq!(field(cnt, "um="), 6, "cnt um ledger != 6");
        assert_eq!(field(cnt, "ef="), 3, "cnt ef ledger != 3");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25mr all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "rsv=", "map=", "fil=", "gip=", "zfi=", "blk=", "enm=", "mov=", "old=", "shr=",
            "sht=", "dmm=", "dtm=", "eif=", "eib=", "eiu=", "eid=", "eum=", "unm=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < rsv < map < fil < gip < zfi < blk < enm < mov
        // < old < shr < sht < dmm < dtm < eif < eib < eiu
        // < eid < eum < unm < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25mr ini pid=",
            "w25mr rsv ptr=",
            "w25mr map ptr=",
            "w25mr fil ck=",
            "w25mr gip ptr=",
            "w25mr zfi z=",
            "w25mr blk ptr=",
            "w25mr enm rc=",
            "w25mr mov ptr=",
            "w25mr old p0=",
            "w25mr shr ptr=",
            "w25mr sht p=",
            "w25mr dmm ptr=",
            "w25mr dtm ptr=",
            "w25mr eif rc=",
            "w25mr eib rc=",
            "w25mr eiu rc=",
            "w25mr eid rc=",
            "w25mr eum rc=",
            "w25mr unm u=",
            "w25mr cnt mr=",
            "w25mr all ini=",
            "w25mr done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25mr done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25mr done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "rsv=", "map=", "fil=", "gip=", "zfi=", "blk=", "enm=", "mov=", "old=", "shr=",
            "sht=", "dmm=", "dtm=", "eif=", "eib=", "eiu=", "eid=", "eum=", "unm=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The mr/mm/um/ef ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: 10 mremap doors,
        // 4 mmaps, 6 munmaps, 3 EFAULT probes. The mm=/um=
        // needles ride a leading space -- `dmm=` and `eum=`
        // would otherwise collide as suffixes on this line.
        assert_eq!(field(line, " mr="), 10, "census mr != 10");
        assert_eq!(field(line, " mm="), 4, "census mm != 4");
        assert_eq!(field(line, " um="), 6, "census um != 6");
        assert_eq!(field(line, " ef="), 3, "census ef != 3");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25mr ini ",
            "w25mr rsv ",
            "w25mr map ",
            "w25mr fil ",
            "w25mr gip ",
            "w25mr zfi ",
            "w25mr blk ",
            "w25mr enm ",
            "w25mr mov ",
            "w25mr old ",
            "w25mr shr ",
            "w25mr sht ",
            "w25mr dmm ",
            "w25mr dtm ",
            "w25mr eif ",
            "w25mr eib ",
            "w25mr eiu ",
            "w25mr eid ",
            "w25mr eum ",
            "w25mr unm ",
            "w25mr cnt ",
            "w25mr all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the twenty-two w25mr arms + the mr/mm/um/ef ledger
    /// parses + `w25mr done` print unioned on top of the
    /// w25-itimer tip grew the union ELF one page (first LOAD
    /// 134 -> 135); the lane's provenance entry records the
    /// measure verbatim in the loader's own chain. The armed
    /// literal binds the union re-measure: 162 PT_LOAD pages
    /// (135+16+11) = demand 179, band 3888..4067, ELF sha256
    /// f80e69ac...ba9e.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): armed literal superseded by the
        // merged-tree union re-measure (4067 -> 4068 -> 4069
        // after the w25-madvise union); the lane's
        // 162/179 clause + sha are preserved verbatim upstream.
        // Lane-era armed literal "limit: 4069" recorded
        // verbatim (the live needle tracks supersessions).
        for needle in [
            "limit: 4096", /* heal (integrator, w25-sendfile union tip): armed literal superseded 4069 -> 4080 through the madvise..sendfile re-measure chain (merged-tip FEATURED 175 PT_LOAD = demand 192, sha 94bfbd8f) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-mremap",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1684): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("162 PT_LOAD pages (135+16+11) = demand 179"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("f80e69acee18360f96858878579874885c55fb6c4c1e66f8bafba7e2c45eba9e"),
            "union ELF sha missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-mremap",
            "mremap",
            "MREMAP_MAYMOVE",
            "MREMAP_DONTUNMAP",
            "ENOMEM",
            "EINVAL",
            "EFAULT",
            "munmap",
            "w25mr all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-mremap",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mremap |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_mremap\"",
            "\"| w25-mremap |\"",
            "pub mod r_w25_mremap;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-mremap/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_mremap.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_mremap;"));
        assert!(successor_admits("| w25-mremap |"));
    }
}
