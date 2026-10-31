# REVIEW-W2-VCPU_SREGS_72 — hostile independent review of lane `vcpu-sregs-72`

Date: 2026-09-28. Branch `rev/w2-vcpu-sregs-72` off `feat/w2-vcpu-sregs-72`
(head `83a95d9e`, merge-base with `wave1/integration` = `a6ddd2b5`).
Review lane — findings filed, no code fixed (pin file + this report +
ledger row + sidecar only). Read-only on production files and on the
lane's own files.

Lane under review: `feat/w2-vcpu-sregs-72` (PR #34) — the A-30-1
`SYS_VCPU_SREGS` segment door (row 72) consumed at DQ-31-3's first
K-capable phase: 40 sreg ids (19–58) appended closed-extensible at
`VCPU_REG_END`, `VcpuSregImage`/`VcpuSreg` + ModelOnly/SVM/VMX
backends, VMX `SREG_VMCS_FIELDS[40]` map with first-entry apply +
dirty-bitmap resume apply + post-exit sync, SVM VMCB save-area ops,
libveridian wrappers, vmm_smoke legs, the §8 amendment record, and a
KVM-Intel evidence leg (door-authored `ds.base=0x4000` steering the
blob's `mov ax,[0x2000]` fault to `EPT_VIOLATION p0=0x6000`).

Verdict: **SOUND** — `0c/0M/0m/3n` (0 critical / 0 major / 0 minor /
3 notes).

Every claim was independently re-derived and the KVM leg was
re-executed end-to-end on this host (`/dev/kvm` rw, vmx ×16,
nested=Y, QEMU 6.2.0 + OVMF — KVM-Intel class): fresh boot reproduced
`[OK] CHAIN_EXEC chain complete (62 markers in order)` +
`[PASS] w2-sregs-kvm exec leg` with every claimed door marker
verbatim. The evidence is real and honestly labeled; the mechanism is
correct. The lane's only sins are three bookkeeping counts.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W2-VCPU_SREGS_72-1 | note | `kernel/logs/solo-integration/w2-vcpu-sregs-72.cmd.txt:9` | Claims "41 VCPU_SREG_* ids appended" — the allocatable sreg-id space is **40** ids (`19..=58`); 41 counts the `VCPU_SREG_END`=59 sentinel const as an id. The parenthetical ("ids 19–58… image len 40") and every other surface are correct; the headline count is off by one. | Reword the cell ("40 VCPU_SREG_* ids appended" or "41 VCPU_SREG_* consts"). Expected-red pin `defect_n_w2s72_1_sidecar_counts_sentinel_as_sreg_id`. |
| F-W2-VCPU_SREGS_72-2 | note | `docs/ring0/ABI-FREEZE-1.0.md` §2 (":76", "**82 dispatch arm-pattern members**") | The machine-derived census is **81**: the rebaked manifest says `members = 81`, and r40_1's `dispatch_arm_members` recount agrees. The amendment's net delta is 0 (+1 arm `SYS_VCPU_SREGS`, −1 alternation member `SYS_DEVICE_RESERVED_72`), so the prose should read 81 either way — the pre-amendment "80" was already off by one and the lane compounded it upward. | Correct the prose to 81 (or drop the count). Expected-red pin `defect_n_w2s72_2_freeze_doc_members_off_by_one`. |
| F-W2-VCPU_SREGS_72-3 | note | `TRACK-U-NATIVE-USERLAND.md` lane row `| w2-vcpu-sregs-72 |` (pins cell) vs `kernel/tests/r01a-host/src/r_w2_vcpu_sregs_72.rs` | The cell claims "8 tests"; the module defines **9** `#[test]` fns and the scoped run reports `9 passed; 0 failed`. Same class as F-W1-vmx-exec-kvm-3. | Re-aim the cell to 9 tests. Expected-red pin `defect_n_w2s72_3_tracku_pin_count_undercounts`. |

## Axis dispositions (verified, not findings)

1. **VMCS encodings — all 40 correct vs SDM Vol 3C App B.** The pin
   does not trust the lane's table: it parses `SREG_VMCS_FIELDS` in
   order, resolves each `VMCS_GUEST_*` const, and asserts the value
   recomputed from the ABI id layout — 16-bit selectors `0x0800+2i`
   (ES,CS,SS,DS,FS,GS,LDTR,TR), 32-bit limits `0x4800+2i`,
   access-rights `0x4814+2i`, natural-width bases `0x6806+2i`,
   GDTR/IDTR base `0x6816`/`0x6818` + limits `0x4810`/`0x4812`,
   CR0/CR3/CR4 `0x6800`/`0x6802`/`0x6804`, 64-bit EFER `0x2806`.
   Index↔id order matches `VcpuSreg::ALL` exactly; nothing missing,
   nothing miskeyed.
2. **VMCB save area — all offsets correct vs APM Vol 2.**
   `SREG_SEG_BLOCKS` = ES `0x400`, CS `0x410`, SS `0x420`, DS `0x430`,
   FS `0x440`, GS `0x450`, LDTR `0x470`, TR `0x490`, GDTR `0x460`,
   IDTR `0x480`; `SREG_CR_FIELDS` = CR0 `0x558`, CR3 `0x550`,
   CR4 `0x548`, EFER `0x4d0`; segment layout sel@+0 / attrib@+2 /
   limit@+4 / base@+8. Every access bounds-checked
   (`VmcbOffsetOutOfRange`). `ar_to_attrib`/`attrib_to_ar` are exact
   inverses on AR[7:0]|AR[15:12] ↔ attrib[7:0]|attrib[11:8]; bit16
   (unusable) has no VMCB twin — dropped, and the code comment says so.
3. **Concurrency — the parked precondition is real and enforced.**
   `vcpu_sregs` (`space.rs`) holds `vcpu.latch` for the whole span:
   CNode-root check → Vcpu+WRITE → CDT → latch → `VcpuDying` →
   `VcpuNotParked` → backend call. `run()` (`vm.rs:1455–1590`) holds
   the same latch across `run_state = Entered` for the entire
   in-flight span, and `vmxrun::vcpu_run` locks `VMX_RUN_GATE` (the
   wave-1 corr BSP-wide mutex) inside it. A door can never observe a
   mid-run vCPU — the `!Parked` refusal is a fail-closed belt under
   latch exclusion, not the serialization itself. Lock order
   `CAP_SPACE → vcpu.latch → VMX_RUN_GATE → VMCS` is consistent —
   no new cycle.
4. **Sync semantics — sound by ordering.** `VcpuSregImage::sync`
   overwrites fields while *preserving* dirty bits; the only call
   site is post-exit inside `vcpu_run`, where `apply`/`configure`
   have already cleared dirty on success (failure returns before
   entry). Dirty-at-sync is unreachable — a door write mid-flight is
   excluded by the latch. Displaced-VMCS re-entry (`vmcs_clear`)
   takes the first-entry path and re-writes the full synced image —
   evolved guest state survives VMCS migration; `RIP`/`RSP`/etc.
   keep their literals, which matches the pre-existing
   clear-state-entry contract (guest RIP is not door-expressible on
   VMX anyway — row 71's RIP leg is host-gated there).
5. **ABI twins + re-aim — exact.** Both copies carry identical
   44-const appends (`SYS_VCPU_SREGS`=72, `VCPU_SREGS_OP_{READ,WRITE}`,
   `VCPU_SREG_*` 19–58 dense, `VCPU_SREG_END`=59). The arm consumes
   row 72 with the row-71 scalar map (RDI/RSI/RDX/R10 in, RDX out on
   READ, typed refusals) and the reserved alternation is exactly
   `SYS_DEVICE_RESERVED_78 | SYS_DEVICE_RESERVED_79` — row 72 out,
   nothing else orphaned. `SYS_DEVICE_RESERVED_72` stays a declared
   row-72 alias in both twins — the named-not-consumed convention
   (`SYS_VCPU_SREGS` coexisted with it pre-lane), not an orphan.
6. **Amendment A-30-1 — complete.** Decision doc RECORDED; §13
   `a-30-1` manifest row; §3 row-72 entry + §4 removal; manifest
   rebaked (`arms = 78`, `members = 81`, re-aimed arm body sha
   preserved). `bash tools/check-abi-freeze.sh` → PASS rc=0,
   re-run by this review.
7. **Evidence honesty — real, re-executed.** All 62 `CHAIN_EXEC`
   markers re-derived from the runner's own `SPINE`/`DOOR_LEGS`/
   `CHAIN_EXEC` arrays (with the `"${SPINE[@]}"` splice) and confirmed
   byte-offset-ordered in `sregs-exec/logs/w2-sregs-kvm.log`; the
   `7 door fields applied`, `p0=0x6000`, three-refusal, and post-sync
   claims are all verbatim in the serial; no panic in the evidence
   window. This review additionally re-ran the leg on this host:
   fresh QEMU+KVM nested-VMX boot → `CHAIN_EXEC 62/62 in order` +
   `PASS` — committed evidence is genuine.
8. **Host suite — expected reds only.** Full run on the lane head:
   `6793 passed; 152 failed; 19 ignored` — matching the lane's own
   sidecar exactly. Every red re-classified as a lane-head census
   cell: r40_x frozen-set recounts (87 consts / 78 arms / 81 members
   post-amend), kernel-src recount cells on touched files, the
   `NEVER_EMITTED` pin tripping on the now-legally-emitted
   `SYS_VCPU_SREGS`, `r30_1`'s `ModelOnly { regs }` literal (field
   appended), the 55-point cfg-site census (new VMX arms), plus prior
   lanes' defect pins (`r_rev_w1_reclaim_thread::defect_m_wrt1_*`).
   The lane's own 9 pins are green; zero semantic failures.
9. **Security — no guest-model escape.** The door writes a staged
   image, not hardware: `sreg_effective` clamps CR0 through
   `(v | (fixed0 minus PE/PG) | NE) & fixed1` and CR4 through
   `(v | fixed0) & fixed1` — PE/PG only free under unrestricted-guest
   posture, `CR4.VMXE` can never be cleared by a guest-authored value
   and PE/PG/VMXE-fixed-1 bits can't be un-set. Authored CR3 stays
   bounded by the EPT mapping (a bad GPA exits EPT_VIOLATION — the
   evidence's own marker demonstrates it). EFER/segment garbage lands
   on VM-entry's own guest-state checks — worst case a typed entry
   failure, never a host escape. Dangerous mid-run flips are
   excluded by the parked precondition (the door can't reach a
   running vCPU at all).
10. **Hard rules held.** No existing test/pin edited; the lane adds
    kernel/vm/svm/vmxrun/cap/syscall code, the pin file, docs, the
    runner, the sidecar and the committed log — read-only elsewhere.
    `cargo check -p veridian-kernel --target x86_64-unknown-none`
    clean across the six feature profiles (lane sidecar).

## Review outputs

- `kernel/tests/r01a-host/src/r_rev_w2_vcpu_sregs_72.rs` — 12 tests:
  chain re-derivation + re-exec claim, encoding recompute, VMCB
  census, image semantics, serialization, twins/re-aim, amendment,
  lane conventions, 3 expected-red defect pins, bookkeeping.
- `pub mod r_rev_w2_vcpu_sregs_72;` at lib.rs END; sorted MODS/ROWS
  admissions (`Re-aim (rev-w2-vcpu-sregs-72)` marked).
- TRACK-U END row `| rev-w2-vcpu-sregs-72 |` (rows 452→453).
- Sidecar `kernel/logs/solo-integration/rev-w2-vcpu-sregs-72.cmd.txt`.
