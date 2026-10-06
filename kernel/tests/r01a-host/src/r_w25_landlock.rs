//! Lane `w25-landlock`: host pins for the guest's Landlock LSM
//! self-restriction path proven end to end for the first time
//! as a dedicated persona leg. Evidence carried verbatim in
//! `kernel/logs/w25-landlock/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved file paths (w25-fileio-persist +
//! w25-mount-fs) and the seccomp syscall-filter door
//! (w25-seccomp), but the LSM self-restriction never ran:
//! `landlock_create_ruleset` (x86_64 nr 444), `landlock_add_rule`
//! LANDLOCK_RULE_PATH_BENEATH (nr 445), and
//! `landlock_restrict_self` (nr 446) behind the
//! PR_SET_NO_NEW_PRIVS gate.
//!
//! One static -nostdlib /init persona (no busybox, no disk.img)
//! drives it: the CREATE_RULESET_VERSION probe reads the
//! kernel's Landlock ABI verbatim; create_ruleset mints a
//! ruleset whose handled_access_fs is the ABI-capped fs mask
//! (ABI1 0x1fff / ABI2 0x3fff / ABI3 0x7fff / ABI4+
//! 0xffff) at size 8; an
//! O_PATH("/llprobe") PATH_BENEATH rule grants
//! READ_FILE|READ_DIR|EXECUTE on the packed probe dir; the
//! -EINVAL bounds print verbatim (size-0 attr AND an unknown
//! rule type 99). The no_new_privs refusal bound rides a
//! forked child -- /init is root and CAP_SYS_ADMIN bypasses
//! the nnp gate, so the child setuid(65534)s first, observes
//! restrict_self -> -EPERM, and returns the errno as ONE byte
//! on a pipe (never touching COM1). prctl(PR_SET_NO_NEW_PRIVS)
//! + restrict_self then enforce: open("/llprobe/data.txt")
//! reads inside the grant while open("/dev/null") answers
//! -EACCES verbatim -- the LSM's verdict observed raw. `all`
//! aggregate; park. If the kernel build refuses the Landlock
//! door (-ENOSYS/-EOPNOTSUPP at the abi probe or mint, or
//! -EINVAL on either), the persona prints `w25ll bnd rc=<neg>`
//! and parks -- the honest bound, never a fabricated pass.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-landlock-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-landlock-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-landlock-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_LANDLOCK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-landlock.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-landlock/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-13 / r1=-22). Same CRLF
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
    /// the persona is single-writer (the epm child reports
    /// through its pipe byte, never COM1), so log order IS
    /// causal order.
    fn order(log: &str) -> Vec<usize> {
        [
            "w25ll ini ",
            "w25ll cre ",
            "w25ll rul ",
            "w25ll inv ",
            "w25ll epm ",
            "w25ll nnp ",
            "w25ll rst ",
            "w25ll rin ",
            "w25ll rou ",
            "w25ll all ",
        ]
        .iter()
        .map(|m| log.find(m).unwrap_or_else(|| panic!("no mark {m}")))
        .collect()
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the eleven per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, and the
    /// `w25ll done` census print naming every counter --
    /// printing strictly after w25-pidfd's own `w25pf done:`
    /// census (source order). `bnd` is the refusal counter; it
    /// is a stage scan like the rest so a real refusal is
    /// countable, never an invisible abort.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ll_ini",
            "let mut w25ll_cre",
            "let mut w25ll_rul",
            "let mut w25ll_inv",
            "let mut w25ll_epm",
            "let mut w25ll_nnp",
            "let mut w25ll_rst",
            "let mut w25ll_rin",
            "let mut w25ll_rou",
            "let mut w25ll_bnd",
            "let mut w25ll_all",
            "contains(\"w25ll ini \")",
            "contains(\"w25ll cre \")",
            "contains(\"w25ll rul \")",
            "contains(\"w25ll inv \")",
            "contains(\"w25ll epm \")",
            "contains(\"w25ll nnp \")",
            "contains(\"w25ll rst \")",
            "contains(\"w25ll rin \")",
            "contains(\"w25ll rou \")",
            "contains(\"w25ll bnd \")",
            "contains(\"w25ll all \")",
            "w25ll done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same eleven scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ll_ini += 1",
            "w25ll_cre += 1",
            "w25ll_rul += 1",
            "w25ll_inv += 1",
            "w25ll_epm += 1",
            "w25ll_nnp += 1",
            "w25ll_rst += 1",
            "w25ll_rin += 1",
            "w25ll_rou += 1",
            "w25ll_bnd += 1",
            "w25ll_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The abort token precedes the stage tag, so
        // `w25ll fail <stage>` can never substring-match a
        // counted `w25ll <stage> ` needle -- the trailing-space
        // needles are the structural guarantee.
        assert!(
            leg.contains("w25ll fail"),
            "fail-token comment/scans expected"
        );
        for stage in [
            "ini ", "cre ", "rul ", "inv ", "epm ", "nnp ", "rst ", "rin ", "rou ", "bnd ", "all ",
        ] {
            assert!(
                !"w25ll fail".contains(&format!("w25ll {stage}")),
                "fail token aliases stage {stage}"
            );
        }
        // This lane's census prints strictly after w25-pidfd's
        // `w25pf done: ini=` line.
        let pf = leg.find("w25pf done: ini=").unwrap();
        let mine = leg.find("w25ll done: ini=").unwrap();
        assert!(pf < mine, "landlock census must print after pidfd's");
    }

    /// The persona carries the Landlock chain the evidence flows
    /// through: CREATE_RULESET_VERSION abi probe -> ruleset mint
    /// with the ABI-capped fs mask at size 8 -> O_PATH grant root
    /// + add_rule PATH_BENEATH (READ_FILE|READ_DIR|EXECUTE) ->
    /// the -EINVAL bounds (size-0 attr + unknown rule type 99) ->
    /// the forked setuid'd child's -EPERM bound over a pipe byte
    /// -> prctl no_new_privs -> restrict_self -> read inside the
    /// /llprobe grant -> -EACCES outside -> aggregate. The x86_64
    /// nrs and errno constants sit in the lane-local door header
    /// over the shared w25-proc-uart door.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_ll_create_ruleset(0, 0, W25_LL_CREATE_VERSION)",
            "w25_ll_create_ruleset(&rattr, 8, 0)",
            "w25_open(\"/llprobe\", W25_O_PATH, 0)",
            "w25_ll_add_rule((int)rfd, W25_LL_RULE_PATH_BENEATH,",
            "w25_ll_create_ruleset(&rattr, 0, 0)",
            "w25_ll_add_rule((int)rfd, 99, &pattr, 0)",
            "w25_pipe(pipes)",
            "w25_fork()",
            "w25_setuid(65534)",
            "w25_ll_restrict_self((int)rfd, 0)",
            "w25_wait4(kid, &st, 0)",
            "w25_prctl(W25_PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0)",
            "w25_open(\"/llprobe/data.txt\", O_RDONLY, 0)",
            "w25_open(\"/dev/null\", O_RDONLY, 0)",
            "ebyte == W25_EPERM",
            "ok_inv = r1 == -W25_EINVAL && r2 == -W25_EINVAL",
            "ok_rou = rou == -W25_EACCES",
            "rc == -W25_ENOSYS || rc == -W25_EOPNOTSUPP ||",
            "rc == -W25_EINVAL",
            "w25ll ini pid=",
            "w25ll cre fd=",
            "w25ll rul rc=",
            "w25ll inv r1=",
            "w25ll epm rc=",
            "w25ll nnp rc=",
            "w25ll rst rc=",
            "w25ll rin fd=",
            "w25ll rou rc=",
            "w25ll bnd rc=",
            "w25ll all cre=",
            "w25ll fail pip",
            "w25ll fail frk",
            "w25ll fail rul",
            "printk",
            "W25_ECHOMASK",
        ] {
            assert!(
                init.contains(needle),
                "w25-landlock-init.c missing {needle}"
            );
        }
        // The epm child never emits on COM1: it reports its
        // -EPERM verdict as one errno byte on the pipe.
        assert!(
            init.contains("NEVER touches COM1"),
            "single-writer guarantee comment missing"
        );
        // Naked-asm _start carries the parity fix (the w25-fd
        // vec=0xd lesson).
        assert!(init.contains("__attribute__((naked)) void _start"));
        assert!(init.contains("andq $-16, %%rsp"));

        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_prctl                  157",
            "W25_SYS_setuid                 105",
            "W25_SYS_landlock_create_ruleset 444",
            "W25_SYS_landlock_add_rule       445",
            "W25_SYS_landlock_restrict_self  446",
            "W25_PR_SET_NO_NEW_PRIVS 38",
            "W25_LL_CREATE_VERSION 1",
            "W25_LL_RULE_PATH_BENEATH 1",
            "W25_LL_FS_MASK_ABI1  0x1fff",
            "W25_LL_FS_MASK_ABI2  0x3fff",
            "W25_LL_FS_MASK_ABI3  0x7fff",
            "W25_LL_FS_MASK_ABI4  0xffff",
            "W25_O_PATH 010000000",
            "W25_EPERM      1",
            "W25_EACCES    13",
            "W25_EINVAL    22",
            "W25_ENOSYS    38",
            "W25_EOPNOTSUPP 95",
            "struct w25_ll_ruleset_attr",
            "struct w25_ll_path_beneath_attr",
            "handled_access_fs",
            "allowed_access",
            "parent_fd",
            "w25_ll_create_ruleset(",
            "w25_ll_add_rule(",
            "w25_ll_restrict_self(",
            "w25_prctl(",
            "w25_setuid(",
            "#include \"w25-proc-uart.h\"",
        ] {
            assert!(
                uart.contains(needle),
                "w25-landlock-uart.h missing {needle}"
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
        ] {
            assert!(shared.contains(needle), "shared door missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "-nostdlib",
            "-static",
            "w25-landlock-init.c",
            "070701",
            "dev/console",
            "dev/null",
            "dev/ttyS0",
            "llprobe/data.txt",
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
    /// fields field-exact: the ruleset minted fd>=0 with an
    /// abi >= 1, add_rule rc 0, both -EINVAL bounds verbatim,
    /// the child's -EPERM bound (rc=-1 byte over the pipe,
    /// xst=0), nnp + restrict rc 0, the in-grant read fd+rd>0,
    /// the out-of-grant open -EACCES verbatim. Zero `w25ll
    /// fail` marks; `bnd` absent (the guest kernel did not
    /// refuse the door).
    #[test]
    fn carrier_log_landlock_proof() {
        let log = read_anchor(CARRIER_LOG);
        for mark in [
            "w25ll ini ",
            "w25ll cre ",
            "w25ll rul ",
            "w25ll inv ",
            "w25ll epm ",
            "w25ll nnp ",
            "w25ll rst ",
            "w25ll rin ",
            "w25ll rou ",
            "w25ll all ",
        ] {
            assert_eq!(find(&log, mark), 1, "mark {mark} not singleton");
        }
        // Causal wire order.
        let offs = order(&log);
        for w in offs.windows(2) {
            assert!(w[0] < w[1], "wire order broken near offset {}", w[0]);
        }
        // ini: /init is pid 1 with ppid 0.
        let ini = line_at(&log, "w25ll ini ");
        assert_eq!(field(ini, "pid="), 1, "ini pid != 1: {ini}");
        assert_eq!(field(ini, "ppid="), 0, "ini ppid != 0: {ini}");
        // cre: the abi probe returned a real ABI (>=1) and the
        // ruleset minted a descriptor.
        let cre = line_at(&log, "w25ll cre ");
        assert!(sfield(cre, "fd=") >= 0, "cre fd negative: {cre}");
        assert!(sfield(cre, "abi=") >= 1, "cre abi < 1: {cre}");
        assert_eq!(field(cre, "ok="), 1, "cre ok != 1: {cre}");
        // rul: add_rule PATH_BENEATH rc 0.
        let rul = line_at(&log, "w25ll rul ");
        assert_eq!(sfield(rul, "rc="), 0, "rul rc != 0: {rul}");
        assert_eq!(field(rul, "ok="), 1, "rul ok != 1: {rul}");
        // inv: both -EINVAL bounds verbatim.
        let inv = line_at(&log, "w25ll inv ");
        assert_eq!(sfield(inv, "r1="), -22, "inv r1 != -EINVAL: {inv}");
        assert_eq!(sfield(inv, "r2="), -22, "inv r2 != -EINVAL: {inv}");
        assert_eq!(field(inv, "ok="), 1, "inv ok != 1: {inv}");
        // epm: the setuid'd child's restrict_self observed
        // -EPERM verbatim (errno byte over the pipe) and exited
        // 0.
        let epm = line_at(&log, "w25ll epm ");
        assert_eq!(sfield(epm, "rc="), -1, "epm rc != -EPERM: {epm}");
        assert_eq!(field(epm, "xst="), 0, "epm xst != 0: {epm}");
        assert_eq!(field(epm, "ok="), 1, "epm ok != 1: {epm}");
        // nnp: PR_SET_NO_NEW_PRIVS rc 0.
        let nnp = line_at(&log, "w25ll nnp ");
        assert_eq!(sfield(nnp, "rc="), 0, "nnp rc != 0: {nnp}");
        assert_eq!(field(nnp, "ok="), 1, "nnp ok != 1: {nnp}");
        // rst: restrict_self enforced rc 0.
        let rst = line_at(&log, "w25ll rst ");
        assert_eq!(sfield(rst, "rc="), 0, "rst rc != 0: {rst}");
        assert_eq!(field(rst, "ok="), 1, "rst ok != 1: {rst}");
        // rin: the in-grant open minted a real fd and read
        // bytes.
        let rin = line_at(&log, "w25ll rin ");
        assert!(sfield(rin, "fd=") >= 0, "rin fd negative: {rin}");
        assert!(sfield(rin, "rd=") > 0, "rin rd <= 0: {rin}");
        assert_eq!(field(rin, "ok="), 1, "rin ok != 1: {rin}");
        // rou: the out-of-grant open answered -EACCES verbatim.
        let rou = line_at(&log, "w25ll rou ");
        assert_eq!(sfield(rou, "rc="), -13, "rou rc != -EACCES: {rou}");
        assert_eq!(field(rou, "ok="), 1, "rou ok != 1: {rou}");
        // all: every stage field is a recorded event, aggregate 1.
        let all = line_at(&log, "w25ll all ");
        for f in [
            "cre=", "rul=", "inv=", "epm=", "nnp=", "rst=", "rin=", "rou=", "ok=",
        ] {
            assert_eq!(field(all, f), 1, "all field {f} != 1: {all}");
        }
        // Zero abort marks; the kernel did not refuse the door.
        assert_eq!(find(&log, "w25ll fail"), 0, "fail mark present");
        assert_eq!(find(&log, "w25ll bnd "), 0, "bound mark present");
    }

    /// The teardown census is honest: every counted stage field
    /// is exactly 1 (each mark landed once), `bnd` is 0 (the
    /// refusal leg never fired), and `all` is 1.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let census = line_at(&log, "w25ll done:");
        assert!(
            census.contains("w25ll done: ini="),
            "census line malformed: {census}"
        );
        for f in [
            "ini=", "cre=", "rul=", "inv=", "epm=", "nnp=", "rst=", "rin=", "rou=", "all=",
        ] {
            assert_eq!(field(census, f), 1, "census {f} != 1: {census}");
        }
        assert_eq!(field(census, "bnd="), 0, "census bnd != 0: {census}");
        // And the raw wire has no duplicated marks behind the
        // counts.
        for mark in [
            "w25ll ini ",
            "w25ll cre ",
            "w25ll rul ",
            "w25ll inv ",
            "w25ll epm ",
            "w25ll nnp ",
            "w25ll rst ",
            "w25ll rin ",
            "w25ll rou ",
            "w25ll all ",
        ] {
            assert_eq!(find(&log, mark), 1, "raw dup {mark}");
        }
    }

    /// The loader stage_span band is re-aimed or held with this
    /// lane's census-arm growth recorded verbatim in the limit
    /// comment chain -- the w25ll prov clause rides the same
    /// mega-line provenance convention as every sibling union
    /// re-aim (agent.ld-linked FEATURED union ELF, readelf
    /// per-segment ceil(filesz/4096) page-span + 16 stack +
    /// DDENV).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("Re-aim (w25-landlock, FEATURED re-measure)"),
            "loader prov chain missing the w25-landlock clause"
        );
    }

    /// The lane doc names the mechanism end to end: the abi
    /// probe + ruleset mint, the PATH_BENEATH grant, the
    /// -EINVAL/-EPERM/-EACCES verbatim bounds, the setuid'd
    /// child's nnp-gate bound, the honest -ENOSYS/-EOPNOTSUPP
    /// bound, the lane-local door header, and the census print.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-landlock",
            "landlock_create_ruleset",
            "landlock_add_rule",
            "landlock_restrict_self",
            "LANDLOCK_RULE_PATH_BENEATH",
            "PR_SET_NO_NEW_PRIVS",
            "no_new_privs",
            "EACCES",
            "EPERM",
            "EINVAL",
            "ENOSYS",
            "w25-landlock-init.c",
            "w25-landlock-uart.h",
            "pack-w25-landlock-initramfs.sh",
            "w25ll done",
            "carrier-release.host-smp1-m768.log",
        ] {
            assert!(doc.contains(needle), "W25_LANDLOCK.md missing {needle}");
        }
        let trk = read_anchor(TRACKER);
        assert!(
            trk.contains("| w25-landlock |"),
            "TRACK-U missing the w25-landlock row"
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
            "w25-landlock/carrier-release.host-smp1-m768.log",
            "iter1_log_sha256=",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Bookkeeping: TRACK-U row, the lib.rs successor_admits x3
    /// (sorted MODS insert, sorted ROWS insert after the w25-ipv6
    /// family block, END decl), .gitignore negations, and
    /// US-ASCII authored surfaces.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_w25_landlock\""),
            "MODS missing r_w25_landlock"
        );
        assert!(
            lib.contains("\"| w25-landlock |\""),
            "ROWS missing | w25-landlock |"
        );
        assert!(
            lib.contains("pub mod r_w25_landlock;"),
            "END decl missing r_w25_landlock"
        );
        // Sorted admits: MODS seats r_w25_landlock after
        // r_w25_ipv6 and before r_w25_memfd_seal; ROWS seats
        // | w25-landlock | after the w25-ipv6 family block
        // (impl + rev + corr) and before | w25-memfd-seal |.
        let mods_after = lib.find("\"r_w25_ipv6\"").unwrap();
        let mods_mine = lib.find("\"r_w25_landlock\"").unwrap();
        let mods_next = lib.find("\"r_w25_memfd_seal\"").unwrap();
        assert!(
            mods_after < mods_mine && mods_mine < mods_next,
            "MODS seat for r_w25_landlock is not sorted"
        );
        let rows_after = lib.find("\"| corr-w25-ipv6 |\"").unwrap();
        let rows_mine = lib.find("\"| w25-landlock |\"").unwrap();
        let rows_next = lib.find("\"| w25-memfd-seal |\"").unwrap();
        assert!(
            rows_after < rows_mine && rows_mine < rows_next,
            "ROWS seat for | w25-landlock | is not sorted"
        );
        // successor_admits carries both new ends.
        assert!(successor_admits("pub mod r_w25_landlock;"));
        assert!(successor_admits("| w25-landlock |"));

        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-landlock/**/*.log",
            "!kernel/logs/w25-landlock/**/*.txt",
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
