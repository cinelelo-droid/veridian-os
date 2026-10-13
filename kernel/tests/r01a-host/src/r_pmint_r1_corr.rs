//! r_pmint_r1_corr — lane corr/pm-internals-r1: closes every finding
//! of `docs/audits/AUDIT-PM-INTERNALS.md` (lane audit/pm-internals):
//! the audit's defect pins were authored to fail on the unfixed tree;
//! this file pins the REPAIRED shapes so a regression re-opens the
//! failure instead of silently reverting to the defect.
//!
//!   * F-PMINT-1 (M): pm_loader's PT_LOAD per-byte copy again carries
//!     the parent loader's `vaddr_here < p_vaddr` guard +
//!     `checked_add` file-offset arithmetic — no unchecked
//!     `page_vaddr - p_vaddr` underflow survives.
//!   * F-PMINT-2 (M, latent): `ProcRow.spawned` discriminates
//!     pm-pool spawn rows from init-root seed anchors; the door's
//!     RUN commit records `true`, the pack seed replay `false`, and
//!     KILL consults the flag BEFORE the geometric `band_index_of`
//!     resolve — a recorded pm seed row can never KILL band 0's
//!     occupant. `mark_exited`/`mark_killed` gate on the same flag.
//!   * F-PMINT-3 (m): pack.rs's header seed bound is
//!     `checked_mul`/`checked_add` — a wrapping count refuses
//!     malformed, never reads past the header page.
//!   * F-PMINT-4 (m): `spawn_negotiate_version` refuses an inverted
//!     `min > max` window (`None` → `unsupported-version`).
//!   * Nits: F-PMINT-5 pm-root doc relabels (init-root was stale
//!     geometry post-extraction), F-PMINT-6 `record_tid` asserts
//!     `used[index]`, F-PMINT-7 `record` refuses strip-to-empty
//!     names, F-PMINT-8 the proc-table-full rollback's delete is
//!     CHECKED (refusal keeps the band claimed + records the tid so
//!     the sweep reaps it) and reports `notify_registry_exit`, and
//!     F-PMINT-9 deletes the dead init-era door-thread constants.
//!   * `| pm-internals-r1-corr |` is the END ledger row and
//!     `kernel/logs/solo-integration/pm-internals-r1-corr.cmd.txt` holds
//!     the verbatim gate tails. Corrective doc:
//!     `docs/corr/PM-INTERNALS-R1.md`.
//!
//! Re-aim (pm-internals-r1-corr): this lane's own pin file reads
//! `expected_count`/`current_value`/`successor_admits` — the central
//! table is the ledger of truth it asserts.

#[cfg(test)]
mod tests {
    use crate::proc_table::ProcTable;
    use crate::source_pins::{read_anchor, repo_root};
    use crate::spawn_contract as sc;
    use crate::spawn_pool::{band_index_of, SpawnPool, SPAWN_POOL_BASE, SPAWN_POOL_LIMIT};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-internals-r1-corr.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const DOC: &str = "docs/corr/PM-INTERNALS-R1.md";
    const PACK: &str = "pm/src/pack.rs";
    const LOADER: &str = "pm/src/pm_loader.rs";
    const PT: &str = "pm/src/proc_table.rs";
    const DOOR: &str = "pm/src/spawn_door.rs";
    const POOL: &str = "pm/src/spawn_pool.rs";
    const SCC: &str = "shared/src/spawn_contract.rs";

    /// F-PMINT-1 repaired: the copy loop skips bytes below p_vaddr
    /// and forms every file offset via checked_add — the unchecked
    /// `page_vaddr - p_vaddr` is gone from pm_loader entirely.
    #[test]
    fn f_pmint1_loader_guard_restored() {
        let loader = read_anchor(LOADER);
        for needle in [
            "vaddr_here < phdr.p_vaddr",
            "checked_add(vaddr_here - phdr.p_vaddr)",
            "phdr.p_offset.checked_add(phdr.p_filesz)",
        ] {
            assert!(
                loader.contains(needle),
                "F-PMINT-1 fix shape missing {needle}"
            );
        }
        for absent in ["page_vaddr - phdr.p_vaddr", "file_off_base"] {
            assert!(
                !loader.contains(absent),
                "F-PMINT-1: unchecked {absent} shape survived"
            );
        }
        // The checked-end refusal unwinds like every other loader
        // failure arm — spawn_unwind + typed false, never a panic.
        let at = loader
            .find("let Some(copy_file_end)")
            .expect("checked copy_file_end gone");
        let body = &loader[at..at + 600];
        assert!(
            body.contains("spawn_unwind(spec, stage + 1, true)") && body.contains("return false;"),
            "F-PMINT-1: the checked-end refusal must unwind + refuse"
        );
    }

