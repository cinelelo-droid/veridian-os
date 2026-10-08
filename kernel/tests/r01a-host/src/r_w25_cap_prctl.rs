//! Lane `w25-cap-prctl`: host pins for the guest's
//! POSIX-capabilities + prctl(2) path (capget / capset /
//! prctl) proven end to end as the measured object for the
//! first time. Evidence carried verbatim in
//! `kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.log`.
//!
//! The guest's Linux carrier had never seen a capget/capset/
//! prctl mark anywhere in the tree -- the capability mask
//! read, the capset round-trip, and the comm read-back door
//! were unexercised; w25-acct's kid had already run
//! PR_SET_NAME `w25ackid` (kernel-verified in its acct_v3
//! record) and w25-landlock + w25-seccomp ran
//! PR_SET_NO_NEW_PRIVS, so only the PR_GET_NAME read-back
//! was the novel per-task door. This lane's persona (one
//! static binary
//! packed as a standalone initramfs, -nostdlib, no busybox --
//! the w25 family pack shape) capgets pid 1's live
//! effective/permitted masks through VERSION_3 datap[2]
//! (CAP_CHOWN decoded present in both verbatim from the
//! returned words), capsets the identical masks back to self
//! and verifies a fresh capget byte-identical, takes the
//! honest bounds verbatim (bogus capget version -> -EINVAL
//! with the kernel's version rewrite printed, nonexistent
//! pid -> -ESRCH, PR_CAPBSET_READ on CAP_SYS_BOOT -> 0|1
//! verbatim and on cap 64 -> -EINVAL, out-of-table prctl
//! option 0x7777 -> -EINVAL), does the PR_SET_NAME /
//! PR_GET_NAME byte-identical comm round-trip, and drops +
//! restores the dumpable flag. Every mark emits AFTER its own
//! rc check carrying the rc verbatim; `w25cp bnd` counts the
//! -ENOSYS/-EPERM refusal doors. The leg's new `w25cp done`
//! census counts the fourteen stage markers plus the cnt
//! mark's cg/cs/pc per-door call-ledger fields.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-cap-prctl-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-cap-prctl-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-cap-prctl-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CAP_PRCTL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-cap-prctl.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-cap-prctl/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a `key=<string>` field verbatim (hex words and
    /// names are not u64).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the fifteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25cp done` census print naming every counter --
    /// printing strictly after w25-keyctl's own `w25kc done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25cp_ini",
            "let mut w25cp_get",
            "let mut w25cp_set",
            "let mut w25cp_inv",
            "let mut w25cp_esr",
            "let mut w25cp_snm",
            "let mut w25cp_gnm",
            "let mut w25cp_brd",
            "let mut w25cp_bin",
            "let mut w25cp_dmp",
            "let mut w25cp_bad",
            "let mut w25cp_bnd",
            "let mut w25cp_cls",
            "let mut w25cp_cnt",
            "let mut w25cp_all",
            "let mut w25cp_cg",
            "let mut w25cp_cs",
            "let mut w25cp_pc",
            "contains(\"w25cp ini \")",
            "contains(\"w25cp get \")",
            "contains(\"w25cp set \")",
            "contains(\"w25cp inv \")",
            "contains(\"w25cp esr \")",
            "contains(\"w25cp snm \")",
            "contains(\"w25cp gnm \")",
            "contains(\"w25cp brd \")",
            "contains(\"w25cp bin \")",
            "contains(\"w25cp dmp \")",
            "contains(\"w25cp bad \")",
            "contains(\"w25cp bnd \")",
            "contains(\"w25cp cls \")",
            "contains(\"w25cp cnt \")",
            "contains(\"w25cp all \")",
            "w25cp done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same fifteen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25cp_ini += 1",
            "w25cp_get += 1",
            "w25cp_set += 1",
            "w25cp_inv += 1",
            "w25cp_esr += 1",
            "w25cp_snm += 1",
            "w25cp_gnm += 1",
            "w25cp_brd += 1",
            "w25cp_bin += 1",
            "w25cp_dmp += 1",
            "w25cp_bad += 1",
            "w25cp_bnd += 1",
            "w25cp_cls += 1",
            "w25cp_cnt += 1",
            "w25cp_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "get", "set", "inv", "esr", "snm", "gnm", "brd", "bin", "dmp", "bad", "bnd",
            "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25cp {stage} \") {{"))
                    .count(),
                2,
                "w25cp {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-keyctl's `w25kc done: ini=` line.
        let kc = leg.find("w25kc done: ini=").unwrap();
        let mine = leg.find("w25cp done: ini=").unwrap();
        assert!(kc < mine, "cap-prctl census must print after keyctl's");
        // The dispatch's call-count ledgers: a decimal field
        // parser fed from the `w25cp cnt ` mark at BOTH arm
        // sites, printed on the done line.
        for needle in [
            "fn w25cp_dec_field",
            "w25cp_dec_field(uart.line(n), \"cg=\")",
            "w25cp_dec_field(uart.line(uart.pending()), \"cg=\")",
            "print(\" cg=\");",
            "print(\" cs=\");",
            "print(\" pc=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25cp_cg +=", "w25cp_cs +=", "w25cp_pc +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the capabilities + prctl chain the
    /// evidence flows through: capget VERSION_3 datap[2] of
    /// pid 1 -> capset the identical masks back + re-capget
    /// verify -> bogus-version -EINVAL + version rewrite ->
    /// dead-pid -ESRCH -> PR_SET_NAME -> PR_GET_NAME
    /// byte-identical -> PR_CAPBSET_READ CAP_SYS_BOOT ->
    /// out-of-range cap -> dumpable drop+read-back ->
    /// out-of-table option -EINVAL -> dumpable restore
    /// teardown -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "W25CP_LINUX_CAPABILITY_VERSION_3",
            "W25CP_CAP_U32S",
            "W25CP_CAP_CHOWN",
            "W25CP_CAP_SYS_BOOT",
            "W25CP_NAME",
            "W25CP_BOGUS_OP",
            "W25CP_BOGUS_PID",
            "w25cp_capget(&hdr, dat)",
            "w25cp_capset(&hdr, dat)",
            "w25cp_capget(&hdr, chk)",
            "w25cp_prctl(W25CP_PR_SET_NAME",
            "w25cp_prctl(W25CP_PR_GET_NAME",
            "w25cp_prctl(W25CP_PR_CAPBSET_READ",
            "w25cp_prctl(W25CP_PR_SET_DUMPABLE",
            "w25cp_prctl(W25CP_PR_GET_DUMPABLE",
            "w25cp_prctl(W25CP_BOGUS_OP",
            "w25cp ini pid=",
            "w25cp get rc=",
            "w25cp set src=",
            "w25cp inv rc=",
            "w25cp esr pid=",
            "w25cp snm rc=",
            "w25cp gnm rc=",
            "w25cp brd cap=",
            "w25cp bin cap=",
            "w25cp dmp src=",
            "w25cp bad op=",
            "w25cp bnd rc=",
            "w25cp cls src=",
            "w25cp cnt cg=",
            "w25cp all ini=",
            "w25cp_refused",
            "bound_and_park",
        ] {
            assert!(
                init.contains(needle),
                "w25-cap-prctl-init.c missing {needle}"
            );
        }
        // The measured doors fire the real syscalls the
        // evidence claims: four capget legs (get, set-verify,
        // inv, esr), one capset round-trip, nine prctl doors
        // (snm/gnm/brd/bin/dmp-set/dmp-get/bad/cls-set/cls-get)
        // -- the persona's own ledger counts them.
        assert_eq!(
            init.matches("w25cp_capget(&hdr, ").count(),
            4,
            "expected 4 capget legs (get, set-verify, inv, esr)"
        );
        assert_eq!(
            init.matches("w25cp_capset(&hdr, ").count(),
            1,
            "expected exactly 1 capset leg"
        );
        assert_eq!(
            init.matches("w25cp_prctl(").count(),
            9,
            "expected 9 prctl legs"
        );
        // The persona name it installs is the literal the
        // wire records byte-identical.
        assert!(init.contains("\"w25cpname\""), "comm literal missing");
        // The door header carries the three syscall numbers,
        // the version-3 cap structs, the prctl option numbers,
        // and the errno values the bound legs ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25CP_SYS_capget",
            "125",
            "W25CP_SYS_capset",
            "126",
            "W25CP_SYS_prctl",
            "157",
            "W25CP_LINUX_CAPABILITY_VERSION_3",
            "0x20080522",
            "W25CP_CAP_U32S",
            "W25CP_CAP_CHOWN",
            "W25CP_CAP_SYS_BOOT",
            "W25CP_CAP_LAST",
            "W25CP_PR_GET_DUMPABLE",
            "W25CP_PR_SET_DUMPABLE",
            "W25CP_PR_SET_NAME",
            "W25CP_PR_GET_NAME",
            "W25CP_PR_CAPBSET_READ",
            "W25CP_EPERM",
            "W25CP_ESRCH",
            "W25CP_EINVAL",
            "W25CP_ENOSYS",
            "struct w25cp_cap_hdr",
            "struct w25cp_cap_data",
            "w25cp_capget",
            "w25cp_capset",
            "w25cp_prctl",
        ] {
            assert!(
                uart.contains(needle),
                "w25-cap-prctl-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-cap-prctl-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated capabilities + prctl surface --
    /// capget VERSION_3 of pid 1's live masks + the capset
    /// byte-identical round-trip + the -EINVAL / -ESRCH /
    /// bounding-set honest bounds + the comm set/get +
    /// dumpable mutation + restore -- with the aggregate, the
    /// census, and the wire order asserted.
    #[test]
    fn carrier_log_cap_prctl_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25cp ini pid=",
            "w25cp get rc=",
            "w25cp set src=",
            "w25cp inv rc=",
            "w25cp esr pid=",
            "w25cp snm rc=",
            "w25cp gnm rc=",
            "w25cp brd cap=",
            "w25cp bin cap=",
            "w25cp dmp src=",
            "w25cp bad op=",
            "w25cp cls src=",
            "w25cp cnt cg=",
            "w25cp all ini=",
            "w25cp done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25cp ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // get: capget(VERSION_3, pid 1) returned rc 0 with the
        // live masks printed verbatim; CAP_CHOWN (bit 0)
        // present in effective AND permitted (chw=1 decoded
        // from the returned masks alone -- a pid-1 mask read
        // that never fabricates the bits).
        let get = log
            .lines()
            .find(|l| l.contains("w25cp get rc="))
            .unwrap_or("");
        assert_eq!(sfield(get, "rc="), 0, "capget rc != 0");
        assert_eq!(field(get, "chw="), 1, "CAP_CHOWN absent in eff|perm");
        assert_eq!(field(get, " ok="), 1, "get stage verdict != 1");
        // The printed mask words are hex verbatim.
        assert!(vfield(get, "e=").len() == 8, "e= not a u32 hex word");
        assert!(vfield(get, "p=").len() == 8, "p= not a u32 hex word");
        assert!(
            u32::from_str_radix(vfield(get, "e="), 16).unwrap_or(0) & 1 != 0,
            "CAP_CHOWN absent from the printed effective word"
        );
        // set: the capset round-trip rc 0 + the re-capget
        // verify byte-identical (eq=1 on all six triples).
        let set = log
            .lines()
            .find(|l| l.contains("w25cp set src="))
            .unwrap_or("");
        assert_eq!(sfield(set, "src="), 0, "capset rc != 0");
        assert_eq!(sfield(set, "vrc="), 0, "verify capget rc != 0");
        assert_eq!(field(set, "eq="), 1, "masks not byte-identical");
        assert_eq!(field(set, " ok="), 1, "set stage verdict != 1");
        // inv: the bogus capget version earns -EINVAL verbatim
        // AND the kernel's version rewrite lands in hdr.version
        // (vr=20080522, _LINUX_CAPABILITY_VERSION_3).
        let inv = log
            .lines()
            .find(|l| l.contains("w25cp inv rc="))
            .unwrap_or("");
        assert_eq!(sfield(inv, "rc="), -22, "bogus version != -EINVAL");
        assert_eq!(
            vfield(inv, "vr="),
            "20080522",
            "kernel did not rewrite hdr.version to V3"
        );
        assert_eq!(field(inv, " ok="), 1, "inv stage verdict != 1");
        // esr: the nonexistent pid earns -ESRCH verbatim.
        let esr = log
            .lines()
            .find(|l| l.contains("w25cp esr pid="))
            .unwrap_or("");
        assert_eq!(sfield(esr, "rc="), -3, "dead pid != -ESRCH");
        assert_eq!(field(esr, " ok="), 1, "esr stage verdict != 1");
        // snm: PR_SET_NAME installed the comm rc 0.
        let snm = log
            .lines()
            .find(|l| l.contains("w25cp snm rc="))
            .unwrap_or("");
        assert_eq!(sfield(snm, "rc="), 0, "PR_SET_NAME rc != 0");
        assert_eq!(field(snm, " ok="), 1, "snm stage verdict != 1");
        // gnm: PR_GET_NAME read it back rc 0 byte-identical to
        // "w25cpname" (txt= prints the observed buffer
        // verbatim; eq=1 is the 10-byte compare incl NUL).
        let gnm = log
            .lines()
            .find(|l| l.contains("w25cp gnm rc="))
            .unwrap_or("");
        assert_eq!(sfield(gnm, "rc="), 0, "PR_GET_NAME rc != 0");
        assert_eq!(field(gnm, "eq="), 1, "comm not byte-identical");
        assert_eq!(vfield(gnm, "txt="), "w25cpname", "comm verbatim wrong");
        assert_eq!(field(gnm, " ok="), 1, "gnm stage verdict != 1");
        // brd: PR_CAPBSET_READ on CAP_SYS_BOOT answers 0|1
        // verbatim (cap 22 printed).
        let brd = log
            .lines()
            .find(|l| l.contains("w25cp brd cap="))
            .unwrap_or("");
        assert_eq!(field(brd, "cap="), 22, "brd not aimed at CAP_SYS_BOOT");
        assert!(
            sfield(brd, "rc=") == 0 || sfield(brd, "rc=") == 1,
            "CAPBSET_READ rc not 0|1"
        );
        assert_eq!(field(brd, " ok="), 1, "brd stage verdict != 1");
        // bin: cap 64 is out of range -> -EINVAL verbatim.
        let bin = log
            .lines()
            .find(|l| l.contains("w25cp bin cap="))
            .unwrap_or("");
        assert_eq!(field(bin, "cap="), 64, "bin not aimed at cap 64");
        assert_eq!(sfield(bin, "rc="), -22, "out-of-range cap != -EINVAL");
        assert_eq!(field(bin, " ok="), 1, "bin stage verdict != 1");
        // dmp: PR_SET_DUMPABLE 0 -> rc 0, PR_GET_DUMPABLE
        // reads the mutation back v=0.
        let dmp = log
            .lines()
            .find(|l| l.contains("w25cp dmp src="))
            .unwrap_or("");
        assert_eq!(sfield(dmp, "src="), 0, "SET_DUMPABLE rc != 0");
        assert_eq!(sfield(dmp, "v="), 0, "GET_DUMPABLE v != 0");
        assert_eq!(field(dmp, " ok="), 1, "dmp stage verdict != 1");
        // bad: prctl option 0x7777 earns -EINVAL verbatim.
        let bad = log
            .lines()
            .find(|l| l.contains("w25cp bad op="))
            .unwrap_or("");
        assert_eq!(vfield(bad, "op="), "00007777", "bad not aimed at 0x7777");
        assert_eq!(sfield(bad, "rc="), -22, "bogus option != -EINVAL");
        assert_eq!(field(bad, " ok="), 1, "bad stage verdict != 1");
        // cls: the dumpable restore src=0 v=1 -- the task
        // attributes end as they were found.
        let cls = log
            .lines()
            .find(|l| l.contains("w25cp cls src="))
            .unwrap_or("");
        assert_eq!(sfield(cls, "src="), 0, "restore rc != 0");
        assert_eq!(sfield(cls, "v="), 1, "dumpable not restored to 1");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 4 capget doors (get, the
        // set-verify, inv, esr), 1 capset, 9 prctl doors.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25cp cnt cg="))
            .unwrap_or("");
        assert_eq!(field(cnt, "cg="), 4, "cnt cg ledger != 4");
        assert_eq!(field(cnt, "cs="), 1, "cnt cs ledger != 1");
        assert_eq!(field(cnt, "pc="), 9, "cnt pc ledger != 9");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25cp all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "get=", "set=", "inv=", "esr=", "snm=", "gnm=", "brd=", "bin=", "dmp=", "bad=",
            "cls=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < get < set < inv < esr < snm < gnm < brd < bin
        // < dmp < bad < cls < cnt < all < census.
        let ini = log.find("w25cp ini pid=").unwrap();
        let getp = log.find("w25cp get rc=").unwrap();
        let setp = log.find("w25cp set src=").unwrap();
        let invp = log.find("w25cp inv rc=").unwrap();
        let esrp = log.find("w25cp esr pid=").unwrap();
        let snmp = log.find("w25cp snm rc=").unwrap();
        let gnmp = log.find("w25cp gnm rc=").unwrap();
        let brdp = log.find("w25cp brd cap=").unwrap();
        let binp = log.find("w25cp bin cap=").unwrap();
        let dmpp = log.find("w25cp dmp src=").unwrap();
        let badp = log.find("w25cp bad op=").unwrap();
        let clsp = log.find("w25cp cls src=").unwrap();
        let cntp = log.find("w25cp cnt cg=").unwrap();
        let al = log.find("w25cp all ini=").unwrap();
        let cen = log.find("w25cp done: ini=").unwrap();
        assert!(
            ini < getp
                && getp < setp
                && setp < invp
                && invp < esrp
                && esrp < snmp
                && snmp < gnmp
                && gnmp < brdp
                && brdp < binp
                && binp < dmpp
                && dmpp < badp
                && badp < clsp
                && clsp < cntp
                && cntp < al
                && al < cen,
            "cap-prctl chain wire order wrong"
        );
    }

    /// The `w25cp done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire, zero refusal doors fired. A stubbed
    /// leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25cp done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "get=", "set=", "inv=", "esr=", "snm=", "gnm=", "brd=", "bin=", "dmp=", "bad=",
            "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // bnd is the -ENOSYS/-EPERM refusal-door count: zero
        // on a healthy run -- the honest bound doors were all
        // answered, none refused.
        assert_eq!(field(line, "bnd="), 0, "census bnd != 0");
        // The cg/cs/pc ledgers the done line binds are the
        // persona's verbatim cnt-mark fields: 4 capget doors,
        // 1 capset door, 9 prctl doors.
        assert_eq!(field(line, "cg="), 4, "census cg != 4");
        assert_eq!(field(line, "cs="), 1, "census cs != 1");
        assert_eq!(field(line, "pc="), 9, "census pc != 9");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25cp ini ",
            "w25cp get ",
            "w25cp set ",
            "w25cp inv ",
            "w25cp esr ",
            "w25cp snm ",
            "w25cp gnm ",
            "w25cp brd ",
            "w25cp bin ",
            "w25cp dmp ",
            "w25cp bad ",
            "w25cp cls ",
            "w25cp cnt ",
            "w25cp all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the fifteen
    /// w25cp arms + the cg/cs/pc ledger parses + `w25cp done`
    /// print grew the first LOAD one page over the merged
    /// keyctl union tip; the lane's provenance entry records
    /// the measure verbatim in the loader's own chain. The
    /// armed literal binds the FUSED union re-measure on top
    /// of the w25-mount-api union (unioned onto 289eb8c21):
    /// the w25cp arms grew the first LOAD one more page
    /// (130 -> 131), demand 174, band 3888..4062.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        // Re-aim (sweep-ext-virtq): the w25-xattr union appended its
        // clause and bumped the armed literal 4062 -> 4063.
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-cap-prctl"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1655): limit: 4063->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("157 PT_LOAD pages (131+15+11) = demand 174"),
            "fused union re-measure clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-cap-prctl",
            "capget",
            "capset",
            "prctl",
            "EINVAL",
            "ESRCH",
            "CAP_SYS_BOOT",
            "w25cp all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-cap-prctl",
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
        assert!(tracker.contains("| w25-cap-prctl |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_cap_prctl\"",
            "\"| w25-cap-prctl |\"",
            "pub mod r_w25_cap_prctl;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-cap-prctl/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_cap_prctl.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_cap_prctl;"));
        assert!(successor_admits("| w25-cap-prctl |"));
    }
}
