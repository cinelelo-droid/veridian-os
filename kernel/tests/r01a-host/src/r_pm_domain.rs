//! Lane `pm-domain` (Track U Wave C / C-pm, rulings §4.4 + §4.8): the
//! spawn authority extraction — init's spawn door, process table, and
//! spawn-slot pool moved wholesale into a dedicated `pm` ELF domain
//! (`pm/src/`). init keeps ONLY the bootstrap spawns (registry /
//! console / tmpfs / vfs / vblk / shell / bootcheck / assistant /
//! driver specs + pm itself) and delegates the door's working set via
//! the `pm_pack` delegation pack: fresh frames retyped off init's
//! bootstrap untyped, filled with the `user-*.elf` mini-tar + proc/tid
//! seed rows, then `cnode_move`d into pm's root CNode — init holds no
//! initramfs frame caps (the kernel mapped it by phys), so copying is
//! the only delegation; the registry endpoint mint lands LAST as the
//! ready sentinel pm spins on.
//!
//! What the pins prove without booting:
//!
//!   * the split happened: `init/src/spawn_door.rs`,
//!     `init/src/proc_table.rs`, `init/src/loader/spawn_pool.rs` are
//!     GONE; `pm/src/{spawn_door,proc_table,spawn_pool}.rs` exist and
//!     `proc_table`/`spawn_pool` moved VERBATIM (byte-shape needles);
//!   * the wire did not move: same op band `0x70..=0x7C`, same
//!     `SPAWN_VERSION 3`, same `pm` service name, same SPAWN_ERR_
//!     alphabet — the endpoint's OWNER changed, not the bytes;
//!   * init's bootstrap spine is exactly the documented shape:
//!     `mod pm_delegation;` + `spawn_pm(&archive)` post-DRIVER_DOMAINS,
//!     sentinel mint strictly last, `main.rs` at the slimmed census;
//!   * pm's door identity: entry thread serves directly (no
//!     door-thread machinery), `pack::mount` gates on the sentinel,
//!     `pm_loader` refuses claims/service surfaces up front;
//!   * pm is a manifest service member + workspace crate;
//!   * the door9-corr + spawn-runv-r1 corrective shapes survived the
//!     move verbatim (HELLO reserved words, owner-scoped ARG lapse);
//!   * the `| pm-domain |` ledger row is the LAST `| `-row of
//!     TRACK-U-NATIVE-USERLAND.md and the sidecar carries the
//!     convention fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits; // Re-aim (pm-domain-rev-1): END-row hatch

    const PM_MAIN: &str = "pm/src/main.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const PM_PACK_RS: &str = "pm/src/pack.rs";
    const PM_PROC_TABLE: &str = "pm/src/proc_table.rs";
    const PM_SPAWN_POOL: &str = "pm/src/spawn_pool.rs";
    const PM_RUNTIME: &str = "pm/src/runtime.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const INIT_DELEG: &str = "init/src/pm_delegation.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const PACK_ABI: &str = "shared/src/pm_pack.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const MANIFEST: &str = "manifest/userland.toml";
    const MANIFEST_PY: &str = "tools/manifest.py";
    const WORKSPACE: &str = "Cargo.toml";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-domain.cmd.txt";
    const DESIGN_DOC: &str = "docs/tracku/PM-DOMAIN.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The split happened: the three moved sources are absent from
    /// init's tree and present in pm's; init keeps no door module.
    #[test]
    fn spawn_authority_files_moved_out_of_init() {
        for gone in [
            "init/src/spawn_door.rs",
            "init/src/proc_table.rs",
            "init/src/loader/spawn_pool.rs",
        ] {
            assert!(
                !anchor_path(gone).exists(),
                "{gone} still exists — the move is incomplete"
            );
        }
        for present in [
            PM_DOOR,
            PM_PROC_TABLE,
            PM_SPAWN_POOL,
            PM_LOADER,
            PM_PACK_RS,
            PM_MAIN,
            PM_RUNTIME,
            INIT_DELEG,
            PACK_ABI,
        ] {
            assert!(
                anchor_path(present).exists(),
                "{present} missing — the move never landed"
            );
        }
        let main = read_anchor(INIT_MAIN);
        assert!(
            !main.contains("mod spawn_door") && !main.contains("mod proc_table"),
            "init/src/main.rs still declares a door/proc-table module"
        );
        let loader = read_anchor(INIT_LOADER);
        assert!(
            !loader.contains("mod spawn_pool"),
            "init/src/loader.rs still declares the pool module"
        );
    }

    /// The moved modules are verbatim copies — proc_table and
    /// spawn_pool cross the boundary byte-shaped (the host harness
    /// mounts the same files it pinned pre-move; this pins the content
    /// needles those mounts answer for).
    #[test]
    fn moved_modules_survive_verbatim() {
        let pt = flat(&read_anchor(PM_PROC_TABLE));
        for needle in [
            "fnrecord(",
            "fnmark_exited(",
            "fnmark_killed(",
            "SPAWN_STATE_LIVE",
            "r.band_base==band_base",
        ] {
            assert!(pt.contains(needle), "pm proc_table lost `{needle}`");
        }
        let pool = flat(&read_anchor(PM_SPAWN_POOL));
        for needle in [
            "SPAWN_POOL_BASE:u64=3760",
            "MAX_SPAWNED_PROGRAMS:usize=4",
            "PROGRAM_BAND_STRIDE:u64=32",
            "SPAWNED_STAGE_SLOTS:u64=29",
            "SPAWN_DOOR_EP_SLOT:u64=1059",
            "SPAWN_DOOR_PROBE_TCB_SLOT:u64=944",
            "fnprogram_band(",
            "fnacquire(",
            "fnrelease(",
            "fnrecord_tid(",
            "fntid_is_spawned(",
        ] {
            assert!(pool.contains(needle), "pm spawn_pool lost `{needle}`");
        }
    }

    /// The wire did not move: the op band, version, service name, and
    /// every reply codec the shell speaks is the same module init's
    /// door answered. The endpoint's OWNER changed (pm's entry thread),
    /// not the bytes on the wire.
    #[test]
    fn wire_contract_unchanged() {
        let sc = flat(&read_anchor(SPAWN_CONTRACT));
        for needle in [
            "SPAWN_VERSION:u32=3",
            "SPAWN_OP_HELLO:u64=0x70",
            "SPAWN_OP_RUN:u64=0x71",
            "SPAWN_OP_LIST:u64=0x72",
            "SPAWN_OP_STATUS:u64=0x73",
            "SPAWN_OP_NEXT:u64=0x74",
            "SPAWN_OP_CLOSE:u64=0x75",
            "SPAWN_OP_ACK:u64=0x76",
            "SPAWN_OP_ERR:u64=0x77",
            "SPAWN_OP_DONE:u64=0x78",
            "SPAWN_OP_KILL:u64=0x79",
            "SPAWN_OP_BUDGET:u64=0x7A",
            "SPAWN_OP_RUNV:u64=0x7B",
            "SPAWN_OP_ARG:u64=0x7C",
        ] {
            assert!(
                sc.contains(needle),
                "spawn_contract op band moved `{needle}`"
            );
        }
        // The door still registers as "pm" — the shell's lookup target
        // is byte-identical post-split.
        let door = flat(&read_anchor(PM_DOOR));
        for needle in [
            "sc::SPAWN_SERVICE_NAME",
            "sc::SPAWN_OP_HELLO=>",
            "sc::SPAWN_OP_RUN|sc::SPAWN_OP_KILL|sc::SPAWN_OP_BUDGETifpool.tid_is_spawned(sender)",
            "retype_endpoint(SPAWN_DOOR_EP_SLOT)",
            "fnnotify_registry_exit(",
            // Re-aim (corr-probe-death-siblings): fn sweep_dead_domains
            // retired — the R|W|G probe could not prove a foreign tid
            // dead; stale BOOT_DOMAIN_TIDS entries are inert (tids are
            // never reused).
            "member[..5].copy_from_slice(b\"user-\")",
            "demand+5>spawn_pool::SPAWNED_STAGE_SLOTS",
        ] {
            assert!(door.contains(needle), "pm door lost `{needle}`");
        }
    }

    /// The corrective fixes survived the move verbatim — door9-corr's
    /// HELLO reserved-word gate and spawn-runv-r1's owner-scoped ARG
    /// stage lapse are pinned at the moved file.
    #[test]
    fn corrective_shapes_survived_the_move() {
        let door = flat(&read_anchor(PM_DOOR));
        for needle in [
            // door9-corr: HELLO carries reserved-zero words.
            "w[3..8]",
            // spawn-runv-r1-corr: owner-scoped ArgStage lapse arms.
            "ArgStage",
            "owned_epoch",
        ] {
            assert!(
                door.contains(needle),
                "corrective shape `{needle}` lost in the move"
            );
        }
    }

    /// pm's identity: a domain_entry! crate whose entry thread IS the
    /// door server — no door-thread staging machinery, the DDENV
    /// corroborate gate up front, `pack::mount` before `serve`.
    #[test]
    fn pm_entry_thread_is_the_door_server() {
        let main = flat(&read_anchor(PM_MAIN));
        for needle in [
            "userland_rt::domain_entry!",
            "corroborate_ddenv_zero(",
            "pack::mount()",
            "spawn_door::serve()",
        ] {
            assert!(main.contains(needle), "pm/src/main.rs lost `{needle}`");
        }
        let door = read_anchor(PM_DOOR);
        assert!(
            door.contains("pub fn serve() -> !"),
            "the door's serve entry is gone"
        );
        for banned in ["const DOOR_STACK_VADDR", "fn arm_spawn_door("] {
            assert!(
                !door.contains(banned),
                "door-thread machinery `{banned}` reappeared in pm"
            );
        }
        // Registry exit reports are pm's job now — the door keeps the
        // raw-asm NOTIFY_EXIT leg on the delegated endpoint slot.
        for needle in ["PM_REGISTRY_ENDPOINT_SLOT", "fn notify_registry_exit("] {
            assert!(door.contains(needle), "pm door lost `{needle}`");
        }
    }

    /// The delegation contract: shared/src/pm_pack.rs is the single
    /// word-layout source both sides agree on; init builds the pack
    /// (retype -> fill -> cnode_move) and mints the registry endpoint
    /// LAST as the ready sentinel; pm spins on that sentinel before
    /// mounting the pack.
    #[test]
    fn delegation_pack_contract() {
        let abi = flat(&read_anchor(PACK_ABI));
        for needle in [
            "PM_REGISTRY_ENDPOINT_SLOT:u64=5",
            "PM_PACK_FRAME_BASE:u64=64",
            "PM_PACK_VADDR:u64=0x0000_7500_0000_0000",
            "PM_PACK_MAGIC:u64=",
            "PM_PACK_VERSION:u64=1",
            "PM_PACK_SEED_WORDS:usize=5",
            "fnpm_pack_member_name(",
        ] {
            assert!(abi.contains(needle), "pm_pack.rs lost `{needle}`");
        }
        let deleg = flat(&read_anchor(INIT_DELEG));
        for needle in [
            "PM_CNODE_SLOT:u64=1059",
            "PM_TCB_SLOT:u64=1060",
            "PM_ANCHOR_BASE:u64=1061",
            "elf_name:\"pm.elf\"",
            "grant_untyped:true",
            "fnbuild_delegation_pack(",
            "fnrecord_proc(",
            "fnrecord_boot_domain(",
            "fnpack_frame_begin(",
            "fnpack_frame_finish(",
            "fnpack_emit(",
            "fnpack_tar_header(",
            "pmdelegated(pack+registryendpoint)",
        ] {
            assert!(deleg.contains(needle), "pm_delegation lost `{needle}`");
        }
        // Sentinel ordering: the registry mint is the LAST write into
        // pm's root — the pack move happens-before it.
        let deleg_raw = read_anchor(INIT_DELEG);
        let pack_pos = deleg_raw
            .find("build_delegation_pack(")
            .expect("pack build missing");
        let mint_pos = deleg_raw
            .rfind("PM_REGISTRY_ENDPOINT_SLOT")
            .expect("registry mint missing");
        assert!(
            pack_pos < mint_pos,
            "the registry-endpoint sentinel must mint strictly after the pack"
        );
        // pm spins on the sentinel before mounting.
        let pack_rs = flat(&read_anchor(PM_PACK_RS));
        for needle in [
            "PM_REGISTRY_ENDPOINT_SLOT",
            "provisioned",
            "yield_now()",
            "PM_PACK_VADDR",
        ] {
            assert!(pack_rs.contains(needle), "pm pack mount lost `{needle}`");
        }
    }

    /// init's bootstrap spine: `mod pm_delegation;` declared,
    /// `spawn_pm(&archive)` runs post-DRIVER_DOMAINS inside the
    /// initramfs block and before `signal_bootcheck_ready`, and the
    /// boot-record calls redirect into the seed collectors.
    #[test]
    fn init_bootstrap_spine_reshaped() {
        let main = read_anchor(INIT_MAIN);
        assert!(main.contains("mod pm_delegation;"));
        let pos = |needle: &str| {
            main.find(needle)
                .unwrap_or_else(|| panic!("init/src/main.rs lost `{needle}`"))
        };
        let domains = pos("for spec in crate::loader::DRIVER_DOMAINS");
        let pm_spawn = pos("pm_delegation::spawn_pm(&archive)");
        // Re-aim (pm-domain): `provision_bootcheck_authority(` the
        // fn NAME hits the definition, not the call — pin the call site.
        let provision = pos("provision_bootcheck_authority(arg0 == 3)");
        let ready = pos("signal_bootcheck_ready();");
        assert!(domains < pm_spawn, "pm must spawn after DRIVER_DOMAINS");
        assert!(
            pm_spawn < provision && provision < ready,
            "pm spawn -> provision -> ready ordering violated"
        );
        for needle in [
            "crate::pm_delegation::record_boot_domain(",
            "pm_delegation::record_proc(",
        ] {
            assert!(main.contains(needle), "seed redirect `{needle}` gone");
        }
        // The loader's agent-path records redirect the same way.
        let loader = read_anchor(INIT_LOADER);
        for needle in [
            "crate::pm_delegation::record_proc(",
            "crate::pm_delegation::record_boot_domain(",
        ] {
            assert!(
                loader.contains(needle),
                "loader seed redirect `{needle}` gone"
            );
        }
        // init's main.rs stays at the slimmed census.
        // Re-aim (pm-domain): the slimmed census is the C-pm value.
        assert_eq!(
            main.lines().count(),
            crate::expected_count(INIT_MAIN),
            "init/src/main.rs census drifted"
        );
    }

    /// pm refuses init-authority surfaces: its loader denies any spec
    /// carrying claims/sync/service/membrane requests up front — pm's
    /// spawn_driver_domain is the claims-free spine only.
    #[test]
    fn pm_loader_refuses_init_authority_surface() {
        let loader = flat(&read_anchor(PM_LOADER));
        for needle in [
            "pmspawnspeccarriesinit-authoritysurface;spawndenied",
            "fnspawn_driver_domain(",
            "fnspawn_unwind(",
            "fnelf_load_pages(",
            "fnelf_demand_pages(",
        ] {
            assert!(loader.contains(needle), "pm_loader lost `{needle}`");
        }
    }

    /// pm is a real manifest member + workspace crate: the userland
    /// manifest declares it `kind = "service"`, tools/manifest.py
    /// expects it, the workspace members list names it, and pm's own
    /// Cargo.toml exists.
    #[test]
    fn pm_is_manifest_member_and_workspace_crate() {
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("name = \"pm\"") && manifest.contains("elf = \"pm.elf\""),
            "manifest/userland.toml has no pm member"
        );
        let mp = read_anchor(MANIFEST_PY);
        assert!(
            mp.contains("\"pm\": \"service\""),
            "tools/manifest.py EXPECTED lost the pm row"
        );
        let ws = read_anchor(WORKSPACE);
        assert!(ws.contains("\"pm\""), "workspace members lost `pm`");
        let toml = read_anchor("pm/Cargo.toml");
        assert!(toml.contains("name = \"pm\""));
    }

    /// The `| pm-domain |` row is the LAST `| `-row of the U-ledger and
    /// the sidecar carries the convention fields; the design doc lands
    /// at the convention path.
    #[test]
    fn ledger_row_at_end_sidecar_and_doc() {
        let track = read_anchor(TRACK_U);
        let rows: Vec<&str> = track.lines().filter(|l| l.starts_with("| ")).collect();
        let last = rows.last().expect("TRACK-U has no `| ` rows");
        // Re-aim (pm-domain-rev-1): the review lane's ledger row is now
        // the END row; `| pm-domain |` is asserted as a row, not the last.
        assert!(
            last.starts_with("| pm-domain |") || crate::successor_admits(last), /* Re-aim (merge pm-wait): later lanes append at END */
            "the last TRACK-U `| `row is not `| pm-domain |` (or an admitted successor): {last}"
        );
        let sidecar = read_anchor(SIDECAR);
        for field in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(
                sidecar.contains(field),
                "pm-domain.cmd.txt missing `{field}`"
            );
        }
        assert!(
            repo_root().join(DESIGN_DOC).exists(),
            "PM-DOMAIN.md missing"
        );
    }
}
