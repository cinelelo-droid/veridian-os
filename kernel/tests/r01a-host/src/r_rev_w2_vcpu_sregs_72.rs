//! Independent review pins for `w2-vcpu-sregs-72` @83a95d9e (PR #34
//! → `wave1/integration`) — a hostile pass over the lane's A-30-1
//! `SYS_VCPU_SREGS` segment door (row 72 consumed at DQ-31-3's first
//! K-capable phase). Verified-good pins recompute every VMCS
//! guest-state field encoding against SDM Vol 3C App B and every VMCB
//! save-area offset against APM Vol 2 (never trusting the lane's own
//! needles), pin the door↔run-arm serialization shape (`latch` +
//! `Parked` refusal vs the `VMX_RUN_GATE` span), re-derive the ABI
//! twin append + the `72|78|79 → 78|79` reserved-alternation re-aim,
//! and replay the 62-marker CHAIN_EXEC chain byte-offset-ordered from
//! the runner's own arrays against the committed KVM-Intel serial
//! (additionally re-executed end-to-end by this review — fresh QEMU
//! boot reproduced `[OK] CHAIN_EXEC chain complete (62 markers in
//! order)` + `[PASS] w2-sregs-kvm exec leg`). Three `defect_*` pins
//! assert the FIXED shape of the findings — all note-class
//! bookkeeping imprecisions — and stay red on this head until the
//! corr lane lands.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const RUNNER: &str = "tools/run-w2-sregs-kvm.sh";
    const EXEC_LOG: &str = "kernel/logs/kvm-sregs-72/sregs-exec/logs/w2-sregs-kvm.log";
    const VMX: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VMXRUN: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const SVM: &str = "kernel/src/arch/x86_64/svm.rs";
    const VM: &str = "kernel/src/vm.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const DISPATCH: &str = "kernel/src/syscall/mod.rs";
    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const DECISION: &str = "docs/ring0/decisions/A-30-1-VCPU-SREGS.md";
    const LANE_DOC: &str = "docs/tracku/W2_VCPU_SREGS_72.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w2-vcpu-sregs-72.cmd.txt";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w2_vcpu_sregs_72.rs";
    const REVIEW_DOC: &str = "docs/reviews/REV_W2_VCPU_SREGS_72.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w2-vcpu-sregs-72.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Re-derive a runner marker array at source level: every `"…"`
    /// literal inside the named `ARR=(` … `)` block, with each
    /// `"${NAME[@]}"` splice resolved recursively (the runner composes
    /// CHAIN_EXEC over SPINE + DOOR_LEGS).
    fn chain(name: &str) -> Vec<String> {
        let script = read_anchor(RUNNER);
        let start = script
            .find(&format!("{name}=("))
            .unwrap_or_else(|| panic!("runner lost {name}"));
        let rest = &script[start..];
        let end = rest.find("\n)").map(|e| start + e).unwrap_or(script.len());
        let mut out = Vec::new();
        for line in script[start..end].lines() {
            if let Some(open) = line.find("${") {
                if let Some(close) = line[open..].find("[@]}") {
                    let arr = &line[open + 2..open + close];
                    out.extend(array_literals(&script, &format!("{arr}=(")));
                    continue;
                }
            }
            if let Some(q0) = line.find('"') {
                if let Some(q1) = line[q0 + 1..].find('"') {
                    out.push(line[q0 + 1..q0 + 1 + q1].to_string());
                }
            }
        }
        out
    }

    fn array_literals(script: &str, header: &str) -> Vec<String> {
        let start = script.find(header).expect("array header");
        let rest = &script[start..];
        let end = rest.find("\n)").map(|e| start + e).unwrap_or(script.len());
        script[start..end]
            .lines()
            .filter_map(|line| {
                let q0 = line.find('"')?;
                let q1 = line[q0 + 1..].find('"')?;
                Some(line[q0 + 1..q0 + 1 + q1].to_string())
            })
            .collect()
    }

    /// The runner's own `assert_chain`: each marker must appear at a
    /// strictly increasing byte offset — re-verified against the
    /// committed log, independent of the shell implementation.
    fn assert_ordered(log: &str, markers: &[String]) {
        let mut pos = 0usize;
        for (i, m) in markers.iter().enumerate() {
            let hit = log[pos..]
                .find(m.as_str())
                .unwrap_or_else(|| panic!("marker {i} missing: {m}"));
            pos += hit + m.len();
        }
    }

    /// Parse `const NAME: u64 = 0x…;` (or `usize`) declarations in a
    /// source file into a name→value map.
    fn const_map(src: &str) -> std::collections::BTreeMap<String, u64> {
        let mut out = std::collections::BTreeMap::new();
        for line in src.lines() {
            let l = line.trim();
            // Re-aim (w4-bzimage-consumer): the consumer authors
            // guest PDPTR/CR3 fields from the exit arm, so the field
            // consts may carry a `pub(crate)` visibility prefix.
            let rest = l
                .strip_prefix("const ")
                .or_else(|| l.strip_prefix("pub(crate) const "));
            if let Some(rest) = rest {
                if let Some((name, rhs)) = rest.split_once(": u64 = 0x") {
                    let hex = rhs.trim_end_matches(';').replace('_', "");
                    out.insert(
                        name.to_string(),
                        u64::from_str_radix(&hex, 16).expect("const hex"),
                    );
                } else if let Some((name, rhs)) = rest.split_once(": usize = 0x") {
                    let hex = rhs.trim_end_matches(';').replace('_', "");
                    out.insert(
                        name.to_string(),
                        u64::from_str_radix(&hex, 16).expect("const hex"),
                    );
                }
            }
        }
        out
    }

    /// Ordered member names of the `SREG_VMCS_FIELDS` array literal.
    fn sreg_vmcs_fields(src: &str) -> Vec<String> {
        let start = src.find("const SREG_VMCS_FIELDS").expect("field map");
        let rest = &src[start..];
        let end = rest.find("];").map(|e| e).expect("map end");
        rest[..end]
            .lines()
            .filter_map(|line| {
                let l = line.trim().trim_end_matches(',');
                if l.starts_with("VMCS_GUEST_") {
                    Some(l.to_string())
                } else {
                    None
                }
            })
            .collect()
    }

    /// Ordered member names of a `const NAME: [usize; N] = […]` array
    /// — tolerates both the one-member-per-line and inline forms.
    fn usize_array(src: &str, name: &str) -> Vec<String> {
        let start = src.find(&format!("const {name}")).expect("array");
        let rest = &src[start..];
        let eq = rest.find('=').expect("array rhs");
        let open = rest[eq..].find('[').map(|o| eq + o).expect("array bracket");
        let end = rest.find("];").expect("array end");
        rest[open + 1..end]
            .split(',')
            .map(str::trim)
            .filter(|tok| tok.starts_with("VMCB_SAVE_"))
            .map(|tok| tok.to_string())
            .collect()
    }

    /// (1) Evidence honesty — the committed serial carries the runner's
    /// full 62-marker CHAIN_EXEC chain in byte order, the verbatim door
    /// claims (7 authored fields on the first-entry image, ds.base
    /// steering the blob's fault GPA to 0x6000, the three typed
    /// refusals, the post-exit synced reads), and no panic inside the
    /// evidence window. Independently re-executed by this review —
    /// `[OK] CHAIN_EXEC chain complete (62 markers in order)` +
    /// `[PASS] w2-sregs-kvm exec leg` on a fresh QEMU+KVM boot.
    #[test]
    fn exec_chain_and_door_claims_reverified() {
        let chain = chain("CHAIN_EXEC");
        assert_eq!(chain.len(), 62, "runner CHAIN_EXEC census drifted");
        let log = read_anchor(EXEC_LOG);
        assert_ordered(&log, &chain);
        for needle in [
            "[vmm_smoke] vcpu_sregs cs.ar=0x9b",
            "[HYP] vmcs guest sregs: 7 door fields applied (first-entry image)",
            "[vmm_smoke] vcpu_sregs unallocated sreg refused",
            "[vmm_smoke] vcpu_sregs row-71 id refused",
            "[vmm_smoke] vcpu_sregs unallocated op refused",
            "[vmm_smoke] vcpu_run[4] exit=EPT_VIOLATION p0=0x6000",
            "[vmm_smoke] door-authored ds.base shifted paging-violation gpa to 0x6000",
            "[vmm_smoke] vcpu_sregs post ds.base=0x4000",
            "[vmm_smoke] vcpu_sregs post cs.ar=0x9b",
            "[vmm_smoke] vcpu_sregs post cr0=0x20",
            "[vmm_smoke] vcpu_sregs post ldtr.ar=0x10000",
        ] {
            assert!(log.contains(needle), "exec log lost `{needle}`");
        }
        // Exit matrix order: CPUID → IO → MSR → MSR → EPT → HALT.
        let mut pos = 0usize;
        for name in [
            "exit=CPUID",
            "exit=IO",
            "exit=MSR",
            "exit=MSR",
            "exit=EPT_VIOLATION",
            "exit=HALT",
        ] {
            let hit = log[pos..]
                .find(name)
                .unwrap_or_else(|| panic!("exit matrix lost {name}"));
            pos += hit + name.len();
        }
        if let Some(panic_pos) = log.find("KERNEL PANIC") {
            let last_marker = chain.last().unwrap();
            let last_pos = log.rfind(last_marker.as_str()).unwrap();
            assert!(panic_pos > last_pos, "panic inside the evidence window");
        }
    }

    /// (2) VMCS guest-state encodings — recomputed from the ABI id
    /// layout, never trusting the lane's literal table. The image
    /// order is ES,CS,SS,DS,FS,GS,LDTR,TR × selector/base/limit/AR,
    /// then GDTR base+limit, IDTR base+limit, then CR0/CR3/CR4/EFER.
    /// SDM Vol 3C App B: 16-bit selectors 0x0800+2i, 32-bit limits
    /// 0x4800+2i, access-rights 0x4814+2i, natural-width bases
    /// 0x6806+2i, GDTR/IDTR base 0x6816/0x6818 + limit 0x4810/0x4812,
    /// CR0/CR3/CR4 natural 0x6800/0x6802/0x6804, EFER 64-bit 0x2806.
    /// A wrong encoding is silent guest corruption — all 40 verified.
    #[test]
    fn vmcs_field_encodings_reverified() {
        let src = read_anchor(VMX);
        let fields = sreg_vmcs_fields(&src);
        assert_eq!(fields.len(), 40, "SREG_VMCS_FIELDS arity drifted");
        let vals = const_map(&src);
        let mut expected: Vec<u64> = Vec::new();
        for i in 0..8u64 {
            expected.push(0x0800 + 2 * i); // selectors
        }
        for i in 0..8u64 {
            expected.push(0x6806 + 2 * i); // bases
        }
        for i in 0..8u64 {
            expected.push(0x4800 + 2 * i); // limits
        }
        for i in 0..8u64 {
            expected.push(0x4814 + 2 * i); // access rights
        }
        expected.extend_from_slice(&[
            0x6816, 0x4810, // GDTR base, limit
            0x6818, 0x4812, // IDTR base, limit
            0x6800, 0x6802, 0x6804, // CR0, CR3, CR4
            0x2806, // EFER
        ]);
        for (i, name) in fields.iter().enumerate() {
            let got = *vals
                .get(name)
                .unwrap_or_else(|| panic!("{name} has no const"));
            assert_eq!(
                got, expected[i],
                "SREG_VMCS_FIELDS[{i}] = {name} encodes {got:#x}, SDM says {:#x}",
                expected[i]
            );
        }
    }

    /// (3) The staged image's semantics: `sreg_effective` clamps CR0
    /// through `(v | (fixed0 minus unrestricted-waived PE/PG) | NE) &
    /// fixed1` and CR4 through `(v | fixed0) & fixed1`; the dirty
    /// bitmap gates `apply_sregs_to_vmcs` (dirty-only writes on
    /// resume); `sync_sregs_from_vmcs` folds all 40 fields back
    /// post-exit preserving dirty bits (provably only reached with
    /// dirty==0: apply/configure either clear it or error-return
    /// before entry/sync — the latch-held arm ordering, not a bug).
    #[test]
    fn sreg_image_semantics_reverified() {
        let vmx = read_anchor(VMX);
        for needle in [
            "fn sreg_effective(",
            "CR0_PE",
            "CR0_PG",
            "CR0_NE",
            "IA32_VMX_CR0_FIXED0",
            "IA32_VMX_CR4_FIXED1",
            "fn apply_sregs_to_vmcs(",
            "fn sync_sregs_from_vmcs(",
            "fn configure_vmcs_guest_state(",
            "dirty_mask",
        ] {
            assert!(vmx.contains(needle), "vmx.rs lost `{needle}`");
        }
        // The apply loop must consult the dirty bitmap — a verbatim
        // full-map rewrite on every entry would still be correct but
        // the lane claims dirty-only; pin the claim's mechanism.
        let apply = &vmx[vmx.find("fn apply_sregs_to_vmcs").unwrap()..];
        let apply_body = &apply[..apply.find("\n}").unwrap()];
        assert!(
            apply_body.contains("dirty_mask") && apply_body.contains("sreg_effective"),
            "apply_sregs_to_vmcs lost the dirty-only effective write"
        );
        let vm = read_anchor(VM);
        for needle in [
            "pub struct VcpuSregImage",
            "fields: [u64;",
            "dirty: u64",
            "pub fn sync(",
            "fn clear_dirty(",
            "VCPU_SREG_IMAGE_LEN",
        ] {
            assert!(vm.contains(needle), "vm.rs lost `{needle}`");
        }
        // Real-mode seed ARs: data 0x93 / code 0x9b / TR busy 0x8b /
        // LDTR unusable bit16 — the create image the door read out.
        for needle in [
            "SREG_AR_DATA",
            "SREG_AR_CODE",
            "SREG_AR_TR_BUSY",
            "SREG_AR_UNUSABLE",
        ] {
            assert!(vm.contains(needle), "seed const `{needle}` lost");
        }
    }

    /// (4) SVM VMCB save area — APM Vol 2 App B: segment blocks at
    /// ES=0x400, CS=0x410, SS=0x420, DS=0x430, FS=0x440, GS=0x450,
    /// GDTR=0x460, LDTR=0x470, IDTR=0x480, TR=0x490 with the
    /// sel@+0/attrib@+2/limit@+4/base@+8 layout; EFER=0x4d0,
    /// CR4=0x548, CR3=0x550, CR0=0x558. `ar_to_attrib` packs AR
    /// [7:0]|[15:12]→attrib[7:0]|[11:8] and drops bit16 (no VMCB
    /// twin — documented); `attrib_to_ar` is its inverse.
    #[test]
    fn svm_vmcb_layout_reverified() {
        let src = read_anchor(SVM);
        let vals = const_map(&src);
        let blocks = usize_array(&src, "SREG_SEG_BLOCKS");
        assert_eq!(blocks.len(), 10, "SREG_SEG_BLOCKS arity drifted");
        let expected_blocks = [
            ("VMCB_SAVE_ES", 0x400),
            ("VMCB_SAVE_CS", 0x410),
            ("VMCB_SAVE_SS", 0x420),
            ("VMCB_SAVE_DS", 0x430),
            ("VMCB_SAVE_FS", 0x440),
            ("VMCB_SAVE_GS", 0x450),
            ("VMCB_SAVE_LDTR", 0x470),
            ("VMCB_SAVE_TR", 0x490),
            ("VMCB_SAVE_GDTR", 0x460),
            ("VMCB_SAVE_IDTR", 0x480),
        ];
        for (i, (name, want)) in expected_blocks.iter().enumerate() {
            assert_eq!(&blocks[i], name, "SREG_SEG_BLOCKS[{i}] drifted");
            assert_eq!(
                *vals.get(*name).unwrap_or(&u64::MAX),
                *want,
                "{name} offset wrong"
            );
        }
        let crs = usize_array(&src, "SREG_CR_FIELDS");
        let expected_crs = [
            ("VMCB_SAVE_CR0", 0x558),
            ("VMCB_SAVE_CR3", 0x550),
            ("VMCB_SAVE_CR4", 0x548),
            ("VMCB_SAVE_EFER", 0x4d0),
        ];
        for (i, (name, want)) in expected_crs.iter().enumerate() {
            assert_eq!(&crs[i], name, "SREG_CR_FIELDS[{i}] drifted");
            assert_eq!(
                *vals.get(*name).unwrap_or(&u64::MAX),
                *want,
                "{name} offset wrong"
            );
        }
        for needle in [
            "fn ar_to_attrib(ar: u64) -> u16",
            "fn attrib_to_ar(attrib: u16) -> u64",
            "VmcbOffsetOutOfRange",
            "SREG_SEG_BLOCKS[idx]",
            "+ 8)",
            "+ 4)",
            "+ 2)",
        ] {
            assert!(src.contains(needle), "svm.rs lost `{needle}`");
        }
    }

    /// (5) Concurrency — the door's parked precondition and the run
    /// arm's gate span: `vcpu_sregs` takes `vcpu.latch` for its whole
    /// span and refuses `dying` / non-`Parked` BEFORE the backend call;
    /// `run()` holds the same latch across the run-state transition and
    /// `vcpu_run` locks `VMX_RUN_GATE` inside that span, so a door can
    /// never observe (or write) a mid-run vCPU — the `!Parked` refusal
    /// is a fail-closed belt, not the serialization itself.
    #[test]
    fn door_run_serialization_reverified() {
        let space = read_anchor(SPACE);
        let door = &space[space.find("fn vcpu_sregs").unwrap()..];
        let body = &door[..door.find("\n    }").unwrap_or(door.len())];
        let latch_pos = body.find("}.lock()").expect("door lost the latch");
        let dying_pos = body.find("VcpuDying").expect("door lost VcpuDying");
        let parked_pos = body.find("VcpuNotParked").expect("door lost VcpuNotParked");
        let call_pos = body
            .find("vm::VcpuObject::sregs")
            .expect("door lost the backend call");
        assert!(
            latch_pos < dying_pos && dying_pos < call_pos && parked_pos < call_pos,
            "door gate order drifted: latch before dying/parked before call"
        );
        let vm = read_anchor(VM);
        assert!(
            vm.contains("latch.run_state = VcpuRunState::Entered")
                && vm.contains("latch.run_state = VcpuRunState::Parked")
                && vm.contains("!matches!(latch.run_state, VcpuRunState::Parked)"),
            "run arm lost the latch-held Entered/Parked transitions"
        );
        let vmxrun = read_anchor(VMXRUN);
        let gate_pos = vmxrun.find("VMX_RUN_GATE").expect("RUN_GATE lost");
        let first_pos = vmxrun
            .find("configure_vmcs_guest_state")
            .expect("first-entry apply");
        let sync_pos = vmxrun.find("sync_sregs_from_vmcs").expect("post-exit sync");
        assert!(
            gate_pos < first_pos && first_pos < sync_pos,
            "vmcs lifecycle order drifted: gate → apply → post-exit sync"
        );
        // `ever_entered`/`vmcs_clear` choose the full-image vs dirty
        // path — a displaced VMCS (vmclear by another vCPU) re-writes
        // the whole synced image, so guest state survives migration.
        for needle in ["vmcs_clear", "ever_entered", "apply_sregs_to_vmcs"] {
            assert!(vmxrun.contains(needle), "vmxrun.rs lost `{needle}`");
        }
    }

    /// (6) ABI twins + re-aim — both const copies carry the identical
    /// append (SYS_VCPU_SREGS=72, ops 0/1, ids 19–58, END=59), the
    /// dispatch arm consumes row 72, and the reserved alternation is
    /// exactly `SYS_DEVICE_RESERVED_78 | SYS_DEVICE_RESERVED_79` (72
    /// gone, nothing else orphaned). `SYS_DEVICE_RESERVED_72`'s const
    /// stays declared in both twins — the named-not-consumed
    /// convention, not an orphan.
    #[test]
    fn abi_twins_and_reaim_reverified() {
        let sh = read_anchor(SHARED_ABI);
        let ka = read_anchor(KERNEL_ABI);
        for needle in [
            "pub const SYS_VCPU_SREGS: u64 = 72;",
            "pub const VCPU_SREGS_OP_READ: u64 = 0;",
            "pub const VCPU_SREGS_OP_WRITE: u64 = 1;",
            "pub const VCPU_SREG_ES_SEL: u64 = 19;",
            "pub const VCPU_SREG_EFER: u64 = 58;",
            "pub const VCPU_SREG_END: u64 = 59;",
            "pub const SYS_DEVICE_RESERVED_72: u64 = 72;",
        ] {
            assert!(sh.contains(needle), "shared twin lost `{needle}`");
            assert!(ka.contains(needle), "kernel twin lost `{needle}`");
        }
        // Dense 19..=58 id space — 40 allocatable ids, identical in both.
        for id in 19u64..=58 {
            for src in [&sh, &ka] {
                let pat = format!(": u64 = {id};");
                assert!(src.contains(&pat), "twin lost sreg id {id}");
            }
        }
        let disp = read_anchor(DISPATCH);
        assert!(
            disp.contains("crate::syscall::abi::SYS_VCPU_SREGS =>"),
            "row-72 arm lost"
        );
        assert!(
            !disp.contains("SYS_DEVICE_RESERVED_78 =>")
                && !disp.contains("SYS_DEVICE_RESERVED_79 =>")
                && !disp.contains("SYS_DEVICE_RESERVED_72 |")
                && !disp.contains("| crate::syscall::abi::SYS_DEVICE_RESERVED_72"),
            "reserved alternation mis-aimed"
        );
        // The arm's register map: vcpu/op/sreg_id/value in, RDX out.
        assert!(
            disp.contains(
                "space.vcpu_sregs(caller_root, frame.rdi, frame.rsi, frame.rdx, frame.r10)"
            ) && disp.contains("frame.rdx = value;"),
            "row-72 arm lost the scalar map"
        );
    }

    /// (7) Amendment completeness — A-30-1's record: decision doc, the
    /// §13 `a-30-1` manifest row, the §3/§4 row moves, and the manifest
    /// rebake (`arms = 78`, `members = 81` — the re-aimed alternation
    /// loses one member while the new arm gains one: net zero). The
    /// `check-abi-freeze.sh` gate was re-run by this review: PASS.
    #[test]
    fn amendment_artifacts_reverified() {
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "arms = 81",    /* Re-aim (merge-w2-sharedframe-d1+sregs): 78 + 3 sharedframe arms */
            "members = 84", /* Re-aim (merge-w2-sharedframe-d1+sregs) */
            "a-30-1",
        ] {
            assert!(manifest.contains(needle), "manifest lost `{needle}`");
        }
        let dec = read_anchor(DECISION);
        for needle in ["RECORDED", "row 72", "SYS_VCPU_SREGS", "19"] {
            assert!(dec.contains(needle), "decision doc lost `{needle}`");
        }
        let doc = read_anchor(FREEZE_DOC);
        assert!(
            doc.contains("SYS_VCPU_SREGS") && doc.contains("a-30-1"),
            "freeze doc lost the row-72 amendment"
        );
    }

    /// The lane landed every convention: pin file, lib.rs END decl,
    /// TRACK-U END row, sidecar fields, named lane doc + decision doc.
    #[test]
    fn lane_conventions_landed() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("pub mod r_w2_vcpu_sregs_72;"));
        read_anchor(LANE_PIN);
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w2-vcpu-sregs-72 |"))
            .expect("lane row missing");
        assert!(row.contains("`feat/w2-vcpu-sregs-72`"));
        assert!(row.contains("W2_VCPU_SREGS_72.md"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["KVM-Intel", "0x6000", "A-30-1"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in ["BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(sidecar.contains(needle), "lane sidecar lost {needle}");
        }
    }

    /// F-W2-VCPU_SREGS_72-1 (note, expected-red): the lane sidecar
    /// claims "41 VCPU_SREG_* ids appended" — the allocatable sreg-id
    /// space is 40 ids (19–58); 41 counts the `VCPU_SREG_END`=59
    /// sentinel const as an id. Fixed shape: the sidecar no longer
    /// numbers the END sentinel among the allocatable ids.
    #[test]
    fn defect_n_w2s72_1_sidecar_counts_sentinel_as_sreg_id() {
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("41 VCPU_SREG_* ids"),
            "F-W2-VCPU_SREGS_72-1: sidecar counts the VCPU_SREG_END \
             sentinel among the 40 allocatable sreg ids"
        );
    }

    /// F-W2-VCPU_SREGS_72-2 (note, expected-red): ABI-FREEZE-1.0.md §2
    /// prose claims "82 dispatch arm-pattern members" — the
    /// machine-derived census is 81 (`members = 81` in the rebaked
    /// manifest; the r40_1 member recount agrees). Net delta across the
    /// amendment is 0 (+1 arm `SYS_VCPU_SREGS`, −1 alternation member
    /// `SYS_DEVICE_RESERVED_72`), and the pre-amendment "80" was
    /// already off by one. Fixed shape: the §2 member census no longer
    /// claims 82.
    #[test]
    fn defect_n_w2s72_2_freeze_doc_members_off_by_one() {
        let doc = read_anchor(FREEZE_DOC);
        assert!(
            !doc.contains("82 dispatch arm-pattern members"),
            "F-W2-VCPU_SREGS_72-2: §2 prose claims 82 dispatch arm-pattern \
             members; the manifest's machine-derived census is 81"
        );
    }

    /// F-W2-VCPU_SREGS_72-3 (note, expected-red): the lane's TRACK-U
    /// row claims "8 tests" for `r_w2_vcpu_sregs_72.rs` — the module
    /// defines 9 `#[test]` fns and the scoped run reports `9 passed`.
    /// Fixed shape: the pins cell no longer undercounts.
    #[test]
    fn defect_n_w2s72_3_tracku_pin_count_undercounts() {
        let ledger = read_anchor(TRACKER);
        let row = ledger
            .lines()
            .find(|line| line.starts_with("| w2-vcpu-sregs-72 |"))
            .expect("lane row missing");
        assert!(
            !row.contains("8 tests"),
            "F-W2-VCPU_SREGS_72-3: TRACK-U pins cell says 8 tests; \
             r_w2_vcpu_sregs_72.rs defines 9"
        );
    }

    #[test]
    fn evidence_and_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w2_vcpu_sregs_72;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| rev-w2-vcpu-sregs-72 |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w2-vcpu-sregs-72 |"))
            .expect("review row");
        assert!(own_row.contains("SOUND"), "review row lost the verdict");
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["SOUND", "F-W2-VCPU_SREGS_72-1", "0c/0M/0m/3n"] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: rev/w2-vcpu-sregs-72", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* this lane's END row */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* heal (w25-heal-derived, r_rev_w2_vcpu_sregs_72::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
    }
}
