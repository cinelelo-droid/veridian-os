//! Lane `w25-splice`: host pins for the guest's zero-copy
//! pipe family proven end to end for the first time as a
//! dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-splice/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved file reads/writes (w25-fileio-persist),
//! filesystem-namespace rendezvous (w25-fifo-pipe) and kernel
//! notification objects (w25-fd-notify / w25-epoll) -- no
//! zero-copy transport. This lane's persona (one static
//! binary packed as a standalone initramfs, -nostdlib, no
//! busybox) mounts `/dev/vda1` (the authored ext2 image
//! riding as the `disk.img` cpio member -- reproducibly
//! generated under `E2FSPROGS_FAKE_TIME=0` + a fixed UUID,
//! recorded per-run sha; NOT byte-deterministic, the
//! randomized `s_hash_seed` class charged in
//! rev-w25-inotify) RW on /tmp, writes the 8192-byte pattern
//! file, then walks the splice chain: fd->pipe (`off_in`
//! NULL, the fd's own position) -> pipe->fd -- 8192 bytes
//! transited kernel-side only, no read() buffer ever holds
//! them -- -> read-back byte-exact compare. Then the
//! SPLICE_F_NONBLOCK -EAGAIN pair: pipe->fd on the drained
//! pipe and fd->pipe on the write()-packed one. Then
//! vmsplice gifts the two-iovec user range (3000+2196 =
//! 5196 bytes, SPLICE_F_GIFT) into the pipe and a splice
//! drain lands it in the vms sink, read-back exact. Then
//! tee duplicates the fed pipe WITHOUT consuming it -- both
//! reads return the same 4096 bytes. Every `all` field
//! derives from a recorded event (mount/file/pipe rcs, the
//! splice totals, the byte-exact compares, both -EAGAIN
//! read-outs, the tee pair). The leg's new `w25sp done`
//! census counts the thirteen stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-aim this
//! lane's census page demanded. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-splice-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-splice-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-splice-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SPLICE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-splice.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-splice/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the errno read-outs are
    /// negative errno values like rc=-11).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a hex `key=<hex8>` field (the NONBLOCK flag
    /// read-outs print as fixed eight-digit hex).
    fn hfield(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .map(|s| u64::from_str_radix(s, 16).unwrap_or(0))
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the thirteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// abort-capable stages carrying their fail-mark
    /// exclusions at both sites, and the `w25sp done` census
    /// print naming every counter -- printing strictly after
    /// w25-sysv-shm's own `w25ss done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25sp_ini",
            "let mut w25sp_pw",
            "let mut w25sp_mnt",
            "let mut w25sp_mkf",
            "let mut w25sp_pip",
            "let mut w25sp_sp1",
            "let mut w25sp_sp2",
            "let mut w25sp_cmp",
            "let mut w25sp_ein",
            "let mut w25sp_eou",
            "let mut w25sp_vms",
            "let mut w25sp_tee",
            "let mut w25sp_all",
            "contains(\"w25sp init \")",
            "contains(\"w25sp pw \")",
            "contains(\"w25sp mnt \")",
            "contains(\"w25sp mkf \")",
            "contains(\"w25sp pip \")",
            "contains(\"w25sp sp1 \")",
            "contains(\"w25sp sp2 \")",
            "contains(\"w25sp cmp \")",
            "contains(\"w25sp ein \")",
            "contains(\"w25sp eou \")",
            "contains(\"w25sp vms \")",
            "contains(\"w25sp tee \")",
            "contains(\"w25sp all \")",
            "w25sp done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same thirteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25sp_ini += 1",
            "w25sp_pw += 1",
            "w25sp_mnt += 1",
            "w25sp_mkf += 1",
            "w25sp_pip += 1",
            "w25sp_sp1 += 1",
            "w25sp_sp2 += 1",
            "w25sp_cmp += 1",
            "w25sp_ein += 1",
            "w25sp_eou += 1",
            "w25sp_vms += 1",
            "w25sp_tee += 1",
            "w25sp_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The fail-mark exclusions ride both counting arms on
        // exactly the four abort-capable stages -- a
        // `mnt fail`/`pip fail` line can never count as its
        // stage. Four real fail marks exist in the persona
        // (`pw fail`/`mnt fail`/`mkf fail`/`pip fail`), four
        // guards here -- no dead guards (the
        // rev-w25-inotify (n) exclusion-drift class). The
        // check is windowed to each `w25sp <stage>` needle's
        // own arm: sibling lanes use the same `<stage> fail`
        // text, so a bare substring count could be satisfied
        // entirely by them.
        for stage in ["pw", "mnt", "mkf", "pip"] {
            let needle = format!("contains(\"w25sp {stage} \")");
            let fail = format!("{stage} fail");
            let mut rest = leg.as_str();
            let mut sites = 0;
            while let Some(at) = rest.find(&needle) {
                let end = (at + needle.len() + 200).min(rest.len());
                assert!(
                    rest[at..end].contains(&fail),
                    "w25sp {stage} arm missing `{fail}` exclusion"
                );
                sites += 1;
                rest = &rest[at + needle.len()..];
            }
            assert_eq!(sites, 2, "w25sp {stage} arm != 2 sites");
        }
        // Stages with no fail mark carry no dead guard: the
        // unguarded arm closes `) {` on the needle line
        // itself at both sites.
        for stage in [
            "init", "sp1", "sp2", "cmp", "ein", "eou", "vms", "tee", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25sp {stage} \") {{"))
                    .count(),
                2,
                "w25sp {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-sysv-shm's `w25ss done: ini=` line.
        let sysv = leg.find("w25ss done: ini=").unwrap();
        let mine = leg.find("w25sp done: ini=").unwrap();
        assert!(sysv < mine, "splice census must print after sysv's");
    }

    /// The persona carries the splice chain the evidence
    /// flows through: RW ext2 mount -> pattern source file ->
    /// pipe2(O_NONBLOCK|O_CLOEXEC) -> fd->pipe -> pipe->fd ->
    /// read-back compare -> empty-pipe -EAGAIN -> full-pipe
    /// -EAGAIN -> vmsplice gift + drain -> tee non-consuming
    /// duplicate -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mount(\"/dev/vda1\", \"/tmp\", \"ext4\", 0)",
            "w25_open(\"/tmp/w25sp_src\", O_WRONLY | W25_O_CREAT, 0644)",
            "w25_open(\"/tmp/w25sp_src\", O_RDONLY, 0)",
            "w25_open(\"/tmp/w25sp_dst\", O_WRONLY | W25_O_CREAT, 0644)",
            "w25_open(\"/tmp/w25sp_vms\", O_WRONLY | W25_O_CREAT, 0644)",
            "w25_pipe2(pfd, O_NONBLOCK | W25_O_CLOEXEC)",
            "w25_splice((int)sfd, (long *)0, pfd[1]",
            "w25_splice(pfd[0], (long *)0, (int)dfd",
            "eirc == -W25_EAGAIN",
            "eorc == -W25_EAGAIN",
            "W25_SPLICE_F_NONBLOCK",
            "w25_vmsplice(pfd[1], iov, 2, W25_SPLICE_F_GIFT)",
            "w25_tee(tfa[0], tfb[1], W25_TEE_LEN, 0)",
            "w25_pipe2(tfa, O_NONBLOCK | W25_O_CLOEXEC)",
            "w25_pipe2(tfb, O_NONBLOCK | W25_O_CLOEXEC)",
            "#define W25_SP_LEN  8192",
            "#define W25_VM_LEN  5196",
            "#define W25_VM_A    3000",
            "#define W25_TEE_LEN 4096",
            "sp_patfill(sp_pat, W25_SP_LEN)",
            "sp_memeq(sp_rd, sp_pat, W25_SP_LEN)",
            "sp_memeq(sp_rd, sp_vpat, W25_VM_LEN)",
            "w25sp init pid=",
            "w25sp pw tries=",
            "w25sp mnt rc=",
            "w25sp mkf sfd=",
            "w25sp pip rc=",
            "w25sp sp1 n=",
            "w25sp sp2 n=",
            "w25sp cmp n=",
            "w25sp ein rc=",
            "w25sp eou fill=",
            "w25sp vms rc=",
            "w25sp tee rc=",
            "w25sp all pw=",
        ] {
            assert!(init.contains(needle), "w25-splice-init.c missing {needle}");
        }
        // The door carries the zero-copy syscalls verbatim:
        // splice/tee/vmsplice/pipe2, the SPLICE_F_* flags,
        // the O_CREAT/O_CLOEXEC bits, EAGAIN, the 16-byte
        // iovec, and the six-argument syscall helper (splice
        // is the persona's only 6-arg call).
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_splice   275",
            "W25_SYS_tee      276",
            "W25_SYS_vmsplice 278",
            "W25_SYS_pipe2    293",
            "W25_O_CREAT   00000100",
            "W25_O_CLOEXEC 0x00080000",
            "W25_SPLICE_F_MOVE     0x01",
            "W25_SPLICE_F_NONBLOCK 0x02",
            "W25_SPLICE_F_MORE     0x04",
            "W25_SPLICE_F_GIFT     0x08",
            "W25_EAGAIN 11",
            "struct w25_iovec",
            "void *iov_base;",
            "unsigned long iov_len;",
            "w25_sc6(long nr",
            "\"r9\"",
            "static long w25_splice(int fd_in",
            "static long w25_tee(int fd_in",
            "static long w25_vmsplice(int fd",
            "static long w25_pipe2(int *fds",
        ] {
            assert!(uart.contains(needle), "w25-splice-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getpid     39",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-splice-init.c", "-nostdlib", "disk.img", "mke2fs"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: splice/vmsplice/tee zero-copy e2e -- the
    /// 8192-byte pattern rides fd->pipe->fd without a
    /// userspace copy and reads back byte-exact; the
    /// SPLICE_F_NONBLOCK pair answers -EAGAIN on the drained
    /// and the packed pipe; vmsplice gifts the 5196-byte
    /// two-iovec range through the pipe into its sink;
    /// tee duplicates 4096 bytes into pipe B while pipe A
    /// stays readable -- with the aggregate, the census, and
    /// the wire order asserted.
    #[test]
    fn carrier_log_splice_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25sp init pid=1 ppid=0",
            "w25sp pw tries=",
            "w25sp mnt rc=0 dev=vda1 fstype=ext4",
            "w25sp mkf sfd=",
            " n=8192",
            "w25sp pip rc=0",
            "w25sp sp1 n=",
            "w25sp sp2 n=",
            "w25sp cmp n=",
            "w25sp ein rc=",
            "fl=00000002",
            "w25sp eou fill=",
            "w25sp vms rc=",
            "w25sp tee rc=",
            "w25sp all pw=",
            "w25sp done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The splice totals: 8192 bytes transited both
        // directions, the dst file reads back byte-exact.
        let sp1 = log
            .lines()
            .find(|l| l.contains("w25sp sp1 n="))
            .unwrap_or("");
        assert_eq!(field(sp1, "n="), 8192, "fd->pipe total != 8192");
        assert_eq!(field(sp1, "ok="), 1, "sp1 stage verdict != 1");
        let sp2 = log
            .lines()
            .find(|l| l.contains("w25sp sp2 n="))
            .unwrap_or("");
        assert_eq!(field(sp2, "n="), 8192, "pipe->fd total != 8192");
        assert_eq!(field(sp2, "ok="), 1, "sp2 stage verdict != 1");
        let cmp = log
            .lines()
            .find(|l| l.contains("w25sp cmp n="))
            .unwrap_or("");
        assert_eq!(field(cmp, "n="), 8192, "read-back count != 8192");
        assert_eq!(field(cmp, "eq="), 1, "dst file not byte-exact");
        assert_eq!(field(cmp, "ok="), 1, "cmp stage verdict != 1");
        // The SPLICE_F_NONBLOCK pair: pipe->fd on the drained
        // pipe answers -EAGAIN; fd->pipe on the write()-packed
        // pipe answers -EAGAIN and the recorded drain equals
        // the recorded fill (the fill really transited).
        let ein = log
            .lines()
            .find(|l| l.contains("w25sp ein rc="))
            .unwrap_or("");
        assert_eq!(sfield(ein, "rc="), -11, "empty-pipe splice != -EAGAIN");
        assert_eq!(hfield(ein, "fl="), 0x2, "ein flag != SPLICE_F_NONBLOCK");
        assert_eq!(field(ein, "ok="), 1, "ein stage verdict != 1");
        let eou = log
            .lines()
            .find(|l| l.contains("w25sp eou fill="))
            .unwrap_or("");
        assert!(field(eou, "fill=") >= 4096, "pipe fill < one page");
        assert_eq!(sfield(eou, "rc="), -11, "full-pipe splice != -EAGAIN");
        assert_eq!(hfield(eou, "fl="), 0x2, "eou flag != SPLICE_F_NONBLOCK");
        assert_eq!(
            field(eou, "drn="),
            field(eou, "fill="),
            "drain count != fill count"
        );
        assert_eq!(field(eou, "ok="), 1, "eou stage verdict != 1");
        // vmsplice: 5196 bytes gifted in, 5196 drained out,
        // read-back byte-exact.
        let vms = log
            .lines()
            .find(|l| l.contains("w25sp vms rc="))
            .unwrap_or("");
        assert_eq!(field(vms, "rc="), 5196, "vmsplice gift != 5196");
        assert_eq!(field(vms, "n="), 5196, "vms sink read-back != 5196");
        assert_eq!(field(vms, "eq="), 1, "vms sink not byte-exact");
        assert_eq!(field(vms, "ok="), 1, "vms stage verdict != 1");
        // tee: the duplicate read matches the surviving
        // original -- non-consumption proven by a= still
        // returning the full 4096 after the tee.
        let tee = log
            .lines()
            .find(|l| l.contains("w25sp tee rc="))
            .unwrap_or("");
        assert_eq!(field(tee, "rc="), 4096, "tee() dup != 4096");
        assert_eq!(field(tee, "a="), 4096, "pipe A read != 4096 (consumed?)");
        assert_eq!(field(tee, "b="), 4096, "pipe B read != 4096");
        assert_eq!(field(tee, "eq="), 1, "tee bytes not identical");
        assert_eq!(field(tee, "ok="), 1, "tee stage verdict != 1");
        let all = log
            .lines()
            .find(|l| l.contains("w25sp all pw="))
            .unwrap_or("");
        for name in [
            "pw=", "mnt=", "mkf=", "pip=", "sp1=", "sp2=", "cmp=", "ein=", "eou=", "vms=", "tee=",
            "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- single-process
        // persona, every mark emitted in call order:
        // init < pw < mnt < mkf < pip < sp1 < sp2 < cmp <
        // ein < eou < vms < tee < all < census.
        let ini = log.find("w25sp init pid=").unwrap();
        let pw = log.find("w25sp pw tries=").unwrap();
        let mnt = log.find("w25sp mnt rc=").unwrap();
        let mkf = log.find("w25sp mkf sfd=").unwrap();
        let pip = log.find("w25sp pip rc=").unwrap();
        let s1 = log.find("w25sp sp1 n=").unwrap();
        let s2 = log.find("w25sp sp2 n=").unwrap();
        let cp = log.find("w25sp cmp n=").unwrap();
        let ei = log.find("w25sp ein rc=").unwrap();
        let eo = log.find("w25sp eou fill=").unwrap();
        let vm = log.find("w25sp vms rc=").unwrap();
        let te = log.find("w25sp tee rc=").unwrap();
        let al = log.find("w25sp all pw=").unwrap();
        let cen = log.find("w25sp done: ini=").unwrap();
        assert!(
            ini < pw
                && pw < mnt
                && mnt < mkf
                && mkf < pip
                && pip < s1
                && s1 < s2
                && s2 < cp
                && cp < ei
                && ei < eo
                && eo < vm
                && vm < te
                && te < al
                && al < cen,
            "splice chain wire order wrong"
        );
    }

    /// The `w25sp done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire -- with the raw log's own
    /// marker counts agreeing. A stubbed leg would zero its
    /// field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25sp done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "pw=", "mnt=", "mkf=", "pip=", "sp1=", "sp2=", "cmp=", "ein=", "eou=", "vms=",
            "tee=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The persona's own accounting agrees: one line per
        // stage.
        assert_eq!(find(&log, "w25sp init "), 1);
        assert_eq!(find(&log, "w25sp pw "), 1);
        assert_eq!(find(&log, "w25sp mnt "), 1);
        assert_eq!(find(&log, "w25sp mkf "), 1);
        assert_eq!(find(&log, "w25sp pip "), 1);
        assert_eq!(find(&log, "w25sp sp1 "), 1);
        assert_eq!(find(&log, "w25sp sp2 "), 1);
        assert_eq!(find(&log, "w25sp cmp "), 1);
        assert_eq!(find(&log, "w25sp ein "), 1);
        assert_eq!(find(&log, "w25sp eou "), 1);
        assert_eq!(find(&log, "w25sp vms "), 1);
        assert_eq!(find(&log, "w25sp tee "), 1);
        assert_eq!(find(&log, "w25sp all "), 1);
        // Zero lane abort marks on the wire (the four
        // fail-capable stages all succeeded).
        assert_eq!(find(&log, "w25sp pw fail"), 0);
        assert_eq!(find(&log, "w25sp mnt fail"), 0);
        assert_eq!(find(&log, "w25sp mkf fail"), 0);
        assert_eq!(find(&log, "w25sp pip fail"), 0);
    }

    /// The stage_span re-aim this lane's census page
    /// demanded: re-measured on the FEATURED union ELF
    /// (readelf per-segment page-span + 16 stack + DDENV,
    /// feature w22-virtio-console on) -- the numbers live in
    /// the loader's own provenance comment.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* Re-aim (w25-splice): union re-measure */
            "Re-aim (w25-splice union, FEATURED re-measure)",
            "134 PT_LOAD pages (109+14+11)",
            "demand 153",
            "3840..4096",
            "agent.ld-linked",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1707): limit: 4043->limit: 4096, 3888..4041->3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-splice",
            "splice",
            "vmsplice",
            "tee",
            "SPLICE_F_NONBLOCK",
            "SPLICE_F_GIFT",
            "EAGAIN",
            "zero-copy",
            "w25sp all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-splice",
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
        assert!(tracker.contains("| w25-splice |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_splice\"",
            "\"| w25-splice |\"",
            "pub mod r_w25_splice;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-splice/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_splice.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_splice;"));
        assert!(successor_admits("| w25-splice |"));
    }
}
