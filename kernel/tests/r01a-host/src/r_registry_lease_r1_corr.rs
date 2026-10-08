//! Lane `corr/registry-lease-r1` (r_registry_lease_r1_corr): the
//! corrective closing REV-REGISTRY-LEASE
//! (`docs/audits/REV-REGISTRY-LEASE.md`, verdict REVISE — 1c/0M/1m/3n,
//! merged at `ea89b81e`). Report of record for the fix:
//! `docs/tracku/REGISTRY-LEASE-R1-CORR.md`. R-RL-1 (c) was already
//! repaired on the base tip — the review lane's defect pins for it
//! bind the repaired shape and are untouched here.
//!
//!   * R-RL-2 (m) — same-op tombstone scope loss FIXED: the REGISTER
//!     arm now consults `tombstone_index(&req.name)` — and runs the
//!     `TOMBSTONE_SCOPE` refusal — BEFORE the capacity leg's
//!     `sweep_dead` can evict the name's own tombstone. The drain
//!     remains verbatim inside the fresh-name arm (an in-place
//!     reclaim consumes no slot), so the bounded-sweep invariant is
//!     unchanged: consult → scope refusal → (claim | drain → append).
//!   * R-RL-3 (n) — band-tid NOTIFY reports documented as
//!     unreachable forward-proofing: spawned programs are badged
//!     (lookup-scoped WRITE mint, no GRANT anywhere on a registry
//!     mint) so REGISTER's badge gate refuses them — no band tid
//!     can own a row today; the report sites stand for future
//!     owner classes.
//!   * R-RL-4 (n) — the bind probe's "fails iff dead" stated
//!     precisely: it also fails on a live thread with no CSpace
//!     root (a retyped-never-configured thread — unreachable for
//!     leases since such a thread never ran and holds no
//!     registration). Documented in the registry doc header +
//!     REGISTRY-LEASE.md.
//!   * R-RL-5 (n) — `sweep_dead_domains` rides exactly the
//!     RUN/KILL/STATUS dispatch arms (three sites); worst-case door
//!     stall with a dead registry — bound restated by
//!     registry-lease-r2-corr / R-RL2-R1 (the original figure
//!     counted the domain sweep only): ≤21 × 400,000 µs ≈ 8.4s on
//!     KILL — bounded, never a wedge. Bound written into
//!     REGISTRY-LEASE.md residuals.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const REGISTRY: &str = "registry/src/main.rs";
    const DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (merge pm-domain): door moved init→pm
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/REGISTRY-LEASE.md";
    const CORR_MD: &str = "docs/tracku/REGISTRY-LEASE-R1-CORR.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/registry-lease-r1-corr.cmd.txt";

    /// Whitespace-stripped needle match (r_u2's helper, verbatim).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// R-RL-2 — FIXED: the tombstone consult + scope refusal precede
    /// the capacity drain; the drain feeds only the fresh-name append
    /// path; the full chain is consult → refusal → claim → drain →
    /// append.
    #[test]
    fn rr2_consult_binds_before_drain() {
        let reg = flat(&read_anchor(REGISTRY));
        let consult = reg
            .find("registry.tombstone_index(&req.name)")
            .expect("tombstone consult moved");
        let refusal = reg
            .find("registry.services[tomb].3&&!boot_class_only{status=8;")
            .expect("TOMBSTONE_SCOPE refusal moved");
        let claim = reg.find("registry.claim_tombstone(").expect("claim moved");
        let drain = reg
            .find("ifprobe_armed&&registry.count>=MAX_SERVICES{registry.sweep_dead();}")
            .expect("capacity drain moved");
        let append = reg
            .find("registry.register(req.name,cap_cptr,out.sender_tid,boot_class_only,member,member_tid,)") // Re-aim (registry-tidpin): +member arg // Re-aim (corr-registry-2-r1): +member_tid arg
            .expect("append path moved");
        assert!(
            consult < refusal && refusal < claim && claim < drain && drain < append,
            "R-RL-2: fixed order is consult → scope refusal → claim | drain → append"
        );
        // Exactly one consult site and one drain site — no second
        // sweep was introduced and no consult was duplicated.
        assert_eq!(
            reg.matches("registry.tombstone_index(&req.name)").count(),
            1,
            "tombstone consult census drifted"
        );
        assert_eq!(
            reg.matches("registry.sweep_dead();").count(),
            1,
            "capacity drain census drifted"
        );
        // The drain still evicts every tombstone it walks — the
        // bounded-sweep invariant is untouched.
        let sweep = reg.find("fnsweep_dead(&mutself){").unwrap();
        let leg = &reg[sweep..];
        let evict = leg
            .find("ifself.services[i].2==TOMBSTONE_TID{")
            .expect("tombstone eviction leg moved");
        let live_probe = leg
            .find("}elseiftcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,self.services[i].2).is_err(){")
            .expect("live-probe leg moved");
        assert!(evict < live_probe, "tombstones evict ahead of live probes");
        // The scope decode is hoisted ahead of the drain so the
        // refusal can bind the preserved scope.
        let decode = reg
            .find("letboot_class_only=msg.info.length>=6&&msg.words[5]!=0;")
            .expect("scope decode moved");
        assert!(decode < consult, "scope decode must precede the consult");
    }

    /// R-RL-3 — documented unreachable: spawned programs hold only
    /// the badged lookup-scoped mint and REGISTER's badge gate
    /// refuses them, so a `pool.band_tid` owner can never own a row;
    /// the band reap/kill report legs are forward-proofing that stays.
    #[test]
    fn rr3_band_tid_reports_unreachable_but_kept() {
        let reg = flat(&read_anchor(REGISTRY));
        // The badge gate precedes every REGISTER effect.
        let arm = reg.find("OP_REGISTER=>{").expect("register arm moved");
        let badge = reg
            .find("out.badge!=0{status=5;//REGISTER_DENIED")
            .expect("REGISTER badge gate moved");
        let consult = reg.find("registry.lookup(&req.name,probe_armed)").unwrap();
        assert!(
            arm < badge && badge < consult,
            "badge gate must lead the arm"
        );
        // The mint a spawned program holds is badge-1, WRITE-only.
        let loader = flat(&read_anchor("init/src/loader.rs"));
        assert!(
            loader.contains("DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE"),
            "client-badge mint missing"
        );
        // The door-side band report legs stand (forward-proofing).
        let door = flat(&read_anchor(DOOR));
        for needle in [
            "pool.release(index);notify_registry_exit(dead_tid);",
            "pool.release(band_index);notify_registry_exit(dead_tid);",
        ] {
            assert!(door.contains(needle), "band report leg lost `{needle}`");
        }
        // Re-aim (corr-probe-death-siblings): the stale-binding
        // report leg (`notify_registry_exit(pool.band_tid(band_index))`)
        // is retired with its authority-blind probe.
        assert!(
            !door.contains("notify_registry_exit(pool.band_tid(band_index));"),
            "retired stale-binding report leg returned"
        );
        let corr = read_anchor(CORR_MD);
        assert!(
            corr.contains("R-RL-3") && corr.contains("forward-proofing"),
            "corr doc must record the unreachable/forward-proof ruling"
        );
    }

    /// R-RL-4 — documented precisely: the bind fails on dead OR on a
    /// live thread with no CSpace root; the precision is written into
    /// the registry's doc header and the feature doc, and the
    /// unreachable-for-leases argument is in the corr doc.
    #[test]
    fn rr4_probe_precision_documented() {
        let helpers = read_anchor(HELPERS);
        assert!(
            helpers.contains("target thread has no CSpace root"),
            "the live-no-root failure leg moved"
        );
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains("no CSpace root") && reg.contains("R-RL-4"),
            "registry doc header lost the probe precision clause"
        );
        let doc = read_anchor(DOC);
        assert!(
            doc.contains("CSpace root"),
            "feature doc lost the precise probe condition"
        );
        let corr = read_anchor(CORR_MD);
        assert!(
            corr.contains("R-RL-4") && corr.contains("CSpace root"),
            "corr doc missing the R-RL-4 ruling"
        );
    }

    /// R-RL-5 — the domain sweep rides exactly RUN/KILL/STATUS (three
    /// call sites), the map is 16 entries, and the report is a 400ms
    /// deadline-armed CALL. Re-aim (registry-lease-r2-corr) / R-RL2-R1:
    /// the per-op stall bound is the restated one — worst case KILL =
    /// 21 calls ≈ 8.4s (sweep ≤16 + band reap ≤4 + op_kill's own
    /// report), documented in the feature doc's residuals and the
    /// corr doc.
    #[test]
    fn rr5_domain_sweep_bound_pinned() {
        let door = flat(&read_anchor(DOOR));
        // Re-aim (corr-probe-death-siblings): the domain sweep is
        // retired — the R|W|G probe could not prove a foreign tid
        // dead; stale BOOT_DOMAIN_TIDS entries are inert (tids are
        // never reused). No caller may remain.
        assert_eq!(
            door.matches("sweep_dead_domains(probe_tcb_armed);").count(),
            0,
            "domain sweep must ride no dispatch arm (retired)"
        );
        assert!(
            door.contains("staticmutBOOT_DOMAIN_TIDS:[(u64,&'staticstr);16]"),
            "BOOT_DOMAIN_TIDS map is 16 entries — the stall bound is 16"
        );
        assert!(
            /* Re-aim (ipc-fase5): the arm now derives the instant —
               `ipc_deadline_after(REGISTRY_NOTIFY_DEADLINE_US)`. */
            door.contains("constREGISTRY_NOTIFY_DEADLINE_US:u64=400_000;")
                && door.contains(
                    "inout(\"r15\")libveridian::syscalls::ipc_deadline_after(REGISTRY_NOTIFY_DEADLINE_US)"
                ),
            "notify must stay a 400ms deadline-armed CALL"
        );
        let doc = read_anchor(DOC);
        // Re-aim (registry-lease-r2-corr) / R-RL2-R1: corrected bound.
        assert!(
            doc.contains("8.4s") && doc.contains("R-RL-5"),
            "feature doc residuals missing the corrected stall bound"
        );
        let corr = read_anchor(CORR_MD);
        assert!(
            corr.contains("R-RL-5") && corr.contains("8.4s"),
            "corr doc missing the corrected R-RL-5 bound"
        );
    }

    /// Deliverables: the corr doc names every closed finding, the
    /// ledger END row, the sidecar with gate tails, the lib.rs END
    /// decl, and the MODS/ROWS admits.
    #[test]
    fn deliverables_present() {
        let corr = read_anchor(CORR_MD);
        for k in ["R-RL-2", "R-RL-3", "R-RL-4", "R-RL-5"] {
            assert!(corr.contains(k), "corr doc missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| registry-lease-r1-corr |") || successor_admits(last),
            "registry-lease-r1-corr is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(CORR_MD).exists(), "corr doc missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_registry_lease_r1_corr;").count(),
            1,
            "r_registry_lease_r1_corr declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_registry_lease_r1_corr;"
                || successor_admits(last_mod.trim()),
            "r_registry_lease_r1_corr is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_registry_lease_r1_corr"),
            "MODS missing r_registry_lease_r1_corr"
        );
        assert!(
            successor_admits("| registry-lease-r1-corr |"),
            "ROWS missing | registry-lease-r1-corr |"
        );
    }
}
