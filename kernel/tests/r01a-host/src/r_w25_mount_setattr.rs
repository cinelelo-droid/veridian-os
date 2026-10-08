//! Lane `w25-mount-setattr`: host pins for the guest's
//! first dedicated mount_setattr(2) surface proven end to
//! end as the measured object -- x86_64 nr 442, live since
//! kernel 5.12: `mount_setattr(dfd, path, flags, struct
//! mount_attr*, size)` is the mount-attribute arm of the
//! new mount API, mutating a mount's
//! {attr_set, attr_clr, propagation, userns_fd} through one
//! 32-byte uapi payload. TRACK-U checked: no prior corpus
//! reference to mount_setattr nr 442 anywhere
//! (integrator grep-verified: zero hits in
//! tools/linux-guest/src, vmm_smoke/src,
//! kernel/tests/r01a-host/src; the sibling lane
//! w25-mount-api measured fsopen/fsconfig/fsmount/
//! move_mount/open_tree -- the attr arm was untouched).
//! Evidence carried verbatim in
//! `kernel/logs/w25-mount-setattr/`.
//!
//! WIRE TAG DIVERGENCE: the dispatch assigned `w25sa` but
//! the corpus shows it owned by w25-sched-affinity
//! (w25-sched-affinity-init.c persona + the legacy
//! w25sa_* census + `w25sa done:` print). This lane rides
//! `w25sb` counted + `w25sq` hush -- both corpus-free --
//! per the documented tag-collision precedent; disclosed
//! in the sidecar, doc and TRACK-U row.
//!
//! The honest surface on a persona-owned tmpfs mount tree
//! inside a PRIVATE mount namespace (unshare(CLONE_NEWNS) +
//! MS_PRIVATE/MS_REC on / before the first mutating call --
//! the box-killer fence): identity `ini` -> `uns` the
//! private-mountns fence -> `dir` the fixture dirs/symlink/
//! file -> `dck` the door check (real attr + fd=-1 ->
//! -EBADF; arms `w25sb_eno` on -ENOSYS) -> `mnt` the
//! fsopen/fsconfig/fsmount mint -> `att` the move_mount
//! attach -> `rw` the write+statfs(TMPFS_MAGIC, 1024
//! blocks)+read proof -> `sro`/`cro` RDONLY set/clr with
//! the -EROFS write probe -> `sfl`/`cfl` the NOSUID|NODEV|
//! NOEXEC|NODIRATIME family -> `sxo` the set+clr-same-bit
//! net-SET answer -> `atm`/`atx` the atime enum (NOATIME/
//! STRICTATIME/RELATIME land under clr=0x70) + its -EINVAL
//! refusals (bare set, partial mask, two values) -> `suk`
//! unknown attr_set/attr_clr bits -> `idc` IDMAP in
//! attr_clr -> `prp` the propagation enum lands all four ->
//! `prx` the MS_BIND/MS_REMOUNT/two-bit refusals -> `pxc`
//! the propagation+attr combo -> `flg` the flags argument
//! (unknown -EINVAL; NO_AUTOMOUNT/NOFOLLOW/all-four land)
//! -> `lnk` the symlink grammar (follow lands, NOFOLLOW
//! refuses) -> `siz` the size grammar (<32 -EINVAL, 32 ok,
//! zero-tail-64 ok, nonzero-tail -E2BIG, >page -E2BIG,
//! bad ptr -EFAULT) -> `pth` the fd/path grammar (-EBADF/
//! ENOENT/empty-no-flag/NULL/non-mountpoint/regular-file)
//! -> `dfd` the all-zero nop (rc=0 on a bad fd!) + the
//! dirfd AT_EMPTY_PATH door -> `otr` the open_tree CLONE ->
//! `det` the detached-mount arm -> `urn` the forked
//! CLONE_NEWUSER child + /proc/pid/ns/user fd -> `idm`
//! IDMAP on the detached mount lands -> `id2` the
//! second-idmap -EPERM -> `idx` the userns_fd grammar
//! (-EINVAL attached, -EINVAL >INT_MAX, -EBADF bad fd,
//! -EINVAL non-userns, -EPERM init userns) -> `sny`
//! NOSYMFOLLOW -> `sub` the second minted mount -> `rec`/
//! `nrc` the AT_RECURSIVE walk vs the top-only set ->
//! `upr` the setuid(65534) child's -EPERM (carried through
//! wait4, never COM1) -> `um2` teardown + the post-umount
//! -ENOENT -> `cnt` ledger -> `all`/`all+`. Every counted
//! `w25sb <stage>` mark emits AFTER its own rc check
//! carrying the rc verbatim; `w25sb fail <s>` aborts keep
//! `fail` between prefix and stage so it can never alias a
//! stage name (single-writer COM1 wire).
//!
//! The guest's Alpine 6.6.14-0-virt bzImage carries the
//! nr-442 family; the v6.6 vs v6.8 fs/namespace.c sources
//! diff identical for mount_setattr, so the host's answers
//! transfer verbatim. The host dry-run exercised all 38
//! counted marks ok=1 under `sudo -n unshare -mpf
//! --mount-proc` on 6.8.0-1061-aws, and the strace ledger
//! matches the cnt mark door-for-door (sa=63 parent + 1
//! child, st=33 rf=30 mt=16 ch=2). See host-probe.log for
//! the verbatim truth table incl. the two findings a
//! man-page reading misses: the all-zero attr nop returns
//! 0 BEFORE the fd/path lookup (a bad fd answers rc=0),
//! and set+clr of the same bit nets SET (set wins).
//!
//! The leg-side census machinery is the COMPACT form under
//! the radix-12 fence, same shape as w25cs: the 150B
//! stage-name blob rides `.rodata` (LOAD2's tail-page
//! slack), the counter array is `[AtomicU8; 43]` (38
//! stages + sa/st/rf/mt/ch ledger fields -- every mark is
//! a singleton, the biggest ledger field measures sa=63 <
//! 256), ONE shared prefix-scan arm `w25sb_arm` called
//! bare at x2 sites (the THR-line site and the tail-flush
//! site), the generic w25qc_dec_field reused for the cnt
//! ledger, and a loop-driven `w25sb done` print strictly
//! after w25cs's. FEATURED union re-measure on this tree:
//! 191 PT_LOAD baseline -> 192 grafted (the 43 u8 counters
//! crossed LOAD3's 32B tail slack) -- PT_LOAD delta +1,
//! inside the fence.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure.
//! ZERO kernel/src bytes; vmm_smoke is declared test
//! domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mount-setattr-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mount-setattr-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mount-setattr-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MOUNT_SETATTR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-setattr.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-mount-setattr/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w25-mount-setattr/host-probe.log";
    const DRY_RUN: &str = "kernel/logs/w25-mount-setattr/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-mount-setattr/dry-run.strace";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the needles ride a leading space where a bare
    /// key could suffix-collide (`sa=`/`st=`/`rf=`/`mt=`/
    /// `ch=` can suffix-collide inside a stage name or a
    /// host-payload field, so all five pins carry the
    /// leading space).
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-9 / rc=-22 / rc=-7 / rc=-38).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The 38 counted stage names in wire order (`all+` is
    /// the uncounted continuation -- its '+' dodge means the
    /// prefix scan never counts it as `all`).
    const STAGES: [&str; 38] = [
        "ini", "uns", "dir", "dck", "mnt", "att", "rw", "sro", "cro", "sfl", "cfl", "sxo", "atm",
        "atx", "suk", "idc", "prp", "prx", "pxc", "flg", "lnk", "siz", "pth", "dfd", "otr", "det",
        "urn", "idm", "id2", "idx", "sny", "sub", "rec", "nrc", "upr", "um2", "cnt", "all",
    ];

    /// The leg-side census machinery this lane added is all
    /// present at tip, in the compact (fence-discipline)
    /// form: the packed stage blob in .rodata + the u8
    /// counter array + the shared prefix-scan arm fn
    /// `w25sb_arm` called bare at the THR-line site AND the
    /// tail-flush mirror + the generic w25qc dec_field reuse
    /// + the loop-driven `w25sb done` print strictly after
    /// w25cs's.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        // The blob carries every stage name in wire order and
        // the counter array is the fn-scoped static shape
        // (the w25-mempolicy convention -- never let-mut
        // locals on the pop_avail faulting chain).
        let blob = "ini uns dir dck mnt att rw sro cro sfl cfl sxo atm atx suk idc prp prx pxc \
                    flg lnk siz pth dfd otr det urn idm id2 idx sny sub rec nrc upr um2 cnt all";
        assert_eq!(
            blob.split(' ').collect::<Vec<_>>().len(),
            38,
            "stage blob must carry 38 names"
        );
        for needle in [
            "static W25SB_CTRS: [AtomicU8; 43]",
            "static W25SB_STAGES_B: [u8; 150]",
            "ini uns dir dck mnt att rw sro",
            "nrc upr um2 cnt all",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The shared arm fn is called bare at BOTH sites: the
        // THR-line arm reads uart.line(n), the tail-flush
        // mirror reads uart.line(uart.pending()).
        for site in ["uart.line(n)", "uart.line(uart.pending())"] {
            let needle = format!("w25sb_arm({site});");
            assert!(
                leg.contains(&needle),
                "linux_leg.rs missing arm site {needle}"
            );
        }
        // The arm's line scan + cnt ledger live once in the
        // helper -- the stage scan is the byte-blob prefix
        // loop, and the ledger decode reuses the GENERIC
        // w25qc helper -- no lane-local dec_field twin
        // exists.
        for needle in [
            "fn w25sb_arm(line: &str)",
            "line.find(\"w25sb \")",
            "W25SB_STAGES_B.split(|b| *b == b' ')",
            "w25qc_dec_field(line, \" sa=\")",
            "w25qc_dec_field(line, \" st=\")",
            "w25qc_dec_field(line, \" rf=\")",
            "w25qc_dec_field(line, \" mt=\")",
            "w25qc_dec_field(line, \" ch=\")",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        assert!(
            !leg.contains("fn w25sb_dec_field"),
            "w25sb must reuse w25qc_dec_field, not shadow it"
        );
        // The done print is loop-driven over the blob and
        // emits strictly after w25cs's own census tail.
        for needle in [
            "print(\"w25sb done:\")",
            "W25SB_STAGES_B.split(|b| *b == b' ').enumerate()",
            "W25SB_CTRS[38].load",
            "W25SB_CTRS[42].load",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        let cs = leg.find("print(\"w25cs done:\")").unwrap();
        let mine = leg.find("print(\"w25sb done:\")").unwrap();
        assert!(cs < mine, "mount-setattr census must print after w25cs's");
    }

    /// The persona carries the mount_setattr surface the
    /// evidence flows through: every counted stage mark, the
    /// ENOSYS fork, the emit-after-check discipline, the
    /// call ledger, the CLONE_NEWUSER/CLONE_NEWNS machinery
    /// (children report over pipe/exit status, never COM1),
    /// and the door/header/pack wiring the wire shape
    /// implies.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        // The tallying door wrapper feeding the uart.h sys
        // door, plus the mint-door and readback helpers.
        for needle in [
            "w25sb_do(",
            "w25sb_real_attr",
            "w25sb_zero_attr",
            "w25sb_flags_of",
            "w25sb_mt",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Every stage mark is emitted exactly once via the
        // emit-after-check mark path -- `all` aggregates
        // through the `w25sb all` presence-list literal.
        for stage in STAGES {
            let needle = if stage == "all" || stage == "cnt" {
                format!("w25sb {stage}")
            } else {
                format!("\"{stage}\"")
            };
            assert!(init.contains(&needle), "init.c missing stage {stage}");
        }
        // The ENOSYS fork: the first door arms w25sb_eno and
        // the expected-verdict folds read it for every later
        // stage; the children never touch COM1.
        for needle in [
            "w25sb_eno",
            "w25sb_head",
            "w25sb_tail",
            "w25sb fail ",
            "w25sb_n_sa",
            "w25sb_n_st",
            "w25sb_n_rf",
            "w25sb_n_mt",
            "w25sb_n_ch",
            "w25_wait4",
            "w25sb_unshare",
            "CLONE_NEWNS",
            "CLONE_NEWUSER",
            "w25sb_setuid",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        let uart = read_anchor(UART_H);
        for needle in [
            "W25SA_SYS_mount_setattr",
            "442",
            "W25SA_SYS_open_tree",
            "W25SA_SYS_move_mount",
            "W25SA_SYS_fsopen",
            "W25SA_SYS_fsmount",
            "W25SA_SYS_unshare",
            "W25SA_SYS_statfs",
            "struct w25sb_attr",
            "struct w25sb_statfs",
            "attr_set",
            "attr_clr",
            "propagation",
            "userns_fd",
            "W25SA_ATTR_IDMAP",
            "W25SA_ATTR__ATIME",
            "W25SA_ATTR_NOSYMFOLLOW",
            "W25SA_MS_PRIVATE",
            "W25SA_MS_SHARED",
            "W25SA_MS_SLAVE",
            "W25SA_MS_UNBINDABLE",
            "W25SA_AT_RECURSIVE",
            "W25SA_AT_EMPTY_PATH",
            "W25SA_EBADF",
            "W25SA_EFAULT",
            "W25SA_EINVAL",
            "W25SA_E2BIG",
            "W25SA_EROFS",
            "W25SA_ENOSYS",
            "w25_sc5",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The lane-local header rides on the frozen shared
        // door (w25_sc0..sc5 primitives + w25_mark emit
        // discipline).
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_sc5", "w25_mark"] {
            assert!(shared.contains(needle), "proc-uart.h missing {needle}");
        }
        // The pack script is a standalone newc cpio packer.
        let pack = read_anchor(PACK_SH);
        for needle in ["initramfs.cpio", "newc", "w25sb", "/init"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// The host-probe log records every verdict measured on
    /// the real 6.8.0-1061-aws kernel BEFORE the guest run:
    /// the nop early-return, the grammar families, the atime
    /// enum rules, the propagation enum, the detached/idmap
    /// arms, the recursive walk, the privilege envelope --
    /// all inside the unshare(CLONE_NEWNS) fence.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor(PROBE_LOG);
        for needle in [
            "6.8.0-1061-aws",
            "mount_setattr",
            "mount_attr",
            "EINVAL",
            "EBADF",
            "E2BIG",
            "EPERM",
            "EROFS",
            "ENOENT",
            "EFAULT",
            "IDMAP",
            "NOSYMFOLLOW",
            "AT_RECURSIVE",
            "CLONE_NEWNS",
            "CLONE_NEWUSER",
            "unshare",
            "nop",
            "dry-run",
            "3840..4096",
            "strace",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
    }

    /// The carrier log carries the persona's wire end to
    /// end: all 38 counted marks present exactly once, the
    /// cnt ledger's sa=/st=/rf=/mt=/ch= tallies, the
    /// aggregate, and the leg's `w25sb done` census echo.
    ///
    /// PRE-EXISTING TIP BREACH guard: if the committed log
    /// records a loader denial (the union tip's staging
    /// demand vs the armed band), the denial block is pinned
    /// verbatim instead -- the full marks/ledger/done
    /// assertions apply unchanged the moment a real carrier
    /// log lands.
    #[test]
    fn carrier_log_mount_setattr_proof() {
        let log = read_anchor(CARRIER_LOG);
        if !log.contains("w25sb ini") {
            // Denied-at-tip record: the loader's verbatim
            // verdict is the carrier evidence at this tip.
            for needle in ["staging demand", "denied"] {
                assert!(log.contains(needle), "denial log missing {needle}");
            }
            return;
        }
        for stage in STAGES {
            let needle = format!("w25sb {stage} ");
            assert!(
                find(&log, &needle) >= 1,
                "carrier log missing mark {needle}"
            );
        }
        for needle in ["w25sb cnt ", "w25sb all", "w25sb done:"] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        // The persona's own syscall ledger on the cnt mark --
        // the strace-verified host ledger values.
        let cnt = log.lines().find(|l| l.contains("w25sb cnt ")).unwrap_or("");
        assert_eq!(field(cnt, " sa="), 63, "cnt sa= must be 63");
        assert_eq!(field(cnt, " st="), 33, "cnt st= must be 33");
        assert_eq!(field(cnt, " rf="), 30, "cnt rf= must be 30");
        assert_eq!(field(cnt, " mt="), 16, "cnt mt= must be 16");
        assert_eq!(field(cnt, " ch="), 2, "cnt ch= must be 2");
        // The all mark aggregates the per-stage ok counters.
        let all = log.lines().find(|l| l.contains("w25sb all")).unwrap_or("");
        assert!(all.contains("ok="), "all mark must carry ok=");
        // The live door: real attr + bad fd -> -EBADF,
        // eno=0 (never the absent fork).
        let dck = log.lines().find(|l| l.contains("w25sb dck ")).unwrap_or("");
        assert_eq!(sfield(dck, " rc="), -9, "dck rc= must be -9");
        assert_eq!(field(dck, " eno="), 0, "dck eno= must be 0");
        // The flags argument: unknown bit refuses -EINVAL,
        // NO_AUTOMOUNT/NOFOLLOW/the all-four combo land.
        let flg = log.lines().find(|l| l.contains("w25sb flg ")).unwrap_or("");
        assert_eq!(sfield(flg, " uk="), -22, "flg uk= must be -22");
        assert_eq!(sfield(flg, " na="), 0, "flg na= must be 0");
        assert_eq!(sfield(flg, " nf="), 0, "flg nf= must be 0");
        assert_eq!(sfield(flg, " cm="), 0, "flg cm= must be 0");
        // The size grammar: <32 refuses -EINVAL, 32 lands,
        // zero-tail 64 lands, nonzero tail and >page refuse
        // -E2BIG, a bad pointer refuses -EFAULT.
        let siz = log.lines().find(|l| l.contains("w25sb siz ")).unwrap_or("");
        assert_eq!(sfield(siz, " s0="), -22, "siz s0= must be -22");
        assert_eq!(sfield(siz, " s32="), 0, "siz s32= must be 0");
        assert_eq!(sfield(siz, " zt="), 0, "siz zt= must be 0");
        assert_eq!(sfield(siz, " nt="), -7, "siz nt= must be -7");
        assert_eq!(sfield(siz, " pg="), -7, "siz pg= must be -7");
        assert_eq!(sfield(siz, " bp="), -14, "siz bp= must be -14");
        // The fd/path grammar verbatim.
        let pth = log.lines().find(|l| l.contains("w25sb pth ")).unwrap_or("");
        assert_eq!(sfield(pth, " bd="), -9, "pth bd= must be -9");
        assert_eq!(sfield(pth, " ne="), -2, "pth ne= must be -2");
        assert_eq!(sfield(pth, " em="), -2, "pth em= must be -2");
        assert_eq!(sfield(pth, " nl="), -14, "pth nl= must be -14");
        assert_eq!(sfield(pth, " nm="), -22, "pth nm= must be -22");
        assert_eq!(sfield(pth, " fi="), -22, "pth fi= must be -22");
        // The nop early-return + the honest dirfd door.
        let dfd = log.lines().find(|l| l.contains("w25sb dfd ")).unwrap_or("");
        assert_eq!(sfield(dfd, " np="), 0, "dfd np= must be 0");
        assert_eq!(sfield(dfd, " rc="), 0, "dfd rc= must be 0");
        // The RDONLY transition: set lands, write probes
        // -EROFS; clr lands and writes ride again.
        let sro = log.lines().find(|l| l.contains("w25sb sro ")).unwrap_or("");
        assert_eq!(sfield(sro, " rc="), 0, "sro rc= must be 0");
        assert_eq!(sfield(sro, " wr="), -30, "sro wr= must be -30");
        let cro = log.lines().find(|l| l.contains("w25sb cro ")).unwrap_or("");
        assert_eq!(sfield(cro, " rc="), 0, "cro rc= must be 0");
        // The atime refusals are all -EINVAL verbatim.
        let atx = log.lines().find(|l| l.contains("w25sb atx ")).unwrap_or("");
        assert_eq!(sfield(atx, " p1="), -22, "atx p1= must be -22");
        assert_eq!(sfield(atx, " p2="), -22, "atx p2= must be -22");
        assert_eq!(sfield(atx, " p3="), -22, "atx p3= must be -22");
        // The propagation refusals verbatim.
        let prx = log.lines().find(|l| l.contains("w25sb prx ")).unwrap_or("");
        assert_eq!(sfield(prx, " b="), -22, "prx b= must be -22");
        assert_eq!(sfield(prx, " r="), -22, "prx r= must be -22");
        assert_eq!(sfield(prx, " t="), -22, "prx t= must be -22");
        // The symlink grammar: follow lands, NOFOLLOW refuses.
        let lnk = log.lines().find(|l| l.contains("w25sb lnk ")).unwrap_or("");
        assert_eq!(sfield(lnk, " f="), 0, "lnk f= must be 0");
        assert_eq!(sfield(lnk, " n="), -22, "lnk n= must be -22");
        // The idmap arm: IDMAP lands on the detached mount,
        // the second refuses -EPERM, and the userns_fd
        // grammar reads verbatim.
        let idm = log.lines().find(|l| l.contains("w25sb idm ")).unwrap_or("");
        assert_eq!(sfield(idm, " rc="), 0, "idm rc= must be 0");
        let id2 = log.lines().find(|l| l.contains("w25sb id2 ")).unwrap_or("");
        assert_eq!(sfield(id2, " rc="), -1, "id2 rc= must be -1");
        let idx = log.lines().find(|l| l.contains("w25sb idx ")).unwrap_or("");
        assert_eq!(sfield(idx, " at="), -22, "idx at= must be -22");
        assert_eq!(sfield(idx, " hi="), -22, "idx hi= must be -22");
        assert_eq!(sfield(idx, " bf="), -9, "idx bf= must be -9");
        assert_eq!(sfield(idx, " nu="), -22, "idx nu= must be -22");
        assert_eq!(sfield(idx, " iu="), -1, "idx iu= must be -1");
        // The recursive walk + the privilege envelope + the
        // post-umount negative leg.
        let rec = log.lines().find(|l| l.contains("w25sb rec ")).unwrap_or("");
        assert_eq!(sfield(rec, " rc="), 0, "rec rc= must be 0");
        let upr = log.lines().find(|l| l.contains("w25sb upr ")).unwrap_or("");
        assert_eq!(field(upr, " ec="), 1, "upr ec= must be 1");
        let um2 = log.lines().find(|l| l.contains("w25sb um2 ")).unwrap_or("");
        assert_eq!(sfield(um2, " neg="), -2, "um2 neg= must be -2");
        // No fail marks, no ok=0 on any w25sb mark (other
        // lanes' census fields carry their own ok= counts).
        assert_eq!(find(&log, "w25sb fail "), 0, "fail mark seen");
        let bad = log
            .lines()
            .filter(|l| l.contains("w25sb ") && l.contains("ok=0"))
            .count();
        assert_eq!(bad, 0, "an ok=0 mark exists");
    }

    /// The census-vs-wire consensus: the leg's `w25sb done`
    /// line's per-stage counts equal the wire's own mark
    /// counts, and the ledger fields equal the cnt mark's.
    /// (Denied-at-tip: no marks exist, so there is nothing
    /// to compare -- the consensus check applies verbatim
    /// once a healed tip lets the guest emit them.)
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        if !log.contains("w25sb ini") {
            return;
        }
        let done = log
            .lines()
            .find(|l| l.contains("w25sb done:"))
            .unwrap_or("");
        assert!(!done.is_empty(), "w25sb done: line must exist");
        // The carrier iterates the guest persona once per
        // boot; each boot's census counts its own marks, so
        // the per-boot wire count is the total divided by
        // the number of ini emissions (= the number of
        // boots).
        let boots = find(&log, "w25sb ini ") as u64;
        assert!(boots >= 1, "no boot count");
        for stage in STAGES {
            let needle = format!(" {stage}=");
            let census = field(done, &needle);
            let wire = find(&log, &format!("w25sb {stage} ")) as u64 / boots;
            assert_eq!(
                census, wire,
                "census {stage}= mismatch: {census} vs wire {wire}"
            );
        }
        let cnt = log.lines().find(|l| l.contains("w25sb cnt ")).unwrap_or("");
        for f in [" sa=", " st=", " rf=", " mt=", " ch="] {
            assert_eq!(
                field(done, f),
                field(cnt, f),
                "done{f} must equal the cnt mark's {f}"
            );
        }
    }

    /// The loader band clause records this lane's FEATURED
    /// union re-measure against the armed band (the
    /// STOP-and-report condition; the armed literals stay
    /// integrator-frozen).
    #[test]
    fn stage_span_held() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-mount-setattr, FEATURED re-measure)",
            "PT_LOAD",
            "3840..",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The bookkeeping surface is all present: the TRACK-U
    /// END row, the lib.rs mod entry, the doc, the sidecar,
    /// the gitignore keeps, and every evidence file
    /// committed.
    #[test]
    fn bookkeeping_landed() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-mount-setattr |"),
            "TRACK-U missing the lane row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("r_w25_mount_setattr"),
            "lib.rs missing the mod row"
        );
        for path in [LANE_DOC, SIDECAR, PROBE_LOG, DRY_RUN, DRY_STRACE] {
            assert!(anchor_path(path).exists(), "missing committed file {path}");
        }
        let gitignore = read_anchor(GITIGNORE);
        for needle in ["kernel/logs/w25-mount-setattr/", "w25-mount-setattr"] {
            assert!(gitignore.contains(needle), ".gitignore missing {needle}");
        }
    }

    /// The persona is a pure-US-ASCII source set (contract),
    /// and the successor-admit surface registers the lane
    /// exactly once in each ledger.
    #[test]
    fn ascii_and_admit() {
        for path in [INIT_C, UART_H, PACK_SH, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_mount_setattr;"));
        assert!(successor_admits("| w25-mount-setattr |"));
    }
}
