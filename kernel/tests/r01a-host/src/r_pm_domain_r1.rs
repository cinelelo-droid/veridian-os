//! Lane `corr/pm-domain-r1` (r_pm_domain_r1): the corrective closing
//! REV-PM-DOMAIN (`docs/audits/REV-PM-DOMAIN.md`, verdict REVISE —
//! 2c/0M/1m/4n). These pins bind the FIXED state; the review lane's
//! buggy-truth pins are re-derived in `r_rev_pm_domain` with
//! `/* Re-aim (pm-domain-r1-corr) */` marks.
//!
//!   * C-PM-1 (c) — `PM_PACK_SCRATCH_SLOT` moved 944 → 1062: 944 is
//!     bootcheck's `cnode_slot` in init's root (`retype_into_slot`
//!     rejects an occupied destination → frame-0 abort on every
//!     bootcheck-staged profile); 1062 is the head of the vacated
//!     door band — pm's own spawn consumed 1059..1061 and no init-root
//!     consumer (spec table, stage spans, sync pairs, grant stores,
//!     frame bands) reaches 1062..1129. The pack build is also loud
//!     now: `if !build_delegation_pack(archive)` reports FATAL on the
//!     debug channel and withholds the sentinel — no `let _ =`.
//!   * C-PM-2 (c) — the ready sentinel is minted WRITE|GRANT, not
//!     bare WRITE: `resolve_source_grantable` gates BOTH
//!     `SYS_CNODE_COPY` (pm's probe) and `SYS_CNODE_MINT` (pm_loader's
//!     badged child copies) on a GRANT-bearing source. Minted rights
//!     intersect, so spawned children still receive WRITE-only —
//!     least privilege per call site, not a blanket ALL.
//!   * M-PM-1 (m) — coherent failure domain: `pack::mount` is
//!     fail-fast; every provisioning failure arm halts pm BEFORE
//!     `serve` runs, so "pm" never registers and clients get a clean
//!     lookup refusal instead of a silent empty census.
//!   * N-PM-1..4 (n) — whole-pack overflow denial documented (no
//!     per-member skip), stale door-header text re-pointed at pm's
//!     own spaces + the pack, pm's one-thread/no-reaper failure
//!     domain documented, and pm's untyped documented as a
//!     shared-watermark ALL-rights mint (not a partitioned band).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const DELEGATION: &str = "init/src/pm_delegation.rs";
    const PM_PACK: &str = "shared/src/pm_pack.rs";
    const LOADER: &str = "init/src/loader.rs";
    const PM_MOUNT: &str = "pm/src/pack.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const PM_MAIN: &str = "pm/src/main.rs";
    const PM_LOADER: &str = "pm/src/pm_loader.rs";
    const DESIGN_DOC: &str = "docs/tracku/PM-DOMAIN.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-domain-r1.cmd.txt";

    /// C-PM-1 — the scratch slot sits in the vacated door band at
    /// 1062 and collides with NOTHING in init's root: no `1062`
    /// literal anywhere in init's sources (every static slot consumer
    /// lives there), pm's own trio occupies 1059..1061, and
    /// bootcheck's 944/945 pair stands untouched.
    #[test]
    fn scratch_slot_moved_and_collision_free() {
        let pack = read_anchor(PM_PACK);
        assert!(
            pack.contains("pub const PM_PACK_SCRATCH_SLOT: u64 = 1062;"),
            "PM_PACK_SCRATCH_SLOT must be 1062 (the surveyed-free door band head)"
        );
        // No init-root consumer may name the slot — the whole static
        // allocation map lives in init/src, so a literal hit anywhere
        // means a collision.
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
        // The neighbors that justify the choice stand verbatim.
        let deleg = read_anchor(DELEGATION);
        for needle in [
            "const PM_CNODE_SLOT: u64 = 1059;",
            "const PM_TCB_SLOT: u64 = 1060;",
            "const PM_ANCHOR_BASE: u64 = 1061;",
        ] {
            assert!(deleg.contains(needle), "pm trio moved — {needle} gone");
        }
        let loader = read_anchor(LOADER);
        let bootcheck = loader
            .find("elf_name: \"bootcheck.elf\"")
            .expect("bootcheck spec gone");
        assert!(
            loader[bootcheck..bootcheck + 400].contains("cnode_slot: 944"),
            "bootcheck spec moved — the 1062 survey must be redone"
        );
        // The build path still stages through the slot.
        assert!(deleg.contains("retype_frame_4k_into(PM_PACK_SCRATCH_SLOT)"));
        assert!(deleg.contains("PM_PACK_SCRATCH_SLOT,\n            PM_CNODE_SLOT,"));
    }

    /// C-PM-1b — the pack build is a fatal-path call: gated result,
    /// loud abort print, sentinel withheld on failure. No `let _ =`.
    #[test]
    fn pack_build_failure_is_loud_and_fatal() {
        let deleg = read_anchor(DELEGATION);
        assert!(
            !deleg.contains("let _ = build_delegation_pack"),
            "pack build result swallowed again"
        );
        let build = deleg
            .find("if !build_delegation_pack(archive) {")
            .expect("pack build is not a gated call");
        assert!(
            deleg[build..].contains("FATAL: delegation pack undeliverable; pm unprovisioned"),
            "pack-build failure does not report on the debug channel"
        );
        // The sentinel mint is strictly after the build gate — a
        // failed build returns before the sentinel can land.
        let mint = deleg
            .find("CPTR_REGISTRY_ENDPOINT,\n        PM_CNODE_SLOT,\n        PM_REGISTRY_ENDPOINT_SLOT,")
            .expect("sentinel mint gone");
        assert!(build < mint, "sentinel mint must follow the pack build");
    }

    /// C-PM-2 — the sentinel is WRITE|GRANT: WRITE for pm's own sends,
    /// GRANT because the kernel gates copy AND mint on a grantable
    /// source. pm_loader's child mint still requests WRITE-only.
    #[test]
    fn sentinel_mint_carries_grant() {
        let deleg = read_anchor(DELEGATION);
        let mint = deleg
            .find("cnode_mint(\n        CPTR_REGISTRY_ENDPOINT,\n        PM_CNODE_SLOT,\n        PM_REGISTRY_ENDPOINT_SLOT,")
            .expect("sentinel mint gone");
        assert!(
            deleg[mint..].contains(
                "libveridian::types::CapRights::WRITE.0 | libveridian::types::CapRights::GRANT.0,"
            ),
            "sentinel is not WRITE|GRANT — least-privilege pair regressed"
        );
        // The child mint stays WRITE-requested (intersect gives the
        // child WRITE); pm's copy probe is unchanged.
        let loader = read_anchor(PM_LOADER);
        let child = loader
            .find("cnode_mint(\n            PM_REGISTRY_ENDPOINT_SLOT,")
            .expect("child registry mint gone");
        assert!(
            loader[child..].contains("DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE"),
            "badged child mint shape drifted"
        );
        let mount = read_anchor(PM_MOUNT);
        assert!(mount.contains("cnode_copy(PM_REGISTRY_ENDPOINT_SLOT, 0, PROBE_SLOT)"));
    }

    /// M-PM-1 — every mount failure arm is a loud halt: pm never
    /// serves unprovisioned. No `return;` survives inside mount().
    #[test]
    fn mount_failure_domain_is_fail_fast() {
        let mount = read_anchor(PM_MOUNT);
        let start = mount.find("fn mount()").expect("mount gone");
        let body = &mount[start..];
        for needle in [
            "FATAL: delegation sentinel absent; pm unprovisioned — halting",
            "FATAL: delegation pack absent after sentinel — halting",
            "FATAL: delegation pack header map failed — halting",
            "FATAL: delegation pack malformed — halting",
            "FATAL: delegation pack frame map failed — halting",
            "FATAL: delegation pack seed row unrecordable — halting", // Re-aim (door-3-l1): L-D3R-1 funnel-guard halt arm
        ] {
            assert!(body.contains(needle), "mount lost fatal arm `{needle}`");
        }
        assert!(
            !body.contains("return;"),
            "mount still has a silent early return"
        );
        assert!(
            body.matches("halt()").count() == 6, // Re-aim (door-3-l1): +1 — unrecordable seed row arm
            "mount must halt on all six failure arms"
        );
        // The door cannot outlive mount: serve() is the next call.
        let main = read_anchor(PM_MAIN);
        let m = main.find("pack::mount();").expect("mount call gone");
        let s = main.find("spawn_door::serve()").expect("serve call gone");
        assert!(m < s, "serve must run strictly after mount");
    }

    /// N-PM-1..4 — the docs match the code: whole-pack denial, pm's
    /// own spaces in the door header, the pack as the program source,
    /// the one-thread/no-reaper failure domain, and the
    /// shared-watermark untyped model.
    #[test]
    fn notes_documentation_matches_truth() {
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
        let main = read_anchor(PM_MAIN);
        assert!(
            main.contains("no reaper") && main.contains("registry-lookup refusal"),
            "pm's failure domain is undocumented at the entry point"
        );
    }

    /// Deliverables: this pin file is admitted (MODS + END decl), the
    /// ledger row is the last `| `-row, and the sidecar exists with
    /// the required fields.
    #[test]
    fn deliverables_present() {
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-domain-r1-corr |") || successor_admits(last),
            "pm-domain-r1-corr is not the ledger END row"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_pm_domain_r1;").count(),
            1,
            "r_pm_domain_r1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_pm_domain_r1;" || successor_admits(last_mod.trim()),
            "r_pm_domain_r1 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_pm_domain_r1"),
            "MODS missing r_pm_domain_r1"
        );
        assert!(
            successor_admits("| pm-domain-r1-corr |"),
            "ROWS missing | pm-domain-r1-corr |"
        );
    }
}
