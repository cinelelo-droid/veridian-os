//! Lane `rev/pm-failure-domain-1` (r_rev_pm_failure_domain): the
//! independent HOSTILE review of the merged lane
//! `feat/pm-failure-domain` (commit `61927347`, merge `8791f43a`,
//! report `docs/tracku/PM-FAILURE-DOMAIN.md`). Reviewed at
//! `hoplite/parion-f1e092d0` tip `8791f43a`.
//! Report `docs/audits/REV-PM-FAILURE-DOMAIN.md`; verdict REVISE —
//! `0c/0M/2m/4n`; commit style `pm-failure-domain-rev-1: ×N`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them):
//!   * The Faulted-park claim is TRUE: `park_faulted` stamps
//!     `EXIT_CLASS_FAULTED<<32 | vector | err<<8` BEFORE
//!     `block_current(ThreadState::Faulted)` — no `dying`, no unbind,
//!     CSpace root retained — so the janitor's `tcb_bind_thread` probe
//!     on a parked pm succeeds and the notify is refused
//!     `LEASE_OWNER_LIVE`. The `tcb_delete` is the only death-proof
//!     (erase clears the tid binding → probe fails → row tombstones).
//!   * Ordering is synchronous: pop → `PM_LOST` latch → `[init] PM
//!     LOST` → `tcb_delete` → `OP_NOTIFY_EXIT`. The notify cannot
//!     precede the delete, and the janitor re-proves on arrival — the
//!     hint is never trusted.
//!   * Reachability: exactly one init thread (arg0 1|3, mutually
//!     exclusive at kernel spawn) reaches `watch_pm()` post
//!     `signal_bootcheck_ready()`; every in-tree userland thread is
//!     priority 128 with RR inside the level — contention delays, never
//!     starves; the poll is the loop body's unconditional head.
//!   * The 400 ms arm is real: `arm_ipc_timeout_from_frame` reads r15
//!     and refused-arm returns typed `SYS_ERR_IPC_TIMEOUT`; but it
//!     re-arms at EVERY blocking leg inside SYS_CALL (8 sites) — the
//!     budget is per-leg, ~800 ms worst per fire (nit, not defect).
//!   * No-respawn bound holds: band TCB/CNode/stage slots live in pm's
//!     root for the domain's lifetime — revoking the root cascades to
//!     the fleet; pm is verified single-threaded.
//!   * The notify is belt-and-suspenders: `lookup`'s per-hit consult
//!     already tombstones a dead-owner row in place — the delete alone
//!     carries the unwedge guarantee.
//!
//! Filed (defect pins assert CURRENT truth so a corrective flips
//! them — Re-aim (pm-failure-domain-r1): R-PFD-1/2 closed by
//! corr/pm-failure-domain-r1, so both defect pins below now assert
//! the post-fix truth):
//! R-PFD-1 (m): `let _ = tcb_delete(PM_TCB_SLOT)` discards a failable
//!      door's result after `PM_LOST` is already latched and before an
//!      unconditional `pm failure handled` print. `SYS_TCB_DELETE`
//!      fail-closes on `switch_out_pending` / `q.current` /
//!      `is_migrating` / `active_vcpu` / `pending_exit_committed`;
//!      `park_faulted` publishes the record before the park's switch
//!      completes, so on SMP a remote-core poll can hit a transient
//!      refusal — the lease then probes LIVE forever with NO retry and
//!      a false success marker. TCG evidence is `-smp 1`-pinned; the
//!      kernel's concurrency model is not.
//! R-PFD-2 (m): "init's own death is machine-fatal by construction"
//!      overstates — a faulted watch thread parks `Faulted` like any
//!      domain thread; the machine runs on silently with the watch and
//!      the spawn surface dead. Honest bound: unwatched and
//!      unrecoverable.
//! Nits (pinned where bindable): per-leg deadline re-arm; notify
//!      redundant with the per-hit consult; a terminal record is not
//!      irrevocable (FAULT_REPLY can un-park — unreachable: init holds
//!      the only pm TCB cap); the vspace reclaim is best-effort
//!      (`destroy_vspace` can retain, logged) conditioned on
//!      single-binder pm.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_PM: &str = "init/src/pm_delegation.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const LOADER: &str = "kernel/src/loader/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const ISR: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const REG: &str = "registry/src/main.rs";
    const PM_MAIN: &str = "pm/src/main.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const DOC: &str = "docs/tracku/PM-FAILURE-DOMAIN.md";
    const REPORT: &str = "docs/audits/REV-PM-FAILURE-DOMAIN.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-pm-failure-domain-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    fn section<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src
            .find(start)
            .unwrap_or_else(|| panic!("missing marker {start}"));
        let e = src[s + start.len()..]
            .find(end)
            .map(|i| s + start.len() + i)
            .unwrap_or(src.len());
        &src[s..e]
    }

    /// SOUND: the Faulted-park claim is mechanism-true — the record is
    /// stamped before the park, the thread stays bound and root-carrying,
    /// so the janitor's bind probe reads LIVE; only the delete erases
    /// the tid and fails the probe.
    #[test]
    fn faulted_park_probes_live_delete_is_the_proof() {
        let isr = read_anchor(ISR);
        let park = section(&isr, "fn park_faulted", "fn ");
        let stamp = park
            .find("record_exit_status")
            .expect("park_faulted does not stamp the record");
        let block = park
            .find("block_current")
            .expect("park_faulted does not park");
        assert!(stamp < block, "record must be stamped before block_current");
        assert!(
            park.contains("ThreadState::Faulted"),
            "park_faulted must park Faulted"
        );
        assert!(
            !park.contains("dying"),
            "park_faulted must NOT set dying — that is the whole claim"
        );
        let reg = read_anchor(REG);
        for k in [
            "REGISTRY_PROBE_TCB_SLOT",
            "LEASE_OWNER_LIVE",
            "tcb_bind_thread",
            "tombstone",
        ] {
            assert!(reg.contains(k), "registry missing {k}");
        }
        let sys = read_anchor(SYS);
        assert!(
            sys.contains("dying or gone"),
            "bind refusal must name dying-or-gone — the probe's two fail legs"
        );
    }

    /// SOUND: the watch's transition is strictly ordered pop → latch →
    /// marker → delete → notify, all inside `if word != u64::MAX`.
    #[test]
    fn watch_ordering_is_synchronous() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        let pop = watch.find("tcb_exit_status(PM_TCB_SLOT)").unwrap();
        let gate = watch.find("word != u64::MAX").unwrap();
        let latch = watch.find("PM_LOST) = true").unwrap();
        let marker = watch.find("PM LOST").unwrap();
        let del = watch.find("tcb_delete(PM_TCB_SLOT)").unwrap();
        let notif = watch.find("notify_pm_exit(tid)").unwrap();
        assert!(pop < gate, "pop must precede the terminal gate");
        assert!(
            gate < latch && latch < marker && marker < del && del < notif,
            "order must be gate → latch → marker → delete → notify"
        );
        assert!(watch.ends_with("yield_now();\n    }\n") || watch.contains("yield_now();"));
        assert!(src.contains("PM_TCB_SLOT"), "PM_TCB_SLOT missing");
    }

    /// SOUND: exactly one init thread reaches the watch, at priority
    /// 128 like the whole fleet — RR cannot starve it.
    #[test]
    fn watch_reachability_single_provisioner_equal_priority() {
        let m = read_anchor(INIT_MAIN);
        let gate = m.find("arg0 == 1 || arg0 == 3").expect("no role gate");
        let ready = m
            .find("signal_bootcheck_ready();")
            .expect("no ready signal call");
        let watch = m
            .find("pm_delegation::watch_pm()")
            .expect("no watch_pm call");
        assert!(
            gate < ready && ready < watch,
            "gate must precede ready signal, which precedes the watch"
        );
        let l = read_anchor(LOADER);
        for k in [
            "(\"init-rx\", 0u64)",
            "(\"init-tx\", 1u64)",
            "(\"init-r01b3\", 3u64)",
        ] {
            assert!(
                flat(&l).contains(&flat(k)),
                "loader role literal {k} missing"
            );
        }
        assert!(
            flat(&l).contains("create_user_thread("),
            "loader spawn call missing"
        );
        let s = read_anchor(SCHED);
        assert!(
            s.contains("256") || s.contains("PRIORITY_LEVELS"),
            "scheduler priority levels missing"
        );
    }

    /// SOUND: the deadline arm is real and per-leg — r15 arms at EVERY
    /// blocking point inside SYS_CALL; refused arm returns the typed
    /// timeout, never hangs.
    #[test]
    fn notify_deadline_armed_per_leg() {
        let src = read_anchor(INIT_PM);
        let notify = section(&src, "fn notify_pm_exit", "\n}\n");
        assert!(
            notify.contains("WATCH_NOTIFY_DEADLINE_US"),
            "deadline constant not threaded into the notify asm"
        );
        assert!(
            src.contains("400_000"),
            "400_000us deadline constant missing"
        );
        for k in [
            "inout(\"r15\")",
            "OP_NOTIFY_EXIT",
            "in(\"rsi\")",
            "\"r10\"",
            "\"r8\"",
        ] {
            assert!(notify.contains(k), "notify asm missing {k}");
        }
        let sys = read_anchor(SYS);
        assert!(sys.contains("arm_ipc_timeout_from_frame"));
        assert!(sys.contains("SYS_ERR_IPC_TIMEOUT"));
        let call_arm = section(&sys, "SYS_CALL => {", "SYS_REPLY_RECV => {");
        let arms = call_arm.matches("arm_ipc_timeout_from_frame").count();
        assert!(
            arms >= 2,
            "SYS_CALL must re-arm the deadline per blocking leg (found {arms})"
        );
    }

    /// SOUND: the notify is belt-and-suspenders — `lookup`'s per-hit
    /// consult re-probes the owner and tombstones a dead-owner row in
    /// place, so a lost notify never leaves `pm` minting stale caps.
    #[test]
    fn lookup_consult_tombstones_dead_owners() {
        let reg = read_anchor(REG);
        let lookup = section(&reg, "fn lookup", "\n    fn ");
        assert!(lookup.contains("tcb_bind_thread"), "lookup must probe");
        assert!(
            lookup.contains("tombstone"),
            "lookup must tombstone dead owners"
        );
    }

    /// SOUND: the no-respawn bound — band objects live in pm's root,
    /// pm is single-threaded, and the watch never respawns nor revokes
    /// pm's root CNode.
    #[test]
    fn no_respawn_cascade_bound_holds() {
        let d = read_anchor(DOOR);
        assert!(
            d.contains("band.tcb_slot") || d.contains(".tcb_slot"),
            "band TCB slot under pm root missing"
        );
        assert!(d.contains("revoke_band"), "revoke_band missing");
        let p = read_anchor(PM_MAIN);
        assert!(
            p.contains("one thread") || p.contains("single thread"),
            "pm single-thread claim missing"
        );
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        assert!(
            !watch.contains("spawn_pm") && !watch.contains("revoke"),
            "watch must never respawn nor revoke"
        );
        assert!(src.contains("PM_CNODE_SLOT"), "PM_CNODE_SLOT decl missing");
        assert!(
            !src.contains("cnode_revoke(PM_CNODE_SLOT"),
            "init must never revoke pm's root CNode"
        );
    }

    /// DEFECT R-PFD-1 (m) — FIXED (Re-aim (pm-failure-domain-r1)):
    /// the pin now asserts the post-fix truth. The delete is no
    /// longer swallowed: it is re-polled once per yield until it
    /// lands (the refusal gates are transient for a Faulted park —
    /// the parked thread's save completes), and the handled marker
    /// plus the notify are gated on the confirmed delete behind
    /// `PM_DELETED`; a refusal prints distinctly, never as handled.
    #[test]
    fn r_pfd_1_delete_result_swallowed() {
        let src = read_anchor(INIT_PM);
        // Re-aim (pm-failure-domain-r1): the swallow is gone — the
        // delete result is tested and retried per yield.
        assert!(
            !src.contains("let _ = tcb_delete(PM_TCB_SLOT);"),
            "swallowed delete returned — R-PFD-1 regressed"
        );
        let del = src
            .find("if tcb_delete(PM_TCB_SLOT) != u64::MAX")
            .expect("the delete's result is no longer checked");
        let mark = src
            .find("PM_DELETED) = true")
            .expect("no post-delete handled latch");
        let notif = src.find("notify_pm_exit(tid)").unwrap();
        let handled = src.find("pm failure handled").unwrap();
        assert!(
            del < mark && mark < notif && notif < handled,
            "marker + notify must fire only after the confirmed delete"
        );
        assert!(
            src.contains("pm delete refused"),
            "a refused delete must print distinctly — never handled"
        );
        let s = read_anchor(SCHED);
        for k in [
            "switch_out_pending",
            "is_migrating",
            "pending_exit_committed",
        ] {
            assert!(s.contains(k), "delete refusal gate {k} missing");
        }
    }

    /// DEFECT R-PFD-2 (m) — FIXED (Re-aim (pm-failure-domain-r1)):
    /// the pin now asserts the honest bound — "machine-fatal" is
    /// gone; init's death is documented as silent and unrecoverable.
    #[test]
    fn r_pfd_2_machine_fatal_overclaim() {
        let doc = read_anchor(DOC);
        assert!(
            !doc.contains("machine-fatal"),
            "machine-fatal overclaim returned — R-PFD-2 regressed"
        );
        assert!(
            doc.contains("silent and unrecoverable"),
            "the honest init-death bound is missing"
        );
        let isr = read_anchor(ISR);
        assert!(
            !section(&isr, "fn park_faulted", "fn ").contains("init"),
            "park_faulted must not special-case init — it is silent death"
        );
    }

    /// SOUND boundary: the in-flight-caller wedge is real and the
    /// retract (door-endpoint destroy) rides the fleet-kill path the
    /// lane rejects — documented residual, not a defect.
    #[test]
    fn in_flight_callers_wedge_is_the_documented_residual() {
        let s = read_anchor(SCHED);
        for k in ["reply_thread", "reply_owed", "blocked_on"] {
            assert!(s.contains(k), "delete-time reply cleanup {k} missing");
        }
        let doc = read_anchor(DOC);
        assert!(doc.contains("in-flight"), "doc must own the wedge residual");
    }

    /// Deliverables: audit report names the findings, the ledger END
    /// row, the sidecar fields, the lib.rs END decl, the MODS/ROWS
    /// admits.
    #[test]
    fn deliverables_present() {
        let report = read_anchor(REPORT);
        for k in ["R-PFD-1", "R-PFD-2", "REVISE"] {
            assert!(report.contains(k), "audit report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-failure-domain-rev-1 |") || successor_admits(last),
            "pm-failure-domain-rev-1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(REPORT).exists(), "audit report missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_pm_failure_domain;").count(),
            1,
            "r_rev_pm_failure_domain declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_pm_failure_domain;"
                || successor_admits(last_mod.trim()),
            "r_rev_pm_failure_domain is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_pm_failure_domain"),
            "MODS missing r_rev_pm_failure_domain"
        );
        assert!(
            successor_admits("| pm-failure-domain-rev-1 |"),
            "ROWS missing | pm-failure-domain-rev-1 |"
        );
    }
}
