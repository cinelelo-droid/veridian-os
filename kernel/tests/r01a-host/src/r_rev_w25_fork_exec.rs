//! Lane `rev-w25-fork-exec`: the hostile independent review
//! of `w25-fork-exec` (impl merged into `wave1/integration`
//! at `b202c7d21` -- merge parents `de260a897` /
//! `772576788`). Verdict: **REVISE** -- 0 critical / 0 major /
//! 1 minor / 4 notes. Review doc
//! `docs/reviews/REVIEW-W25-FORK-EXEC.md`; evidence
//! `kernel/logs/rev-w25-fork-exec/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `d8f2447b..eed910`,
//! 86,705 lines, `iter1_terminal_marker=observed`,
//! `marker_misses=0`, `exit_status=0`, clean SYS_PROCESS_EXIT
//! teardown, zero kernel fault lines), the Alpine
//! `6.6.14-0-virt` guest banner, the full mark chain plus the
//! `w25fx done` census at the doc's exact line numbers
//! (:30330/:31246/:32017 hush, :32987 init, :34009 frk,
//! :35381 cwr, :36828 exe, :38039 wat, :38855 ech, :39693 cow,
//! :41257 all, :86694 census), the wire order
//! init<frk<cwr<exe<wat<ech<cow<all<done, the census recount
//! (each field == its raw mark count, 1 each, and the sibling
//! families cannot collide the needles), the decode arithmetic
//! (fork rc names the child pid 374 corroborated by the
//! child's own getpid, `st=0x5a00` decodes WIFEXITED +
//! WEXITSTATUS==90, the re-wait lands -ECHILD==-10, the canary
//! values 0x1111/0x2222 bound the COW separation), the persona
//! wiring (x86_64 syscall numbers 57/59/61/39/110/22/33/0/231
//! verified, go-pipe release ordering, the second -nostdlib
//! binary's kernel-built stack decode, exit-code select
//! 90/91/92), the fail-loud negative check (`w25fx pipe fail`,
//! `w25fx frk fail`, `w25fx xms` all absent), and the
//! stage_span re-aim (union ELF demand live-measured at BOTH
//! tips: pre-lane de260a897 = 119 PT_LOAD (96+12+11) demand
//! 136, fused b202c7d21 = 120 PT_LOAD (97+12+11) demand 137 --
//! `limit: 4025` correct).
//!
//! Five `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25fx_rev1_all_stage_fields_literal` -- the
//!   `w25fx all` aggregate prints its six stage fields as
//!   compile-time literals (`"w25fx all frk=1 cwr=1"` +
//!   `" exe=1 wat=1 ech=1 cow=1 ok="`); only `ok=` is derived.
//!   The doc's "persona's own stage accounting agrees"
//!   sentence presents the literals as accounting. FIXED: the
//!   stage numbers derive from real counters (or the line
//!   carries no per-stage numbers).
//! - `defect_n_w25fx_rev2_frk_fail_prefix_collision` -- the
//!   census needle `w25fx frk ` would count the persona's
//!   `w25fx frk fail` failure line as a fork mark; latent (no
//!   fail line this run). FIXED: the needle narrows to the
//!   success form or the fail line is excluded.
//! - `defect_n_w25fx_rev3_go_pipe_gate_rcs_unchecked` -- the
//!   wire-order gate rests on `w25_dup2(go1[0], W25_FD_GO);`
//!   and `w25_read(W25_FD_GO, &byte, 1);` with BOTH return
//!   values discarded; a failed dup2 or an early-return read
//!   would let the child emit `cwr` before the parent's `frk`,
//!   silently breaking the claimed ordering. FIXED: both
//!   return values are checked.
//! - `defect_m_w25fx_rev4_payload_provenance_mislabeled` --
//!   the doc and the impl sidecar both attribute the executed
//!   kernel to `tools/linux-guest/build.sh` ("buildroot
//!   payload"); the carrier's own banner is Alpine
//!   `6.6.14-0-virt`, byte-identical to the committed stock
//!   `kernel/payloads/linux/bzImage` (build.sh can only emit a
//!   Buildroot linux 7.1.13). Sibling w25-rtc-wallclock names
//!   the same payload honestly. FIXED: both surfaces name the
//!   Alpine stock payload.
//! - `defect_n_w25fx_rev5_tracker_gitignore_missing` -- the
//!   TRACK-U `| w25-fork-exec |` scope cell enumerates the
//!   lane's authored surfaces but omits the `.gitignore`
//!   negations every w25 sibling row names. FIXED: the row
//!   names the .gitignore negation.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fork_exec.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fx-init.c";
    const CHILD_C: &str = "tools/linux-guest/src/w25-fx-child.c";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-forkexec-initramfs.sh";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FORK_EXEC.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-fork-exec.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fork_exec.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FORK-EXEC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fork-exec.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-fork-exec/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-fork-exec/carrier-release.host-smp1-m768.cmd.txt";
    const PAYLOAD_BZ: &str = "kernel/payloads/linux/bzImage";

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Parse `key=value` from a census/marker line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=<dec>` field (the `ech rc=-10` case).
    fn field_i64(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a fixed-width hex `key=<hex8>` field.
    fn field_hex(line: &str, name: &str) -> u64 {
        let Some(at) = line.find(name) else {
            return 0;
        };
        let v = line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0");
        u64::from_str_radix(v.trim_start_matches("0x"), 16).unwrap_or(0)
    }

    /// The line in `log` carrying `w25fx <stage>` (first hit).
    fn mark<'a>(log: &'a str, stage: &str) -> &'a str {
        log.lines()
            .find(|l| l.contains(&format!("w25fx {stage}")))
            .unwrap_or_else(|| panic!("missing w25fx {stage}"))
    }

    /// Raw count of `needle`-carrying lines in `src`.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// `.cmd.txt` iter claims, guest banner, teardown, and the
    /// absence of any kernel fault signature.
    #[test]
    fn carrier_identity() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 86_705, "carrier line count");
        let out = Command::new("sha256sum")
            .arg(repo_root().join(LOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        assert!(
            sha.starts_with("d8f2447b01a1ecca6a4866604a3e5e4e9550efee8b2bf56c2926b17c13eed910"),
            "carrier sha256 drifted: {sha}"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=d8f2447b01a1ecca6a4866604a3e5e4e9550efee8b2bf56c2926b17c13eed910"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        // The guest kernel that ran the syscalls: the committed
        // Alpine virt payload.
        assert!(log.contains("Linux version 6.6.14-0-virt"));
        // No fault signature anywhere in 86,705 lines.
        for bad in [
            "Kernel panic",
            "BUG:",
            "Oops",
            "general protection fault",
            "WARNING:",
            "segfault at",
        ] {
            assert!(!log.contains(bad), "carrier carries fault line {bad}");
        }
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The eight guest marks + the hush trio + the census,
    /// verbatim, at the doc's own line numbers, in the claimed
    /// wire order.
    #[test]
    fn fork_exec_chain_verbatim() {
        let log = read_anchor(LOG);
        for needle in [
            "w25fz printk-mute rc=1",
            "w25fz echo-off n/a",
            "w25fz mounts=0",
            "w25fx init pid=1 ppid=0",
            "w25fx frk rc=374 pv=4369",
            "w25fx cwr pid=374 ppid=1 ov=4369 cv=8738",
            "w25fx exe pid=374 ppid=1 argc=3 aok=1 eok=1",
            "w25fx wat rc=374 st=00005a00 ex=90",
            "w25fx ech rc=-10",
            "w25fx cow pv=4369",
            "w25fx all frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1 ok=1",
            "w25fx done: frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // The doc's claimed 1-based line numbers, re-derived.
        let claimed: [(usize, &str); 12] = [
            (30_330, "w25fz printk-mute"),
            (31_246, "w25fz echo-off"),
            (32_017, "w25fz mounts="),
            (32_987, "w25fx init "),
            (34_009, "w25fx frk "),
            (35_381, "w25fx cwr "),
            (36_828, "w25fx exe "),
            (38_039, "w25fx wat "),
            (38_855, "w25fx ech "),
            (39_693, "w25fx cow "),
            (41_257, "w25fx all "),
            (86_694, "w25fx done: "),
        ];
        let lines: Vec<&str> = log.lines().collect();
        for (n, needle) in claimed {
            assert!(
                lines[n - 1].contains(needle),
                "line {n} is not `{needle}`: {}",
                lines[n - 1]
            );
        }
        // Wire order: init < fork < COW-write < exec < reap <
        // ECHILD < separation < all < census.
        let order = [
            "w25fx init ",
            "w25fx frk ",
            "w25fx cwr ",
            "w25fx exe ",
            "w25fx wat ",
            "w25fx ech ",
            "w25fx cow ",
            "w25fx all ",
            "w25fx done: frk=",
        ];
        let idx: Vec<usize> = order.iter().map(|n| line_idx(&log, n)).collect();
        for w in idx.windows(2) {
            assert!(w[0] < w[1], "wire order violated: {order:?}");
        }
    }

    /// Census honesty + the negative check: every `w25fx done`
    /// field equals the raw mark count in the carrier, each
    /// leg is individually required (a leg that never fired
    /// would recount 0), the sibling families cannot collide
    /// the needles, and none of the persona's fail-loud lines
    /// ever emitted.
    #[test]
    fn census_fields_recount() {
        let log = read_anchor(LOG);
        let cen = log
            .lines()
            .find(|l| l.contains("w25fx done:"))
            .expect("census line");
        for (f, needle) in [
            ("frk=", "w25fx frk "),
            ("cwr=", "w25fx cwr "),
            ("exe=", "w25fx exe "),
            ("wat=", "w25fx wat "),
            ("ech=", "w25fx ech "),
            ("cow=", "w25fx cow "),
        ] {
            let v = field(cen, f);
            let raw = count_lines(&log, needle);
            assert_eq!(v as usize, raw, "census {f} vs raw {needle} count");
            assert_eq!(v, 1, "census {f} drifted from 1");
        }
        // No sibling family line can satisfy a counted needle.
        for alien in [
            "w25sz ",
            "w25sg ",
            "w25p done:",
            "w25sh done:",
            "w25sig done:",
            "w25fx done:",
            "w25fx all ",
        ] {
            for needle in [
                "w25fx frk ",
                "w25fx cwr ",
                "w25fx exe ",
                "w25fx wat ",
                "w25fx ech ",
                "w25fx cow ",
            ] {
                assert!(
                    !alien.contains(needle),
                    "{alien} collides census needle {needle}"
                );
            }
        }
        // The all-line's literal fields must not count.
        assert_eq!(count_lines(&log, "w25fx frk "), 1);
        // Fail-loud negative check: every failure emit stayed
        // silent this run -- each census leg truly fired.
        for fail in ["w25fx pipe fail", "w25fx frk fail", "w25fx xms"] {
            assert!(!log.contains(fail), "fail-loud mark emitted: {fail}");
        }
        // No cross-run residue: exactly one all-line and one
        // census line; no other lane family emitted under the
        // w25fx prefix.
        assert_eq!(count_lines(&log, "w25fx all "), 1);
        assert_eq!(count_lines(&log, "w25fx done:"), 1);
        assert_eq!(count_lines(&log, "w25fx init "), 1);
    }

    /// Field-exact decode re-derivation: pid continuity across
    /// frk/cwr/exe/wat, the wait4 status word decode, the
    /// -ECHILD re-wait, and the canary arithmetic.
    #[test]
    fn decode_fields_rederived() {
        let log = read_anchor(LOG);
        // fork rc names the child pid; the child's own getpid
        // corroborates it across the exec boundary.
        let cpid = field(mark(&log, "frk "), "rc=");
        assert!(cpid > 1, "child pid {cpid}");
        let frk = mark(&log, "frk ");
        assert_eq!(field(frk, "pv="), 0x1111, "pre-fork canary");
        let cwr = mark(&log, "cwr ");
        assert_eq!(field(cwr, "pid="), cpid, "cwr pid != fork rc");
        assert_eq!(field(cwr, "ppid="), 1, "child parentage != init");
        assert_eq!(field(cwr, "ov="), 0x1111, "child read the shared page");
        assert_eq!(field(cwr, "cv="), 0x2222, "child's own write");
        let exe = mark(&log, "exe ");
        assert_eq!(field(exe, "pid="), cpid, "exec report pid != fork rc");
        assert_eq!(field(exe, "ppid="), 1);
        assert_eq!(field(exe, "argc="), 3);
        assert_eq!(field(exe, "aok="), 1, "argv contents mismatched");
        assert_eq!(field(exe, "eok="), 1, "envp contents mismatched");
        // The blocking wait reaps the exact child and the real
        // waitpid encoding: 0x5a00 = WIFEXITED + exit(0x5a)=90.
        let wat = mark(&log, "wat ");
        assert_eq!(field(wat, "rc="), cpid, "wat reaped a different pid");
        let st = field_hex(wat, "st=");
        assert_eq!(st & 0x7f, 0, "child did not exit cleanly");
        assert_eq!(st & 0x80, 0, "core bit set");
        assert_eq!((st >> 8) & 0xff, 90, "WEXITSTATUS != 90");
        assert_eq!(field(wat, "ex="), 90, "persona's ex decode != 90");
        // The re-wait must land -ECHILD (-10): the zombie was
        // consumed; a kernel that re-reaped would differ.
        let ech = mark(&log, "ech ");
        assert_eq!(field_i64(ech, "rc="), -10, "re-wait != -ECHILD");
        // Separation: the parent's canary page never moved.
        assert_eq!(field(mark(&log, "cow "), "pv="), 0x1111);
        // The ok bit is the conjunction the parent derived.
        let all = mark(&log, "all ");
        assert_eq!(field(all, "ok="), 1);
    }

    /// Persona wiring: every syscall number is the real x86_64
    /// number, the emit path is COM1-raw (no host scripting),
    /// the go-pipe orders frk before cwr, execve targets a
    /// second binary, the wait pair + status decode + canary
    /// lifecycle are all present.
    #[test]
    fn persona_wired() {
        let init = read_anchor(INIT_C);
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_fork       57",
            "W25_SYS_execve     59",
            "W25_SYS_wait4      61",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_pipe       22",
            "W25_SYS_dup2       33",
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_close      3",
            "W25_SYS_exit_group 231",
            "#define WNOHANG      1",
            "syscall",
        ] {
            assert!(shared.contains(needle), "shared.h missing {needle}");
        }
        for needle in [
            "fx_canary = 0x1111",
            "w25_pipe(go1)",
            "w25fx pipe fail",
            "c = w25_fork()",
            "w25fx frk fail",
            "w25_dup2(go1[0], W25_FD_GO);",
            "w25_read(W25_FD_GO, &byte, 1);",
            "fx_canary = 0x2222",
            "w25_execve(\"/bin/w25fxc\", fx_argv, fx_envp)",
            "w25fx xms",
            "w25_write(go1[1], \"g\", 1)",
            "w = w25_wait4(c, &st, 0)",
            "e = w25_wait4(c, &st, WNOHANG)",
            "(st & 0x7f) == 0",
            "(st >> 8) & 0xff",
            "xst == 90",
            "e == -10",
            "fx_canary == 0x1111",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
        // Ordering in source: the parent's frk emit precedes the
        // go-byte release; the child's gate precedes its cwr emit.
        let frk_emit = line_idx(&init, "w25fx frk rc=");
        let release = line_idx(&init, "w25_write(go1[1], \"g\", 1)");
        assert!(frk_emit < release, "go-byte released before frk emit");
        let gate = line_idx(&init, "w25_read(W25_FD_GO");
        let cwr_write = line_idx(&init, "fx_canary = 0x2222");
        assert!(gate < cwr_write, "child COW write precedes the gate");
        let ex_call = line_idx(&init, "w25_execve(");
        assert!(cwr_write < ex_call, "exec precedes the COW write");
        // The blocking wait precedes the WNOHANG re-wait.
        let w1 = line_idx(&init, "w25_wait4(c, &st, 0)");
        let w2 = line_idx(&init, "w25_wait4(c, &st, WNOHANG)");
        assert!(w1 < w2, "re-wait precedes the reap");
    }

    /// The chain is a real guest-syscall path: the pack script
    /// builds TWO distinct -nostdlib statics, the child has its
    /// own entry stack decode + emit, the executed kernel is
    /// the committed stock payload (a real Linux kernel), and
    /// no host-side stand-in can author the kernel-returned
    /// values (fork rc, wait4 status, -ECHILD).
    #[test]
    fn real_syscall_evidence() {
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("w25-fx-init.c"));
        assert!(pack.contains("w25-fx-child.c"));
        assert!(pack.contains("-nostdlib"), "persona links libc");
        assert!(pack.contains("w25fxc"), "second binary missing");
        let child = read_anchor(CHILD_C);
        // The child verifies the kernel-built stack image: argc,
        // argv strings, and the envp window at sp[argc+2].
        assert!(child.contains("sp[0]"));
        assert!(child.contains("&sp[argc + 2]"));
        assert!(child.contains("aok = argc == 3"));
        assert!(child.contains("envp[0] && envp[1] && !envp[2]"));
        assert!(child.contains("W25FX_TAG=fork-exec"));
        assert!(child.contains("W25FX_IDX=7"));
        assert!(child.contains("w25fx exe pid="));
        // Distinct failure codes: argv-side 91, envp-side 92 --
        // only the full match exits 90.
        assert!(child.contains("91") && child.contains("92"));
        // The executed kernel is the committed stock payload:
        // its banner matches the carrier's guest banner.
        let st = Command::new("grep")
            .args(["-q", "6.6.14-0-virt"])
            .arg(repo_root().join(PAYLOAD_BZ))
            .status()
            .expect("grep runs");
        assert!(
            st.success(),
            "stock payload bzImage lacks the carrier's banner"
        );
    }

    /// COW separation proof: source ordering and wire values
    /// bound a real copy-on-write / write-protect mechanism --
    /// the child read the SHARED 0x1111 before its write
    /// (ov=4369), wrote its private 0x2222 (cv=8738), and the
    /// parent's page still reads 0x1111 after the reap
    /// (pv=4369). Shared write-back is excluded: it would have
    /// left the parent at 0x2222.
    #[test]
    fn cow_separation_proof() {
        let init = read_anchor(INIT_C);
        // Parent: canary initialized BEFORE the fork.
        let set = line_idx(&init, "fx_canary = 0x1111");
        let fork = line_idx(&init, "c = w25_fork()");
        assert!(set < fork, "canary not seeded pre-fork");
        // Child: read shared (ov) -> write own (0x2222) -> read
        // back (cv); all inside the gated child arm.
        let ov = line_idx(&init, "ov = fx_canary");
        let wr = line_idx(&init, "fx_canary = 0x2222");
        let cv = line_idx(&init, "cv = fx_canary");
        assert!(ov < wr && wr < cv, "child canary sequence unordered");
        // Parent: the separation read happens AFTER the reap.
        let wait = line_idx(&init, "w25_wait4(c, &st, 0)");
        let cow = line_idx(&init, "w25fx cow pv=");
        assert!(wait < cow, "cow read precedes the reap");
        // Wire: the three observed values rule out write-back.
        let log = read_anchor(LOG);
        let cwr = mark(&log, "cwr ");
        assert_eq!(field(cwr, "ov="), 0x1111);
        assert_eq!(field(cwr, "cv="), 0x2222);
        assert_eq!(field(mark(&log, "cow "), "pv="), 0x1111);
        assert_ne!(0x1111u64, 0x2222, "canary values collapsed");
    }

    /// Leg machinery: the six counters, both counting arms
    /// (THR-fed + tail-flush mirror), the census print, and
    /// consumer `pending()` semantics (unterminated remnant
    /// only -- no double count).
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for c in [
            "w25fx_frk",
            "w25fx_cwr",
            "w25fx_exe",
            "w25fx_wat",
            "w25fx_ech",
            "w25fx_cow",
        ] {
            assert!(leg.contains(c), "leg missing counter {c}");
        }
        for c in [
            "w25fx_frk += 1",
            "w25fx_cwr += 1",
            "w25fx_exe += 1",
            "w25fx_wat += 1",
            "w25fx_ech += 1",
            "w25fx_cow += 1",
        ] {
            assert_eq!(leg.matches(c).count(), 2, "{c} not in both arms");
        }
        assert!(leg.contains("w25fx done: frk="));
        let con = read_anchor(CONSUMER_RS);
        assert!(con.contains("pub fn feed("));
        assert!(con.contains("pub fn line("));
        assert!(con.contains("pub fn pending("));
    }

    /// Stage-span re-aim: `limit: 4025` with the provenance
    /// comment -- the demand arithmetic this review re-measured
    /// live at both tips (pre-lane 119 PT_LOAD demand 136,
    /// fused 120 PT_LOAD demand 137).
    #[test]
    fn stage_span_reaim_verified() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-fork-exec)",
            "120 PT_LOAD (97+12+11)",
            "demand 137",
            "136 aim",
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1369): limit: 4025->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The denial path the re-aim protects against.
        assert!(loader.contains("exceeds declared span"));
        assert!(loader.contains("stage_demand_fits"));
    }

    /// Impl merge scope: the merge window de260a897..b202c7d21
    /// production delta is exactly the declared set -- zero
    /// kernel/src/shared bytes; impl deliverables + ledger
    /// admits present; this rev lane authored zero production
    /// bytes.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "de260a897",
            "b202c7d21",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-forkexec-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-fx-child.c".to_string(),
                "tools/linux-guest/src/w25-fx-init.c".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fork-exec |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_fork_exec\""));
        assert!(lib.contains("| w25-fork-exec |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-fork-exec/"));
        // This rev lane authored zero production bytes: the
        // window is frozen to the lane's authored commits
        // (b202c7d21..13674306c) so later first-parent merges
        // cannot drift the measurement (the head-relative
        // self-purity class that reds sibling pins at tip).
        let rev = diff_names(
            "b202c7d21",
            "13674306c",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices,
    /// source audit, suite-diff, sidecar, TRACK-U END row,
    /// lib.rs x3 admits, .gitignore negation, US-ASCII.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-fork-exec/evidence-slices.log",
            "kernel/logs/rev-w25-fork-exec/source-audit.log",
            "kernel/logs/rev-w25-fork-exec/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_fork_exec\""));
        assert!(lib.contains("| w25-fork-exec-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fork-exec-rev |"));
        assert!(tracker.contains("| w25-fork-exec |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-fork-exec/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_fork_exec;"));
        assert!(successor_admits("| w25-fork-exec-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
        let _ = anchor_path(SELF_RS);
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25FX-REV-1 (n): the `w25fx all` aggregate prints its
    /// six stage fields as compile-time literals -- the persona
    /// hardcodes `"w25fx all frk=1 cwr=1"` +
    /// `" exe=1 wat=1 ech=1 cow=1 ok="` and derives only `ok`.
    /// A double-run or a silently skipped leg prints identical
    /// stage numbers with only `ok` differing; the doc's
    /// "persona's own stage accounting" presents them as
    /// measured. FIXED: the stage numbers derive from real
    /// counters (the literal fields are gone).
    #[test]
    fn defect_n_w25fx_rev1_all_stage_fields_literal() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        // Re-anchors: the emit site + the verbatim all-line.
        // Re-aim (integrator): the `frk=1 cwr=1` / `exe=1 wat=1
        // ech=1 cow=1` literals were the defect evidence itself --
        // the F-1 fix derives every field from recorded events, so
        // the anchors move to the derived emit pieces (the format
        // fragments around the recorded-event u32 args); semantics
        // preserved.
        assert!(init.contains("veridian-ldd guest: w25fx all frk="));
        assert!(init.contains(" cwr="));
        assert!(init.contains(" exe="));
        assert!(init.contains(" wat="));
        assert!(init.contains(" ech="));
        assert!(init.contains(" cow="));
        assert!(init.contains(" ok="));
        assert!(log.contains("w25fx all frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1 ok=1"));
        // FIXED: the stage-count literals no longer hardcoded.
        assert!(
            !init.contains("all frk=1 cwr=1") && !init.contains("exe=1 wat=1 ech=1 cow=1"),
            "w25fx all stage fields still compile-time literals"
        );
    }

    /// F-W25FX-REV-2 (n): the census needle `w25fx frk ` would
    /// count the persona's `w25fx frk fail` failure line as a
    /// fork mark -- the counted prefix does not distinguish
    /// success from failure (latent: this run emitted only the
    /// success line). FIXED: the needle narrows to the success
    /// form or the fail line is excluded.
    #[test]
    fn defect_n_w25fx_rev2_frk_fail_prefix_collision() {
        let leg = read_anchor(LEG_RS);
        let init = read_anchor(INIT_C);
        // Re-anchors: the broad needle + the failure emit that
        // shares its prefix.
        assert!(leg.contains("\"w25fx frk \""));
        assert!(init.contains("w25fx frk fail"));
        // FIXED: the leg names the failure form (exclusion) or
        // the broad frk needle is gone (narrowed).
        assert!(
            leg.contains("frk fail") || !leg.contains("\"w25fx frk \""),
            "frk census needle still collides the fail line"
        );
    }

    /// F-W25FX-REV-3 (n): the frk<cwr wire ordering rests on an
    /// unchecked gate -- `w25_dup2(go1[0], W25_FD_GO);` and
    /// `w25_read(W25_FD_GO, &byte, 1);` discard both return
    /// values, so a failed dup2 or a 0/-errno read lets the
    /// child emit `cwr` before the parent's `frk` and the lane
    /// would never know the ordering guarantee failed (it held
    /// this run). FIXED: both gate return values are checked.
    #[test]
    fn defect_n_w25fx_rev3_go_pipe_gate_rcs_unchecked() {
        let init = read_anchor(INIT_C);
        // Re-anchors: the gate + both calls (rc-checked form).
        // Re-aim (integrator): the bare-statement spellings were the
        // defect evidence itself -- the F-3 fix checks both rcs, so
        // the anchors move to the checked call sites; semantics
        // preserved.
        assert!(init.contains("w25_pipe(go1)"));
        assert!(init.contains("w25_dup2(go1[0], W25_FD_GO) != W25_FD_GO"));
        assert!(init.contains("w25_read(W25_FD_GO, &byte, 1) != 1"));
        // FIXED: neither call stands as a discarded statement.
        assert!(
            !init.contains("w25_dup2(go1[0], W25_FD_GO);")
                && !init.contains("w25_read(W25_FD_GO, &byte, 1);"),
            "go-pipe gate rcs still unchecked"
        );
    }

    /// F-W25FX-REV-4 (m): payload provenance mislabeled -- the
    /// doc's Evidence paragraph and the impl sidecar both
    /// attribute the executed kernel to
    /// `tools/linux-guest/build.sh` ("buildroot payload"), but
    /// the carrier's own banner is Alpine `6.6.14-0-virt`,
    /// matching the committed stock `kernel/payloads/linux/
    /// bzImage` verbatim (build.sh can only emit a Buildroot
    /// linux 7.1.13 -- it never produces the Alpine image).
    /// Sibling w25-rtc-wallclock names the same payload
    /// honestly. FIXED: both surfaces name the Alpine stock
    /// payload as the bzImage provenance.
    #[test]
    fn defect_m_w25fx_rev4_payload_provenance_mislabeled() {
        let doc = read_anchor(LANE_DOC);
        let side = read_anchor(LANE_SIDECAR);
        let log = read_anchor(LOG);
        // Re-anchors: the mislabel on both surfaces + the real
        // banner on the wire and in the stock payload.
        assert!(doc.contains("buildroot payload"));
        assert!(doc.contains("tools/linux-guest/build.sh"));
        assert!(side.contains("tools/linux-guest/build.sh"));
        assert!(log.contains("Linux version 6.6.14-0-virt"));
        let st = Command::new("grep")
            .args(["-q", "6.6.14-0-virt"])
            .arg(repo_root().join(PAYLOAD_BZ))
            .status()
            .expect("grep runs");
        assert!(st.success(), "stock payload lacks the banner");
        // FIXED: both surfaces name the executed kernel as the
        // Alpine stock payload.
        let doc_ok = doc.contains("Alpine 6.6.14") || doc.contains("kernel/payloads/linux/bzImage");
        let side_ok = side.contains("Alpine") || side.contains("kernel/payloads/linux/bzImage");
        assert!(
            doc_ok && side_ok,
            "payload provenance still mislabeled (doc={doc_ok} sidecar={side_ok})"
        );
    }

    /// F-W25FX-REV-5 (n): the TRACK-U `| w25-fork-exec |`
    /// scope cell enumerates the lane's authored surfaces but
    /// omits the `.gitignore` negations -- every w25 sibling
    /// row names them. FIXED: the row names the .gitignore
    /// negation.
    #[test]
    fn defect_n_w25fx_rev5_tracker_gitignore_missing() {
        let tracker = read_anchor(TRACKER);
        let gi = read_anchor(GITIGNORE);
        // Re-anchors: the row and the negations exist.
        assert!(gi.contains("!kernel/logs/w25-fork-exec/**/*.log"));
        assert!(gi.contains("!kernel/logs/w25-fork-exec/**/*.txt"));
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-fork-exec |"))
            .expect("impl tracker row");
        assert!(row.contains("Re-aim (w25-fork-exec)"));
        // FIXED: the row names the .gitignore negation like its
        // siblings do.
        assert!(
            row.contains("gitignore"),
            "tracker row still omits the .gitignore negations"
        );
    }
}
