//! Lane `w25-copy-file-range`: host pins for the guest's
//! copy_file_range(2) kernel-side file-to-file copy path
//! proven end to end as the measured object for the first
//! time -- TRACK-U checked: copy_file_range appeared nowhere
//! in the guest corpus (the w25 family's file-content moves
//! all rode read(2)/write(2) pairs; nr 326 was never called
//! anywhere -- the first claim scopes to the syscall itself:
//! the r10/r8/r9 six-argument register shape already rode
//! thirteen committed `*_sc6` persona doors, `w25pv_sc6`
//! among them, which this lane's own uart.h credits) --
//! inside the guest's own Linux kernel under
//! the carrier. Evidence carried verbatim in
//! `kernel/logs/w25-copy-file-range/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity probe first (ini persona check), the fixture
//! (fix: work dir + mount target dir + 64-byte payload src +
//! empty dst), then the offset-contract doors (nul the
//! NULL-NULL door advancing BOTH f_pos to 64; ofx the
//! explicit-offset door freezing f_pos while the passed
//! pointers advance 8->24 / 4->20 with a pread readback;
//! par the len>remaining EOF clamp short-copy; eof the
//! off_in==size no-op; zln the len==0 no-op), then the
//! same-inode trio (sam the second-OFD non-overlapping copy
//! past EOF growing the file; ovl the overlapping -EINVAL;
//! snf the same-fd NULL-NULL shared-position -EINVAL), then
//! the refusal taxonomy verbatim (neg -EOVERFLOW the uint64
//! wrap before rw_verify_area; efl -EINVAL flags!=0; efa
//! -EFAULT unmapped off_in; app/rir/row/clo -EBADF the
//! O_APPEND / write-only-in / read-only-out / closed-fd
//! doors; pin/pou -EINVAL pipe ends; nre -EINVAL char dev;
//! dir/dro -EISDIR directories on either side), then xdv
//! the superblock bound (-EXDEV across a fresh tmpfs mount
//! while the same-sb copy inside it succeeds), then cls the
//! teardown (10 rc==0 ops), the cnt ledger (cf/io/mt call
//! counts), and the all aggregate. Every mark emits AFTER
//! its own rc check carrying the rc verbatim. The leg's new
//! `w25cf done` census counts the twenty-six stage markers
//! plus the cnt mark's per-call ledger fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-copy-file-range-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-copy-file-range-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-copy-file-range-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_COPY_FILE_RANGE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-copy-file-range.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-copy-file-range/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `cf=`/`io=`/`mt=` are prefix/suffix-collidable inside the
    /// stage names and other fields.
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
    /// signed values like rc=-9 / rc=-22).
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
    /// present at tip: the twenty-six per-stage marker scans
    /// in the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25cf done` census
    /// print naming every counter -- printing strictly after
    /// w25-statx's own `w25tx done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25cf_ini",
            "let mut w25cf_fix",
            "let mut w25cf_nul",
            "let mut w25cf_ofx",
            "let mut w25cf_par",
            "let mut w25cf_eof",
            "let mut w25cf_zln",
            "let mut w25cf_sam",
            "let mut w25cf_ovl",
            "let mut w25cf_snf",
            "let mut w25cf_neg",
            "let mut w25cf_efl",
            "let mut w25cf_efa",
            "let mut w25cf_app",
            "let mut w25cf_rir",
            "let mut w25cf_row",
            "let mut w25cf_clo",
            "let mut w25cf_pin",
            "let mut w25cf_pou",
            "let mut w25cf_nre",
            "let mut w25cf_dir",
            "let mut w25cf_dro",
            "let mut w25cf_xdv",
            "let mut w25cf_cls",
            "let mut w25cf_cnt",
            "let mut w25cf_all",
            "let mut w25cf_cf",
            "let mut w25cf_io",
            "let mut w25cf_mt",
            "contains(\"w25cf ini \")",
            "contains(\"w25cf fix \")",
            "contains(\"w25cf nul \")",
            "contains(\"w25cf ofx \")",
            "contains(\"w25cf par \")",
            "contains(\"w25cf eof \")",
            "contains(\"w25cf zln \")",
            "contains(\"w25cf sam \")",
            "contains(\"w25cf ovl \")",
            "contains(\"w25cf snf \")",
            "contains(\"w25cf neg \")",
            "contains(\"w25cf efl \")",
            "contains(\"w25cf efa \")",
            "contains(\"w25cf app \")",
            "contains(\"w25cf rir \")",
            "contains(\"w25cf row \")",
            "contains(\"w25cf clo \")",
            "contains(\"w25cf pin \")",
            "contains(\"w25cf pou \")",
            "contains(\"w25cf nre \")",
            "contains(\"w25cf dir \")",
            "contains(\"w25cf dro \")",
            "contains(\"w25cf xdv \")",
            "contains(\"w25cf cls \")",
            "contains(\"w25cf cnt \")",
            "contains(\"w25cf all \")",
            "w25cf done: ini=",
            "fn w25cf_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twenty-six scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25cf_ini += 1",
            "w25cf_fix += 1",
            "w25cf_nul += 1",
            "w25cf_ofx += 1",
            "w25cf_par += 1",
            "w25cf_eof += 1",
            "w25cf_zln += 1",
            "w25cf_sam += 1",
            "w25cf_ovl += 1",
            "w25cf_snf += 1",
            "w25cf_neg += 1",
            "w25cf_efl += 1",
            "w25cf_efa += 1",
            "w25cf_app += 1",
            "w25cf_rir += 1",
            "w25cf_row += 1",
            "w25cf_clo += 1",
            "w25cf_pin += 1",
            "w25cf_pou += 1",
            "w25cf_nre += 1",
            "w25cf_dir += 1",
            "w25cf_dro += 1",
            "w25cf_xdv += 1",
            "w25cf_cls += 1",
            "w25cf_cnt += 1",
            "w25cf_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "fix", "nul", "ofx", "par", "eof", "zln", "sam", "ovl", "snf", "neg", "efl",
            "efa", "app", "rir", "row", "clo", "pin", "pou", "nre", "dir", "dro", "xdv", "cls",
            "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25cf {stage} \") {{"))
                    .count(),
                2,
                "w25cf {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after w25-statx's
        // `w25tx done: ini=` line -- the prior sibling census.
        let prior = leg.find("w25tx done: ini=").unwrap();
        let mine = leg.find("w25cf done: ini=").unwrap();
        assert!(prior < mine, "cfr census must print after statx's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `cf=`/`io=`/
        // `mt=` would suffix-collide with stage fields on the
        // cnt line itself.
        for needle in [
            "w25cf_dec_field(uart.line(n), \" cf=\")",
            "w25cf_dec_field(uart.line(n), \" io=\")",
            "w25cf_dec_field(uart.line(n), \" mt=\")",
            "w25cf_dec_field(uart.line(uart.pending()), \" cf=\")",
            "w25cf_dec_field(uart.line(uart.pending()), \" io=\")",
            "w25cf_dec_field(uart.line(uart.pending()), \" mt=\")",
            "print(\" cf=\");",
            "print(\" io=\");",
            "print(\" mt=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25cf_cf +=", "w25cf_io +=", "w25cf_mt +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the copy_file_range(2) chain the
    /// evidence flows through: the identity probe, the
    /// fixture, the offset doors, the same-inode trio, the
    /// refusal taxonomy, the superblock bound, the teardown,
    /// the ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25cf ini pid=",
            "w25cf fix rc=",
            "w25cf nul rc=",
            "w25cf ofx rc=",
            "w25cf par rc=",
            "w25cf eof rc=",
            "w25cf zln rc=",
            "w25cf sam rc=",
            "w25cf ovl rc=",
            "w25cf snf rc=",
            "w25cf neg rc=",
            "w25cf efl rc=",
            "w25cf efa rc=",
            "w25cf app rc=",
            "w25cf rir rc=",
            "w25cf row rc=",
            "w25cf clo rc=",
            "w25cf pin rc=",
            "w25cf pou rc=",
            "w25cf nre rc=",
            "w25cf dir rc=",
            "w25cf dro rc=",
            "w25cf xdv mrc=",
            "w25cf cls u=",
            "w25cf cnt cf=",
            "w25cf all ini=",
            "w25cf fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(
                init.contains(needle),
                "w25-copy-file-range-init.c missing {needle}"
            );
        }
        // The measured door fires the real syscall the
        // evidence claims: twenty-two w25cf_cfr call sites.
        assert_eq!(
            init.matches("w25cf_cfr(").count(),
            22,
            "expected 22 w25cf_cfr door call sites"
        );
        assert_eq!(
            init.matches("w25cf_mount_tmpfs(").count(),
            1,
            "expected 1 w25cf_mount_tmpfs door call site"
        );
        // The literals the wire records byte-exact: the errno
        // magnitudes, the O_* octals, the mount data, the
        // /dev/null chardev path.
        for needle in [
            "W25CF_O_APPEND",
            "W25CF_O_DIRECTORY",
            "-W25CF_EBADF",
            "-W25CF_EFAULT",
            "-W25CF_EINVAL",
            "-W25CF_EISDIR",
            "-W25CF_EXDEV",
            "-W25CF_EOVERFLOW",
            "size=1m",
            "/dev/null",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The lane-local door header carries the syscall
        // numbers, the six-arg sc6 register shape, the O_*
        // octals, the whence literals, the errno magnitudes,
        // and the printers.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25CF_SYS_lseek            8",
            "W25CF_SYS_pread64          17",
            "W25CF_SYS_mkdir            83",
            "W25CF_SYS_rmdir            84",
            "W25CF_SYS_unlink           87",
            "W25CF_SYS_umount2          166",
            "W25CF_SYS_copy_file_range  326",
            "W25CF_O_CREAT      00000100",
            "W25CF_O_TRUNC      00001000",
            "W25CF_O_APPEND     00002000",
            "W25CF_O_DIRECTORY  00200000",
            "W25CF_EBADF      9",
            "W25CF_EFAULT     14",
            "W25CF_EXDEV      18",
            "W25CF_EISDIR     21",
            "W25CF_EINVAL     22",
            "W25CF_EOVERFLOW  75",
            "w25cf_sc6",
            "w25cf_cfr",
            "w25cf_i64",
            "w25cf_eq",
            "w25-proc-uart.h",
        ] {
            assert!(
                uart.contains(needle),
                "w25-copy-file-range-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-copy-file-range-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-copy-file-range-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated copy_file_range(2) surface --
    /// the NULL-offset shared-position door, the explicit
    /// offset freeze/advance contract, the EOF clamp + the
    /// eof/len-0 no-ops, the same-inode trio (second-OFD
    /// copy / overlap / shared-f_pos), the twelve-refusal
    /// taxonomy, the cross-superblock bound, the teardown,
    /// the call ledger, the aggregate, the census, and the
    /// wire order asserted.
    #[test]
    fn carrier_log_cfr_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25cf ini pid=",
            "w25cf fix rc=",
            "w25cf nul rc=",
            "w25cf ofx rc=",
            "w25cf par rc=",
            "w25cf eof rc=",
            "w25cf zln rc=",
            "w25cf sam rc=",
            "w25cf ovl rc=",
            "w25cf snf rc=",
            "w25cf neg rc=",
            "w25cf efl rc=",
            "w25cf efa rc=",
            "w25cf app rc=",
            "w25cf rir rc=",
            "w25cf row rc=",
            "w25cf clo rc=",
            "w25cf pin rc=",
            "w25cf pou rc=",
            "w25cf nre rc=",
            "w25cf dir rc=",
            "w25cf dro rc=",
            "w25cf xdv mrc=",
            "w25cf cls u=",
            "w25cf cnt cf=",
            "w25cf all ini=",
            "w25cf done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25cf ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // fix: the fixture -- both mkdirs rc 0 and the 64-byte
        // payload write lands verbatim.
        let fix = log
            .lines()
            .find(|l| l.contains("w25cf fix rc="))
            .unwrap_or("");
        assert_eq!(sfield(fix, "rc="), 0, "fix mkdir rc != 0");
        assert_eq!(sfield(fix, " rc2="), 0, "fix mkdir2 rc != 0");
        assert_eq!(sfield(fix, " w="), 64, "fix write != 64 bytes");
        assert_eq!(field(fix, " ok="), 1, "fix stage verdict != 1");
        // nul: THE NULL-offset door -- both fds' CURRENT
        // positions bind, the full 64-byte copy advances BOTH
        // to 64, and the dst readback field-equals the payload.
        let nul = log
            .lines()
            .find(|l| l.contains("w25cf nul rc="))
            .unwrap_or("");
        assert_eq!(sfield(nul, "rc="), 64, "nul copy != 64 bytes");
        assert_eq!(sfield(nul, " pa="), 64, "nul fd_in pos != 64");
        assert_eq!(sfield(nul, " pb="), 64, "nul fd_out pos != 64");
        assert_eq!(field(nul, " ok="), 1, "nul stage verdict != 1");
        // ofx: THE explicit-offset door -- 16 bytes from
        // src+8 land at dst+4 while BOTH fd positions stay
        // frozen at 64; the passed offsets advance to 24/20;
        // pread readback at dst+4 equals the payload slice.
        let ofx = log
            .lines()
            .find(|l| l.contains("w25cf ofx rc="))
            .unwrap_or("");
        assert_eq!(sfield(ofx, "rc="), 16, "ofx copy != 16 bytes");
        assert_eq!(sfield(ofx, " pa="), 64, "ofx fd_in pos moved");
        assert_eq!(sfield(ofx, " pb="), 64, "ofx fd_out pos moved");
        assert_eq!(sfield(ofx, " oi="), 24, "ofx off_in != 8+16");
        assert_eq!(sfield(ofx, " oo="), 20, "ofx off_out != 4+16");
        assert_eq!(field(ofx, " eq="), 1, "ofx readback mismatch");
        assert_eq!(field(ofx, " ok="), 1, "ofx stage verdict != 1");
        // par: the EOF clamp -- len 4096 from pos 48 copies
        // the remaining 16, a short copy is success.
        let par = log
            .lines()
            .find(|l| l.contains("w25cf par rc="))
            .unwrap_or("");
        assert_eq!(sfield(par, "rc="), 16, "par clamp != 16");
        assert_eq!(sfield(par, " pa="), 64, "par pos != 64");
        assert_eq!(field(par, " ok="), 1, "par stage verdict != 1");
        // eof: off_in at size -- nothing to copy, rc 0.
        let eof = log
            .lines()
            .find(|l| l.contains("w25cf eof rc="))
            .unwrap_or("");
        assert_eq!(sfield(eof, "rc="), 0, "eof rc != 0");
        assert_eq!(field(eof, " ok="), 1, "eof stage verdict != 1");
        // zln: len 0 -- rc 0 and the input position unmoved.
        let zln = log
            .lines()
            .find(|l| l.contains("w25cf zln rc="))
            .unwrap_or("");
        assert_eq!(sfield(zln, "rc="), 0, "zln rc != 0");
        assert_eq!(sfield(zln, " pa="), 64, "zln moved pos");
        assert_eq!(field(zln, " ok="), 1, "zln stage verdict != 1");
        // sam: the same-inode door via a SECOND open file
        // description (frw O_RDWR) -- 32 bytes from src+0
        // duplicate at +128 past EOF; the readback equals the
        // payload head.
        let sam = log
            .lines()
            .find(|l| l.contains("w25cf sam rc="))
            .unwrap_or("");
        assert_eq!(sfield(sam, "rc="), 32, "sam copy != 32 bytes");
        assert_eq!(field(sam, " eq="), 1, "sam readback mismatch");
        assert_eq!(field(sam, " ok="), 1, "sam stage verdict != 1");
        // ovl: the same-inode OVERLAPPING copy refuses
        // -EINVAL verbatim (src 0..32 vs dst 16..48).
        let ovl = log
            .lines()
            .find(|l| l.contains("w25cf ovl rc="))
            .unwrap_or("");
        assert_eq!(sfield(ovl, "rc="), -22, "ovl door != -EINVAL");
        assert_eq!(field(ovl, " ok="), 1, "ovl stage verdict != 1");
        // snf: the same-fd NULL-NULL door -- pos_in == pos_out
        // on the shared f_pos always overlaps -> -EINVAL.
        let snf = log
            .lines()
            .find(|l| l.contains("w25cf snf rc="))
            .unwrap_or("");
        assert_eq!(sfield(snf, "rc="), -22, "snf door != -EINVAL");
        assert_eq!(field(snf, " ok="), 1, "snf stage verdict != 1");
        // neg: negative off_in -- the uint64 wrap check fires
        // before rw_verify_area's signed check -> -EOVERFLOW.
        let neg = log
            .lines()
            .find(|l| l.contains("w25cf neg rc="))
            .unwrap_or("");
        assert_eq!(sfield(neg, "rc="), -75, "neg door != -EOVERFLOW");
        assert_eq!(field(neg, " ok="), 1, "neg stage verdict != 1");
        // efl: the syscall's own flag gate -- flags!=0 -> -EINVAL.
        let efl = log
            .lines()
            .find(|l| l.contains("w25cf efl rc="))
            .unwrap_or("");
        assert_eq!(sfield(efl, "rc="), -22, "efl door != -EINVAL");
        assert_eq!(field(efl, " ok="), 1, "efl stage verdict != 1");
        // efa: off_in at an unmapped address -> -EFAULT on
        // copy_from_user.
        let efa = log
            .lines()
            .find(|l| l.contains("w25cf efa rc="))
            .unwrap_or("");
        assert_eq!(sfield(efa, "rc="), -14, "efa door != -EFAULT");
        assert_eq!(field(efa, " ok="), 1, "efa stage verdict != 1");
        // app: O_APPEND fd_out refuses -EBADF.
        let app = log
            .lines()
            .find(|l| l.contains("w25cf app rc="))
            .unwrap_or("");
        assert_eq!(sfield(app, "rc="), -9, "app door != -EBADF");
        assert_eq!(field(app, " ok="), 1, "app stage verdict != 1");
        // rir: a write-only fd_in refuses -EBADF.
        let rir = log
            .lines()
            .find(|l| l.contains("w25cf rir rc="))
            .unwrap_or("");
        assert_eq!(sfield(rir, "rc="), -9, "rir door != -EBADF");
        assert_eq!(field(rir, " ok="), 1, "rir stage verdict != 1");
        // row: a read-only fd_out refuses -EBADF.
        let row = log
            .lines()
            .find(|l| l.contains("w25cf row rc="))
            .unwrap_or("");
        assert_eq!(sfield(row, "rc="), -9, "row door != -EBADF");
        assert_eq!(field(row, " ok="), 1, "row stage verdict != 1");
        // clo: a closed fd_in refuses -EBADF at the fd lookup.
        let clo = log
            .lines()
            .find(|l| l.contains("w25cf clo rc="))
            .unwrap_or("");
        assert_eq!(sfield(clo, "rc="), -9, "clo door != -EBADF");
        assert_eq!(field(clo, " ok="), 1, "clo stage verdict != 1");
        // pin: a pipe read end as fd_in refuses -EINVAL
        // (!S_ISREG).
        let pin = log
            .lines()
            .find(|l| l.contains("w25cf pin rc="))
            .unwrap_or("");
        assert_eq!(sfield(pin, "rc="), -22, "pin door != -EINVAL");
        assert_eq!(field(pin, " ok="), 1, "pin stage verdict != 1");
        // pou: a pipe write end as fd_out refuses -EINVAL.
        let pou = log
            .lines()
            .find(|l| l.contains("w25cf pou rc="))
            .unwrap_or("");
        assert_eq!(sfield(pou, "rc="), -22, "pou door != -EINVAL");
        assert_eq!(field(pou, " ok="), 1, "pou stage verdict != 1");
        // nre: /dev/null is a char device -> -EINVAL on the
        // input side.
        let nre = log
            .lines()
            .find(|l| l.contains("w25cf nre rc="))
            .unwrap_or("");
        assert_eq!(sfield(nre, "rc="), -22, "nre door != -EINVAL");
        assert_eq!(field(nre, " ok="), 1, "nre stage verdict != 1");
        // dir: a directory fd as fd_in refuses -EISDIR (the
        // dir check precedes the !S_ISREG check).
        let dir = log
            .lines()
            .find(|l| l.contains("w25cf dir rc="))
            .unwrap_or("");
        assert_eq!(sfield(dir, "rc="), -21, "dir door != -EISDIR");
        assert_eq!(field(dir, " ok="), 1, "dir stage verdict != 1");
        // dro: a directory fd as fd_out refuses -EISDIR.
        let dro = log
            .lines()
            .find(|l| l.contains("w25cf dro rc="))
            .unwrap_or("");
        assert_eq!(sfield(dro, "rc="), -21, "dro door != -EISDIR");
        assert_eq!(field(dro, " ok="), 1, "dro stage verdict != 1");
        // xdv: THE SUPERBLOCK BOUND -- a fresh tmpfs mount on
        // /w25cf.x shares the rootfs's filesystem TYPE but not
        // its superblock: the cross-sb copy refuses -EXDEV
        // verbatim while the same-sb copy inside the mount
        // succeeds (xr=8).
        let xdv = log
            .lines()
            .find(|l| l.contains("w25cf xdv mrc="))
            .unwrap_or("");
        assert_eq!(sfield(xdv, "mrc="), 0, "xdv mount rc != 0");
        assert_eq!(sfield(xdv, " rc="), -18, "xdv cross-sb != -EXDEV");
        assert_eq!(sfield(xdv, " xr="), 8, "xdv same-sb copy != 8");
        assert_eq!(field(xdv, " ok="), 1, "xdv stage verdict != 1");
        // cls: teardown -- unlink the mount pair + umount +
        // unlink the rootfs pair + rmdir both dirs + close
        // the three long-lived fds = 10 done ops.
        let cls = log
            .lines()
            .find(|l| l.contains("w25cf cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 10, "teardown ops != 10");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 22 copy_file_range calls, 51
        // fd/namespace ops, 2 mount/umount2 calls.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25cf cnt cf="))
            .unwrap_or("");
        assert_eq!(field(cnt, "cf="), 22, "cnt cf ledger != 22");
        assert_eq!(field(cnt, "io="), 51, "cnt io ledger != 51");
        assert_eq!(field(cnt, "mt="), 2, "cnt mt ledger != 2");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25cf all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "fix=", "nul=", "ofx=", "par=", "eof=", "zln=", "sam=", "ovl=", "snf=", "neg=",
            "efl=", "efa=", "app=", "rir=", "row=", "clo=", "pin=", "pou=", "nre=", "dir=", "dro=",
            "xdv=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < fix < nul < ofx < par < eof < zln < sam < ovl
        // < snf < neg < efl < efa < app < rir < row < clo < pin
        // < pou < nre < dir < dro < xdv < cls < cnt < all <
        // census.
        let mut prev = 0usize;
        for needle in [
            "w25cf ini pid=",
            "w25cf fix rc=",
            "w25cf nul rc=",
            "w25cf ofx rc=",
            "w25cf par rc=",
            "w25cf eof rc=",
            "w25cf zln rc=",
            "w25cf sam rc=",
            "w25cf ovl rc=",
            "w25cf snf rc=",
            "w25cf neg rc=",
            "w25cf efl rc=",
            "w25cf efa rc=",
            "w25cf app rc=",
            "w25cf rir rc=",
            "w25cf row rc=",
            "w25cf clo rc=",
            "w25cf pin rc=",
            "w25cf pou rc=",
            "w25cf nre rc=",
            "w25cf dir rc=",
            "w25cf dro rc=",
            "w25cf xdv mrc=",
            "w25cf cls u=",
            "w25cf cnt cf=",
            "w25cf all ini=",
            "w25cf done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25cf done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25cf done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "fix=", "nul=", "ofx=", "par=", "eof=", "zln=", "sam=", "ovl=", "snf=", "neg=",
            "efl=", "efa=", "app=", "rir=", "row=", "clo=", "pin=", "pou=", "nre=", "dir=", "dro=",
            "xdv=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 22 copy_file_range calls,
        // 51 fd/namespace ops, 2 mount/umount2 calls. The
        // needles ride a leading space -- bare `cf=`/`mt=`
        // would suffix-collide on this line.
        assert_eq!(field(line, " cf="), 22, "census cf != 22");
        assert_eq!(field(line, " io="), 51, "census io != 51");
        assert_eq!(field(line, " mt="), 2, "census mt != 2");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25cf ini ",
            "w25cf fix ",
            "w25cf nul ",
            "w25cf ofx ",
            "w25cf par ",
            "w25cf eof ",
            "w25cf zln ",
            "w25cf sam ",
            "w25cf ovl ",
            "w25cf snf ",
            "w25cf neg ",
            "w25cf efl ",
            "w25cf efa ",
            "w25cf app ",
            "w25cf rir ",
            "w25cf row ",
            "w25cf clo ",
            "w25cf pin ",
            "w25cf pou ",
            "w25cf nre ",
            "w25cf dir ",
            "w25cf dro ",
            "w25cf xdv ",
            "w25cf cls ",
            "w25cf cnt ",
            "w25cf all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the twenty-six w25cf arms + the cf/io/mt ledger parses
    /// + `w25cf done` print grew the union ELF's first LOAD
    /// one page; the lane's provenance entry records the
    /// measure verbatim in the loader's own chain. The armed
    /// literal binds the union re-measure. Re-aim
    /// (w25-copy-file-range union): the merge onto the
    /// sched-affinity/sendfile/statx-rev tip grew the LOADs
    /// two more pages -- live armed cell is the union
    /// clause's 4083, the lane-side 4080/192/f06d3b92 clause
    /// stands verbatim in the same chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-copy-file-range"] {
            /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
 /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1657): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("175 PT_LOAD pages (148+16+11) = demand 192"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("f06d3b92e73b679d6df6ac10a4c6bf77bb776075d6c8c6992350a5d229c82fac"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("cfr census graft") || loader.contains("w25cf census"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-copy-file-range",
            "copy_file_range",
            "O_RDWR",
            "O_APPEND",
            "EOVERFLOW",
            "EXDEV",
            "EISDIR",
            "EINVAL",
            "EBADF",
            "EFAULT",
            "w25cf all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-copy-file-range",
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
        assert!(
            tracker.contains("| w25-copy-file-range |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_copy_file_range\"",
            "\"| w25-copy-file-range |\"",
            "pub mod r_w25_copy_file_range;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-copy-file-range/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_copy_file_range.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_copy_file_range;"));
        assert!(successor_admits("| w25-copy-file-range |"));
    }
}
