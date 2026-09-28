//! Lane `rev/registry-lease-1` (r_rev_registry_lease): the independent
//! hostile REVIEW of the merged registry-lease feature — Track U wave C
//! (tid-granular lease owner = kernel-written `sender_tid`,
//! `OP_NOTIFY_EXIT` 4 janitor hint re-proven by the registry's own
//! scratch-TCB probe, tombstone semantics with preserved+binding scope,
//! pm death reports + `sweep_dead_domains`). `feat/registry-lease`
//! merged at `807036ff`; merged tree reviewed at `hoplite/parion-f1e092d0`
//! tip `c6e1dec3`. Report `docs/audits/REV-REGISTRY-LEASE.md`; verdict
//! REVISE — `1c/0M/1m/3n`; commit `registry-lease-rev-1: ×N`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them): the hint-vs-proof ordering is airtight —
//! the notify arm's lattice is badge gate → tid sanity → registry's own
//! re-probe → only then mutate; kernel tids are never reused
//! (`NEXT_TID.fetch_add`), and the bind re-verifies `(tid, !dying,
//! generation)` inside the CAP_SPACE hold so a recycled slot index can
//! never alias a dead tid; tombstone reclaim refuses loosening scope
//! (`TOMBSTONE_SCOPE` 8) and ORs the scope word so it only tightens; the
//! deposit is revoked before the sentinel re-key so an evict can never
//! hit a live cap; every reachable owner-death path reports through the
//! deadline-armed `SYS_CALL` (r15 arm, `revoke_deposits` unconditional).
//!
//! Filed (pins bind the DEFECT truth at review HEAD so a corrective
//! flips them — Re-aim (registry-lease-r1-corr): R-RL-2 closed by
//! `corr/registry-lease-r1`; its defect pin now asserts the fixed
//! consult-before-drain order):
//! R-RL-1 (c): the merge broke `init` — `fn program_preflight`
//!      (spawn_door.rs:524) never closes: the lane's notify block and a
//!      stray `fn op_run` header (592, carrying preflight's body) are
//!      nested inside it while the real `op_run` stands at 736 —
//!      duplicate definition + unclosed delimiter; `cargo check -p
//!      init` fails at EOF 1275. Lane tip and merge-base are both
//!      balanced — only `807036ff`'s splice is malformed.
//! R-RL-2 (m): tombstone scope binding is lost within the same op —
//!      the capacity leg's `sweep_dead` evicts the target's own
//!      tombstone before `tombstone_index` consults, so a full table
//!      lets an unscoped claim reclaim a scoped tombstone's name.
//! R-RL-3 (n): band-tid reports are unreachable — spawned programs are
//!      badged and can never REGISTER; coverage is forward-proofing.
//! R-RL-4 (n): the bind probe's "fails iff dead" is looser — a live
//!      thread with no CSpace root also fails (unreachable: such a
//!      thread never ran, so it holds no lease).
//! R-RL-5 (n): `sweep_dead_domains` rides only RUN/KILL/STATUS; a dead
//!      registry plus N dead domains stalls the door ≤16×400ms — bounded.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const REGISTRY: &str = "registry/src/main.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (pm-domain): init->pm move
    const LOADER: &str = "init/src/loader.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/audits/REV-REGISTRY-LEASE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-registry-lease.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_registry_lease.rs";

    /// Whitespace-stripped needle match (r_u2's helper, verbatim).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// R-RL-1 (c): the merged door file is malformed — pin the exact
    /// franken-shape so a corrective's re-splice flips every leg:
    /// `program_preflight` opens, the notify block + a stray `op_run`
    /// header (carrying preflight's body) nest inside it, and the real
    /// `op_run` stands later — two `fn op_run` definitions, one unclosed
    /// `program_preflight` (cargo check -p init: "unclosed delimiter").
    #[test]
    fn merge_break_structure_pinned() {
        let f = flat(&read_anchor(SPAWN_DOOR));
        // Re-aim (merge registry-lease-rev-1): R-RL-1 repaired at
        // f5e9d8e7's parent fix — the defect pins now bind the
        // REPAIRED shape: exactly one `fn op_run`, and notify/sweep
        // are top-level items BEFORE program_preflight (not nested).
        assert_eq!(
            f.matches("fnop_run(words:&[u64;8],pool:&mutSpawnPool)->u64{")
                .count(),
            1,
            "R-RL-1: exactly one `fn op_run` — the stray nested def is gone"
        );
        let preflight = f.find("fnprogram_preflight(").expect("preflight moved");
        let notify = f
            .find("fnnotify_registry_exit(tid:u64)")
            .expect("notify moved");
        let sweep = f
            .find("fnsweep_dead_domains(probe_tcb_armed:bool)")
            .expect("sweep moved");
        let op_run = f.find("fnop_run(words:&[u64;8]").expect("op_run moved");
        let spawn_named = f.find("fnspawn_named(").expect("spawn_named moved");
        assert!(
            notify < sweep && sweep < preflight && preflight < spawn_named && spawn_named < op_run,
            "R-RL-1: notify/sweep stand before program_preflight — no item nested inside it"
        );
        // program_preflight's body legitimately ends in `Ok(program)`;
        // the defect was that text living INSIDE an unclosed header.
        let preflight_body = &f[preflight..spawn_named];
        assert!(
            preflight_body.contains("Ok(program)"),
            "R-RL-1: program_preflight's own body intact"
        );
    }

    /// Verified sound (angle 1): the hint is never trusted — the notify
    /// arm's refusal lattice is badge → tid-sanity → registry's own
    /// re-probe → mutate, and kernel tids are never reused so a dead
    /// tid can never alias a live owner.
    #[test]
    fn hint_vs_proof_sound() {
        let reg = flat(&read_anchor(REGISTRY));
        let arm = reg.find("OP_NOTIFY_EXIT=>{").expect("notify arm moved");
        let badge = reg.find("status=9;//NOTIFY_DENIED").expect("badge gate moved");
        let bad_tid = reg
            .find("dead_tid==0||dead_tid==TOMBSTONE_TID{")
            .expect("tid sanity moved");
        let verify = reg
            .find("status=7;//LEASE_OWNER_LIVE")
            .expect("live-owner refusal moved");
        let mutate = reg
            .find("ifregistry.services[i].2==dead_tid{registry.tombstone(i);}")
            .expect("tombstone pass moved");
        assert!(
            arm < badge && badge < bad_tid && bad_tid < verify && verify < mutate,
            "notify arm must refuse badge → tid → live-owner before mutating"
        );
        assert!(
            reg.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,dead_tid).is_ok()"),
            "the claimed tid is re-proven by the registry's own probe"
        );
        // Tids never recycle: monotonic fetch_add allocator + the bind's
        // in-hold (tid, !dying, generation) re-verification + REVOKE-gated
        // cross-root isolation on the probe.
        let tcb = read_anchor(TCB);
        assert!(
            tcb.contains("NEXT_TID.fetch_add(1"),
            "kernel tid allocator must be monotonic — tid recycling would break the lease proof"
        );
        let sc = flat(&read_anchor(SYSCALL));
        assert!(
            sc.contains("(tcb.tid,tcb.dying,tcb.generation)")
                && sc.contains("iftid==frame.rsi"),
            "bind must re-verify the probed incarnation inside the hold"
        );
        let h = flat(&read_anchor(HELPERS));
        assert!(
            h.contains("caller_root==target_root||tcb_cap.has_right(CapRights::REVOKE)"),
            "cross-root probe binds require REVOKE — the minted probe carries it"
        );
    }

    /// Verified sound (angles 3/4/6/7): tombstone semantics — sentinel
    /// re-key after revoke, scope-binding consult, tightening-only
    /// reclaim, NOT_FOUND-in-place before the badge consult.
    #[test]
    fn tombstone_semantics_sound() {
        let reg = flat(&read_anchor(REGISTRY));
        // Death transition: revoke the deposit THEN re-key to the
        // sentinel — a later evict's unconditional revoke is inert.
        let tomb = reg.find("fntombstone(&mutself,i:usize){").expect("tombstone moved");
        let body = &reg[tomb..tomb + 600.min(reg.len() - tomb)];
        let revoke = body.find("cnode_revoke(self.services[i].1)").unwrap();
        let rekey = body.find("self.services[i].1=u64::MAX;").unwrap();
        let owner = body.find("self.services[i].2=TOMBSTONE_TID;").unwrap();
        assert!(
            revoke < rekey && rekey < owner,
            "tombstone must revoke the deposit before re-keying the slot"
        );
        // Reclaim refuses loosening scope and OR-tightens on claim.
        assert!(
            reg.contains("registry.services[tomb].3&&!boot_class_only{status=8;"),
            "TOMBSTONE_SCOPE refusal missing"
        );
        assert!(
            reg.contains("self.services[i].3||boot_class_only"),
            "claim must preserve-or-tighten scope"
        );
        // LOOKUP: tombstone NOT_FOUND precedes the owner probe — the
        // scope word is never an oracle (door2-r1 bound preserved).
        let miss = reg
            .find("ifself.services[i].2==TOMBSTONE_TID{returnNone;}")
            .expect("lookup tombstone consult moved");
        let probe = reg
            .find("ifprobe_armed&&tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,self.services[i].2).is_err(){")
            .expect("lookup probe moved");
        assert!(miss < probe, "tombstone miss must precede the probe");
        // Wire alphabet: OP_NOTIFY_EXIT adjoins, prior ops stand.
        let ipc = flat(&read_anchor(IPC));
        assert!(
            ipc.contains("pubconstOP_NOTIFY_EXIT:u64=4;"),
            "wire op drifted"
        );
    }

    /// R-RL-2 (m): pin the order — Re-aim (registry-lease-r1-corr):
    /// FIXED. The reclaim consult now runs BEFORE the capacity leg's
    /// `sweep_dead` (which drains ALL standing tombstones), so the
    /// target name's preserved scope binds the claim before any
    /// eviction can drop the row; the drain then fires only for a
    /// genuinely fresh name (an in-place reclaim consumes no slot).
    #[test]
    fn same_op_scope_loss_pinned() {
        let reg = flat(&read_anchor(REGISTRY));
        let consult = reg
            .find("registry.tombstone_index(&req.name)")
            .expect("tombstone consult moved");
        let drain = reg
            .find("ifprobe_armed&&registry.count>=MAX_SERVICES{registry.sweep_dead();}")
            .expect("capacity drain moved");
        assert!(
            consult < drain,
            "R-RL-2 fixed: the reclaim consult must precede the capacity drain"
        );
        // The consult's scope refusal still precedes the claim, and
        // the drain feeds only the fresh-name append path.
        let scope_refusal = reg
            .find("registry.services[tomb].3&&!boot_class_only{status=8;")
            .expect("TOMBSTONE_SCOPE refusal moved");
        let append = reg
            .find("registry.register(req.name,cap_cptr,out.sender_tid,boot_class_only,member,member_tid,)") // Re-aim (registry-tidpin): +member arg // Re-aim (corr-registry-2-r1): +member_tid arg
            .expect("append path moved");
        assert!(
            consult < scope_refusal && scope_refusal < drain && drain < append,
            "R-RL-2 fixed order: consult → scope refusal → drain → append"
        );
        // And the drain itself evicts tombstones indiscriminately.
        let sweep = reg.find("fnsweep_dead(&mutself){").unwrap();
        let leg = &reg[sweep..];
        let evict = leg
            .find("ifself.services[i].2==TOMBSTONE_TID{")
            .expect("tombstone eviction leg moved");
        let live_probe = leg
            .find("}elseiftcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,self.services[i].2).is_err(){")
            .expect("live-probe leg moved");
        assert!(evict < live_probe, "tombstones evict ahead of live probes");
    }

    /// Verified sound (angle 5): every reachable owner-death path
    /// reports — band reap, kill teardown, stale-binding leg, and the
    /// domain sweep — through the deadline-armed SYS_CALL with an
    /// unconditional deposit sweep. Text-shape pins: the fns stand in
    /// the file (R-RL-1 nests them inside program_preflight at HEAD —
    /// that is the compile defect; the shapes below are the intended
    /// and pinned mechanism).
    #[test]
    fn report_coverage_and_deadline() {
        let f = flat(&read_anchor(SPAWN_DOOR));
        // Deadline arm: SYS_CALL carries r15 = REGISTRY_NOTIFY_DEADLINE_US.
        assert!(
            f.contains("inout(\"r15\")REGISTRY_NOTIFY_DEADLINE_US"),
            "notify must be deadline-armed"
        );
        // Deposit surface swept unconditionally after the call.
        let notify = f.find("fnnotify_registry_exit(tid:u64)").unwrap();
        let asm = f[notify..].find("core::arch::asm!").unwrap();
        let sweep_dep = f[notify..].find("revoke_deposits(&out);").unwrap();
        assert!(asm < sweep_dep, "deposits swept after every notify call");
        // Report sites: reap captures tid → release → notify; kill the
        // same; stale-binding reports the probe-proven tid.
        assert!(
            f.contains("letdead_tid=pool.band_tid(index);pool.release(index);notify_registry_exit(dead_tid);"),
            "reap ordering drifted"
        );
        assert!(
            f.contains("letdead_tid=pool.band_tid(band_index);pool.release(band_index);notify_registry_exit(dead_tid);"),
            "kill ordering drifted"
        );
        assert!(
            f.contains("notify_registry_exit(pool.band_tid(band_index));"),
            "stale-binding leg lost its report"
        );
        // Domain sweep: clear before report; fail-closed unarmed.
        let dom = f.find("fnsweep_dead_domains").unwrap();
        let clear = f[dom..].find("(*tab)[i]=(0,\"\");").unwrap();
        let drep = f[dom..].find("notify_registry_exit(tid);").unwrap();
        assert!(clear < drep, "map entry clears before the report");
        assert!(
            f[dom..].contains("if!probe_tcb_armed{return;}"),
            "unarmed probe must skip the domain pass"
        );
        assert!(
            f.matches("sweep_dead_domains(probe_tcb_armed);").count() >= 3,
            "domain sweep must ride RUN/KILL/STATUS dispatch"
        );
        // Agents join the map at spawn so their leases are sweepable.
        let l = flat(&read_anchor(LOADER));
        assert!(
            l.contains("crate::pm_delegation::record_boot_domain(agent_tid,agent_kind.name());"), // Re-aim (pm-domain)
            "agent tid record missing"
        );
    }

    /// Lane bookkeeping: review deliverables, END decl, MODS/ROWS admits,
    /// ledger END row, sidecar fields; and the reviewed lane's own
    /// last-mod/last-row pins re-aimed to the successor_admits hatch.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_registry_lease;"
                || successor_admits(last_mod.trim()),
            "END decl must be this lane's (or an admitted successor)"
        );
        assert!(
            successor_admits("pub mod r_rev_registry_lease"),
            "MODS missing"
        );
        assert!(
            successor_admits("| registry-lease-rev-1 |"),
            "ROWS missing"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| registry-lease-rev-1 |") || successor_admits(last),
            "ledger END row must be this lane's (or an admitted successor)"
        );
        assert!(repo_root().join(REPORT).exists(), "audit report missing");
        let sc = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
        // The reviewed lane's strict END-position pins re-aimed to the
        // successor hatch (this lane IS that successor).
        let lp = read_anchor(LANE_PINS);
        assert!(
            lp.contains("successor_admits(last_mod.trim())")
                && lp.contains("successor_admits(last)"),
            "r_registry_lease END-position pins must ride the successor_admits hatch"
        );
    }
}
