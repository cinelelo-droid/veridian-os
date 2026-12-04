//! FIX leg -- lane `fix-w25-irq-kick-wedge` (branched off
//! `origin/wave1/integration` tip `d866f50de`): the w22
//! virtio-console carrier's guest stalled before its first
//! marks at merged tip. Bisection (w25-sched-affinity lane,
//! disclosed in its PR #596) isolated the wedge to the two
//! F-IRQ-7 designation `vcpu_kick` calls the
//! w25-irq-delivery-fixes merge `3ae9b7d35` introduced;
//! neutering either alone re-opens the stall, so both are
//! load-bearing and neither is redundant.
//!
//! Root cause -- two layers, both in this tree:
//!  LAYER-1 (kick-storm): `VcpuObject::run`'s kick consume
//!      latched `inject_dest` -> NONE and early-returned
//!      `Ok(VmExit::Kick)` unconditionally -- before the
//!      backend reached its `staged_inject`/`pending_vector`
//!      consume. Every designate-kick landed ahead of an
//!      inject commit, so each Kick exit re-entered the
//!      leg's drain, whose re-kick (refused commits
//!      included) re-latched `kick_pending`: the guest
//!      starved in a Kick-exit storm with its vector
//!      permanently staged. The `kick_pending` latch is
//!      arm-side bookkeeping that `interrupt_projection.py`'s
//!      `door_bound::kick` deliberately does not model (the
//!      wedge lives in `VcpuObject::run` entry code outside
//!      the extracted surface -- no model byte changes).
//!      FIX: the consume is now conditional -- with a
//!      delivery staged (`staged_inject` head, a
//!      `staged_inject_tail` element, or a Vm-level
//!      `pending_vector`) the entry falls through into the
//!      backend whose own consume drains the vector;
//!      `Kick` still reports when nothing is staged (the
//!      naked-wake kick the w9 sampler consumes, row-76
//!      semantics verbatim).
//!  LAYER-2 (resident park starvation): a deferred
//!      `staged_inject`/`staged_inject_tail` resident (the
//!      LVTT tick demoted behind a #PF exception storm)
//!      sits vCPU-local, and the leg's park loop has no
//!      latch source that names a vCPU-resident vector --
//!      the guest parked in `hlt` waiting for the tick the
//!      tail already holds. FIX: `VmExit::HaltResident` --
//!      a `Halt` reported while a resident still waits
//!      encodes onto the same `VCPU_RUN_EXIT_HALT` kind
//!      with p0=1 (the `VmExit::Eoi` precedent: same kind,
//!      payload in a formerly-zero slot -- frozen-surface
//!      safe); the leg's `p0 != 0` arm sets
//!      `w15_inj_in_flight`/`w15_resume_pending` and
//!      resumes into the next entry's halted-path consume
//!      (`last_exit_hlt` latches on the pre-transform
//!      `Halt`, so the resume's consume delivers the
//!      resident verbatim).
//!
//! F-IRQ-7 recipient-isolation stands verbatim: the
//! designation store in `vcpu_kick`, both designation call
//! sites, `inject_dest`/`pending_dest`, and every consume
//! arm's leave/re-latch rule are unchanged; this lane
//! touches ZERO of it.
//!
//! Evidence (`kernel/logs/irq-kick-wedge/`): wedged tip
//! carrier (no marks, Kick storm), nokick1/nokick2 bisect
//! legs, and the post-fix carrier
//! `carrier-fixed4-persona.log` with all 18 `w25sa` marks,
//! `w25sa done: ... all=1`, `w4 run done`, the `8192
//! kernel exits` post-userspace bound, and the
//! `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`
//! terminal marker.
//!
//! kernel/src grant: vm.rs ONLY (the consume-through gate +
//! `HaltResident` variant/encode/transform). The leg
//! resume arm is test-domain vmm_smoke. Lane doc
//! `docs/tracku/W25_IRQ_KICK_WEDGE_FIX.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-irq-kick-wedge.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_irq_kick_wedge.rs";
    /// The lane's own content head -- pins diff the
    /// literal lane window `d866f50de..LANE_HEAD`, never a
    /// moving HEAD or a merge-base.
    const LANE_HEAD: &str = "5a68c6075";
    const BASE: &str = "d866f50de";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PROJECTION: &str = "docs/verification/interrupt_projection.py";
    const EXT_PIN: &str = "kernel/tests/r01a-host/src/r_ext_interrupt_correctness.rs";
    const SIBLING_PIN: &str = "kernel/tests/r01a-host/src/r_w25_irq_delivery_fixes.rs";
    const LANE_DOC: &str = "docs/tracku/W25_IRQ_KICK_WEDGE_FIX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-irq-kick-wedge.cmd.txt";
    const CARRIER_FIXED: &str = "kernel/logs/irq-kick-wedge/carrier-fixed4-persona.log";
    const CARRIER_WEDGED: &str = "kernel/logs/irq-kick-wedge/carrier-tip-wedged.host-smp1-m768.log";
    const BISECT_NOKICK1: &str = "kernel/logs/irq-kick-wedge/carrier-bisect-nokick1.log";
    const BISECT_NOKICK2: &str = "kernel/logs/irq-kick-wedge/carrier-bisect-nokick2.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MARK: &str = "irq-kick-wedge";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The production-executed projection output, re-executed
    /// on this tree (the ext pin's own invocation shape; a
    /// distinct `--out` dir keeps the derivations independent).
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/fix-w25-irq-kick-wedge-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--harness")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .unwrap();
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(
                output.status.success(),
                "production projection failed: {stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            stdout
        })
    }

    // === LAYER-1 fix machinery: the kick consume reaches the
    //        backend when a delivery is staged; the naked-wake
    //        `Kick` report survives verbatim.

    /// Re-derived from `kernel/src/vm.rs`: inside
    /// `VcpuObject::run` the `kick_pending` consume still
    /// clears `inject_dest` (the designation latch is drained,
    /// not deleted), then `delivery_staged` gates the early
    /// `Kick` return on all three resident surfaces -- the
    /// vCPU `staged_inject` head, the `staged_inject_tail`
    /// queue, and the Vm-level `irq_injection.pending_vector`.
    /// The gate appears at BOTH consume sites (the generic
    /// consume and the `guest-apic-bus` ModelOnly arm), and
    /// `return Ok(VmExit::Kick)` still exists -- now only on
    /// the nothing-staged branch.
    #[test]
    fn fix_kick_consume_through_wired() {
        let vm = read_anchor(VM_RS);
        let f = flat(&vm);
        // The designation latch is still consumed (not deleted):
        // the F-IRQ-7 clear rides `kick_pending.swap`.
        assert!(
            f.contains("(*vcpu).kick_pending.swap(false,Ordering::AcqRel)"),
            "kick_pending consume gone"
        );
        assert!(
            f.contains("inject_dest.store(crate::vm::INJECT_DEST_NONE,Ordering::Release"),
            "inject_dest drain gone"
        );
        // The consume-through gate on all three resident
        // surfaces -- at both kick-consume sites.
        let staged_probe = "letdelivery_staged=unsafe{(*vcpu).staged_inject.is_some()||!(*vcpu).staged_inject_tail.is_empty()||(*vm).irq_injection.pending_vector.is_some()}";
        assert_eq!(
            f.matches(staged_probe).count(),
            2,
            "delivery_staged gate must sit at both consume sites"
        );
        assert_eq!(
            f.matches("if!delivery_staged{returnOk(VmExit::Kick);}")
                .count(),
            2,
            "the Kick early-return is now gated, twice"
        );
        // The lane marker documents the mechanism at the fix
        // site (zero bytes outside the patch).
        assert!(vm.contains("fix-w25-irq-kick-wedge"), "lane marker absent");
    }

    /// The staged fall-through must reach the backend's own
    /// consume: the `match (*vcpu).backend_state` dispatch and
    /// the ModelOnly arm's `staged_inject` take still sit
    /// after the gate in source order.
    #[test]
    fn fix_fallthrough_reaches_backend_consume() {
        let vm = read_anchor(VM_RS);
        // Generic consume site -> backend dispatch ordering.
        let generic_gate = line_idx(&vm, "if !delivery_staged {");
        let dispatch = line_idx(&vm, "match unsafe { &mut (*vcpu).backend_state }");
        assert!(
            generic_gate < dispatch,
            "the gated entry does not reach the backend dispatch"
        );
        // ModelOnly arm: gate before the staged take.
        let mo_gate = vm
            .match_indices("if !delivery_staged {")
            .nth(1)
            .map(|(i, _)| i)
            .expect("second gate");
        let mo_take = vm
            .match_indices("let staged_inject = unsafe {")
            .next()
            .map(|(i, _)| i)
            .expect("ModelOnly staged take");
        assert!(
            mo_gate < mo_take,
            "ModelOnly gate must precede the staged consume"
        );
    }

    // === LAYER-2 fix machinery: HaltResident -- a HALT kind
    //        with p0=1 reporting a vCPU-resident delivery.

    /// `VmExit::HaltResident` exists, encodes onto the
    /// existing `VCPU_RUN_EXIT_HALT` kind with p0=1 (the
    /// `VmExit::Eoi` precedent -- payload in a formerly-zero
    /// slot, wire-kind unchanged, frozen-surface safe), and
    /// the shared-tail transform converts a `Halt` only when
    /// a resident still waits.
    #[test]
    fn fix_halt_resident_wired() {
        let vm = read_anchor(VM_RS);
        let f = flat(&vm);
        assert!(f.contains("HaltResident"), "variant absent");
        assert!(
            f.contains("VmExit::Halt=>(a::VCPU_RUN_EXIT_HALT,0,0),"),
            "plain Halt encode changed"
        );
        assert!(
            f.contains("VmExit::HaltResident=>(a::VCPU_RUN_EXIT_HALT,1,0),"),
            "HaltResident must encode the same HALT kind with p0=1"
        );
        // The transform: only a `Halt` with a resident staged
        // converts; everything else passes through verbatim.
        assert!(
            f.contains(
                "letresult=ifmatches!(result,Ok(VmExit::Halt))&&unsafe{(*vcpu).staged_inject.is_some()||!(*vcpu).staged_inject_tail.is_empty()}{Ok(VmExit::HaltResident)}else{result};"
            ),
            "the shared-tail transform is missing or widened"
        );
        // `last_exit_hlt` latches on the PRE-transform `Halt`
        // (the latch sits earlier in source order), so the
        // resumed entry's halted-path consume still delivers.
        let latch = line_idx(
            &vm,
            "(*vcpu).last_exit_hlt = matches!(result, Ok(VmExit::Halt));",
        );
        let transform = line_idx(&vm, "Ok(VmExit::HaltResident)");
        assert!(
            latch < transform,
            "last_exit_hlt must latch the pre-transform Halt"
        );
    }

    /// The leg's resume arm: inside the `VCPU_RUN_EXIT_HALT`
    /// block, `p0 != 0` arms `w15_inj_in_flight` +
    /// `w15_resume_pending` + `w15_slot_drains`, and `p0 == 0`
    /// guards the park block verbatim (the un-resumed halt
    /// still parks and probes).
    #[test]
    fn fix_leg_resume_arm_wired() {
        let leg = read_anchor(LEG_RS);
        let f = flat(&leg);
        assert!(
            f.contains(
                "ifp0!=0{w15_inj_in_flight=true;w15_resume_pending=true;w15_slot_drains+=1;}"
            ),
            "the resident-resume arm is missing or weakened"
        );
        // The park block stays gated on a plain halt.
        assert!(
            f.contains("ifp0==0{ifw15_halt_entries==1{"),
            "the park block no longer keys on the plain halt"
        );
        // `w15_resume_pending` still lands on
        // `w15_resumed_exits` at the next counted exit.
        assert!(
            f.contains("ifw15_resume_pending{w15_resume_pending=false;w15_resumed_exits+=1;}"),
            "resume accounting detached"
        );
    }

    // === F-IRQ-7 recipient isolation stands verbatim: the
    //        designation machinery is untouched by this lane.

    /// Zero revert of the designation semantics: `vcpu_kick`
    /// still stores `inject_dest`, both designation call
    /// sites in the leg stand verbatim, `pending_dest` and
    /// the door's dest gates are unchanged (the consumed
    /// latch only clears at the entry's own consume).
    #[test]
    fn fix_designation_semantics_preserved() {
        let space = read_anchor(SPACE_RS);
        let sf = flat(&space);
        assert!(
            sf.contains("inject_dest.store(table_slotasu8,Ordering::Release)"),
            "the vcpu_kick designation store is gone"
        );
        // The occupied-commit refusal stands verbatim (the
        // lane carries no space.rs diff at all -- asserted by
        // the scope guard; the needle double-locks it).
        assert!(
            sf.contains("ifoccupied{returnErr(VmmError::InjectOccupied);}"),
            "inject occupied refusal changed"
        );
        let leg = read_anchor(LEG_RS);
        let lf = flat(&leg);
        assert!(
            lf.contains("let_=vcpu_kick(vcpu_cptr);"),
            "the pre-inject designation kick is gone"
        );
        assert!(
            lf.contains("let_=vcpu_kick(ioapic_dest_cptr(ioapic.dest_of(pin),bsp_vcpu,));"),
            "the IOAPIC-drain designation kick is gone"
        );
        // vm.rs designation machinery unchanged: pending_dest,
        // take_inject_dest, the epoch reset, inject_dest.
        let vm = read_anchor(VM_RS);
        for needle in ["inject_dest", "pending_dest", "INJECT_DEST_NONE"] {
            assert!(vm.contains(needle), "vm.rs lost {needle}");
        }
        // space.rs / vmxrun.rs carry ZERO lane-window bytes
        // (the scope guard enforces this for every path; the
        // file-level assert makes the intent visible).
        assert!(
            diff_names(BASE, &[SPACE_RS]).is_empty(),
            "space.rs carries lane bytes -- designation must stand verbatim"
        );
        assert!(
            diff_names(BASE, &[VMXRUN_RS]).is_empty(),
            "vmxrun.rs carries lane bytes -- consume gates must stand verbatim"
        );
    }

    /// The defect pins' own assertion surfaces stand: the
    /// sibling pin file and the ext pin file carry no
    /// lane-window edits (their needles re-run green against
    /// this tree -- the pin-suite gate executes them).
    #[test]
    fn fix_defect_pins_untouched() {
        for p in [EXT_PIN, SIBLING_PIN, PROJECTION] {
            assert!(
                diff_names(BASE, &[p]).is_empty(),
                "{p} carries lane bytes -- the witness surfaces stand verbatim"
            );
        }
    }

    // === Witness: the healed F-IRQ-7 closure re-executes
    //        green on this tree; the extractor needs no
    //        kick_pending modeling (the wedge lives outside
    //        the extracted surface).

    /// The projection re-executed on this tree: F-IRQ-7's
    /// healed closure stands (1563 states; 1562 transitions;
    /// 0 violations over 26 fired edges) -- the designation
    /// survives the consume-through, and the extracted model
    /// needs no `kick_pending` modeling because the wedge
    /// lives in `VcpuObject::run` entry code the extractor
    /// never sees.
    #[test]
    fn fix_witness_products_healed() {
        let out = products();
        for needle in [
            "F-IRQ-7 legacy VM door destination: 1563 states; 1562 transitions; 0 violations",
            "F-IRQ-6 missing level EOI bridge: 4 states; 3 transitions; 0 violations",
        ] {
            assert!(out.contains(needle), "{needle} missing");
        }
    }

    // === Carrier evidence: the wedge reproduced at tip, the
    //        bisect legs isolated both kicks, and the fixed
    //        carrier reaches the terminal marks.

    /// `carrier-tip-wedged.*.log` -- the reproduction: the
    /// guest stalls in kernel boot (no `w15 userspace`
    /// marker) and the leg's census reports `all=0` at
    /// teardown. Each single-kick neuter wedges with a
    /// distinct signature: nokick1 (pre-inject kick
    /// neutered, drain kick live) reaches userspace then
    /// freezes before marks; nokick2 (drain kick neutered,
    /// pre-inject kick live) freezes in kernel boot like
    /// the tip -- both designation kicks are load-bearing.
    /// The `carrier-fixed4-persona.log` -- this tree --
    /// carries all 18 `w25sa` marks, the leg's `w25sa done:`
    /// census with `all=1`, `w4 run done`, the 8192-exit
    /// post-userspace bound, and the `[vmm_smoke] exiting`
    /// terminal marker.
    #[test]
    fn fix_carrier_evidence() {
        let wedged = read_anchor(CARRIER_WEDGED);
        assert!(
            !wedged.contains("w15 userspace"),
            "the wedged-tip log reached userspace -- not the stall"
        );
        assert!(
            !wedged.contains("w25sa all"),
            "the wedged-tip log claims marks -- reproduction log suspect"
        );
        assert!(
            wedged.contains("w25sa done:") && wedged.contains("all=0"),
            "the wedged census is absent -- reproduction log suspect"
        );
        let nokick1 = read_anchor(BISECT_NOKICK1);
        let nokick2 = read_anchor(BISECT_NOKICK2);
        for (name, log) in [("nokick1", &nokick1), ("nokick2", &nokick2)] {
            assert!(
                !log.contains("w25sa all") && log.contains("all=0"),
                "{name} bisect leg claims marks -- the bisect is suspect"
            );
        }
        // Two distinct signatures of the same wedge: with
        // only the IOAPIC-drain kick live (nokick1) the guest
        // reached userspace then froze before marks; with
        // only the pre-inject kick live (nokick2) it froze
        // in kernel boot like the tip wedge.
        assert!(
            nokick1.contains("w15 userspace") && !nokick2.contains("w15 userspace"),
            "the bisect signatures do not differ -- evidence suspect"
        );
        let fixed = read_anchor(CARRIER_FIXED);
        for needle in [
            "w15 userspace",
            "w25sa all ini=1 boo=1 pid=1 wrt=1 nrm=1 zro=1 set=1 emt=1 off=1 mix=1 hib=1 szz=1 kid=1 xst=1 epm=1 esr=1 eft=1 eq0=1 cls=1 ok=1",
            "w25sa done:",
            "w4 run done:",
            "w15 post-userspace bound: 8192 kernel exits",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(fixed.contains(needle), "fixed carrier missing `{needle}`");
        }
        // The fixed census carries `all=1` (every stage
        // verified), not the wedged all-zero.
        assert!(
            fixed.contains("w25sa done: ini=1"),
            "fixed census does not start `ini=1`"
        );
    }

    // === Scope: kernel/src delta == vm.rs only; every other
    //        authored byte sits on declared surfaces; frozen
    //        surfaces are untouched.

    /// Literal-window scope guard over `d866f50de..LANE_HEAD`.
    #[test]
    fn fix_scope_defect_sites_only() {
        let base = BASE;
        // kernel/src grant: ONLY vm.rs (the consume-through
        // gate + HaltResident variant/encode/transform).
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![VM_RS.to_string()],
            "kernel/src delta beyond vm.rs: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src + the
        // test-domain vmm_smoke leg.
        for dir in ["shared", "libveridian", "init", "pm", "tools"] {
            let names = diff_names(base, &[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        for l in diff_text(base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| irq-kick-wedge-fix |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // The lib.rs delta inside the window is exactly the
        // x3 admits (MODS + ROWS + the END decl's lane
        // comment block + decl line).
        for l in diff_text(base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.trim_start().starts_with("//")
                            || b.contains("r_fix_w25_irq_kick_wedge")
                            || b.contains("irq-kick-wedge"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            VM_RS,
            LEG_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
        ];
        for f in diff_names(base, &["."]) {
            if f.starts_with("kernel/logs/irq-kick-wedge/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, lane doc + sidecar exist, authored
    //        surfaces US-ASCII.

    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| irq-kick-wedge-fix |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "irq-kick-wedge-fix");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_irq_kick_wedge;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_irq_kick_wedge;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_irq_kick_wedge\""), "MODS admit");
        assert!(lib.contains("\"| irq-kick-wedge-fix |\""), "ROWS admit");
        // Sorted MODS seat: "r_fabric_hygiene" <
        // "r_fix_w25_irq_kick_wedge" < "r_fp1".
        let mine = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        let prev = line_idx(&lib, "\"r_fabric_hygiene\"");
        let next = line_idx(&lib, "\"r_fp1\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| ipc-rev-1 |" <
        // "| irq-kick-wedge-fix |" < "| kvcache-r1-corr |".
        let my_row = line_idx(&lib, "\"| irq-kick-wedge-fix |\"");
        let prev_row = line_idx(&lib, "\"| ipc-rev-1 |\"");
        let next_row = line_idx(&lib, "\"| kvcache-r1-corr |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-IRQ-7", "HaltResident", "w25sa", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored.
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_irq_kick_wedge") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
