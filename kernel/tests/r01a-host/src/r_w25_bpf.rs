//! Lane `w25-bpf`: host pins for the guest's bpf(2)
//! object door proven end to end as the measured object
//! for the first time -- TRACK-U checked: bpf (nr 321) was
//! never called anywhere in the guest corpus (the only
//! other BPF door in the corpus is w25-seccomp's cBPF
//! seccomp nr 317 install -- a different door entirely) --
//! inside the guest's own Linux kernel under the carrier.
//! Evidence carried verbatim in
//! `kernel/logs/w25-bpf/carrier-release.host-smp1-m768.log`.
//!
//! This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically:
//! the identity probe first (ini), then the ARRAY map
//! roundtrip (arr: create + update + exact lookup
//! readback), the array slot semantics (ams: unwritten
//! slot reads rc 0 zeros -- arrays pre-instantiate; an
//! out-of-range key refuses -ENOENT; DELETE_ELEM on an
//! array refuses -EINVAL), the array GET_NEXT_KEY walk
//! (agn: NULL -> slot 0, k0 -> slot 1, last index ->
//! -ENOENT, out-of-range key wraps to slot 0), the HASH
//! map roundtrip + delete + absent-lookup -ENOENT (hsh),
//! the hash bounds (hfl: over-max_entries -E2BIG,
//! BPF_NOEXIST on a live key -EEXIST, delete-absent
//! -ENOENT), the bpffs pin leg (pin: mount + OBJ_PIN +
//! OBJ_GET hands back a second fd that reads the SAME
//! object's value), the pin-path refusals (pnf: missing
//! path -ENOENT, double pin -EEXIST), the two clean
//! PROG_LOADs (pld), the verifier refusals (prf: bad
//! opcode and out-of-range jump both -EINVAL),
//! PROG_TEST_RUN proving the programs execute (run:
//! retval 42 vs 0 separates them; -EINVAL on a map fd),
//! the call-shape refusals (rfc: unknown cmd -EINVAL,
//! NULL uattr -EFAULT, oversize attr -E2BIG), the map-arg
//! refusals (rfm: bad map_type / key_size 0 / max_entries
//! 0 / bogus flags all -EINVAL, bad fd -EBADF), the
//! teardown (cls), the cnt ledger (bp/cl call counts), and
//! the all aggregate. Every mark emits AFTER its own rc
//! check carrying the rc verbatim. The leg's new
//! `w25bp done` census counts the sixteen stage markers
//! plus the cnt mark's per-call ledger fields.
//!
//! Privilege note: pid 1 runs the door set privileged --
//! the host's unprivileged_bpf_disabled=2 refusal
//! (-EPERM) is probed host-side only
//! (kernel/logs/w25-bpf/host-probe.log) and honestly
//! scoped out of the guest chain.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes
//! except the loader.rs comment clause; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-bpf-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-bpf-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PT_H: &str = "tools/linux-guest/src/w25-pt-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-bpf-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_BPF.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-bpf.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-bpf/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// NOTE: the ledger needles ride a leading space -- bare
    /// `bp=`/`cl=` are prefix/suffix-collidable inside the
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
    /// signed values like rc=-2 / rc=-22).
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
    /// present at tip: the sixteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, the
    /// dec_field ledger parses, and the `w25bp done` census
    /// print naming every counter -- printing strictly after
    /// w25-mincore's own `w25mc done:` census (source order).
    /// Re-aim (corr-w25-bpf): the F-1 heal ported the 18
    /// counters to fn-scoped `static AtomicU64`s (w25pe
    /// convention, zero frame cost); the decl + increment
    /// needles bind the static/fetch_add form.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "static W25BP_INI: AtomicU64",
            "static W25BP_ARR: AtomicU64",
            "static W25BP_AMS: AtomicU64",
            "static W25BP_AGN: AtomicU64",
            "static W25BP_HSH: AtomicU64",
            "static W25BP_HFL: AtomicU64",
            "static W25BP_PIN: AtomicU64",
            "static W25BP_PNF: AtomicU64",
            "static W25BP_PLD: AtomicU64",
            "static W25BP_PRF: AtomicU64",
            "static W25BP_RUN: AtomicU64",
            "static W25BP_RFC: AtomicU64",
            "static W25BP_RFM: AtomicU64",
            "static W25BP_CLS: AtomicU64",
            "static W25BP_CNT: AtomicU64",
            "static W25BP_ALL: AtomicU64",
            "static W25BP_BP: AtomicU64",
            "static W25BP_CL: AtomicU64",
            "contains(\"w25bp ini \")",
            "contains(\"w25bp arr \")",
            "contains(\"w25bp ams \")",
            "contains(\"w25bp agn \")",
            "contains(\"w25bp hsh \")",
            "contains(\"w25bp hfl \")",
            "contains(\"w25bp pin \")",
            "contains(\"w25bp pnf \")",
            "contains(\"w25bp pld \")",
            "contains(\"w25bp prf \")",
            "contains(\"w25bp run \")",
            "contains(\"w25bp rfc \")",
            "contains(\"w25bp rfm \")",
            "contains(\"w25bp cls \")",
            "contains(\"w25bp cnt \")",
            "contains(\"w25bp all \")",
            "w25bp done: ini=",
            "fn w25bp_dec_field",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same sixteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "W25BP_INI.fetch_add(1, Ordering::Relaxed)",
            "W25BP_ARR.fetch_add(1, Ordering::Relaxed)",
            "W25BP_AMS.fetch_add(1, Ordering::Relaxed)",
            "W25BP_AGN.fetch_add(1, Ordering::Relaxed)",
            "W25BP_HSH.fetch_add(1, Ordering::Relaxed)",
            "W25BP_HFL.fetch_add(1, Ordering::Relaxed)",
            "W25BP_PIN.fetch_add(1, Ordering::Relaxed)",
            "W25BP_PNF.fetch_add(1, Ordering::Relaxed)",
            "W25BP_PLD.fetch_add(1, Ordering::Relaxed)",
            "W25BP_PRF.fetch_add(1, Ordering::Relaxed)",
            "W25BP_RUN.fetch_add(1, Ordering::Relaxed)",
            "W25BP_RFC.fetch_add(1, Ordering::Relaxed)",
            "W25BP_RFM.fetch_add(1, Ordering::Relaxed)",
            "W25BP_CLS.fetch_add(1, Ordering::Relaxed)",
            "W25BP_CNT.fetch_add(1, Ordering::Relaxed)",
            "W25BP_ALL.fetch_add(1, Ordering::Relaxed)",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "arr", "ams", "agn", "hsh", "hfl", "pin", "pnf", "pld", "prf", "run", "rfc",
            "rfm", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25bp {stage} \") {{"))
                    .count(),
                2,
                "w25bp {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-mincore's `w25mc done: ini=` line -- the prior
        // sibling census on this tree.
        let prior = leg.find("w25mc done: ini=").unwrap();
        let mine = leg.find("w25bp done: ini=").unwrap();
        assert!(prior < mine, "bpf census must print after mc's");
        // The cnt mark's per-call ledger fields dec_field'd at
        // BOTH arm sites and printed on the done line; the
        // needles ride a leading space -- bare `bp=`/`cl=`
        // would suffix-collide with stage fields on the cnt
        // line itself.
        for needle in [
            "w25bp_dec_field(uart.line(n), \" bp=\")",
            "w25bp_dec_field(uart.line(n), \" cl=\")",
            "w25bp_dec_field(uart.line(uart.pending()), \" bp=\")",
            "w25bp_dec_field(uart.line(uart.pending()), \" cl=\")",
            "print(\" bp=\");",
            "print(\" cl=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["W25BP_BP.fetch_add(", "W25BP_CL.fetch_add("] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the bpf(2) chain the evidence
    /// flows through: the identity probe, the ARRAY map
    /// roundtrip, the array slot semantics + getnext walk,
    /// the HASH roundtrip + bounds, the bpffs pin leg, the
    /// pin-path refusals, the prog loads, the verifier
    /// refusals, TEST_RUN execution proof, the call-shape
    /// and map-arg refusal taxonomy, the teardown, the
    /// ledger, the aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25bp ini pid=",
            "w25bp arr fd=",
            "w25bp ams l5=",
            "w25bp agn n0=",
            "w25bp hsh fd=",
            "w25bp hfl u0=",
            "w25bp pin m=",
            "w25bp pnf g=",
            "w25bp pld a=",
            "w25bp prf b=",
            "w25bp run a=",
            "w25bp rfc c=",
            "w25bp rfm t=",
            "w25bp cls u=",
            "w25bp cnt bp=",
            "w25bp all ini=",
            "w25bp fail ",
            "w25xz printk-mute rc=",
            "w25xz echo-off",
            "w25xz mounts=",
        ] {
            assert!(init.contains(needle), "w25-bpf-init.c missing {needle}");
        }
        // The measured door fires the real syscall the
        // evidence claims: forty-one bpf() door call sites,
        // each accounting itself into the persona's cnt
        // ledger, plus five close sites on the teardown.
        assert_eq!(
            init.matches("n_bp++").count(),
            41,
            "expected 41 bpf() door call sites"
        );
        assert_eq!(
            init.matches("n_cl++").count(),
            5,
            "expected 5 close call sites"
        );
        // The lane-local door header carries the syscall
        // numbers, the cmd/map/prog constants, the errno
        // magnitudes, the attr union, the insn builders, the
        // unlinkat door, and the signed printer.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25BP_SYS_bpf       321",
            "W25BP_SYS_unlinkat  263",
            "W25BP_MAP_CREATE       0",
            "W25BP_MAP_LOOKUP_ELEM  1",
            "W25BP_MAP_UPDATE_ELEM  2",
            "W25BP_MAP_DELETE_ELEM  3",
            "W25BP_MAP_GET_NEXT_KEY 4",
            "W25BP_PROG_LOAD        5",
            "W25BP_OBJ_PIN          6",
            "W25BP_OBJ_GET          7",
            "W25BP_PROG_TEST_RUN    10",
            "W25BP_MAP_TYPE_HASH   1",
            "W25BP_MAP_TYPE_ARRAY  2",
            "W25BP_PROG_SOCKET_FILTER 1",
            "W25BP_EPERM   1",
            "W25BP_ENOENT  2",
            "W25BP_E2BIG   7",
            "W25BP_EBADF   9",
            "W25BP_EFAULT  14",
            "W25BP_EEXIST  17",
            "W25BP_EINVAL  22",
            "w25bp_bpf",
            "w25bp_i64",
            "w25-pt-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-bpf-uart.h missing {needle}");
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
        // The map layer the shared doors stand on.
        let pt = read_anchor(PT_H);
        for needle in [
            "W25_PROT_READ  1",
            "W25_PROT_WRITE 2",
            "w25_mmap",
            "w25_munmap",
        ] {
            assert!(pt.contains(needle), "w25-pt-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-bpf-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/ttyS0",
            "w25-bpf-uart.h",
            "bpffs",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated bpf(2) surface -- the ARRAY
    /// map lifecycle + slot semantics + getnext walk, the
    /// HASH map lifecycle + bounds, the bpffs pin/get
    /// second-fd object identity, the prog loads, the
    /// verifier refusals, the TEST_RUN execution proof, the
    /// call-shape + map-arg refusal taxonomy, the teardown,
    /// the call ledger, the aggregate, the census, and the
    /// wire order asserted.
    #[test]
    fn carrier_log_bpf_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25bp ini pid=",
            "w25bp arr fd=",
            "w25bp ams l5=",
            "w25bp agn n0=",
            "w25bp hsh fd=",
            "w25bp hfl u0=",
            "w25bp pin m=",
            "w25bp pnf g=",
            "w25bp pld a=",
            "w25bp prf b=",
            "w25bp run a=",
            "w25bp rfc c=",
            "w25bp rfm t=",
            "w25bp cls u=",
            "w25bp cnt bp=",
            "w25bp all ini=",
            "w25bp done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25bp ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // arr: the ARRAY map roundtrip -- create hands back a
        // real fd, update 0, lookup 0, the read-back equals
        // the stored 0x1122334455667788.
        let arr = log
            .lines()
            .find(|l| l.contains("w25bp arr fd="))
            .unwrap_or("");
        assert!(sfield(arr, "fd=") >= 0, "arr create failed");
        assert_eq!(sfield(arr, " u="), 0, "arr update != 0");
        assert_eq!(sfield(arr, " l="), 0, "arr lookup != 0");
        assert!(
            arr.contains("v=1122334455667788"),
            "arr read-back != stored value"
        );
        assert_eq!(field(arr, " ok="), 1, "arr stage verdict != 1");
        // ams: array slot semantics -- unwritten k5 reads 0
        // zeros, k16 out of range -> -ENOENT, delete ->
        // -EINVAL.
        let ams = log
            .lines()
            .find(|l| l.contains("w25bp ams l5="))
            .unwrap_or("");
        assert_eq!(sfield(ams, "l5="), 0, "ams unwritten lookup != 0");
        assert!(
            ams.contains("v5=0000000000000000"),
            "ams unwritten slot nonzero"
        );
        assert_eq!(sfield(ams, " l16="), -2, "ams range != -ENOENT");
        assert_eq!(sfield(ams, " d="), -22, "ams delete != -EINVAL");
        assert_eq!(field(ams, " ok="), 1, "ams stage verdict != 1");
        // agn: the array getnext walk -- NULL->0, k0->1,
        // last index -> -ENOENT, out-of-range wraps to 0.
        let agn = log
            .lines()
            .find(|l| l.contains("w25bp agn n0="))
            .unwrap_or("");
        assert!(agn.contains("n0=0/0"), "agn NULL key != rc 0 nk 0");
        assert!(agn.contains("n1=0/1"), "agn k0 != rc 0 nk 1");
        assert_eq!(sfield(agn, " n15="), -2, "agn last != -ENOENT");
        assert!(agn.contains("n16=0/0"), "agn range-wrap != rc 0 nk 0");
        assert_eq!(field(agn, " ok="), 1, "agn stage verdict != 1");
        // hsh: the HASH roundtrip -- update + lookup exact,
        // getnext NULL -> live key 0, delete 0, second
        // lookup -ENOENT.
        let hsh = log
            .lines()
            .find(|l| l.contains("w25bp hsh fd="))
            .unwrap_or("");
        assert!(sfield(hsh, "fd=") >= 0, "hsh create failed");
        assert_eq!(sfield(hsh, " u="), 0, "hsh update != 0");
        assert_eq!(sfield(hsh, " l="), 0, "hsh lookup != 0");
        assert!(
            hsh.contains("v=aabbccddeeff0011"),
            "hsh read-back != stored value"
        );
        assert!(hsh.contains("n=0/0"), "hsh getnext != rc 0 nk 0");
        assert_eq!(sfield(hsh, " d="), 0, "hsh delete != 0");
        assert_eq!(sfield(hsh, " l2="), -2, "hsh absent != -ENOENT");
        assert_eq!(field(hsh, " ok="), 1, "hsh stage verdict != 1");
        // hfl: hash bounds -- fills land, over-max -E2BIG,
        // NOEXIST on live -EEXIST, delete-absent -ENOENT.
        let hfl = log
            .lines()
            .find(|l| l.contains("w25bp hfl u0="))
            .unwrap_or("");
        assert_eq!(sfield(hfl, "u0="), 0, "hfl fill k0 != 0");
        assert_eq!(sfield(hfl, " u1="), 0, "hfl fill k1 != 0");
        assert_eq!(sfield(hfl, " u2="), -7, "hfl over-max != -E2BIG");
        assert_eq!(sfield(hfl, " unx="), -17, "hfl noexist != -EEXIST");
        assert_eq!(sfield(hfl, " d2="), -2, "hfl absent != -ENOENT");
        assert_eq!(field(hfl, " ok="), 1, "hfl stage verdict != 1");
        // pin: bpffs mount + OBJ_PIN + OBJ_GET -- the gotten
        // fd reads the SAME object's stored value.
        let pin = log
            .lines()
            .find(|l| l.contains("w25bp pin m="))
            .unwrap_or("");
        assert_eq!(sfield(pin, "m="), 0, "pin mount != 0");
        assert_eq!(sfield(pin, " p="), 0, "pin OBJ_PIN != 0");
        assert!(sfield(pin, " g=") >= 0, "pin OBJ_GET failed");
        assert_eq!(sfield(pin, " l="), 0, "pin gotten lookup != 0");
        assert!(
            pin.contains("v=1122334455667788"),
            "pin gotten fd != same object"
        );
        assert_eq!(field(pin, " ok="), 1, "pin stage verdict != 1");
        // pnf: missing path -ENOENT, double pin -EEXIST.
        let pnf = log
            .lines()
            .find(|l| l.contains("w25bp pnf g="))
            .unwrap_or("");
        assert_eq!(sfield(pnf, "g="), -2, "pnf missing != -ENOENT");
        assert_eq!(sfield(pnf, " p="), -17, "pnf double != -EEXIST");
        assert_eq!(field(pnf, " ok="), 1, "pnf stage verdict != 1");
        // pld: both clean programs verify and load.
        let pld = log
            .lines()
            .find(|l| l.contains("w25bp pld a="))
            .unwrap_or("");
        assert!(sfield(pld, "a=") >= 0, "pld accept failed");
        assert!(sfield(pld, " d=") >= 0, "pld drop failed");
        assert_eq!(field(pld, " ok="), 1, "pld stage verdict != 1");
        // prf: bad opcode + bad jump both -EINVAL.
        let prf = log
            .lines()
            .find(|l| l.contains("w25bp prf b="))
            .unwrap_or("");
        assert_eq!(sfield(prf, "b="), -22, "prf bad opcode != -EINVAL");
        assert_eq!(sfield(prf, " j="), -22, "prf bad jump != -EINVAL");
        assert_eq!(field(prf, " ok="), 1, "prf stage verdict != 1");
        // run: TEST_RUN executes -- retval 42 vs 0
        // separates the loaded programs; a map fd refuses
        // -EINVAL.
        let run = log
            .lines()
            .find(|l| l.contains("w25bp run a="))
            .unwrap_or("");
        assert!(run.contains("a=0/42"), "run accept != rc 0 rv 42");
        assert!(run.contains("d=0/0"), "run drop != rc 0 rv 0");
        assert_eq!(sfield(run, " m="), -22, "run mapfd != -EINVAL");
        assert_eq!(field(run, " ok="), 1, "run stage verdict != 1");
        // rfc: unknown cmd -EINVAL, NULL uattr -EFAULT,
        // oversize attr -E2BIG.
        let rfc = log
            .lines()
            .find(|l| l.contains("w25bp rfc c="))
            .unwrap_or("");
        assert_eq!(sfield(rfc, "c="), -22, "rfc bad cmd != -EINVAL");
        assert_eq!(sfield(rfc, " n="), -14, "rfc null attr != -EFAULT");
        assert_eq!(sfield(rfc, " s="), -7, "rfc oversize != -E2BIG");
        assert_eq!(field(rfc, " ok="), 1, "rfc stage verdict != 1");
        // rfm: bad map_type / key_size 0 / max_entries 0 /
        // bogus flags all -EINVAL; bad fd -EBADF.
        let rfm = log
            .lines()
            .find(|l| l.contains("w25bp rfm t="))
            .unwrap_or("");
        assert_eq!(sfield(rfm, "t="), -22, "rfm map_type != -EINVAL");
        assert_eq!(sfield(rfm, " k="), -22, "rfm key0 != -EINVAL");
        assert_eq!(sfield(rfm, " m="), -22, "rfm max0 != -EINVAL");
        assert_eq!(sfield(rfm, " f="), -22, "rfm flags != -EINVAL");
        assert_eq!(sfield(rfm, " d="), -9, "rfm bad fd != -EBADF");
        assert_eq!(field(rfm, " ok="), 1, "rfm stage verdict != 1");
        // cls: teardown -- five closes + the pin unlinkat =
        // 6 done ops.
        let cls = log
            .lines()
            .find(|l| l.contains("w25bp cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 6, "teardown ops != 6");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 41 bpf() calls, 5 closes.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25bp cnt bp="))
            .unwrap_or("");
        assert_eq!(field(cnt, "bp="), 41, "cnt bp ledger != 41");
        assert_eq!(field(cnt, "cl="), 5, "cnt cl ledger != 5");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25bp all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "arr=", "ams=", "agn=", "hsh=", "hfl=", "pin=", "pnf=", "pld=", "prf=", "run=",
            "rfc=", "rfm=", "cls=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < arr < ams < agn < hsh < hfl < pin < pnf < pld
        // < prf < run < rfc < rfm < cls < cnt < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25bp ini pid=",
            "w25bp arr fd=",
            "w25bp ams l5=",
            "w25bp agn n0=",
            "w25bp hsh fd=",
            "w25bp hfl u0=",
            "w25bp pin m=",
            "w25bp pnf g=",
            "w25bp pld a=",
            "w25bp prf b=",
            "w25bp run a=",
            "w25bp rfc c=",
            "w25bp rfm t=",
            "w25bp cls u=",
            "w25bp cnt bp=",
            "w25bp all ini=",
            "w25bp done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25bp done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire. A stubbed leg would zero its
    /// field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25bp done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "arr=", "ams=", "agn=", "hsh=", "hfl=", "pin=", "pnf=", "pld=", "prf=", "run=",
            "rfc=", "rfm=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The ledgers the done line binds are the persona's
        // verbatim cnt-mark fields: 41 bpf() calls, 5
        // closes. The needles ride a leading space -- bare
        // `bp=`/`cl=` would suffix-collide on this line.
        assert_eq!(field(line, " bp="), 41, "census bp != 41");
        assert_eq!(field(line, " cl="), 5, "census cl != 5");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25bp ini ",
            "w25bp arr ",
            "w25bp ams ",
            "w25bp agn ",
            "w25bp hsh ",
            "w25bp hfl ",
            "w25bp pin ",
            "w25bp pnf ",
            "w25bp pld ",
            "w25bp prf ",
            "w25bp run ",
            "w25bp rfc ",
            "w25bp rfm ",
            "w25bp cls ",
            "w25bp cnt ",
            "w25bp all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms
    /// were due: re-measured on the FEATURED union ELF
    /// (agent.ld-linked, readelf per-segment ceil page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the thirty-two w25bp arms + the bp/cl ledger parses
    /// + `w25bp done` print + the dec_field helper grew the
    /// union ELF's first LOAD two pages (155 -> 157); the
    /// lane's provenance entry records the measure verbatim
    /// in the loader's own chain. The armed literal binds
    /// the re-measure.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator, w25-bpf union): the lane armed
        // `limit: 4090` against its own tip; the merged tree's
        // union ELF re-measure gives demand 202 <= HEAD's armed
        // 4091, so the band HELD -- needle re-anchored to the
        // armed literal, the lane's measure clause/sha kept
        // verbatim in the chain.
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-bpf"]
        /* Re-aim (integrator, ext-cfgspace fence): armed superseded 4091 -> 4096 */
        {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
        assert!(
            loader.contains("185 PT_LOAD pages (157+17+11) = demand 202"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("583f0900ddd7f3d63d7a316652e6c4fee3742d529e09feb41ccffc36303c6bb6"),
            "union ELF sha missing"
        );
        assert!(
            loader.contains("PT_LOAD pages ("),
            "union re-measure page-span clause missing"
        );
        assert!(
            loader.contains("w25bp census arms"),
            "union re-measure lane clause missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-bpf",
            "bpf",
            "ENOENT",
            "EINVAL",
            "E2BIG",
            "TEST_RUN",
            "w25bp all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-bpf", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-bpf |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in ["\"r_w25_bpf\"", "\"| w25-bpf |\"", "pub mod r_w25_bpf;"] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-bpf/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_bpf.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_bpf;"));
        assert!(successor_admits("| w25-bpf |"));
    }
}
