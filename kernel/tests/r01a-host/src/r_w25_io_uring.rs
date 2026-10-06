//! Lane `w25-io-uring`: host pins for the guest's io_uring(7)
//! ring-pair ABI proven end to end for the first time as a
//! dedicated persona leg. Evidence carried verbatim in
//! `kernel/logs/w25-io-uring/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved ordinary read/write, mmap'd files
//! (w25-file-mmap), pipes (w25-fifo-pipe) and event polling
//! (w25-epoll), but the async submission/completion ring pair
//! itself never ran: `io_uring_setup` (x86_64 nr 425), the three
//! magic mmaps at the kernel-reported sq_off/cq_off offsets, SQ
//! submit + `io_uring_enter` GETEVENTS (nr 426) + CQE reap, and
//! `io_uring_register` (nr 427).
//!
//! One static -nostdlib /init persona (no busybox, no disk.img)
//! drives it: io_uring_setup(entries=8) mints a ring fd and the
//! kernel-written params read back verbatim (sq_entries,
//! cq_entries, features, the SINGLE_MMAP bit); the two
//! setup-door -EINVAL bounds (entries=0, an unassigned flags
//! bit) print verbatim; the SQ/CQ/SQE mmaps land at the
//! kernel's own offsets MAP_SHARED|MAP_POPULATE; a NOP submits
//! past a full barrier and reaps a byte-exact user_data res 0;
//! IORING_OP_READ on /iuprobe/data.txt reaps res == bytes read
//! byte-identical to an independent pread(); the failure doors
//! answer -EBADF (bogus fd) and -EINVAL (opcode 0xff) verbatim
//! with `dr` naming which door the kernel used; the SQ fills to
//! the kernel's space check and drains; the empty-CQ enter
//! contract is probed verbatim (enter(0,0) returns, a forked
//! child's enter(0,1,GETEVENTS) stays blocked and is SIGKILLed);
//! the wrapped submit lands at tail & mask; register buffers
//! answers rc 0 / honest door and opcode 0x7777 -EINVAL;
//! munmap + close tear down clean. `all` aggregate; park. If
//! the kernel build refuses the io_uring door (-ENOSYS /
//! -EOPNOTSUPP / -EINVAL at the mint), the persona prints
//! `w25iu bnd rc=<neg>` and parks -- the honest bound, never a
//! fabricated pass.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim provenance.
//! ZERO kernel/src/shared/libveridian bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-io-uring-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-io-uring-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-io-uring-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_IO_URING.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-io-uring.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-io-uring/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// The carrier log lines are CRLF-terminated, so a value at
    /// end-of-line arrives with its `\r` -- whitespace splits,
    /// not just spaces, or EOL fields misread as 0.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c.is_whitespace())
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the errno read-outs are
    /// negative errno values like rc=-22 / res=-9). Same CRLF
    /// split rule as `field`.
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c.is_whitespace())
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The full line containing `needle`, or a hard failure.
    fn line_at<'a>(log: &'a str, needle: &str) -> &'a str {
        let off = log.find(needle).unwrap_or_else(|| panic!("no {needle}"));
        let start = log[..off].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let end = log[off..].find('\n').map(|i| off + i).unwrap_or(log.len());
        &log[start..end]
    }

    /// Byte-offset order of the counted stage marks on the wire:
    /// the persona is single-writer (the emp child never emits),
    /// so log order IS causal order.
    fn order(log: &str) -> Vec<usize> {
        [
            "w25iu ini ",
            "w25iu set ",
            "w25iu inv ",
            "w25iu map ",
            "w25iu nop ",
            "w25iu red ",
            "w25iu err ",
            "w25iu ful ",
            "w25iu emp ",
            "w25iu wrp ",
            "w25iu reg ",
            "w25iu end ",
            "w25iu all ",
        ]
        .iter()
        .map(|m| log.find(m).unwrap_or_else(|| panic!("no mark {m}")))
        .collect()
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the fourteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25iu done` census print naming every counter --
    /// printing strictly after w25-landlock's own `w25ll done:`
    /// census (source order). `bnd` is the refusal counter; it
    /// is a stage scan like the rest so a real refusal is
    /// countable, never an invisible abort.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25iu_ini",
            "let mut w25iu_set",
            "let mut w25iu_inv",
            "let mut w25iu_map",
            "let mut w25iu_nop",
            "let mut w25iu_red",
            "let mut w25iu_err",
            "let mut w25iu_ful",
            "let mut w25iu_emp",
            "let mut w25iu_wrp",
            "let mut w25iu_reg",
            "let mut w25iu_end",
            "let mut w25iu_bnd",
            "let mut w25iu_all",
            "contains(\"w25iu ini \")",
            "contains(\"w25iu set \")",
            "contains(\"w25iu inv \")",
            "contains(\"w25iu map \")",
            "contains(\"w25iu nop \")",
            "contains(\"w25iu red \")",
            "contains(\"w25iu err \")",
            "contains(\"w25iu ful \")",
            "contains(\"w25iu emp \")",
            "contains(\"w25iu wrp \")",
            "contains(\"w25iu reg \")",
            "contains(\"w25iu end \")",
            "contains(\"w25iu bnd \")",
            "contains(\"w25iu all \")",
            "w25iu done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same fourteen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25iu_ini += 1",
            "w25iu_set += 1",
            "w25iu_inv += 1",
            "w25iu_map += 1",
            "w25iu_nop += 1",
            "w25iu_red += 1",
            "w25iu_err += 1",
            "w25iu_ful += 1",
            "w25iu_emp += 1",
            "w25iu_wrp += 1",
            "w25iu_reg += 1",
            "w25iu_end += 1",
            "w25iu_bnd += 1",
            "w25iu_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The abort token precedes the stage tag, so
        // `w25iu fail <stage>` can never substring-match a
        // counted `w25iu <stage> ` needle -- the trailing-space
        // needles are the structural guarantee.
        assert!(
            leg.contains("w25iu fail"),
            "fail-token comment/scans expected"
        );
        for stage in [
            "ini ", "set ", "inv ", "map ", "nop ", "red ", "err ", "ful ", "emp ", "wrp ", "reg ",
            "end ", "bnd ", "all ",
        ] {
            assert!(
                !"w25iu fail".contains(&format!("w25iu {stage}")),
                "fail token aliases stage {stage}"
            );
        }
        // This lane's census prints strictly after
        // w25-landlock's `w25ll done: ini=` line.
        let ll = leg.find("w25ll done: ini=").unwrap();
        let mine = leg.find("w25iu done: ini=").unwrap();
        assert!(ll < mine, "io-uring census must print after landlock's");
    }

    /// The persona carries the io_uring chain the evidence flows
    /// through: setup(8) mint + params readback -> the two
    /// setup-door -EINVAL bounds -> kernel-offset mmaps
    /// (SINGLE_MMAP aware) -> NOP submit past a barrier + enter
    /// GETEVENTS + byte-exact CQE -> IORING_OP_READ
    /// cross-verified against pread() -> the -EBADF/-EINVAL
    /// doors -> SQ fill to the space check + drain -> the
    /// empty-CQ enter contract (0-min returns, forked child's
    /// min-1 blocks) -> wrapped submit -> register buffers +
    /// -EINVAL opcode -> munmap + close. The x86_64 nrs and the
    /// params/sqe/cqe layouts sit in the lane-local door header
    /// over the shared w25-proc-uart door.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_iu_setup(W25IU_ENTRIES, &p)",
            "w25_iu_setup(0, &p2)",
            "p2.flags = 1u << 28",
            "W25_IU_OFF_SQ_RING",
            "W25_IU_OFF_CQ_RING",
            "W25_IU_OFF_SQES",
            "W25_MAP_SHARED | W25_MAP_POPULATE",
            "W25_IU_OP_NOP",
            "W25_IU_OP_READ",
            "w25_iu_enter(r.fd, 1, 1, W25_IU_ENTER_GETEVENTS)",
            "w25_iu_enter(r.fd, 0, 0, W25_IU_ENTER_GETEVENTS)",
            "w25_iu_enter(r.fd, 0, 1, W25_IU_ENTER_GETEVENTS)",
            "w25_pread64((int)ffd, vbuf",
            "w25_open(\"/iuprobe/data.txt\", O_RDONLY, 0)",
            "sqe.fd = 0x7777",
            "sqe.opcode = 0xff",
            "w25_iu_register(r.fd, W25_IU_REG_BUFFERS, &iov, 1)",
            "w25_iu_register(r.fd, 0x7777",
            "w25_munmap(",
            "w25_close(r.fd)",
            "w25_kill((int)kid, 9)",
            "w25_barrier()",
            "w25iu ini pid=",
            "w25iu set fd=",
            "w25iu inv e0=",
            "w25iu map sq=",
            "w25iu nop idx=",
            "w25iu red fd=",
            "w25iu err bd=",
            "w25iu ful sbt=",
            "w25iu emp eq=",
            "w25iu wrp idx=",
            "w25iu reg r1=",
            "w25iu end um=",
            "w25iu bnd rc=",
            "w25iu all set=",
            "w25iu fail map",
            "w25iu fail nop",
            "w25iu fail red",
            "w25iu fail emp",
            "printk",
            "W25_ECHOMASK",
        ] {
            assert!(
                init.contains(needle),
                "w25-io-uring-init.c missing {needle}"
            );
        }
        // The emp child never emits on COM1: it is SIGKILLed
        // while blocked inside GETEVENTS; the parent reports.
        assert!(
            init.contains("never touches the wire") || init.contains("never emits"),
            "single-writer guarantee comment missing"
        );
        // Naked-asm _start carries the parity fix (the w25-fd
        // vec=0xd lesson).
        assert!(init.contains("__attribute__((naked)) void _start"));
        assert!(init.contains("andq $-16, %%rsp"));

        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_mmap              9",
            "W25_SYS_munmap           11",
            "W25_SYS_pread64          17",
            "W25_SYS_kill             62",
            "W25_SYS_io_uring_setup  425",
            "W25_SYS_io_uring_enter  426",
            "W25_SYS_io_uring_reg    427",
            "W25_IU_OFF_SQ_RING 0x000000000ULL",
            "W25_IU_OFF_CQ_RING 0x008000000ULL",
            "W25_IU_OFF_SQES    0x100000000ULL",
            "W25_IU_ENTER_GETEVENTS 0x1",
            "W25_IU_FEAT_SINGLE_MMAP 0x1",
            "W25_IU_OP_NOP  0",
            "W25_IU_OP_READ 22",
            "W25_IU_REG_BUFFERS 0",
            "W25_EBADF       9",
            "W25_EINVAL     22",
            "W25_ENOSYS     38",
            "struct w25_iu_params",
            "struct w25_iu_sqe",
            "struct w25_iu_cqe",
            "struct w25_iovec",
            "sq_entries",
            "cq_entries",
            "user_data",
            "w25_iu_setup(",
            "w25_iu_enter(",
            "w25_iu_register(",
            "w25_mmap(",
            "w25_munmap(",
            "#include \"w25-proc-uart.h\"",
        ] {
            assert!(
                uart.contains(needle),
                "w25-io-uring-uart.h missing {needle}"
            );
        }
        // The shared door is byte-frozen by sibling rev pins --
        // this lane only includes it.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "w25_mark(",
            "w25_ln_flush(",
            "w25_fork(",
            "w25_wait4(",
            "w25_pause(",
            "w25_nanosleep(",
        ] {
            assert!(shared.contains(needle), "shared door missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "-nostdlib",
            "-static",
            "w25-io-uring-init.c",
            "070701",
            "dev/console",
            "dev/null",
            "dev/ttyS0",
            "iuprobe/data.txt",
            "TRAILER!!!",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        // The pack script ships executable (mode 100755 -- the
        // w25-timerfd mode-644 defect class is a sibling-caught
        // lesson; assert the bit on the committed file).
        let md = std::fs::metadata(anchor_path(PACK_SH)).expect("pack script missing");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                md.permissions().mode() & 0o777,
                0o755,
                "pack script must be 100755"
            );
        }
    }

    /// The committed carrier log carries every counted stage
    /// mark verbatim, in causal wire order, with the verdict
    /// fields field-exact: setup minted fd>=0 with sq=8 and the
    /// params read back (cq>=8, features recorded, sm
    /// consistent), both setup-door -EINVALs verbatim, the three
    /// kernel-offset mmaps, the NOP CQE res 0 with user_data
    /// byte-exact, the READ res == pread bytes byte-identical,
    /// -EBADF/-EINVAL on the failure doors, SQ filled to space
    /// 0 and drained, the empty-CQ enter contract (e0 returned,
    /// child blocked, SIGKILLed), the wrapped submit, register
    /// rc + -EINVAL opcode, munmap + close clean. Zero `w25iu
    /// fail` marks; `bnd` absent (the guest kernel did not
    /// refuse the door -- CONFIG_IO_URING=y).
    #[test]
    fn carrier_log_io_uring_proof() {
        let log = read_anchor(CARRIER_LOG);
        for mark in [
            "w25iu ini ",
            "w25iu set ",
            "w25iu inv ",
            "w25iu map ",
            "w25iu nop ",
            "w25iu red ",
            "w25iu err ",
            "w25iu ful ",
            "w25iu emp ",
            "w25iu wrp ",
            "w25iu reg ",
            "w25iu end ",
            "w25iu all ",
        ] {
            assert_eq!(find(&log, mark), 1, "mark {mark} not singleton");
        }
        // Causal wire order.
        let offs = order(&log);
        for w in offs.windows(2) {
            assert!(w[0] < w[1], "wire order broken near offset {}", w[0]);
        }
        // ini: /init is pid 1 with ppid 0.
        let ini = line_at(&log, "w25iu ini ");
        assert_eq!(field(ini, "pid="), 1, "ini pid != 1: {ini}");
        assert_eq!(field(ini, "ppid="), 0, "ini ppid != 0: {ini}");
        // set: the ring minted a descriptor and the kernel wrote
        // the params back (sq=8, cq>=8, features recorded; the
        // sm field is the recorded SINGLE_MMAP bit).
        let set = line_at(&log, "w25iu set ");
        assert!(sfield(set, "fd=") >= 0, "set fd negative: {set}");
        assert_eq!(field(set, "sq="), 8, "set sq_entries != 8: {set}");
        assert!(field(set, "cq=") >= 8, "set cq_entries < 8: {set}");
        let sm = field(set, "sm=");
        assert!(sm <= 1, "set sm malformed: {set}");
        assert_eq!(field(set, "ok="), 1, "set ok != 1: {set}");
        // inv: both -EINVAL refusal bounds verbatim.
        let inv = line_at(&log, "w25iu inv ");
        assert_eq!(sfield(inv, "e0="), -22, "inv e0 != -EINVAL: {inv}");
        assert_eq!(sfield(inv, "bf="), -22, "inv bf != -EINVAL: {inv}");
        assert_eq!(field(inv, "ok="), 1, "inv ok != 1: {inv}");
        // map: every mapped size nonzero, sm consistent with set.
        let map = line_at(&log, "w25iu map ");
        assert!(field(map, "sq=") > 0, "map sq size 0: {map}");
        assert!(field(map, "cq=") > 0, "map cq size 0: {map}");
        assert_eq!(field(map, "es="), 512, "map es != 512: {map}");
        assert_eq!(field(map, "sm="), sm, "map sm != set sm: {map}");
        assert_eq!(field(map, "ok="), 1, "map ok != 1: {map}");
        // nop: the first submit (idx 0, mask 7), barrier taken,
        // enter submitted 1, CQE res 0, user_data byte-exact.
        let nop = line_at(&log, "w25iu nop ");
        assert_eq!(field(nop, "msk="), 7, "nop mask != 7: {nop}");
        assert_eq!(field(nop, "bar="), 1, "nop barrier untaken: {nop}");
        assert_eq!(sfield(nop, "en="), 1, "nop enter rc != 1: {nop}");
        assert_eq!(sfield(nop, "res="), 0, "nop cqe res != 0: {nop}");
        assert_eq!(field(nop, "ud="), 1, "nop user_data mismatch: {nop}");
        assert_eq!(field(nop, "ok="), 1, "nop ok != 1: {nop}");
        // red: IORING_OP_READ res == the pread byte count, bytes
        // byte-identical (ver=1).
        let red = line_at(&log, "w25iu red ");
        assert!(sfield(red, "fd=") >= 0, "red fd negative: {red}");
        let res = sfield(red, "res=");
        assert!(res > 0, "red res <= 0: {red}");
        assert_eq!(sfield(red, "pr="), res, "pread != cqe res: {red}");
        assert_eq!(field(red, "ver="), 1, "red bytes differ: {red}");
        assert_eq!(field(red, "ok="), 1, "red ok != 1: {red}");
        // err: -EBADF on the bogus fd, -EINVAL on the invalid
        // opcode -- through whichever door the kernel used
        // (dr=1 the CQE res, dr=2 the enter rc).
        let err = line_at(&log, "w25iu err ");
        assert_eq!(sfield(err, "bd="), -9, "err bd != -EBADF: {err}");
        assert_eq!(sfield(err, "iv="), -22, "err iv != -EINVAL: {err}");
        assert!(field(err, "dr=") >= 1, "err dr < 1: {err}");
        assert_eq!(field(err, "ok="), 1, "err ok != 1: {err}");
        // ful: the SQ filled to the kernel's space check
        // (space 0), and every submitted NOP drained res 0.
        let ful = line_at(&log, "w25iu ful ");
        let sbt = field(ful, "sbt=");
        assert!(sbt >= 1, "ful sbt == 0: {ful}");
        assert_eq!(field(ful, "ful="), 1, "ful ring never full: {ful}");
        assert_eq!(field(ful, "spc="), 0, "ful spc != 0: {ful}");
        assert_eq!(sfield(ful, "en="), sbt as i64, "ful en != sbt: {ful}");
        assert_eq!(field(ful, "drn="), sbt, "ful drn != sbt: {ful}");
        assert_eq!(field(ful, "ok="), 1, "ful ok != 1: {ful}");
        // emp: the empty-CQ contract -- enter(0,0) returned
        // (e0 0), the forked child's enter(0,1,GETEVENTS) was
        // still blocked after 80ms (blk 1), SIGKILL reaped it
        // (xst 9).
        let emp = line_at(&log, "w25iu emp ");
        assert_eq!(field(emp, "eq="), 1, "emp CQ not empty: {emp}");
        assert_eq!(sfield(emp, "e0="), 0, "emp e0 != 0: {emp}");
        assert_eq!(field(emp, "blk="), 1, "emp child not blocked: {emp}");
        assert_eq!(field(emp, "xst="), 9, "emp xst != SIGKILL: {emp}");
        assert_eq!(field(emp, "ok="), 1, "emp ok != 1: {emp}");
        // wrp: the wrapped submit -- raw tail past entries lands
        // at tail & mask, enter 1, res 0, user_data exact.
        let wrp = line_at(&log, "w25iu wrp ");
        assert_eq!(field(wrp, "wrp="), 1, "wrp path untaken: {wrp}");
        assert_eq!(sfield(wrp, "en="), 1, "wrp enter rc != 1: {wrp}");
        assert_eq!(sfield(wrp, "res="), 0, "wrp res != 0: {wrp}");
        assert_eq!(field(wrp, "ud="), 1, "wrp user_data mismatch: {wrp}");
        assert_eq!(field(wrp, "ok="), 1, "wrp ok != 1: {wrp}");
        // reg: register buffers rc 0 (the honest door) and the
        // 0x7777 opcode -EINVAL verbatim.
        let reg = line_at(&log, "w25iu reg ");
        assert_eq!(sfield(reg, "r1="), 0, "reg r1 != 0: {reg}");
        assert_eq!(sfield(reg, "r2="), -22, "reg r2 != -EINVAL: {reg}");
        assert_eq!(field(reg, "ok="), 1, "reg ok != 1: {reg}");
        // end: every mapping munmapped (one shared ring + SQEs
        // when sm, SQ+CQ+SQEs when not) and close rc 0.
        let end = line_at(&log, "w25iu end ");
        let want_um: u64 = if sm == 1 { 2 } else { 3 };
        assert_eq!(field(end, "um="), want_um, "end um wrong: {end}");
        assert_eq!(sfield(end, "cl="), 0, "end cl != 0: {end}");
        assert_eq!(field(end, "ok="), 1, "end ok != 1: {end}");
        // all: every stage field is a recorded event, aggregate 1.
        let all = line_at(&log, "w25iu all ");
        for f in [
            "set=", "inv=", "map=", "nop=", "red=", "err=", "ful=", "emp=", "wrp=", "reg=", "end=",
            "ok=",
        ] {
            assert_eq!(field(all, f), 1, "all field {f} != 1: {all}");
        }
        // Zero abort marks; the kernel did not refuse the door.
        assert_eq!(find(&log, "w25iu fail"), 0, "fail mark present");
        assert_eq!(find(&log, "w25iu bnd "), 0, "bound mark present");
    }

    /// The teardown census is honest: every counted stage field
    /// is exactly 1 (each mark landed once), `bnd` is 0 (the
    /// refusal leg never fired), and `all` is 1.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let census = line_at(&log, "w25iu done:");
        assert!(
            census.contains("w25iu done: ini="),
            "census line malformed: {census}"
        );
        for f in [
            "ini=", "set=", "inv=", "map=", "nop=", "red=", "err=", "ful=", "emp=", "wrp=", "reg=",
            "end=", "all=",
        ] {
            assert_eq!(field(census, f), 1, "census {f} != 1: {census}");
        }
        assert_eq!(field(census, "bnd="), 0, "census bnd != 0: {census}");
        // And the raw wire has no duplicated marks behind the
        // counts.
        for mark in [
            "w25iu ini ",
            "w25iu set ",
            "w25iu inv ",
            "w25iu map ",
            "w25iu nop ",
            "w25iu red ",
            "w25iu err ",
            "w25iu ful ",
            "w25iu emp ",
            "w25iu wrp ",
            "w25iu reg ",
            "w25iu end ",
            "w25iu all ",
        ] {
            assert_eq!(find(&log, mark), 1, "raw dup {mark}");
        }
    }

    /// The loader stage_span band is re-aimed or held with this
    /// lane's census-arm growth recorded verbatim in the limit
    /// comment chain -- the w25iu prov clause rides the same
    /// mega-line provenance convention as every sibling union
    /// re-aim (agent.ld-linked FEATURED union ELF, readelf
    /// per-segment ceil(filesz/4096) page-span + 16 stack +
    /// DDENV).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("Re-aim (w25-io-uring, FEATURED re-measure)"),
            "loader prov chain missing the w25-io-uring clause"
        );
    }

    /// The lane doc names the mechanism end to end: the setup
    /// mint + params readback, the kernel-offset mmaps, the
    /// NOP/READ CQEs, the -EBADF/-EINVAL verbatim doors, the
    /// ring-full + empty-CQ enter contracts, the wrapped submit,
    /// register, the honest -ENOSYS/-EOPNOTSUPP bound, the
    /// lane-local door header, and the census print.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-io-uring",
            "io_uring_setup",
            "io_uring_enter",
            "io_uring_register",
            "IORING_OP_NOP",
            "IORING_OP_READ",
            "IORING_ENTER_GETEVENTS",
            "IORING_REGISTER_BUFFERS",
            "IORING_OFF_SQ_RING",
            "SINGLE_MMAP",
            "MAP_POPULATE",
            "EBADF",
            "EINVAL",
            "ENOSYS",
            "w25-io-uring-init.c",
            "w25-io-uring-uart.h",
            "pack-w25-io-uring-initramfs.sh",
            "w25iu done",
            "carrier-release.host-smp1-m768.log",
        ] {
            assert!(doc.contains(needle), "W25_IO_URING.md missing {needle}");
        }
        let trk = read_anchor(TRACKER);
        assert!(
            trk.contains("| w25-io-uring |"),
            "TRACK-U missing the w25-io-uring row"
        );
    }

    /// The solo-integration sidecar pins the recorded carrier
    /// invocation: release-mode run, host cpu, smp 1, 768 MiB,
    /// the featured w22-virtio-console leg, the committed log
    /// name, and the iter1 sha256 + marker verdicts.
    #[test]
    fn sidecar_holds_invocation() {
        let side = read_anchor(SIDECAR);
        for needle in [
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
            "--cpu host",
            "--smp 1",
            "--memory 768",
            "--release",
            "w22-virtio-console",
            "w25-io-uring/carrier-release.host-smp1-m768.log",
            "iter1_log_sha256=",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Bookkeeping: TRACK-U row, the lib.rs successor_admits x3
    /// (sorted MODS insert, sorted ROWS insert after the
    /// w25-inotify family block, END decl), .gitignore
    /// negations, and US-ASCII authored surfaces.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_w25_io_uring\""),
            "MODS missing r_w25_io_uring"
        );
        assert!(
            lib.contains("\"| w25-io-uring |\""),
            "ROWS missing | w25-io-uring |"
        );
        assert!(
            lib.contains("pub mod r_w25_io_uring;"),
            "END decl missing r_w25_io_uring"
        );
        // Sorted admits: MODS seats r_w25_io_uring after
        // r_w25_inotify and before r_w25_ipv6; ROWS seats
        // | w25-io-uring | after the w25-inotify family block
        // (impl + rev) and before | w25-ipv6 |.
        let mods_after = lib.find("\"r_w25_inotify\"").unwrap();
        let mods_mine = lib.find("\"r_w25_io_uring\"").unwrap();
        let mods_next = lib.find("\"r_w25_ipv6\"").unwrap();
        assert!(
            mods_after < mods_mine && mods_mine < mods_next,
            "MODS seat for r_w25_io_uring is not sorted"
        );
        let rows_after = lib.find("\"| w25-inotify-rev |\"").unwrap();
        let rows_mine = lib.find("\"| w25-io-uring |\"").unwrap();
        let rows_next = lib.find("\"| w25-ipv6 |\"").unwrap();
        assert!(
            rows_after < rows_mine && rows_mine < rows_next,
            "ROWS seat for | w25-io-uring | is not sorted"
        );
        // successor_admits carries both new ends.
        assert!(successor_admits("pub mod r_w25_io_uring;"));
        assert!(successor_admits("| w25-io-uring |"));

        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-io-uring/**/*.log",
            "!kernel/logs/w25-io-uring/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Authored surfaces are US-ASCII.
        for p in [INIT_C, UART_H, PACK_SH, LANE_DOC, SIDECAR] {
            let bytes = std::fs::read(anchor_path(p)).expect("read authored file");
            assert!(bytes.is_ascii(), "{p} has non-ASCII bytes");
        }
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest + evidence + pins + docs +
    /// bookkeeping -- merge-base..HEAD touches zero bytes under
    /// kernel/src, shared, and libveridian, and init/ beyond the
    /// loader.rs stage_span provenance append.
    #[test]
    fn scope_zero_frozen_bytes() {
        use std::process::Command;
        let root = repo_root();
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(&root)
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        let base = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let range = format!("{base}..HEAD");
        let diff = Command::new("git")
            .args([
                "diff",
                "--name-only",
                range.as_str(),
                "--",
                "kernel/src",
                "shared",
                "libveridian",
            ])
            .current_dir(&root)
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "git diff failed");
        let touched = String::from_utf8_lossy(&diff.stdout);
        assert!(
            touched.trim().is_empty(),
            "production bytes changed under the frozen surface: {touched}"
        );
        let diff_init = Command::new("git")
            .args(["diff", "--name-only", range.as_str(), "--", "init"])
            .current_dir(&root)
            .output()
            .expect("git diff init runs");
        assert!(diff_init.status.success(), "git diff init failed");
        for p in String::from_utf8_lossy(&diff_init.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
        {
            assert_eq!(
                p.trim(),
                "init/src/loader.rs",
                "init/ byte outside the stage_span re-aim: {p}"
            );
        }
    }
}
