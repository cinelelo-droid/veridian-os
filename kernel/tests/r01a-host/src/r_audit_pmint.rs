//! r_audit_pmint — lane audit-pm-internals (audit/pm-internals):
//! hostile audit of the pm domain's extracted internals as a unit —
//! the Wave C move of spawn_door/proc_table/spawn_pool/pm_loader out
//! of init into pm/src, plus pack.rs's seed-row discipline, runtime.rs
//! orchestration, and tar.rs payload parsing (doc:
//! `docs/audits/AUDIT-PM-INTERNALS.md`).
//!
//!   * Verdict: 0 critical / 2 Major / 2 minor / 5 nit.
//!   * F-PMINT-1 (Major): pm_loader.rs:482's PT_LOAD per-byte copy
//!     dropped the parent loader's `vaddr_here < p_vaddr` guard +
//!     `checked_add` (init/src/loader.rs:368-377) — underflow-panic on
//!     checked builds (mid-spawn pm halt wedges the registered door),
//!     silent wrong-bytes below p_vaddr otherwise.
//!   * F-PMINT-2 (Major, latent): `ProcRow.band_base` conflates
//!     init-root seed anchors with pm-root pool slots —
//!     `band_index_of`/`op_kill`/`mark_*` cannot tell them apart; the
//!     seed set is disjoint today only by constant coincidence (pm's
//!     own init-side stage span IS 3760..3888).
//!   * F-PMINT-3 (minor): pack.rs:73's seed-bound check can wrap —
//!     wild seed reads past the header page on a corrupt count.
//!   * F-PMINT-4 (minor): `spawn_negotiate_version` never validates
//!     `client_min ≤ client_max` — inverted windows negotiate below
//!     the caller's floor.
//!   * Nits: F-PMINT-5 stale "init-root" docs (pm-root now),
//!     F-PMINT-6 `record_tid` lacks a `used[index]` guard,
//!     F-PMINT-7 `record(".elf")` mints an empty-name row,
//!     F-PMINT-8 rollback tolerates `tcb_delete` on a live thread +
//!     skips `notify_registry_exit`, F-PMINT-9 dead door-thread
//!     constants.
//!   * Verified-good pinned at truth: the D-PMREG-1 R|W|G twin mint,
//!     the total sentinel-name funnel (`name_field_pull_safe` covers
//!     door AND pack-seed producers), per-message `revoke_deposits`,
//!     the reap ordering, sentinel-last pack ordering, the stage
//!     bounds, and the `let _ =` census.
//!   * `| audit-pm-internals |` is the END ledger row and
//!     `kernel/logs/solo-integration/audit-pm-internals.cmd.txt`
//!     holds the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-pm-internals.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-PM-INTERNALS.md";
    const MAIN: &str = "pm/src/main.rs";
    const PACK: &str = "pm/src/pack.rs";
    const LOADER: &str = "pm/src/pm_loader.rs";
    const PT: &str = "pm/src/proc_table.rs";
    const RT: &str = "pm/src/runtime.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const TAR: &str = "pm/src/tar.rs";
    const DELEG: &str = "init/src/pm_delegation.rs";
    const PARENT_LOADER: &str = "init/src/loader.rs";
    const SCC: &str = "shared/src/spawn_contract.rs";

    /// pm/src module census: exactly the eight extracted modules, each
    /// at audited LoC, all private `mod`s of main.rs.
    #[test]
    fn pm_module_census() {
        let dir = repo_root().join("pm/src");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("pm/src not readable at {dir:?}: {e}"))
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".rs"))
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "main.rs",
                "pack.rs",
                "pm_loader.rs",
                "proc_table.rs",
                "runtime.rs",
                "spawn_door.rs",
                "spawn_pool.rs",
                "tar.rs"
            ],
            "pm/src module census drifted"
        );
        for p in [MAIN, PACK, LOADER, PT, RT, DOOR, POOL, TAR] {
            assert_eq!(
                read_anchor(p).lines().count(),
                crate::expected_count(p),
                "{p}: LoC drifted from audited tip"
            );
        }
        // Exact audited values — the new keys added for this census.
        assert_eq!(crate::expected_count(MAIN), 87);
        // Re-aim (pm-internals-r1-corr): pack +10 (F-PMINT-3 checked
        // bound + F-PMINT-2 provenance arg), loader +19 (F-PMINT-1
        // vaddr_here guard + checked_add restored).
        assert_eq!(crate::expected_count(PACK), 143);
        assert_eq!(crate::expected_count(LOADER), 634);
        assert_eq!(crate::expected_count(RT), 212);
        assert_eq!(crate::expected_count(TAR), 113);
        let main = read_anchor(MAIN);
        assert_eq!(
            main.matches("\nmod ").count() + usize::from(main.starts_with("mod ")),
            7,
            "main.rs module decl census drifted"
        );
    }

    /// Defect pins — each FAILS on the unfixed tree and passes once
    /// the mechanism-level fix lands (AUDIT-PM-INTERNALS.md detail).
    #[test]
    fn defect_pins() {
        let loader = read_anchor(LOADER);
        let parent = read_anchor(PARENT_LOADER);
        let pack = read_anchor(PACK);
        let pt = read_anchor(PT);
        let sd = read_anchor(DOOR);
        let pool = read_anchor(POOL);
        let scc = read_anchor(SCC);

        // F-PMINT-1: the per-byte PT_LOAD copy must skip bytes below
        // p_vaddr and form the file offset with checked arithmetic —
        // the parent's guard, verbatim:
        assert!(
            parent.contains("vaddr_here < phdr.p_vaddr"),
            "reference: init loader lost its own guard"
        );
        assert!(
            loader.contains("vaddr_here < phdr.p_vaddr"),
            "F-PMINT-1: pm_loader copy loop copies bytes below p_vaddr \
             and underflows page_vaddr - p_vaddr"
        );
        assert!(
            !loader.contains("page_vaddr - phdr.p_vaddr"),
            "F-PMINT-1: unchecked page_vaddr - p_vaddr survives"
        );

        // F-PMINT-2: proc rows must carry a spawned/seed provenance
        // bit and the door must consult it — band_base geometry alone
        // conflates init-root seed anchors with pm-root pool slots.
        assert!(
            pt.contains("spawned: bool"),
            "F-PMINT-2: ProcRow has no provenance field — seed vs \
             spawned band_base namespaces collide"
        );
        assert!(
            sd.contains(".spawned"),
            "F-PMINT-2: the kill/sweep lattice never consults row \
             provenance — band_index_of resolves by geometry alone"
        );

        // F-PMINT-3: the pack header seed-bound must not be wrapping
        // arithmetic.
        assert!(
            pack.contains("checked_mul") && pack.contains("checked_add"),
            "F-PMINT-3: pack.rs seed bound is wrapping usize arithmetic"
        );

        // F-PMINT-4: negotiation must reject an inverted
        // [min, max] window.
        assert!(
            scc.contains("client_min > client_max"),
            "F-PMINT-4: spawn_negotiate_version accepts inverted windows"
        );

        // F-PMINT-5: the pool territory is pm-root post-extraction;
        // "init-root" labels on pm-root constants are stale geometry.
        assert!(
            !pool.contains("First init-root slot of the spawned-program pool"),
            "F-PMINT-5: SPAWN_POOL_BASE still documented as init-root"
        );

        // F-PMINT-6: record_tid must guard used[index] — today the
        // three `used[index]` sites are acquire's search + release's
        // pair; a fourth inside record_tid is the fix shape.
        assert!(
            pool.matches("used[index]").count() >= 4,
            "F-PMINT-6: record_tid writes tids[index] without a \
             used[index] check"
        );

        // F-PMINT-7: record must refuse names that strip to empty.
        assert!(
            pt.contains("stripped.is_empty()"),
            "F-PMINT-7: record('.elf') still mints an empty-name row"
        );

        // F-PMINT-8: the proc-table-full rollback must report the
        // started tid to the registry like every other teardown.
        assert!(
            sd.contains("notify_registry_exit(spawn_tid)"),
            "F-PMINT-8: rollback skips the NOTIFY_EXIT lease report"
        );

        // F-PMINT-9: dead init-era door-thread constants.
        for needle in [
            "SPAWN_DOOR_TCB_SLOT",
            "SPAWN_DOOR_STACK_BASE",
            "SPAWN_DOOR_STACK_PAGES",
        ] {
            assert_eq!(
                pool.matches(needle).count(),
                0,
                "F-PMINT-9: dead constant {needle} survives"
            );
        }
    }

    /// Presence pins — the verified-good invariants the audit relied
    /// on, frozen at the audited shapes.
    #[test]
    fn verified_good_invariants() {
        let loader = read_anchor(LOADER);
        let pt = read_anchor(PT);
        let sd = read_anchor(DOOR);
        let pool = read_anchor(POOL);
        let pack = read_anchor(PACK);
        let deleg = read_anchor(DELEG);

        // D-PMREG-1 verified: the grant_untyped twin mint is R|W|G —
        // the created_cap_rights inheritance ceiling.
        assert!(
            loader.contains(
                "libveridian::types::CapRights::RW.0\n                | libveridian::types::CapRights::GRANT.0"
            ),
            "D-PMREG-1: pm_loader grant_untyped mint rights drifted from R|W|G"
        );

        // Sentinel-name funnel is total: every proc-row producer —
        // door decode AND pack-seed replay — passes the pull-safe gate.
        for needle in [
            "fn name_field_pull_safe",
            "!name_field_pull_safe(&field)",
            "is_lapse_word(word)",
        ] {
            assert!(
                pt.contains(needle),
                "proc_table sentinel funnel missing {needle}"
            );
        }
        for needle in ["fn decode_name", "is_lapse_word"] {
            assert!(sd.contains(needle), "door name decode missing {needle}");
        }

        // Deposit hygiene: revoke_deposits caps at the kernel's
        // three-slot bound and runs on every refusal leg.
        for needle in ["fn revoke_deposits", "extra_caps_count", "cap_slots"] {
            assert!(sd.contains(needle), "deposit hygiene missing {needle}");
        }

        // Reap ordering: consume-record → delete → revoke → mark →
        // release → notify, and the proc-table-full typed refusal.
        for needle in [
            "fn reap_dead_band",
            // Re-aim (corr-probe-death-siblings): sweep_dead_domains
            // retired — the R|W|G probe could not prove a foreign tid
            // dead; stale BOOT_DOMAIN_TIDS entries are inert (tids are
            // never reused). The retirement note keeps the name.
            "sweep_dead_domains",
            "fn band_dead_status",
            "SPAWN_ERR_PROC_TABLE_FULL",
            "tid_is_spawned",
            "PM_SPAWN_CLIENTS",
        ] {
            assert!(sd.contains(needle), "sweep/gate machinery missing {needle}");
        }

        // Boundedness: the pack sentinel probe spins a fixed bound;
        // the pool geometry constants hold at audited values; the
        // staging bound is declared.
        assert!(
            pack.contains("0..1_000_000u32"),
            "pack sentinel probe bound drifted"
        );
        for needle in [
            "pub const SPAWN_POOL_BASE: u64 = 3760;",
            "pub const MAX_SPAWNED_PROGRAMS: usize = 4;",
            "pub const PROGRAM_BAND_STRIDE: u64 = 32;",
            "pub const SPAWNED_STAGE_SLOTS: u64 = 29;",
            "pub const SPAWN_DOOR_PROBE_TCB_SLOT: u64 = 944;",
            "pub const fn band_index_of",
        ] {
            assert!(pool.contains(needle), "pool geometry pin missing {needle}");
        }
        assert!(
            sd.contains("demand + 5 > spawn_pool::SPAWNED_STAGE_SLOTS"),
            "program_preflight staging bound drifted"
        );

        // Sentinel-last ordering: the pack build precedes the
        // registry-endpoint mint pm spins on.
        let pack_pos = deleg
            .find("if !build_delegation_pack(archive)")
            .expect("delegation pack build missing");
        let sentinel_pos = deleg
            .find("PM_REGISTRY_ENDPOINT_SLOT,\n        libveridian::types::CapRights::WRITE.0 | libveridian::types::CapRights::GRANT.0")
            .expect("sentinel registry mint missing");
        assert!(
            pack_pos < sentinel_pos,
            "sentinel mint must follow the delegation pack build"
        );

        // F-PMINT-2 hazard evidence at truth: pm's own stage span in
        // init's root occupies the same numbers the pm-root pool uses.
        for needle in ["base: 3760", "limit: 3888", "pm-root territory"] {
            assert!(
                deleg.contains(needle),
                "init-side pm stage span pin missing {needle}"
            );
        }

        // Single-threaded write-before-publish: seed replay happens
        // inside mount() before serve() opens the door.
        let main = read_anchor(MAIN);
        let mount_pos = main.find("pack::mount").expect("pack mount missing");
        let serve_pos = main.find("spawn_door::serve").expect("door serve missing");
        assert!(mount_pos < serve_pos, "seed replay must precede door serve");

        // Re-aim (w25-loader-harden): the tar twins DIVERGED by lane
        // grant — F-TAR-1 hardened init/src/tar.rs inside the init
        // grant only (checked octal/span arithmetic); pm/src/tar.rs
        // is outside the lane's file surface, so it must hold its
        // lane-base bytes verbatim until its own grant lands.
        let base_blob = {
            let out = std::process::Command::new("git")
                .args([
                    "show",
                    "e18cb3b84e39087bd7cc5b94d35ef471f65deb2b:pm/src/tar.rs",
                ])
                .current_dir(repo_root())
                .output()
                .expect("git show runs");
            assert!(out.status.success(), "git show lane-base tar.rs failed");
            String::from_utf8_lossy(&out.stdout).to_string()
        };
        assert_eq!(
            read_anchor(TAR),
            base_blob,
            "pm tar.rs drifted from its lane-base blob"
        );
    }

    /// `let _ =` census — every drop-silently site at audited count;
    /// a new tolerated fallible op fails the suite.
    #[test]
    fn drop_silently_census() {
        for (f, want) in [
            (PACK, 2usize), // PROBE_SLOT revokes :39, :54
            (LOADER, 4),    // spawn_unwind tolerated teardown
            (RT, 1),        // best-effort print
            (DOOR, 6),      // Re-aim (pm-internals-r1-corr): F-PMINT-8
                            // made the rollback delete checked —
                            // revoke_band ×3 + reap delete +
                            // revoke_deposits + the doc-comment
                            // mention remain
        ] {
            let n = read_anchor(f).matches("let _ =").count();
            assert_eq!(n, want, "{f}: drop-silently census drifted ({n} != {want})");
        }
    }

    /// Report pins: verdict, findings table census, section markers.
    #[test]
    fn report_sections() {
        let r = read_anchor(REPORT);
        for needle in [
            "0 critical / 2 Major / 2 minor / 5 nit",
            "F-PMINT-1",
            "F-PMINT-2",
            "F-PMINT-3",
            "F-PMINT-4",
            "F-PMINT-5",
            "F-PMINT-6",
            "F-PMINT-7",
            "F-PMINT-8",
            "F-PMINT-9",
            "eb876f49",
            "band_base",
            "vaddr_here",
            "name_field_pull_safe",
            "D-PMREG-1",
            "sentinel",
        ] {
            assert!(r.contains(needle), "AUDIT-PM-INTERNALS.md missing {needle}");
        }
        let rows = r.lines().filter(|l| l.starts_with("| F-PMINT-")).count();
        assert_eq!(rows, 9, "findings row count drifted");
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_pmint;" || crate::successor_admits(last_mod.trim()),
            "r_audit_pmint must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_pmint\"", "\"| audit-pm-internals |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-pm-internals |") || crate::successor_admits(last),
            "audit-pm-internals must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-pm-internals)` marker census — 4 in lib.rs
    /// (MODS insert, ROWS insert, expected_count new-keys block, END
    /// decl block); zero production bytes changed by this lane.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-pm-internals)").count(),
            4,
            "Re-aim (audit-pm-internals) marker census drifted"
        );
    }
}
