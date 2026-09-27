//! Lane `rev/pm-domain-1` (r_rev_pm_domain): the independent hostile
//! RE-REVIEW of the merged pm-domain spawn-authority extraction —
//! `feat/pm-domain` commit `8fcc9a46`, merge `92b1b537`, re-aim
//! `98e7aa38`, reviewed at `hoplite/parion-f1e092d0` tip `98e7aa38`.
//! Report of record: `docs/audits/REV-PM-DOMAIN.md`; verdict REVISE —
//! `2c/0M/1m/4n`; commit `pm-domain-rev-1: ×N`.
//!
//! The move itself verifies clean: `proc_table.rs`/`spawn_pool.rs`
//! cross init→pm byte-identical, `spawn_door.rs`'s delta is the
//! documented set only, the wire is untouched, and the pack filter
//! matches the door's `user-*.elf` resolve class exactly. The defects
//! are in the NEW delegation plumbing — each independently fatal:
//!
//!   * C-PM-1 (c) — `PM_PACK_SCRATCH_SLOT = 944` (shared/pm_pack.rs)
//!     collides with bootcheck's `cnode_slot: 944` in init's root
//!     CNode (init/loader.rs bootcheck spec; every TCG profile stages
//!     bootcheck.elf BEFORE spawn_pm). `retype_into_slot` rejects an
//!     occupied destination → `pack_frame_begin` fails on frame 0 →
//!     `let _ = build_delegation_pack(archive)` swallows it → the pack
//!     is never delivered.
//!   * C-PM-2 (c) — the delegated registry endpoint is minted
//!     `CapRights::WRITE` — GRANT-less. `resolve_source_grantable`
//!     gates BOTH `SYS_CNODE_COPY` and `SYS_CNODE_MINT`, so (a) pm's
//!     sentinel probe `cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, …)` can
//!     never succeed → `pack::mount` always bails → seeds/pack never
//!     consumed, and (b) `pm_loader`'s registry-door leg mints the
//!     child's badged copy from that same GRANT-less cap → mint fails
//!     → `spawn_unwind` → every RUN ends `SPAWN_ERR_SPAWN_FAILED`.
//!     Net: the door serves HELLO/LIST/STATUS with an empty census
//!     forever; no spawn can ever complete on any profile.
//!   * M-PM-1 (m) — the provisioning fence is a single bounded
//!     1M-yield spin whose timeout is terminal: pm's TCB starts before
//!     the pack exists and `serve()` never re-probes.
//!   * N-PM-1 (n) — pm_pack.rs doc claims a per-member pack-overflow
//!     skip; the code denies the whole pack (`frame_count >
//!     PM_PACK_MAX_FRAMES` → `pm spawn denied`).
//!   * N-PM-2 (n) — stale door-header text survived the move ("inside
//!     init's own VSpace/CSpace", "still-mapped initramfs").
//!   * N-PM-3 (n) — pm's failure domain is undocumented: the entry
//!     thread IS the door; `[PM] PANIC` → `halt()` wedges the spawn
//!     surface; no reaper/restart path exists.
//!   * N-PM-4 (n) — "bounded by band-budget machinery" overstates the
//!     bound: pm's bootstrap untyped is a shared-watermark ALL-rights
//!     mint of init's root untyped (model parity, not a regression).
//!
//! Defect pins assert CURRENT truth so a corrective flips them.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const DELEGATION: &str = "init/src/pm_delegation.rs";
    const PM_PACK: &str = "shared/src/pm_pack.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const PM_MOUNT: &str = "pm/src/pack.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const PM_MAIN: &str = "pm/src/main.rs";
    const PM_PROC_TABLE: &str = "pm/src/proc_table.rs";
    const PM_POOL: &str = "pm/src/spawn_pool.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const REPORT_MD: &str = "docs/audits/REV-PM-DOMAIN.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-pm-domain-1.cmd.txt";

    /// C-PM-1 — the pack-build scratch slot is the bootcheck domain's
    /// root-CNode slot in init's own root. Both facts plus the kernel
    /// rejection bind current truth; a corrective moving either slot
    /// flips this test.
    #[test]
    fn defect_pack_scratch_slot_collides_with_bootcheck_cnode() {
        let pack = read_anchor(PM_PACK);
        assert!(
            pack.contains("pub const PM_PACK_SCRATCH_SLOT: u64 = 944;"),
            "PM_PACK_SCRATCH_SLOT moved off 944 — C-PM-1 corrective landed"
        );
        let loader = read_anchor(LOADER);
        let bootcheck = loader
            .find("elf_name: \"bootcheck.elf\"")
            .expect("bootcheck spec gone");
        assert!(
            loader[bootcheck..bootcheck + 400].contains("cnode_slot: 944"),
            "bootcheck cnode_slot moved off 944 — C-PM-1 corrective landed"
        );
        let deleg = read_anchor(DELEGATION);
        assert!(
            deleg.contains("retype_frame_4k_into(PM_PACK_SCRATCH_SLOT)"),
            "pack_frame_begin no longer retypes into the scratch slot"
        );
        let space = read_anchor(SPACE);
        assert!(
            space.contains("destination slot already occupied"),
            "retype_into_slot no longer rejects an occupied destination"
        );
    }

    /// C-PM-2a — the ready sentinel pm spins on is minted WRITE-only
    /// while pm's probe is a `cnode_copy`, which the kernel requires
    /// GRANT on the source for. The sentinel can never be observed.
    #[test]
    fn defect_registry_sentinel_is_grantless_copy_probe() {
        let deleg = read_anchor(DELEGATION);
        let mint = deleg
            .find("cnode_mint(\n        CPTR_REGISTRY_ENDPOINT,\n        PM_CNODE_SLOT,\n        PM_REGISTRY_ENDPOINT_SLOT,")
            .expect("sentinel mint gone");
        assert!(
            deleg[mint..].contains("CapRights::WRITE.0,"),
            "sentinel mint gained GRANT — C-PM-2 corrective landed"
        );
        let mount = read_anchor(PM_MOUNT);
        assert!(
            mount.contains("cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, 0, PROBE_SLOT)"),
            "sentinel probe no longer a cnode_copy"
        );
        let space = read_anchor(SPACE);
        assert!(
            space.contains("source capability missing GRANT right"),
            "resolve_source_grantable no longer gates on GRANT"
        );
        let cap = read_anchor(CAPABILITY);
        assert!(
            cap.contains("!self.rights.contains(CapRights::GRANT)"),
            "Capability::mint no longer refuses a GRANT-less source"
        );
    }

    /// C-PM-2b — pm_loader mints each spawned child's badged registry
    /// copy FROM pm's own delegated cap; a GRANT-less source makes the
    /// mint fail and the spawn unwind. Independent of the probe.
    #[test]
    fn defect_child_registry_mint_reads_grantless_source() {
        let loader = read_anchor(PM_LOADER);
        let mint = loader
            .find("cnode_mint(\n            PM_REGISTRY_ENDPOINT_SLOT,")
            .expect("child registry mint gone");
        let tail = &loader[mint..];
        for needle in [
            "spec.cnode_slot",
            "DOMAIN_SERVICE_REGISTRY_SLOT",
            "DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE",
            "spawn_unwind",
        ] {
            assert!(
                tail.contains(needle),
                "child registry mint shape drifted — missing {needle}"
            );
        }
    }

    /// M-PM-1 — the provisioning fence is one bounded spin; pm's TCB
    /// starts before the pack exists and `serve()` never re-checks.
    #[test]
    fn defect_provisioning_fence_is_terminal_bounded_spin() {
        let mount = read_anchor(PM_MOUNT);
        assert!(
            mount.contains("for _ in 0..1_000_000u32"),
            "sentinel spin bound changed"
        );
        assert!(
            mount.contains("delegation sentinel absent; door unprovisioned"),
            "sentinel-absent terminal path removed"
        );
    }

    /// N-PM-1 — doc drift: the pack header promises a per-member
    /// overflow skip; the builder denies the whole pack.
    #[test]
    fn note_pack_overflow_denies_whole_pack() {
        let pack = read_anchor(PM_PACK);
        assert!(
            pack.contains("skipped at pack build"),
            "pm_pack.rs overflow-skip doc corrected"
        );
        let deleg = read_anchor(DELEGATION);
        assert!(
            deleg.contains("frame_count > PM_PACK_MAX_FRAMES")
                && deleg.contains("delegation pack exceeds frame bound; pm spawn denied"),
            "overflow now denies only the member, not the whole pack"
        );
    }

    /// N-PM-2 — stale door-header text survived the move.
    #[test]
    fn note_stale_door_header_text() {
        let door = read_anchor(PM_DOOR);
        assert!(
            door.contains("init's own VSpace/CSpace"),
            "door header re-pointed off init"
        );
        assert!(
            door.contains("still-mapped initramfs"),
            "preflight comment re-pointed at the delegation pack"
        );
    }

    /// N-PM-3 — pm's entry thread is the door; panic halts with no
    /// reaper — the spawn surface wedges forever.
    #[test]
    fn note_pm_death_wedges_spawn_surface() {
        let main = read_anchor(PM_MAIN);
        assert!(
            main.contains("[PM] PANIC") && main.contains("halt()"),
            "pm panic path changed — failure-domain note resolves"
        );
        assert!(
            main.contains("spawn_door::serve()"),
            "pm entry thread is not the door anymore"
        );
    }

    /// Verified sound — the verbatim-move claim: init keeps only the
    /// delegation module; pm carries proc_table/spawn_pool/spawn_door
    /// with the moved bounds; the wire constants are unchanged.
    #[test]
    fn verified_move_shape_and_wire() {
        let init_main = read_anchor(INIT_MAIN);
        assert!(init_main.contains("mod pm_delegation;"));
        assert!(
            !init_main.contains("mod spawn_door"),
            "init still carries a door module"
        );
        let pm_main = read_anchor(PM_MAIN);
        for m in ["mod proc_table;", "mod spawn_door;", "mod spawn_pool;"] {
            assert!(pm_main.contains(m), "pm missing {m}");
        }
        assert!(read_anchor(PM_PROC_TABLE).contains("pub const PROC_TABLE_MAX: usize = 20;"));
        let pool = read_anchor(PM_POOL);
        assert!(
            pool.contains("3760 + i*32"),
            "pool band layout drifted"
        );
        let wire = read_anchor(SPAWN_CONTRACT);
        for n in [
            "pub const SPAWN_VERSION: u32 = 3;",
            "pub const SPAWN_OP_HELLO: u64 = 0x70;",
        ] {
            assert!(wire.contains(n), "wire drifted — missing {n}");
        }
    }

    /// Verified sound — sentinel ordering is load-bearing in code
    /// (pack build precedes the mint; failure swallowed fail-soft) and
    /// the caller-class gate + grant_untyped lock are intact.
    #[test]
    fn verified_ordering_and_authority_locks() {
        let deleg = read_anchor(DELEGATION);
        let pack_pos = deleg
            .find("let _ = build_delegation_pack(archive);")
            .expect("pack build call gone");
        let mint_pos = deleg
            .find("CPTR_REGISTRY_ENDPOINT,\n        PM_CNODE_SLOT,\n        PM_REGISTRY_ENDPOINT_SLOT,")
            .expect("sentinel mint gone");
        assert!(
            pack_pos < mint_pos,
            "sentinel no longer minted after the pack build"
        );
        let door = read_anchor(PM_DOOR);
        assert!(
            door.contains("const PM_SPAWN_CLIENTS: &[&str] = &[\"shell\"];"),
            "caller-class whitelist drifted"
        );
        assert!(
            door.contains("grant_untyped: false"),
            "spawn spec gained untyped authority"
        );
    }

    /// Deliverables: this report, the ledger END row, the sidecar with
    /// gate tails, and the lib.rs END decl.
    #[test]
    fn deliverables_present() {
        let report = read_anchor(REPORT_MD);
        for k in [
            "C-PM-1",
            "C-PM-2",
            "M-PM-1",
            "N-PM-1",
            "N-PM-2",
            "N-PM-3",
            "N-PM-4",
            "REVISE",
        ] {
            assert!(report.contains(k), "report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-domain-rev-1 |") || successor_admits(last),
            "pm-domain-rev-1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_pm_domain;").count(),
            1,
            "r_rev_pm_domain declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_pm_domain;"
                || successor_admits(last_mod.trim()),
            "r_rev_pm_domain is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_pm_domain"),
            "MODS missing r_rev_pm_domain"
        );
        assert!(
            successor_admits("| pm-domain-rev-1 |"),
            "ROWS missing | pm-domain-rev-1 |"
        );
    }
}
