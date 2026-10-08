//! Lane `w25-madvise`: host pins for the guest's madvise(2)
//! surface proven end to end as the measured object for the
//! first time -- MADV_DONTNEED's private-anon zero-fill (the
//! pages drop and re-fault zeroed on the next touch), a
//! repeated DONTNEED on the same map, the
//! WILLNEED/RANDOM/SEQUENTIAL/NORMAL advisory doors
//! (acceptance + byte-exact preservation -- hints carry no
//! observable contents change), MADV_FREE acceptance with its
//! unspecified post-state recorded honestly, the shared-vs-
//! private DONTNEED distinction on a MAP_SHARED file map
//! (rc 0, but the page cache keeps the dirty map-writes --
//! NOT zero-fill), the -EINVAL doors (unknown advice,
//! unaligned addr) and the -ENOMEM unmapped-range door -- all
//! verified inside the guest's own Linux kernel under the
//! carrier. Evidence carried verbatim in
//! `kernel/logs/w25-madvise/carrier-release.host-smp1-m768.log`.
//!
//! The guest's Linux carrier had never seen a madvise mark
//! anywhere in the tree -- the whole advisory surface was
//! unexercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically: an
//! 8 KiB private-anon RW map the legs loop over, an FNV-1a
//! checksum for byte-exact preservation claims, an
//! all-bytes-zero scan for the zero-fill proofs, and a
//! scratch file on the writable rootfs for the shared leg.
//! Every mark emits AFTER its own rc check carrying the rc
//! verbatim. The leg's new `w25mad done` census counts the
//! nineteen stage markers plus the cnt mark's mv/mm/um
//! per-syscall ledger fields.
//!
//! Prefix divergence disclosed: the dispatch's `w25ma` prefix
//! is owned by w25-mount-api's census arms on this wire, so
//! the lane rides `w25mad` -- neither census can alias the
//! other (the w25efd eventfd precedent).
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
    const INIT_C: &str = "tools/linux-guest/src/w25-madvise-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-madvise-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-madvise-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MADVISE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-madvise.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-madvise/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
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
    /// present at tip: the nineteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25mad done` census print naming every counter --
    /// printing strictly after w25-mremap's own `w25mr done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25mad_ini",
            "let mut w25mad_map",
            "let mut w25mad_fil",
            "let mut w25mad_dnt",
            "let mut w25mad_rfi",
            "let mut w25mad_dn2",
            "let mut w25mad_wil",
            "let mut w25mad_rnd",
            "let mut w25mad_seq",
            "let mut w25mad_nrm",
            "let mut w25mad_fre",
            "let mut w25mad_shm",
            "let mut w25mad_sdn",
            "let mut w25mad_eib",
            "let mut w25mad_eiu",
            "let mut w25mad_enm",
            "let mut w25mad_unm",
            "let mut w25mad_cnt",
            "let mut w25mad_all",
            "let mut w25mad_mv",
            "let mut w25mad_mm",
            "let mut w25mad_um",
            "contains(\"w25mad ini \")",
            "contains(\"w25mad map \")",
            "contains(\"w25mad fil \")",
            "contains(\"w25mad dnt \")",
            "contains(\"w25mad rfi \")",
            "contains(\"w25mad dn2 \")",
            "contains(\"w25mad wil \")",
            "contains(\"w25mad rnd \")",
            "contains(\"w25mad seq \")",
            "contains(\"w25mad nrm \")",
            "contains(\"w25mad fre \")",
            "contains(\"w25mad shm \")",
            "contains(\"w25mad sdn \")",
            "contains(\"w25mad eib \")",
            "contains(\"w25mad eiu \")",
            "contains(\"w25mad enm \")",
            "contains(\"w25mad unm \")",
            "contains(\"w25mad cnt \")",
            "contains(\"w25mad all \")",
            "w25mad done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same nineteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25mad_ini += 1",
            "w25mad_map += 1",
            "w25mad_fil += 1",
            "w25mad_dnt += 1",
            "w25mad_rfi += 1",
            "w25mad_dn2 += 1",
            "w25mad_wil += 1",
            "w25mad_rnd += 1",
            "w25mad_seq += 1",
            "w25mad_nrm += 1",
            "w25mad_fre += 1",
            "w25mad_shm += 1",
            "w25mad_sdn += 1",
            "w25mad_eib += 1",
            "w25mad_eiu += 1",
            "w25mad_enm += 1",
            "w25mad_unm += 1",
            "w25mad_cnt += 1",
            "w25mad_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "map", "fil", "dnt", "rfi", "dn2", "wil", "rnd", "seq", "nrm", "fre", "shm",
            "sdn", "eib", "eiu", "enm", "unm", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25mad {stage} \") {{"))
                    .count(),
                2,
                "w25mad {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-mremap's `w25mr done: ini=` line.
        let mr = leg.find("w25mr done: ini=").unwrap();
        let mine = leg.find("w25mad done: ini=").unwrap();
        assert!(mr < mine, "madvise census must print after mremap's");
        // The dispatch's per-syscall call ledger: a decimal
        // field parser fed from the `w25mad cnt ` mark at BOTH
        // arm sites, printed on the done line.
        for needle in [
            "fn w25mad_dec_field",
            "w25mad_dec_field(uart.line(n), \"mv=\")",
            "w25mad_dec_field(uart.line(uart.pending()), \"mv=\")",
            "print(\" mv=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25mad_mv +=", "w25mad_mm +=", "w25mad_um +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the madvise chain the evidence flows
    /// through: the 8 KiB private-anon map + fill -> DONTNEED
    /// zero-fill -> refill -> repeated DONTNEED -> the four
    /// advisory doors -> MADV_FREE -> the shared file leg's
    /// setup + its own DONTNEED -> the -EINVAL/-ENOMEM doors
    /// -> teardown -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25mad_madvise(map, 8192, W25MAD_MADV_DONTNEED)",
            "w25mad_madvise(map, 8192, W25MAD_MADV_WILLNEED)",
            "w25mad_madvise(map, 8192, W25MAD_MADV_RANDOM)",
            "w25mad_madvise(map, 8192, W25MAD_MADV_SEQUENTIAL)",
            "w25mad_madvise(map, 8192, W25MAD_MADV_NORMAL)",
            "w25mad_madvise(map, 8192, W25MAD_MADV_FREE)",
            "w25mad_madvise(shm, 8192, W25MAD_MADV_DONTNEED)",
            "w25mad_madvise(map, 8192, 99)",
            "w25mad_madvise(map + 1, 8192, W25MAD_MADV_DONTNEED)",
            "w25mad_madvise(W25MAD_UNMAPPED_VA, 8192,",
            "W25MAD_MAP_SHARED",
            "w25mad_fsync",
            "w25mad_fnv",
            "w25mad_fill",
            "w25mad_all_zero",
            "w25mad ini pid=",
            "w25mad map ptr=",
            "w25mad fil ck=",
            "w25mad dnt rc=",
            "w25mad rfi ck=",
            "w25mad dn2 rc=",
            "w25mad wil rc=",
            "w25mad rnd rc=",
            "w25mad seq rc=",
            "w25mad nrm rc=",
            "w25mad fre rc=",
            "w25mad shm fd=",
            "w25mad sdn rc=",
            "w25mad eib rc=",
            "w25mad eiu rc=",
            "w25mad enm rc=",
            "w25mad unm u=",
            "w25mad cnt mv=",
            "w25mad all ini=",
            "w25mad fail ",
        ] {
            assert!(init.contains(needle), "w25-madvise-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: eleven madvise legs (dnt, dn2, wil,
        // rnd, seq, nrm, fre, sdn, eib, eiu, enm), two mmaps
        // (the private map + the shared file map), two munmaps
        // (the teardown pair) -- the persona's own ledger
        // counts them.
        assert_eq!(
            init.matches("w25mad_madvise(").count(),
            11,
            "expected 11 madvise legs"
        );
        assert_eq!(
            init.matches("w25mad_mmap(").count(),
            2,
            "expected 2 mmap legs"
        );
        assert_eq!(
            init.matches("w25mad_munmap(").count(),
            2,
            "expected 2 munmap legs"
        );
        // The literals the wire records byte-exact.
        for needle in ["8192", "-W25MAD_ENOMEM", "-W25MAD_EINVAL"] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the madvise syscall number,
        // the MADV_ advice words, the shared/errnos the doors
        // ride, and the never-mapped probe VA.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25MAD_SYS_madvise 28",
            "W25MAD_SYS_fsync   74",
            "W25MAD_MADV_NORMAL     0",
            "W25MAD_MADV_RANDOM     1",
            "W25MAD_MADV_SEQUENTIAL 2",
            "W25MAD_MADV_WILLNEED   3",
            "W25MAD_MADV_DONTNEED   4",
            "W25MAD_MADV_FREE       8",
            "W25MAD_MAP_SHARED",
            "W25MAD_MAP_PRIVATE",
            "W25MAD_MAP_ANONYMOUS",
            "W25MAD_ENOMEM 12",
            "W25MAD_EINVAL 22",
            "0x700000000000UL",
            "w25mad_sc6",
            "w25mad_mmap",
            "w25mad_madvise",
            "w25mad_munmap",
            "w25-proc-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-madvise-uart.h missing {needle}");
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
            "w25-madvise-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/zero",
            "w25-madvise-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated madvise surface -- DONTNEED's
    /// private-anon zero-fill, the refill + repeated DONTNEED,
    /// the four advisory doors' acceptance + preservation,
    /// MADV_FREE, the shared-vs-private DONTNEED distinction,
    /// the -EINVAL/-ENOMEM refusal doors -- with the
    /// aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_madvise_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25mad ini pid=",
            "w25mad map ptr=",
            "w25mad fil ck=",
            "w25mad dnt rc=",
            "w25mad rfi ck=",
            "w25mad dn2 rc=",
            "w25mad wil rc=",
            "w25mad rnd rc=",
            "w25mad seq rc=",
            "w25mad nrm rc=",
            "w25mad fre rc=",
            "w25mad shm fd=",
            "w25mad sdn rc=",
            "w25mad eib rc=",
            "w25mad eiu rc=",
            "w25mad enm rc=",
            "w25mad unm u=",
            "w25mad cnt mv=",
            "w25mad all ini=",
            "w25mad done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25mad ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // map + fil: the 8 KiB private-anon map landed; the
        // fill read back a nonzero checksum.
        let map = log
            .lines()
            .find(|l| l.contains("w25mad map ptr="))
            .unwrap_or("");
        assert!(!map.contains("ptr=0000000000000000"), "map refused");
        assert_eq!(field(map, " ok="), 1, "map stage verdict != 1");
        let fil = log
            .lines()
            .find(|l| l.contains("w25mad fil ck="))
            .unwrap_or("");
        assert!(!fil.contains("ck=0000000000000000"), "fill checksum zero");
        assert_eq!(field(fil, " ok="), 1, "fil stage verdict != 1");
        // dnt: MADV_DONTNEED rc 0 and the range re-reads
        // zero-fill (z=1) -- the private-anon discard verbatim.
        let dnt = log
            .lines()
            .find(|l| l.contains("w25mad dnt rc="))
            .unwrap_or("");
        assert_eq!(sfield(dnt, "rc="), 0, "dnt rc != 0");
        assert_eq!(field(dnt, "z="), 1, "dnt range not zero-fill");
        assert_eq!(field(dnt, " ok="), 1, "dnt stage verdict != 1");
        // rfi: the discarded range re-faulted writable -- a
        // second pattern landed with a different checksum.
        let rfi = log
            .lines()
            .find(|l| l.contains("w25mad rfi ck="))
            .unwrap_or("");
        assert!(!rfi.contains("ck=0000000000000000"), "rfi checksum zero");
        assert_eq!(field(rfi, " ok="), 1, "rfi stage verdict != 1");
        // dn2: the repeated DONTNEED -- rc 0, zero-fill again.
        let dn2 = log
            .lines()
            .find(|l| l.contains("w25mad dn2 rc="))
            .unwrap_or("");
        assert_eq!(sfield(dn2, "rc="), 0, "dn2 rc != 0");
        assert_eq!(field(dn2, "z="), 1, "dn2 range not zero-fill");
        assert_eq!(field(dn2, " ok="), 1, "dn2 stage verdict != 1");
        // wil/rnd/seq/nrm: the advisory doors -- rc 0 and the
        // 0x11-salt contents preserved (pv=1). Hint-only doors
        // carry no observable semantic change; the wire records
        // acceptance + preservation, nothing more.
        for (mk, st) in [
            ("w25mad wil rc=", "wil"),
            ("w25mad rnd rc=", "rnd"),
            ("w25mad seq rc=", "seq"),
            ("w25mad nrm rc=", "nrm"),
        ] {
            let l = log.lines().find(|l| l.contains(mk)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), 0, "{st} rc != 0");
            assert_eq!(field(l, "pv="), 1, "{st} contents not preserved");
            assert_eq!(field(l, " ok="), 1, "{st} stage verdict != 1");
        }
        // fre: MADV_FREE accepted (rc 0); zp= records the
        // observed post-state verbatim and is NOT asserted --
        // FREE's post-state is unspecified.
        let fre = log
            .lines()
            .find(|l| l.contains("w25mad fre rc="))
            .unwrap_or("");
        assert_eq!(sfield(fre, "rc="), 0, "fre rc != 0");
        assert_eq!(field(fre, " ok="), 1, "fre stage verdict != 1");
        // shm: the shared leg's own mapping -- scratch file
        // wrote 8192, fsync rc 0, MAP_SHARED map live, the
        // map-written pattern reads back (b=1).
        let shm = log
            .lines()
            .find(|l| l.contains("w25mad shm fd="))
            .unwrap_or("");
        assert_eq!(sfield(shm, "w="), 8192, "shm write != 8192");
        assert_eq!(sfield(shm, "fs="), 0, "shm fsync rc != 0");
        assert_eq!(field(shm, "b="), 1, "shm map-write not read back");
        assert_eq!(field(shm, " ok="), 1, "shm stage verdict != 1");
        // sdn: THE shared-vs-private distinction -- DONTNEED on
        // the shared file map rc 0, but the range does NOT
        // re-fault zeros (z=0): the page cache kept the dirty
        // map-writes (mb=1, fb=0).
        let sdn = log
            .lines()
            .find(|l| l.contains("w25mad sdn rc="))
            .unwrap_or("");
        assert_eq!(sfield(sdn, "rc="), 0, "sdn rc != 0");
        assert_eq!(field(sdn, "z="), 0, "shared DONTNEED zeroed the range");
        assert_eq!(field(sdn, "mb="), 1, "shared map-writes not retained");
        assert_eq!(
            field(sdn, "fb="),
            0,
            "shared DONTNEED reverted to file bytes"
        );
        assert_eq!(field(sdn, " ok="), 1, "sdn stage verdict != 1");
        // eib/eiu: the -EINVAL refusal doors verbatim --
        // unknown advice 99, unaligned addr.
        for (mk, st) in [("w25mad eib rc=", "eib"), ("w25mad eiu rc=", "eiu")] {
            let l = log.lines().find(|l| l.contains(mk)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), -22, "{st} door != -EINVAL");
            assert_eq!(field(l, " ok="), 1, "{st} stage verdict != 1");
        }
        // enm: DONTNEED on the never-mapped VA earns -ENOMEM.
        let enm = log
            .lines()
            .find(|l| l.contains("w25mad enm rc="))
            .unwrap_or("");
        assert_eq!(sfield(enm, "rc="), -12, "enm door != -ENOMEM");
        assert_eq!(field(enm, " ok="), 1, "enm stage verdict != 1");
        // unm: both teardown munmaps returned rc 0.
        let unm = log
            .lines()
            .find(|l| l.contains("w25mad unm u="))
            .unwrap_or("");
        assert_eq!(field(unm, "u="), 2, "teardown count != 2");
        assert_eq!(field(unm, " ok="), 1, "unm stage verdict != 1");
        // cnt: the leg ledger -- 11 madvise doors, 2 mmaps, 2
        // munmaps.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25mad cnt mv="))
            .unwrap_or("");
        assert_eq!(field(cnt, "mv="), 11, "cnt mv ledger != 11");
        assert_eq!(field(cnt, "mm="), 2, "cnt mm ledger != 2");
        assert_eq!(field(cnt, "um="), 2, "cnt um ledger != 2");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25mad all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "map=", "fil=", "dnt=", "rfi=", "dn2=", "wil=", "rnd=", "seq=", "nrm=", "fre=",
            "shm=", "sdn=", "eib=", "eiu=", "enm=", "unm=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < map < fil < dnt < rfi < dn2 < wil < rnd < seq
        // < nrm < fre < shm < sdn < eib < eiu < enm < unm < cnt
        // < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25mad ini pid=",
            "w25mad map ptr=",
            "w25mad fil ck=",
            "w25mad dnt rc=",
            "w25mad rfi ck=",
            "w25mad dn2 rc=",
            "w25mad wil rc=",
            "w25mad rnd rc=",
            "w25mad seq rc=",
            "w25mad nrm rc=",
            "w25mad fre rc=",
            "w25mad shm fd=",
            "w25mad sdn rc=",
            "w25mad eib rc=",
            "w25mad eiu rc=",
            "w25mad enm rc=",
            "w25mad unm u=",
            "w25mad cnt mv=",
            "w25mad all ini=",
            "w25mad done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25mad done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25mad done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "map=", "fil=", "dnt=", "rfi=", "dn2=", "wil=", "rnd=", "seq=", "nrm=", "fre=",
            "shm=", "sdn=", "eib=", "eiu=", "enm=", "unm=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The mv/mm/um ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: 11 madvise doors,
        // 2 mmaps, 2 munmaps. The mm=/um= needles ride a
        // leading space against the shm=/unm= suffix shapes.
        assert_eq!(field(line, " mv="), 11, "census mv != 11");
        assert_eq!(field(line, " mm="), 2, "census mm != 2");
        assert_eq!(field(line, " um="), 2, "census um != 2");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25mad ini ",
            "w25mad map ",
            "w25mad fil ",
            "w25mad dnt ",
            "w25mad rfi ",
            "w25mad dn2 ",
            "w25mad wil ",
            "w25mad rnd ",
            "w25mad seq ",
            "w25mad nrm ",
            "w25mad fre ",
            "w25mad shm ",
            "w25mad sdn ",
            "w25mad eib ",
            "w25mad eiu ",
            "w25mad enm ",
            "w25mad unm ",
            "w25mad cnt ",
            "w25mad all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the nineteen w25mad arms + the mv/mm/um ledger parses +
    /// `w25mad done` print unioned on top of the w25-mremap
    /// union tip grew the union ELF one page (first LOAD
    /// 136 -> 137). The armed literal binds the union
    /// re-measure: 164 PT_LOAD pages (137+16+11) = demand 181,
    /// band 3888..4069, ELF sha256 86cafc0b...26ec.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): armed literal 4069 -> 4071 -> 4073
        // superseded by the w25-fadvise then w25-fsync-dir union
        // re-aims; the madvise clause (sha 86cafc0b, demand 181)
        // stays verbatim in the chain.
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, radix-12 repartition @b1b2f4102): armed literal superseded 4088 -> 4096 -- band repartitioned 3888..4096 -> 3840..4096 (256 slots); later unions keep limit 4096 and grow only demand/headroom */
            "base: 3840",
            "Re-aim (w25-madvise",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        assert!(
            loader.contains("164 PT_LOAD pages (137+16+11) = demand 181"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("86cafc0bb167b0c53e96ebc4beaece1aef02047fb90167535b91bcc79b1426ec"),
            "union ELF sha missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-madvise",
            "madvise",
            "MADV_DONTNEED",
            "MADV_WILLNEED",
            "MADV_FREE",
            "ENOMEM",
            "EINVAL",
            "munmap",
            "w25mad all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-madvise",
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
        assert!(tracker.contains("| w25-madvise |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_madvise\"",
            "\"| w25-madvise |\"",
            "pub mod r_w25_madvise;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-madvise/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_madvise.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_madvise;"));
        assert!(successor_admits("| w25-madvise |"));
    }
}
