//! r_registry_lease — lane registry-lease (feat/registry-lease),
//! Track U wave C: clean registry names when the owning process dies.
//!
//!   * Lease identity: the row's `owner_tid` — the kernel-written
//!     `sender_tid`, never a wire word. Tid-granular (documented);
//!     the badge-0 write/notify class is unchanged (door2-r1 bound
//!     is not widened).
//!   * Mechanism: `OP_NOTIFY_EXIT` (janitor hint — the wire has no
//!     subscription channel; ADR-0013's pop-on-READ is init's, and
//!     the registry holds no per-owner TCB caps). pm reports tids it
//!     proved dead; the registry re-proves with its own probe — a
//!     live tid earns LEASE_OWNER_LIVE, a badged caller NOTIFY_DENIED.
//!   * Tombstones: a dead owner's row keeps name + scope, never
//!     serves (NOT_FOUND in place), and binds the reclaim — scope
//!     only tightens across a death boundary. Bounded: the capacity
//!     leg evicts tombstones first.
//!   * Door side: every reap entry point (band sweep, KILL teardown,
//!     stale-binding leg) reports the tid before/after release;
//!     `sweep_dead_domains` clears dead `BOOT_DOMAIN_TIDS` entries
//!     (a recycled tid never inherits pm-class authority); agents'
//!     tids join the map at spawn. The notify is deadline-armed —
//!     never bare `ipc_call` — so a dead registry can't wedge pm.
//!   * `| registry-lease |` is the TRACK-U END row;
//!     `kernel/logs/solo-integration/registry-lease.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REGISTRY: &str = "registry/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const SPAWN_DOOR: &str = "init/src/spawn_door.rs";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/REGISTRY-LEASE.md";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/registry-lease.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match (r_u2's helper, verbatim).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Wire surface: `OP_NOTIFY_EXIT` adjoins the frozen alphabet —
    /// the three prior ops stand verbatim and the total is four.
    /// The §13 amendment row names the drift.
    #[test]
    fn wire_op_adjoined() {
        let f = flat(&read_anchor(IPC));
        for needle in [
            "pubconstOP_REGISTER:u64=1;",
            "pubconstOP_LOOKUP:u64=2;",
            "pubconstOP_PROCESS:u64=3;",
            "pubconstOP_NOTIFY_EXIT:u64=4;",
        ] {
            assert!(f.contains(needle), "wire op `{needle}` drifted");
        }
        assert_eq!(
            f.matches("pubconstOP_").count(),
            4,
            "registry wire alphabet drifted — expected 1/2/3 + NOTIFY_EXIT=4"
        );
        let d = read_anchor(FREEZE_DOC);
        assert!(
            d.contains("OP_NOTIFY_EXIT") && d.contains("registry-lease"),
            "§13 amendment row missing the registry-lease drift"
        );
    }

    /// Tombstone machinery: the sentinel owner, the death transition,
    /// the name consult, and the scope-binding reclaim — all present
    /// and wired at the REGISTER admission path.
    #[test]
    fn tombstone_machinery() {
        let reg = flat(&read_anchor(REGISTRY));
        for needle in [
            "constTOMBSTONE_TID:u64=u64::MAX;",
            "fntombstone(&mutself,i:usize)",
            "self.services[i].1=u64::MAX;",
            "self.services[i].2=TOMBSTONE_TID;",
            "cnode_revoke(self.services[i].1)",
            "fntombstone_index(&self,name:&ServiceName)",
            "self.services[i].2==TOMBSTONE_TID&&self.services[i].0.to_str()==target",
            "fnclaim_tombstone(&mutself,i:usize,cap:u64,owner_tid:u64,boot_class_only:bool)",
            "self.services[i].3||boot_class_only",
        ] {
            assert!(reg.contains(needle), "tombstone machinery lost `{needle}`");
        }
        // REGISTER's reclaim consult: tombstone before register,
        // scope refusal before claim.
        let consult = reg
            .find("registry.tombstone_index(&req.name)")
            .expect("tombstone consult missing");
        let scope_refusal = reg
            .find("registry.services[tomb].3&&!boot_class_only{status=8;")
            .expect("TOMBSTONE_SCOPE refusal missing");
        let claim = reg
            .find("registry.claim_tombstone(")
            .expect("claim missing");
        let append = reg
            .find("registry.register(req.name,cap_cptr,out.sender_tid,boot_class_only)")
            .expect("append path moved");
        assert!(
            consult < scope_refusal && scope_refusal < claim && claim < append,
            "REGISTER must consult tombstone → check scope → claim → else append"
        );
    }

    /// Tombstone semantics at the consult: sentinel-owner miss
    /// precedes the owner probe, which precedes the serve — a dead
    /// or tombstoned name NEVER resolves live.
    #[test]
    fn lookup_never_serves_dead_or_tombstoned() {
        let reg = flat(&read_anchor(REGISTRY));
        let tomb = reg
            .find("ifself.services[i].2==TOMBSTONE_TID{returnNone;}")
            .expect("lookup tombstone consult missing");
        let probe = reg
            .find("ifprobe_armed&&tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,self.services[i].2).is_err(){self.tombstone(i);returnNone;}")
            .expect("lookup dead-owner leg missing");
        let serve = reg
            .find("returnSome((self.services[i].1,self.services[i].3));")
            .expect("serve moved");
        assert!(
            tomb < probe && probe < serve,
            "LOOKUP ordering: tombstone-miss → dead-owner probe → serve"
        );
        // Death is a tombstone everywhere it is discovered — the
        // scope binding never depends on which leg saw it first.
        for needle in [
            "self.tombstone(i);",             // consult + capacity legs
            "self.tombstone(self.sweep_cursor);", // lazy leg
        ] {
            assert!(reg.contains(needle), "a discovery leg lost `{needle}`");
        }
        // Bounded: the capacity leg evicts tombstones before probing
        // live rows.
        let evict = reg
            .find("ifself.services[i].2==TOMBSTONE_TID{")
            .expect("capacity tombstone eviction missing");
        let cap_probe = reg
            .find("}elseiftcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,self.services[i].2).is_err(){")
            .expect("capacity live-probe leg missing");
        assert!(evict < cap_probe, "tombstones must evict ahead of live probes");
    }

    /// The notify arm's refusal lattice, in order: badge gate → tid
    /// sanity → death re-proved by the registry's own probe → only
    /// then do that tid's leases fall. A non-owner can never clear.
    #[test]
    fn notify_arm_verifies_before_it_mutates() {
        let reg = flat(&read_anchor(REGISTRY));
        let arm = reg
            .find("OP_NOTIFY_EXIT=>{")
            .expect("notify arm missing");
        let badge = reg
            .find("status=9;//NOTIFY_DENIED")
            .expect("badge gate missing");
        let bad_tid = reg
            .find("dead_tid==0||dead_tid==TOMBSTONE_TID{")
            .expect("tid validation missing");
        let verify = reg
            .find("status=7;//LEASE_OWNER_LIVE")
            .expect("live-owner refusal missing");
        let mut_pass = reg
            .find("ifregistry.services[i].2==dead_tid{registry.tombstone(i);}")
            .expect("tombstone pass missing");
        assert!(
            arm < badge && badge < bad_tid && bad_tid < verify && verify < mut_pass,
            "notify arm ordering: badge → tid → verify → mutate"
        );
        // The verify is the same one-proof query verbatim — the probe
        // is consulted, never the claimed tid alone.
        assert!(
            reg.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,dead_tid).is_ok()"),
            "notify arm lost the re-probe"
        );
        // Deposit hygiene stands: only a successful REGISTER keeps
        // cap_slots[0] — a notify's deposit surface is revoked.
        assert!(
            reg.contains("letkept=msg.words[0]==OP_REGISTER&&status==0;"),
            "kept-deposit rule drifted"
        );
    }

    /// The door reports before the record clears — death→cleanup
    /// ordering is pinned at both reap sites, the stale-binding leg
    /// reports too, and the report is deadline-armed (never the bare
    /// `ipc_call` — a dead registry must not wedge the serve loop)
    /// with its deposit surface swept like every received message.
    #[test]
    fn door_reports_death_in_order() {
        let door = read_anchor(SPAWN_DOOR);
        let f = flat(&door);
        for needle in [
            "fnnotify_registry_exit(tid:u64)",
            "REGISTRY_NOTIFY_DEADLINE_US",
            "inout(\"r15\")REGISTRY_NOTIFY_DEADLINE_US",
            "OP_NOTIFY_EXIT",
            "revoke_deposits(&out)",
            "fnsweep_dead_domains(probe_tcb_armed:bool)",
            "letdead_tid=pool.band_tid(index);",
            "letdead_tid=pool.band_tid(band_index);",
        ] {
            assert!(f.contains(needle), "door lease path lost `{needle}`");
        }
        // reap: tid captured → band released → reported.
        let reap = f.find("fnreap_dead_band(").unwrap();
        let cap = f[reap..].find("letdead_tid=pool.band_tid(index);").unwrap();
        let rel = f[reap..].find("pool.release(index);").unwrap();
        let rep = f[reap..].find("notify_registry_exit(dead_tid);").unwrap();
        assert!(
            cap < rel && rel < rep,
            "reap must capture tid → release band → notify"
        );
        // kill: same ordering on the live-teardown leg.
        let kill = f.find("fnop_kill(").unwrap();
        let kcap = f[kill..].find("letdead_tid=pool.band_tid(band_index);").unwrap();
        let krel = f[kill..].find("pool.release(band_index);").unwrap();
        let krep = f[kill..].find("notify_registry_exit(dead_tid);").unwrap();
        assert!(
            kcap < krel && krel < krep,
            "kill must capture tid → release band → notify"
        );
        // The stale-binding refusal already proved the tid dead —
        // it reports before returning.
        let stale = f.find("kill:stale-binding").unwrap();
        assert!(
            f[stale..].contains("notify_registry_exit(pool.band_tid(band_index));"),
            "stale-binding leg lost its death report"
        );
        // Domain sweep rides the reap entry points — RUN, KILL,
        // STATUS — and the map entry clears before the report.
        assert!(
            f.matches("sweep_dead_domains(probe_tcb_armed);").count() >= 3,
            "domain sweep must ride RUN/KILL/STATUS"
        );
        let dom = f.find("fnsweep_dead_domains").unwrap();
        let clear = f[dom..].find("(*tab)[i]=(0,\"\");").unwrap();
        let drep = f[dom..].find("notify_registry_exit(tid);").unwrap();
        assert!(clear < drep, "map clears before the report");
        // Fail-closed: an unarmed probe runs no domain pass.
        assert!(
            f[dom..].contains("if!probe_tcb_armed{return;}"),
            "unarmed-probe skip missing — a false dead would clear the map"
        );
    }

    /// Coverage: a completed `spawn_agent` records the agent's bound
    /// tid into the door's tid→name map — the sweep can prove an
    /// agent's death like any domain's, and pm-class membership is
    /// unchanged (agents were never in PM_SPAWN_CLIENTS).
    #[test]
    fn agent_tids_join_the_map() {
        let l = flat(&read_anchor(LOADER));
        assert!(
            l.contains("letagent_tid=tcb_create(tcb_slot,agent_idx);"),
            "spawn_agent must capture the bound tid"
        );
        let rec = l
            .find("crate::proc_table::record(agent_kind.name(),FRAME_ALLOC_START+agent_idx*AGENT_FRAME_STRIDE")
            .expect("agent proc record moved");
        let dom = l
            .find("crate::spawn_door::record_boot_domain(agent_tid,agent_kind.name());")
            .expect("agent domain record missing");
        assert!(rec < dom, "domain record must follow the proc record");
    }

    /// Lane bookkeeping: own mod at lib.rs END, MODS/ROWS members
    /// admitted sorted, ledger row at END, doc + sidecar present.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        // Re-aim (merge spawn-runv-r1-corr): later lanes append below;
        // presence via successor_admits is the invariant. // Re-aim (door9-corr): admit a declared successor lane at END.

        assert!(
<<<<<<< HEAD
            last_mod.trim() == "pub mod r_registry_lease;"
                || crate::successor_admits(last_mod.trim()),
            "r_registry_lease decl missing from lib.rs"

||||||| c6e1dec3
            last_mod.trim() == "pub mod r_registry_lease;",
            "r_registry_lease must be the lib.rs END decl"
=======
            last_mod.trim() == "pub mod r_registry_lease;"
                || crate::successor_admits(last_mod.trim()), /* Re-aim (registry-lease-rev-1): review lane appended at END */
            "r_registry_lease must be the lib.rs END decl"
>>>>>>> origin/rev/registry-lease-1
        );
        assert!(
            crate::successor_admits("pub mod r_registry_lease"),
            "MODS missing"
        );
        assert!(
            crate::successor_admits("| registry-lease |"),
            "ROWS missing"
        );
        // Re-aim (merge spawn-runv-r1-corr): later lanes append below;
        // presence is the invariant.
        let tr = read_anchor(TRACKER);
 // Re-aim (door9-corr): admit a successor ledger row at END.

        assert!(
<<<<<<< HEAD
            tr.contains("| registry-lease |"),
            "registry-lease row missing from ledger"

||||||| c6e1dec3
            last.starts_with("| registry-lease |"),
            "registry-lease must be the ledger END row"
=======
            last.starts_with("| registry-lease |") || crate::successor_admits(last), /* Re-aim (registry-lease-rev-1): review lane appended at END */
            "registry-lease must be the ledger END row"
>>>>>>> origin/rev/registry-lease-1
        );
        assert!(repo_root().join(DOC).exists(), "doc missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH:", "VERDICT:", "GATES:", "test result"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }

    /// This lane's own sorted inserts + re-derived cells in lib.rs
    /// carry the `Re-aim (registry-lease)` marker: MODS + ROWS + the
    /// two expected_count cells (registry + ipc).
    #[test]
    fn reaim_marker_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (registry-lease)").count(),
            4,
            "lib.rs re-aim marker census drifted"
        );
    }
}
