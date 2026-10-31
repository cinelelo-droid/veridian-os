//! r_rev_pmint_r1 — lane `rev/pm-internals-r1`: hostile re-review of
//! the merged `corr/pm-internals-r1` corrective (merge `980234a8`,
//! lane commit `6573a93c` on `hoplite/parion-f1e092d0`). Verdict
//! `docs/audits/REV-PM-INTERNALS-R1.md`: SOUND — 0c/0M/0m/2n.
//!
//! Mechanism verification (all five assigned attack axes closed):
//!
//!   (a) `ProcRow.spawned` is a two-producer closed set — the door's
//!       RUN commit (`proc_table::record(name_str, band.cnode_slot,
//!       true)` at spawn_door.rs:726) and the pack seed replay
//!       (`record(name, band_base, false)` at pack.rs:115) are the
//!       ONLY `proc_table::record(` call sites under pm/src; the
//!       flag is never assigned post-mint; `op_kill`'s sole
//!       `band_index_of` call sits behind `!row.spawned`; and
//!       `mark_exited`/`mark_killed` predicate on `r.spawned`. The
//!       latent defect was REAL: init's `PM_STAGE_SPAN = 3760..3888`
//!       equals `SPAWN_POOL_BASE..LIMIT`, so pm's own delegation-pack
//!       seed row records `band_base == 3760` = band 0's cnode_slot —
//!       pre-fix `kill <pm-pid>` resolved band 0 through
//!       `band_index_of` and would erase the pool program parked
//!       there.
//!   (b) the restored PT_LOAD copy is the parent `init/src/loader.rs`
//!       idiom line-for-line — same `vaddr_here < phdr.p_vaddr` skip,
//!       same `checked_add(vaddr_here - phdr.p_vaddr)` file offset,
//!       same `file_pos < copy_file_end && file_pos < elf_data.len()`
//!       double bound; pm's extra outer `p_offset + p_filesz <= len`
//!       gate and `p_filesz > p_memsz` refusal pre-exist this lane.
//!   (c) `SPAWN_ERR_NOT_SPAWNED = 11` pre-exists inside
//!       `SPAWN_ERR_CODES_V2` (ordinals untouched — V1 stays [10]);
//!       the door's `SPAWN_ERR_` census moved 33→34 by textual arms,
//!       not wire codes.
//!   (d) rollback ordering: `tcb_delete` resolves before
//!       `notify_registry_exit` in BOTH arms (refusal keeps the band
//!       + records the tid for the sweep; success revokes + releases
//!       then notifies) — and the registry re-proves the tid before
//!       acting (`LEASE_OWNER_LIVE`), so notify is advisory anyway.
//!   (e) re-derivation honesty verified on parent `4d0698b0`: the
//!       corr pin file fails to COMPILE there (`record` arity 2, no
//!       `spawned` field) and `r_audit_pmint::defect_pins` FAILS at
//!       F-PMINT-1 — the defect pins discriminate.
//!
//! Nits bound at current truth:
//!   n-PMIR-1 — `docs/corr/PM-INTERNALS-R1.md`'s F-PMINT-1 "copy loop
//!       is now" block misquotes the destination as `(stage_base +
//!       phdr.p_vaddr + byte as u64)`; the committed code (and the
//!       parent idiom) writes `(SCRATCH + byte as u64)` /
//!       `(scratch_base + byte as u64)`. Doc-vs-code drift in a block
//!       claiming verbatim.
//!   n-PMIR-2 — pm_loader's inner `let Some(copy_file_end) =
//!       p_offset.checked_add(p_filesz)` else-arm is unreachable:
//!       the outer `match phdr.p_offset.checked_add(phdr.p_filesz)`
//!       gate already proves the sum Some (and ≤ len). Harmless
//!       belt-and-suspenders mirroring the parent idiom.
//!
//! Zero production bytes — pins + report + ledger + sidecar.

#[cfg(test)]
mod tests {
    use crate::proc_table::ProcTable;
    use crate::source_pins::{read_anchor, repo_root};
    use crate::spawn_contract as sc;
    use crate::spawn_pool::{band_index_of, SPAWN_POOL_BASE, SPAWN_POOL_LIMIT};
    use crate::successor_admits;

    const PM_PT: &str = "pm/src/proc_table.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const PM_PACK: &str = "pm/src/pack.rs";
    const PM_POOL: &str = "pm/src/spawn_pool.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const PM_DELEG: &str = "init/src/pm_delegation.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const SCC: &str = "shared/src/spawn_contract.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const CORR_DOC: &str = "docs/corr/PM-INTERNALS-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-pm-internals-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const AUDIT: &str = "docs/audits/REV-PM-INTERNALS-R1.md";

