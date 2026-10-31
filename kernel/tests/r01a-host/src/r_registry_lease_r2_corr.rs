//! Lane `corr/registry-lease-r2` (r_registry_lease_r2_corr): the
//! doc-only corrective closing REV-REGISTRY-LEASE-R1
//! (`docs/audits/REV-REGISTRY-LEASE-R1.md`, verdict REVISE —
//! 0c/0M/1m/1n, merged at `450e8296`). Both findings were
//! documentation arithmetic/wording — no mechanism change.
//!   * R-RL2-R1 (m) — the documented ≤16×400ms ≈ 6.4s stall bound
//!     counted only `sweep_dead_domains`' notifies. The triggering
//!     ops also ride `reap_dead_bands` (≤ MAX_SPAWNED_PROGRAMS = 4
//!     deadline-armed notifies per pass, at `spawn_named` head,
//!     `op_kill` head, and the STATUS arm) and `op_kill` adds one
//!     report of its own. Restated: KILL = 16+4+1 = ≤21 sequential
//!     deadline-armed CALLs ≈ 8.4s, RUN/STATUS ≤20 ≈ 8.0s; ARG
//!     never triggers the domain sweep but its commit leg runs
//!     `spawn_named` → `reap_dead_bands` — ≤4 notifies ≈ 1.6s.
//!     Bounded, never a wedge.
//!   * R-RL2-R2 (n) — `sweep_dead`'s "standing tombstones evict
//!     first, then live rows probe" phrasing corrected: the pass is
//!     index-interleaved — evict-first is the pass's outcome, not
//!     a two-phase order.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const REGISTRY: &str = "registry/src/main.rs";
    const DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (merge pm-domain): door moved init→pm
    const POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (merge pm-domain): pool moved init→pm
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/REGISTRY-LEASE.md";
    const CORR_MD: &str = "docs/tracku/REGISTRY-LEASE-R1-CORR.md";
    const REPORT: &str = "docs/audits/REV-REGISTRY-LEASE-R1.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/registry-lease-r2-corr.cmd.txt";

    /// Whitespace-stripped needle match (r_u2's helper, verbatim).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// R-RL2-R1 — the mechanism censuses re-prove the bound's inputs
    /// (3 domain-sweep sites × 16 entries, 3 band-reap sites × ≤4
    /// bands, 4 notify call sites, 400ms deadline arm) and both docs
    /// carry the corrected arithmetic — the understated 6.4s figure
    /// is gone.
    #[test]
    fn rrl2_r1_bound_restated() {
        let door = flat(&read_anchor(DOOR));
        // Re-aim (corr-probe-death-siblings): the domain sweep is
        // retired — the R|W|G probe could not prove a foreign tid
        // dead; stale BOOT_DOMAIN_TIDS entries are inert (tids are
        // never reused). The bound shrinks to the band legs.
        assert_eq!(
            door.matches("sweep_dead_domains(probe_tcb_armed);").count(),
            0,
            "domain sweep must ride no dispatch arm (retired)"
        );
        assert!(
            door.contains("staticmutBOOT_DOMAIN_TIDS:[(u64,&'staticstr);16]"),
            "BOOT_DOMAIN_TIDS map is 16 entries — the sweep leg is ≤16"
        );
        assert_eq!(
            door.matches("reap_dead_bands(").count() - 1, // minus the fn def
            3,
            "reap_dead_bands must ride spawn_named/op_kill/STATUS"
        );
        assert_eq!(
            door.matches("notify_registry_exit(").count() - 1, // minus the fn def
            3, // Re-aim (pm-internals-r1-corr): +1 — the proc-table-full rollback now notifies the lease (F-PMINT-8) // Re-aim (corr-probe-death-siblings): -2 — stale-binding report + sweep's map report retired
            "notify call-site census drifted"
        );
        let pool = flat(&read_anchor(POOL));
        assert!(
            pool.contains("pubconstMAX_SPAWNED_PROGRAMS:usize=4;"),
            "band pool is 4 — the reap leg is ≤4 per pass"
        );
        assert!(
            /* Re-aim (ipc-fase5): R15 is now an absolute instant
               derived at the door via ipc_deadline_after(budget). */
            door.contains("constREGISTRY_NOTIFY_DEADLINE_US:u64=400_000;")
                && door.contains("inout(\"r15\")libveridian::syscalls::ipc_deadline_after(REGISTRY_NOTIFY_DEADLINE_US)"),
            "notify must stay a 400ms deadline-armed CALL"
        );
        // The corrected per-op bound: KILL = 16+4+1 = ≤21 ≈ 8.4s,
        // RUN/STATUS ≤20 ≈ 8.0s, ARG's commit leg ≤4 ≈ 1.6s.
        let doc = read_anchor(DOC);
        let corr = read_anchor(CORR_MD);
        for needle in ["8.4s", "16+4+1", "1.6s"] {
            assert!(doc.contains(needle), "feature doc missing `{needle}`");
        }
        for needle in ["8.4s", "16+4+1"] {
            assert!(corr.contains(needle), "corr doc missing `{needle}`");
        }
        assert!(
            !doc.contains("6.4s") && !corr.contains("6.4s"),
            "the understated 6.4s bound is back"
        );
    }

    /// R-RL2-R2 — the wording now says interleaved, not two-phase:
    /// both the registry doc header and the feature doc dropped the
    /// "evict first, then probe" phrasing, and the code's per-index
    /// leg order (tombstone check before live probe) still stands.
    #[test]
    fn rrl2_r2_wording_interleaved() {
        let reg = flat(&read_anchor(REGISTRY));
        assert!(
            reg.contains("interleaved"),
            "registry doc header lost the interleaved-pass wording"
        );
        assert!(
            !reg.contains("evictfirst") && !reg.contains("evictsfirst"),
            "the two-phase evict-first phrasing is back in the header"
        );
        // The mechanism the wording describes: at each index the
        // tombstone leg is checked before the live-probe leg, and
        // swap-remove re-examines the pulled-in survivor (no `i += 1`
        // on the evict arm).
        let sweep = reg.find("fnsweep_dead(&mutself){").unwrap();
        let leg = &reg[sweep..];
        let evict = leg
            .find("ifself.services[i].2==TOMBSTONE_TID{")
            .expect("tombstone eviction leg moved");
        let live_probe = leg
            .find("}elseiftcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,self.services[i].2).is_err(){")
            .expect("live-probe leg moved");
        assert!(evict < live_probe, "tombstone leg must lead each index");
        let doc = read_anchor(DOC);
        assert!(
            doc.contains("interleaved") && !doc.contains("evicts them first"),
            "feature doc lost the interleaved-pass correction"
        );
        let corr = read_anchor(REPORT);
        assert!(
            corr.contains("R-RL2-R2"),
            "audit report of record moved"
        );
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl.
    #[test]
    fn deliverables_present() {
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| registry-lease-r2-corr |") || successor_admits(last),
            "registry-lease-r2-corr is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(REPORT).exists(), "audit report missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_registry_lease_r2_corr;").count(),
            1,
            "r_registry_lease_r2_corr declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_registry_lease_r2_corr;"
                || successor_admits(last_mod.trim()),
            "r_registry_lease_r2_corr is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_registry_lease_r2_corr"),
            "MODS missing r_registry_lease_r2_corr"
        );
        assert!(
            successor_admits("| registry-lease-r2-corr |"),
            "ROWS missing | registry-lease-r2-corr |"
        );
    }
}
