# REVIEW-INTERNAL-PHASE30 — 2026-09-20

**Lane:** `p30/rev` (review head `f3de848`, "Merge phase30/30.6").
**Precedent:** `REVIEW-INTERNAL-PHASE{24..29}-*.md`.
**Scope window:** `git diff cf7216e..HEAD` (two phases) scoped to the
Phase-30 file set — `kernel/src/{vm.rs, svm.rs delta, cap/space.rs,
syscall/{abi.rs,mod.rs}}`, `shared/src/{syscall_abi.rs,
vbridge_contract.rs}`, `libveridian/src/syscalls.rs`, `vmm_smoke/` (all
of it: regs-door leg, `src/boot/*`, `src/main.rs` sweep legs,
`A-29-1-DRAFT.md`, `BOOT-SPEC.md`, payload), `conformance/blk*` v2,
`tools/run-r30-*-tcg.sh`, `init/src/loader.rs` (29.7c),
`kernel/docs/{VBRIDGE-CONTRACT,ARCH-DECISION-3}.md`,
`kernel/logs/r30-*/`, `docs/ring0/` tails, host pins
`r30_{1,2,3,4,6}.rs` + `r29_2` additive update.
**P30-R2 grep gate:** `git diff cf7216e..HEAD --stat` over `kernel/src/`
shows exactly the five listed files (`svm.rs` +258 includes the merged
29.7 lane; `vm.rs` +915, `space.rs` +184, `abi.rs` +69, `mod.rs` +57) —
no out-of-scope kernel-surface edits. `init/Cargo.toml` carries the
declared 29.2 `blk-conf-profile` feature only.

## Verdict: SOUND — 0 critical / 0 major / 0 minor / 10 notes

Every merged claim verified against the tree and the recorded evidence.
No code defects found; all findings are note-level (comment miscounts,
stale doc labels, pin-coverage gaps, and fail-closed edges already
pinned). The 29-rev REVISE was driven by a real latent defect
(F-29-01 SVME) — that class of finding is absent here, and the 29.7
corrective is verified standing in merge context (the SVME arm rode the
DQ-30-1(b) relocation intact).

## Findings (all note-severity)