    /// Concatenate every pm/src/*.rs file for call-site censuses.
    fn pm_sources() -> String {
        let mut out = String::new();
        let mut files: Vec<_> = std::fs::read_dir(repo_root().join("pm/src"))
            .expect("pm/src unreadable")
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.file_name().to_string_lossy().ends_with(".rs")
            })
            .collect();
        files.sort_by_key(|e| e.file_name());
        for e in files {
            out.push_str(
                &std::fs::read_to_string(e.path()).expect("pm source"),
            );
            out.push('\n');
        }
        out
    }

    /// Slice a `fn name(` body out of a source blob (up to the next
    /// same-depth `fn ` decl or EOF).
    fn fn_body<'a>(src: &'a str, decl: &str) -> &'a str {
        let start = src
            .find(decl)
            .unwrap_or_else(|| panic!("{decl:?} missing"));
        let rest = &src[start..];
        let end = rest[1..]
            .find("\nfn ")
            .map(|i| i + 1)
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// (a) `spawned` is written by exactly two producers with honest
    /// values and never mutated after mint.
    #[test]
    fn provenance_two_producer_closed() {
        let pt = read_anchor(PM_PT);
        let door = read_anchor(PM_DOOR);
        let pack = read_anchor(PM_PACK);
        let pm_all = pm_sources();

        // The flag exists on the row type and mints false by default.
        assert!(pt.contains("pub spawned: bool"), "spawned field missing");
        assert!(pt.contains("spawned: false"), "ProcRow::EMPTY mints true?");
        assert!(
            !pt.contains(".spawned = "),
            "spawned is mutated post-mint in proc_table.rs"
        );

        // Exactly two record() producers across pm/src, both honest.
        let sites = pm_all.matches("proc_table::record(").count();
        assert_eq!(
            sites, 2,
            "proc_table::record( call-site census drifted"
        );
        assert!(
            door.contains("proc_table::record(name_str, band.cnode_slot, true)"),
            "door commit must mint spawned=true"
        );
        assert!(
            pack.contains("proc_table::record(name, band_base, false)"),
            "pack seed replay must mint spawned=false"
        );

        // mark_exited/mark_killed both predicate on r.spawned.
        let flags = pt.matches("r.spawned").count();
        assert_eq!(flags, 2, "mark_* r.spawned predicates drifted");

        // band_index_of is callable only from op_kill.
        let defs = pm_all.matches("band_index_of(").count();
        assert_eq!(
            defs, 2,
            "band_index_of surface drifted (pool def + door call)"
        );
        assert!(
            door.matches("band_index_of(").count() == 1,
            "a second band_index_of call appeared in the door"
        );

        // Behavioral: the two producer flags land on the row.
        let mut t = ProcTable::new();
        let seed_pid = t.record("pm.elf", SPAWN_POOL_BASE, false);
        let door_pid = t.record("hello.elf", SPAWN_POOL_BASE + 32, true);
        assert!(seed_pid > 0 && door_pid > 0);
        let seed_row = t.find(seed_pid).expect("seed row");
        let door_row = t.find(door_pid).expect("door row");
        assert!(!seed_row.spawned, "seed anchor carries spawned");
        assert!(door_row.spawned, "door row lost spawned");
    }

    /// (a) The latent F-PMINT-2 collision is REAL: pm's own seed
    /// row anchors at PM_STAGE_SPAN.base == SPAWN_POOL_BASE — band 0.
    #[test]
    fn pm_seed_row_collides_pool_band_zero() {
        let deleg = read_anchor(PM_DELEG);
        let imain = read_anchor(INIT_MAIN);
        let pool = read_anchor(PM_POOL);

        // pm's init-side stage span IS the pool band range.
        assert!(deleg.contains("base: 3760"));
        assert!(deleg.contains("limit: 3888"));
        assert!(deleg.contains("record_proc"));
        assert!(pool.contains("SPAWN_POOL_BASE: u64 = 3760"));

        // init writes pm's seed row with band_base = stage_span.base.
        assert!(
            imain.contains("spec.stage_span.base"),
            "pm seed row no longer anchors on stage_span.base"
        );

        // Behavioral witness: that band_base resolves to band 0 —
        // without the spawned gate, `kill <pm-pid>` would erase
        // pool program 0's binding.
        assert_eq!(band_index_of(SPAWN_POOL_BASE), Some(0));
        assert_eq!(band_index_of(SPAWN_POOL_BASE + 1), None);
        assert_eq!(band_index_of(SPAWN_POOL_LIMIT), None);
        let mut t = ProcTable::new();
        let pm_pid = t.record("pm.elf", SPAWN_POOL_BASE, false);
        let row = t.find(pm_pid).expect("pm seed row");
        assert!(!row.spawned && row.band_base == SPAWN_POOL_BASE);
    }

    /// (a)+(c) op_kill lattice: the provenance gate precedes the
    /// geometric resolve and both refuse SPAWN_ERR_NOT_SPAWNED.
    #[test]
    fn op_kill_gates_provenance_before_geometry() {
        let door = read_anchor(PM_DOOR);
        let body = fn_body(&door, "fn op_kill(");
        let prov = body
            .find("if !row.spawned")
            .expect("provenance gate missing");
        let geom = body
            .find("band_index_of(row.band_base)")
            .expect("geometric resolve missing");
        assert!(
            prov < geom,
            "band_index_of reached before the spawned gate"
        );
        let mut seen = 0;
        for _ in body.match_indices("SPAWN_ERR_NOT_SPAWNED") {
            seen += 1;
        }
        assert_eq!(
            seen, 2,
            "op_kill must refuse NOT_SPAWNED in both the provenance \
             and geometric arms"
        );
    }

    /// (b) The restored PT_LOAD copy loop is the parent loader's
    /// idiom — every guard needle exists verbatim in both loaders.
    #[test]
    fn loader_idiom_parity_with_parent() {
        let pm = read_anchor(PM_LOADER);
        let init = read_anchor(INIT_LOADER);
        for needle in [
            "vaddr_here < phdr.p_vaddr",
            "checked_add(vaddr_here - phdr.p_vaddr)",
            "phdr.p_offset.checked_add(phdr.p_filesz)",
            "file_pos < copy_file_end && file_pos < elf_data.len() as u64",
            "for byte in 0..4096usize",
        ] {
            assert!(pm.contains(needle), "pm_loader dropped {needle:?}");
            assert!(init.contains(needle), "parent lacks {needle:?}");
        }
        // The unsafe shapes must stay dead.
        for dead in ["file_off_base", "page_vaddr - phdr.p_vaddr"] {
            assert!(!pm.contains(dead), "unsafe shape {dead:?} re-appeared");
        }
        // pm's stricter outer envelope gate is intact.
        assert!(
            pm.contains("malformed segment file range"),
            "malformed-range unwind missing"
        );
        assert!(pm.contains("p_filesz > phdr.p_memsz")
            || pm.contains("phdr.p_filesz > phdr.p_memsz"),
            "filesz>memsz refusal missing");
        // Destination scratch base differs by name only.
        assert!(pm.contains("(SCRATCH + byte as u64)"));
        assert!(init.contains("(scratch_base + byte as u64)"));
    }

    /// (c) NOT_SPAWNED sits inside the closed V2 alphabet with zero
    /// ordinal drift; the door census moved by textual arms only.
    #[test]
    fn err_alphabet_closed_no_wire_drift() {
        let scc = read_anchor(SCC);
        assert!(
            scc.contains("pub const SPAWN_ERR_NOT_SPAWNED: u64 = 11;"),
            "NOT_SPAWNED ordinal drifted"
        );
        assert_eq!(sc::SPAWN_ERR_CODES_V2.len(), 6);
        assert_eq!(sc::SPAWN_ERR_CODES_V2[0], sc::SPAWN_ERR_NOT_SPAWNED);
        assert_eq!(sc::SPAWN_ERR_CODES_V1.len(), 10);
        // SPAWN_ERR_ census in the door: 34 textual occurrences.
        let door = read_anchor(PM_DOOR);
        assert_eq!(
            door.matches("SPAWN_ERR_").count(),
            33, // Re-aim (corr-probe-death-siblings): -1 — stale-binding leg retired
            "door SPAWN_ERR_ census drifted"
        );
        // Inverted-window refusal (F-PMINT-4) intact.
        assert!(scc.contains("client_min > client_max"));
        assert_eq!(sc::spawn_negotiate_version(3, 1), None);
        assert_eq!(sc::spawn_negotiate_version(1, 2), Some(2));
    }

    /// (d) Rollback ordering: delete resolves before notify in both
    /// arms; the registry re-proves the tid before acting.
    #[test]
    fn rollback_delete_then_notify() {
        let door = read_anchor(PM_DOOR);
        // F-PMINT-8 rollback block: checked delete, then notify.
        let del = door
            .find("if tcb_delete(band.tcb_slot) == u64::MAX")
            .expect("checked rollback delete missing");
        let notify = door[del..]
            .find("notify_registry_exit(spawn_tid)")
            .expect("rollback notify missing");
        assert!(notify > 0, "notify precedes delete result");
        let refused = &door[del..del + notify];
        assert!(
            refused.contains("pool.record_tid(index, spawn_tid)"),
            "refused arm no longer records the tid for the sweep"
        );
        assert!(
            refused.contains("pool.release(index)"),
            "success arm no longer releases the band"
        );
        // record_tid carries the used-guard (F-PMINT-6).
        let pool = read_anchor(PM_POOL);
        let rt = fn_body(&pool, "pub fn record_tid(");
        assert!(
            rt.contains("self.used[index]"),
            "record_tid lost its used-guard"
        );
        // The registry treats notify as advisory — it re-proves the
        // tid through REGISTRY_PROBE_TCB_SLOT (LEASE_OWNER_LIVE).
        let reg = read_anchor(REGISTRY);
        assert!(reg.contains("LEASE_OWNER_LIVE"));
        assert!(
            reg.contains(
                "tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, dead_tid).is_ok()"
            ),
            "registry no longer re-proves dead_tid"
        );
        // The dead init-era door constants stay deleted (F-PMINT-9).
        for dead in [
            "SPAWN_DOOR_TCB_SLOT",
            "SPAWN_DOOR_STACK_BASE",
            "SPAWN_DOOR_STACK_PAGES",
        ] {
            let pm_all = pm_sources();
            assert!(
                !pm_all.contains(dead),
                "dead constant {dead:?} resurrected"
            );
        }
    }

    /// F-PMINT-3/7 fix shapes + (e) the corr pins' own needles are
    /// absent on the pre-fix parent shape — non-vacuous re-derivation
    /// verified at merge time (parent 4d0698b0: r_pmint_r1_corr fails
    /// to COMPILE, r_audit_pmint::defect_pins FAILS at F-PMINT-1).
    #[test]
    fn fix_shapes_hold_on_tip() {
        let pack = read_anchor(PM_PACK);
        let pt = read_anchor(PM_PT);
        assert!(
            pack.contains("PM_PACK_SEED_WORDS")
                && pack.contains("checked_mul(n_proc.checked_add(n_tids).unwrap_or(usize::MAX))")
                && pack.contains(".and_then(|words| words.checked_add(8))")
                && pack.contains(".map_or(true, |words| words > 512)"),
            "checked pack seed bound drifted"
        );
        assert!(
            pt.contains("stripped.is_empty()"),
            "strip-to-empty refusal missing"
        );
        assert!(
            pt.contains("name_field_pull_safe") && pt.contains("stripped"),
            "record() refusal domain drifted"
        );
        // Door census invariants pinned by the corr lane still hold.
        let door = read_anchor(PM_DOOR);
        assert_eq!(door.matches("let _ =").count(), 6);
        assert_eq!(
            door.matches("notify_registry_exit").count(),
            4 // Re-aim (corr-probe-death-siblings): -2 — stale-binding + sweep reports retired
        );
    }

    /// n-PMIR-1 + n-PMIR-2 bound at current truth.
    #[test]
    fn nits_bound_at_current_truth() {
        // n-PMIR-1: the corr doc's F-PMINT-1 block claims verbatim
        // restore but misquotes the destination operand.
        let doc = read_anchor(CORR_DOC);
        assert!(
            doc.contains("(stage_base + phdr.p_vaddr + byte as u64)"),
            "n-PMIR-1 flipped — re-derive the review"
        );
        // n-PMIR-2: the inner copy_file_end else-arm is unreachable —
        // the outer match already proved the sum Some.
        let pm = read_anchor(PM_LOADER);
        assert!(
            pm.matches("phdr.p_offset.checked_add(phdr.p_filesz)")
                .count()
                >= 3,
            "n-PMIR-2 flipped — outer gate/inner else-arm shape moved"
        );
    }

    /// Lane bookkeeping: MODS/ROWS membership, END decl, ledger row,
    /// audit doc, sidecar.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_pmint_r1\"",
            "\"| rev-pm-internals-r1 |\"",
        ] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let last_decl = lib.trim_end().lines().last().unwrap_or("").trim_end();
        assert!(
            last_decl == "pub mod r_rev_pmint_r1;"
                || successor_admits(last_decl),
            "r_rev_pmint_r1 must be the END decl or a successor"
        );
        let tr = read_anchor(TRACK_U);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| rev-pm-internals-r1 |")
                || successor_admits(last),
            "rev-pm-internals-r1 must be the ledger END row"
        );
        let audit = read_anchor(AUDIT);
        for needle in ["SOUND", "n-PMIR-1", "n-PMIR-2"] {
            assert!(audit.contains(needle), "audit missing {needle:?}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP", "BASE", "BRANCH", "VERDICT", "GATES"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }
}
