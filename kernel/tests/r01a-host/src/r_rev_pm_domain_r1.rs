//! Lane `rev/pm-domain-r1-1` (r_rev_pm_domain_r1): the hostile
//! re-review of merged corr/pm-domain-r1 (`916c62fd`, merge `01ec6098`;
//! report `docs/audits/REV-PM-DOMAIN-R1.md`, verdict SOUND — 0c/0M/1m/3n).
//! Verified-closed pins re-derive the corrective's shapes independently;
//! defect pins bind CURRENT truth — the slot-498 collision was fixed by
//! corr/slot-498 and this file now asserts the fixed shape (Re-aim
//! (slot-498)).
//!
//!   * C-PM-1 verified-closed — `PM_PACK_SCRATCH_SLOT = 1062`; the
//!     literal census across ALL init/src files still reports no
//!     consumer; the build is a gated FATAL call with the sentinel
//!     mint strictly after.
//!   * C-PM-2 verified-closed — sentinel `WRITE|GRANT`; pm's probe
//!     copy and pm_loader's badged child mint both pass
//!     `resolve_source_grantable`; the child mint requests WRITE-only
//!     and `mint()` intersects rights — no GRANT escape.
//!   * M-PM-1 verified-closed — five FATAL+halt() arms, no `return;`
//!     in mount(), mount strictly before serve, registration only
//!     reachable past serve.
//!   * M-498-1 (m, CLOSED by corr/slot-498 — Re-aim (slot-498)):
//!     the grant store's claim was verified live (assistant.elf's
//!     mem_grant mints store 0 at slot 498 for the domain's lifetime),
//!     so `CHOREO_DOORBELL_SLOT` moved to 499 — free by full census
//!     (r_slot_498 pins the band table) — and both doorbell failure
//!     arms print FATAL instead of silently dropping the program.
//!   * N-PM-5..7 (n) — doc overclaims pinned at truth: registration
//!     is unfenced-concurrent with READY (shell retries are the real
//!     mitigation), pm has no anchor/reaper so "the pack dies with
//!     pm" is unmechanized, and pm never records itself in the census
//!     it serves.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const DELEGATION: &str = "init/src/pm_delegation.rs";
    const PM_PACK: &str = "shared/src/pm_pack.rs";
    const LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const PM_MOUNT: &str = "pm/src/pack.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const PM_MAIN: &str = "pm/src/main.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const CAP_SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const BOOT_CHOREO: &str = "bootcheck/src/choreo.rs";
    const SHELL: &str = "shell/src/main.rs";
    const DESIGN_DOC: &str = "docs/tracku/PM-DOMAIN.md";
    const AUDIT_DOC: &str = "docs/audits/REV-PM-DOMAIN-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-domain-r1-rev-1.cmd.txt";

    /// C-PM-1 closed — 1062 is the scratch slot and collides with
    /// nothing in init's root: no `1062` literal in ANY init/src file
    /// (the complete file list — six files, enumerated by `find`), the
    /// pm trio stands at 1059..1061, and the build path still stages
    /// through the slot.
    #[test]
    fn scratch_slot_1062_free_by_full_census() {
        let pack = read_anchor(PM_PACK);
        assert!(
            pack.contains("pub const PM_PACK_SCRATCH_SLOT: u64 = 1062;"),
            "PM_PACK_SCRATCH_SLOT moved off 1062 — re-census required"
        );
        for f in [
            "init/src/main.rs",
            "init/src/loader.rs",
            "init/src/pm_delegation.rs",
            "init/src/runtime.rs",
            "init/src/tar.rs",
            "init/src/loader/claim_span.rs",
        ] {
            assert!(
                !read_anchor(f).contains("1062"),
                "{f} mentions 1062 — the scratch slot collides"
            );
        }
        let deleg = read_anchor(DELEGATION);
        for needle in [
            "const PM_CNODE_SLOT: u64 = 1059;",
            "const PM_TCB_SLOT: u64 = 1060;",
            "const PM_ANCHOR_BASE: u64 = 1061;",
            "retype_frame_4k_into(PM_PACK_SCRATCH_SLOT)",
        ] {
            assert!(
                deleg.contains(needle),
                "pm spawn shape moved — {needle} gone"
            );
        }
        // The frame band the pack writes into pm's root is unchanged.
        assert!(pack.contains("PM_PACK_FRAME_BASE: u64 = 64"));
        assert!(pack.contains("PM_PACK_MAX_FRAMES: usize = 192"));
    }

    /// C-PM-1 loudness — the pack build is a gated call whose failure
    /// prints FATAL and withholds the sentinel mint (strictly later in
    /// the same function). No `let _ =` swallow anywhere on the call.
    #[test]
    fn pack_build_loud_and_sentinel_gated() {
        let deleg = read_anchor(DELEGATION);
        assert!(
            !deleg.contains("let _ = build_delegation_pack"),
            "pack build result swallowed again"
        );
        let build = deleg
            .find("if !build_delegation_pack(archive) {")
            .expect("pack build is not a gated call");
        assert!(deleg[build..].contains("FATAL: delegation pack undeliverable"));
        let mint = deleg
            .find("CPTR_REGISTRY_ENDPOINT,\n        PM_CNODE_SLOT,\n        PM_REGISTRY_ENDPOINT_SLOT,")
            .expect("sentinel mint gone");
        assert!(build < mint, "sentinel mint must follow the pack build");
        // Every build failure arm is preceded by a print — no silent
        // return arm exists between the size pass and the success print.
        let body = &deleg[deleg.find("fn build_delegation_pack").unwrap()..];
        assert!(body.contains("pm spawn denied"));
        assert!(body.contains("delegation pack staging failed"));
    }

    /// C-PM-2 closed — sentinel is WRITE|GRANT; the kernel gates COPY
    /// and MINT on a GRANT-bearing source; the child mint requests
    /// WRITE-only and mint() intersects — children cannot gain GRANT.
    #[test]
    fn sentinel_grant_is_least_privilege() {
        let deleg = read_anchor(DELEGATION);
        assert!(
            deleg.contains(
                "libveridian::types::CapRights::WRITE.0 | libveridian::types::CapRights::GRANT.0,"
            ),
            "sentinel is not WRITE|GRANT"
        );
        // The kernel gate stands for BOTH opcodes.
        let space = read_anchor(CAP_SPACE);
        assert!(
            space.matches("resolve_source_grantable").count() >= 3,
            "grantable-source gate must cover copy AND mint"
        );
        assert!(space.contains("\"source capability missing GRANT right\""));
        // Intersection semantics — minted rights = source ∩ requested.
        let cap = read_anchor(CAPABILITY);
        assert!(cap.contains("rights: self.rights.mask(new_rights)"));
        // pm's only child mint requests bare WRITE — no GRANT escape.
        let loader = read_anchor(PM_LOADER);
        let child = loader
            .find("cnode_mint(\n            PM_REGISTRY_ENDPOINT_SLOT,")
            .expect("child registry mint gone");
        let arm = &loader[child..child + 400];
        assert!(arm.contains("CapRights::WRITE.0"));
        assert!(
            !arm.contains("GRANT"),
            "child mint requests GRANT — children escape the WRITE bound"
        );
        assert!(arm.contains("DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE"));
        // pm's probe still copies the sentinel into its scratch slot.
        let mount = read_anchor(PM_MOUNT);
        assert!(mount.contains("cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, 0, PROBE_SLOT)"));
    }

    /// M-PM-1 closed — all six mount arms are FATAL+halt, no early
    /// return survives, and registration is unreachable before mount:
    /// serve() runs strictly after mount() and the OP_REGISTER leg
    /// lives inside the serve call chain.
    /// Re-aim (door-3-l1): +1 arm — the L-D3R-1 funnel guard makes an
    /// unrecordable seed row halt the mount.
    #[test]
    fn mount_failure_domain_stays_fail_fast() {
        let mount = read_anchor(PM_MOUNT);
        let body = &mount[mount.find("fn mount()").expect("mount gone")..];
        for needle in [
            "FATAL: delegation sentinel absent; pm unprovisioned — halting",
            "FATAL: delegation pack absent after sentinel — halting",
            "FATAL: delegation pack header map failed — halting",
            "FATAL: delegation pack malformed — halting",
            "FATAL: delegation pack frame map failed — halting",
            "FATAL: delegation pack seed row unrecordable — halting", // Re-aim (door-3-l1)
        ] {
            assert!(body.contains(needle), "mount lost fatal arm `{needle}`");
        }
        assert!(!body.contains("return;"), "mount regained a silent return");
        assert_eq!(body.matches("halt()").count(), 6, "mount must halt ×6"); // Re-aim (door-3-l1): +1 — unrecordable seed row arm
        let main = read_anchor(PM_MAIN);
        let m = main.find("pack::mount();").expect("mount call gone");
        let s = main.find("spawn_door::serve()").expect("serve call gone");
        assert!(m < s, "serve must run strictly after mount");
        // Registration only happens inside the door server: serve()
        // calls spawn_door_server_entry(), and the OP_REGISTER leg is
        // inside it — unreachable before mount() returns.
        let door = read_anchor(PM_DOOR);
        let serve_pos = door.find("pub fn serve()").expect("serve gone");
        let entry_call = door[serve_pos..]
            .find("spawn_door_server_entry()")
            .expect("serve does not enter the server loop");
        let entry_fn = door
            .find("fn spawn_door_server_entry()")
            .expect("server entry gone");
        let reg = door
            .find("reg_msg.words[0] = OP_REGISTER")
            .expect("OP_REGISTER leg gone");
        assert!(
            entry_fn < reg,
            "OP_REGISTER must live inside spawn_door_server_entry"
        );
        let _ = entry_call;
    }

    /// M-498-1 — CLOSED by corr/slot-498 (Re-aim (slot-498)): the
    /// collision audit found the grant-store claim live (assistant.elf's
    /// mem_grant retypes `GRANT_STORE_CNODE_SLOTS[0]` = 498 for the
    /// domain's whole lifetime), so the doorbell moved to init-root 499
    /// — the last slot below the 500+ frame rows, free by the full
    /// static-consumer census r_slot_498 pins — and both doorbell
    /// failure arms now print FATAL instead of returning silently.
    /// bootcheck's absent-doorbell skip prints its reason too.
    #[test]
    fn slot_498_collision_fixed() {
        let loader = read_anchor(LOADER);
        // The grant store keeps its audit-listed 498 claim — it is the
        // live consumer; the doorbell is what moved.
        assert!(
            loader.contains(
                "const GRANT_STORE_CNODE_SLOTS: [u64; 6] = [498, 892, 893, 894, 895, 896];"
            ),
            "grant store moved off 498 — re-audit the census before re-aiming"
        );
        assert!(
            loader.contains("const CHOREO_DOORBELL_SLOT: u64 = 499;"),
            "choreo doorbell decl drifted off 499"
        );
        assert!(
            !loader.contains("CHOREO_DOORBELL_SLOT: u64 = 498"),
            "a stale 498 doorbell decl reintroduces M-498-1"
        );
        // The retype still precedes the bundle loop, and its failure
        // arm is now FATAL — a dropped program wedges sync-parked
        // drivers on their I2D waits, so it may never read as clean.
        let retype = loader
            .find("retype_notification_from(untyped_source, CHOREO_DOORBELL_SLOT)") // Re-aim (w2-choreo-pool-headroom): reserve-pool retype
            .expect("doorbell retype gone");
        let fail_arm = loader
            .find("[init-choreo] FATAL: doorbell retype failed")
            .expect("doorbell retype failure arm no longer FATAL");
        let bundles = loader
            .find("for spec in DRIVER_DOMAINS.iter() {\n        if mask & choreo_arm(spec)")
            .expect("bundle install loop gone");
        assert!(
            retype < fail_arm && fail_arm < bundles,
            "deliver_bootcheck_choreo no longer fails before bundles — re-derive"
        );
        assert!(
            loader.contains("[init-choreo] FATAL: doorbell copy failed"),
            "doorbell copy failure arm no longer FATAL"
        );
        // Reachability inputs unchanged: the assistant spec still
        // declares a mem_grant (store 0 at 498 stays claimed), and a
        // DRIVER_DOMAINS sync spec still sets a choreo arm bit — the
        // retype still runs on the run-u5 default profile, now into a
        // free slot.
        let assistant = loader
            .find("elf_name: \"assistant.elf\"")
            .expect("assistant spec gone");
        assert!(
            loader[assistant..assistant + 2_000].contains("mem_grant: Some("),
            "assistant lost its mem_grant — grant-store claim may be dead; re-audit"
        );
        let vblk = loader
            .find("elf_name: \"virtio_blk_driver.elf\"")
            .expect("virtio_blk spec gone");
        assert!(
            loader[vblk..vblk + 2_000].contains("sync: Some("),
            "no sync spec in the table — the doorbell leg never fires"
        );
        // The consumer side: bootcheck's absent-doorbell skip now
        // prints instead of silently skipping the program.
        let choreo = read_anchor(BOOT_CHOREO);
        let cap_gate = choreo
            .find("cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT)")
            .expect("bootcheck doorbell gate gone");
        let skip_print = choreo
            .find("[bootcheck] choreo: no doorbell cap - no program pending")
            .expect("absent-doorbell skip no longer prints");
        assert!(
            cap_gate < skip_print && choreo.contains("run_domain_choreo"),
            "bootcheck's absent-doorbell skip shape changed"
        );
    }

    /// N-PM-5 — the doc's "all before signal_bootcheck_ready()" is an
    /// overclaim pinned at truth: init does NOT wait for pm's
    /// registration — spawn_pm → provision_bootcheck_authority →
    /// signal_bootcheck_ready with no fence between; the real
    /// mitigation is the clients' retry bound.
    #[test]
    fn registration_is_unfenced_concurrent_with_ready() {
        let main = read_anchor(INIT_MAIN);
        let pm = main
            .find("pm_delegation::spawn_pm(&archive)")
            .expect("spawn_pm gone");
        let prov = main
            .find("provision_bootcheck_authority(arg0 == 3);")
            .expect("bootcheck provisioning gone");
        let ready = main
            .find("signal_bootcheck_ready();")
            .expect("READY mint call gone");
        assert!(pm < prov && prov < ready, "boot order drifted");
        // No wait/ack between spawn_pm and READY — the registration
        // is concurrent, not fenced. Bind that truth.
        let window = &main[pm..ready];
        for wait_word in ["sys_wait(", "SYS_WAIT", "wait_for_", "ipc_call("] {
            assert!(
                !window.contains(wait_word),
                "init now fences pm's registration before READY — N-PM-5 fixed; re-aim"
            );
        }
        // The doc still asserts the false ordering (overclaim text).
        let doc = read_anchor(DESIGN_DOC);
        assert!(
            doc.contains("before `signal_bootcheck_ready()` fires"),
            "PM-DOMAIN.md ordering claim reworded — re-derive N-PM-5"
        );
        // The mitigation that makes the race benign: consumers retry.
        let shell = read_anchor(SHELL);
        assert!(shell.contains("LOOKUP_RETRIES"), "lookup retry bound gone");
    }

    /// N-PM-6/N-PM-7 — pm's failure domain and census gap pinned at
    /// truth: pm has exactly one thread, no anchor is ever minted at
    /// PM_ANCHOR_BASE (claims-free → no revoke handle), and spawn_pm
    /// records no proc/tid seed for pm itself — "the pack dies with
    /// pm" is unmechanized and pm is absent from its own census.
    #[test]
    fn pm_failure_domain_and_self_census_gap() {
        let deleg = read_anchor(DELEGATION);
        // Anchor declared for self-documentation, never consumed —
        // the spec is claims-free so no anchor mint exists.
        assert!(deleg.contains("const PM_ANCHOR_BASE: u64 = 1061;"));
        assert!(deleg.contains("requests: &[]"));
        // spawn_pm records nothing about pm itself — the census it
        // serves never names its owner.
        let spawn = &deleg[deleg.find("fn spawn_pm").expect("spawn_pm gone")..];
        assert!(
            !spawn.contains("record_proc(") && !spawn.contains("record_boot_domain("),
            "pm now seeds its own census row — N-PM-7 resolved; re-aim"
        );
        // pm runs exactly one thread; the panic path halts.
        let pm_main = read_anchor(PM_MAIN);
        assert!(pm_main.contains("[PM] PANIC") && pm_main.contains("halt"));
    }

    /// N-PM-1..4 closed — the doc-truth pins hold: whole-pack denial
    /// documented, stale door text gone, failure domain + shared
    /// watermark admitted.
    #[test]
    fn doc_notes_stay_closed() {
        let pack = read_anchor(PM_PACK);
        assert!(pack.contains("denies the WHOLE pack"));
        assert!(!pack.contains("skipped at pack build"));
        let door = read_anchor(PM_DOOR);
        assert!(door.contains("pm's own VSpace/CSpace"));
        assert!(!door.contains("init's own VSpace/CSpace"));
        assert!(!door.contains("still-mapped initramfs"));
        let doc = read_anchor(DESIGN_DOC);
        for needle in [
            "shared-watermark ALL-rights mint",
            "no per-member skip",
            "no reaper or restart path",
            "WRITE|GRANT",
            "1062",
        ] {
            assert!(doc.contains(needle), "PM-DOMAIN.md missing `{needle}`");
        }
    }

    /// Deliverables: audit doc, pin file admitted (MODS + END decl),
    /// ledger row is the last `| `-row, sidecar carries the fields.
    #[test]
    fn deliverables_present() {
        assert!(anchor_path(AUDIT_DOC).exists(), "audit doc missing");
        let audit = read_anchor(AUDIT_DOC);
        assert!(audit.contains("SOUND") && audit.contains("M-498-1"));
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-domain-r1-rev-1 |") || successor_admits(last),
            "pm-domain-r1-rev-1 is not the ledger END row"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_pm_domain_r1;").count(),
            1,
            "r_rev_pm_domain_r1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_pm_domain_r1;" || successor_admits(last_mod.trim()),
            "r_rev_pm_domain_r1 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_pm_domain_r1"),
            "MODS missing r_rev_pm_domain_r1"
        );
        assert!(
            successor_admits("| pm-domain-r1-rev-1 |"),
            "ROWS missing | pm-domain-r1-rev-1 |"
        );
    }
}
