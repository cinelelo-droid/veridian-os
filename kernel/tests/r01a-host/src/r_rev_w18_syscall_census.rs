//! Pins for lane `rev-w18-syscall-census` -- the hostile
//! independent review of `feat/w18-syscall-census` (PR #248,
//! merged at `4652a1706388d741396753fc28a5842d572a7db5`; report
//! `kernel/logs/rev-w18-syscall-census/REVIEW-W18-SYSCALL-CENSUS.md`,
//! verdict **REVISE** -- 0c/0M/1m/2n). Every claim re-derived from
//! source, the committed artifacts, and the guest image
//! (`kernel/payloads/linux/bzImage` -> extracted vmlinux),
//! independently of the impl lane's own `r_w18_syscall_census`
//! table.
//!
//!   * canonical log re-derived -- 67,236 lines, sha256
//!     ff003e87e94eead305af302a4dece2f4d071907bfdadcabf743ff91cdd
//!     4cf1bb, the parked pid1 frame + walk-done + sampler-empty
//!     + first-ret sentinel + userspace-bound census lines all
//!     verbatim.
//!   * in-flight verdict re-derived -- the vmlinux anchors the doc
//!     cites decode byte-for-byte: entry_SYSCALL_64 @0x81a00040
//!     pushes $-38 into regs->ax then %rax into orig_ax;
//!     do_syscall_64 @0x819ce140 bounds at `cmp $0x1c6` (index
//!     453) and writes regs->ax at 0x819ce1a0 only post-dispatch;
//!     table[230]=0x8116f590 is a real __x64_sys_clock_nanosleep
//!     reading di@0x70/si@0x68/dx@0x60/r10@0x38 -- exactly the
//!     frame's fields. ax=-38 means IN FLIGHT.
//!   * admit gates SOUND -- the exception-frame hypothesis is
//!     refuted on this image: every idtentry class lands orig_ax=-1
//!     in the completed frame (no-code stubs `push $-1`;
//!     error-code stubs `mov 0x78(%rsp),%rsi` then
//!     `movq $-1,0x78(%rsp)` -- extract-then-clean), so a kernel
//!     exception atop a syscall can only mask, never forge.
//!   * TSC-deadline boundary re-derived -- lvtt=0x400ec armed and
//!     unmasked at the bound, 53 w0x6e0 arms ending 0x3ad0a00c80,
//!     15 printed vec=0xec deliveries under the cap, and the
//!     consumer.rs model anchors tsc_accum at the armed deadline
//!     and fires on the next serviced tick.
//!   * scope verified -- the subject merge pair
//!     `4652a1706^1..4652a1706` touches only the whitelisted lane
//!     files; zero kernel/src + shared bytes, and the lane's own
//!     machinery tokens live only in test-domain vmm_smoke.
//!   * F-W18SC-REV-1 (m) -- the `first_ret`/`nr_err` errno-band arm
//!     counts ax >= 0xfffffffffffff001 on a LIVE frame, which
//!     includes the -38 (-ENOSYS) entry stamp the lane itself
//!     proves means "in flight": the first in-flight sample on any
//!     run stamps a phantom staged error. Corrected state: the arm
//!     excludes the entry stamp and the doc names the residual
//!     bound (a genuine -ENOSYS completion is unobservable by the
//!     live-frame method).
//!   * F-W18SC-REV-2 (n) -- `nr >= 450` rejects the verified table
//!     top: the table admits indices 0..=453 (doc's own `nr>453`
//!     ni bound); nrs 450-453 are silently unsampled by the
//!     sampler (the walk prints them honestly).
//!   * F-W18SC-REV-3 (n) -- `for _ in 0..24u8` over init_task.tasks
//!     with `tasks=24` printed: the count equals the cap, so an
//!     exactly-24-task guest and a truncated walk are
//!     indistinguishable. Corrected state: the walk marks
//!     truncation (sentinel-vs-cap) or names the bound.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LOG: &str = "kernel/logs/w18-syscall-census/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const IMPL_DOC: &str = "docs/tracku/W18_SYSCALL_CENSUS.md";
    const REVIEW_DOC: &str = "kernel/logs/rev-w18-syscall-census/REVIEW-W18-SYSCALL-CENSUS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w18-syscall-census.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";

    /// Slice out a function's source region between two `fn`
    /// signature openers (review-side text probe; the second needle
    /// bounds the region).
    fn fn_region<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let a = text.find(start).expect("start needle missing");
        let b = text[a + start.len()..]
            .find(end)
            .expect("end needle missing")
            + a
            + start.len();
        &text[a..b]
    }

    // === A. Green re-derivations (assert current truth) ===

    /// The committed carrier log: size + sha256 + the census lines
    /// the whole lane hangs on, all verbatim.
    #[test]
    fn canonical_log_rederived() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 67236, "canonical log line count");
        let out = Command::new("sha256sum")
            .arg(anchor_path(LOG))
            .output()
            .expect("sha256sum runs");
        let sum = String::from_utf8_lossy(&out.stdout);
        assert!(
            sum.starts_with("ff003e87e94eead305af302a4dece2f4d071907bfdadcabf743ff91cdd4cf1bb"),
            "canonical sha256 drifted: {sum}"
        );
        for needle in [
            "w15 post-userspace bound: 8192 kernel exits, last user rip=0x40ef69",
            "w15 done: kernel_hi=1 user_exits=68 init_exits=68 first_rip=0x401780 @exit=3987 last_rip=0x40ef69 exc_lines=16",
            "w18 frame pid=1 comm=0x74696e690x0 nr=230 ip=0x445d0e ax=0xffffffffffffffda di=0x0 si=0x0 dx=0x7ffcb63c2010 r10=0x7ffcb63c2010 usp=0x7ffcb63c1fc0 oncpu=0",
            "w18 walk done: tasks=24 user_frames=1",
            "w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0",
            "w18 done: samples=0 slots=0 ovf=0",
            "w18 first-ret nr=18446744073709551615 ip=0xffffffffffffffff ax=0xffffffffffffffff @exit=18446744073709551615",
            "w4 run done: exits=12289 guest_bytes=1510 unsupported_msrs=0",
        ] {
            assert!(log.contains(needle), "canonical missing {needle}");
        }
        assert_eq!(log.matches("w8 msr w0x6e0").count(), 53, "TSCD arm census");
        assert!(
            log.contains("w8 msr w0x6e0=0x3ad0a00c80"),
            "last TSCD arm value"
        );
        assert_eq!(
            log.matches("w10 inject vec=0xec exits=").count(),
            15,
            "printed vec=0xec deliveries"
        );
    }

    /// C-1: pid1's frame is an in-flight clock_nanosleep dispatch.
    /// The doc's vmlinux claims (the -38 entry stamp, the
    /// post-dispatch store site, the table top, the table[230]
    /// handler) are bound as doc literals -- the byte-level
    /// re-derivation is in the review doc's C-1.
    #[test]
    fn pid1_inflight_verdict_rederived() {
        let doc = read_anchor(IMPL_DOC);
        for needle in [
            "0x819ce1a0",
            "0xffffffff8116f590",
            "__x64_sys_clock_nanosleep",
            "nr>453",
            "IN FLIGHT",
            "0xffffffffffffffda",
            "PUSH_AND_CLEAR_REGS",
            "TASK_INTERRUPTIBLE",
        ] {
            assert!(doc.contains(needle), "impl doc missing {needle}");
        }
        // The parked frame's own claim: nr=230 with ax=-38.
        let log = read_anchor(LOG);
        let frame = "w18 frame pid=1 comm=0x74696e690x0 nr=230 \
                     ip=0x445d0e ax=0xffffffffffffffda";
        assert!(log.contains(frame), "parked pid1 frame drifted");
        // No staged-error frame was ever observed: first_ret stays
        // the all-MAX sentinel.
        assert!(
            log.contains(
                "w18 first-ret nr=18446744073709551615 ip=0xffffffffffffffff \
                 ax=0xffffffffffffffff @exit=18446744073709551615"
            ),
            "first_ret sentinel drifted"
        );
    }

    /// C-2/C-3: the sampler's admit gates are the claimed shape on
    /// the running task's stack top -- cs==0x33, orig_ax nr bound,
    /// ring-3 ip/usp -- and its zero-count census is honest.
    #[test]
    fn admit_gates_and_walk_anchors_verbatim() {
        let leg = read_anchor(LEG_RS);
        let sample = fn_region(&leg, "fn w18_frame_sample(", "fn w18_slots_live(");
        for needle in [
            "let top = (rsp | 0x3fff).wrapping_add(1);",
            "let regs = top.wrapping_sub(PT_REGS);",
            "w9_read_lin_u64(gmap, cr3, regs + 136)",
            "if cs & 0xffff != 0x33",
            "w9_read_lin_u64(gmap, cr3, regs + 120)",
            "nr >= 450 || ip >= 0x8000_0000_0000 || usp >= 0x8000_0000_0000",
            "c.samples += 1;",
            "c.nr_done[c.slots[s][1] as usize] += 1;",
        ] {
            assert!(sample.contains(needle), "sampler missing {needle}");
        }
        // The task walk's Alpine anchors, verbatim.
        let walk = fn_region(&leg, "fn w18_frame_walk(", "w18 walk done: tasks=");
        for needle in [
            "const INIT_TASK: u64 = 0xffff_ffff_8240_a900;",
            "const TASKS: u64 = 1256;",
            "const PID: u64 = 1456;",
            "const STACK: u64 = 32;",
            "const ON_CPU: u64 = 52;",
            "const COMM: u64 = 2016;",
            "const THREAD_SIZE: u64 = 0x4000;",
            "const PT_REGS: u64 = 168;",
            "for _ in 0..24u8",
            "if node == sentinel || node < 0xffff_8000_0000_0000",
            "cs & 0xffff == 0x33",
            "w18 frame pid=",
        ] {
            assert!(walk.contains(needle), "walk missing {needle}");
        }
        let log = read_anchor(LOG);
        assert!(
            log.contains("w18 done: samples=0 slots=0 ovf=0"),
            "sampler census drifted"
        );
        assert!(
            log.contains("w18 walk done: tasks=24 user_frames=1"),
            "walk census drifted"
        );
    }

    /// C-5: the park-expiry boundary is the guest's TSC-deadline
    /// clockevent -- the leg's model anchors tsc_accum at the armed
    /// deadline and fires on the next serviced tick.
    #[test]
    fn tsc_deadline_boundary_rederived() {
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "LAPIC_TSCD_MSR => {",
            "self.tsc_deadline = value;",
            "self.tsc_accum = value;",
            "(lvtt >> 17) & 0b11",
            "self.tsc_accum >= self.tsc_deadline",
        ] {
            assert!(consumer.contains(needle), "lapic model missing {needle}");
        }
        let log = read_anchor(LOG);
        assert!(
            log.contains("w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0"),
            "bound lapic census drifted"
        );
    }

    /// C-6: the subject lane's merge pair touches only the
    /// whitelisted lane files -- zero kernel/src, shared, tools
    /// bytes -- and the census machinery lives only in test-domain
    /// vmm_smoke.
    #[test]
    fn scope_zero_production_bytes() {
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args([
                "diff",
                "--name-only",
                "4652a1706388d741396753fc28a5842d572a7db5^1",
                "4652a1706388d741396753fc28a5842d572a7db5",
            ])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "subject merge diff runs");
        let names = String::from_utf8_lossy(&diff.stdout);
        const ALLOWED: &[&str] = &[
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W18_SYSCALL_CENSUS.md",
            "kernel/logs/solo-integration/w18-syscall-census.cmd.txt",
            "kernel/logs/w18-syscall-census/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w18-syscall-census/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w18_syscall_census.rs",
            "vmm_smoke/src/linux_leg.rs",
        ];
        for line in names.lines() {
            assert!(
                ALLOWED.contains(&line),
                "subject merge touched a non-lane file: {line}"
            );
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")),
                "subject merge touched production: {line}"
            );
        }
        // The census machinery is test-domain only: its tokens must
        // not appear under kernel/src or shared.
        for top in ["kernel/src", "shared"] {
            let dir = root.join(top);
            if !dir.is_dir() {
                continue;
            }
            let mut stack = vec![dir];
            while let Some(d) = stack.pop() {
                for e in std::fs::read_dir(&d).expect("dir unreadable") {
                    let p = e.unwrap().path();
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                        continue;
                    }
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    for needle in [
                        "w18_frame_sample",
                        "W18Census",
                        "w18_frame_walk",
                        "w18_slots_live",
                    ] {
                        assert!(
                            !bytes.windows(needle.len()).any(|w| w == needle.as_bytes()),
                            "{top} carries census bytes: {:?}",
                            p
                        );
                    }
                }
            }
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "struct W18Census",
            "fn w18_frame_sample(",
            "fn w18_frame_walk(",
        ] {
            assert!(leg.contains(needle), "census machinery absent: {needle}");
        }
    }

    // === B. Expected-red defect pins (assert the CORRECT state) ===

    /// F-W18SC-REV-1 (m): the errno-band arm counts
    /// `ax >= 0xffff_ffff_ffff_f001` on a live frame -- and the
    /// -38 (-ENOSYS) entry stamp sits inside that band. The first
    /// in-flight frame this sensor ever admits stamps a phantom
    /// `first_ret`/`nr_err` for a return that never happened --
    /// contradicting the lane's own verified ax=-38=in-flight
    /// analysis. Corrected state: the band arm excludes the entry
    /// stamp (`ffda`/`ENOSYS` appears in the arm's logic) and the
    /// impl doc names the residual bound (a genuine -ENOSYS
    /// completion is unobservable by the live-frame method).
    #[test]
    fn defect_m_w18sc_rev1_entry_stamp_is_not_a_staged_error() {
        let leg = read_anchor(LEG_RS);
        let sample = fn_region(&leg, "fn w18_frame_sample(", "fn w18_slots_live(");
        assert!(
            sample.contains("0xFFFF_FFFF_FFFF_F001") || sample.contains("0xffff_ffff_ffff_f001"),
            "errno-band arm removed instead of fixed"
        );
        let lower = sample.to_lowercase();
        let excludes = lower.contains("ffda") || lower.contains("enosys");
        assert!(
            excludes,
            "F-W18SC-REV-1: the errno-band arm still admits the -38 \
             entry stamp as a staged error return"
        );
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("unobservable") || doc.contains("indistinguishable"),
            "F-W18SC-REV-1: doc never names the -ENOSYS-completion \
             bound the corrected sensor leaves"
        );
    }

    /// F-W18SC-REV-2 (n): `nr >= 450` rejects the real table top --
    /// the doc's own verified bound is `nr>453` (do_syscall_64's
    /// `cmp $0x1c6`), so nrs 450-453 are silently unsampled by the
    /// live sampler. Corrected state: the admit gate covers the
    /// guest's table top (the gate cites 453/454) or names the
    /// 450-453 exclusion as a bound.
    #[test]
    fn defect_n_w18sc_rev2_admit_bound_below_table_top() {
        let leg = read_anchor(LEG_RS);
        let sample = fn_region(&leg, "fn w18_frame_sample(", "fn w18_slots_live(");
        assert!(
            sample.contains("453") || sample.contains("454"),
            "F-W18SC-REV-2: nr admit bound still below the verified \
             table top (index 453)"
        );
    }

    /// F-W18SC-REV-3 (n): `w18 walk done: tasks=24` is exactly the
    /// `for _ in 0..24u8` cap -- an exactly-24-task guest and a
    /// truncated walk print the identical line. Corrected state:
    /// the walk marks truncation (cap/sentinel discharged into the
    /// print) or names the cap bound.
    #[test]
    fn defect_n_w18sc_rev3_walk_cap_indistinguishable() {
        let leg = read_anchor(LEG_RS);
        let walk = fn_region(&leg, "fn w18_frame_walk(", "fn w15_lin(");
        let marks = walk.contains("trunc") || walk.contains("cap");
        assert!(
            marks,
            "F-W18SC-REV-3: tasks=24 equals the 24-iteration walk \
             cap; truncation is still indistinguishable from a \
             full chain"
        );
    }

    /// Review-lane bookkeeping: doc US-ASCII + verdict + finding
    /// ids, TRACK-U row, lib.rs x3 admits, .gitignore negation,
    /// sidecar, successor-admit hatches, and this lane's own
    /// read-only scope in the working tree.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W18SC-REV-1",
            "F-W18SC-REV-2",
            "F-W18SC-REV-3",
            "4652a1706388d741396753fc28a5842d572a7db5",
            "6ab190799ce7adc3479fe7a09ab246f8b9685d28",
            "ff003e87e94eead305af302a4dece2f4d071907bfdadcabf743ff91cdd4cf1bb",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(doc.is_ascii(), "review doc must be US-ASCII");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w18-syscall-census-rev |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w18_syscall_census\"",
            "\"| w18-syscall-census-rev |\"",
            "pub mod r_rev_w18_syscall_census;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["rev-w18-syscall-census", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/rev-w18-syscall-census/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_rev_w18_syscall_census;"));
        assert!(successor_admits("| w18-syscall-census-rev |"));
        // Read-only scope: the working tree must carry no
        // production byte modified relative to HEAD.
        let root = repo_root();
        let diff = Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["diff", "--name-only", "HEAD"])
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "working-tree diff runs");
        for line in String::from_utf8_lossy(&diff.stdout).lines() {
            assert!(
                !(line.starts_with("kernel/src/")
                    || line.starts_with("shared/")
                    || line.starts_with("tools/")
                    || line.starts_with("vmm_smoke/")),
                "working tree carries a production byte: {line}"
            );
        }
    }
}