| # | Area | Note |
|---|---|---|
| N1 | `kernel/src/syscall/abi.rs:313`, `shared/src/syscall_abi.rs:414`, `kernel/src/vm.rs:1844`, `vm.rs:1892` | "14 frame-held GPRs" / "the other 14" miscount — `SvmExitFrame` carries **15** GPR fields (rax,rbx,rcx,rdx,rsi,rdi,rbp,r8–r15; RSP is VMCB-held). Cosmetic comment error, repeated in four places. |
| N2 | `kernel/docs/VBRIDGE-CONTRACT.md` header | Attributes the signature to "merge `4daad66`"; the PROPOSED merge is `4daad66`, the ratification commit is `e1887bf`. Doc-internal attribution imprecision. |
| N3 | `shared/src/vbridge_contract.rs` line 9 | File header still calls the doc "PROPOSED" — stale label post-ratification (the r30_4 doc-shape pin binds RATIFIED on the doc side, not this header). |
| N4 | `conformance/blk/src/table.rs:27` | Table banner still prints `BLK-CONF v1` for the 21-case v2 table. Byte-pinned in `expected/` so evidence is self-consistent; label drift only. |
| N5 | `libveridian/src/syscalls.rs` `vcpu_regs` doc | Claims `out` carries "(unchanged reg_id input for writes)" — the kernel returns `Ok(0)` so RDX=0 on writes (`vm.rs:1970-1976`; kernel's own comment correctly says "0 for writes"). Doc contradiction; harmless — write callers discard `out`. |
| N6 | `kernel/src/vm.rs:796` + `cap/space.rs:7677` | Interior `unmap_4k` on a **full** 16-entry tracker refuses (split needs a slot — pinned by `r30_2::unmap_interior_split_refuses_on_a_full_tracker`). Downstream in `unmap_frame_translations`, a dying frame whose translation is interior to a saturated interval is **retained** (fail-closed bounded leak — never a free under a live PTE). Correctness preserved; a Phase-31+ carry candidate: interval coalescing on adjacent contiguous maps would reduce the exhaustion surface, or a drain path for the retained-frame case. |
| N7 | `vmm_smoke/src/boot/bzimage.rs` | `BzImage::parse` accepts protocol ≥ 2.00, but field accessors read fixed 2.15 offsets regardless of the image's computed `hdr_end` — a <2.15 image could read bytes outside its own header extent. No live consequence (the checked-in payload is pinned 2.15 and `version()` is asserted `0x020F`), but the accessor/acceptance asymmetry is a latent trap for a future parser consumer. |
| N8 | `kernel/tests/r01a-host/src/r30_4.rs` | The bijection pins bind doc↔code **token sets** (every `VB_*`/`SYS_*` name resolves, ERR codes bijective) + codec totality — but do not pin the doc table's numeric **values** (op hex codes, min-payload column) against the consts. Values verified manually identical this review; a value-level pin (e.g. `assert_eq!(VB_OP_HELLO, 0x01)` per row) would close the gap. |
| N9 | `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` (DQ-LDD-4, §6) | Still reads "Buildroot for Phases 28–37" / "Buildroot-built" — the checked-in payload is Alpine `linux-virt` 6.6.14. The correction is recorded (RING0_ROADMAP Phase-30 paragraph + the `docs/phase-11_5-*` correction note); the ratified doc itself stays self-stale until an architect amendment — correctly handled per P30-R1 (no lane edits to ratified text). |
| N10 | `kernel/logs/r30-2/r30-2-tcg.log` L261 | Cosmetic serial interleave — `[SYSCALL] SYS_FRAME_UNMAP` lands mid-line inside the `vcpu_regs nrip read` marker. The chain's prefix match still lands; recorded for completeness (same class as the r29-2 interleave note). |

## Per-axis findings

### Axis 1 — Door evidence vs claim class: clean

Every `SYS_VCPU_REGS`/`SYS_GMEM_MAP_RANGE` TCG claim is exactly "door
mechanics evidenced, hardware effect K-parked": `r30-1/NOTES.md` states
"Never claim hardware evidence"; the 30.6 sidecar's note field reads
"inject's runtime effect ... stay K-pending"; both runners contain the
anti-overclaim gate — `guest exit matrix observed` appearing under TCG
is a **FAIL** ("impossible without NRIP; treat as a finding"). No
log/NOTES overclaims found. The door semantics match
`vmm_smoke/A-29-1-DRAFT.md` and the ratified encoding: ops 0–3
(read/write/set-RIP/read-NRIP — ops 2/3 name the register and ignore
`reg_id`), closed-dense reg-ids 0–18 with `VCPU_REG_END`=19 the named
append point, scalars in/out only (P30-R4 / DQ-30-2). Draft op-2's
"set RIP (advance)" verb → implementation `SET_RIP ⇒ reg_write(Rip,
value)` — consistent; the shared comment's "advance RIP:=NRIP verb"
wording is compressed but not wrong (the VMM passes the value in R10).

### Axis 2 — DQ-30-1(b) relocation correctness: clean

`provision_vcpu_state` (`vm.rs:1475`) allocates the ASID, news a zeroed
`VmcbPage`, then calls `set_guest_boot_real_mode()` (`vm.rs:1500`) —
the 29.7 `set_guest_efer(EFER_SVME)` line rides the move intact
(`svm.rs:1243`, inline in the real-mode block). Called from
`vcpu_create` (`space.rs:4746`) **after** every capacity check (table
slot, CDT derive, registry capacity — explicitly ordered so a failed
alloc consumes no ASID) and before `alloc_vcpu`. `svm_vcpu_run`
(`vm.rs` ~1759) writes only VMCB **control** fields (intercepts,
iopm/msrpm bases, tsc offset, tlb control 0x3, nested-paging ncr3,
asid, clean_bits, int_vector/int_control for the staged inject) plus
the documented load path `set_guest_rax(frame.rax)` — no guest-state
*authoring* remains (the RAX sync is how door writes take effect;
NOTES.md characterizes it correctly as "load path, not authoring").
The `booted` field is removed with zero dangling reads (grep: no refs
in `vm.rs`/`svm.rs`/`space.rs`). ModelOnly mirrors the same defaults
(`model_reg_image` — RFLAGS=2).

### Axis 3 — A-30-2 interval tracker + prefix-commit: clean (one fail-closed edge, N6)

`GmemMapping` {gpa_base, hpa_base, len_pages:u32, perms:u8} with
`gpa_end`/`hpa_end`/`covers_*` on a `heapless::Vec<_,16>`
(`vm.rs:531-590`).

- **map_range** (`vm.rs:622`): alignment both ends; `pages==0 ||
  >u32::MAX` refuse; `checked_add` on both `gpa+len` and `hpa+len`
  (`len_bytes = pages·4096` cannot overflow u64); perms validated once
  (`&!0x7` + nonzero); **half-open overlap refusal** `gpa_base <
  iv.gpa_end() && iv.gpa_base < gpa_base+len_bytes` is correct; tracker
  `is_full()` preflight runs **before** any backend write — a full
  tracker can never strand PTEs the list can't see.
- **Window walk** (`space.rs:4904-4983`): all cap-shape/liveness/4K
  checks are hard errors over the whole requested range; phys
  non-contiguity is the only early-break (`run_pages=i+1`, min 1 page
  progress — no kernel livelock; caller re-issues at `slot_base+=ret`,
  evidenced `intervals=2` for 976 pages on the wire). Semantics: an
  invalid slot anywhere in range refuses the whole call rather than
  committing a prefix with a hole — matches the architect's ratified
  "never silently holes" reading, and `r30_2` pins it.
- **Backend failure unwind** (`unmap_range_reverse`, `vm.rs:759`):
  whole range in map-reverse order, `BadMapping`-ignoring, bounded —
  host-pinned by `r30_2::partial_failure_unwinds_in_map_reverse_order`
  via the `GMEM_MAP_RANGE_FAIL_AFTER` test seam.
- **unmap_4k** (`vm.rs:785`): interior detection `gpa != gpa_base &&
  gpa != gpa_end()-4096` correct; interior+full refuses **before** the
  backend (pinned); len==1 remove / head-shrink / tail-shrink /
  interior split (left keeps `pos`, right inserts at `pos+1`,
  preflighted so insert cannot fail). Arithmetic verified.
- **Frame death** (`unmap_frame_translations`, `space.rs:7561`):
  hpa→gpa via `gpa = gpa_base + (phys − hpa_base)` — correct under
  intervals; `return false` on gpas-vec overflow or any unmap failure =
  frame retained, fail-closed ("never free under a live PTE"). N6
  records the full-tracker interior edge consequence.
- **No interval coalescing**: adjacent contiguous re-issues consume a
  slot each (capacity waste, not correctness — 976 pages ⇒ 2 intervals
  on the wire because a shared untyped interleaved the phys run).

### Axis 4 — BLK-CONF v2 vs `d3_contract.rs` (P30-R7 additive-only): clean

- v1's ten rows are **byte-identical** (`git diff 3068c3d..8699973`
  on `expected/` is pure append; `n/a-wire` cells from 29.7b intact).
