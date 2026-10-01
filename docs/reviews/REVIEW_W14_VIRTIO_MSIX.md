# REVIEW -- w14-virtio-msix (hostile independent review)

Lane under review: `feat/w14-virtio-msix` (PR #179), impl head
`f05c0faa0`. Review head: the lane tip **fused** with
`origin/wave1/integration` tip `8331c706f` (carrying
w15-initramfs-console + the w13-pci-hostbridge rev/corr pair) --
merge `5eac65741` + resolution commit `f9d4c532f`, OURS-additive
conflict resolution (TRACK-U rows + lib.rs admits unioned; the
`linux_leg.rs` write/read arms took wave1's byte-lane partition
with impl's `w14_*` census calls re-inserted at the virtio slots --
rng re-seated at slot 3 behind the host bridge's slot 2).

Method: every lane claim re-derived against committed artifacts --
zero trust. Source files (`vmm_smoke/src/boot/consumer.rs`,
`vmm_smoke/src/virtio/pci.rs`, `vmm_smoke/src/linux_leg.rs`), the
160,253-line carrier log
(`kernel/logs/w14-virtio-msix/carrier-release.host-smp1-m768.log`,
sha256 `f6e25a7e95c632ad73fb23ce6ab4774ae9fa38baa167c704c96afca3e99649fc`),
the impl sidecar, ADR, lane doc, TRACK-U row, and the pin file were
each read/driven independently. The MSI/MSI-X field map was
re-derived against the real format (PCI MSI address/data layout and
the kernel-programmed x2APIC form: `DestID[7:0]` at
`addr[19:12]`, `DestID[31:8]` at `addr_hi[31:8]` = `addr[63:40]`,
`addr_hi[7:0]` reserved, `virt_destid_8_14` at `addr[11:5]` --
Linux `x86_msi_msg_addr_lo`/`_hi`).

## Scope of the claim

Virtio MSI-X delivery end-to-end for blk `0x1042` / net `0x1041` /
rng `0x1044`: the models' pre-existing `InjectDecision` outcomes
now ride `con::Lapic::msi_write` (the `0xFEE0_0000` message window,
destination + delivery-mode decode, dispositions partition,
latent-under-disabled latch), the leg funnels every service loop's
`step.irq` through `w14_deliver`, the `W14Msix` census counts cfg
traffic / BAR probes / cap writes / vector assignments / poll-diffed
table+PBA writes / decision outcomes / sink dispositions, and the
drain attributes MSI-sourced deliveries via `take_ipi_kind` /
`IpiSrc::Msi` (`msi_delivered`).

## Re-derivation per axis

### 1. The MSI sink -- `con::Lapic::msi_write` (the lane's core claim)

Verified against the real MSI message format:

- Window: `(addr >> 20) & 0xFFF != 0xFEE -> NonApic` -- correct
  (`0xFEE0_0000..=0xFEEF_FFFF`).
- Data: `data[7:0]` vector, `data[10:8]` delivery mode,
  `data[15]` trigger level -- correct field map.
- Address (xAPIC): `addr[19:12]` dest8, `addr[3]` RH, `addr[2]` DM
  -- correct field positions.
- Malformed partition: level-trigger on non-INIT, reserved DM 3,
  DM 6 (SIPI -- illegal for MSI, correct vs ICR where SIPI is a
  real send), `vector < 16` on Fixed/Lowest -- correct partition,
  and the malformed *count* does not gate the latch (spec-edge
  mirroring of `note_icr`).
- Disposition precedence -- nonapic -> illegal -> undecoded ->
  remote -> parked -> latched -- mirrors `note_icr` exactly; every
  offered message lands in exactly one bucket (`seen` = partition
  sum).
- `dest_targeted` extraction: the physical/logical arms moved
  verbatim out of `icr_self_targeted`; xAPIC callers pass
  `(icrh >> 24) & 0xFF`, x2APIC callers the full field -- identical
  semantics.
- Latch discipline: `ipi`/`nmi_pending` set unconditionally on
  dest=Bsp (records under a disabled unit, stays latent), consume
  gated on `icr_enabled()` at `pending_ipi`/`take_*` --
  F-W13SIPI-REV-1 mirrored correctly.
- `IpiSrc` attribution: `ipi_from_msi` rides the single-slot
  latch, clears on ICR sends and on consume; `take_ipi_kind()`
  returns `(vector, src)`.

**Two decode defects found here** -- F-W14MSIX-REV-1/2, findings
below.

### 2. `W14Msix` census -- exists, field-by-field honest

- `cfg_rd`/`cfg_wr`: bumped in each virtio arm of the fused CFC
  dispatch (blk 0 / net 1 / rng 3 behind `w11_present`/`w12_present`/
  `w13_present`), adjacent to `w13_pci.*` counting -- every
  dispatched access counted once per device ledger.
- `bar_probe`/`bar_commit`: `w14_cfg_field` splits the
  all-address-bits dword write (`size == 4 && v == u32::MAX`) from
  commit writes on `0x10..0x28` dword-aligned offsets; sub-dword
  writes land in neither (a named coarse gauge -- honest).
- `capwr`: head offset inside `CAP_MSIX_OFF..+12` counts the write
  attempt (RO lanes still counted as traffic -- named as observed
  writes, not effects).
- `vec_prog`/`vec_last[5]`/printed `vec=<c>,<q0>,<q1>`: transitions
  to non-`MSIX_VECTOR_NONE` values counted once each; the covered
  index set (config + up to 4 queues) covers every function on this
  leg (nvec = NQ+1 <= 3).
- `tbl_wr`: a per-exit 18-dword shadow diff of the pinned BAR3 page
  (4 entries x 4 dwords + 2 PBA dwords) -- BAR3 is committed guest
  RAM, so the diff IS the honest write evidence; PBA dwords the
  model itself wrote are counted under the "table/PBA" name --
  honest per the printed/ADR naming.
- `tbl_rd`/`pba_set`: folded from the model's own `Cell` counters
  (`msix_tbl_rd` on every `msix_table_entry`, `msix_pba_set` on
  every `set_pba_bit`) -- snapshot-assign, monotonic source.
- `en`/`fm`: last-polled `msix_enabled()`/`msix_function_masked()`
  snapshots -- named as snapshots in the doc.
- `dec=<i>,<m>,<u>,<d>`: the four `InjectDecision` outcomes off the
  `step.irq` door; `msi=<lat>,<na>,<rm>,<ud>,<il>,<pk>`: the six
  `MsiOutcome` buckets the sink returned.

**Two edge findings** -- F-W14MSIX-REV-3 (vec_last seed) and
F-W14MSIX-REV-4 (NMI-leg attribution gap), both minor.

### 3. `w14_deliver` funnels every service loop -- verified

Call sites at linux_leg.rs:1546 (blk `w11_service`), :1633 (net
`w12_service`), :1687 (net-rx `w12_service_rx`), :1777 (rng
`w13_service`) -- all four loops route `step.irq` through it. The
`Inject{addr,data}` arm calls `lapic.msi_write` and buckets the
outcome; `Masked`/`Unmapped`/`Disabled` count by name; `None` is a
non-decision. `raise_config_irq`/`service_doorbell` have **no live
call sites** on this leg -- no second delivery door exists; the
pre-lane `vm_inject_interrupt(data as u8)` form is gone from the
virtio IRQ path (survives only in the doc comment). The remaining
`vm_inject_interrupt` sites are the IF-gated drain (the single
injection door every latch feeds) and the fault-reflection arm --
neither is a device-IRQ path.

### 4. `msi_delivered=0` honest -- verified against the log

- `cfg=5,0` / `cfg=4,0` / `cfg=4,0` (blk/net/rng): reads reached the
  virtio dispatch arms (5/4/4), **zero** writes landed -- consistent
  with the guest's PCI subsystem initializing (`PCI: Using
  configuration type 1 for base access` :112485, host-bridge
  windows/E820/IRQ-routing/CLS lines through :139815) and then the
  triple-fault halt class closing the run before any function was
  programmed. The `pci 0000:` per-device class is absent log-wide
  (parked verbatim by the lane doc).
- `bar=0,0 capwr=0 en=0 fm=0 vec=0xffff x3 vprog=0 tblwr=0 tblrd=0
  pba=0 dec=0,0,0,0 msi=0,0,0,0,0,0` -- every ledger field zero;
  `w14 done: msi_delivered=0 msi_seen=0` consistent (no decisions
  offered, none seen at the sink).
- "Enumerated without binding" is supported by the read counts
  reaching all three virtio arms; the deeper "enumeration completed"
  phrasing is loose -- the parked `pci 0000:` absence is named
  verbatim, so the claim reads honest-as-bounded.

### 5. MSI-X capability + BAR sizing -- verified on the model

- Cap `0x11` at `CAP_MSIX_OFF=0x40` heads the chain
  (`cfg[CFG_CAP_PTR]=0x40`, `next=0x50` -> common cap); msg_ctrl
  `table_size` field = `nvec-1` = NQ (queues + config vector).
- Table field: `BIR=3`/offset 0; PBA field: `BIR=3`/offset
  `0x800` (`MSIX_PBA_OFF | 3`); `MSIX_BAR_BYTES=0x1000`.
- The 0xFF-probe protocol is honored on every decoded BAR: the
  all-address-bits write arms `bar_probe[owner]`, reads return
  `~(size-1) | type_bits`, and the commit write stores the base
  (`msix_bar_base()` tracks it).
- `msix_decide` partition: `Unmapped` (NONE or out-of-range vector)
  -> `Disabled` (`!msix_enabled || !mem_decode`) -> table read ->
  `Masked` (entry masked or function masked -> `set_pba_bit`) ->
  `Inject{addr,data}` -- spec-faithful ordering.

### 6. Evidence pairing -- clean

- Carrier log: 160,253 lines, sha256
  `f6e25a7e95c632ad73fb23ce6ab4774ae9fa38baa167c704c96afca3e99649fc`
  -- matches the sidecar verbatim; terminal marker
  `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` at :160253.
- Census lines verbatim at :160248-:160251; `w4 run done:
  exits=30899` at :160242; the present lines at :5252-:5254.
- The sidecar's TIMESTAMP/RUNNER/BASE/VERDICT/GATES/EXPECTED-RED/
  RESULT sections all pair; its own drift classes (impl's rows
  literal, `take_ipi`/`take_ipi_kind` anchors at the fused head)
  are classified, not hidden.

### 7. Zero kernel/src bytes -- verified

`git diff e42c2a603 f05c0faa0 --stat -- kernel/src shared/` is
empty; the lane's footprint is `vmm_smoke/` (+ `init/src/loader.rs`
stage_span re-aim 3975 -> 3976, tagged, demand re-measured on the
built union ELF: 88 = 79 PT_LOAD + 8 stack + DDENV), the pin file,
docs, TRACK-U, `.gitignore`, sidecar, log.

## Findings

| # | Sev | Finding | Defect pin |
|---|-----|---------|-----------|
| F-W14MSIX-REV-1 | M | **The redirection-hint bit bypasses destination-set membership.** `msi_write` resolves `addr & 0x8 != 0` to `IcrDest::Bsp` unconditionally -- the set is never decoded. RH selects the lowest-priority agent *within the decoded destination set*; set membership must still gate. A well-formed message with RH=1 and a destination set that excludes the BSP (physical `dest8 != BSP`, or a logical mask missing the BSP bit) latches onto the BSP anyway -- silent misdelivery, and the `remote` disposition the message should land in counts `latched` instead. The `dest_targeted` decoder sits one arm away and goes unused on this path. Correct state: decode the destination set first (DM + dest field through the shared decoder); RH then picks lowest-priority inside the set -- a set without the BSP resolves `Remote` (on a lone-vCPU model the degenerate shortcut is only valid when the set contains the BSP). | `defect_m_w14msix_rev1_rh_bypasses_dest_set` |
| F-W14MSIX-REV-2 | m | **The x2APIC DestID extraction is off by a nibble.** The doc comment claims `addr[59:36]` carries `DestID[31:8]` ("the VT-d compat-MSI layout"). The kernel-programmed x2APIC layout places `DestID[31:8]` at `addr_hi[31:8]` = `addr[63:40]` with `addr_hi[7:0]` reserved (Linux `x86_msi_msg_addr_hi`); the compat-format extended-id alternative uses `addr[11:5]` -- neither is `addr[59:36]`. The decode reconstructs `DestID[7:0] | (DestID[27:4] << 12)`: it drops `DestID[31:28]` and folds `addr_hi`'s reserved byte into the destination. On this model (BSP id 0) every nonzero canonical DestID still resolves `Remote`, so dispositions coincide by accident -- but the field map is wrong vs spec: a message to DestID >= 2^31 (e.g. `addr_hi = 0x8000_0000`) latches onto the BSP, and one with `addr_hi[7:0]` reserved bits set counts `Remote` instead of `Bsp`. Correct state: `dest32 = dest8 | ((addr >> 32) & 0xFFFF_FF00)` -- `addr_hi[31:8]` widens the id, `addr_hi[7:0]` ignored. | `defect_m_w14msix_rev2_x2apic_dest_field_map` |
| F-W14MSIX-REV-3 | n | **`vec_last` seeds `[0; 5]` via `#[derive(Default)]` -- colliding with a valid table index.** The vector-assignment census counts transitions where `*v != vec_last[i]`, so a function whose first assignment is table index 0 *before the first `w14_poll`* silently escapes `vec_prog` (0 == 0 is no transition). Unreachable on this leg in practice (the poll runs every serviced exit from boot, long before any guest vector write), but the shadow's seed must be the unassigned sentinel, not a valid index. Correct state: `vec_last` seeded `[MSIX_VECTOR_NONE; 5]` (explicit init or a `Default` impl). | `defect_n_w14msix_rev3_vec_last_seed` |
| F-W14MSIX-REV-4 | n | **`msi_delivered` is blind to the NMI leg.** `take_ipi_kind` attributes only the `ipi` latch (`IpiSrc::{Icr,Msi}`); a delivery-mode-NMI message latches `nmi_pending` with no producer flag and drains through `take_nmi` -- counted `msi_lat` at the sink, delivered via the NMI door, and never counted in `msi_delivered`. The `w14 done:` line's claim ("MSI-sourced vectors the drain consumed") under-reports by every NMI-mode delivery. Correct state: producer attribution on the NMI leg too (e.g. `nmi_from_msi` + `take_nmi_kind` counted at the drain), or the census line renamed to name the exclusion. | `defect_n_w14msix_rev4_nmi_src_unattributed` |

## Verdict

**REVISE -- 0c/1M/1m/2n.** Every headline claim re-derives true:
the MSI window/data/address decode is the real field map on the
xAPIC path, the dispositions partition is faithful (each offered
message lands in exactly one bucket), the four service loops share
one door, `msi_delivered=0` is honest against a guest that never
programmed the functions, the cap chain/BAR sizing/table+PBA are
correct, evidence pairs verbatim, and the lane carries zero
`kernel/src`/`shared` bytes. The defects are decode-fidelity and
census-edge issues inside the new sink: the RH arm skips the
destination-set decode entirely (a real misdelivery path), the
x2APIC widened-id field is read off by a nibble (latent on this
id-0 model), and two ledger edges (`vec_last` seed, NMI-leg
attribution) slightly under-honest the census.

Expected-red at this head: the four `defect_*_w14msix_rev*` pins,
plus the usual integrator-owned census-drift class (TRACK-U `| `
row literals on sibling pins, `users` recount +1 -- this file joins
the central table, `r_w14_virtio_msix`'s `rows == 586` literal at
the fused head). Classified in
`kernel/logs/solo-integration/rev-w14-virtio-msix.cmd.txt`, not
chased.

## Corrective sketch

A `corr-w14-virtio-msix` lane closes all four pins with zero edits
to this file or this doc: gate the RH arm on set membership through
`dest_targeted` (dest first, RH arbitration inside the set); read
the x2APIC widened id at `addr[63:40]` (`(addr >> 32) &
0xFFFF_FF00` | dest8, `addr_hi[7:0]` ignored); seed `vec_last` at
`MSIX_VECTOR_NONE`; and attribute the NMI leg's producer
(`nmi_from_msi` + `take_nmi_kind`, consumed at the drain, counted
into `msi_delivered` -- or rename the field to name the exclusion).

## Corrective addendum (corr-w14-virtio-msix)

All four findings are resolved on `corr/w14-virtio-msix` by the
corrective lane -- ledger `docs/tracku/W14_CORR_VIRTIO_MSIX.md`.

| id | status | closure |
|----|--------|---------|
| F-W14MSIX-REV-1 | CLOSED | The `addr & 0x8` -> `IcrDest::Bsp` shortcut is removed; RH=1 decodes the destination set through the same `dest_targeted` as RH=0 and the hint arbitrates lowest-priority inside the set. A set without the local APIC resolves `Remote` and counts `msi_remote` honestly. |
| F-W14MSIX-REV-2 | CLOSED | The widened DestID is read at the kernel-programmed `addr_hi[31:8]` window: `dest8 | ((addr >> 32) as u32 & 0xFFFF_FF00)`; `addr_hi[7:0]` is ignored, DestID[31:28] survives. |
| F-W14MSIX-REV-3 | CLOSED | `vec_last` seeds `[MSIX_VECTOR_NONE; 5]` through the `w14_msix()` constructor for `w14_blk`/`w14_net`/`w14_rng`; a first index-0 assignment now registers in `vec_prog`. |
| F-W14MSIX-REV-4 | CLOSED | The NMI leg carries producer attribution -- `nmi_from_msi` flags MSI-sourced `nmi_pending` latches (cleared on ICR latches and on consume); the drain counts them into `w14_msi_inj`/`msi_delivered` beside the `ipi` leg. |

Defect pins: `defect_m_w14msix_rev1_rh_bypasses_dest_set`,
`defect_m_w14msix_rev2_x2apic_dest_field_map`,
`defect_n_w14msix_rev3_vec_last_seed`,
`defect_n_w14msix_rev4_nmi_src_unattributed` -- all assert the
correct post-fix state and flip green on this lane with zero
edits to this file. Verdict carried: REVISE resolved, 0c/1M/1m/2n
all dispositioned.
