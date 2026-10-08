//! Lane `rev/registry-lease-r1` (r_rev_registry_lease_r1): the
//! independent HOSTILE re-review of the merged corrective
//! `corr/registry-lease-r1` (commit `fdde986e`, merge `851ab2b1`,
//! report `docs/tracku/REGISTRY-LEASE-R1-CORR.md`), itself closing
//! `docs/audits/REV-REGISTRY-LEASE.md` (REVISE — 1c/0M/1m/3n, merged
//! `ea89b81e`). Reviewed at `hoplite/parion-f1e092d0` tip `851ab2b1`.
//! Report `docs/audits/REV-REGISTRY-LEASE-R1.md`; verdict REVISE —
//! `0c/0M/1m/1n`; commit `registry-lease-r1-rev: ×N`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them):
//!   * R-RL-2's reorder is load-bearing, not coincidental — `release`
//!     is reachable ONLY inside `sweep_dead`'s tombstone leg (the
//!     unique eviction path), and the single `tombstone_index` consult
//!     strictly precedes the single capacity-drain call: no op-shape
//!     can drop the name's preserved scope before it binds. A scoped
//!     tombstone's name REGISTERed under a WIDER (unscoped) claim
//!     refuses `TOMBSTONE_SCOPE` before any eviction can run.
//!   * The in-place reclaim consumes no slot — `claim_tombstone`
//!     rewrites `services[i]` and never touches `count`, so the drain
//!     fires only on a genuinely fresh name and the deposit rides the
//!     same kept-path hygiene.
//!   * R-RL-3's unreachability is honest — the spawned-program mint is
//!     badge `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE` (=1), WRITE-only,
//!     no GRANT; REGISTER's badge gate leads the arm.
//!   * R-RL-4's precision is honest — the bind fails on dead OR on a
//!     live thread with no CSpace root; the helpers leg stands.
//!
//! Filed (defect pins assert CURRENT truth so a corrective flips
//! them — Re-aim (registry-lease-r2-corr): both closed by
//! `corr/registry-lease-r2`; the defect pin now binds the corrected
//! arithmetic/wording at merged truth):
//! R-RL2-R1 (m): the documented stall bound is understated — the
//!      "≤16×400ms ≈ 6.4s per triggering op" figure counts only
//!      `sweep_dead_domains`' notifies; the same triggering ops also
//!      ride `reap_dead_bands` (≤ MAX_SPAWNED_PROGRAMS=4 deadline-armed
//!      calls, at spawn_named/op_kill/STATUS) and `op_kill` adds its
//!      own report — worst case KILL = 21×400ms ≈ 8.4s, and ARG's
//!      commit leg (spawn_named→reap) can stall ≤4×400ms despite being
//!      listed as non-triggering. Still bounded, never a wedge — the
//!      published arithmetic is falsifiably wrong.
//! R-RL2-R2 (n): "standing tombstones evict first, then live rows
//!      probe" describes the pass's outcome, not its order — the
//!      sweep is index-interleaved (a live row ahead of a tombstone
//!      is probed before that tombstone's eviction).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const REGISTRY: &str = "registry/src/main.rs";
    const DOOR: &str = "pm/src/spawn_door.rs"; // Re-aim (merge pm-domain): door moved init→pm
    const POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (merge pm-domain): pool moved init→pm
    const LOADER: &str = "init/src/loader.rs";
    const SLOTS: &str = "shared/src/slot_layout.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/REGISTRY-LEASE.md";
    const CORR_MD: &str = "docs/tracku/REGISTRY-LEASE-R1-CORR.md";
    const REPORT: &str = "docs/audits/REV-REGISTRY-LEASE-R1.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-registry-lease-r1.cmd.txt";

    /// Whitespace-stripped needle match (r_u2's helper, verbatim).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Verified sound — R-RL-2's reorder is load-bearing: `release`
    /// (the only row-removing path) is reachable ONLY inside
    /// `sweep_dead`, whose single call site sits strictly AFTER the
    /// single `tombstone_index` consult. Nothing before the consult can
    /// evict the name's tombstone; no shadow drain or second consult
    /// exists (both censuses == 1).
    #[test]
    fn rrl2_reorder_load_bearing() {
        let reg = flat(&read_anchor(REGISTRY));
        // Unique consult, unique drain, consult first.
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
        let consult = reg.find("registry.tombstone_index(&req.name)").unwrap();
        let drain = reg
            .find("ifprobe_armed&&registry.count>=MAX_SERVICES{registry.sweep_dead();}")
            .expect("capacity drain moved");
        assert!(consult < drain, "the consult must precede the drain");
        // `release` is the unique eviction path and lives only inside
        // `sweep_dead`'s tombstone leg — neither `sweep_bounded` nor
        // `lookup` can drop a tombstone before the consult reads it.
        assert_eq!(
            reg.matches("self.release(i);").count(),
            1,
            "a second eviction path appeared"
        );
        let sweep = reg.find("fnsweep_dead(&mutself){").unwrap();
        let rel = reg.find("self.release(i);").unwrap();
        let bounded = reg.find("fnsweep_bounded(&mutself){").unwrap();
        assert!(
            sweep < rel && rel < bounded,
            "release must live inside sweep_dead — the only drain"
        );
        // The scope decode is hoisted ahead of the consult so the
        // refusal binds the preserved scope.
        let decode = reg
            .find("letboot_class_only=msg.info.length>=6&&msg.words[5]!=0;")
            .expect("scope decode moved");
        assert!(decode < consult, "scope decode must precede the consult");
    }

    /// Verified sound — the wider-scope attack refuses BEFORE any
    /// eviction, and the in-place reclaim consumes no slot: the
    /// refusal leg leads `claim_tombstone`, the claim OR-tightens the
    /// preserved scope, and `claim_tombstone`'s body never touches
    /// `self.count` (the table census is provably unchanged).
    #[test]
    fn rrl2_scope_refusal_and_slot_free_reclaim() {
        let reg = flat(&read_anchor(REGISTRY));
        let refusal = reg
            .find("registry.services[tomb].3&&!boot_class_only{status=8;")
            .expect("TOMBSTONE_SCOPE refusal moved");
        let claim = reg.find("registry.claim_tombstone(").expect("claim moved");
        assert!(
            refusal < claim,
            "the preserved-scope refusal must lead the in-place claim"
        );
        // The claim writes scope as preserved || claimed — tightening
        // only, never a loosening.
        assert!(
            reg.contains("self.services[i].3||boot_class_only"),
            "claim must preserve-or-tighten scope"
        );
        // claim_tombstone's body (up to sweep_dead's header) contains
        // no count mutation — the reclaim consumes no slot.
        let f = reg.find("fnclaim_tombstone(").unwrap();
        let e = reg[f..].find("fnsweep_dead(").unwrap() + f;
        let body = &reg[f..e];
        assert!(
            !body.contains("self.count"),
            "claim_tombstone touched the table census — reclaim must consume no slot"
        );
        // The drain only feeds the fresh-name append: register() is
        // inside the consult's else leg, after the drain.
        let drain = reg
            .find("ifprobe_armed&&registry.count>=MAX_SERVICES{registry.sweep_dead();}")
            .unwrap();
        let append = reg
            .find("registry.register(req.name,cap_cptr,out.sender_tid,boot_class_only,member,member_tid,)") // Re-aim (registry-tidpin): +member arg // Re-aim (corr-registry-2-r1): +member_tid arg
            .expect("append path moved");
        assert!(
            claim < drain && drain < append,
            "drain feeds only the fresh-name append path"
        );
        // Tombstone sentinel stays never-real and the eviction's
        // re-keyed cptr revoke is inert.
        assert!(
            reg.contains("constTOMBSTONE_TID:u64=u64::MAX;"),
            "tombstone sentinel drifted"
        );
    }

    /// R-RL2-R1 (m) — DEFECT pin, Re-aim (registry-lease-r2-corr):
    /// CLOSED. The docs now carry the corrected arithmetic — KILL =
    /// 16+4+1 = ≤21 deadline-armed calls ≈ 8.4s (the ≤16×400ms ≈ 6.4s
    /// figure counted only `sweep_dead_domains`' calls; the triggering
    /// ops also ride `reap_dead_bands` — ≤4 notifies at
    /// spawn_named/op_kill/STATUS — plus op_kill's own report, and
    /// ARG's commit leg reaps). The mechanism censuses still bind; the
    /// doc legs now assert the corrected bound — a regression to the
    /// understated figure fails.
    #[test]
    fn rrl2_r1_stall_bound_understated() {
        let door = flat(&read_anchor(DOOR));
        // Re-aim (corr-probe-death-siblings): the domain sweep is
        // retired — the R|W|G probe could not prove a foreign tid
        // dead; the doc's 16-entry bound no longer applies (stale
        // entries are inert: tids never reused).
        assert_eq!(
            door.matches("sweep_dead_domains(probe_tcb_armed);").count(),
            0,
            "domain sweep must ride no dispatch arm (retired)"
        );
        assert!(
            door.contains("staticmutBOOT_DOMAIN_TIDS:[(u64,&'staticstr);16]"),
            "BOOT_DOMAIN_TIDS map is 16 entries"
        );
        assert!(
            /* Re-aim (ipc-fase5): R15 is now an absolute instant
               derived at the door via ipc_deadline_after(budget). */
            door.contains("constREGISTRY_NOTIFY_DEADLINE_US:u64=400_000;")
                && door.contains("inout(\"r15\")libveridian::syscalls::ipc_deadline_after(REGISTRY_NOTIFY_DEADLINE_US)"),
            "notify must stay a 400ms deadline-armed CALL"
        );
        // The uncounted notifies the doc's bound omits — the band reap
        // rides spawn_named + op_kill + STATUS (three call sites) and
        // there are four notify call sites in total.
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
            "band pool is 4 — the omitted notifies are ≤4 per reap pass"
        );
        // Re-aim (registry-lease-r2-corr): CLOSED — the corrected
        // bound now stands; a regression to the understated figure
        // fails both legs.
        let doc = read_anchor(DOC);
        let corr = read_anchor(CORR_MD);
        assert!(
            doc.contains("8.4s") && corr.contains("8.4s"),
            "the corrected 8.4s bound moved"
        );
        assert!(
            !doc.contains("6.4s") && !corr.contains("6.4s"),
            "the understated 6.4s bound is back"
        );
    }

    /// Verified sound — R-RL-3's unreachability claim is honest, not
    /// asserted: the spawned-program mint is badge-1 WRITE-only with no
    /// GRANT, and REGISTER's badge gate leads the arm — no band tid can
    /// own a registry row today.
    #[test]
    fn rrl3_unreachability_honest() {
        let slots = flat(&read_anchor(SLOTS));
        assert!(
            slots.contains("pubconstDOMAIN_SERVICE_REGISTRY_CLIENT_BADGE:u64=1;"),
            "client badge const drifted"
        );
        let loader = flat(&read_anchor(LOADER));
        assert!(
            loader.contains(
                "DOMAIN_SERVICE_REGISTRY_SLOT,libveridian::types::CapRights::WRITE.0,veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE"
            ),
            "spawned-program mint must stay WRITE + badged"
        );
        let reg = flat(&read_anchor(REGISTRY));
        let arm = reg.find("OP_REGISTER=>{").expect("register arm moved");
        let badge = reg
            .find("out.badge!=0{status=5;//REGISTER_DENIED")
            .expect("badge gate moved");
        assert!(arm < badge, "the badge gate must lead the arm");
        // The forward-proofed report legs still stand.
        for needle in [
            "pool.release(index);notify_registry_exit(dead_tid);",
            "pool.release(band_index);notify_registry_exit(dead_tid);",
        ] {
            assert!(
                door_contains(&read_anchor(DOOR), needle),
                "band report leg lost `{needle}`"
            );
        }
        // Re-aim (corr-probe-death-siblings): the stale-binding
        // report leg is retired with its authority-blind probe.
        assert!(
            !door_contains(
                &read_anchor(DOOR),
                "notify_registry_exit(pool.band_tid(band_index));"
            ),
            "retired stale-binding report leg returned"
        );
    }

    /// Verified sound — R-RL-4's documented precision matches the
    /// helper: the bind fails on a dead/absent thread AND on a live
    /// thread with no CSpace root; the registry's doc header carries
    /// the precise condition.
    #[test]
    fn rrl4_probe_precision_honest() {
        let helpers = read_anchor(HELPERS);
        assert!(
            helpers.contains("target thread has no CSpace root"),
            "the live-no-root failure leg moved"
        );
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains("no CSpace root"),
            "registry doc header lost the probe precision clause"
        );
    }

    fn door_contains(src: &str, needle: &str) -> bool {
        flat(src).contains(needle)
    }

    /// Deliverables: audit report names the findings, the ledger END
    /// row, the sidecar fields, the lib.rs END decl, the MODS/ROWS
    /// admits.
    #[test]
    fn deliverables_present() {
        let report = read_anchor(REPORT);
        for k in ["R-RL2-R1", "R-RL2-R2", "REVISE"] {
            assert!(report.contains(k), "audit report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| registry-lease-r1-rev |") || successor_admits(last),
            "registry-lease-r1-rev is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(REPORT).exists(), "audit report missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_registry_lease_r1;").count(),
            1,
            "r_rev_registry_lease_r1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_registry_lease_r1;"
                || successor_admits(last_mod.trim()),
            "r_rev_registry_lease_r1 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_registry_lease_r1"),
            "MODS missing r_rev_registry_lease_r1"
        );
        assert!(
            successor_admits("| registry-lease-r1-rev |"),
            "ROWS missing | registry-lease-r1-rev |"
        );
    }
}
