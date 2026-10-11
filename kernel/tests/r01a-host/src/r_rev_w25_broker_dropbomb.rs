//! Lane `rev-w25-broker-dropbomb`: the hostile independent review
//! of the w25-broker-dropbomb merge 0592b932e ("merge
//! w25-broker-dropbomb (PR #713)", Merge: c44261d53 53a2b6c38; the
//! merge carries the lane delta -- lane tip 53a2b6c38 holding
//! LANE_HEAD 7ed8010fa -- plus integrator heal edits on ~40
//! sibling pin files; on the reviewed surface the merged
//! broker.rs is byte-identical to the lane tip: `git diff
//! 0592b932e^2..0592b932e` on broker.rs is EMPTY).
//! Review doc docs/tracku/reviews/w25-broker-dropbomb.md; sidecar
//! kernel/logs/solo-integration/rev-w25-broker-dropbomb.cmd.txt;
//! evidence kernel/logs/rev-w25-broker-dropbomb/.
//!
//! Re-derivations (all verified independently, none trusted):
//! this review's own census of `revoke_device`'s arm->commit span
//! (broker.rs:564-626, comments stripped) finds exactly FOUR
//! `return` sites -- find_index Err :569, Bound/Active gate :573,
//! generation mismatch :577, attachment_epoch checked_add
//! overflow :601 -- each carrying `session.bomb.defuse();` as the
//! immediate in-arm predecessor of its `return`, a fifth defuse
//! on the commit tail `session.bomb.defuse(); drop(session);
//! Ok(())`, ZERO `?` operators in stripped code, no mem::forget
//! (census-rederiv.txt). Exit-class sweep: no additional
//! fallible calls, no early `break`/`continue`, no destructuring
//! drop of the armed session; the only panic-capable ops are
//! `self.states[index]`/`self.attachment_epoch[index]`/
//! `self.issued_mmio[..]` indexing-and-slicing over
//! `[T; 512]`/`[T; 64]` arrays whose index provenance is the
//! find_index Ok arm (manifest position) and whose bounds are
//! structural invariants (count <= MAX_ISSUED_MMIO by
//! deliver_mmio's gate, the only incrementer) -- an OOB there is
//! a broken-invariant abort, not an error return, and
//! panic=abort makes unwind-drop moot. Disarm protocol:
//! session.rs untouched in the merge window (0-line diff);
//! defuse() is `self.armed = false` :33-35, Drop panics while
//! armed :38-43, transition() carries `bomb: self.bomb` :102.
//! Sibling consumers re-audited beyond the claimed three:
//! bind_driver's two Err arms return the armed session by value
//! (:469, :473 -- caller owns disarm) and Ok arms move it via
//! `session.transition(driver)` :470; activate_device +
//! activate_factory_device rebuild with `bomb: session.bomb,`
//! (:506, :545) and return `(e, session)` on driver failure;
//! release_provisioned has ZERO returns/`?` and an unconditional
//! tail defuse+drop; retire_session the same; bootstrap_devices
//! routes every armed session to a defuse door
//! (sibling-windows.txt). Disclosed residual mechanism-checked:
//! the epoch-overflow Err arm leaves `states[index]` flipped to
//! Revoked (state write :588 precedes epoch bump :598) -- benign
//! because the handle is consumed by value (no same-session
//! retry exists), Revoked is the ratified re-admission state in
//! provision_device's gate (`previous_state != Unprovisioned &&
//! != Revoked -> DeviceAlreadyProvisioned`, i.e. Revoked flows
//! to a fresh Provisioned + new generation + epoch bump), and
//! the stale issued_mmio entry is fail-CLOSED (deliver_mmio's
//! `owner == Some(id)` -> ResourceAlreadyDelivered refuses MMIO
//! for that device until a successful revoke prunes it) --
//! ordering is leak-free, unreachable (u64 epoch cycles), and
//! matches the pre-fix shape the doc discloses.
//!
//! Findings: F-BDB-REV-1 -- 0C/0M/0m/1n.
//!   F-1 (n) fix pin `fix_pu5_sibling_consumers_clean`
//!     (r_fix_w25_broker_dropbomb.rs:268-279) needles
//!     `bomb:session.bomb,` inside a window `pub fn
//!     bind_driver<` .. `/// F-11: revocation applies` that
//!     spans bind_driver + activate_device +
//!     activate_factory_device; the literal lands ONLY at :506
//!     and :545 (the activate fns' rebuild sites) while
//!     bind_driver's own body carries `Ok(session.transition
//!     (driver))` -- the bomb rides inside transition()
//!     (session.rs:102 `bomb: self.bomb`). The pin's comment and
//!     assert-message claim "the armed bomb MOVES through the
//!     bind transition" / "bind_driver no longer moves the armed
//!     bomb forward", i.e. they purport to pin bind_driver's own
//!     carry -- vacuous for that claim in both directions:
//!     bind_driver could drop the bomb (the window literal still
//!     fires on activate_*) and stay green; the activate fns
//!     could switch to `session.transition(..)` and go red while
//!     the real claim still holds. FIXED: the sibling pin proves
//!     bind_driver's own carry (a `session.transition` needle in
//!     a bind-scoped window, or the session.rs `bomb: self.bomb`
//!     carry), or re-binds the claim to the activate_*
//!     field-carry shape it actually measures. One expected-red
//!     `defect_*` pin asserts the healed shape.
//!
//! Own-pin count: 9 green re-derivation pins + 1 expected-red
//! defect pin (flips green only when corr heals F-1).

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_broker_dropbomb.rs";
    /// The merge under review (already landed on the integration
    /// line) and its parents: P1 = pre-merge integration tip,
    /// P2 = lane tip 53a2b6c38 (holding LANE_HEAD 7ed8010fa).
    const MERGE: &str = "0592b932e";
    const MERGE_P1: &str = "c44261d53";
    const MERGE_P2: &str = "53a2b6c38";
    const FIX_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs";
    const BROKER_RS: &str = "kernel/src/platform/broker/broker.rs";
    const SESSION_RS: &str = "kernel/src/platform/broker/session.rs";
    const MOD_RS: &str = "kernel/src/platform/broker/mod.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_BROKER_DROPBOMB.md";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/w25-broker-dropbomb.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-broker-dropbomb.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-broker-dropbomb.cmd.txt";
    const CENSUS: &str = "kernel/logs/rev-w25-broker-dropbomb/census-rederiv.txt";
    const SIBLINGS: &str = "kernel/logs/rev-w25-broker-dropbomb/sibling-windows.txt";
    const SCOPE_LOG: &str = "kernel/logs/rev-w25-broker-dropbomb/scope-diff.txt";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `code` with `//` line comments stripped (a needle scan
    /// must not trip on prose the author wrote).
    fn code_only(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Byte offset of `needle` in `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `(start, end)` line numbers of the window opening at the
    /// line carrying `open` .. the line before the line carrying
    /// `next` -- the sibling-window idiom.
    fn fn_window(text: &str, open: &str, next: &str) -> (usize, usize) {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        (start, end)
    }

    /// The raw (unstripped) text of the window.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let (start, end) = fn_window(text, open, next);
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The `revoke_device` body, raw (signature .. line before the
    /// next doc comment).
    fn revoke_raw() -> String {
        let src = read_anchor(BROKER_RS);
        window_text(&src, "pub fn revoke_device<", "/// F-11: abort path")
    }

    /// The `revoke_device` body as flat code (comments stripped).
    fn revoke_code() -> String {
        flat(&code_only(&revoke_raw()))
    }

    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn non_ascii(path: &str) -> usize {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        bytes.iter().filter(|b| !b.is_ascii()).count()
    }

    /// Merge identity + every committed surface this review's
    /// pins read is present: merge 0592b932e is two-parent
    /// (c44261d53 integration + 53a2b6c38 lane tip), the reviewed
    /// production/pin/doc/sidecar files exist, and none carries
    /// diff3 residue.
    #[test]
    fn merge_identity_and_records() {
        for f in [
            SELF_RS,
            FIX_RS,
            BROKER_RS,
            SESSION_RS,
            TRACKER,
            LIB_RS,
            GITIGNORE,
            LANE_DOC,
            AUDIT,
            FIX_SIDECAR,
            REVIEW_DOC,
            SIDECAR,
            CENSUS,
            SIBLINGS,
            SCOPE_LOG,
        ] {
            assert!(anchor_path(f).exists(), "missing committed surface: {f}");
        }
        let parents = git(&["rev-list", "--parents", "-n", "1", MERGE]);
        let fields: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(
            fields.len(),
            3,
            "merge {MERGE} is not two-parent: {parents}"
        );
        assert!(
            fields[1].starts_with(MERGE_P1),
            "P1 drifted: {}",
            fields[1]
        );
        assert!(fields[2].starts_with(MERGE_P2), "P2 drifted: {}", fields[2]);
        for f in [BROKER_RS, SESSION_RS, FIX_RS, LANE_DOC, AUDIT] {
            let text = read_anchor(f);
            for m in ["<<<<<<<", "=======", ">>>>>>>", "|||||||"] {
                assert!(
                    !text.lines().any(|l| l.starts_with(m)),
                    "diff3 residue {m} in {f}"
                );
            }
        }
    }

    /// This review's own exit census of the arm->commit span --
    /// derived here, not re-asserted from the fix lane's counts:
    /// exactly four `return` sites, each immediately preceded by
    /// `session.bomb.defuse();` inside its arm, a fifth defuse on
    /// the commit tail, zero `?` in stripped code, no
    /// mem::forget, `Ok(())` exactly once at the tail.
    #[test]
    fn arm_census_rederived() {
        let code = revoke_code();
        assert_eq!(
            code.matches("return").count(),
            4,
            "revoke_device return-count drifted"
        );
        assert_eq!(
            code.matches("session.bomb.defuse();return").count(),
            4,
            "an error arm no longer disarms before returning"
        );
        assert_eq!(
            code.matches("session.bomb.defuse()").count(),
            5,
            "defuse count drifted (4 error arms + 1 commit tail)"
        );
        assert!(
            !code.contains('?'),
            "a `?` re-entered the armed span -- a new early return the \
             fix did not disarm"
        );
        assert!(
            !code.contains("mem::forget"),
            "mem::forget bypassed the DropBomb contract"
        );
        assert!(
            code.contains("session.bomb.defuse();drop(session);Ok(())"),
            "commit tail changed"
        );
        assert_eq!(
            code.matches("Ok(())").count(),
            1,
            "a second Ok arm appeared"
        );
    }

    /// Each of the four error exits carries the disarm in-arm,
    /// unconditionally, before the return -- the verbatim arm
    /// shapes, plus the index/state/epoch surroundings that make
    /// the span's indexing provably in-bounds.
    #[test]
    fn every_error_exit_disarms_first() {
        let code = revoke_code();
        // (a) find_index Err arm -- the lookup failure door.
        assert!(
            code.contains(
                "letindex=matchself.find_index(session.id){Ok(index)=>index,\
                 Err(e)=>{session.bomb.defuse();returnErr(e);}};"
            ),
            "find_index arm lost its disarm-first shape"
        );
        // (b) Bound/Active lifecycle gate.
        assert!(
            code.contains(
                "ifself.states[index]!=DeviceLifecycle::Bound\
                 &&self.states[index]!=DeviceLifecycle::Active\
                 {session.bomb.defuse();returnErr(BrokerError::InvalidStateTransition);}"
            ),
            "lifecycle gate lost its disarm-first shape"
        );
        // (c) generation mismatch.
        assert!(
            code.contains(
                "ifsession.generation!=self.generations[index]\
                 {session.bomb.defuse();returnErr(BrokerError::ResourceGrantMismatch);}"
            ),
            "generation gate lost its disarm-first shape"
        );
        // (d) the epoch-overflow arm -- the door F-PU-5 was filed
        // on: checked_add(1) matched, Some(epoch) binds, None
        // disarms then returns.
        // Re-aim (corr-w25-platform): F-PLT-3 made the bump
        // fallible-first -- `next_epoch` binds before any field
        // commit; the `None` arm still disarms before returning.
        assert!(
            code.contains(
                "letnext_epoch=matchself.attachment_epoch[index]\
                 .checked_add(1){Some(epoch)=>epoch,\
                 None=>{session.bomb.defuse();returnErr(BrokerError::DeviceCapacityExceeded);}};"
            ),
            "epoch-overflow arm lost its disarm-first shape"
        );
        // Ordering inside every arm: `defuse();` precedes `return`
        // textually in each needle above; the sweep below proves
        // no defuse is followed by further use of `session` --
        // after each defuse the next token is `return`, and the
        // tail defuse's successor is `drop(session)` (consumption,
        // not use).
        let arm_positions: Vec<usize> = code
            .match_indices("session.bomb.defuse();")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(arm_positions.len(), 5);
        for (n, p) in arm_positions.iter().enumerate() {
            let after = &code[p + "session.bomb.defuse();".len()..];
            if n < 4 {
                assert!(
                    after.starts_with("return"),
                    "error-arm defuse #{n} is followed by further work, \
                     not the return"
                );
            } else {
                assert!(
                    after.starts_with("drop(session);Ok(())"),
                    "commit tail defuse no longer precedes drop+Ok"
                );
            }
        }
    }

    /// The DropBomb protocol itself is unchanged by the fix:
    /// session.rs's merge-window diff is empty, defuse() is the
    /// `armed = false` write, Drop still panics while armed, and
    /// transition() still carries `bomb: self.bomb` -- the pin
    /// that proves the bomb can only ever be disarmed or moved,
    /// never silently dropped.
    #[test]
    fn disarm_protocol_unchanged() {
        let src = read_anchor(SESSION_RS);
        let code = flat(&code_only(&src));
        assert!(
            code.contains("pub(super)fndefuse(&mutself){self.armed=false;}"),
            "DropBomb::defuse changed shape"
        );
        assert!(
            code.contains("ifself.armed{panic!("),
            "DropBomb::Drop no longer panics while armed"
        );
        assert!(
            code.contains("bomb:self.bomb,"),
            "transition() no longer carries the armed bomb forward"
        );
        assert!(
            code.contains("#[must_use=\"DriverSessionsmustbeexplicitlyrevokedviathebroker\"]"),
            "DriverSession lost its #[must_use] contract"
        );
        let diff = git(&["diff", &format!("{MERGE_P1}..{MERGE}"), "--", SESSION_RS]);
        assert!(
            diff.trim().is_empty(),
            "session.rs drifted inside the merge window"
        );
    }

    /// This review's own audit of every armed-session consumer --
    /// beyond the dispatch's claimed three: bind_driver's two Err
    /// arms return the session by value (caller owns disarm) and
    /// its Ok arm moves the bomb inside transition(); activate_
    /// pair return `(e, session)` on driver failure and rebuild
    /// with `bomb: session.bomb,` on success; release_provisioned
    /// and retire_session carry zero early exits and an
    /// unconditional tail defuse+drop; bootstrap_devices routes
    /// every armed session to a defuse door.
    #[test]
    fn sibling_consumers_independently_clean() {
        let src = read_anchor(BROKER_RS);
        // bind_driver's OWN body (window closed at
        // activate_device): both error arms return the armed
        // session by value; the Ok arm moves it via transition.
        let bind = window_text(&src, "pub fn bind_driver<", "pub fn activate_device<");
        let bindc = flat(&code_only(&bind));
        assert!(
            bindc.contains("Err(e)=>returnErr((e,session))"),
            "bind_driver no longer returns the session on lookup Err"
        );
        assert!(
            bindc.contains("Err((BrokerError::InvalidStateTransition,session))"),
            "bind_driver's Provisioned gate no longer returns the session"
        );
        assert!(
            bindc.contains("Ok(session.transition(driver))"),
            "bind_driver's Ok arm no longer moves the session via transition"
        );
        assert_eq!(
            bindc.matches("session.bomb.defuse()").count(),
            0,
            "bind_driver defuses a session it must move or return"
        );
        // activate pair: rebuild carries the field on driver-Ok,
        // error tuple returns it live on driver-Err.
        let act = window_text(
            &src,
            "pub fn activate_device<",
            "/// F-11: revocation applies",
        );
        let actc = flat(&code_only(&act));
        assert_eq!(
            actc.matches("bomb:session.bomb,").count(),
            2,
            "activate pair no longer carries the armed bomb forward"
        );
        assert_eq!(
            actc.matches("Err((e,session))").count(),
            4,
            "activate pair no longer returns the session on Err"
        );
        assert_eq!(
            actc.matches("Err((BrokerError::InvalidStateTransition,session))")
                .count(),
            2,
            "activate pair's Bound gate no longer returns the session"
        );
        // release_provisioned: find_index miss -> not in states
        // => not armed (only pushed sessions arm); armed path ->
        // unconditional tail defuse+drop; ZERO returns/?.
        let rel = window_text(
            &src,
            "pub fn release_provisioned<",
            "/// F-11: consume a session",
        );
        let relcode = code_only(&rel);
        let relc = flat(&relcode);
        assert!(
            relc.contains("ifletOk(index)=self.find_index(session.id)"),
            "release_provisioned no longer if-let-shapes the lookup"
        );
        assert!(
            relc.contains("session.bomb.defuse();drop(session);"),
            "release_provisioned lost its unconditional defuse"
        );
        assert_eq!(relc.matches("return").count(), 0);
        assert!(!relcode.contains('?'));
        // retire_session: unconditional defuse+drop, zero exits.
        let ret = window_text(&src, "fn retire_session<", "pub fn bootstrap_devices<");
        let retc = flat(&code_only(&ret));
        assert_eq!(
            retc.matches("session.bomb.defuse();drop(session);").count(),
            1,
            "retire_session lost its unconditional defuse+drop"
        );
        assert_eq!(retc.matches("return").count(), 0);
        // bootstrap_devices: every session it arms is routed to
        // a defuse door (bind Err -> release_provisioned,
        // instantiate Err -> release_provisioned, activate Err ->
        // retire_session; Ok sessions park in `results`). The
        // capacity `return` fires BEFORE any session exists in
        // that iteration, and is itself unreachable: the manifest
        // is DeviceTree<512> so `i` can never reach
        // `results.len()` (512) -- defensive, not a real exit.
        let boot = &src[pos(&src, "pub fn bootstrap_devices<")..];
        let bootc = flat(&code_only(boot));
        let cap_ret = pos(
            &bootc,
            "ifi>=results.len(){returnErr(BrokerError::DeviceCapacityExceeded);}",
        );
        let first_prov = pos(&bootc, "self.provision_device::<MAX_RANGES>(");
        assert!(
            cap_ret < first_prov,
            "bootstrap capacity return no longer precedes session creation"
        );
        for door in [
            "self.bind_driver(prov_session,factory)",
            "self.activate_factory_device(bound_session)",
            "self.release_provisioned(prov_session)",
            "self.retire_session(bound_session)",
        ] {
            assert!(
                bootc.contains(door),
                "bootstrap_devices lost the {door} door"
            );
        }
        assert!(
            flat(&code_only(&read_anchor(MOD_RS)))
                .contains("pubtypePlatformManifest=DeviceTree<512>;"),
            "manifest bound drifted -- the 512-sized results array is\n             what makes bootstrap's capacity return unreachable"
        );
    }

    /// The disclosed residual mechanism-checked, not taken on
    /// faith: the epoch-overflow Err arm leaves `states[index]`
    /// at Revoked, but (i) the handle is consumed by value -- no
    /// same-session retry can observe it; (ii) provision_device
    /// explicitly admits Revoked -> Provisioned (the
    /// DeviceAlreadyProvisioned gate rejects everything EXCEPT
    /// Unprovisioned and Revoked), bumps the epoch, and writes a
    /// fresh generation -- so a subsequent provision cleanly
    /// supersedes the flipped state; (iii) the stale issued_mmio
    /// entry is fail-CLOSED: deliver_mmio's owner check refuses
    /// re-delivery of that device's MMIO until a successful
    /// revoke prunes it -- stuck, never leaked. The ordering is
    /// the pre-fix shape the lane doc discloses.
    #[test]
    fn residual_mechanism_verified() {
        let src = read_anchor(BROKER_RS);
        let code = revoke_code();
        // (i) consume-by-value: the signature takes `session:
        // DriverSession` (no borrow) and the tail drops it.
        assert!(
            code.contains("session:DriverSession<"),
            "revoke_device no longer consumes the session by value"
        );
        // Ordering premise: the Revoked write precedes the epoch
        // arm inside the span (the disclosed ordering).
        // Re-aim (corr-w25-platform): F-PLT-3 computes `next_epoch`
        // before any field commit -- the epoch *commit* the residual
        // orders against is the post-write `=next_epoch` store.
        let state_write = pos(&code, "self.states[index]=DeviceLifecycle::Revoked;");
        let epoch_arm = pos(&code, "self.attachment_epoch[index]=next_epoch;");
        assert!(
            state_write < epoch_arm,
            "ordering drifted: the state write no longer precedes the \
             epoch bump the residual describes"
        );
        // (ii) provision_device admits Revoked: the over-state
        // gate rejects everything but Unprovisioned/Revoked.
        let prov = window_text(
            &src,
            "pub fn provision_device<",
            "pub fn deliver_dma_domain<",
        );
        let provc = flat(&code_only(&prov));
        assert!(
            provc.contains(
                "ifprevious_state!=DeviceLifecycle::Unprovisioned\
                 &&previous_state!=DeviceLifecycle::Revoked"
            ),
            "provision_device no longer admits Revoked -> Provisioned"
        );
        assert!(
            provc.contains("DeviceAlreadyProvisioned"),
            "provision gate lost its reject arm"
        );
        assert!(
            provc.contains("self.attachment_epoch[index]=next_epoch;"),
            "re-provision no longer bumps the epoch (stale-token guard)"
        );
        assert!(
            provc.contains("self.states[index]=DeviceLifecycle::Provisioned;"),
            "re-provision no longer flips the state back to Provisioned"
        );
        // (iii) stale issued_mmio is fail-closed: deliver_mmio
        // refuses a device whose entry is already Some(id).
        let del = window_text(&src, "pub fn deliver_mmio(", "pub fn deliver_irq(");
        let delc = flat(&code_only(&del));
        assert!(
            delc.contains("ifowner==Some(id){returnErr(BrokerError::ResourceAlreadyDelivered);}"),
            "deliver_mmio lost its fail-closed duplicate gate"
        );
    }

    /// The merge is faithful and scoped: merge^2..merge on
    /// broker.rs is EMPTY (merged file == lane-tip file), the
    /// merge-window kernel/src delta is exactly [broker.rs]
    /// (session.rs untouched -- verified in
    /// `disarm_protocol_unchanged`), and nothing has healed the
    /// reviewed files since the merge.
    #[test]
    fn scope_merge_fidelity() {
        let diff = git(&[
            "diff",
            "--name-only",
            &format!("{MERGE_P1}..{MERGE}"),
            "--",
            "kernel/src",
        ]);
        assert_eq!(
            diff.trim(),
            "kernel/src/platform/broker/broker.rs",
            "merge touched kernel/src outside the declared surface"
        );
        let lane_vs_merge = git(&["diff", &format!("{MERGE}^2..{MERGE}"), "--", BROKER_RS]);
        assert!(
            lane_vs_merge.trim().is_empty(),
            "merged broker.rs diverges from the lane tip file"
        );
    }

    /// The fix lane's own pins are non-vacuous: the census pin's
    /// counts are asserted as literals (a reintroduced `?` or a
    /// dropped defuse trips them), the spliced drive compiles the
    /// verbatim fn text into a stub harness and exercises all
    /// five arms with a DEFUSES counter, and the harness panics
    /// if an armed session escapes (armed drop => panic in the
    /// stub Drop -- the drive cannot pass while a disarm is
    /// missing).
    #[test]
    fn fix_pins_nonvacuous() {
        let src = read_anchor(FIX_RS);
        let code = code_only(&src);
        let flatc = flat(&code);
        // The census pin carries the literal counts.
        assert!(code.contains("fn fix_pu5_every_early_return_disarms()"));
        assert!(
            code.contains("matches(\"return\").count(),"),
            "the census pin no longer counts returns"
        );
        assert!(
            code.contains("!code.contains('?')"),
            "the census pin no longer bans a reintroduced `?`"
        );
        // The splice drive: verbatim fn text pushed into the
        // harness, five scenario marks, DEFUSES counter, and an
        // armed-drop panic in the stub.
        assert!(code.contains("fn revoke_drive()"));
        assert!(
            code.contains("s.push_str(fntext)"),
            "the harness no longer compiles the verbatim fn text"
        );
        assert!(code.contains("static DEFUSES") && code.contains("fn defuses("));
        for mark in [
            "a:find_index_err",
            "b:state_gate",
            "c:gen_mismatch",
            "d:epoch_overflow",
            "e:revoke_ok",
        ] {
            assert!(code.contains(mark), "splice drive lost the {mark} scenario");
        }
        assert!(
            code.contains("panic!") && flatc.contains("armed"),
            "the stub Drop no longer panics on an armed drop"
        );
        // The verbatim fn text is spliced into a compiled
        // harness -- the rustc drive is the arity proof.
        assert!(
            code.contains("harness_source(&fntext)") && code.contains("Command::new(\"rustc\")"),
            "the splice no longer compiles the verbatim fn text"
        );
        // Splice actually ran: the drive asserts the emitted
        // marks + the defuse tally.
        assert!(code.contains("fn fix_pu5_spliced_revoke_drives()"));
        assert!(
            code.contains("ALL_DROPBOMB_ARMS_DISARMED"),
            "the drive no longer asserts every arm disarms"
        );
    }

    /// Records contract: TRACK-U carries both rows (impl + this
    /// review's), lib.rs admits this module in the shared MODS
    /// table + the ledger ROWS table + the END decl, .gitignore
    /// carries the evidence negations, and every authored surface
    /// is US-ASCII.
    #[test]
    fn bookkeeping_and_ascii() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-broker-dropbomb |"),
            "TRACK-U lost the fix row"
        );
        assert!(
            tracker.contains("| w25-broker-dropbomb-rev |"),
            "TRACK-U missing this lane's rev row"
        );
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_w25_broker_dropbomb;"),
            "lib.rs MODS does not admit this module"
        );
        assert!(
            successor_admits("| w25-broker-dropbomb-rev |"),
            "lib.rs ROWS does not admit this lane's row"
        );
        assert!(
            lib.contains("pub mod r_rev_w25_broker_dropbomb;"),
            "lib.rs END decl missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-broker-dropbomb/**/*.log",
            "!kernel/logs/rev-w25-broker-dropbomb/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-broker-dropbomb.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for f in [SELF_RS, REVIEW_DOC, SIDECAR, CENSUS, SIBLINGS, SCOPE_LOG] {
            assert_eq!(non_ascii(f), 0, "{f} carries non-ASCII bytes");
        }
    }

    /// F-BDB-REV-1 (n): fix pin `fix_pu5_sibling_consumers_clean`
    /// needles `bomb:session.bomb,` inside a window `pub fn
    /// bind_driver<` .. `/// F-11: revocation applies` that spans
    /// bind_driver + activate_device + activate_factory_device.
    /// The literal lands ONLY in the activate fns (:506, :545) --
    /// bind_driver's own body carries `Ok(session.transition
    /// (driver))` and the bomb rides inside `transition()`
    /// (session.rs:102 `bomb: self.bomb`). The assert claims to
    /// pin "bind_driver moves the armed bomb forward" but
    /// measures the activate family's field-carry instead --
    /// vacuous for the stated claim in both directions
    /// (bind_driver can drop the bomb while green; the activate
    /// fns can switch to `session.transition(..)` while red).
    /// FIXED: the sibling pin proves bind_driver's own carry (a
    /// `session.transition` needle in a bind-scoped window, or
    /// the session.rs `bomb: self.bomb` carry), or re-binds the
    /// claim to the activate_* shape it measures (a window
    /// re-anchored to activate, or an honest activate-named
    /// assert).
    #[test]
    fn defect_n_w25bdb_rev1_bind_window_overclaim() {
        // Premise (today's text): bind_driver's own body carries
        // NO `bomb:session.bomb,` field literal -- the pin's
        // needle lands entirely in the activate fns.
        let src = read_anchor(BROKER_RS);
        let bind_own = window_text(&src, "pub fn bind_driver<", "pub fn activate_device<");
        assert!(
            !flat(&code_only(&bind_own)).contains("bomb:session.bomb,"),
            "premise drifted: bind_driver now carries the literal"
        );
        // FIXED state: inside fix_pu5_sibling_consumers_clean's
        // own body the bind carry is proved at its own site --
        // a `session.transition` needle, a `bomb:self.bomb`
        // (session.rs carry) needle, or a re-aim that honestly
        // names the activate fns it measures.
        let fix = read_anchor(FIX_RS);
        let fnc = code_only(&window_text(
            &fix,
            "fn fix_pu5_sibling_consumers_clean()",
            "fn fix_pu5_disarm_protocol_unchanged()",
        ));
        assert!(
            fnc.contains("session.transition")
                || fnc.contains("bomb:self.bomb")
                || fnc.contains("activate"),
            "F-BDB-REV-1 unhealed: fix_pu5_sibling_consumers_clean still \
             needles `bomb:session.bomb,` in a bind_driver-named window \
             where the literal lands only in activate_* (broker.rs:506, \
             :545) -- bind_driver's own carry is `Ok(session.transition\
             (driver))` (session.rs:102 `bomb: self.bomb`)"
        );
    }
}
