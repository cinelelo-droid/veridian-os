//! Lane `w25-userfaultfd`: host pins for the guest's
//! userfaultfd(2) door proven end to end as the measured object
//! for the first time. Evidence carried verbatim in
//! `kernel/logs/w25-userfaultfd/carrier-release.host-smp1-m768.log`.
//!
//! No `userfaultfd`/`w25uf` mark existed anywhere in the tree
//! -- the kernel's post-fault user-resolution path (fault ->
//! uffd event -> UFFDIO_COPY install + wake) was unexercised;
//! the w14-userfault-thread7 row is the KERNEL USERFAULT park
//! teardown, a different surface entirely. This lane's persona
//! (one static binary packed as a standalone initramfs,
//! -nostdlib, no busybox -- the w25 family pack shape) opens
//! userfaultfd(O_CLOEXEC|UFFD_USER_MODE_ONLY), runs the
//! UFFDIO_API handshake (api 0xaa both ways,
//! UFFD_FEATURE_THREAD_ID requested so the PAGEFAULT message
//! names the faulting tid), mmaps a private anonymous 2-page
//! range, UFFDIO_REGISTERs it MISSING, and clones a faulting
//! thread on the NPTL create set (CLONE_VM|FS|FILES|SIGHAND|
//! SYSVSEM|THREAD|PARENT_SETTID|CHILD_CLEARTID -- shared mm, so
//! the child's read of a never-dirtied page parks inside the
//! kernel's uffd wait). The monitor's blocking read(uffd)
//! returns UFFD_EVENT_PAGEFAULT (0x12) carrying the fault
//! address + the faulting tid verbatim; UFFDIO_COPY installs
//! each pattern page (copy=4096 verbatim, mode 0 = copy+wake)
//! and the resumed child's own read-backs ride the shared
//! record into the parent's obs mark (byte-exact against the
//! installed patterns). The out-of-range COPY refusal earns
//! -ENOENT verbatim, UFFDIO_UNREGISTER + close + munmap tear
//! the watch down, and the cnt ledger binds events-seen +
//! bytes-installed. Single-writer rule: the child never touches
//! COM1 -- every mark emits from the parent AFTER its own rc
//! check carrying the rc verbatim. The leg's new `w25uf done`
//! census counts the sixteen stage markers plus the cnt mark's
//! ev/cp fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-userfaultfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-userfaultfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-userfaultfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_USERFAULTFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-userfaultfd.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-userfaultfd/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let Some(pos) = line.find(name) else {
            return u64::MAX;
        };
        let rest = &line[pos + name.len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().unwrap_or(u64::MAX)
    }

    /// Signed variant for the errno read-outs (the -ENOENT
    /// refusal door IS the evidence).
    fn sfield(line: &str, name: &str) -> i64 {
        let Some(pos) = line.find(name) else {
            return i64::MAX;
        };
        let rest = &line[pos + name.len()..];
        let (sign, rest) = if let Some(r) = rest.strip_prefix('-') {
            (-1i64, r)
        } else {
            (1i64, rest)
        };
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        sign * digits.parse::<i64>().unwrap_or(i64::MAX)
    }

    /// Hex variant for the `0x...` read-outs -- the ioctls
    /// bitmasks, the fault addresses, and the read-back words.
    fn hfield(line: &str, name: &str) -> u64 {
        let Some(pos) = line.find(name) else {
            return u64::MAX;
        };
        let mut rest = &line[pos + name.len()..];
        if let Some(r) = rest.strip_prefix("0x") {
            rest = r;
        }
        let digits: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
        u64::from_str_radix(&digits, 16).unwrap_or(u64::MAX)
    }

    /// Verbatim string variant for field equality against
    /// another mark's field (the child's tid, the map base).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let Some(pos) = line.find(name) else {
            return "";
        };
        let rest = &line[pos + name.len()..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == 'x'))
            .unwrap_or(rest.len());
        &rest[..end]
    }

    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25uf_ini",
            "let mut w25uf_ffd",
            "let mut w25uf_api",
            "let mut w25uf_map",
            "let mut w25uf_reg",
            "let mut w25uf_thr",
            "let mut w25uf_ev1",
            "let mut w25uf_cp1",
            "let mut w25uf_ev2",
            "let mut w25uf_cp2",
            "let mut w25uf_bnd",
            "let mut w25uf_obs",
            "let mut w25uf_unr",
            "let mut w25uf_clo",
            "let mut w25uf_cnt",
            "let mut w25uf_all",
            "let mut w25uf_ev",
            "let mut w25uf_cp",
            "contains(\"w25uf ini \")",
            "contains(\"w25uf ffd \")",
            "contains(\"w25uf api \")",
            "contains(\"w25uf map \")",
            "contains(\"w25uf reg \")",
            "contains(\"w25uf thr \")",
            "contains(\"w25uf ev1 \")",
            "contains(\"w25uf cp1 \")",
            "contains(\"w25uf ev2 \")",
            "contains(\"w25uf cp2 \")",
            "contains(\"w25uf bnd \")",
            "contains(\"w25uf obs \")",
            "contains(\"w25uf unr \")",
            "contains(\"w25uf clo \")",
            "contains(\"w25uf cnt \")",
            "contains(\"w25uf all \")",
            "w25uf done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same sixteen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25uf_ini += 1",
            "w25uf_ffd += 1",
            "w25uf_api += 1",
            "w25uf_map += 1",
            "w25uf_reg += 1",
            "w25uf_thr += 1",
            "w25uf_ev1 += 1",
            "w25uf_cp1 += 1",
            "w25uf_ev2 += 1",
            "w25uf_cp2 += 1",
            "w25uf_bnd += 1",
            "w25uf_obs += 1",
            "w25uf_unr += 1",
            "w25uf_clo += 1",
            "w25uf_cnt += 1",
            "w25uf_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "ffd", "api", "map", "reg", "thr", "ev1", "cp1", "ev2", "cp2", "bnd", "obs",
            "unr", "clo", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25uf {stage} \") {{"))
                    .count(),
                2,
                "w25uf {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-cap-prctl's `w25cp done: ini=` line.
        let cp = leg.find("w25cp done: ini=").unwrap();
        let mine = leg.find("w25uf done: ini=").unwrap();
        assert!(cp < mine, "userfaultfd census must print after cap-prctl's");
        // The dispatch's leg ledgers: a decimal field parser
        // fed from the `w25uf cnt ` mark at BOTH arm sites,
        // printed on the done line.
        for needle in [
            "fn w25uf_dec_field",
            "w25uf_ev += w25uf_dec_field(uart.line(n), \"ev=\")",
            "w25uf_ev += w25uf_dec_field(uart.line(uart.pending()), \"ev=\")",
            "w25uf_cp += w25uf_dec_field(uart.line(n), \"cp=\")",
            "w25uf_cp += w25uf_dec_field(uart.line(uart.pending()), \"cp=\")",
            "print(\" ev=\");",
            "print(\" cp=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25uf_ev +=", "w25uf_cp +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the userfaultfd chain the evidence
    /// flows through: nr 323 fd -> UFFDIO_API -> mmap ->
    /// UFFDIO_REGISTER MISSING -> clone -> blocked read ->
    /// UFFDIO_COPY x2 -> the out-of-range refusal -> futex join
    /// -> UNREGISTER -> close+munmap -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25uf_userfaultfd(W25UF_O_CLOEXEC | W25UF_USER_MODE_ONLY)",
            "w25_ioctl((int)fd, W25UF_UFFDIO_API, &api)",
            "api.features = W25UF_FEATURE_THREAD_ID;",
            "w25_ioctl((int)fd, W25UF_UFFDIO_REGISTER, &reg)",
            "reg.mode = W25UF_REGISTER_MODE_MISSING;",
            "w25_ioctl((int)fd, W25UF_UFFDIO_COPY, &cpy)",
            "w25_ioctl((int)fd, W25UF_UFFDIO_UNREGISTER, &rr)",
            "w25_read((int)fd, (char *)&msg, sizeof(msg))",
            "w25uf_clone((unsigned long)stk + W25UF_STK",
            "w25uf_futex_wait(&w25uf_rec.tid_word, v)",
            "w25uf_exit_thread(0);",
            "w25uf_gettid()",
            "w25uf_mmap(W25UF_LEN",
            "w25uf_mmap(W25UF_STK",
            "w25uf_munmap(",
            "w25uf_pat",
            "W25UF_LEN",
            "W25UF_PG",
            "W25UF_STK",
            "w25uf ini pid=",
            "w25uf ffd fd=",
            "w25uf api rc=",
            "w25uf map a=0x",
            "w25uf reg rc=",
            "w25uf thr tid=",
            "w25uf ev1 ev=0x",
            "w25uf cp1 rc=",
            "w25uf ev2 ev=0x",
            "w25uf cp2 rc=",
            "w25uf bnd a=0x",
            "w25uf obs tid=",
            "w25uf unr rc=",
            "w25uf clo rc=",
            "w25uf cnt ev=",
            "w25uf all ini=",
            "w25uf fail stk",
        ] {
            assert!(
                init.contains(needle),
                "w25-userfaultfd-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls the
        // evidence claims: three COPY legs (cp1, cp2, bnd) and
        // two blocking event reads.
        assert_eq!(
            init.matches("w25_ioctl((int)fd, W25UF_UFFDIO_COPY, &cpy)")
                .count(),
            3,
            "expected 3 UFFDIO_COPY legs (cp1, cp2, bnd)"
        );
        assert_eq!(
            init.matches("w25_read((int)fd, (char *)&msg, sizeof(msg))")
                .count(),
            2,
            "expected exactly 2 blocking event reads (ev1, ev2)"
        );
        // Single-writer rule: the child's whole body lives
        // between uf_child and w25_main and must carry no COM1
        // emit path -- its record rides the shared cells to the
        // parent alone.
        let cstart = init.find("static void uf_child").unwrap();
        let cend = init.find("void w25_main(void)").unwrap();
        let child = &init[cstart..cend];
        for banned in ["w25_mark", "w25_ln_flush", "w25_ln_str"] {
            assert!(
                !child.contains(banned),
                "uf_child touches the wire: {banned}"
            );
        }
        // The child publishes its own tid + read-backs -- the
        // observed fields are never fabricated on the parent
        // side -- and ends via sys_exit (nr 60), never
        // exit_group.
        for needle in [
            "w25uf_rec.tid = w25uf_gettid();",
            "w25uf_rec.v0 = p[0];",
            "w25uf_rec.v1 = *(volatile unsigned long *)(w25uf_base + W25UF_PG);",
            "w25uf_exit_thread(0);",
        ] {
            assert!(init.contains(needle), "child report missing {needle}");
        }
        // The door header carries the syscall numbers, the uffd
        // ioctl command words, the clone flag set, the uapi
        // structs, and the constants the legs ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25UF_SYS_userfaultfd",
            "323",
            "W25UF_SYS_mmap",
            "W25UF_SYS_munmap",
            "W25UF_SYS_clone",
            "W25UF_SYS_exit",
            "W25UF_SYS_gettid",
            "W25UF_SYS_futex",
            "W25UF_UFFDIO_API",
            "0xc018aa3f",
            "W25UF_UFFDIO_REGISTER",
            "0xc020aa00",
            "W25UF_UFFDIO_UNREGISTER",
            "0x8010aa01",
            "W25UF_UFFDIO_COPY",
            "0xc028aa03",
            "W25UF_API",
            "W25UF_EVENT_PAGEFAULT",
            "W25UF_PAGEFAULT_FLAG_WRITE",
            "W25UF_REGISTER_MODE_MISSING",
            "W25UF_FEATURE_THREAD_ID",
            "W25UF_USER_MODE_ONLY",
            "W25UF_CLONE_VM",
            "W25UF_CLONE_CHILD_CLEARTID",
            "W25UF_FUTEX_WAIT",
            "W25UF_ENOENT",
            "struct w25uf_msg",
            "w25uf_sc6",
            "w25uf_clone",
            "w25uf_userfaultfd",
        ] {
            assert!(
                uart.contains(needle),
                "w25-userfaultfd-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_close      3",
            "W25_SYS_ioctl      16",
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_mount      165",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-userfaultfd-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated userfaultfd surface -- nr 323 fd
    /// + UFFDIO_API + mmap + REGISTER MISSING + clone + the
    /// blocked-fault PAGEFAULT events + UFFDIO_COPY installs +
    /// the out-of-range -ENOENT refusal + the child's own
    /// resumed read-backs + UNREGISTER + teardown -- with the
    /// aggregate, the census, and the wire order asserted.
    #[test]
    fn carrier_log_userfaultfd_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25uf ini pid=",
            "w25uf ffd fd=",
            "w25uf api rc=",
            "w25uf map a=0x",
            "w25uf reg rc=",
            "w25uf thr tid=",
            "w25uf ev1 ev=0x",
            "w25uf cp1 rc=",
            "w25uf ev2 ev=0x",
            "w25uf cp2 rc=",
            "w25uf bnd a=0x",
            "w25uf obs tid=",
            "w25uf unr rc=",
            "w25uf clo rc=",
            "w25uf cnt ev=",
            "w25uf all ini=",
            "w25uf done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25uf ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // ffd: the userfaultfd fd is live (>= 3 -- stdio is
        // 0..2 on the persona's descriptor table).
        let ffd = log
            .lines()
            .find(|l| l.contains("w25uf ffd fd="))
            .unwrap_or("");
        assert!(sfield(ffd, "fd=") >= 3, "userfaultfd fd < 3");
        assert_eq!(field(ffd, " ok="), 1, "ffd stage verdict != 1");
        // api: UFFDIO_API rc 0, api=0xaa answered, and the
        // kernel's ioctls bitmask carries REGISTER|UNREGISTER|
        // API (bits 0/1/63); THREAD_ID was granted (bit 8 of
        // ft=) so the events name the faulting tid.
        let api = log
            .lines()
            .find(|l| l.contains("w25uf api rc="))
            .unwrap_or("");
        assert_eq!(sfield(api, "rc="), 0, "UFFDIO_API rc != 0");
        assert_eq!(
            hfield(api, "io=") & 0x8000_0000_0000_0003,
            0x8000_0000_0000_0003,
            "UFFDIO_API ioctls missing REGISTER|UNREGISTER|API"
        );
        assert_eq!(
            hfield(api, "ft=") & 0x100,
            0x100,
            "UFFD_FEATURE_THREAD_ID not granted"
        );
        assert_eq!(field(api, " ok="), 1, "api stage verdict != 1");
        // map: a live address for the 8192-byte range.
        let map = log
            .lines()
            .find(|l| l.contains("w25uf map a=0x"))
            .unwrap_or("");
        assert_ne!(hfield(map, "a="), 0, "map base is null");
        assert_ne!(hfield(map, "a="), u64::MAX, "map failed");
        assert_eq!(field(map, "n="), 8192, "range len != 8192");
        assert_eq!(field(map, " ok="), 1, "map stage verdict != 1");
        // reg: UFFDIO_REGISTER rc 0 and the range's ioctls carry
        // WAKE|COPY (bits 2|3) -- the doors the leg rides.
        let reg = log
            .lines()
            .find(|l| l.contains("w25uf reg rc="))
            .unwrap_or("");
        assert_eq!(sfield(reg, "rc="), 0, "UFFDIO_REGISTER rc != 0");
        assert_eq!(
            hfield(reg, "io=") & 0xc,
            0xc,
            "registered range missing WAKE|COPY"
        );
        assert_eq!(field(reg, " ok="), 1, "reg stage verdict != 1");
        // thr: a live faulting tid (> 1 -- pid 1 is the
        // monitor) and the kernel's PARENT_SETTID store agreed
        // with clone's rc.
        let thr = log
            .lines()
            .find(|l| l.contains("w25uf thr tid="))
            .unwrap_or("");
        assert!(field(thr, "tid=") > 1, "faulting tid <= 1");
        assert_eq!(
            sfield(thr, "rc=") as u64,
            field(thr, "tid="),
            "clone rc != tid word"
        );
        assert_eq!(field(thr, " ok="), 1, "thr stage verdict != 1");
        // ev1: the FIRST PAGEFAULT event -- the monitor's
        // blocking read returned only once the child's load
        // parked: event 0x12, the range's page0, read-fault
        // flags 0, ptid = the child's own tid.
        let ev1 = log
            .lines()
            .find(|l| l.contains("w25uf ev1 ev=0x"))
            .unwrap_or("");
        assert_eq!(hfield(ev1, "ev="), 0x12, "ev1 not UFFD_EVENT_PAGEFAULT");
        assert_eq!(
            vfield(ev1, "a="),
            vfield(map, "a="),
            "ev1 address != the registered range base"
        );
        assert_eq!(field(ev1, "fl="), 0, "ev1 not a read fault");
        assert_eq!(
            field(ev1, "pt="),
            field(thr, "tid="),
            "ev1 ptid != the faulting thread's tid"
        );
        assert_eq!(field(ev1, " ok="), 1, "ev1 stage verdict != 1");
        // cp1: UFFDIO_COPY installed all 4096 bytes of page0 and
        // woke the parked thread (mode 0).
        let cp1 = log
            .lines()
            .find(|l| l.contains("w25uf cp1 rc="))
            .unwrap_or("");
        assert_eq!(sfield(cp1, "rc="), 0, "cp1 UFFDIO_COPY rc != 0");
        assert_eq!(sfield(cp1, "cp="), 4096, "cp1 copied != 4096");
        assert_eq!(field(cp1, " ok="), 1, "cp1 stage verdict != 1");
        // ev2: the resumed child ran into page1's read -- the
        // second PAGEFAULT names base+4096, same faulting tid.
        let ev2 = log
            .lines()
            .find(|l| l.contains("w25uf ev2 ev=0x"))
            .unwrap_or("");
        assert_eq!(hfield(ev2, "ev="), 0x12, "ev2 not UFFD_EVENT_PAGEFAULT");
        assert_eq!(
            hfield(ev2, "a="),
            hfield(map, "a=").wrapping_add(4096),
            "ev2 address != range base + 4096"
        );
        assert_eq!(field(ev2, "fl="), 0, "ev2 not a read fault");
        assert_eq!(
            field(ev2, "pt="),
            field(thr, "tid="),
            "ev2 ptid != the faulting thread's tid"
        );
        assert_eq!(field(ev2, " ok="), 1, "ev2 stage verdict != 1");
        // cp2: the second page installed whole.
        let cp2 = log
            .lines()
            .find(|l| l.contains("w25uf cp2 rc="))
            .unwrap_or("");
        assert_eq!(sfield(cp2, "rc="), 0, "cp2 UFFDIO_COPY rc != 0");
        assert_eq!(sfield(cp2, "cp="), 4096, "cp2 copied != 4096");
        assert_eq!(field(cp2, " ok="), 1, "cp2 stage verdict != 1");
        // bnd: a COPY aimed past the registered range's end --
        // the kernel's verbatim -ENOENT.
        let bnd = log
            .lines()
            .find(|l| l.contains("w25uf bnd a=0x"))
            .unwrap_or("");
        assert_eq!(
            hfield(bnd, "a="),
            hfield(map, "a=").wrapping_add(8192),
            "bnd not aimed past the range"
        );
        assert_eq!(sfield(bnd, "rc="), -2, "out-of-range copy != -ENOENT");
        assert_eq!(field(bnd, " ok="), 1, "bnd stage verdict != 1");
        // obs: the join -- the child's OWN tid plus the two
        // resumed read-backs, byte-exact against the installed
        // pattern words (page0 LE u64 of bytes 0x40..0x47;
        // page1 of 0x48..0x4f).
        let obs = log
            .lines()
            .find(|l| l.contains("w25uf obs tid="))
            .unwrap_or("");
        assert_eq!(
            field(obs, "tid="),
            field(thr, "tid="),
            "observed child tid != cloned tid"
        );
        assert_eq!(
            vfield(obs, "v0="),
            "0x4746454443424140",
            "child's page0 read-back != the installed pattern"
        );
        assert_eq!(
            vfield(obs, "v1="),
            "0x4f4e4d4c4b4a4948",
            "child's page1 read-back != the installed pattern"
        );
        assert_eq!(field(obs, " ok="), 1, "obs stage verdict != 1");
        // unr: UFFDIO_UNREGISTER rc 0.
        let unr = log
            .lines()
            .find(|l| l.contains("w25uf unr rc="))
            .unwrap_or("");
        assert_eq!(sfield(unr, "rc="), 0, "UFFDIO_UNREGISTER rc != 0");
        assert_eq!(field(unr, " ok="), 1, "unr stage verdict != 1");
        // clo: close + both munmaps rc 0.
        let clo = log
            .lines()
            .find(|l| l.contains("w25uf clo rc="))
            .unwrap_or("");
        assert_eq!(sfield(clo, "rc="), 0, "close rc != 0");
        assert_eq!(sfield(clo, "m1="), 0, "range munmap rc != 0");
        assert_eq!(sfield(clo, "m2="), 0, "stack munmap rc != 0");
        assert_eq!(field(clo, " ok="), 1, "clo stage verdict != 1");
        // cnt: the leg ledger -- two PAGEFAULT events observed,
        // 8192 bytes installed across the copies.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25uf cnt ev="))
            .unwrap_or("");
        assert_eq!(field(cnt, "ev="), 2, "cnt events != 2");
        assert_eq!(field(cnt, "cp="), 8192, "cnt copied bytes != 8192");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25uf all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ffd=", "api=", "map=", "reg=", "thr=", "ev1=", "cp1=", "ev2=", "cp2=", "bnd=",
            "obs=", "unr=", "clo=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits in
        // call order after its own rc check; ev1 exists only
        // while the child's fault is parked, cp1 is what
        // resumes it:
        // ini < ffd < api < map < reg < thr < ev1 < cp1 < ev2
        // < cp2 < bnd < obs < unr < clo < cnt < all < census.
        let ini = log.find("w25uf ini pid=").unwrap();
        let ffdp = log.find("w25uf ffd fd=").unwrap();
        let apip = log.find("w25uf api rc=").unwrap();
        let mapp = log.find("w25uf map a=0x").unwrap();
        let regp = log.find("w25uf reg rc=").unwrap();
        let thrp = log.find("w25uf thr tid=").unwrap();
        let ev1p = log.find("w25uf ev1 ev=0x").unwrap();
        let cp1p = log.find("w25uf cp1 rc=").unwrap();
        let ev2p = log.find("w25uf ev2 ev=0x").unwrap();
        let cp2p = log.find("w25uf cp2 rc=").unwrap();
        let bndp = log.find("w25uf bnd a=0x").unwrap();
        let obsp = log.find("w25uf obs tid=").unwrap();
        let unrp = log.find("w25uf unr rc=").unwrap();
        let clop = log.find("w25uf clo rc=").unwrap();
        let cntp = log.find("w25uf cnt ev=").unwrap();
        let al = log.find("w25uf all ini=").unwrap();
        let cen = log.find("w25uf done: ini=").unwrap();
        assert!(
            ini < ffdp
                && ffdp < apip
                && apip < mapp
                && mapp < regp
                && regp < thrp
                && thrp < ev1p
                && ev1p < cp1p
                && cp1p < ev2p
                && ev2p < cp2p
                && cp2p < bndp
                && bndp < obsp
                && obsp < unrp
                && unrp < clop
                && clop < cntp
                && cntp < al
                && al < cen,
            "userfaultfd chain wire order wrong"
        );
    }

    /// The `w25uf done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25uf done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ffd=", "api=", "map=", "reg=", "thr=", "ev1=", "cp1=", "ev2=", "cp2=", "bnd=",
            "obs=", "unr=", "clo=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ev/cp ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: two PAGEFAULT
        // events observed, 8192 bytes installed.
        assert_eq!(field(line, "ev="), 2, "census ev != 2");
        assert_eq!(field(line, "cp="), 8192, "census cp != 8192");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25uf ini ",
            "w25uf ffd ",
            "w25uf api ",
            "w25uf map ",
            "w25uf reg ",
            "w25uf thr ",
            "w25uf ev1 ",
            "w25uf cp1 ",
            "w25uf ev2 ",
            "w25uf cp2 ",
            "w25uf bnd ",
            "w25uf obs ",
            "w25uf unr ",
            "w25uf clo ",
            "w25uf cnt ",
            "w25uf all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the sixteen w25uf arms + `w25uf done` print grew the
    /// union ELF one page (first LOAD 131 -> 132): 158 PT_LOAD
    /// pages = demand 175, band 3888..4063, limit 4062 -> 4063;
    /// the lane's provenance entry records the measure verbatim
    /// in the loader's own chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-userfaultfd"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1721): limit: 4063->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-userfaultfd",
            "userfaultfd",
            "UFFDIO_API",
            "UFFDIO_REGISTER",
            "UFFDIO_COPY",
            "UFFD_EVENT_PAGEFAULT",
            "ENO",
            "single-writer",
            "w25uf all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-userfaultfd",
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
            tracker.contains("| w25-userfaultfd |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_userfaultfd\"",
            "\"| w25-userfaultfd |\"",
            "pub mod r_w25_userfaultfd;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-userfaultfd/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_userfaultfd.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_userfaultfd;"));
        assert!(successor_admits("| w25-userfaultfd |"));
    }
}