    /// F-PMINT-2 repaired: the row kind is explicit — `spawned` is a
    /// ProcRow field recorded `true` only by the door's commit and
    /// `false` by the pack seed replay; op_kill checks provenance
    /// BEFORE geometry, and the mark_* lattice gates on it.
    #[test]
    fn f_pmint2_provenance_discriminates() {
        let pt = read_anchor(PT);
        let sd = read_anchor(DOOR);
        let pack = read_anchor(PACK);
        assert!(pt.contains("spawned: bool"), "ProcRow lost spawned");
        // Producers pass the honest flag — door true, seeds false.
        assert!(
            sd.contains("proc_table::record(name_str, band.cnode_slot, true)"),
            "door commit lost the spawned=true record"
        );
        assert!(
            pack.contains("proc_table::record(name, band_base, false)"),
            "pack seed replay lost the spawned=false record"
        );
        // op_kill: the provenance refusal precedes the geometric
        // band resolve — ordering is the mechanism.
        let kill_at = sd.find("fn op_kill(").expect("op_kill gone");
        let kill_end = sd[kill_at..]
            .find("\nfn ")
            .map(|i| kill_at + i)
            .unwrap_or(sd.len());
        let kill = &sd[kill_at..kill_end];
        let prov = kill
            .find("if !row.spawned")
            .expect("op_kill lost the provenance gate");
        let geo = kill
            .find("band_index_of(row.band_base)")
            .expect("op_kill lost the band resolve");
        assert!(
            prov < geo,
            "F-PMINT-2: provenance must gate before band_index_of"
        );
        // The sweep/kill mark legs target spawned rows only.
        assert_eq!(
            pt.matches("r.spawned").count(),
            2,
            "F-PMINT-2: mark_exited/mark_killed must both gate on spawned"
        );
        // Behavioral: a seed row carrying a pool-shaped anchor stays
        // seed-kind — geometry alone still resolves the anchor (the
        // collision is structural), so only the flag discriminates.
        let mut t = ProcTable::new();
        let pid = t.record("pm", SPAWN_POOL_BASE, false);
        assert!(pid != 0);
        assert!(!t.row(0).spawned, "seed row minted as spawned");
        assert_eq!(band_index_of(SPAWN_POOL_BASE), Some(0));
        let spawned_pid = t.record("hello.elf", SPAWN_POOL_BASE + 32, true);
        assert!(spawned_pid != 0);
        assert!(t.row(1).spawned, "pool spawn lost spawned=true");
        assert!(SPAWN_POOL_BASE + 32 < SPAWN_POOL_LIMIT);
    }

    /// F-PMINT-3 repaired: the seed bound is checked arithmetic and
    /// the mount keeps its six FATAL arms.
    #[test]
    fn f_pmint3_checked_seed_bound() {
        let pack = read_anchor(PACK);
        for needle in ["checked_mul", "checked_add", "> 512", "map_or(true"] {
            assert!(
                pack.contains(needle),
                "F-PMINT-3 fix shape missing {needle}"
            );
        }
        assert!(
            !pack.contains("8 + PM_PACK_SEED_WORDS * (n_proc + n_tids)"),
            "F-PMINT-3: wrapping bound survived"
        );
        // The corrected files hold their central-table cells — this
        // file is a table user by construction.
        for p in [PACK, LOADER, PT, DOOR, POOL] {
            assert_eq!(
                read_anchor(p).lines().count(),
                crate::expected_count(p),
                "{p}: LoC drifted from the post-fix cell"
            );
        }
        assert_eq!(
            crate::current_value("census:fatal_pm_pack"),
            "6",
            "fatal_pm_pack census drifted — mount must keep six halt arms"
        );
    }

    /// F-PMINT-4 repaired + exercised: an inverted window is `None`.
    #[test]
    fn f_pmint4_inverted_window_refused() {
        let scc = read_anchor(SCC);
        assert!(
            scc.contains("client_min > client_max"),
            "F-PMINT-4: inverted-window gate missing"
        );
        assert_eq!(sc::spawn_negotiate_version(3, 1), None);
        assert_eq!(sc::spawn_negotiate_version(2, 0), None);
        // Controls: a sane window still negotiates max-of-intersection.
        assert_eq!(sc::spawn_negotiate_version(1, 3), Some(3));
        assert_eq!(sc::spawn_negotiate_version(1, 2), Some(2));
        assert_eq!(sc::spawn_negotiate_version(0, 1), Some(1));
        // Out-of-window refusals unchanged.
        assert_eq!(sc::spawn_negotiate_version(4, 4), None);
    }

