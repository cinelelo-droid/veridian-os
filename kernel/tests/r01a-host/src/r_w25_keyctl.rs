//! Lane `w25-keyctl`: host pins for the guest's kernel
//! keyring (keyctl(2)/add_key(2)/request_key(2)) path proven
//! end to end as the measured object for the first time.
//! Evidence carried verbatim in
//! `kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.log`.
//!
//! No add_key/request_key/keyctl mark existed anywhere in the
//! tree -- the kernel's own key retention service ABI was
//! unexercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox -- the
//! w25 family pack shape) drives the keyring door end to end:
//! add_key("user", desc, payload, KEY_SPEC_SESSION_KEYRING)
//! with the serial verbatim and the session ring created on
//! demand; a same-desc second add recording whether the
//! serial echoes (update-in-place on this kernel class);
//! KEYCTL_SEARCH hit + bogus-desc -ENOKEY; KEYCTL_READ
//! byte-exact + the short-buffer returns-datalen-no-copy
//! bound; KEYCTL_DESCRIBE's type;uid;gid;perm;desc string
//! verbatim; KEYCTL_UPDATE + re-read; request_key found +
//! absent-desc callout bound; a second key's
//! LINK/UNLINK(+repeat)/INVALIDATE(+repeat) into the
//! on-demand process ring; the out-of-table opcode refusal;
//! and KEYCTL_CLEAR teardown. Every mark emits AFTER its own
//! rc check carrying the rc verbatim -- zero fail marks by
//! construction. The leg's new `w25kc done` census counts the
//! sixteen stage markers plus the adds/searches/reads
//! ledgers.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-keyctl-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-keyctl-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-keyctl-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_KEYCTL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-keyctl.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-keyctl/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-95).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a `key=<string>` field verbatim (the describe
    /// mark's type;uid;gid;perm;desc value is not u64).
    fn vfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the sixteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25kc done` census print naming every counter --
    /// printing strictly after w25-netlink-route's own `w25nl
    /// done:` census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25kc_ini",
            "let mut w25kc_adk",
            "let mut w25kc_ad2",
            "let mut w25kc_sea",
            "let mut w25kc_red",
            "let mut w25kc_dsc",
            "let mut w25kc_upd",
            "let mut w25kc_req",
            "let mut w25kc_adb",
            "let mut w25kc_lnk",
            "let mut w25kc_unl",
            "let mut w25kc_inv",
            "let mut w25kc_bad",
            "let mut w25kc_cls",
            "let mut w25kc_cnt",
            "let mut w25kc_all",
            "contains(\"w25kc ini \")",
            "contains(\"w25kc adk \")",
            "contains(\"w25kc ad2 \")",
            "contains(\"w25kc sea \")",
            "contains(\"w25kc red \")",
            "contains(\"w25kc dsc \")",
            "contains(\"w25kc upd \")",
            "contains(\"w25kc req \")",
            "contains(\"w25kc adb \")",
            "contains(\"w25kc lnk \")",
            "contains(\"w25kc unl \")",
            "contains(\"w25kc inv \")",
            "contains(\"w25kc bad \")",
            "contains(\"w25kc cls \")",
            "contains(\"w25kc cnt \")",
            "contains(\"w25kc all \")",
            "w25kc done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same sixteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25kc_ini += 1",
            "w25kc_adk += 1",
            "w25kc_ad2 += 1",
            "w25kc_sea += 1",
            "w25kc_red += 1",
            "w25kc_dsc += 1",
            "w25kc_upd += 1",
            "w25kc_req += 1",
            "w25kc_adb += 1",
            "w25kc_lnk += 1",
            "w25kc_unl += 1",
            "w25kc_inv += 1",
            "w25kc_bad += 1",
            "w25kc_cls += 1",
            "w25kc_cnt += 1",
            "w25kc_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its
        // own rc check, so every arm is unguarded: the arm
        // closes `) {` on the needle line itself at both
        // sites (a dead `fail` guard would be the
        // rev-w25-inotify exclusion-drift class).
        for stage in [
            "ini", "adk", "ad2", "sea", "red", "dsc", "upd", "req", "adb", "lnk", "unl", "inv",
            "bad", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25kc {stage} \") {{"))
                    .count(),
                2,
                "w25kc {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-netlink-route's `w25nl done: ini=` line.
        let nl = leg.find("w25nl done: ini=").unwrap();
        let mine = leg.find("w25kc done: ini=").unwrap();
        assert!(nl < mine, "keyctl census must print after netlink's");
        // The adds/searches/reads ledgers: a decimal field
        // parser fed from the `w25kc cnt ` mark at BOTH arm
        // sites, printed on the done line.
        for needle in [
            "fn w25kc_dec_field",
            "w25kc_adds += w25kc_dec_field(uart.line(n), \"adds=\")",
            "w25kc_adds += w25kc_dec_field(uart.line(uart.pending()), \"adds=\")",
            "print(\" adds=\");",
            "print(\" srch=\");",
            "print(\" reads=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25kc_adds +=", "w25kc_srch +=", "w25kc_reads +="] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the keyring chain the evidence
    /// flows through: add_key -> same-desc update -> SEARCH
    /// (+bogus) -> READ (+short) -> DESCRIBE -> UPDATE +
    /// re-read -> request_key (+absent callout) -> second key
    /// -> LINK -> UNLINK(+repeat) -> INVALIDATE(+repeat) ->
    /// bad opcode -> CLEAR -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25kc_add_key(\"user\", D1, P1, kc_len(P1),",
            "W25KC_KEY_SPEC_SESSION_KEYRING",
            "w25kc_add_key(\"user\", D1, P2, kc_len(P2),",
            "w25kc_add_key(\"user\", D2, PB, kc_len(PB),",
            "W25KC_KEYCTL_SEARCH",
            "W25KC_KEYCTL_READ",
            "W25KC_KEYCTL_DESCRIBE",
            "W25KC_KEYCTL_UPDATE",
            "W25KC_KEYCTL_LINK",
            "W25KC_KEYCTL_UNLINK",
            "W25KC_KEYCTL_INVALIDATE",
            "W25KC_KEYCTL_CLEAR",
            "W25KC_KEY_SPEC_PROCESS_KEYRING",
            "w25kc_request_key(\"user\", D1, (const char *)0,",
            "w25kc_request_key(\"user\", DNONE, CALLOUT,",
            "w25kc_keyctl(0x7777",
            "kc_memeq(",
            "kc_contains(",
            "w25kc ini pid=",
            "w25kc adk rc=",
            "w25kc ad2 rc=",
            "w25kc sea rc=",
            "w25kc red rc=",
            "w25kc dsc rc=",
            "w25kc upd rc=",
            "w25kc req rc=",
            "w25kc adb rc=",
            "w25kc lnk rc=",
            "w25kc unl rc=",
            "w25kc inv rc=",
            "w25kc bad rc=",
            "w25kc cls rc=",
            "w25kc cnt adds=",
            "w25kc all ini=",
        ] {
            assert!(init.contains(needle), "w25-keyctl-init.c missing {needle}");
        }
        // The read-back is byte-honest: the short-buffer probe
        // poisons its buffer before the call and `tch` records
        // whether the kernel touched it -- the honest
        // returns-datalen bound, never a fabricated copy.
        for needle in ["sbuf[i] = (char)0xa5;", "tch = sbuf[0] != (char)0xa5;"] {
            assert!(init.contains(needle), "short-buffer probe missing {needle}");
        }
        // The door carries the three syscall numbers, the
        // KEYCTL opcodes, the KEY_SPEC selectors, and the
        // errno literals the refusal legs ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25KC_SYS_add_key",
            "W25KC_SYS_request_key",
            "W25KC_SYS_keyctl",
            "W25KC_SYS_clock_gettime",
            "W25KC_KEYCTL_UPDATE",
            "W25KC_KEYCTL_DESCRIBE",
            "W25KC_KEYCTL_CLEAR",
            "W25KC_KEYCTL_LINK",
            "W25KC_KEYCTL_UNLINK",
            "W25KC_KEYCTL_SEARCH",
            "W25KC_KEYCTL_READ",
            "W25KC_KEYCTL_INVALIDATE",
            "W25KC_KEY_SPEC_PROCESS_KEYRING",
            "W25KC_KEY_SPEC_SESSION_KEYRING",
            "W25KC_ENOKEY",
            "W25KC_ENOENT",
            "W25KC_EOPNOTSUPP",
            "W25KC_EPERM",
            "W25KC_EINVAL",
            "w25kc_add_key(",
            "w25kc_request_key(",
            "w25kc_keyctl(",
            "w25-proc-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-keyctl-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_ioctl      16",
            "W25_SYS_mount      165",
            "W25_SYS_ioperm     173",
            "W25_SYS_getpid     39",
            "W25_SYS_pause      34",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-keyctl-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated keyring surface -- add_key +
    /// same-desc update + SEARCH + READ + DESCRIBE + UPDATE +
    /// request_key + second key + LINK + UNLINK + INVALIDATE +
    /// bad opcode + CLEAR -- with the aggregate, the census,
    /// and the wire order asserted.
    #[test]
    fn carrier_log_keyctl_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25kc ini pid=",
            "w25kc adk rc=",
            "w25kc ad2 rc=",
            "w25kc sea rc=",
            "w25kc red rc=",
            "w25kc dsc rc=",
            "w25kc upd rc=",
            "w25kc req rc=",
            "w25kc adb rc=",
            "w25kc lnk rc=",
            "w25kc unl rc=",
            "w25kc inv rc=",
            "w25kc bad rc=",
            "w25kc cls rc=",
            "w25kc cnt adds=",
            "w25kc all ini=",
            "w25kc done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0 / CLOCK_MONOTONIC read rc 0.
        let ini = log
            .lines()
            .find(|l| l.contains("w25kc ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(sfield(ini, "clk="), 0, "clock_gettime rc != 0");
        // adk: the session-ring add_key -- a real serial,
        // rc > 0 verbatim.
        let adk = log
            .lines()
            .find(|l| l.contains("w25kc adk rc="))
            .unwrap_or("");
        assert!(sfield(adk, "rc=") > 0, "add_key rc <= 0");
        assert_eq!(field(adk, " ok="), 1, "adk stage verdict != 1");
        // ad2: the same-desc second add -- rc > 0 verbatim;
        // `same=` records the kernel's own update-in-place
        // answer (the SAME serial on this kernel class).
        let ad2 = log
            .lines()
            .find(|l| l.contains("w25kc ad2 rc="))
            .unwrap_or("");
        assert!(sfield(ad2, "rc=") > 0, "second add_key rc <= 0");
        assert_eq!(
            field(ad2, "same="),
            1,
            "same-desc add returned a new serial"
        );
        assert_eq!(field(ad2, " ok="), 1, "ad2 stage verdict != 1");
        // sea: SEARCH finds the serial; the bogus desc is
        // -ENOKEY verbatim.
        let sea = log
            .lines()
            .find(|l| l.contains("w25kc sea rc="))
            .unwrap_or("");
        assert!(sfield(sea, "rc=") > 0, "KEYCTL_SEARCH rc <= 0");
        assert_eq!(sfield(sea, "enk="), -126, "bogus-desc search != -ENOKEY");
        assert_eq!(field(sea, " ok="), 1, "sea stage verdict != 1");
        // red: READ returns plen with the ad2 payload
        // byte-identical; the short probe returns datalen and
        // copies nothing (tch=0 -- the honest bound).
        let red = log
            .lines()
            .find(|l| l.contains("w25kc red rc="))
            .unwrap_or("");
        assert_eq!(sfield(red, "rc="), 19, "KEYCTL_READ rc != payload len");
        assert_eq!(field(red, "bok="), 1, "payload bytes not identical");
        assert_eq!(sfield(red, "srd="), 19, "short read != datalen");
        assert_eq!(field(red, " tch="), 0, "short read touched the buffer");
        assert_eq!(field(red, " ok="), 1, "red stage verdict != 1");
        // dsc: DESCRIBE returns the type;uid;gid;perm;desc
        // string -- the "user" type and the description ride
        // it verbatim.
        let dsc = log
            .lines()
            .find(|l| l.contains("w25kc dsc rc="))
            .unwrap_or("");
        assert!(sfield(dsc, "rc=") > 0, "KEYCTL_DESCRIBE rc <= 0");
        let txt = vfield(dsc, "txt=");
        assert!(txt.contains("user"), "describe lacks the type");
        assert!(txt.contains("w25kc-alpha"), "describe lacks the desc");
        assert_eq!(field(dsc, " ok="), 1, "dsc stage verdict != 1");
        // upd: UPDATE rc 0; the re-read returns the new
        // payload length.
        let upd = log
            .lines()
            .find(|l| l.contains("w25kc upd rc="))
            .unwrap_or("");
        assert_eq!(sfield(upd, "rc="), 0, "KEYCTL_UPDATE rc != 0");
        assert_eq!(sfield(upd, "rr="), 17, "post-update re-read != plen3");
        assert_eq!(field(upd, " ok="), 1, "upd stage verdict != 1");
        // req: request_key hits the resident serial; the
        // absent desc WITH a callout rides the
        // /sbin/request-key upcall -- the honest negative
        // errno verbatim (no helper binary in this initramfs).
        let req = log
            .lines()
            .find(|l| l.contains("w25kc req rc="))
            .unwrap_or("");
        assert!(sfield(req, "rc=") > 0, "request_key rc <= 0");
        assert!(sfield(req, "absc=") < 0, "absent-desc request not refused");
        assert_eq!(field(req, " ok="), 1, "req stage verdict != 1");
        // adb: the second desc's serial -- distinct from the
        // first.
        let adb = log
            .lines()
            .find(|l| l.contains("w25kc adb rc="))
            .unwrap_or("");
        assert!(sfield(adb, "rc=") > 0, "second desc add_key rc <= 0");
        assert_eq!(field(adb, " ok="), 1, "adb stage verdict != 1");
        // lnk: LINK the second serial into the process ring --
        // the ring is created on demand, rc 0.
        let lnk = log
            .lines()
            .find(|l| l.contains("w25kc lnk rc="))
            .unwrap_or("");
        assert_eq!(sfield(lnk, "rc="), 0, "KEYCTL_LINK rc != 0");
        assert_eq!(field(lnk, " ok="), 1, "lnk stage verdict != 1");
        // unl: UNLINK rc 0; the repeat unlink answers the
        // honest -ENOENT.
        let unl = log
            .lines()
            .find(|l| l.contains("w25kc unl rc="))
            .unwrap_or("");
        assert_eq!(sfield(unl, "rc="), 0, "KEYCTL_UNLINK rc != 0");
        assert_eq!(sfield(unl, " re="), -2, "repeat unlink != -ENOENT");
        assert_eq!(field(unl, " ok="), 1, "unl stage verdict != 1");
        // inv: INVALIDATE rc 0 (or the honest -EPERM/-ENOENT);
        // the repeat invalidate answers -ENOKEY verbatim.
        let inv = log
            .lines()
            .find(|l| l.contains("w25kc inv rc="))
            .unwrap_or("");
        let inv_rc = sfield(inv, "rc=");
        assert!(
            inv_rc == 0 || inv_rc == -1 || inv_rc == -2,
            "invalidate rc {inv_rc} neither 0 nor an honest refusal"
        );
        assert_eq!(sfield(inv, " re="), -126, "repeat invalidate != -ENOKEY");
        assert_eq!(field(inv, " ok="), 1, "inv stage verdict != 1");
        // bad: opcode 0x7777 -- the kernel's option switch
        // answers -EOPNOTSUPP (or the honest -EINVAL),
        // verbatim.
        let bad = log
            .lines()
            .find(|l| l.contains("w25kc bad rc="))
            .unwrap_or("");
        let bad_rc = sfield(bad, "rc=");
        assert!(
            bad_rc == -95 || bad_rc == -22,
            "bad opcode rc {bad_rc} neither -EOPNOTSUPP nor -EINVAL"
        );
        assert_eq!(field(bad, " ok="), 1, "bad stage verdict != 1");
        // cls: KEYCTL_CLEAR the session ring -- rc verbatim.
        let cls = log
            .lines()
            .find(|l| l.contains("w25kc cls rc="))
            .unwrap_or("");
        assert_eq!(sfield(cls, "rc="), 0, "KEYCTL_CLEAR rc != 0");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- the persona's own call counts.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25kc cnt adds="))
            .unwrap_or("");
        assert_eq!(field(cnt, "adds="), 3, "adds ledger != 3");
        assert_eq!(field(cnt, "srch="), 2, "searches ledger != 2");
        assert_eq!(field(cnt, "reads="), 3, "reads ledger != 3");
        assert_eq!(field(cnt, "upds="), 1, "upds ledger != 1");
        assert_eq!(field(cnt, "reqs="), 2, "reqs ledger != 2");
        assert_eq!(field(cnt, "ring="), 6, "ring-ops ledger != 6");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25kc all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "adk=", "ad2=", "sea=", "red=", "dsc=", "upd=", "req=", "adb=", "lnk=", "unl=",
            "inv=", "bad=", "cls=", "cnt=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < adk < ad2 < sea < red < dsc < upd < req < adb
        // < lnk < unl < inv < bad < cls < cnt < all < census.
        let ini = log.find("w25kc ini pid=").unwrap();
        let adkp = log.find("w25kc adk rc=").unwrap();
        let ad2p = log.find("w25kc ad2 rc=").unwrap();
        let seap = log.find("w25kc sea rc=").unwrap();
        let redp = log.find("w25kc red rc=").unwrap();
        let dscp = log.find("w25kc dsc rc=").unwrap();
        let updp = log.find("w25kc upd rc=").unwrap();
        let reqp = log.find("w25kc req rc=").unwrap();
        let adbp = log.find("w25kc adb rc=").unwrap();
        let lnkp = log.find("w25kc lnk rc=").unwrap();
        let unlp = log.find("w25kc unl rc=").unwrap();
        let invp = log.find("w25kc inv rc=").unwrap();
        let badp = log.find("w25kc bad rc=").unwrap();
        let clsp = log.find("w25kc cls rc=").unwrap();
        let cntp = log.find("w25kc cnt adds=").unwrap();
        let al = log.find("w25kc all ini=").unwrap();
        let cen = log.find("w25kc done: ini=").unwrap();
        assert!(
            ini < adkp
                && adkp < ad2p
                && ad2p < seap
                && seap < redp
                && redp < dscp
                && dscp < updp
                && updp < reqp
                && reqp < adbp
                && adbp < lnkp
                && lnkp < unlp
                && unlp < invp
                && invp < badp
                && badp < clsp
                && clsp < cntp
                && cntp < al
                && al < cen,
            "keyctl chain wire order wrong"
        );
    }

    /// The `w25kc done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire. A stubbed leg would zero its
    /// field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25kc done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "adk=", "ad2=", "sea=", "red=", "dsc=", "upd=", "req=", "adb=", "lnk=", "unl=",
            "inv=", "bad=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The adds/srch/reads ledgers the done line binds are
        // the persona's verbatim cnt-mark fields: 3 add_key
        // calls, 2 searches, 3 reads.
        assert_eq!(field(line, "adds="), 3, "census adds != 3");
        assert_eq!(field(line, "srch="), 2, "census srch != 2");
        assert_eq!(field(line, "reads="), 3, "census reads != 3");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25kc ini ",
            "w25kc adk ",
            "w25kc ad2 ",
            "w25kc sea ",
            "w25kc red ",
            "w25kc dsc ",
            "w25kc upd ",
            "w25kc req ",
            "w25kc adb ",
            "w25kc lnk ",
            "w25kc unl ",
            "w25kc inv ",
            "w25kc bad ",
            "w25kc cls ",
            "w25kc cnt ",
            "w25kc all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the sixteen
    /// w25kc arms + `w25kc done` print unioned on top of the
    /// netlink union on this tree; the lane's provenance
    /// entry records the measure verbatim in the loader's own
    /// chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-keyctl"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1678): limit: 4062->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-keyctl",
            "add_key",
            "request_key",
            "keyctl",
            "KEYCTL_SEARCH",
            "KEYCTL_READ",
            "KEYCTL_DESCRIBE",
            "KEYCTL_UPDATE",
            "KEYCTL_LINK",
            "KEYCTL_UNLINK",
            "KEYCTL_INVALIDATE",
            "KEYCTL_CLEAR",
            "ENOKEY",
            "EOPNOTSUPP",
            "session keyring",
            "w25kc all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-keyctl",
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
        assert!(tracker.contains("| w25-keyctl |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_keyctl\"",
            "\"| w25-keyctl |\"",
            "pub mod r_w25_keyctl;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-keyctl/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_keyctl.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_keyctl;"));
        assert!(successor_admits("| w25-keyctl |"));
    }
}
