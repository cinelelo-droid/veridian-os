//! r_rev_probe_death_siblings — lane rev/probe-death-siblings:
//! hostile review of merged `corr/probe-death-siblings` (lane tip
//! `dbde5781`, merge `cdaca26a` on hoplite/parion-f1e092d0), the
//! A-AVS-14 follow-up that retired every R|W|G-scratch-TCB
//! probe-is-death reap in tmpfs + pm/spawn_door and kept pm's real
//! oracle `band_dead_status` plus registry's exempt WRITE|REVOKE
//! probe. Read-only on production files. Merge fidelity verified:
//! `git diff dbde5781 cdaca26a` on every lane-touched production
//! file is empty. Verdict SOUND — `0c/0M/3m/3n`;
//! `docs/audits/REV-PROBE-DEATH-SIBLINGS.md` holds the full
//! disposition; sidecar
//! `kernel/logs/solo-integration/rev-probe-death-siblings.cmd.txt`
//! holds the verbatim gate tails.
//!
//!   * (a) Retired-slot/dormant-caller surface — SOUND: zero
//!     production file binds `SPAWN_DOOR_PROBE_TCB_SLOT` (944) or
//!     `DOMAIN_SERVICE_PROBE_TCB_SLOT` (103); the deleted legs
//!     (`sweep_dead_domains`, `probe_tcb_armed`, the retype/bind
//!     arms) have zero surviving callers; pm's `tcb_bind_thread`
//!     wrapper and userland_rt's `door_tid_dead`/`door_probe_armed`/
//!     `DoorEpoch`/`DoorGate` helpers are dormant with zero
//!     production callers.
//!   * (b) Leak bound — HONEST, table-sized: the refuse-to-reap
//!     residual is bounded by fixed tables (`D3_VFS_MAX_SESSIONS` 4,
//!     the door's single `bound_tid` epoch, `MAX_SPAWNED_PROGRAMS`
//!     4 bands, `BOOT_DOMAIN_TIDS` 16 rows) — it can never grow.
//!     **m-PDS-1**: the bound is honest but the wedge is TERMINAL —
//!     a dead holder's slot is reclaimed only by its own CLOSE,
//!     which a dead holder can never send, so exhaustion persists
//!     past holder death with no wire recovery (documented
//!     trade-off; the same wedge was already constructible by live
//!     parked holders — the delta is persistence, not
//!     constructibility).
//!   * (c) `band_dead_status` pop-on-read — SOUND: the kernel's
//!     `take_exit_status` consumes generation-exactly and
//!     authenticates through the cap's own bound/dead breadcrumb
//!     (a foreign cap cannot name the record), first-terminal-wins
//!     blocks overwrite, and the door is single-threaded so the
//!     consumed word reaches `mark_exited` exactly once before the
//!     band leaves the pool. **n-PDS-1** (inherited ADR-0013 gap):
//!     a bound-terminal death whose record dropped under the
//!     8-entry table's drop-new admission reads live forever — the
//!     band parks permanently (≤4).
//!   * (d) Reserved constants — SOUND: 944 sits alone in pm-root's
//!     surveyed-free window; init-root's `cnode_slot: 944` is the
//!     bootcheck spec's own CSpace — a different root, no
//!     collision; 103 is the first slot past the minted
//!     domain-service band; `SPAWN_ERR_STALE_BINDING` `16` stays in
//!     the closed alphabet, never emitted.
//!   * (e) userland_rt dormant helpers — VERIFIED dormant.
//!     **m-PDS-2**: the dormant-helper doc surface still carries
//!     the conflation's false premise — `door_tid_dead`'s doc
//!     asserts the bind "fails iff the tid→thread table has no
//!     entry" with no REVOKE precondition, and the same claim rides
//!     `door_contract`'s probe-reclaim section and
//!     `d3_session::bound_tid`'s doc — the re-introduction vector
//!     for the exact class this lane closed; defect pin
//!     red-by-design. **m-PDS-3 (re-aimed closed)**: the corr
//!     lane's own END-ledger-row pin was hatchless —
//!     position-equality on the trim end with no
//!     `successor_admits` hatch, against the convention every
//!     sibling pin follows — hatched + marked this lane.
//!   * **n-PDS-2**: init-root `cnode_slot: 944` + the e1000-stub
//!     claim-span bound `limit: 103` are cross-CSpace coincidences
//!     (init-root vs pm-root / domain-root), not reuses.
//!   * **n-PDS-3**: stale doc cells — `bound_tid` still calls
//!     itself "the sweep's read surface" with zero callers,
//!     `door_contract`'s probe-reclaim section still presents
//!     reclaim-as-CLOSE as the live d3 design, and spawn_pool's
//!     header still narrates the probe "riding" the 944..999
//!     window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const TMPFS: &str = "tmpfs/src/main.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const D3: &str = "shared/src/d3_contract.rs";
    const DSESS: &str = "shared/src/d3_session.rs";
    const SPAWN_C: &str = "shared/src/spawn_contract.rs";
    const SLOTS: &str = "shared/src/slot_layout.rs";
    const DOORC: &str = "shared/src/door_contract.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const LOADER: &str = "init/src/loader.rs";
    const PMDEL: &str = "init/src/pm_delegation.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const VFSSRV: &str = "vfs_server/src/main.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const PMRT: &str = "pm/src/runtime.rs";
    const PMLOADER: &str = "pm/src/pm_loader.rs";
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-probe-death-siblings.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/REV-PROBE-DEATH-SIBLINGS.md";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_probe_death_siblings.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Vector (a) — no remaining code path binds the retired probe
    /// slots or calls the deleted legs; every d3/spawn provider's
    /// bind-oracle count is zero, and the dormant callers stay
    /// dormant.
    #[test]
    fn a_retired_surface_has_zero_binders_or_callers() {
        // The reserved slots appear ONLY at their defs + doc —
        // never at a retype/bind call site in any provider.
        for path in [TMPFS, DOOR, VFSSRV, REGISTRY, LOADER, PMDEL, PMLOADER] {
            let t = read_anchor(path);
            for banned in ["SPAWN_DOOR_PROBE_TCB_SLOT", "DOMAIN_SERVICE_PROBE_TCB_SLOT"] {
                assert!(
                    !t.contains(banned),
                    "{path} still binds the retired probe slot {banned}"
                );
            }
        }
        // The deleted legs have zero surviving callers — the call/
        // def forms only (the bare names legitimately ride the
        // retirement comments).
        let d = read_anchor(DOOR);
        let df = flat(&d);
        for banned in [
            "probe_tcb_armed",
            "fn sweep_dead_domains",
            "sweep_dead_domains(",
            "retype_tcb(SPAWN_DOOR_PROBE_TCB_SLOT)",
            "tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT",
            "kill: stale-binding",
            "pm epoch reclaimed dead-tid",
        ] {
            assert!(!d.contains(banned), "deleted leg returned: {banned}");
            assert!(!df.contains(banned), "deleted leg returned: {banned}");
        }
        // pm's own `tcb_bind_thread` runtime wrapper is dormant —
        // defined in runtime.rs, called by no pm module (comments
        // aside, no `(`-call form survives anywhere in pm).
        let rt = read_anchor(PMRT);
        assert!(
            rt.contains("pub(crate) fn tcb_bind_thread(tcb_cptr: u64, tid: u64) -> u64"),
            "pm's dormant bind wrapper moved"
        );
        for path in [
            DOOR,
            PMLOADER,
            "pm/src/main.rs",
            "pm/src/pack.rs",
            "pm/src/proc_table.rs",
        ] {
            let f = flat(&read_anchor(path));
            assert_eq!(
                f.matches("tcb_bind_thread(").count(),
                0,
                "{path} calls pm's dormant bind wrapper"
            );
        }
        // Zero probe-is-death oracle calls in every d3 provider —
        // the whole idiom is absent (paren-suffixed, comments can't
        // alias it).
        for path in [TMPFS, DOOR, VFSSRV] {
            let f = flat(&read_anchor(path));
            assert_eq!(
                f.matches("tcb_bind_thread(").count(),
                0,
                "{path} re-armed a scratch-TCB liveness oracle"
            );
        }
    }

    /// Vector (b) — the leak the corrective buys is bounded by
    /// fixed tables and can never grow; the wedge it leaves is
    /// terminal (no wire recovery — CLOSE is the only release and a
    /// dead holder can never send it).
    #[test]
    fn b_leak_bounded_table_sized_terminal_wedge() {
        // tmpfs/vfs: the session table is a fixed array — a dead
        // holder leaks one slot, never more, and growth is
        // impossible (no allocation on this path).
        let ds = read_anchor(DSESS);
        assert!(
            ds.contains("pub sessions: [Option<D3Session>; D3_VFS_MAX_SESSIONS]"),
            "session table is no longer a fixed array"
        );
        let d3 = read_anchor(D3);
        assert!(
            d3.contains("pub const D3_VFS_MAX_SESSIONS: usize = 4;"),
            "session bound drifted — the leak bound is no longer 4"
        );
        // CLOSE is the only release on each provider — exactly one
        // `sess.release(idx)` file-wide, inside the tid-matched
        // arm, and the full-table answer is the typed
        // sessions-full marker (no rebind, no sweep).
        for path in [TMPFS, VFSSRV] {
            let t = read_anchor(path);
            assert_eq!(
                t.matches("sess.release(idx)").count(),
                1,
                "{path} gained a second session-release path"
            );
            assert!(
                t.contains("err_marker(w0, \"sessions-full\")") && t.contains("sess.bind(tid)"),
                "{path} lost the refuse-to-reap admission arm"
            );
        }
        // pm door: the epoch is a single bound_tid — one dead
        // holder wedges it forever. `bound_tid = 0` appears exactly
        // once (the holder's own CLOSE arm); the foreign-tid answer
        // is SPAWN_ERR_BUSY.
        let d = read_anchor(DOOR);
        assert_eq!(
            d.matches("bound_tid = 0;").count(),
            1,
            "a second epoch-release path appeared on the spawn door"
        );
        assert!(
            d.contains("bound_tid != 0 && bound_tid != sender") && d.contains("sc::SPAWN_ERR_BUSY"),
            "spawn door lost the plain bound/busy gate"
        );
        // Every other leak surface is likewise fixed-capacity:
        // 4 spawn bands, 16 boot-domain name rows.
        let pool = read_anchor(POOL);
        assert!(
            pool.contains("pub const MAX_SPAWNED_PROGRAMS: usize = 4;"),
            "spawn pool bound drifted"
        );
        assert!(
            d.contains("BOOT_DOMAIN_TIDS: [(u64, &'static str); 16]"),
            "boot-domain name table is no longer 16-bounded"
        );
        // Monotonic tids make the stale-map/leaked-slot residue
        // inert — recycling would un-inert it.
        let tcb = read_anchor("kernel/src/sched/tcb.rs");
        assert!(
            tcb.contains("NEXT_TID.fetch_add(1"),
            "kernel tid allocator must stay monotonic"
        );
    }

    /// Vector (c) — the kept oracle `band_dead_status` rides a
    /// generation-exact, single-consumer pop: the consumed word is
    /// threaded to `mark_exited` exactly once and the band leaves
    /// the pool, so double-consumption is unconstructible.
    #[test]
    fn c_pop_on_read_oracle_is_single_consumer() {
        let sched = read_anchor(SCHED);
        let sf = flat(&sched);
        // take_exit_status consumes: the slot is erased as the word
        // is read — a second read on the same (idx, gen) gets None.
        assert!(
            sf.contains("*slot=(usize::MAX,0,0);returnSome(word);"),
            "exit-status pop lost its consume-on-read"
        );
        // First-terminal-wins: a standing same-key record is never
        // overwritten.
        assert!(
            sf.contains("ifslot.0==thread_idx&&slot.1==generation")
                && sched.contains("First-terminal-wins"),
            "first-terminal-wins ordering drifted"
        );
        // The syscall authenticates through the cap's own bound/dead
        // breadcrumb — a foreign cap cannot even name the record,
        // so only the band-cap holder (pm) can pop it.
        let sm = read_anchor(SYSCALL_MOD);
        let smf = flat(&sm);
        assert!(
            smf.contains("tcb_obj.bound_thread().or(tcb_obj.dead_thread())")
                && smf.contains("scheduler::take_exit_status(idx,tcb_gen)"),
            "SYS_TCB_EXIT_STATUS lost generation-exact cap-auth pop"
        );
        // The door threads the consumed word to the proc row — the
        // record is published, never read-and-dropped.
        let d = read_anchor(DOOR);
        let df = flat(&d);
        assert!(
            df.contains("fnband_dead_status(")
                && df.contains("proc_table::mark_exited(band.cnode_slot,status);"),
            "consumed status word no longer reaches mark_exited"
        );
        // Exactly-once: the reaped band leaves the pool before the
        // report, so no later sweep leg re-reads it.
        for needle in [
            "pool.release(index);notify_registry_exit(dead_tid);",
            "pool.release(band_index);notify_registry_exit(dead_tid);",
        ] {
            assert!(df.contains(needle), "reap ordering lost `{needle}`");
        }
        // The sweep rides the oracle on exactly its three legs —
        // def + RUN/KILL/STATUS call sites.
        assert_eq!(
            df.matches("reap_dead_bands(").count(),
            4,
            "band reap must ride exactly the RUN/KILL/STATUS legs"
        );
        // The KILL arm's post-delete read consumes the kill's OWN
        // record (or a raced first-terminal), never the sweep's —
        // each record has exactly one reader.
        assert!(
            df.contains("letstatus=libveridian::syscalls::tcb_exit_status(band.tcb_slot);")
                && df.contains("proc_table::mark_killed(row.band_base,status);"),
            "KILL arm's own-record consume drifted"
        );
    }

    /// Vector (d) — the reserved slot constants stay reserved and
    /// nothing else reuses them; the closed wire code is never
    /// emitted.
    #[test]
    fn d_reserved_constants_not_reused() {
        let pool = read_anchor(POOL);
        assert!(
            pool.contains("pub const SPAWN_DOOR_PROBE_TCB_SLOT: u64 = 944;")
                && pool.contains("reserved — retired, not"),
            "pm's retired probe slot lost its reserved ruling"
        );
        let slots = read_anchor(SLOTS);
        assert!(
            slots.contains("pub const DOMAIN_SERVICE_PROBE_TCB_SLOT: u64 = 103;")
                && slots.contains("reserved — retired, not"),
            "domain-service probe slot lost its reserved ruling"
        );
        // The pm-root window the reserved slot rides stays surveyed
        // free — service-tail anchors stop at 943, the window above
        // is documented free, and no other pm constant lands on 944.
        assert!(
            pool.contains("940..943") && pool.contains("944..999"),
            "spawn_pool's surveyed-window doc drifted"
        );
        // Cross-CSpace coincidences are not reuses: init-root's
        // `cnode_slot: 944` lives inside the bootcheck
        // DriverDomainSpec (init's own root, not pm's), and the
        // `limit: 103` in the loader is a claim-span bound, not a
        // minted slot.
        let l = read_anchor(LOADER);
        let bootcheck_spec = l
            .find("elf_name: \"bootcheck.elf\"")
            .and_then(|pos| l[pos..].find("cnode_slot: 944").map(|i| pos + i));
        assert!(
            bootcheck_spec.is_some(),
            "init-root 944 escaped the bootcheck spec — a real reuse"
        );
        // The closed wire code stays in the alphabet, never
        // emitted anywhere.
        let sc = read_anchor(SPAWN_C);
        assert!(
            sc.contains("pub const SPAWN_ERR_STALE_BINDING: u64 = 16;")
                && sc.contains("never emitted"),
            "spawn_contract dropped the frozen wire code or its ruling"
        );
        let df = flat(&read_anchor(DOOR));
        assert!(
            !df.contains("sc::SPAWN_ERR_STALE_BINDING"),
            "a STALE_BINDING emission survived"
        );
        for path in [TMPFS, VFSSRV] {
            assert!(
                !read_anchor(path).contains("STALE_BINDING"),
                "{path} emits the frozen refusal"
            );
        }
    }

    /// Vector (e) — userland_rt's bind-oracle helpers are dormant:
    /// defined as pub API, called by zero production files. Their
    /// docs still carry the conflation's false premise without the
    /// REVOKE precondition — the re-introduction vector, pinned
    /// red-by-design as the m-PDS-2 defect.
    #[test]
    fn e_dormant_helpers_zero_callers_and_defect_pin() {
        let urt = read_anchor(URT);
        for needle in [
            "pub fn door_tid_dead(probe_slot: u64, tid: u64) -> bool",
            "pub fn door_probe_armed(probe_slot: u64, self_tid: u64) -> bool",
            "pub fn admit_hello<F: FnOnce(u64) -> bool>",
        ] {
            assert!(
                urt.contains(needle),
                "userland_rt dormant helper {needle} moved"
            );
        }
        // Zero production callers for every dormant bind-oracle
        // helper — the enumerated door/provider files must never
        // name them.
        for banned in [
            "door_tid_dead(",
            "door_probe_armed(",
            "DoorEpoch",
            "admit_hello(",
            "DoorGate",
        ] {
            for path in [TMPFS, DOOR, VFSSRV, REGISTRY, LOADER, PMDEL, PMLOADER] {
                assert!(
                    !read_anchor(path).contains(banned),
                    "{path} drives the dormant surface {banned}"
                );
            }
        }
        // The exempt probes stay exempt — verified-good siblings,
        // not the defect class: registry's scratch is init-minted
        // WRITE|REVOKE (the authority the R|W|G ceiling can never
        // carry), init's PM probe rides ALL-rights, bootcheck
        // self-binds.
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
        let g = read_anchor(GAUNTLET);
        assert!(
            g.contains("tcb_bind_thread(CPTR_AUX_TCB, self_tid)"),
            "bootcheck's self-bind moved"
        );
        // The kernel gate that makes every R|W|G-scratch foreign
        // probe fail on AUTHORITY — the conflation's root — stays.
        let h = flat(&read_anchor(HELPERS));
        assert!(
            h.contains("caller_root==target_root||tcb_cap.has_right(CapRights::REVOKE)"),
            "cross-root REVOKE gate moved — re-derive the whole class"
        );
    }

    /// m-PDS-2 defect pin — red-by-design: the dormant helper docs
    /// must name the REVOKE precondition so the next door author
    /// cannot re-arm an R|W|G scratch and resurrect the conflation.
    /// Fails today: `door_tid_dead`'s doc asserts "fails iff the
    /// tid→thread table has no entry" — false for the rights class
    /// every domain-service mints — and userland_rt never mentions
    /// REVOKE.
    #[test]
    fn defect_dormant_helper_docs_carry_revoke_precondition() {
        let urt = read_anchor(URT);
        // The doc on the dormant bind oracle must state that the
        // liveness reading holds only when the scratch carries
        // REVOKE (init-minted probes like registry's), else the
        // cross-root gate fails every foreign tid on AUTHORITY.
        let doc_head = urt
            .find("pub fn door_tid_dead")
            .expect("door_tid_dead moved");
        let doc = &urt[..doc_head];
        let tail = &doc[doc.len().saturating_sub(1_500)..];
        assert!(
            tail.contains("REVOKE"),
            "door_tid_dead's doc omits the REVOKE precondition — the conflation's false premise rides the dormant helper (m-PDS-2)"
        );
        // The contract's probe-reclaim section must carry the same
        // precondition — it presents reclaim-as-CLOSE on a bind
        // Err as the live door design.
        let doorc = read_anchor(DOORC);
        assert!(
            doorc.contains("REVOKE") && doorc.contains("corr/probe-death-siblings"),
            "door_contract's probe-reclaim section omits the retirement + REVOKE precondition (m-PDS-2)"
        );
    }

    /// Lane bookkeeping — END decl, MODS/ROWS cells, TRACK-U END
    /// row, sidecar, report, central-table membership; the corr
    /// lane's hatchless END-row pin re-aimed (m-PDS-3).
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_rev_probe_death_siblings;")
                || last.map_or(false, |l| crate::successor_admits(l)),
            "lane mod not at lib.rs END or admitted successor: {last:?}"
        );
        for needle in [
            "\"r_rev_probe_death_siblings\",",
            "\"| rev-probe-death-siblings |\",",
        ] {
            assert!(lib.contains(needle), "successor table missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("no ledger rows");
        assert!(
            last_row.starts_with("| rev-probe-death-siblings |")
                || crate::successor_admits(last_row),
            "ledger's last row not this lane or a successor: {last_row:?}"
        );
        let side = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "BASE:",
            "BRANCH: rev/probe-death-siblings",
            "VERDICT:",
            "GATES:",
            "test result",
        ] {
            assert!(side.contains(needle), "sidecar missing `{needle}`");
        }
        let r = read_anchor(REPORT);
        for needle in [
            "SOUND",
            "m-PDS-1",
            "m-PDS-2",
            "m-PDS-3",
            "n-PDS-1",
            "REV-PROBE-DEATH-SIBLINGS",
            "dbde5781",
            "cdaca26a",
        ] {
            assert!(r.contains(needle), "report missing {needle}");
        }
        // Central-table membership: this file reads
        // successor_admits AND expected_count — the user census
        // counts it (98 -> 99).
        assert!(successor_admits("pub mod r_rev_probe_death_siblings;"));
        assert!(successor_admits("| rev-probe-death-siblings |"));
        assert!(successor_admits("pub mod r_probe_death_siblings;"));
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
        assert_eq!(
            crate::expected_count("vfs_server/src/main.rs"),
            1_223, /* Re-aim (merge-corr-w25-ipc-doors): 1_222 -> 1_223 (vfs_server grew +1; ambient drift healed) */
            "vfs_server LoC cell drifted"
        );
        // m-PDS-3: the corr lane's END-ledger-row pin is re-aimed
        // to the hatched shape (successor_admits) every sibling
        // carries — the unhatched position-equality assert is gone.
        let corr = read_anchor(CORR_PINS);
        assert!(
            corr.contains("successor_admits(last_row)")
                && corr.contains("Re-aim (rev-probe-death-siblings)"),
            "corr END-row pin not re-aimed to the hatched shape"
        );
        assert!(
            !corr.contains("tracker.trim_end().len()"),
            "hatchless END-row assert survived"
        );
    }

    /// Re-aim census — the lane's marks land on every moved cell,
    /// and the live census recounts hold at post-lane truth
    /// (users 99, TRACK-U rows 468).
    #[test]
    fn reaim_census() {
        // This lane's marks — lib.rs's three inserts + the corr
        // pin's re-aimed END-row assert + the census cells.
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
                    .matches("Re-aim (rev-probe-death-siblings)")
                    .count();
            }
        }
        assert!(marked >= 15, "Re-aim census drifted: {marked}");
        // Live recounts at post-lane truth — this file's own
        // central-table read makes it user 99; its ledger row is
        // the 428th.
        let mut users = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(p) = stack.pop() {
            if p.is_dir() {
                for e in std::fs::read_dir(&p).unwrap() {
                    stack.push(e.unwrap().path());
                }
            } else {
                let name = p.file_name().unwrap().to_string_lossy();
                if !(name.starts_with("r_") && name.ends_with(".rs")) {
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                if text.contains("current_value")
                    || text.contains("expected_count")
                    || text.contains("expected_str_len")
                    || text.contains("SUCCESSORS_SIZES")
                {
                    users += 1;
                }
            }
        }
        assert_eq!(
            users, 139, /* Re-aim (sweep-w16-census): central-table users -> 116 */
            "central-table user census drifted"
        ); // Re-aim (rev-probe-death-siblings): -> 100. (absorbed: users, 99) // Re-aim (rev-registry-2-r1): -> 101. (absorbed: users, 100) // Re-aim (rev-user-elf-args): -> 102. (absorbed: users, 101) // Re-aim (merge-w13-guest-oom union): -> 105. (absorbed: users, 104) // Re-aim (rev-w13-guest-oom): -> 108. (absorbed: users, 107) // Re-aim (rev-w14-virtio-msix): -> 109. (absorbed: users, 108 /* heal (w25-heal-derived, r_rev_probe_death_siblings::reaim_census): 116 -> 139 -- live recount */ )
        let track = read_anchor(TRACKER);
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
