//! Lane `w25-chroot-pivot`: host pins for the guest's FIRST
//! chroot(2)/pivot_root(2) path end to end -- x86_64 nrs
//! 161/155, never before exercised by any leg. Evidence
//! carried verbatim in
//! `kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the machinery this path rides on --
//! w25-mount-fs mounted ext2, w25-unshare diffed namespace
//! inode identities, w25-fileio-persist wrote through -- but
//! the process-root switch itself was never touched. All the
//! nrs are pinned present in the committed bzImage's
//! decompressed vmlinux kallsyms: __x64_sys_chroot (161),
//! __x64_sys_pivot_root (155), __x64_sys_getcwd (79),
//! __x64_sys_chdir (80), __x64_sys_fchdir (81),
//! __x64_sys_mkdir (83), __x64_sys_umount (166 -- the
//! flags-taking door; no __x64_sys_umount2 symbol exists),
//! __x64_sys_getdents64 (217). This lane's persona (one
//! static -nostdlib binary packed as a standalone initramfs)
//! walks: build the jail skeleton -- mkdir /jail, a tmpfs
//! mounted on it (so /jail is a real mount root, the thing
//! pivot_root legally needs), /jail/{bin,lib,proc,oldroot},
//! the persona binary copied to /jail/bin/init (static
//! -nostdlib: binary + proc mount point suffice) + the
//! jail-only token -> park a pre-chroot dir fd on the real
//! root and fork the still-old-rooted witness child ->
//! chroot("/jail") + chdir("/") -> the "/" swap proof:
//! getcwd reads "/", getdents64 sees the jail token and NOT
//! the real root's "init", open("/init") -ENOENT,
//! open("/jailonly.txt") answers -> the documented escape
//! bound: fchdir to the parked fd re-roots the cwd (getcwd
//! answers in the kernel's own escape dialect -- the verbatim
//! "(unreachable)/" marker, which glibc's wrapper is what
//! folds into ENOENT; this persona reads the raw syscall) and
//! a RELATIVE open reaches real-root names, then chdir("/")
//! re-jails and chdir("..") is clamped at the jail root ->
//! process-boundary honesty: the pre-chroot witness reports
//! its unchanged root view (init seen, jail-only absent, the
//! empty "jail" mountpoint seen) while a child forked inside
//! the jail reports the jail view -- fs_struct shared, jail
//! inherited -> pivot_root: the jailed parent's self-pivot
//! answers -EBUSY verbatim (new_root sits on the caller's own
//! root mount -- a refusal is a real bound, recorded not
//! retried) and the still-old-rooted witness's own
//! pivot_root("/jail", "/jail/oldroot") is refused -EINVAL
//! verbatim on the SHARED mount namespace (the switch_root
//! shape -- the initramfs rootfs has no parent mount); the
//! pivot that lands is the parent's intra-jail
//! pivot_root("/newroot", "/newroot/oldroot") rc=0, and the
//! parent then observes the old root
//! at /oldroot -> umount("/oldroot"): flags-0 frees the
//! peeled jail tmpfs outright rc=0 (post-pivot
//! chroot_fs_refs moved every ref off it), the follow-up
//! MNT_DETACH on the already-unmounted path answers -EINVAL,
//! post-umount opens -ENOENT.
//!
//! Census discipline (dispatch contract): every counted
//! `w25ch <stage>` mark is emitted ONLY after its stage's rc
//! check passes -- an aborting stage emits
//! `w25ch fail <stage>` instead, a line the stage needles
//! structurally cannot alias (the `fail` token sits between
//! the prefix and the stage name), so the census needs zero
//! fail-exclusion guards (the F-W25EFD-REV-1
//! emit-before-check defect class cannot exist here). A
//! bound answering differently than the textbook errno still
//! carries the OBSERVED rc verbatim on the counted mark --
//! the wire is honest either way. The leg's `w25ch done`
//! census counts the nine stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins
//! + docs + bookkeeping + the init/src stage_span prov entry
//! the re-measured demand named (FEATURED union ELF
//! re-measure on the merged tip governs the band literal).
//! ZERO kernel/src bytes; ZERO shared/libveridian bytes;
//! init touched only at loader.rs; vmm_smoke declared test
//! domain. The shared door (w25-proc-uart.h) is byte-frozen:
//! this lane's extra syscalls live in the LANE-LOCAL
//! w25-chroot-uart.h (the w25-unshare pattern -- the shared
//! header carries not one of getcwd/chdir/fchdir/mkdir/
//! pivot_root/chroot/umount/getdents64).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-chroot-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-chroot-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-chroot-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CHROOT_PIVOT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-chroot-pivot.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-chroot-pivot/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the bound legs' rc fields
    /// carry the verbatim negatives).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a text `key=value` (the getcwd field carries the
    /// verbatim "(unreachable)/" marker).
    fn tfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = match line.find(name) {
            Some(a) => a,
            None => return "",
        };
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the nine per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, and the
    /// `w25ch done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort
    /// lines carry `fail` between the prefix and the stage
    /// name (`w25ch fail pvt`), which no `w25ch pvt ` needle
    /// can match -- guards would be dead code by construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ch_ini",
            "let mut w25ch_set",
            "let mut w25ch_chr",
            "let mut w25ch_cwd",
            "let mut w25ch_esc",
            "let mut w25ch_prc",
            "let mut w25ch_pvt",
            "let mut w25ch_umo",
            "let mut w25ch_all",
            "contains(\"w25ch ini \")",
            "contains(\"w25ch set \")",
            "contains(\"w25ch chr \")",
            "contains(\"w25ch cwd \")",
            "contains(\"w25ch esc \")",
            "contains(\"w25ch prc \")",
            "contains(\"w25ch pvt \")",
            "contains(\"w25ch umo \")",
            "contains(\"w25ch all \")",
            "w25ch done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same nine scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ch_ini += 1",
            "w25ch_set += 1",
            "w25ch_chr += 1",
            "w25ch_cwd += 1",
            "w25ch_esc += 1",
            "w25ch_prc += 1",
            "w25ch_pvt += 1",
            "w25ch_umo += 1",
            "w25ch_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25ch fail").count(),
            0,
            "a w25ch fail guard would be dead code"
        );
    }

    /// The persona carries the chroot/pivot chain the evidence
    /// flows through: the tmpfs jail skeleton -> parked
    /// pre-chroot fd + armed witness -> chroot -> the "/" swap
    /// proof -> the fd-pin escape and the ".." clamp -> the
    /// per-process/inheritance bound -> the three verbatim
    /// pivot answers (self -EBUSY, witness -EINVAL on the
    /// initramfs bound, intra-jail rc=0) -> the umount
    /// verdicts (flag-0 free, MNT_DETACH -EINVAL).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-chroot-uart.h",
            "w25_mkdir(\"/jail\"",
            "w25_mount(\"tmpfs\", \"/jail\", \"tmpfs\"",
            "w25_mkdir(\"/jail/bin\"",
            "w25_mkdir(\"/jail/proc\"",
            "w25_mkdir(\"/jail/oldroot\"",
            "ch_cp(\"/init\", \"/jail/bin/init\"",
            "jailonly.txt",
            "O_RDONLY | O_DIRECTORY",
            "w25_chroot(\"/jail\")",
            "w25_chdir(\"/\")",
            "w25_getcwd(buf",
            "ch_starts(ebuf, \"(unreachable)\")",
            "ch_sees(\"/\", \"init\")",
            "ch_sees(\"/\", \"jailonly.txt\")",
            "w25_fchdir((int)pre_fd)",
            "ch_sees(\".\", \"init\")",
            "w25_chdir(\"..\")",
            "w25_open(\"/init\", O_RDONLY, 0)",
            "w25_pivot_root(\"/\", \"/oldroot\")",
            "w25_pivot_root(\"/jail\", \"/jail/oldroot\")",
            "w25_mkdir(\"/newroot\"",
            "w25_mount(\"tmpfs\", \"/newroot\", \"tmpfs\"",
            "w25_mkdir(\"/newroot/oldroot\"",
            "w25_pivot_root(\"/newroot\", \"/newroot/oldroot\")",
            "w25_umount(\"/oldroot\", 0)",
            "w25_umount(\"/oldroot\", W25_MNT_DETACH)",
            "w25_open(\"/oldroot/jailonly.txt\", O_RDONLY, 0)",
            "ch_sees(\"/oldroot\", \"jailonly.txt\")",
            "wit_kid(cmd[0], rep[1])",
            "kid_kid(krep[1])",
            "w25_exit_group(6)",
            "w25_exit_group(4)",
            "veridian-ldd guest: w25ch ",
            "\"fail \"",
            "veridian-ldd guest: w25ch all ini=",
            "ch_stage_head(&ln, ini_ok, \"ini\")",
            "ch_stage_head(&ln, set_ok, \"set\")",
            "ch_stage_head(&ln, chr_ok, \"chr\")",
            "ch_stage_head(&ln, cwd_ok, \"cwd\")",
            "ch_stage_head(&ln, esc_ok, \"esc\")",
            "ch_stage_head(&ln, prc_ok, \"prc\")",
            "ch_stage_head(&ln, pvt_ok, \"pvt\")",
            "ch_stage_head(&ln, umo_ok, \"umo\")",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The counted marks emit only after the stage verdicts
        // are known: every abort path emits through
        // ch_stage_head's `fail` token (between the prefix and
        // the stage name) -- the census needles can
        // structurally never match a fail mark.
        assert!(
            init.matches("ch_stage_head(&ln, ").count() >= 8,
            "emit-after-check sites thinned"
        );
        // The wire-order contract: the skeleton before the
        // fork, the chroot before the swap proof, the escape
        // before the bound, the bound before the pivot, the
        // pivot before the unmount. Inside pvt the self-pivot
        // attempt rides FIRST (the refusal is recorded
        // verbatim) and the witness's own refused pivot second.
        let ini = init.find("w25_mkdir(\"/jail\"").unwrap();
        let set = init.find("w25_fork()").unwrap();
        let chr = init.find("w25_chroot(\"/jail\")").unwrap();
        // jonly's parent-site anchor: the witness's own jail-
        // listing calls share the ch_sees spelling -- the
        // counted cwd stage reads through the parent's
        // `jonly = ` assignment (wit_kid's identical call sits
        // inside its helper body, earlier in file order).
        let cwd = init.find("jonly = ch_sees").unwrap();
        let esc = init.find("w25_fchdir((int)pre_fd)").unwrap();
        let prc = init.find("w25_write(cmd[1], \"g\", 1)").unwrap();
        let pvt = init.find("w25_pivot_root(\"/\", \"/oldroot\")").unwrap();
        let umo = init.find("w25_umount(\"/oldroot\", 0)").unwrap();
        assert!(
            ini < set && set < chr && chr < cwd && cwd < esc && esc < prc && prc < pvt && pvt < umo,
            "persona stage order wrong"
        );
        // The witness drives its own pivot, not the parent:
        // inside wit_kid the 'p' command drives
        // pivot_root("/jail", "/jail/oldroot") -- the caller's
        // root is the OLD root there, but the initramfs
        // rootfs has no parent mount, so even the
        // still-old-rooted witness is refused -EINVAL (the
        // switch_root-on-initramfs bound, recorded verbatim);
        // the legal pivot is the parent's intra-jail
        // pivot_root("/newroot", "/newroot/oldroot") rc=0.
        let kid = init.find("wit_kid(cmd[0], rep[1])").unwrap();
        let kp = init
            .find("w25_pivot_root(\"/jail\", \"/jail/oldroot\")")
            .unwrap();
        assert!(
            kp < kid,
            "wit_kid must define its pivot before the call site"
        );
        // The witness forks BEFORE the chroot -- its fs->root
        // stays the old root; that ordering IS the per-process
        // bound the prc stage reads.
        assert!(set < chr, "witness fork must precede the parent's chroot");
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "O_CREAT",
            "O_TRUNC",
            "O_DIRECTORY",
            "W25_MNT_DETACH 2",
            "W25_SYS_getcwd",
            "W25_SYS_chdir",
            "W25_SYS_fchdir",
            "W25_SYS_mkdir",
            "W25_SYS_pivot_root",
            "W25_SYS_chroot",
            "W25_SYS_umount",
            "W25_SYS_getdents64",
            "struct w25_dirent64",
            "w25_sc2(W25_SYS_getcwd",
            "w25_sc1(W25_SYS_chdir",
            "w25_sc1(W25_SYS_fchdir",
            "w25_sc2(W25_SYS_mkdir",
            "w25_sc2(W25_SYS_pivot_root",
            "w25_sc1(W25_SYS_chroot",
            "w25_sc2(W25_SYS_umount",
            "w25_sc3(W25_SYS_getdents64",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The x86_64 nr bindings are the load-bearing bytes --
        // assert the numbers themselves, not just the names.
        for (name, nr) in [
            ("W25_SYS_getcwd", "79"),
            ("W25_SYS_chdir", "80"),
            ("W25_SYS_fchdir", "81"),
            ("W25_SYS_mkdir", "83"),
            ("W25_SYS_pivot_root", "155"),
            ("W25_SYS_chroot", "161"),
            ("W25_SYS_umount", "166"),
            ("W25_SYS_getdents64", "217"),
        ] {
            assert!(
                uart.lines()
                    .any(|l| l.contains(name) && l.trim_end().ends_with(nr)),
                "uart header missing {name} {nr}"
            );
        }
        // The shared door is byte-frozen by sibling rev pins --
        // it keeps carrying the raw-syscall layer this lane
        // rides (open/read/write/close/pipe/fork/wait4/pause)
        // unchanged; the lane's new doors live in the
        // lane-local header above.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_pipe       22",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_getppid    110",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_ln_flush",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-chroot-initramfs",
            "w25-chroot-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "dev/null",
            "TRAILER!!!",
            "[w25ch-chroot] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole
    /// chroot/pivot chain verbatim and in causal order -- the
    /// wire order IS the proof:
    /// ini < set < chr < cwd < esc < prc < pvt < umo < all <
    /// census.
    #[test]
    fn carrier_log_chroot_pivot_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ch ini mk=",
            "w25ch set pre=",
            "w25ch chr rc=0 cd=0 ok=1",
            "w25ch cwd gcw=",
            "w25ch esc fd=0",
            "w25ch prc wi=",
            "w25ch pvt self=",
            "w25ch umo f0=",
            "w25ch all ini=",
            "w25ch done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // chr: the jail switch answered 0 and the chdir re-
        // rooted the cwd.
        let chr = log
            .lines()
            .find(|l| l.contains("w25ch chr rc="))
            .unwrap_or("");
        assert_eq!(sfield(chr, "rc="), 0, "chroot rc != 0: {chr}");
        assert_eq!(sfield(chr, "cd="), 0, "chdir rc != 0: {chr}");
        // cwd: getcwd reads "/" inside the jail, the jail-only
        // token is listed, the real root's "init" refuses
        // -ENOENT -- the namespace switch is observable.
        let cwd = log
            .lines()
            .find(|l| l.contains("w25ch cwd gcw="))
            .unwrap_or("");
        assert_eq!(tfield(cwd, "gcw="), "/", "jail cwd not /: {cwd}");
        assert_eq!(sfield(cwd, "jonly="), 1, "jail token absent: {cwd}");
        assert_eq!(
            sfield(cwd, "init="),
            -2,
            "real-root name not refused: {cwd}"
        );
        // esc: the fd-pin door escaped (getcwd answered in the
        // kernel's escape dialect -- "(unreachable)/" on this
        // kernel, -ENOENT the other), the real-root name was
        // reachable by relative open, and the ".." clamp held
        // ("/init" still refused after the dotdot).
        let esc = log
            .lines()
            .find(|l| l.contains("w25ch esc fd="))
            .unwrap_or("");
        assert_eq!(sfield(esc, "fd="), 0, "fchdir rc != 0: {esc}");
        let gcw_v = tfield(esc, "gcw=");
        assert!(
            gcw_v.starts_with("(unreachable)") || gcw_v == "-2",
            "escape getcwd neither dialect: {esc}"
        );
        assert_eq!(sfield(esc, "saw="), 1, "escaped dir scan lost: {esc}");
        assert_eq!(sfield(esc, "dd="), -2, "dotdot escaped: {esc}");
        // prc: the pre-chroot witness still saw the REAL root
        // (init=1, jail-only=0, jail mountpoint=1) -- chroot
        // is per-process; the post-chroot child saw the JAIL
        // (init=0, jail-only=1, bin=1) -- fs_struct inherited.
        let prc = log
            .lines()
            .find(|l| l.contains("w25ch prc wi="))
            .unwrap_or("");
        assert_eq!(sfield(prc, "wi="), 1, "witness lost real root: {prc}");
        assert_eq!(sfield(prc, "wj="), 0, "witness saw jail token: {prc}");
        assert_eq!(sfield(prc, "wl="), 1, "witness lost jail dir: {prc}");
        assert_eq!(sfield(prc, "ki="), 0, "child escaped the jail: {prc}");
        assert_eq!(sfield(prc, "kj="), 1, "child missed jail token: {prc}");
        assert_eq!(sfield(prc, "kb="), 1, "child missed jail bin: {prc}");
        // pvt: three verbatim answers -- the jailed parent's
        // self-pivot refused -EBUSY (new_root on the caller's
        // own root mount), the still-old-rooted witness's
        // switch_root-shaped pivot refused -EINVAL (the
        // initramfs rootfs has no parent mount -- nothing can
        // pivot OUT of initramfs), and the pivot that DID
        // work -- pivot_root("/newroot", "/newroot/oldroot")
        // on a second tmpfs inside the jail -- answered 0,
        // leaving the peeled-off jail root observable at
        // /oldroot.
        let pvt = log
            .lines()
            .find(|l| l.contains("w25ch pvt self="))
            .unwrap_or("");
        assert_eq!(
            sfield(pvt, "self="),
            -16,
            "self-pivot refusal not verbatim -EBUSY: {pvt}"
        );
        assert_eq!(
            sfield(pvt, "wit="),
            -22,
            "witness pivot not verbatim -EINVAL: {pvt}"
        );
        assert_eq!(sfield(pvt, "intra="), 0, "intra-jail pivot not rc=0: {pvt}");
        assert_eq!(
            sfield(pvt, "oroot="),
            1,
            "peeled jail invisible at /oldroot: {pvt}"
        );
        assert_eq!(
            sfield(pvt, "wex="),
            6,
            "witness exit not the completed-protocol mark: {pvt}"
        );
        // umo: flags-0's verbatim answer (-EBUSY while the
        // peeled jail tree still carried children, 0 where it
        // went free), MNT_DETACH's, and post-detach opens
        // refuse -ENOENT.
        let umo = log
            .lines()
            .find(|l| l.contains("w25ch umo f0="))
            .unwrap_or("");
        let f0_v = sfield(umo, "f0=");
        assert!(
            f0_v == -16 || f0_v == 0,
            "flags-0 umount neither verbatim refusal nor free: {umo}"
        );
        assert!(
            f0_v == 0 || sfield(umo, "det=") == 0,
            "no umount path freed the peel: {umo}"
        );
        assert_eq!(sfield(umo, "gone="), -2, "old root not detached: {umo}");
        // The aggregate: every stage verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25ch all ini="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        for name in [
            "ini=", "set=", "chr=", "cwd=", "esc=", "prc=", "pvt=", "umo=",
        ] {
            assert_eq!(field(all, name), 1, "all field {name} != 1: {all}");
        }
        // No abort mark ever printed.
        for abort in [
            "w25ch fail ini",
            "w25ch fail set",
            "w25ch fail chr",
            "w25ch fail cwd",
            "w25ch fail esc",
            "w25ch fail prc",
            "w25ch fail pvt",
            "w25ch fail umo",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof.
        let ini = log.find("w25ch ini mk=").unwrap();
        let set = log.find("w25ch set pre=").unwrap();
        let chr2 = log.find("w25ch chr rc=").unwrap();
        let cwd2 = log.find("w25ch cwd gcw=").unwrap();
        let esc2 = log.find("w25ch esc fd=").unwrap();
        let prc2 = log.find("w25ch prc wi=").unwrap();
        let pvt2 = log.find("w25ch pvt self=").unwrap();
        let umo2 = log.find("w25ch umo f0=").unwrap();
        let allp = log.find("w25ch all ini=").unwrap();
        let cen = log.find("w25ch done: ini=").unwrap();
        assert!(
            ini < set
                && set < chr2
                && chr2 < cwd2
                && cwd2 < esc2
                && esc2 < prc2
                && prc2 < pvt2
                && pvt2 < umo2
                && umo2 < allp
                && allp < cen,
            "chroot/pivot chain wire order wrong"
        );
    }

    /// The `w25ch done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ch done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("set=", 1),
            ("chr=", 1),
            ("cwd=", 1),
            ("esc=", 1),
            ("prc=", 1),
            ("pvt=", 1),
            ("umo=", 1),
            ("all=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25ch ini ",
            "w25ch set ",
            "w25ch chr ",
            "w25ch cwd ",
            "w25ch esc ",
            "w25ch prc ",
            "w25ch pvt ",
            "w25ch umo ",
            "w25ch all ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
        assert_eq!(find(&log, "w25ch fail"), 0, "an abort mark landed");
    }

    /// The stage_span re-aim this lane's census pages carried:
    /// the nine w25ch arms + the `w25ch done` print were
    /// re-measured on the built FEATURED union ELF (readelf
    /// per-segment page-span + 16 stack + DDENV, the recorded
    /// carrier feature set on); the loader carries the prov
    /// append this lane named.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["Re-aim (w25-chroot-pivot"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-chroot-pivot",
            "chroot",
            "pivot_root",
            "fchdir",
            "getcwd",
            "getdents64",
            "umount",
            "MNT_DETACH",
            "EBUSY",
            "ENOENT",
            "(unreachable)",
            "fs_struct",
            "CAP_SYS_ADMIN",
            "CAP_SYS_CHROOT",
            "switch_root",
            "w25ch all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-chroot-pivot",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-chroot-pivot |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_chroot_pivot\"",
            "\"| w25-chroot-pivot |\"",
            "pub mod r_w25_chroot_pivot;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-chroot-pivot/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_chroot_pivot.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_chroot_pivot;"));
        assert!(successor_admits("| w25-chroot-pivot |"));
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest only -- merge-base..HEAD
    /// touches zero bytes under kernel/src, shared, libveridian,
    /// and init beyond the loader.rs stage_span re-aim (the
    /// declared bookkeeping file the re-measured demand named).
    #[test]
    fn scope_zero_frozen_bytes() {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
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
            .current_dir(repo_root())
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
            .current_dir(repo_root())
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
