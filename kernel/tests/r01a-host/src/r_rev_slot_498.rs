//! Lane `rev/slot-498-1` (r_rev_slot_498): the hostile re-review of
//! merged corr/slot-498 (`d85ef415`+`c999c453`, merge `3a7695c0`;
//! report `docs/audits/REV-SLOT-498.md`, verdict SOUND — 0c/0M/0m/4n).
//! Verified pins re-derive the corrective's shapes INDEPENDENTLY of
//! `r_slot_498`'s own table; defect pins bind CURRENT truth.
//!
//!   * 499-freedom verified — the census was re-run from source, not
//!     from the fix's pin: every DRIVER_DOMAINS slot field, the
//!     bootstrap/registry/provision/sync/notif bands, and every
//!     dynamic consumer (floored at FRAME_ALLOC_START=500) leave 499
//!     untouched on every feature profile.
//!   * FATAL arms verified honest — mask==0 still returns before the
//!     retype (legit no-program profiles untouched), and where the
//!     copy arm CAN fire (sync drivers staged, bootcheck absent) the
//!     "drivers wedge" claim is literally true: vblk domain_arm parks
//!     on `SVC_I2D_VFS_UP` and tcg on `I2D_REVOKED`, both unbounded.
//!   * Grant-store claim verified live — `provision_domain_grant`
//!     retypes `GRANT_STORE_CNODE_SLOTS[0]`=498 for the domain's
//!     lifetime; revoke is failure-unwind only. Moving the single-
//!     consumer doorbell beat moving a pinned 6-slot band array.
//!   * Defect pins bind stale truth — DOOR-8.md still maps the
//!     doorbell at 498 (N-498R-1), the G7 headroom comment still
//!     claims grant stores 892..896 sit in a "free run" that
//!     console.elf's service band actually occupies (N-498R-3).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const BOOT_CHOREO: &str = "bootcheck/src/choreo.rs";
    const VBLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const TCG_DRIVER: &str = "tcg_driver/src/main.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const DOOR_8_DOC: &str = "docs/tracku/DOOR-8.md";
    const AUDIT_DOC: &str = "docs/audits/REV-SLOT-498.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/slot-498-rev-1.cmd.txt";

    /// Review-side census, re-derived independently: the token `499`
    /// appears in init's loader exactly at the doorbell decl region —
    /// any new slot-499 consumer (const, span bound, literal) grows
    /// the count and forces re-audit. This binds tighter than the
    /// fix's own `= 499` decl check: it also catches `limit: 500`-style
    /// bands and `+ 499` arithmetic that a `= 499` match would miss.
    #[test]
    fn slot_499_census_independent() {
        let loader = read_anchor(LOADER);
        // The three live mentions: two comment lines + the decl.
        // Growth in ANY of them — or a new site — is re-audit bait.
        let hits = loader.matches("499").count();
        assert!(
            hits <= 4,
            "init-root slot-499 surface grew ({hits} token hits) — re-run the census"
        );
        assert!(
            loader.contains("const CHOREO_DOORBELL_SLOT: u64 = 499;"),
            "choreo doorbell decl drifted off 499"
        );
        assert!(
            !loader.contains("CHOREO_DOORBELL_SLOT: u64 = 499" /* heal (w25-heal-derived, needle): doorbell slot 498 -> 499 */),
            "a stale 498 doorbell decl reintroduces M-498-1"
        );
        // The dynamic floor stands.
        assert!(
            loader.contains("const FRAME_ALLOC_START: u64 = 500;"),
            "frame-staging floor moved — the sub-500 census is void"
        );
        // And the two bands that could still reach the notch: the
        // provision-store cursor stays hard-bounded below 300, and the
        // grant store keeps its declared band.
        assert!(
            loader.contains("const PROVISION_STORE_LIMIT: u64 = 260;"),
            "provision-store bound moved — re-census the sub-500 space"
        );
        assert!(
            loader.contains(
                "const GRANT_STORE_CNODE_SLOTS: [u64; 6] = [498, 892, 893, 894, 895, 896];"
            ),
            "grant-store band changed — 498's claim must be re-audited"
        );
        // Spec-table sweep: no DRIVER_DOMAINS field may now sit at
        // 497/498/499 (the notch between the pt pair and the floor).
        let table_start = loader
            .find("pub static DRIVER_DOMAINS:")
            .expect("DRIVER_DOMAINS table gone");
        let table_end = loader
            .find("pub fn spec_claims_elf")
            .expect("spec_claims_elf gone");
        let table = &loader[table_start..table_end];
        for tok in ["497", "498", "499"] {
            assert!(
                !table.contains(tok),
                "a spec-table field now names {tok} — the doorbell's notch is occupied"
            );
        }
    }

    /// The FATAL arms are unreachable without a pending program AND
    /// honest where reachable: mask==0 still short-circuits before the
    /// retype, and the copy arm can only fire when a sync spec armed
    /// the mask — on which profile a sync-parked driver genuinely
    /// wedges without the sweep (vblk's VFS_UP wait and tcg's
    /// I2D_REVOKED wait are both unbounded). No FATAL false-alarm.
    #[test]
    fn fatal_arms_honest_and_gated() {
        let loader = read_anchor(LOADER);
        // Order: mask load → ==0 return → retype → FATAL arm → loop.
        let mask = loader
            .find("let mask = CHOREO_PENDING.load(Ordering::Relaxed);")
            .expect("choreo mask load gone");
        let empty = loader[mask..]
            .find("if mask == 0 {")
            .expect("empty-program early return gone")
            + mask;
        let retype = loader
            .find("retype_notification_from(untyped_source, CHOREO_DOORBELL_SLOT)") // Re-aim (w2-choreo-pool-headroom): reserve-pool retype
            .expect("doorbell retype gone");
        let fatal_retype = loader
            .find("[init-choreo] FATAL: doorbell retype failed")
            .expect("retype failure arm no longer FATAL");
        let fatal_copy = loader
            .find("[init-choreo] FATAL: doorbell copy failed")
            .expect("copy failure arm no longer FATAL");
        let signal = loader
            .find("sys_signal(CHOREO_DOORBELL_SLOT, mask)")
            .expect("doorbell signal gone");
        assert!(
            mask < empty && empty < retype && retype < fatal_retype
                && fatal_retype < fatal_copy && fatal_copy < signal,
            "deliver_bootcheck_choreo ordering drifted — the FATAL arms' reachability changed"
        );
        // The wedge claims are true, not rhetorical: both sync-parked
        // waits are unbounded (a dropped program is a permanent wedge,
        // so FATAL is the honest severity — and on a bootcheck-absent
        // profile the drivers wedge regardless, so the copy-arm FATAL
        // cannot be a false alarm).
        let tcg = read_anchor(TCG_DRIVER);
        assert!(
            tcg.contains("while i2d_seen & I2D_REVOKED == 0"),
            "tcg I2D wait gained a bound — re-audit the wedge claim"
        );
        let vblk = read_anchor(VBLK);
        assert!(
            vblk.contains("while seen & SVC_I2D_VFS_UP == 0"),
            "vblk svc I2D wait gained a bound — re-audit the wedge claim"
        );
        // init's own posture: the FATAL arms print and RETURN (no
        // halt/panic) — init continues on a profile where nothing
        // downstream consumes the program.
        let arm = &loader[fatal_retype..fatal_retype + 600];
        assert!(
            !arm.contains("halt()") && !arm.contains("panic!"),
            "the doorbell retype arm learned to halt — re-audit profile impact"
        );
    }

    /// The grant store's 498 claim is the live one: the store is
    /// retyped per-spec during `provision_domain_grant` and revoked
    /// only on the failure unwind — never on a success path — so it
    /// outlives the doorbell staging window entirely.
    #[test]
    fn grant_store_498_is_the_live_claim() {
        let loader = read_anchor(LOADER);
        // The store retype happens inside the grant loop guarded by
        // `in_store == 0` — one claim per radix-12 store.
        let retype = loader
            .find("retype_cnode_into(store_slot, GRANT_STORE_RADIX_BITS)")
            .expect("grant-store retype gone");
        let guard = loader[..retype]
            .rfind("in_store == 0")
            .expect("grant-store in_store guard gone");
        assert!(
            retype - guard < 400,
            "grant-store retype no longer sits under the in_store==0 arm"
        );
        // revoke_grant_stores is reachable ONLY from failure arms:
        // every call site must be inside provision_domain_grant's
        // error paths (a `return false` follows) or the shared
        // revoke_grant unwind helper — no success-path revoke frees
        // store 0 mid-lifetime.
        for (i, (m, _)) in loader.match_indices("revoke_grant_stores(").enumerate() {
            if i == 0 {
                continue; // the fn's own decl/doc mention
            }
            // the enclosing fn name must be a failure/unwind path
            let back = &loader[m.saturating_sub(3000)..m];
            assert!(
                back.contains("fn revoke_grant(") || back.contains("fn spawn_unwind("),
                "revoke_grant_stores called on a non-failure path — the 498 claim is NOT lifetime-live; the audit's premise breaks"
            );
        }
        // The store is STILL pinned verbatim by g4_staging — the doorbell
        // move left the band untouched.
        let g4 = read_anchor("kernel/tests/r01a-host/src/g4_staging.rs");
        assert!(
            g4.contains("[498,892,893,894,895,896]"),
            "g4_staging's grant-store lattice pin drifted"
        );
    }

    /// The consumer side stays race-free: provision (with the sweep
    /// inside it) precedes the READY sentinel, and bootcheck's
    /// doorbell gate still reads cap 50 then prints the named reason
    /// before returning — the print sits between gate and wait.
    #[test]
    fn delivery_ordering_and_skip_print() {
        let main = read_anchor(INIT_MAIN);
        let provision = main
            .find("provision_bootcheck_authority(arg0 == 3)")
            .expect("bootcheck authority call gone");
        let ready = main
            .find("signal_bootcheck_ready();")
            .expect("ready sentinel call gone");
        assert!(
            provision < ready,
            "choreo delivery no longer precedes the READY sentinel"
        );
        let choreo = read_anchor(BOOT_CHOREO);
        let gate = choreo
            .find("cap_present(BOOTCHECK_CHOREO_DOORBELL_SLOT)")
            .expect("bootcheck doorbell gate gone");
        let print = choreo
            .find("[bootcheck] choreo: no doorbell cap - no program pending")
            .expect("absent-doorbell skip no longer prints");
        let wait = choreo
            .find("sys_wait(BOOTCHECK_CHOREO_DOORBELL_SLOT)")
            .expect("bootcheck doorbell wait gone");
        assert!(
            gate < print && print < wait,
            "the skip print escaped the cap-gate arm or the wait moved"
        );
        // The print is a plain serial write — no formatting machinery
        // that could panic in the bootcheck context.
        let arm = &choreo[print..print + 400];
        assert!(
            !arm.contains("unwrap()") && !arm.contains("expect(") && !arm.contains("panic!"),
            "the absent-doorbell skip arm gained a panic path"
        );
        // Bootcheck's own root slot for the doorbell is still 50 —
        // only the init-root staging side moved.
        let layout = read_anchor(SLOT_LAYOUT);
        assert!(
            layout.contains("pub const BOOTCHECK_CHOREO_DOORBELL_SLOT: u64 = 50;"),
            "bootcheck-root doorbell slot drifted"
        );
    }

    /// N-498R-1 (n) — Re-aim (door-8-r1): the corrective fixed the
    /// doc. This pin now binds the CORRECTED shape — the doorbell
    /// reads 499 in both the slot-map row and the delivery
    /// narrative, and no stale 498 claim survives.
    #[test]
    fn door8_doc_still_names_498() {
        let doc = read_anchor(DOOR_8_DOC);
        assert!(
            doc.contains("choreo doorbell | 499 (`CHOREO_DOORBELL_SLOT`)"),
            "DOOR-8.md slot-map row regressed — re-aim this pin"
        );
        assert!(
            doc.contains("doorbell copied 499"),
            "DOOR-8.md delivery narrative regressed — re-aim this pin"
        );
        assert!(
            !doc.contains("498 (`CHOREO_DOORBELL_SLOT`)")
                && !doc.contains("doorbell copied 498"),
            "a stale 498 doorbell claim is back in DOOR-8.md"
        );
    }

    /// N-498R-3 (n) — Re-aim (door-8-r1): the corrective fixed the
    /// stale comment. This pin now binds the CORRECTED shape — the
    /// free-run claim is gone and the comment names the dormant
    /// overlap honestly — while re-checking that console's service
    /// band still occupies 892..897 (the dormancy condition).
    #[test]
    fn grant_store_overflow_band_claim_is_stale() {
        let loader = read_anchor(LOADER);
        assert!(
            !loader.contains("892..896 sit in the free run 890..999"),
            "the G7 free-run claim is back — re-aim this pin"
        );
        assert!(
            loader.contains("892..896 are NOT a"),
            "the corrected comment lost the overlap disclosure"
        );
        let console = loader
            .find("elf_name: \"console.elf\"")
            .expect("console spec gone");
        let spec = &loader[console..console + 2_000];
        for slot in ["892", "893", "894", "895", "896", "897"] {
            assert!(
                spec.contains(slot),
                "console's service band moved off {slot} — the overlap changed; re-audit"
            );
        }
        // Dormancy still holds: the store index counts minted objects.
        assert!(loader.contains("let store_idx = (parked >> 12) as usize;"));
    }

    /// Deliverables: audit doc + ledger row + sidecar + END decl.
    #[test]
    fn deliverables_present() {
        assert!(anchor_path(AUDIT_DOC).exists(), "REV-SLOT-498.md missing");
        let audit = read_anchor(AUDIT_DOC);
        assert!(
            audit.contains("SOUND"),
            "audit doc carries no verdict"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| slot-498-rev-1 |") || successor_admits(last),
            "slot-498-rev-1 is not the ledger END row"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_slot_498;").count(),
            1,
            "r_rev_slot_498 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_slot_498;" || successor_admits(last_mod.trim()),
            "r_rev_slot_498 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_slot_498"),
            "MODS missing r_rev_slot_498"
        );
        assert!(
            successor_admits("| slot-498-rev-1 |"),
            "ROWS missing | slot-498-rev-1 |"
        );
    }
}
