//! r_probe_death_siblings — lane corr/probe-death-siblings:
//! the A-AVS-14 follow-up to corr/vfs-reap (F-AVS-1 "probe-is-death
//! conflation"): the audit's shared-idiom note said the same
//! R|W|G-scratch-TCB liveness oracle fed reap paths in tmpfs and
//! pm/spawn_door, and this lane found every remaining site and
//! retired it — nothing reaps without a confirmed-dead oracle.
//!
//!   * The conflation (once per domain): a scratch TCB retyped
//!     from the domain's bootstrap Untyped mints at exactly R|W|G
//!     ("X|V remain dropped"), so it can NEVER carry REVOKE — the
//!     kernel's `ensure_tcb_target_isolation` then refuses EVERY
//!     cross-root `SYS_TCB_BIND_THREAD` on AUTHORITY, not death.
//!     Every foreign tid read dead, and the sweeps reaped live
//!     holders: live sessions (tmpfs/vfs), live band epochs and
//!     tid→name rows (spawn_door), live teardown victims
//!     (stale-binding leg).
//!   * Repaired shape (vfs-reap's, applied per-site):
//!     - tmpfs: the probe arming (scratch retype off
//!       CSPACE_BOOTSTRAP_UNTYPED_SLOT) and the HELLO dead-holder
//!       sweep are retired — the Err arm answers
//!       `err_marker(w0, "sessions-full")` + `d3_vfs_err(code)`
//!       verbatim; CLOSE is the only release. Documented
//!       refuse-to-reap: the leaked slot is safer than reaping the
//!       living.
//!     - pm/spawn_door: the probe retype arming, `probe_tcb_armed`,
//!       `sweep_dead_domains`, the op_kill stale-binding leg, and
//!       the HELLO dead-epoch reclaim are retired. The HELLO
//!       collision is a plain bound/busy gate; a dead holder's
//!       parked epoch leaks (inert: tids never reuse). pm's real
//!       oracle — `band_dead_status` (a priority no-op on pm's OWN
//!       band cap + the pop-on-read exit-status record) — stays:
//!       same-authority, sound, and the band sweep rides it.
//!     - spawn_pool: `SPAWN_DOOR_PROBE_TCB_SLOT` 944 stays
//!       reserved — retired, not free; `band_tid`'s doc notes the
//!       retired check.
//!     - slot_layout: `DOMAIN_SERVICE_PROBE_TCB_SLOT` 103 stays
//!       reserved — retired in both providers.
//!     - contracts: d3_contract's M-U2-2 sweep section and
//!       spawn_contract's M-U2-1 reclaim + A-I1-1 paragraphs are
//!       rewritten as RETIRED with the refuse-to-reap ruling;
//!       `SPAWN_ERR_STALE_BINDING` `16` stays in the closed
//!       alphabet — never emitted, never reissued.
//!   * Exempt (verified, not touched): registry's probe is
//!     init-minted WRITE|REVOKE (REGISTRY_PROBE_TCB_SLOT, 6 call
//!     sites); init/pm_delegation's PM_PROBE_TCB_SLOT is retyped
//!     from init's ALL-rights untyped; bootcheck's self-tid binds.
//!   * Dormant: userland_rt's `door_tid_dead`/`door_probe_armed`
//!     shared helpers keep their honest read-only doc — zero
//!     production callers remain, and none may re-arm an R|W|G
//!     scratch to justify a reap.
//!   * `| probe-death-siblings |` is the END ledger row and
//!     `kernel/logs/solo-integration/probe-death-siblings.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const TMPFS: &str = "tmpfs/src/main.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const D3: &str = "shared/src/d3_contract.rs";
    const SPAWN_C: &str = "shared/src/spawn_contract.rs";
    const SLOTS: &str = "shared/src/slot_layout.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const LOADER: &str = "init/src/loader.rs";
    const PMDEL: &str = "init/src/pm_delegation.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const VFSSRV: &str = "vfs_server/src/main.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/probe-death-siblings.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Repaired site 1 — tmpfs: probe arming + HELLO dead-holder
    /// sweep retired; refuse-to-reap documented at the Err arm.
    #[test]
    fn tmpfs_sweep_retired_refuses_to_reap() {
        let t = read_anchor(TMPFS);
        let tf = flat(&t);
        // The whole probe idiom is gone: no slot name, no scratch
        // retype inputs, no bind oracle, no sweep journal.
        for banned in [
            "DOMAIN_SERVICE_PROBE_TCB_SLOT",
            "CSPACE_BOOTSTRAP_UNTYPED_SLOT",
            "CAP_TYPE_TCB",
            "tcb_bind_thread",
            "retype_tcb",
            "probe_armed",
            "d3 session reaped",
        ] {
            assert!(
                !t.contains(banned),
                "tmpfs's retired probe idiom returned: {banned}"
            );
        }
        // The repaired Err arm refuses: sessions-full marker +
        // typed err verbatim — no reap, the leak is the named cost.
        assert!(
            t.contains("err_marker(w0, \"sessions-full\")") && t.contains("d3_vfs_err(code)"),
            "tmpfs lost the refuse-to-reap HELLO arm"
        );
        // The retirement note documents the trade-off.
        assert!(
            t.contains("corr/probe-death-siblings")
                && tf.contains("leakedslotissaferthan//reapingtheliving"),
            "tmpfs lost the documented refuse-to-reap trade-off"
        );
        // CLOSE stays the only session release + stage-clear.
        assert!(t.contains("sess.release(idx)"), "tmpfs lost CLOSE release");
        assert_eq!(
            tf.matches("SESS_STAGE))[idx].fill(0);").count(),
            1,
            "tmpfs stage-clear census drifted (CLOSE only — sweep retired)"
        );
        // The reaper's unconditional all-clear is gone — the CLOSE
        // arm's guarded clear is the only fd teardown.
        assert!(tf.contains("forhin0..D3_VFS_MAX_FDS{ifclosed.fds[h]!=0{tfds[idx][h]=None;}}"));
        assert!(!tf.contains("forhin0..D3_VFS_MAX_FDS{tfds[idx][h]=None;}"));
    }

    /// Repaired site 2 — pm/spawn_door: the scratch probe, its
    /// sweep, the stale-binding refusal, and the HELLO reclaim all
    /// retired; HELLO collision is a plain bound/busy gate.
    #[test]
    fn spawn_door_probe_reclaim_retired() {
        let d = read_anchor(DOOR);
        let df = flat(&d);
        // Every retired leg is absent — code AND journal.
        for banned in [
            "retype_tcb(SPAWN_DOOR_PROBE_TCB_SLOT)",
            "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT",
            "probe_tcb_armed",
            "fn sweep_dead_domains",
            "sweep_dead_domains(",
            "kill: stale-binding",
            "pm epoch reclaimed dead-tid",
        ] {
            assert!(
                !d.contains(banned),
                "spawn_door's retired probe leg returned: {banned}"
            );
        }
        // The flattened absence set catches the one-shot arm shape.
        for banned in ["fnsweep_dead_domains", "if!probe_tcb_armed{return;}"] {
            assert!(!df.contains(banned), "spawn_door sweep returned: {banned}");
        }
        // op_kill carries no stale-binding refusal or probe-proven
        // death report — the live-teardown leg alone reports.
        let kill = &d[d.find("fn op_kill(").expect("op_kill gone")..];
        assert!(
            !kill.contains("SPAWN_ERR_STALE_BINDING")
                && !kill.contains("notify_registry_exit(pool.band_tid(band_index))"),
            "op_kill kept a probe-driven refusal/report"
        );
        // The HELLO gate is plain bound/busy — no reclaim journal.
        assert!(
            d.contains("bound_tid != 0 && bound_tid != sender"),
            "HELLO bound/busy gate drifted"
        );
        // Retirement notes document the reasoning on the door.
        assert!(
            d.contains("corr/probe-death-siblings")
                && d.contains("dead holder's parked epoch leaks"),
            "spawn_door lost the documented refuse-to-reap trade-off"
        );
        // The error stays in the closed alphabet, never emitted.
        assert!(
            !df.contains("sc::SPAWN_ERR_STALE_BINDING"),
            "a STALE_BINDING emission survived"
        );
    }

    /// pm's confirmed-dead oracle stands — the sweep that DID have
    /// a sound oracle was kept, per the repair rule.
    #[test]
    fn pm_confirmed_dead_oracle_survives() {
        let d = read_anchor(DOOR);
        let df = flat(&d);
        // band_dead_status: same-authority liveness — the priority
        // no-op on pm's OWN band cap, then the pop-on-read
        // exit-status record.
        assert!(
            d.contains("fn band_dead_status(")
                && df.contains("tcb_set_priority(band.tcb_slot,SPAWNED_DOMAIN_PRIORITY)==u64::MAX")
                && d.contains("tcb_exit_status(band.tcb_slot)"),
            "pm's confirmed-dead oracle (band_dead_status) drifted"
        );
        // The band sweep rides the oracle — RUN-path, KILL-path,
        // STATUS arm.
        assert!(
            df.contains("fnreap_dead_bands(") && df.contains("fnreap_dead_band("),
            "band sweep moved"
        );
        // def + exactly three call sites (RUN / KILL / STATUS).
        assert_eq!(
            df.matches("reap_dead_bands(").count(),
            4,
            "band reap must ride exactly the RUN/KILL/STATUS legs"
        );
        // Death reports: tid captured → band released → notify.
        for needle in [
            "pool.release(index);notify_registry_exit(dead_tid);",
            "pool.release(band_index);notify_registry_exit(dead_tid);",
        ] {
            assert!(df.contains(needle), "band report leg lost `{needle}`");
        }
        // The pool keeps the class map + the reserved probe slot.
        let pool = read_anchor(POOL);
        assert!(
            pool.contains("pub const SPAWN_DOOR_PROBE_TCB_SLOT: u64 = 944;")
                && pool.contains("band_tid"),
            "spawn_pool dropped the reserved slot or the band_tid accessor"
        );
    }

    /// The R|W|G-probe-driven reap census — ZERO remaining sites
    /// anywhere in the tree. Registry/init probes are exempt
    /// (REVOKE-carrying); the dormant shared helpers keep zero
    /// production callers.
    #[test]
    fn no_remaining_rwg_probe_driven_reaps() {
        // Every d3/spawn provider's bind-oracle count is zero.
        for path in [TMPFS, DOOR, VFSSRV] {
            let f = flat(&read_anchor(path));
            assert_eq!(
                f.matches("tcb_bind_thread(").count(),
                0,
                "{path} re-armed a scratch-TCB liveness oracle"
            );
        }
        // The dormant shared helpers keep zero production callers:
        // only their defs + docs/tests may name them.
        for banned in ["door_tid_dead(", "door_probe_armed("] {
            for path in [TMPFS, DOOR, VFSSRV, REGISTRY] {
                assert!(
                    !read_anchor(path).contains(banned),
                    "{path} drives the dormant bind oracle {banned}"
                );
            }
        }
        let urt = read_anchor(URT);
        for needle in [
            "pub fn door_tid_dead(probe_slot: u64, tid: u64) -> bool",
            "pub fn door_probe_armed(probe_slot: u64, self_tid: u64) -> bool",
        ] {
            assert!(
                urt.contains(needle),
                "userland_rt dormant helper {needle} moved"
            );
        }
        // Registry exempt: init mints WRITE|REVOKE and the probe
        // still rides (verified-good sibling, not the defect class).
        let l = flat(&read_anchor(LOADER));
        assert!(
            l.contains("REGISTRY_PROBE_TCB_SLOT,libveridian::types::CapRights::WRITE.0|libveridian::types::CapRights::REVOKE.0"),
            "registry probe mint lost WRITE|REVOKE"
        );
        let reg = flat(&read_anchor(REGISTRY));
        assert_eq!(
            reg.matches("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT")
                .count(),
            6,
            "registry's exempt probe census drifted"
        );
        // init's ALL-rights probe path is untouched (different
        // rights ceiling — the scratch CAN carry REVOKE there).
        let pmd = read_anchor(PMDEL);
        for needle in [
            "PM_PROBE_TCB_SLOT",
            "retype_tcb(PM_PROBE_TCB_SLOT)",
            "tcb_bind_thread(PM_PROBE_TCB_SLOT",
        ] {
            assert!(
                pmd.contains(needle),
                "init's ALL-rights probe moved: {needle}"
            );
        }
        // The kernel's authority gate is the conflation's root —
        // pin the mechanism that made every foreign tid read dead.
        let h = flat(&read_anchor(HELPERS));
        assert!(
            h.contains("caller_root==target_root||tcb_cap.has_right(CapRights::REVOKE)"),
            "cross-root REVOKE gate moved — re-derive the whole class"
        );
    }

    /// The stale-map safety argument the retirements stand on: tids
    /// are monotonic, so a stale BOOT_DOMAIN_TIDS/tid-map entry can
    /// never alias a live owner — leaking it is inert.
    #[test]
    fn stale_tid_entries_inert_by_monotonic_tids() {
        let d = read_anchor(DOOR);
        assert!(d.contains("BOOT_DOMAIN_TIDS"), "door's tid→name map moved");
        let tcb = read_anchor(TCB);
        assert!(
            tcb.contains("NEXT_TID.fetch_add(1"),
            "kernel tid allocator must stay monotonic — recycling would un-inert the stale entries"
        );
    }

    /// Contract + slot docs carry the RETIRED rulings; the reserved
    /// wire code stays frozen.
    #[test]
    fn contract_and_slot_docs_carry_the_rulings() {
        let d3 = read_anchor(D3);
        assert!(
            d3.contains("M-U2-2")
                && d3.contains("corr/probe-death-siblings")
                && d3.contains("refuses to reap")
                && d3.contains("safer than reaping the living"),
            "d3_contract's RETIRED sweep section lost the ruling"
        );
        assert!(
            !d3.contains("d3 session reaped"),
            "d3_contract kept the retired journal marker"
        );
        let sc = read_anchor(SPAWN_C);
        for needle in [
            "corr/probe-death-siblings",
            "pub const SPAWN_ERR_STALE_BINDING: u64 = 16;",
            "never emitted",
        ] {
            assert!(sc.contains(needle), "spawn_contract lost `{needle}`");
        }
        // The reserved slots stay reserved — retired, not free.
        let slots = read_anchor(SLOTS);
        assert!(
            slots.contains("pub const DOMAIN_SERVICE_PROBE_TCB_SLOT: u64 = 103;")
                && slots.contains("reserved — retired, not"),
            "slot_layout dropped the reserved probe slot or its ruling"
        );
    }

    /// Lane bookkeeping — END decl, MODS/ROWS cells, TRACK-U row,
    /// sidecar.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_probe_death_siblings;")
                || last.map_or(false, |l| crate::successor_admits(l)),
            "lane mod not at lib.rs END or admitted successor: {last:?}"
        );
        for needle in [
            "\"r_probe_death_siblings\",",
            "\"| probe-death-siblings |\",",
        ] {
            assert!(lib.contains(needle), "successor table missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let pos = tracker
            .find("| probe-death-siblings |")
            .expect("lane row missing");
        let row_end = tracker[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(tracker.len());
        // Re-aim (audit-merge-14): `| audit-merge-14 |` appended at the
        // ledger's END — the END-row pin admits an admitted-successor
        // last line (own row may sit anywhere once a successor lands).
        // Re-aim (rev-probe-death-siblings): admit the last successor row.
        let last_row = tracker.trim_end().lines().last().expect("ledger empty");
        assert!(
            (row_end == tracker.len() && last_row.starts_with("| probe-death-siblings |"))
                || crate::successor_admits(last_row),
            "probe-death-siblings row is not the ledger's END row or an admitted successor"
        );
        let side = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: corr/probe-death-siblings",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(side.contains(needle), "sidecar missing `{needle}`");
        }
        // Central-table membership: this file reads
        // successor_admits AND expected_count (the post-fix LoC
        // cells) — the user census counts it.
        assert!(successor_admits("pub mod r_rev_ts2_r3;"));
        assert_eq!(
            crate::expected_count("pm/src/spawn_door.rs"),
            1_307, /* Re-aim (ipc-fase5): +1 — r15 instant derivation leg */
            "post-retirement spawn_door LoC cell drifted"
        );
        assert_eq!(
            crate::expected_count("pm/src/spawn_pool.rs"),
            400, // Re-aim (w13-guest-oom): 397 -> 400
            "post-retirement spawn_pool LoC cell drifted"
        );
    }

    /// Re-aim census — every touched pin/source file carries the
    /// lane mark; the users/rows cells moved with their absorbed
    /// literals kept.
    #[test]
    fn reaim_census() {
        let mut marked = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                for e in std::fs::read_dir(&p).unwrap() {
                    stack.push(e.unwrap().path());
                }
            } else if p.extension().is_some_and(|e| e == "rs") {
                marked += std::fs::read_to_string(&p)
                    .unwrap_or_default()
                    .matches("Re-aim (corr-probe-death-siblings)")
                    .count();
            }
        }
        // ≥35 marked cells across the re-aim sweep (source + pins).
        assert!(marked >= 35, "Re-aim census drifted: {marked}");
        // The source edits carry the lane mark too.
        for path in [TMPFS, DOOR, POOL, D3, SPAWN_C, SLOTS] {
            assert!(
                read_anchor(path).contains("corr/probe-death-siblings"),
                "{path} lost its lane retirement mark"
            );
        }
    }
}
