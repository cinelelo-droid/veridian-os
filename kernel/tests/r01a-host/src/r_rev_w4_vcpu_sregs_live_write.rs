//! Lane `rev-w4-vcpu-sregs-live-write` — hostile independent review of
//! `w4-vcpu-sregs-live-write` @`bc431d4d` (PR #60, base
//! `wave1/integration`): SYS_VCPU_SREGS `OP_WRITE` live-write
//! semantics — the missing K-class evidence leg for W2's A-30-1 gap
//! question (does a mid-run door write reach the VMCS without a
//! first-entry dependency?). Claim: the mechanism was already
//! end-to-end (door write → staged `VcpuSregImage` + dirty bit;
//! kick-consume runs never dispatch so the bit rides through; next
//! real entry's resume arm applies only the dirty set; post-exit
//! sync folds VMCS back). Deliverable: the evidence leg —
//! `ds.base 0x4000→0xc000` on a parked previously-entered vCPU →
//! `1 door fields applied` at the post-kick `vmresume` → zeros-tail
//! `add [bx+si],al` fault shifted to `EPT_VIOLATION p0=0xc000`.
//!
//! Every claim re-derived first-hand on this host, nothing trusted
//! from the lane's own pins or doc transcripts:
//!
//! - **Source path re-derived line-by-line**: door
//!   `CSpace::vcpu_sregs` (cap/space.rs) gates CSpace-root +
//!   `Vcpu`+WRITE + CDT, takes the vCPU `latch` BLOCKING, refuses
//!   `dying`, refuses `run_state != Parked` → `VcpuObject::sregs`
//!   → `sreg_write` → VMX arm `vmcs.sregs.set` →
//!   `self.dirty |= 1 << idx`. Resume arm (vmxrun.rs) :
//!   `first_entry = vmcs_clear || !ever_entered`; else-arm runs
//!   `apply_sregs_to_vmcs` (dirty-only `vmwrite_checked` of
//!   `sreg_effective`, `clear_dirty` after the loop, returns count)
//!   and prints the marker only `if applied > 0`; post-exit
//!   `mark_vmcs_launched` → `sync_sregs_from_vmcs` (folds all 40 via
//!   `sregs.sync` — fields only, dirty untouched) →
//!   `advance_guest_rip` → exit-fold `kick_pending.swap`.
//! - **Parked window verified**: `VcpuRunState` has exactly two
//!   variants (`Parked`, `Entered { cpu, runner }`); `Entered` is
//!   written only at run() entry and `Parked` restored on every
//!   return path — all inside the latch guard the door must block
//!   on first, so `VcpuNotParked` is an unreachable typed backstop
//!   today (a door write while the vCPU sits inside VMX non-root is
//!   inexpressible — the door can only observe `Parked`).
//! - **Kick-consume non-dispatch verified at source and in serial**:
//!   the generic `kick_pending.swap(false)` consume sits before
//!   `entered_backend = true` and returns `Ok(VmExit::Kick)` — no
//!   backend dispatch, no apply, no sync; the committed serial has
//!   zero `door fields applied` / `VM-entry` lines between the write
//!   marker and the post-kick apply marker.
//! - **K-class leg re-run on this host** (KVM nested-VMX, qemu
//!   6.2.0, `-cpu Icelake-Server-v5,+invtsc,+vmx` — /dev/kvm needed
//!   `chmod 0666`, same workaround the lane sidecar records): the
//!   whole ordered chain reproduced byte-identical —
//!   `mid-run ds.base write 0x4000->0xc000` → `vcpu paused
//!   (never-entered)` (see F-1) → two KICK class-16 consumes →
//!   `[HYP] vmcs guest sregs: 1 door fields applied` →
//!   `post-kick run exit EPT_VIOLATION p0=0xc000` → teardown
//!   `ever_entered=true`. Diff vs committed log: LAPIC calibration
//!   value, one `alive tid=` interleave order, timeout pid — no
//!   content drift. Committed log sha256 recomputes to the lane's
//!   recorded `3df2aa3a…`.
//! - **Host-only unreachable + wire space**: `SREG_VMCS_FIELDS`
//!   recounted — exactly 40 `VMCS_GUEST_*` entries, zero `VMCS_HOST_*`
//!   in the table span; `sreg_effective` clamps CR0 `(v|(f0&!(PE|PG))
//!   |NE)&f1` and CR4 `(v|f0)&f1`, all others verbatim; wire ids
//!   19–58 inside `VCPU_SREG_END=59`.
//! - **Counterfactual verified**: absent the write, the post-kick
//!   fault would be gpa 0x4000 (the first-entry image's ds.base);
//!   the shifted 0xc000 proves the mid-run write reached the VMCS,
//!   not just the image. Blob disasm re-derived: 0x27
//!   `mov ax,[0x2000]`→EPT@0x6000; 0x2a `hlt`→advance to 0x2b;
//!   zeros tail `add [bx+si],al` with bx=si=0 → fault gpa = ds.base.
//!
//! Verdict **REVISE — 0c/0M/0m/3n**: the mechanism, the claim, and
//! the K-class evidence all held under hostile re-derivation; the
//! three findings are evidence/doc accuracy nits — no production
//! change is required:
//!
//! - F-W4VSL-REV-1 (n): the committed serial's
//!   `[vmm_smoke] vcpu paused (never-entered)` marker is false on
//!   this leg — the carrier pauses `vcpu_cptr`, which by then has
//!   run six named K-class exits (`[TEARDOWN] vCPU 1 freed
//!   ever_entered=true` 25 lines later in the same serial). The
//!   parenthetical is a stale TCG-posture label from the 30.6 leg
//!   (where `vcpu_run` refused before any entry); the lane's new
//!   CHAIN_EXEC gate institutionalizes it as an ordered evidence
//!   marker. Expected-red pin
//!   `defect_n_w4vsl_rev1_never_entered_label_stale`.
//! - F-W4VSL-REV-2 (n): the doc's honest bound says "the SVM VMCB
//!   arm shares the staged-image contract" — SVM has no staged
//!   image: `VcpuBackendState::Svm { vmcb, .. }` carries no `sregs`
//!   field and `sreg_write` lands directly on the VMCB save area
//!   (the code comment: the VMCB IS the guest state). The staged
//!   image + dirty bitmap + resume-apply machinery is VMX-only
//!   (ModelOnly stages too, but has no apply). Expected-red pin
//!   `defect_n_w4vsl_rev2_svm_staged_image_overclaim`.
//! - F-W4VSL-REV-3 (n): the lane's TRACK-U row says "the bit
//!   survives mid-flight kicks" — the leg's kicks were latched
//!   while **Parked** and consumed at generic entry. "Mid-flight"
//!   is the subsystem's defined term for latched-while-`Entered`
//!   (vm.rs's own comment: "a kick latched mid-flight is instead
//!   consumed at the backend's own consume point") — those runs DO
//!   dispatch and DO apply first, so the mechanism the row cites
//!   (generic-entry consume → no dispatch) does not cover them;
//!   the claim survives under either reading but mislabels the
//!   latch posture in the ledger later lanes cite. Expected-red
//!   pin `defect_n_w4vsl_rev3_midflight_kicks_loose_term`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const VM: &str = "kernel/src/vm.rs";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const SMOKE: &str = "vmm_smoke/src/main.rs";
    const RUNNER: &str = "tools/run-w4-sregs-live-write.sh";
    const EXEC_LOG: &str = "kernel/logs/w4-vcpu-sregs-live-write/w4-sregs-live-write.log";
    const LANE_DOC: &str = "docs/tracku/W4_VCPU_SREGS_LIVE_WRITE.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W4_VCPU_SREGS_LIVE_WRITE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w4-vcpu-sregs-live-write.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// REVIEW (a): the door→image→dirty write path is exactly as
    /// claimed — CSpace-root gate → `Vcpu`+WRITE → CDT → BLOCKING
    /// `latch` → `dying` refusal → `Parked` refusal → `sregs` →
    /// `sreg_write` → `vmcs.sregs.set` → `self.dirty |= 1 << idx`.
    #[test]
    fn door_write_path_lands_on_staged_image() {
        let s = flat(&read_anchor(SPACE));
        let d = s.find("pub(crate)fnvcpu_sregs(").expect("door missing");
        let door = &s[d..d + 6000.min(s.len() - d)];
        let root = door.find("CapType::CNode").expect("root gate gone");
        let write = door.find("CapRights::WRITE").expect("WRITE gate gone");
        let cdt = door.find("require_valid_cdt").expect("cdt gate gone");
        let lock = door.find(".lock();").expect("latch lock gone");
        let dying = door.find("latch.dying").expect("dying check gone");
        let parked = door
            .find("latch.run_state!=vm::VcpuRunState::Parked")
            .expect("parked check gone");
        let call = door
            .find("vm::VcpuObject::sregs(vcpu_ptr,op,sreg_id,value)")
            .expect("sregs dispatch gone");
        assert!(
            root < write
                && write < cdt
                && cdt < lock
                && lock < dying
                && dying < parked
                && parked < call,
            "door gate order changed"
        );
        let vm = flat(&read_anchor(VM));
        let w = vm.find("fnsreg_write(").expect("sreg_write missing");
        let arm = &vm[w..w + 3000.min(vm.len() - w)];
        let vmx = arm
            .find("VcpuBackendState::Vmx{vmcs,..}")
            .expect("vmx arm gone");
        let set = arm
            .find("vmcs.sregs.set(sreg.index(),value)")
            .expect("set gone");
        assert!(vmx < set, "VMX arm no longer lands on the staged image");
        let setfn = vm
            .find("fnset(&mutself,idx:usize,value:u64){self.fields[idx]=value;self.dirty|=1<<idx;}")
            .expect("VcpuSregImage::set lost the dirty mark");
        let _ = setfn;
        let get = vm
            .find("fnget(&self,idx:usize)->u64{self.fields[idx]}")
            .expect("parked read no longer reads the image");
        let _ = get;
    }

    /// REVIEW (b): the parked window is the only door-visible state —
    /// `VcpuRunState` has exactly {Parked, Entered}; `Entered` is set
    /// under the latch at run() entry; `Parked` is restored on every
    /// return path before the guard drops; the door reads
    /// `run_state` only after blocking `latch.lock()` — so
    /// `VcpuNotParked` is unreachable today (a write inside VMX
    /// non-root is inexpressible).
    #[test]
    fn parked_window_is_the_only_door_visible_state() {
        let vm = read_anchor(VM);
        let lines: Vec<&str> = vm.lines().collect();
        let enum_line = lines
            .iter()
            .position(|l| l.contains("pub enum VcpuRunState {"))
            .expect("VcpuRunState missing");
        let close = lines[enum_line + 1..]
            .iter()
            .position(|l| l.trim_end() == "}")
            .map(|i| enum_line + 1 + i)
            .expect("enum unterminated");
        let variants: Vec<&&str> = lines[enum_line + 1..close]
            .iter()
            .filter(|l| {
                let t = l.trim_start();
                !t.is_empty() && !t.starts_with("//") && !t.starts_with('#')
            })
            .collect();
        assert_eq!(
            variants.len(),
            2,
            "VcpuRunState gained a third variant — the door-visible-state \
             claim needs re-derivation"
        );
        assert!(variants[0].trim_start().starts_with("Parked"));
        assert!(variants[1]
            .trim_start()
            .starts_with("Entered { cpu: u8, runner: usize }"));
        let f = flat(&vm);
        let entered = f
            .find("latch.run_state=VcpuRunState::Entered{cpu,runner};")
            .expect("Entered latch missing");
        let parked_restore = f
            .find("latch.run_state=VcpuRunState::Parked;")
            .expect("Parked restore missing");
        assert!(
            entered < parked_restore,
            "Entered→Parked span inverted — the in-flight window moved"
        );
        // The restore carries the §9.4 "every return path" comment.
        assert!(
            vm.contains("the vCPU is returned to `Parked` on every return path")
                || vm.contains("returned to `Parked` on every"),
            "Parked-restore contract lost"
        );
        // The door observes run_state only under the blocking latch —
        // so `VcpuNotParked` cannot fire while a run is in flight.
        let s = flat(&read_anchor(SPACE));
        let d = s.find("pub(crate)fnvcpu_sregs(").unwrap();
        let door = &s[d..d + 6000.min(s.len() - d)];
        assert!(
            door.find(".lock();").unwrap() < door.find("latch.run_state").unwrap(),
            "door reads run_state before the latch"
        );
    }

    /// REVIEW (c): a KICK-consume run dispatches no backend — the
    /// generic `kick_pending.swap` sits before `entered_backend =
    /// true` and returns `Ok(VmExit::Kick)`; the committed serial has
    /// no apply/entry line between the write and the post-kick
    /// apply. (Mid-flight kicks are a different consume point — the
    /// vm.rs comment names the backend's own fold.)
    #[test]
    fn kick_consume_dispatches_no_backend_and_dirty_survives() {
        let f = flat(&read_anchor(VM));
        let consume = f
            .find("kick_pending.swap(false,Ordering::AcqRel)}{returnOk(VmExit::Kick);}")
            .expect("generic kick consume missing");
        let dispatch = f
            .find("entered_backend=true;")
            .expect("entered_backend marker missing");
        assert!(
            consume < dispatch,
            "kick consume no longer precedes backend dispatch"
        );
        assert!(
            f.contains("latch.run_state=VcpuRunState::Entered{cpu,runner};")
                && f.find("latch.run_state=VcpuRunState::Entered").unwrap() < consume,
            "kick consume moved outside the latched entry window"
        );
        // The source's own mid-flight term: latched-while-Entered kicks
        // are consumed at the backend fold, not here (F-3 evidence).
        let vm = read_anchor(VM);
        assert!(
            vm.contains("kick latched mid-flight is instead consumed"),
            "mid-flight consume contract moved"
        );
        // Committed serial: no apply/entry between write and the
        // post-kick apply — the dirty bit rode through two kick legs.
        let log = read_anchor(EXEC_LOG);
        let write = log
            .find("vcpu_sregs mid-run ds.base write 0x4000->0xc000")
            .expect("write marker missing");
        let apply = log[write..]
            .find("[HYP] vmcs guest sregs: 1 door fields applied")
            .map(|i| write + i)
            .expect("post-kick apply marker missing");
        let between = &log[write..apply];
        assert!(
            !between.contains("door fields applied")
                && !between.contains("VM-entry")
                && !between.contains("vmlaunch")
                && !between.contains("vmresume"),
            "a backend dispatch landed inside the dirty-survives window"
        );
        assert_eq!(
            between.matches("reports KICK").count(),
            2,
            "two kick-consume legs expected between write and apply"
        );
    }

    /// REVIEW (d): the resume arm applies ONLY the dirty set and the
    /// post-exit sync folds the VMCS back without touching dirty —
    /// re-derived from vmx.rs/vmxrun.rs, not the lane's pin.
    #[test]
    fn resume_apply_is_dirty_only_and_sync_preserves_dirty() {
        let vx = flat(&read_anchor(VMX));
        let a = vx
            .find("fnapply_sregs_to_vmcs(")
            .expect("apply_sregs_to_vmcs missing");
        let body = &vx[a..a + 2500.min(vx.len() - a)];
        assert!(
            body.contains("ifdirty&(1u64<<idx)==0{continue;}")
                || body.contains("ifdirty&(1<<idx)==0"),
            "apply is no longer dirty-only"
        );
        let vmwrite = body.find("vmwrite_checked").expect("vmwrite gone");
        assert!(
            body.contains("sreg_effective(idx,sregs.get(idx))"),
            "apply no longer writes the clamped effective value"
        );
        let clear = body.find("sregs.clear_dirty();").expect("clear_dirty gone");
        let ret = body.find("Ok(applied)").expect("applied return gone");
        assert!(
            vmwrite < clear && clear < ret,
            "apply ordering changed (vmwrite→clear→count)"
        );
        // Sync writes fields only — dirty survives by construction.
        let sb = vx.find("fnsync_sregs_from_vmcs(").expect("sync missing");
        let sbody = &vx[sb..sb + 1200.min(vx.len() - sb)];
        assert!(sbody.contains("sregs.sync(idx,value);"));
        assert!(
            !sbody.contains("clear_dirty") && !sbody.contains(".set("),
            "sync must not touch dirty bits"
        );
        // vmxrun: resume arm applies then marks only if applied>0.
        let r = flat(&read_anchor(VMXRUN));
        let fe = r
            .find("first_entry=vmcs_clear||!unsafe{(*vcpu).ever_entered}")
            .expect("first_entry predicate changed");
        let _ = fe;
        let apply = r
            .find("apply_sregs_to_vmcs(&mutvmcs.sregs)")
            .expect("resume apply missing");
        let marker = r[apply..]
            .find("doorfieldsapplied\",applied")
            .map(|i| apply + i)
            .expect("apply marker missing");
        let guarded = r[apply..marker].contains("ifapplied>0{");
        assert!(guarded, "apply marker no longer gated on applied>0");
        // Post-exit: launched → sync → advance_rip → kick consume.
        // (doc comments mention these names — anchor on the `vmx::`
        // call-site forms.)
        let launched = r
            .find("vmx::mark_vmcs_launched();")
            .expect("launch mark gone");
        let sync = r
            .find("vmx::sync_sregs_from_vmcs(&mutvmcs.sregs)")
            .expect("post-exit sync gone");
        let adv = r
            .find("vmx::advance_guest_rip()")
            .expect("rip advance gone");
        let kick = r[adv..]
            .find("kick_pending.swap(false,Ordering::AcqRel)")
            .map(|i| adv + i)
            .expect("exit-fold kick consume gone");
        assert!(
            launched < sync && sync < adv && adv < kick,
            "post-exit ordering changed (launched→sync→rip→kick)"
        );
    }

    /// REVIEW (e): the sreg table is guest-only — recount 40
    /// `VMCS_GUEST_*` entries in `SREG_VMCS_FIELDS`, zero `VMCS_HOST_*`
    /// inside the table span; the wire space is bounded at sreg-ids
    /// 19–58.
    #[test]
    fn guest_only_table_and_wire_space() {
        let vx = read_anchor(VMX);
        let t = vx.find("const SREG_VMCS_FIELDS").expect("table missing");
        let start = vx[t..]
            .find("= [")
            .map(|i| t + i + 2)
            .expect("table open gone");
        let end = vx[start..]
            .find("\n]")
            .map(|i| start + i)
            .expect("table ] gone");
        let span = &vx[start..end];
        assert_eq!(
            span.matches("VMCS_GUEST_").count(),
            40,
            "SREG_VMCS_FIELDS is no longer a 40-entry guest table"
        );
        assert_eq!(
            span.matches("VMCS_HOST_").count(),
            0,
            "host field admitted to the sreg table"
        );
        // Wire bound: shared ABI sreg space ends at 59 (ids 19–58).
        let shared = flat(&read_anchor("shared/src/syscall_abi.rs"));
        assert!(shared.contains("VCPU_SREG_END:u64=59"));
        // CR0/CR4 clamp windows are the only field conditioning.
        let fvx = flat(&vx);
        let se = fvx
            .find("fnsreg_effective(")
            .expect("sreg_effective missing");
        let seb = &fvx[se..se + 2500.min(fvx.len() - se)];
        assert!(seb.contains("CR0") && seb.contains("CR4"));
        assert!(seb.contains("PG") && seb.contains("PE") && seb.contains("NE"));
    }

    /// REVIEW (f): the carrier leg on the committed serial —
    /// re-derived ordered chain (first-entry image 7 fields → six
    /// named exits → post reads → write → kick legs → 1-field apply →
    /// shifted EPT → teardown ever_entered). The counterfactual base
    /// (ds.base would be 0x4000 without the write) is pinned by the
    /// post-read + first-entry image lines in the same serial.
    #[test]
    fn committed_serial_chain_re_derived() {
        let log = read_anchor(EXEC_LOG);
        let chain = [
            "[HYP] vmcs guest sregs: 7 door fields applied (first-entry image)",
            "vcpu_run[4] exit=EPT_VIOLATION p0=0x6000",
            "vcpu_sregs post ds.base=0x4000",
            "vcpu_sregs mid-run ds.base write 0x4000->0xc000",
            "kicked run reports KICK (class 16)",
            "[HYP] vmcs guest sregs: 1 door fields applied",
            "post-kick run exit EPT_VIOLATION p0=0xc000",
            "[TEARDOWN] vCPU 1 freed ever_entered=true",
            "terminating on signal 15",
        ];
        let mut pos = 0usize;
        for m in chain {
            pos = log[pos..]
                .find(m)
                .map(|i| pos + i + m.len())
                .unwrap_or_else(|| panic!("serial chain broke at {m}"));
        }
        // The verdict line names the shifted gpa — the load-bearing bit.
        assert!(
            log.contains("0x4000->0xc000") && log.contains("p0=0xc000"),
            "shifted-gpa evidence missing"
        );
    }

    /// REVIEW (g): the SVM arm has no staged image — the door write
    /// lands directly on the VMCB save area (the F-2 ground truth).
    #[test]
    fn svm_arm_writes_vmcb_directly_no_staged_image() {
        let f = flat(&read_anchor(VM));
        let w = f.find("fnsreg_write(").unwrap();
        let arm = &f[w..w + 3000.min(f.len() - w)];
        let svm = arm
            .find("VcpuBackendState::Svm{vmcb,..}=>vmcb")
            .expect("SVM arm no longer writes the VMCB directly");
        let _ = svm;
        let vmx = arm.find("VcpuBackendState::Vmx{vmcs,..}").unwrap();
        assert!(svm < vmx, "backend arm order changed");
        // The Svm variant carries no `sregs` field — the staged image
        // exists only in ModelOnly/Vmx. Line-based scan of the variant
        // body inside `VcpuBackendState` (the Vm-level backend enum
        // also has an `Svm` variant — anchor on the enum first).
        let vm = read_anchor(VM);
        let lines: Vec<&str> = vm.lines().collect();
        let enum_line = lines
            .iter()
            .position(|l| l.contains("pub enum VcpuBackendState"))
            .expect("VcpuBackendState missing");
        let svm_line = lines[enum_line..]
            .iter()
            .position(|l| l.trim_end() == "    Svm {" || l.trim_end() == "    Svm{")
            .map(|i| enum_line + i)
            .expect("Svm variant gone");
        let close = lines[svm_line + 1..]
            .iter()
            .position(|l| l.trim_end() == "    }" || l.trim_end() == "    },")
            .map(|i| svm_line + 1 + i)
            .expect("Svm variant unterminated");
        let fields = lines[svm_line..close].join("\n");
        assert!(
            !fields.contains("sregs") && !fields.contains("VcpuSregImage"),
            "Svm backend gained a staged image — F-2's truth changed"
        );
        assert!(fields.contains("vmcb"), "Svm variant lost the VMCB field");
    }

    /// F-W4VSL-REV-1 (n, expected-red until corr): the carrier prints
    /// `[vmm_smoke] vcpu paused (never-entered)` at vmm_smoke/src/
    /// main.rs:824 on `vcpu_cptr` — a vCPU that has run six named
    /// K-class exits on this leg (`ever_entered=true` at teardown).
    /// The parenthetical is a stale TCG-posture label (30.6 authored
    /// it where `vcpu_run` refused pre-entry); the lane bakes it into
    /// the new CHAIN_EXEC ordered gate and commits the serial
    /// unannotated. FIXED shape: the marker is posture-neutral or
    /// reports the real state (e.g. `paused (ever_entered)`); chain +
    /// committed-log annotation follow.
    #[test]
    fn defect_n_w4vsl_rev1_never_entered_label_stale() {
        let smoke = read_anchor(SMOKE);
        assert!(
            !smoke.contains("vcpu paused (never-entered)"),
            "F-W4VSL-REV-1: carrier still prints a never-entered label on \
             the 6×-entered vcpu (marker/annotation fix, needs corr)"
        );
    }

    /// F-W4VSL-REV-2 (n, expected-red until corr): the lane doc's
    /// honest bound says "the SVM VMCB arm shares the staged-image
    /// contract" — SVM has no staged image at all (door write lands
    /// directly on the VMCB save area; no dirty bitmap, no apply).
    /// FIXED shape: the bound names SVM's direct-write shape instead
    /// of borrowing the VMX mechanism's name.
    #[test]
    fn defect_n_w4vsl_rev2_svm_staged_image_overclaim() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("shares the staged-image contract"),
            "F-W4VSL-REV-2: doc still attributes the staged-image \
             contract to the SVM arm — SVM writes the VMCB directly \
             (wording fix, needs corr)"
        );
    }

    /// F-W4VSL-REV-3 (n, expected-red until corr): the lane's TRACK-U
    /// row claims "the bit survives mid-flight kicks" — the leg's
    /// kicks were latched while Parked (generic-entry consume);
    /// "mid-flight" is the defined in-flight term (vm.rs: consumed at
    /// the backend fold, after the apply). True under either reading
    /// but mislabels the latch posture in the ledger. FIXED shape:
    /// "parked-latched kicks" (or the mechanism's actual name).
    #[test]
    fn defect_n_w4vsl_rev3_midflight_kicks_loose_term() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| w4-vcpu-sregs-live-write |"))
            .expect("impl ledger row missing");
        assert!(
            !row.contains("mid-flight kicks"),
            "F-W4VSL-REV-3: ledger row still calls parked-latched kicks \
             'mid-flight' (wording fix, needs corr)"
        );
    }

    /// Bookkeeping: TRACK-U END row, lib admissions, END decl, the
    /// review doc + sidecar presence, and the live row census.
    #[test]
    fn review_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACKER has no rows");
        assert!(
            last_row.starts_with("| rev-w4-vcpu-sregs-live-write |") || successor_admits(last_row),
            "own row not at TRACKER END: {last_row}"
        );
        // Re-aim (merge-w5-sharedframe-nested): later chains' rows landed at END —
        // own-row asserts re-aim to the lane's own row, not the ledger tail.
        let own_row = ledger
            .lines()
            .filter(|line| line.starts_with("| rev-w4-vcpu-sregs-live-write |"))
            .last()
            .expect("own TRACKER row missing");
        assert!(
            own_row.contains("rev/w4-vcpu-sregs-live-write")
                && own_row.contains("REVIEW_W4_VCPU_SREGS_LIVE_WRITE.md")
                && own_row.contains("r_rev_w4_vcpu_sregs_live_write.rs")
                && own_row.contains("rev-w4-vcpu-sregs-live-write.cmd.txt"),
            "own TRACKER row is missing a required cell"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w4_vcpu_sregs_live_write\","));
        assert!(lib.contains("\"| rev-w4-vcpu-sregs-live-write |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w4_vcpu_sregs_live_write;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_rev_w4_vcpu_sregs_live_write;"));
        assert!(successor_admits("| rev-w4-vcpu-sregs-live-write |"));
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "Verdict:",
            "F-W4VSL-REV-1",
            "F-W4VSL-REV-2",
            "F-W4VSL-REV-3",
            "0xc000",
        ] {
            assert!(review.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: rev/w4-vcpu-sregs-live-write",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */
            /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (rev-w4-vcpu-sregs-live-write): +1 rev END row */ /* Re-aim (corr-w4-vcpu-sregs-live-write): +1 corr END row */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_rev_w4_vcpu_sregs_live_write::review_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