- The pinned-FAIL `device-err-recovery` row is honestly marked
  `FAIL:recovery load not served` + `verdict=FAIL` on the TCG table and
  `PASS` on loopback — the finding IS the record, not a
  pass-in-disguise.
- New cases run on the wire, evidenced: `ERR op=0x30 reason=busy`
  (foreign-tid), `op=0x99` unknown-op, `device-io` ERR lines, FAIL row
  — all present in `r30-5` serial; all 6 extracted tables
  md5-identical to `expected/native-tcg.txt`.
- `reason=busy` moved from fail-pattern absence into a
  `iter*_busy_gate=exactly_once` count gate in `run-blk-conf-tcg.sh` —
  verified in cmd.txt. `marker_chains=BROKEN` folds the pinned FAIL
  while chains A/Ar/B/CONF/C stay `present_in_order` — correct
  semantics.
- F-30-05-1..5 dispositions recorded verbatim in the ledger carries
  table (left-open/flagged/recorded — none dropped).
- `r29_2` pin update is genuinely additive (v1 names+order asserted,
  v2 names appended, `CASE_COUNT` 10→21) — the declared
  outside-ownership deviation is real but disclosed and additive.

### Axis 5 — Boot builders vs spec: clean

`vmm_smoke/src/boot/*` audited field-by-field against
`Documentation/arch/x86/boot.rst` 2.15 + `zero-page.rst` + ACPI 6.5,
and against the **real checked-in payload bytes** (xxd-verified on the
box: `setup_sects=29`, `0x201=0x6A` jump displacement → `hdr_end=0x26C`,
`HdrS`, `version=0x020F`, `type_of_loader=0x00`, `loadflags=0x01`,
`code32_start=0x100000`, `xloadflags=0x003B`, `cmdline_size=2047`,
file len 10 342 208 — the pin's whole §1 table re-derived true).

- `bzimage.rs`: every 2.15 offset correct; `hdr_end =
  0x0202 + image[0x0201]` jump-displacement rule correct;
  `setup_sects==0 → 4` back-compat; typed refusals
  (Truncated/BadBootFlag/BadHeaderMagic/ProtocolTooOld/
  SetupOverrunsFile); `protected_off = (setup_sects+1)·512` = 0x3C00
  verified. N7 notes the ≥2.00-vs-2.15-accessor asymmetry.
- `zeropage.rs`: `acpi_rsdp_addr@0x070`, `e820_entries@0x1E8`,
  `sentinel@0x1EF` deliberately 0, `e820_table@0x2D0` (20 B entries),
  hdr copy capped at the e820 boundary (a malformed jump byte can't
  clobber the map); `type_of_loader=0xFF`,
  `loadflags |= CAN_USE_HEAP|KEEP_SEGMENTS` (required for the no-BIOS
  32-bit fork — heap_end_ptr honored, segments kept),
  `heap_end_ptr=0xDE00` per the documented sample; `cmd_line_ptr`/
  `ramdisk_*` written; `cmdline_len`/`initrd_end` bounds checked
  against `cmdline_size`/`initrd_addr_max`. (`e820_entries` is written
  as a u32 — zeroes the three following unused bytes, which the
  builder owns anyway; harmless.)
- `gdt.rs`: canonical flat descriptors — `CODE32_FLAT` =
  `0x00CF9A00_0000FFFF` (P|S|exec-read, G=4K, D=32) and `DATA32_FLAT` =
  `0x00CF9200_0000FFFF` at indices 2/3 (selectors `0x10`/`0x18` =
  `__BOOT_CS`/`__BOOT_DS`); descriptor bit-field encode verified;
  `gdtr32` = {u16 limit=31, u32 base}.
- `acpi.rs`: RSDP v2 36 B (sig, both checksums — v1 over [0,20),
  extended over all 36 — XSDT-only, no RSDT); XSDT rev1 → {FADT,MADT};
  FADT rev 6.5 with `HW_REDUCED` bit20, `sci_interrupt=9@46`,
  `IA_PC_VGA_NOT_PRESENT@109`, `minor_revision=5@131`, `Xdsdt@140`,
  all PM1/GPE/FACS/SMI fields honestly zero; MADT rev3,
  `PCAT_COMPAT=0`, x2APIC records only (type 9, 16 B,
  {id@+4,flags@+8,uid@+12}); DSDT = header + `Scope(\_SB_){}` — the
  `0x10 0x06 \_SB_` encoding verified (PkgLength 6 = 1 len byte +
  5-byte NameString + empty body); all checksums sum≡0 mod 256;
  layout 16-byte-aligned, `MADT_MAX_CPUS=13` fits the 256 B slot.
- `entry.rs`: `CR0.PE` only (paging off, protected on), `EFER=0`,
  `RFLAGS=2` (bit1 reserved-1, IF=0), `rsi=ZPAGE_GPA`,
  `rip=KERNEL_GPA`=`code32_start`, `cs/ds/es/ss` per the GDT,
  `gdtr` at `GDT_GPA`, `rbx/rbp/rdi=0` — matches the 32-bit entry
  contract. (Guest-visible EFER=0 is descriptive; the host-side SVME
  arm at vcpu-create is untouched by this record — no door can write
  EFER, that's the A-30-1 sreg block.)
- `BOOT-SPEC.md` §1 table byte-for-byte matches the payload (verified
  independently — see above); §2 GPA layout has no overlaps
  (`cmdline [0x8000,0x8800) < GDT 0x9000`); `initrd_gpa` top-of-RAM
  align-down never overruns `ram_size` and bounds `u32::MAX`.
- `r30_3` pins are genuinely byte-for-byte against the real payload —
  length, every field value, the hdr window, `protected_kernel()` =
  file tail — plus typed-refusal shapes. Not vacuous.

### Axis 6 — VBRIDGE-CONTRACT + shared/vbridge_contract.rs: clean (doc nits N2/N3, pin gap N8)

Doc (271 lines) read in full; every constant cross-checked against the
doc's own tables: `VB_VSOCK_PORT=1024`, `HOST_CID=2`, `GUEST_CID=3`,
`VB_MAGIC "VB1\0"`, `VERSION 1..=1`, `FEATURES_V1=0`, `HDR_LEN=16`,
`MAX_PAYLOAD=64KiB`, `MAX_FRAME=65552`, `NAME_MAX=32`,
`ERR_DETAIL_MAX=256`, `MAX_INFLIGHT=64`, `TAG_NONE=0`,
`CLASS_CTL/FUNC`, ops `0x01–0x0D` CTL + `0x01/0x02` FUNC,
`FUNC_CLASS_BLK=1/NET=2`, `BYE_SHUTDOWN=0/RESET=1`, ERR taxonomy closed
`1..=11`. `VB_OPS_V1` = 15 entries matches the doc table; every op's
direction + min payload verified identical.
`decode_header`/`validate_frame`/`op_min_payload`/`op_known`/
`class_known`/`negotiate_version`/`negotiate_features` all total.
The `r30_4` pins are real (token-bijection `tokens_prefixed` —
anti-phantom, codec round-trip over all 15 ops with field-position
asserts, typed-failure totality incl. ±1 oversize boundary,
`err_taxonomy_bijective_and_closed`, doc-shape pins incl. DQ
dispositions + freeze/binding/EN-03). N8: token-set bijection doesn't
pin numeric values — verified manually instead. N2/N3 are the two doc
label nits.

### Axis 7 — 29.7 corrective re-verify in merge context: clean

- **29.7a SVME**: armed at `svm.rs:1243` inside
  `set_guest_boot_real_mode`, now invoked at create via
  `provision_vcpu_state` — verified end-to-end on the merged tree.
- **29.7b wire-observability**: `n/a-wire` cells byte-identical in both
  expected tables; the v2 table keeps the column; loopback keeps its
  own shape. Standing.
- **29.7c band budget** (`init/src/loader.rs`):
  `AGENT_FRAME_STRIDE=1000`, `AGENT_STACK_PAGES=4`,
  `INIT_ROOT_SLOTS=4096`, `LLM_WORKER_TCB_BASE=3500`/`NOTIF_BASE=3600`/
  `BAND_STRIDE=32`, `LLM_BANDS_POPULATED` atomic; `agent_staged_pages`
  sums PT_LOAD spans + safetensors + stack; `agent_frame_budget`
  clamps to min(next band floor, populated LLM band floors,
  DRIVER_DOMAINS stage_slots, VIRTIO_DRIVER_FRAME_BASE) all ≥ base;
  the budget check is the second statement of `spawn_agent`, before any
  side effects — fail-closed; `LLM_BANDS_POPULATED.fetch_or` committed
  before the frame loop for Llm kind. Standing.
- **29.7d**: `named_exit` gate verified live in `main.rs`
  (`ran_exits && named_exit`, `exit != VCPU_RUN_EXIT_UNKNOWN`) — an
  all-UNKNOWN stream prints its own marker and does not satisfy the
  gate.

### Axis 8 — 30.6 honesty: clean

- `r30-k/NOTES.md` invocations are executable-shaped (verbatim build +
  QEMU block, accel/cpu/smp swap documented, per-leg pass criteria
  K-1..K-5, F-22-9 table updated — row 56 discharged, rows 71/73
  present). Explicitly self-labeled "Nothing in this file is evidence."
- Carries didn't drop a finding: F-30-05-1..5 + F-30-06-1 all in the
  ledger carries table with dispositions; DQ-28-7/DQ-29-7 re-affirmed
  OPEN verbatim; F-13/F-15 unchanged; 28.6 deferrals carried; I.3B
  HOLD unchanged; F-29-04/05/07 discharged upstream; F-22-9
  discharged; Buildroot→Alpine corrected.
- ABI rows 71/73 appended as **allocated-rows only** in
  `R0_E1_RING3_ABI_CONTRACT.md` — the `71–79 reserved` row splits into
  {71 ALLOCATED, 72 named-reserved for A-30-1, 73 ALLOCATED, 74–79
  reserved}; no prose edits elsewhere.
- `RING0_ROADMAP`/`HYPERVISOR_STATE` tails match reality (SVM runtime
  rows stay "host-gated (K)" verbatim; VMX unchanged).
- The `guest exit matrix observed` gate pins a NAMED exit
  (`named_exit`), and the r30-6 runner fail-gates the marker ever
  appearing under TCG — over-claim is actively detected, not merely
  absent.
- F-30-06-1 honestly recorded: first sweep run's `SYS_PROCESS_EXIT`
  refused `cspace destroy: cspace object overflow` (256-candidate
  preflight vs ~1 Ki live window frame caps); worked around in-band
  (`cnode_revoke` before exit, rc=0 observed), disposition recorded for
  the architect — not papered.
- The three `[TEARDOWN]` serial prints in `space.rs` are the declared
  kernel-side additive (flagged in the row as outside listed lane
  files — disclosed, and they're the sole mechanism for §9/§9.5 serial
  evidence).
- `r30_6` pins substantive: refused-ops currency cleanliness
  (`run_cpu_mask`/`flush_cpu_mask` stay 0 after refused RUN/lifecycle
  ops), `record_run_cpu` `is_ok`-gate source pin, never-entered
  rank-order teardown, r30-k/carries/doc-tail/ABI-row structural pins,
  runner-chain pin.

## Adversarial checklist disposition

| Probe | Result |
|---|---|
| reg-id off-by-one at `VCPU_REG_END` | clean — `from_u64(id)` is total: `id >= END(19) → None`; `ALL[i].as_u64()==i` dense by construction; wire-evidenced refusal |
| op dispatch gaps | clean — ops 0–3 handled, ≥4 → `InvalidArgument` (wire-evidenced: `vcpu_regs op`) |
| interval arithmetic overflow | clean — `checked_add` on both endpoints; `pages ≤ u32::MAX` makes `len·4096` non-overflowing |
| prefix-commit livelock | clean — cap-invalid = hard error (caller breaks), phys-gap commits ≥1 page; `while mapped < n` loop bounded by `broke` |
| tracker exhaustion mid-map | clean — `is_full()` preflight precedes all backend writes; interior-unmap under full tracker refuses pre-backend (pinned; consequence = N6) |
| door ops on dying/entered vcpus | clean — `CAP_SPACE` → latch order mirrors `vcpu_pause`; `dying → VcpuDying`, non-`Parked → VcpuNotParked` |
| currency-record writes on refused ops | clean — `record_run_cpu` is `result.is_ok()`-gated (`vm.rs:1175`); teardown masks read `0x0` on serial; runner fail-gates non-zero masks |

## Per-ledger-row evidence audit

| Row | Claim | Audit result |
|---|---|---|
| 30.4 | vbridge contract + shared consts + bijection pins, 1761/0/19 | Accurate — consts/codec verified (axis 6); token-bijection real; N8 notes the value-level gap verified manually |
| 30.1 | SYS_VCPU_REGS door, 1780/0/19, TCG 18-marker PASS | Accurate — serial chain verbatim in `r30-1-tcg.log` incl. kernel `[VM]` refusal reasons; DQ-30-1(b) verified in code (axis 2) |
| 30.3 | boot builders host-pinned vs real payload | Accurate — §1 table re-derived byte-for-byte on the box; all offsets/checksums correct (axis 5) |
| 30.2 | SYS_GMEM_MAP_RANGE, 1804/0/19, TCG 23-marker, `frames=976 intervals=2` | Accurate — `r30-2-tcg.log` shows `window frames=976`, `mapped=976 intervals=2`, overlap refused with kernel ERR line on the wire, head+tail+interior unmap ok (axis 3) |
| 30.5 | BLK-CONF v2, blk-conf 10/0, loopback 21/21, TCG 6/6 `pinned_match` @20+1FAIL | Accurate — all 6 tables md5-identical to `native-tcg.txt`; FAIL row + `verdict=FAIL` honest; `busy_gate=exactly_once` per iteration; F-30-05-1..5 verbatim (axis 4) |
| 30.6 | sweep + K-record + carries + tails, 1812/0/19, TCG 35/35, F-30-06-1 | Accurate — host suite re-run green **1812/0/19** on this tree; serial carries the full 35-marker chain + teardown masks `0x0` + expected gmem quarantine; F-30-06-1 verbatim in `r30-6-sweep.cmd.txt`; r30-k executable-shaped; ABI append allocated-rows only (axis 8) |

## Dead axes

Checked, nothing found: refusal ordering at every door (cap type →
WRITE → CDT → object → latch), `unmap_frame_translations` consumer
semantics preserved under intervals, hpa-snapshot bijection argument
(frames ↔ phys pages disjoint-carve), staged-inject consumption order
(`irq_injection.pending_vector` consumed at entry, cleared-or-rearmed),
`sysenter`/`int` alternate door paths unaffected, K-leg runner shape
substitution (accel/cpu/smp swap documented with `-smp 1` fallback),
e820 overlap sanitize reliance (reserved-wins is documented Linux
behavior; the band is also outside the kernel's way), sent-clobber
edge cases in `vbridge` `validate_frame` boundary arithmetic (±1
pinned), expected-file staleness (all 6 TCG extractions byte-identical),
`AGENT_FRAME_STRIDE` arithmetic recompute (29.7c verified standing).

## Residuals / suggested (non-blocking) follow-ups

1. Comment-pass sweep: the N1 miscount ("14"→"15"), N5 doc
   contradiction ("unchanged reg_id"→"0 for writes"), and N3/N4 stale
   labels — all one-line doc/comment edits for a future hygiene lane.
2. N6 carry row: frame-retained-under-full-tracker-interior — suggest
   pairing with F-30-06-1 in a Phase-31+ "bounded-resource teardown"
   disposition (interval coalescing or a drain path).
3. N7: `BzImage::parse` could refuse `version < 2.15` or have
   accessors honor `hdr_end` — a one-line gate if a second payload is
   ever admitted.
4. N8: extend `r30_4` with per-op value + min-payload pins — cheap,
   closes the manual-verification gap permanently.
5. N9: ARCH-DECISION-3 DQ-LDD-4 amendment queue (architect-owned; the
   correction is already recorded in ROADMAP/phase-11_5).

## Gates re-run on the lane tree

- `cargo check -p veridian-kernel --target x86_64-unknown-none` —
  **green** (from repo cwd per sidecar convention).
- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — **1812 passed / 0 failed /
  19 ignored** + doctests — matches the recorded 30.6 head count
  exactly.

**No fixes applied — read-only review; the report is the deliverable.**
