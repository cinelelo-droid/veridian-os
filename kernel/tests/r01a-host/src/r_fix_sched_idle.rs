//! W25-SCHED-IDLE lane -- the kernel-src grant closing the three
//! findings the static audit ledger (docs/tracku/AUDIT_FINDINGS.md)
//! assigned `w25-sched-idle | IN-LANE` (the w25-vmm-atomicity /
//! dma-record-fix precedent; F-INT-01 == F-SCHED-1 and F-INT-02 ==
//! F-SCHED-2 ride the same closures):
//!
//!   F-SCHED-1 (P1, idle lost wakeup) -- `ap_idle_loop` restored
//!     interrupts between the ready recheck and `hlt`: an IPI or
//!     timer IRQ landing in that window enqueued work the CPU then
//!     slept past until the NEXT interrupt. The decide-and-halt
//!     region now runs with interrupts disabled end to end: lock +
//!     mailbox drain + `ready_count` read, pull-IPI send, a second
//!     drain + `ready_count` recheck (a remote CPU's enqueue needs
//!     no local IRQ), and only then `sti` immediately followed by
//!     `hlt` -- the architecturally atomic idle protocol (delivery
//!     stays inhibited until the instruction after `sti`, so `hlt`
//!     enters with any window-latched IRQ pending and its delivery
//!     wakes the CPU). NMI residual: the NMI handler is leaf-only
//!     and never enqueues ready work, so no wakeup source escapes
//!     the protocol. An IF=0 entry (the standing WARNING case) never
//!     halts -- it spins the loop with state as the caller left it.
//!
//!   F-SCHED-2 (P2, stale elapsed charge) -- `timer_tick`'s
//!     lock-fail re-arm programmed 10us but never recorded it, so
//!     the next held tick charged the stale `q.last_programmed_delay`
//!     and every interval elapsed under contention was lost.
//!     `X86Timer::set_oneshot` -- the single funnel every arming
//!     rides -- now shadows each arm into `LAST_ONESHOT_US[cpu]`
//!     (indexed by the LAPIC-owning CPU); the fail path carries the
//!     fired interval into `UNACCOUNTED_TICK_US[cpu]` before the
//!     10us re-arm (whose own shadow write lands inside
//!     `set_oneshot`); a held tick charges `last_oneshot_us(cpu)`
//!     plus the carried backlog -- real elapsed time.
//!     `q.last_programmed_delay` stays the under-lock armed-point
//!     record `timer_rearm::head_needs_oneshot` consults.
//!
//!   F-SYS-POLICY-02 (P2, partial commit) -- `SYS_POLICY_INJECT`
//!     wrote `sched_ctx.{budget,period,remaining}` under the thread
//!     hold, dropped it, then let `set_thread_priority` fail after
//!     the commit -- an Err left the policy half-applied. The only
//!     fallible step now precedes the sched_ctx write: the priority
//!     set runs first (its validation does not consult the new
//!     budget values) and the budget tuple commits under a fresh
//!     hold with the incarnation re-verified, so an Err path never
//!     carries committed sched_ctx state.
//!
//! Scope: kernel/src bytes limited to sched/scheduler.rs +
//! arch/x86_64/mod.rs (the timer wrapper the fail path calls) +
//! syscall/mod.rs's `sys_policy_inject` -- the dispatch's grant.
//! Everything else is records/test-domain: this pin file, the lane
//! doc + sidecar + gate logs, lib.rs x3 admits, TRACK-U END row,
//! .gitignore negations.
//!
//! Lane doc `docs/tracku/W25_SCHED_IDLE.md`; sidecar
//! `kernel/logs/solo-integration/w25-sched-idle.cmd.txt`; gate logs
//! `kernel/logs/w25-sched-idle/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_sched_idle.rs";
    /// The lane's own content head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "PENDING_UNTIL_CONTENT_COMMIT";
    const BASE: &str = "8c695e05a";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const ARCH_MOD_RS: &str = "kernel/src/arch/x86_64/mod.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SCHED_IDLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sched-idle.cmd.txt";
    const MARK: &str = "sched-idle";

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Byte offset of `needle` inside `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle).expect("needle missing")
    }

    /// `needle`'s brace-balanced body inside `text` (handles nested
    /// fn bodies -- the `\n}\n` idiom undershoots inside impls).
    fn body(text: &str, needle: &str) -> String {
        let start = text
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} missing"));
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed body for {needle}")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths...>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-SCHED-1: the idle decide-and-halt region is
    //        interrupt-atomic via the sti;hlt protocol.

    /// `ap_idle_loop` keeps interrupts disabled from the ready
    /// recheck through the pull-IPI send, takes a second under-lock
    /// recheck (a remote enqueue needs no local IRQ), and only then
    /// executes `sti` immediately followed by `hlt` -- the
    /// architecturally atomic idle protocol. The bare `hlt` behind a
    /// `restore_interrupts` is gone, and every path through the
    /// region either re-enables or halts atomically.
    #[test]
    fn f_sched_1_sti_hlt_protocol() {
        let sched = read_anchor(SCHED_RS);
        let idle = body(&sched, "pub fn ap_idle_loop(");
        assert!(
            idle.contains("core::arch::asm!(\"sti\", \"hlt\""),
            "the sti;hlt atomic idle protocol is absent"
        );
        // The bare `hlt` (halt after re-enable) is gone.
        assert!(
            !idle.contains("core::arch::asm!(\"hlt\""),
            "a bare hlt survives in the idle loop"
        );
        // One disable spans the whole region; the pull send and the
        // second recheck sit inside it, before the atomic halt, and
        // the restore is post-region for the work-arrived leg only.
        let disable = pos(&idle, "let irq_was_enabled = disable_interrupts();");
        let ipi = pos(&idle, "send_pull_task_ipi(");
        let halt = pos(&idle, "asm!(\"sti\", \"hlt\"");
        let restore = pos(&idle, "restore_interrupts(irq_was_enabled)");
        assert!(disable < ipi && ipi < halt && halt < restore);
        // Two mailbox drains + two ready_count reads: the entry check
        // and the post-send recheck under the same disabled window.
        assert_eq!(
            idle.matches("drain_push_mailbox(&mut q, cpu_id)").count(),
            2
        );
        assert_eq!(idle.matches("ready_count > 0").count(), 2);
        // The recheck comment binds the second drain to the window.
        assert!(idle.contains("Recheck under the same disabled window"));
        // IF=0 entry spins, never halts: the halt is gated on
        // `irq_was_enabled` and followed by `continue`.
        assert!(idle.contains("if irq_was_enabled"));
        assert!(pos(&idle, "asm!(\"sti\", \"hlt\"") < pos(&idle, "continue;"));
    }

    // === F-SCHED-2: the lock-fail re-arm records its interval, so
    //        the next held tick charges real elapsed time.

    /// `timer_tick` charges `last_oneshot_us(cpu)` (the arch shadow
    /// written at every `set_oneshot`) plus the carried backlog of
    /// intervals elapsed on lock-fail ticks; the fail path carries
    /// the fired interval before re-arming 10us.
    #[test]
    fn f_sched_2_failed_tick_accounts_elapsed() {
        let sched = read_anchor(SCHED_RS);
        let tick = body(&sched, "pub fn timer_tick(");
        // Held path: elapsed = shadow + carried backlog.
        assert!(
            tick.contains("crate::arch::x86_64::last_oneshot_us(cpu)"),
            "the held tick no longer reads the arm shadow"
        );
        assert!(
            tick.contains("UNACCOUNTED_TICK_US[cpu].swap(0"),
            "the carried backlog is not drained on a held tick"
        );
        // Fail path: the fired interval is carried BEFORE the 10us
        // re-arm (the re-arm's own shadow write lands inside
        // `set_oneshot`).
        let carry = pos(&tick, "UNACCOUNTED_TICK_US[cpu].fetch_add(fired");
        let rearm = pos(&tick, "TimerImpl::set_oneshot(10)");
        assert!(carry < rearm, "the fail path re-arms before carrying");
        // The shadow read names the interval that just fired.
        assert!(
            tick.contains("let fired = crate::arch::x86_64::last_oneshot_us(cpu);"),
            "the fail path does not read the fired interval"
        );
        // The carry buffer exists, per-queue.
        assert!(sched.contains("static UNACCOUNTED_TICK_US: [AtomicU64; CORE_QUEUE_COUNT]"));
        // `q.last_programmed_delay` stays the under-lock armed-point
        // record for `timer_rearm` consults.
        let push = body(&sched, "pub(crate) fn push_timer_event(");
        assert!(push.contains("q.last_programmed_delay"));
        let snt = body(&sched, "pub fn schedule_next_timer(");
        assert!(snt.contains("q.last_programmed_delay = delay;"));
    }

    /// The arch timer wrapper records every arm into the shadow
    /// before programming the LAPIC -- the single funnel covers the
    /// lock-fail path that cannot reach the queue field.
    #[test]
    fn f_sched_2_wrapper_shadows_every_arm() {
        let arch = read_anchor(ARCH_MOD_RS);
        let set = body(&arch, "fn set_oneshot(micros: u64)");
        assert!(set.contains("LAST_ONESHOT_US[cpu].store(micros"));
        assert!(set.contains("smp::lapic_set_oneshot(micros)"));
        assert!(arch.contains("static LAST_ONESHOT_US: [AtomicU64; smp_bootstrap_model::MAX_CPUS]"));
        assert!(arch.contains("pub fn last_oneshot_us(cpu: usize) -> u64"));
    }

    // === F-SYS-POLICY-02: the only fallible apply step precedes the
    //        sched_ctx commit.

    /// `sys_policy_inject` runs `set_thread_priority` (the only
    /// fallible step) BEFORE the budget/period/remaining commit, and
    /// the commit re-verifies the incarnation under a fresh hold.
    #[test]
    fn f_sys_policy_2_fallible_step_precedes_commit() {
        let sc = read_anchor(SYSCALL_RS);
        let pi = body(&sc, "fn sys_policy_inject(");
        let pri = pos(
            &pi,
            "scheduler::set_thread_priority(target_idx, new_pri, Some(target_gen))?",
        );
        let commit = pos(&pi, "entry.sched_ctx.budget = rules.new_budget;");
        assert!(
            pri < commit,
            "the fallible priority set no longer precedes the commit"
        );
        for needle in [
            "entry.sched_ctx.period = rules.new_period;",
            "entry.sched_ctx.remaining = rules.new_budget.min(entry.sched_ctx.remaining);",
            "entry.tcb.generation == target_gen",
        ] {
            assert!(pi.contains(needle), "POLICY_INJECT lost {needle}");
        }
        // The commit sits under a FRESH hold (the second
        // THREADS[target_idx].lock), after the priority call.
        let second_lock = pi[pri..]
            .find("let mut thread = scheduler::THREADS[target_idx].lock();")
            .map(|i| i + pri)
            .expect("the fresh hold after the priority call");
        assert!(pri < second_lock && second_lock < commit);
        // The old defect shape -- sched_ctx write before the fallible
        // call -- is gone.
        assert!(
            !pi.contains("entry.sched_ctx.budget = rules.new_budget;\n        entry.sched_ctx.period = rules.new_period;\n        entry.sched_ctx.remaining = rules.new_budget.min(entry.sched_ctx.remaining);\n\n        // Safely set priority with cap"),
            "the commit-then-fail ordering survives"
        );
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3 admits, lane
    //        doc + sidecar exist, authored surfaces US-ASCII, scope
    //        guard.

    /// kernel/src bytes are limited to the three granted surfaces;
    /// zero production bytes elsewhere; every authored file sits on
    /// the declared surfaces.
    #[test]
    fn fix_scope_defect_sites_only() {
        let mut ksrc = diff_names(&["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                ARCH_MOD_RS.to_string(),
                SCHED_RS.to_string(),
                SYSCALL_RS.to_string(),
            ],
            "kernel/src delta beyond the granted surfaces: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src.
        for dir in ["shared", "libveridian", "init", "pm", "tools", "vmm_smoke"] {
            let names = diff_names(&[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        let range = format!("{BASE}..{LANE_HEAD}");
        for l in git(&["diff", "-U0", range.as_str(), "--", TRACKER]).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-sched-idle |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            SCHED_RS,
            ARCH_MOD_RS,
            SYSCALL_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(&["."]) {
            if f.starts_with("kernel/logs/w25-sched-idle/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-sched-idle |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-sched-idle");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_sched_idle;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_sched_idle;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_sched_idle\""), "MODS admit");
        assert!(lib.contains("\"| w25-sched-idle |\""), "ROWS admit");
        // Sorted MODS seat: "r_fabric_hygiene" <
        // "r_fix_sched_idle" < "r_fix_w25_dma_record".
        let mine = line_idx(&lib, "\"r_fix_sched_idle\"");
        let prev = line_idx(&lib, "\"r_fabric_hygiene\"");
        let next = line_idx(&lib, "\"r_fix_w25_dma_record\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat (sched-family adjacent):
        // "| corr-w25-sched-attr |" < "| w25-sched-idle |" <
        // "| w25-scm-rights |".
        let my_row = line_idx(&lib, "\"| w25-sched-idle |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-sched-attr |\"");
        let next_row = line_idx(&lib, "\"| w25-scm-rights |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-SCHED-1", "F-SCHED-2", "F-SYS-POLICY-02", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_sched_idle") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