    /// F-PMINT-5/6/9 repaired: pm-root relabels, the record_tid
    /// used-guard, and the dead constants deleted. Behavioral: a tid
    /// written to a FREE band does not bind.
    #[test]
    fn f_pmint5_6_9_pool_hygiene() {
        let pool = read_anchor(POOL);
        assert!(
            pool.contains("First pm-root slot of the spawned-program pool"),
            "F-PMINT-5: SPAWN_POOL_BASE doc not relabeled pm-root"
        );
        for absent in [
            "SPAWN_DOOR_TCB_SLOT",
            "SPAWN_DOOR_STACK_BASE",
            "SPAWN_DOOR_STACK_PAGES",
        ] {
            assert_eq!(
                pool.matches(absent).count(),
                0,
                "F-PMINT-9: dead constant {absent} survived"
            );
        }
        let at = pool.find("pub fn record_tid").expect("record_tid gone");
        let body = &pool[at..at + 400];
        assert!(
            body.contains("self.used[index]"),
            "F-PMINT-6: record_tid writes without the used guard"
        );
        // Free-band writes are refused; acquired bands record.
        let mut p = SpawnPool::new();
        p.record_tid(0, 77);
        assert_eq!(p.band_tid(0), 0, "free band accepted a tid");
        let i = p.acquire().expect("fresh pool exhausted");
        p.record_tid(i, 77);
        assert_eq!(p.band_tid(i), 77);
        p.release(i);
        assert_eq!(p.band_tid(i), 0, "release must clear the tid");
        p.record_tid(i, 88);
        assert_eq!(p.band_tid(i), 0, "released band accepted a tid");
    }

    /// F-PMINT-7/8 repaired: empty-name refusal at the funnel, the
    /// rollback's delete is checked, and the lease notify fires.
    #[test]
    fn f_pmint7_8_record_and_rollback() {
        let pt = read_anchor(PT);
        assert!(
            pt.contains("stripped.is_empty()"),
            "F-PMINT-7: record does not refuse a strip-to-empty name"
        );
        // Ordering: the empty refusal runs before the sentinel guard
        // and pid assignment — no row, no pid consumed.
        let rec = pt.find("pub fn record(").expect("record gone");
        let strip = pt[rec..].find("strip_suffix").expect("strip gone");
        let empty = pt[rec..]
            .find("stripped.is_empty()")
            .expect("empty refusal gone");
        let guard = pt[rec..]
            .find("name_field_pull_safe(&field)")
            .expect("guard gone");
        let pid = pt[rec..]
            // Re-aim (u52): sentinel skipping makes this local mutable;
            // the original invalid-name-before-PID ordering remains required.
            .find("let mut pid = self.next_pid;")
            .or_else(|| pt[rec..].find("let pid = self.next_pid;"))
            .expect("pid gone");
        assert!(strip < empty && empty < guard && guard < pid);
        let mut t = ProcTable::new();
        assert_eq!(t.record(".elf", 500, true), 0);
        assert_eq!(t.record("", 500, false), 0);
        assert_eq!(t.len(), 0, "empty names minted rows");

        let sd = read_anchor(DOOR);
        let rec_at = sd
            .find("proc_table::record(name_str, band.cnode_slot, true)")
            .expect("door record gone");
        let rollback = &sd[rec_at..(rec_at + 2000).min(sd.len())];
        assert!(
            rollback.contains("if tcb_delete(band.tcb_slot) == u64::MAX"),
            "F-PMINT-8: rollback delete is still tolerated"
        );
        assert!(
            rollback.contains("notify_registry_exit(spawn_tid)"),
            "F-PMINT-8: rollback skips the lease report"
        );
        assert!(
            !rollback.contains("let _ = tcb_delete"),
            "F-PMINT-8: tolerated live-thread delete survived"
        );
        // The drop-silently census this audit ran — door down one.
        assert_eq!(sd.matches("let _ =").count(), 6);
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar tails,
    /// and the corrective doc carries every finding id.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_pmint_r1_corr;"
                || crate::successor_admits(last_mod.trim()),
            "r_pmint_r1_corr must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_pmint_r1_corr\"", "\"| pm-internals-r1-corr |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-internals-r1-corr |") || crate::successor_admits(last),
            "pm-internals-r1-corr must be the ledger END row"
        );
        let doc = read_anchor(DOC);
        for id in [
            "F-PMINT-1",
            "F-PMINT-2",
            "F-PMINT-3",
            "F-PMINT-4",
            "F-PMINT-5",
            "F-PMINT-6",
            "F-PMINT-7",
            "F-PMINT-8",
            "F-PMINT-9",
        ] {
            assert!(doc.contains(id), "corrective doc missing {id}");
        }
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // The pin file itself lives where the harness mounts it.
        assert!(
            repo_root()
                .join("kernel/tests/r01a-host/src/r_pmint_r1_corr.rs")
                .exists(),
            "pin file not at the mounted path"
        );
    }
}
