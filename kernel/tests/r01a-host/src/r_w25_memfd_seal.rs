//! Lane `w25-memfd-seal`: host pins for the guest's first
//! memfd_create + file-sealing surface proven end to end as
//! a dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the real filesystem paths this lane
//! stands beside but does not need: ext2 mount + fileio
//! persist + mmap faults. The anonymous-file door was never
//! exercised: `memfd_create` (x86_64 nr 319) returns a real
//! shmem inode, and fcntl's `F_ADD_SEALS`/`F_GET_SEALS` give
//! it a sealing contract the guest kernel itself enforces in
//! mm/shmem.c -- not a model fabrication. This lane's persona
//! (one static -nostdlib binary packed as a standalone
//! initramfs, all in pid 1 -- no fork) runs:
//! memfd_create("w25mf", MFD_CLOEXEC|MFD_ALLOW_SEALING) ->
//! write the lane payload -> lseek/read byte-exact -> the
//! pre-seal truncate bound (ftruncate grow to 8192 AND
//! shrink back, both rc=0, bytes intact) -> F_GET_SEALS==0
//! (born seal-free -- ALLOW_SEALING is required: a
//! non-ALLOW_SEALING memfd is born F_SEAL_SEAL'd and the
//! add-seal lifecycle cannot exist) -> F_ADD_SEALS
//! WRITE|SHRINK|GROW|SEAL (0x0f) in one call -> write() now
//! -EPERM, ftruncate grow -EPERM, ftruncate shrink -EPERM,
//! a second F_ADD_SEALS -EPERM (F_SEAL_SEAL closed the door
//! on itself) -> F_GET_SEALS returns 15 -> mmap(PROT_READ,
//! MAP_PRIVATE) still succeeds and the mapped bytes compare
//! byte-exact (seals block writes, not reads) ->
//! F_ADD_SEALS on a regular file -EINVAL (seals are
//! shmem/hugetlbfs-scoped) -> memfd_create unknown flag bit
//! -EINVAL ->
//! close -> a second memfd "w25mx" proving a fresh inode:
//! distinct payload byte-exact, st_ino differs, and
//! F_GET_SEALS==0 -- the first fd's seal mask does not leak.
//!
//! Wire-prefix + flags deviations (disclosed, mechanical):
//! the dispatch text's `w25mf`/`w25mx` wire pair is
//! w25-mount-fs's counted marks + hush prefix, so this lane
//! rides the fresh `w25md`/`w25me` pair (the memfd NAME
//! strings stay brief-verbatim `w25mf`/`w25mx`); and the
//! create flags are 0x3 not the literal-0x1 read of
//! "MFD_CLOEXEC default flags" -- the kernel truth (a
//! CLOEXEC-only memfd is born F_SEAL_SEAL'd) makes the
//! mandated lifecycle impossible otherwise.
//!
//! Census discipline (dispatch contract): every counted
//! `w25md <stage>`/`w25me <stage>` mark emits ONLY after its
//! stage's rc check passes -- an aborting stage emits
//! `w25md fail <stage>`/`w25me fail <stage>` instead, a line
//! the stage needles structurally cannot alias (the `fail`
//! token sits between the prefix and the stage name), so
//! the census needs zero fail-exclusion guards (the
//! F-W25EFD-REV-1 emit-before-check defect class cannot
//! exist here). Honest bound: a -ENOSYS answer on
//! memfd_create marks `fail cre` and parks -- the census
//! then records zero subsequent stages. The leg's
//! `w25md done`/`w25me done` census counts the 17+6 stage
//! markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins
//! + docs + bookkeeping + the loader band re-aim this lane's
//! census pages demanded. ZERO kernel/src bytes; vmm_smoke
//! is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-memfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-memfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-memfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MEMFD_SEAL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-memfd-seal.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.log";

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

    /// The leg-side census machinery this lane added is all
    /// present at tip: the 17 `w25md` + 6 `w25me` per-stage
    /// marker scans in the THR-line arm AND the tail-flush
    /// mirror, and the `w25md done`/`w25me done` census lines
    /// naming every counter. No fail-mark exclusions
    /// anywhere: the persona's abort lines carry `fail`
    /// between the prefix and the stage name (`w25md fail
    /// cre`), which no `w25md cre ` needle can match --
    /// guards would be dead code by construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25md_ini",
            "let mut w25md_cre",
            "let mut w25md_wrt",
            "let mut w25md_lrd",
            "let mut w25md_tr0",
            "let mut w25md_gs0",
            "let mut w25md_sl1",
            "let mut w25md_wep",
            "let mut w25md_trg",
            "let mut w25md_trs",
            "let mut w25md_sl2",
            "let mut w25md_gs1",
            "let mut w25md_map",
            "let mut w25md_reg",
            "let mut w25md_efl",
            "let mut w25md_cl",
            "let mut w25md_all",
            "let mut w25me_cre",
            "let mut w25me_wrt",
            "let mut w25me_lrd",
            "let mut w25me_gs0",
            "let mut w25me_cl",
            "let mut w25me_all",
            "contains(\"w25md ini \")",
            "contains(\"w25md cre \")",
            "contains(\"w25md wrt \")",
            "contains(\"w25md lrd \")",
            "contains(\"w25md tr0 \")",
            "contains(\"w25md gs0 \")",
            "contains(\"w25md sl1 \")",
            "contains(\"w25md wep \")",
            "contains(\"w25md trg \")",
            "contains(\"w25md trs \")",
            "contains(\"w25md sl2 \")",
            "contains(\"w25md gs1 \")",
            "contains(\"w25md map \")",
            "contains(\"w25md reg \")",
            "contains(\"w25md efl \")",
            "contains(\"w25md cl \")",
            "contains(\"w25md all \")",
            "contains(\"w25me cre \")",
            "contains(\"w25me wrt \")",
            "contains(\"w25me lrd \")",
            "contains(\"w25me gs0 \")",
            "contains(\"w25me cl \")",
            "contains(\"w25me all \")",
            "w25md done: ini=",
            "w25me done: cre=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same 23 scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25md_ini += 1",
            "w25md_cre += 1",
            "w25md_wrt += 1",
            "w25md_lrd += 1",
            "w25md_tr0 += 1",
            "w25md_gs0 += 1",
            "w25md_sl1 += 1",
            "w25md_wep += 1",
            "w25md_trg += 1",
            "w25md_trs += 1",
            "w25md_sl2 += 1",
            "w25md_gs1 += 1",
            "w25md_map += 1",
            "w25md_reg += 1",
            "w25md_efl += 1",
            "w25md_cl += 1",
            "w25md_all += 1",
            "w25me_cre += 1",
            "w25me_wrt += 1",
            "w25me_lrd += 1",
            "w25me_gs0 += 1",
            "w25me_cl += 1",
            "w25me_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        for fail in ["contains(\"w25md fail", "contains(\"w25me fail"] {
            assert_eq!(
                leg.matches(fail).count(),
                0,
                "a {fail} guard would be dead code"
            );
        }
    }

    /// The persona carries the memfd seal lifecycle the
    /// evidence flows through: memfd_create(MFD_CLOEXEC|
    /// MFD_ALLOW_SEALING) + write + lseek/read byte-exact +
    /// the pre-seal grow/shrink truncate bound +
    /// F_GET_SEALS==0 + F_ADD_SEALS the 0x0f mask + the
    /// post-seal -EPERM triplet (write/grow/shrink) +
    /// re-seal -EPERM + F_GET_SEALS==15 + the PROT_READ mmap
    /// byte-exact + the regular-file -EINVAL + the
    /// unknown-flag -EINVAL + close + the second memfd's
    /// fresh-inode proof (distinct payload, st_ino differs,
    /// seals read 0).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-memfd-uart.h",
            "w25_memfd_create(\"w25mf\", W25_MFD_FLAGS)",
            "w25_memfd_create(\"w25mx\", W25_MFD_FLAGS)",
            "w25_memfd_create(\"w25mf\", 0x80000000ul)",
            "w25_fstat((int)fd, st_buf)",
            "w25_fstat((int)fd2, st_buf)",
            "w25_stat_ino(st_buf)",
            "w25_write((int)fd, W25MD_TAG, n1)",
            "w25_write((int)fd2, W25ME_TAG, n2)",
            "w25_lseek((int)fd, 0, W25_SEEK_SET)",
            "w25_lseek((int)fd2, 0, W25_SEEK_SET)",
            "w25_read((int)fd, rd_buf, n1)",
            "w25_read((int)fd2, rd_buf, n2)",
            "w25_ftruncate((int)fd, 8192)",
            "w25_ftruncate((int)fd, (long)n1)",
            "w25_ftruncate((int)fd, 8)",
            "w25_fcntl((int)fd, W25_F_GET_SEALS, 0)",
            "w25_fcntl((int)fd2, W25_F_GET_SEALS, 0)",
            "w25_fcntl((int)fd, W25_F_ADD_SEALS, W25_F_SEAL_ALL)",
            "w25_fcntl((int)fd, W25_F_ADD_SEALS, W25_F_SEAL_WRITE)",
            "w25_fcntl((int)rfd, W25_F_ADD_SEALS, W25_F_SEAL_WRITE)",
            "w25_mmap(0, n1, W25_PROT_READ, W25_MAP_PRIVATE,",
            "w25_munmap((unsigned long)va, n1)",
            "w25_open(\"/proc/sys/kernel/printk\", O_WRONLY, 0)",
            "rc == -W25_EPERM",
            "rc == -W25_EINVAL",
            "ino2 != ino1",
            "md_tag_eq(rd_buf, W25MD_TAG, n1)",
            "md_tag_eq(rd_buf, W25ME_TAG, n2)",
            "md_tag_eq(mp, W25MD_TAG, n1)",
            "veridian-ldd guest: w25md ini pid=",
            "veridian-ldd guest: w25md cre fd=",
            "veridian-ldd guest: w25md wrt rc=",
            "veridian-ldd guest: w25md lrd rc=",
            "veridian-ldd guest: w25md tr0",
            "veridian-ldd guest: w25md gs0",
            "veridian-ldd guest: w25md sl1",
            "veridian-ldd guest: w25md wep",
            "veridian-ldd guest: w25md trg",
            "veridian-ldd guest: w25md trs",
            "veridian-ldd guest: w25md sl2",
            "veridian-ldd guest: w25md gs1",
            "veridian-ldd guest: w25md map",
            "veridian-ldd guest: w25md reg",
            "veridian-ldd guest: w25md efl",
            "veridian-ldd guest: w25md cl",
            "veridian-ldd guest: w25md all cre=",
            "veridian-ldd guest: w25me cre fd=",
            "veridian-ldd guest: w25me wrt rc=",
            "veridian-ldd guest: w25me lrd rc=",
            "veridian-ldd guest: w25me gs0",
            "veridian-ldd guest: w25me cl",
            "veridian-ldd guest: w25me all cre=",
            "veridian-ldd guest: w25md fail ",
            "veridian-ldd guest: w25me fail ",
            "void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // Every stage has its abort path: the `md_fail`/
        // `me_fail` printers are invoked per stage, each call
        // carrying the stage name that lands between the
        // prefix and the stage on the wire -- the census
        // needles can structurally never match those lines.
        for stage in [
            "md_fail(&ln, \"cre\", fd)",
            "md_fail(&ln, \"wrt\", rc)",
            "md_fail(&ln, \"lrd\", rc)",
            "md_fail(&ln, \"gs0\", seals)",
            "md_fail(&ln, \"sl1\", rc)",
            "md_fail(&ln, \"wep\", rc)",
            "md_fail(&ln, \"trg\", rc)",
            "md_fail(&ln, \"trs\", rc)",
            "md_fail(&ln, \"sl2\", rc)",
            "md_fail(&ln, \"gs1\", seals)",
            "md_fail(&ln, \"efl\", rc)",
            "md_fail(&ln, \"cl\", rc)",
            "me_fail(&ln, \"cre\", fd2)",
            "me_fail(&ln, \"wrt\", rc)",
            "me_fail(&ln, \"lrd\", rc)",
            "me_fail(&ln, \"gs0\", seals)",
            "me_fail(&ln, \"cl\", rc2)",
        ] {
            assert!(init.contains(stage), "persona missing abort site {stage}");
        }
        // tr0/map/reg carry extra fields on their abort lines
        // (grc/src/cmp, va/um, fd) -- the fail marks are
        // inline literals, not md_fail calls.
        for inline in [
            "veridian-ldd guest: w25md fail tr0",
            "veridian-ldd guest: w25md fail map",
            "veridian-ldd guest: w25md fail reg",
        ] {
            assert!(init.contains(inline), "persona missing {inline}");
        }
        let fail_marks = init.matches("w25md fail ").count()
            + init.matches("w25me fail ").count()
            + init.matches("md_fail(&ln,").count()
            + init.matches("me_fail(&ln,").count();
        assert!(fail_marks >= 15, "fail-mark set thinned: {fail_marks}");
        // The wire-order contract inside w25_main: create <
        // write < read-back < pre-seal truncate < get-seals-0
        // < add-seals < write-EPERM < grow-EPERM <
        // shrink-EPERM < re-seal-EPERM < get-seals-15 < mmap
        // < regular-file < unknown-flag < close < aggregate
        // < the second memfd's whole proof < its aggregate.
        let cre = init.find("/* --- cre leg").unwrap();
        let wrt = init.find("/* --- wrt leg").unwrap();
        let lrd = init.find("/* --- lrd leg").unwrap();
        let tr0 = init.find("/* --- tr0 leg").unwrap();
        let gs0 = init.find("/* --- gs0 leg").unwrap();
        let sl1 = init.find("/* --- sl1 leg").unwrap();
        let wep = init.find("/* --- wep leg").unwrap();
        let trg = init.find("/* --- trg leg").unwrap();
        let trs = init.find("/* --- trs leg").unwrap();
        let sl2 = init.find("/* --- sl2 leg").unwrap();
        let gs1 = init.find("/* --- gs1 leg").unwrap();
        let map = init.find("/* --- map leg").unwrap();
        let reg = init.find("/* --- reg leg").unwrap();
        let efl = init.find("/* --- efl leg").unwrap();
        let cl = init.find("/* --- cl leg").unwrap();
        let all = init.find("w25md all cre=").unwrap();
        let me = init.find("=== w25me: the second memfd").unwrap();
        let eall = init.find("w25me all cre=").unwrap();
        assert!(
            cre < wrt
                && wrt < lrd
                && lrd < tr0
                && tr0 < gs0
                && gs0 < sl1
                && sl1 < wep
                && wep < trg
                && trg < trs
                && trs < sl2
                && sl2 < gs1
                && gs1 < map
                && map < reg
                && reg < efl
                && efl < cl
                && cl < all
                && all < me
                && me < eall,
            "persona stage order wrong"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_fstat        5",
            "W25_SYS_lseek        8",
            "W25_SYS_mmap         9",
            "W25_SYS_munmap      11",
            "W25_SYS_ftruncate   77",
            "W25_SYS_fcntl       72",
            "W25_SYS_memfd_create 319",
            "W25_SEEK_SET 0",
            "W25_PROT_READ   0x1",
            "W25_MAP_PRIVATE 0x02",
            "W25_F_ADD_SEALS 1033",
            "W25_F_GET_SEALS 1034",
            "W25_F_SEAL_SEAL   0x01",
            "W25_F_SEAL_SHRINK 0x02",
            "W25_F_SEAL_GROW   0x04",
            "W25_F_SEAL_WRITE  0x08",
            "W25_F_SEAL_ALL    0x0f",
            "W25_MFD_CLOEXEC       0x01",
            "W25_MFD_ALLOW_SEALING 0x02",
            "W25_MFD_CLOEXEC | W25_MFD_ALLOW_SEALING",
            "W25_O_CREAT 00000100",
            "W25_EPERM   1",
            "W25_EINVAL 22",
            "W25_ENOSYS 38",
            "w25_sc6(W25_SYS_mmap",
            "w25_sc2(W25_SYS_memfd_create",
            "w25_sc3(W25_SYS_fcntl",
            "w25_sc2(W25_SYS_ftruncate",
            "w25_sc2(W25_SYS_fstat",
            "w25_sc3(W25_SYS_lseek",
            "w25_sc2(W25_SYS_munmap",
            "w25_stat_ino",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // it keeps carrying the raw-syscall layer this lane
        // rides (open/read/write/close/ioctl/mount/nanosleep/
        // pause/getpid) unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_ln_flush",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-memfd-initramfs",
            "w25-memfd-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
            "[w25md-memfd] packed /init",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole seal
    /// lifecycle verbatim and in causal order -- the wire
    /// order IS the proof: ini < cre < wrt < lrd < tr0 < gs0
    /// < sl1 < wep < trg < trs < sl2 < gs1 < map < reg < efl
    /// < cl < all < the w25me chain < its aggregate <
    /// census.
    #[test]
    fn carrier_log_seal_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25md ini pid=1 ppid=0",
            "w25md cre fd=3 fl=3 ino=",
            "w25md wrt rc=28 n=28",
            "w25md lrd rc=28 cmp=1 ok=1",
            "w25md tr0 grc=0 src=0 cmp=1 ok=1",
            "w25md gs0 rc=0 ok=1",
            "w25md sl1 rc=0 mask=15 ok=1",
            "w25md wep rc=-1 ok=1",
            "w25md trg rc=-1 ok=1",
            "w25md trs rc=-1 ok=1",
            "w25md sl2 rc=-1 ok=1",
            "w25md gs1 rc=15 ok=1",
            "w25md map va=",
            "cmp=1 um=0 ok=1",
            "w25md reg rc=-22 ok=1",
            "w25md efl rc=-22 ok=1",
            "w25md cl rc=0 ok=1",
            "w25md all cre=1 wrt=1 lrd=1 tr0=1 gs0=1 sl1=1 wep=1 trg=1 trs=1 sl2=1 gs1=1 map=1 reg=1 efl=1 cl=1 ok=1",
            "w25me cre fd=3 ino=",
            "dif=1 ok=1",
            "w25me wrt rc=26 n=26",
            "w25me lrd rc=26 cmp=1 ok=1",
            "w25me gs0 rc=0 ok=1",
            "w25me cl rc=0 ok=1",
            "w25me all cre=1 wrt=1 lrd=1 gs0=1 cl=1 ok=1",
            "w25md done: ini=",
            "w25me done: cre=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The create leg decoded real: fd 3 (the first free
        // descriptor after the hush's opens closed -- and the
        // second memfd also lands fd=3, the first free slot
        // after the first fd's close), flags 0x3 =
        // MFD_CLOEXEC|MFD_ALLOW_SEALING, and a nonzero
        // kernel-issued st_ino.
        let cre = log
            .lines()
            .find(|l| l.contains("w25md cre fd="))
            .unwrap_or("");
        assert_eq!(field(cre, "fd="), 3, "memfd fd != 3");
        assert_eq!(field(cre, "fl="), 3, "create flags != 3");
        assert!(field(cre, "ino=") > 0, "st_ino zero");
        assert_eq!(field(cre, "ok="), 1, "cre verdict not ok");
        // The seal contract landed verbatim: F_GET_SEALS read
        // 0 at birth and 15 after F_ADD_SEALS of the full
        // mask; write, grow, shrink, and re-seal each answer
        // -EPERM.
        let gs1 = log
            .lines()
            .find(|l| l.contains("w25md gs1 rc="))
            .unwrap_or("");
        assert_eq!(field(gs1, "rc="), 15, "post-seal mask != 0x0f");
        // The mmap read on the sealed-write file stayed
        // byte-exact -- seals block writes, not reads.
        let map = log
            .lines()
            .find(|l| l.contains("w25md map va="))
            .unwrap_or("");
        assert_eq!(field(map, "cmp="), 1, "mmap bytes differ");
        assert_eq!(field(map, "um="), 0, "munmap rc != 0");
        // The second memfd is a fresh inode: a different
        // st_ino and a seal state independent of the first
        // fd's 0x0f mask.
        let cre1 = log
            .lines()
            .find(|l| l.contains("w25md cre fd="))
            .unwrap_or("");
        let cre2 = log
            .lines()
            .find(|l| l.contains("w25me cre fd="))
            .unwrap_or("");
        assert_eq!(field(cre2, "dif="), 1, "second memfd shares the inode");
        assert_ne!(
            field(cre1, "ino="),
            field(cre2, "ino="),
            "ino values identical"
        );
        // The aggregate: every stage verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25md all cre="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        let eall = log
            .lines()
            .find(|l| l.contains("w25me all cre="))
            .unwrap_or("");
        assert_eq!(field(eall, "ok="), 1, "w25me all verdict not ok");
        // No abort mark ever printed.
        for abort in [
            "w25md fail cre",
            "w25md fail wrt",
            "w25md fail lrd",
            "w25md fail tr0",
            "w25md fail gs0",
            "w25md fail sl1",
            "w25md fail wep",
            "w25md fail trg",
            "w25md fail trs",
            "w25md fail sl2",
            "w25md fail gs1",
            "w25md fail map",
            "w25md fail reg",
            "w25md fail efl",
            "w25md fail cl",
            "w25me fail cre",
            "w25me fail wrt",
            "w25me fail lrd",
            "w25me fail gs0",
            "w25me fail cl",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof: the seal lifecycle
        // then the fresh-inode chain, then the census.
        let ini = log.find("w25md ini pid=").unwrap();
        let cre_p = log.find("w25md cre fd=").unwrap();
        let wrt = log.find("w25md wrt rc=").unwrap();
        let lrd = log.find("w25md lrd rc=").unwrap();
        let tr0 = log.find("w25md tr0 grc=").unwrap();
        let gs0 = log.find("w25md gs0 rc=").unwrap();
        let sl1 = log.find("w25md sl1 rc=").unwrap();
        let wep = log.find("w25md wep rc=").unwrap();
        let trg = log.find("w25md trg rc=").unwrap();
        let trs = log.find("w25md trs rc=").unwrap();
        let sl2 = log.find("w25md sl2 rc=").unwrap();
        let gs1_p = log.find("w25md gs1 rc=").unwrap();
        let map_p = log.find("w25md map va=").unwrap();
        let reg = log.find("w25md reg rc=").unwrap();
        let efl = log.find("w25md efl rc=").unwrap();
        let cl = log.find("w25md cl rc=").unwrap();
        let allp = log.find("w25md all cre=").unwrap();
        let ecre = log.find("w25me cre fd=").unwrap();
        let ewrt = log.find("w25me wrt rc=").unwrap();
        let elrd = log.find("w25me lrd rc=").unwrap();
        let egs0 = log.find("w25me gs0 rc=").unwrap();
        let ecl = log.find("w25me cl rc=").unwrap();
        let eallp = log.find("w25me all cre=").unwrap();
        let cen = log.find("w25md done: ini=").unwrap();
        assert!(
            ini < cre_p
                && cre_p < wrt
                && wrt < lrd
                && lrd < tr0
                && tr0 < gs0
                && gs0 < sl1
                && sl1 < wep
                && wep < trg
                && trg < trs
                && trs < sl2
                && sl2 < gs1_p
                && gs1_p < map_p
                && map_p < reg
                && reg < efl
                && efl < cl
                && cl < allp
                && allp < ecre
                && ecre < ewrt
                && ewrt < elrd
                && elrd < egs0
                && egs0 < ecl
                && ecl < eallp
                && eallp < cen,
            "seal chain wire order wrong"
        );
    }

    /// The `w25md done`/`w25me done` census fields parse to
    /// the measured values -- the honest per-stage tally: one
    /// of each stage mark -- with the raw log's own marker
    /// counts agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25md done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("cre=", 1),
            ("wrt=", 1),
            ("lrd=", 1),
            ("tr0=", 1),
            ("gs0=", 1),
            ("sl1=", 1),
            ("wep=", 1),
            ("trg=", 1),
            ("trs=", 1),
            ("sl2=", 1),
            ("gs1=", 1),
            ("map=", 1),
            ("reg=", 1),
            ("efl=", 1),
            ("cl=", 1),
            ("all=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        let eline = log
            .lines()
            .find(|l| l.contains("w25me done: cre="))
            .unwrap_or("");
        for (name, want) in [
            ("cre=", 1u64),
            ("wrt=", 1),
            ("lrd=", 1),
            ("gs0=", 1),
            ("cl=", 1),
            ("all=", 1),
        ] {
            assert_eq!(field(eline, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25md ini ",
            "w25md cre ",
            "w25md wrt ",
            "w25md lrd ",
            "w25md tr0 ",
            "w25md gs0 ",
            "w25md sl1 ",
            "w25md wep ",
            "w25md trg ",
            "w25md trs ",
            "w25md sl2 ",
            "w25md gs1 ",
            "w25md map ",
            "w25md reg ",
            "w25md efl ",
            "w25md cl ",
            "w25md all ",
            "w25me cre ",
            "w25me wrt ",
            "w25me lrd ",
            "w25me gs0 ",
            "w25me cl ",
            "w25me all ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
    }

    /// The stage_span re-aim this lane's census pages
    /// demanded: the 23 w25md/w25me census arms x2 sites +
    /// the `w25md done`/`w25me done` prints grew the FEATURED
    /// union ELF's first PT_LOAD one page (115 -> 116) --
    /// re-measured on the built ELF (readelf per-segment
    /// page-span + 16 stack + DDENV, feature
    /// w22-virtio-console on): 141 PT_LOAD pages
    /// (116+14+11), demand 158, band re-aimed 3888..4046
    /// inside the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-memfd-seal",
            "141 PT_LOAD",
            "demand 158",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1680): limit: 4046->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim
    /// goal evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-memfd-seal",
            "memfd_create",
            "F_ADD_SEALS",
            "F_GET_SEALS",
            "F_SEAL_WRITE",
            "F_SEAL_SHRINK",
            "F_SEAL_GROW",
            "F_SEAL_SEAL",
            "MFD_CLOEXEC",
            "MFD_ALLOW_SEALING",
            "w25md",
            "w25me",
            "w25md all",
            "w25md done",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-memfd-seal",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negations, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-memfd-seal |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_memfd_seal\"",
            "\"| w25-memfd-seal |\"",
            "pub mod r_w25_memfd_seal;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-memfd-seal/**/*.log",
            "!kernel/logs/w25-memfd-seal/**/*.txt",
        ] {
            assert!(
                gitignore.contains(needle),
                "gitignore negation missing: {needle}"
            );
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_memfd_seal.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_memfd_seal;"));
        assert!(successor_admits("| w25-memfd-seal |"));
    }
}
