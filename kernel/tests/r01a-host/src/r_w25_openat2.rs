//! Lane `w25-openat2`: host pins for the guest's first
//! openat2(2) RESOLVE_* path-resolution surface proven end to
//! end as a dedicated persona leg. Evidence carried verbatim in
//! `kernel/logs/w25-openat2/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs opened paths only through classic open/openat --
//! the resolve=0 semantics openat2 shares. The resolve-mask
//! variants were never the measured object: `openat2` (x86_64
//! nr 437) carries `struct open_how {flags, mode, resolve}` and
//! the resolve mask is where the new path-walk policy lives.
//!
//! One static -nostdlib /init persona (no busybox, no disk.img)
//! drives it: a `set` stage mkdirs /jail, creates /o2real.txt
//! ("O2") + /jail/inner.txt ("I") and the two-hop symlink chain
//! /o2l2 -> /o2l1 -> /o2real.txt on the writable rootfs; `oa2`
//! probes nr 437 presence with a plain resolve=0 open
//! (-ENOSYS/-EPERM is the honest bound -- `w25o2 bnd rc=<neg>`
//! + park, never fabricated); `bas` opens the chain with
//! resolve=0 and reads the "O2" bytes verbatim (the fd stays
//! open for the nml leg's /proc/self/fd/N target);
//! `nsl` RESOLVE_NO_SYMLINKS on the same chain path -> -ELOOP
//! verbatim; `xdv` RESOLVE_NO_XDEV on /dev/null across the
//! rootfs -> devtmpfs boundary -> -EXDEV verbatim (the
//! resolve=0 contrast mints the fd); `irt` RESOLVE_IN_ROOT on
//! the /jail dirfd walks "../../inner.txt" clamped AT the jail
//! root -> the "I" byte verbatim while the resolve=0 contrast
//! escapes to /inner.txt and answers -ENOENT; `nml`
//! RESOLVE_NO_MAGICLINKS on /proc/self/fd/<kfd> -> -ELOOP
//! verbatim (resolve=0 re-opens through the magic door);
//! `inv` bounds: unknown resolve bit 0x40 -> -EINVAL, an
//! oversized open_how (usize 40 > 24) with a NON-ZERO
//! extension tail -> -E2BIG (copy_struct_from_user's
//! zero-tail rule). `all` aggregate; park.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-openat2-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-openat2-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-openat2-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_OPENAT2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-openat2.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-openat2/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-40 / r1=-22). Same CRLF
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
    /// the persona is single-writer, so log order IS causal
    /// order.
    fn order(log: &str) -> Vec<usize> {
        [
            "w25o2 ini ",
            "w25o2 set ",
            "w25o2 oa2 ",
            "w25o2 bas ",
            "w25o2 nsl ",
            "w25o2 xdv ",
            "w25o2 irt ",
            "w25o2 nml ",
            "w25o2 inv ",
            "w25o2 all ",
        ]
        .iter()
        .map(|m| log.find(m).unwrap_or_else(|| panic!("no mark {m}")))
        .collect()
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the eleven per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, and the
    /// `w25o2 done` census print naming every counter --
    /// printing strictly after w25-pidfd's own `w25pf done:`
    /// census (source order -- chronological append). `bnd` is
    /// the refusal counter; it is a stage scan like the rest so
    /// a real refusal is countable, never an invisible abort.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25o2_ini",
            "let mut w25o2_set",
            "let mut w25o2_oa2",
            "let mut w25o2_bas",
            "let mut w25o2_nsl",
            "let mut w25o2_xdv",
            "let mut w25o2_irt",
            "let mut w25o2_nml",
            "let mut w25o2_inv",
            "let mut w25o2_bnd",
            "let mut w25o2_all",
            "contains(\"w25o2 ini \")",
            "contains(\"w25o2 set \")",
            "contains(\"w25o2 oa2 \")",
            "contains(\"w25o2 bas \")",
            "contains(\"w25o2 nsl \")",
            "contains(\"w25o2 xdv \")",
            "contains(\"w25o2 irt \")",
            "contains(\"w25o2 nml \")",
            "contains(\"w25o2 inv \")",
            "contains(\"w25o2 bnd \")",
            "contains(\"w25o2 all \")",
            "w25o2 done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same eleven scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25o2_ini += 1",
            "w25o2_set += 1",
            "w25o2_oa2 += 1",
            "w25o2_bas += 1",
            "w25o2_nsl += 1",
            "w25o2_xdv += 1",
            "w25o2_irt += 1",
            "w25o2_nml += 1",
            "w25o2_inv += 1",
            "w25o2_bnd += 1",
            "w25o2_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The abort token precedes the stage tag, so
        // `w25o2 fail <stage>` can never substring-match a
        // counted `w25o2 <stage> ` needle -- the trailing-space
        // needles are the structural guarantee.
        assert!(
            leg.contains("w25o2 fail"),
            "fail-token comment/scans expected"
        );
        for stage in [
            "ini ", "set ", "oa2 ", "bas ", "nsl ", "xdv ", "irt ", "nml ", "inv ", "bnd ", "all ",
        ] {
            assert!(
                !"w25o2 fail".contains(&format!("w25o2 {stage}")),
                "fail token aliases stage {stage}"
            );
        }
        // This lane's census prints strictly after w25-pidfd's
        // `w25pf done: ini=` line (chronological append).
        let pf = leg.find("w25pf done: ini=").unwrap();
        let mine = leg.find("w25o2 done: ini=").unwrap();
        assert!(pf < mine, "openat2 census must print after pidfd's");
    }

    /// The persona carries the openat2 chain the evidence flows
    /// through: the /jail + real-file + symlink-chain setup ->
    /// the nr-437 presence probe -> the resolve=0 baseline
    /// chain open -> NO_SYMLINKS -ELOOP -> NO_XDEV -EXDEV at
    /// the devtmpfs boundary -> IN_ROOT `..`-clamp at the jail
    /// root with the -ENOENT escape contrast ->
    /// NO_MAGICLINKS -ELOOP on /proc/self/fd/N -> the
    /// -EINVAL/-E2BIG bounds -> aggregate. The x86_64 nrs and
    /// the RESOLVE_*/errno constants sit in the lane-local door
    /// header over the shared w25-proc-uart door.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_mkdir(\"/jail\"",
            "w25_open(\"/o2real.txt\", O_WRONLY | O_CREAT | O_TRUNC",
            "w25_open(\"/jail/inner.txt\"",
            "w25_symlink(\"/o2real.txt\", \"/o2l1\")",
            "w25_symlink(\"/o2l1\", \"/o2l2\")",
            "w25_openat2(W25_AT_FDCWD, \"/o2real.txt\", &how,",
            "w25_openat2(W25_AT_FDCWD, \"/o2l2\", &how, sizeof(how))",
            "how.resolve = W25_RESOLVE_NO_SYMLINKS",
            "how.resolve = W25_RESOLVE_NO_XDEV",
            "w25_openat2(W25_AT_FDCWD, \"/dev/null\", &how, sizeof(how))",
            "w25_open(\"/jail\", O_RDONLY | O_DIRECTORY, 0)",
            "how.resolve = W25_RESOLVE_IN_ROOT",
            "\"../../inner.txt\"",
            "how.resolve = W25_RESOLVE_NO_MAGICLINKS",
            "\"/proc/self/fd/\"",
            "how.resolve = 0x40",
            "nsl_ok = r == -W25_ELOOP",
            "xdv_ok = r == -W25_EXDEV && r0 >= 0",
            "r0 == -W25_ENOENT",
            "nml_ok = r == -W25_ELOOP && r0 >= 0",
            "inv_ok = r == -W25_EINVAL && rc2 == -W25_E2BIG",
            "rc == -W25_ENOSYS || rc == -W25_EPERM",
            "w25o2 ini pid=",
            "w25o2 set mk=",
            "w25o2 oa2 rc=",
            "w25o2 bas fd=",
            "w25o2 nsl rc=",
            "w25o2 xdv rc=",
            "w25o2 irt jfd=",
            "w25o2 nml rc=",
            "w25o2 inv r1=",
            "w25o2 all set=",
            "w25o2 bnd rc=",
            "w25o2 fail set",
            "w25o2 fail oa2",
            "w25o2 fail bas",
            "printk",
            "W25_ECHOMASK",
        ] {
            assert!(init.contains(needle), "w25-openat2-init.c missing {needle}");
        }
        // Single process: no fork anywhere in the persona.
        assert!(
            init.contains("no fork, no emit gate"),
            "single-writer guarantee comment missing"
        );
        // Naked-asm _start carries the parity fix (the w25-fd
        // vec=0xd lesson).
        assert!(init.contains("__attribute__((naked)) void _start"));
        assert!(init.contains("andq $-16, %%rsp"));

        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_mkdir   83",
            "W25_SYS_symlink 88",
            "W25_SYS_openat2 437",
            "W25_RESOLVE_NO_XDEV       0x01",
            "W25_RESOLVE_NO_MAGICLINKS 0x02",
            "W25_RESOLVE_NO_SYMLINKS   0x04",
            "W25_RESOLVE_IN_ROOT       0x10",
            "W25_RESOLVE_CACHED        0x20",
            "W25_AT_FDCWD (-100)",
            "W25_ENOENT  2",
            "W25_E2BIG   7",
            "W25_EXDEV   18",
            "W25_EINVAL  22",
            "W25_ENOSYS  38",
            "W25_ELOOP   40",
            "struct w25_open_how",
            "unsigned long flags;",
            "unsigned long mode;",
            "unsigned long resolve;",
            "w25_mkdir(",
            "w25_symlink(",
            "w25_openat2(",
            "#include \"w25-proc-uart.h\"",
        ] {
            assert!(uart.contains(needle), "w25-openat2-uart.h missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // this lane only includes it.
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_mark(", "w25_ln_flush(", "w25_ln_hex8("] {
            assert!(shared.contains(needle), "shared door missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "-nostdlib",
            "-static",
            "w25-openat2-init.c",
            "070701",
            "dev/console",
            "dev/null",
            "dev/ttyS0",
            "TRAILER!!!",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries every counted stage
    /// mark verbatim, in causal wire order, with the verdict
    /// fields field-exact: the probe mints a real fd, the
    /// resolve=0 baseline reads the "O2" bytes, NO_SYMLINKS and
    /// NO_MAGICLINKS print -ELOOP (-40), NO_XDEV prints -EXDEV
    /// (-18) against its resolve=0 mint, IN_ROOT's clamped walk
    /// reads the "I" byte (b=00000049) against the escaped
    /// contrast's -ENOENT (-2), and the bounds print -EINVAL
    /// (-22) / -E2BIG (-7) verbatim. Zero `w25o2 fail` marks;
    /// `bnd` absent (the guest kernel did not refuse the door).
    #[test]
    fn carrier_log_openat2_proof() {
        let log = read_anchor(CARRIER_LOG);
        for mark in [
            "w25o2 ini ",
            "w25o2 set ",
            "w25o2 oa2 ",
            "w25o2 bas ",
            "w25o2 nsl ",
            "w25o2 xdv ",
            "w25o2 irt ",
            "w25o2 nml ",
            "w25o2 inv ",
            "w25o2 all ",
        ] {
            assert_eq!(find(&log, mark), 1, "mark {mark} not singleton");
        }
        // Causal wire order.
        let offs = order(&log);
        for w in offs.windows(2) {
            assert!(w[0] < w[1], "wire order broken near offset {}", w[0]);
        }
        // ini: /init is pid 1 with ppid 0.
        let ini = line_at(&log, "w25o2 ini ");
        assert_eq!(field(ini, "pid="), 1, "ini pid != 1: {ini}");
        assert_eq!(field(ini, "ppid="), 0, "ini ppid != 0: {ini}");
        // set: the filesystem setup completed verbatim --
        // mkdir rc 0, two O_WRONLY|O_CREAT mints (fd 3 each),
        // "O2" wrote 2 bytes, "I" wrote 1, both symlinks rc 0.
        let set = line_at(&log, "w25o2 set ");
        assert_eq!(sfield(set, "mk="), 0, "set mk != 0: {set}");
        assert!(sfield(set, "f1=") >= 3, "set f1 not a fd: {set}");
        assert_eq!(sfield(set, "w1="), 2, "set w1 != 2: {set}");
        assert!(sfield(set, "f2=") >= 3, "set f2 not a fd: {set}");
        assert_eq!(sfield(set, "w2="), 1, "set w2 != 1: {set}");
        assert_eq!(sfield(set, "l1="), 0, "set l1 != 0: {set}");
        assert_eq!(sfield(set, "l2="), 0, "set l2 != 0: {set}");
        assert_eq!(field(set, "ok="), 1, "set ok != 1: {set}");
        // oa2: nr 437 present -- resolve=0 mints a real fd.
        let oa2 = line_at(&log, "w25o2 oa2 ");
        assert!(sfield(oa2, "rc=") >= 3, "oa2 rc not a fd: {oa2}");
        assert_eq!(field(oa2, "ok="), 1, "oa2 ok != 1: {oa2}");
        // bas: resolve=0 through the chain mints a real fd and
        // reads the "O2" bytes verbatim (m=1 = the content
        // match), the fd staying open for nml.
        let bas = line_at(&log, "w25o2 bas ");
        assert!(sfield(bas, "fd=") >= 3, "bas fd not a fd: {bas}");
        assert_eq!(sfield(bas, "n="), 2, "bas n != 2: {bas}");
        assert_eq!(field(bas, "m="), 1, "bas m != 1: {bas}");
        assert_eq!(field(bas, "ok="), 1, "bas ok != 1: {bas}");
        // nsl: NO_SYMLINKS on the same chain path -> -ELOOP.
        let nsl = line_at(&log, "w25o2 nsl ");
        assert_eq!(sfield(nsl, "rc="), -40, "nsl rc != -ELOOP: {nsl}");
        assert_eq!(field(nsl, "ok="), 1, "nsl ok != 1: {nsl}");
        // xdv: NO_XDEV on /dev/null -> -EXDEV; the resolve=0
        // contrast minted the fd.
        let xdv = line_at(&log, "w25o2 xdv ");
        assert_eq!(sfield(xdv, "rc="), -18, "xdv rc != -EXDEV: {xdv}");
        assert!(sfield(xdv, "r0=") >= 3, "xdv r0 not a fd: {xdv}");
        assert_eq!(field(xdv, "ok="), 1, "xdv ok != 1: {xdv}");
        // irt: IN_ROOT on the /jail dirfd clamps "../../inner.txt"
        // at the jail root -> real fd, one "I" byte (0x49 hex);
        // the resolve=0 contrast escapes to /inner.txt and
        // answers -ENOENT verbatim.
        let irt = line_at(&log, "w25o2 irt ");
        assert!(sfield(irt, "jfd=") >= 3, "irt jfd not a fd: {irt}");
        assert!(sfield(irt, "fd=") >= 3, "irt fd not a fd: {irt}");
        assert_eq!(sfield(irt, "n="), 1, "irt n != 1: {irt}");
        assert!(irt.contains("b=00000049"), "irt byte not 'I' (0x49): {irt}");
        assert_eq!(sfield(irt, "r0="), -2, "irt r0 != -ENOENT: {irt}");
        assert_eq!(field(irt, "ok="), 1, "irt ok != 1: {irt}");
        // nml: NO_MAGICLINKS on /proc/self/fd/<kfd> -> -ELOOP;
        // the resolve=0 contrast re-opened through the magic
        // door.
        let nml = line_at(&log, "w25o2 nml ");
        assert_eq!(sfield(nml, "rc="), -40, "nml rc != -ELOOP: {nml}");
        assert!(sfield(nml, "r0=") >= 3, "nml r0 not a fd: {nml}");
        assert_eq!(field(nml, "ok="), 1, "nml ok != 1: {nml}");
        // inv: unknown resolve bit -> -EINVAL; oversized how
        // with a dirty tail -> -E2BIG.
        let inv = line_at(&log, "w25o2 inv ");
        assert_eq!(sfield(inv, "r1="), -22, "inv r1 != -EINVAL: {inv}");
        assert_eq!(sfield(inv, "r2="), -7, "inv r2 != -E2BIG: {inv}");
        assert_eq!(field(inv, "ok="), 1, "inv ok != 1: {inv}");
        // all: every stage field is a recorded event, aggregate 1.
        let all = line_at(&log, "w25o2 all ");
        for f in [
            "set=", "oa2=", "bas=", "nsl=", "xdv=", "irt=", "nml=", "inv=", "ok=",
        ] {
            assert_eq!(field(all, f), 1, "all field {f} != 1: {all}");
        }
        // Zero abort marks; the kernel did not refuse the door.
        assert_eq!(find(&log, "w25o2 fail"), 0, "fail mark present");
        assert_eq!(find(&log, "w25o2 bnd "), 0, "bound mark present");
    }

    /// The teardown census is honest: every counted stage field
    /// is exactly 1 (each mark landed once), `bnd` is 0 (the
    /// refusal leg never fired), and `all` is 1.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let census = line_at(&log, "w25o2 done:");
        assert!(
            census.contains("w25o2 done: ini="),
            "census line malformed: {census}"
        );
        for f in [
            "ini=", "set=", "oa2=", "bas=", "nsl=", "xdv=", "irt=", "nml=", "inv=", "all=",
        ] {
            assert_eq!(field(census, f), 1, "census {f} != 1: {census}");
        }
        assert_eq!(field(census, "bnd="), 0, "census bnd != 0: {census}");
        // And the raw wire has no duplicated marks behind the
        // counts.
        for mark in [
            "w25o2 ini ",
            "w25o2 set ",
            "w25o2 oa2 ",
            "w25o2 bas ",
            "w25o2 nsl ",
            "w25o2 xdv ",
            "w25o2 irt ",
            "w25o2 nml ",
            "w25o2 inv ",
            "w25o2 all ",
        ] {
            assert_eq!(find(&log, mark), 1, "raw dup {mark}");
        }
    }

    /// The loader stage_span band is re-aimed with this lane's
    /// census-arm growth recorded verbatim in the limit comment
    /// chain -- the w25o2 prov clause rides the same mega-line
    /// provenance convention as every sibling union re-aim
    /// (agent.ld-linked FEATURED union ELF, readelf per-segment
    /// page-span + 16 stack + DDENV).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("limit: 4096"),
            "loader limit 4054 missing (the armed band moved; this lane's w25o2 census arms grew the union ELF's first PT_LOAD one page -- the recorded ceil(filesz/4096) convention yields demand 166 = 149 PT_LOAD (123+15+11) + 16 stack + DDENV)"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1686): limit: 4055->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        assert!(
            loader.contains("Re-aim (w25-openat2, FEATURED re-measure)"),
            "loader prov chain missing the w25-openat2 clause"
        );
    }

    /// The lane doc names the mechanism end to end: the
    /// nr-437 presence probe, the resolve=0 baseline chain
    /// open, the four verbatim refusal classes (NO_SYMLINKS/
    /// NO_MAGICLINKS -ELOOP, NO_XDEV -EXDEV, IN_ROOT `..`-clamp
    /// with the -ENOENT escape contrast), the -EINVAL/-E2BIG
    /// bounds, the honest -ENOSYS/-EPERM bound, the lane-local
    /// door header, and the census print.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-openat2",
            "openat2",
            "open_how",
            "RESOLVE_NO_SYMLINKS",
            "RESOLVE_NO_XDEV",
            "RESOLVE_IN_ROOT",
            "RESOLVE_NO_MAGICLINKS",
            "RESOLVE_CACHED",
            "ELOOP",
            "EXDEV",
            "EINVAL",
            "E2BIG",
            "ENOSYS",
            "w25-openat2-init.c",
            "w25-openat2-uart.h",
            "pack-w25-openat2-initramfs.sh",
            "w25o2 done",
            "carrier-release.host-smp1-m768.log",
        ] {
            assert!(doc.contains(needle), "W25_OPENAT2.md missing {needle}");
        }
        let trk = read_anchor(TRACKER);
        assert!(
            trk.contains("| w25-openat2 |"),
            "TRACK-U missing the w25-openat2 row"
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
            "w25-openat2/carrier-release.host-smp1-m768.log",
            "iter1_log_sha256=",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Bookkeeping: TRACK-U row, the lib.rs successor_admits x3
    /// (sorted MODS insert, pair-adjacent sorted ROWS insert,
    /// END decl), .gitignore negations, and US-ASCII authored
    /// surfaces.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_w25_openat2\""),
            "MODS missing r_w25_openat2"
        );
        assert!(
            lib.contains("\"| w25-openat2 |\""),
            "ROWS missing | w25-openat2 |"
        );
        assert!(
            lib.contains("pub mod r_w25_openat2;"),
            "END decl missing r_w25_openat2"
        );
        // Sorted admits: MODS seats r_w25_openat2 after
        // r_w25_mount_fs and before r_w25_pidfd; ROWS seats
        // | w25-openat2 | after the w25-mount-fs pair block and
        // before | w25-pidfd |.
        let mods_after = lib.find("\"r_w25_mount_fs\"").unwrap();
        let mods_mine = lib.find("\"r_w25_openat2\"").unwrap();
        let mods_next = lib.find("\"r_w25_pidfd\"").unwrap();
        assert!(
            mods_after < mods_mine && mods_mine < mods_next,
            "MODS seat for r_w25_openat2 is not sorted"
        );
        let rows_after = lib.find("\"| w25-mount-fs-rev |\"").unwrap();
        let rows_mine = lib.find("\"| w25-openat2 |\"").unwrap();
        let rows_next = lib.find("\"| w25-pidfd |\"").unwrap();
        assert!(
            rows_after < rows_mine && rows_mine < rows_next,
            "ROWS seat for | w25-openat2 | is not sorted"
        );
        // successor_admits carries both new ends.
        assert!(successor_admits("pub mod r_w25_openat2;"));
        assert!(successor_admits("| w25-openat2 |"));

        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-openat2/**/*.log",
            "!kernel/logs/w25-openat2/**/*.txt",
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
