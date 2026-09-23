# AUDIT-REPORT-SYSCALL-1 — the seventeenth external adversarial audit cycle

**Lane:** `audit/syscall-1` (audit-syscall-1). Audited tree `274ca13c` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`,
`bootloader/`, `shared/` — this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_sys_audit1.rs`, the README tally row, the
`| audit-syscall-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/SCHED/
MEM/VIRT/ARCH/BOOT/ULIB/COMP cycles.

**Verdict:** `findings-filed` — **0c/0M/3m/2n** — F-SYS-1-1..5 plus
notes A-SYS-1-1..5. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| door census (number→arm mapping, aliasing, gaps, return-word discipline) | `kernel/src/syscall/abi.rs`, `kernel/src/syscall/mod.rs` `dispatch` match | `conformant` — 77 allocated numbers, 75 dispatch arms (67\|68\|69 share one arm), all allocated doors armed; `_` → `u64::MAX`; Rust `match` makes dropped return words unrepresentable |
| argument validation per class | every `SYS_*` arm in `kernel/src/syscall/mod.rs` + `helpers.rs` decoders | `findings-filed` — F-SYS-1-3 (unchecked `as` narrowing), F-SYS-1-5 (sentinel collision); A-SYS-1-1/2 |
| error-encoding discipline | every arm's refusal path vs the `SYS_ERR_*` alphabet | `findings-filed` — F-SYS-1-1 (six silent-success copyout legs), F-SYS-1-4 (`0` on malformed device); all other refusals typed or documented-`MAX` |
| register hygiene on return | every `frame.rXX =` write + peer-frame delivery legs + asm fastpath | `findings-filed` — F-SYS-1-2 (r14 echo); F-22-2 (r13=0), F-ULIB-1-1 (badge) fixes intact |
| wire-shape vs manifest | `shared/src/syscall_abi.rs` door table vs the armed set | `conformant` — no hidden door, no orphan manifest row; A-SYS-1-4 (feature-gated arm set vs silent manifest) |
| adjacent machinery a door's contract crosses | `kernel/src/syscall/helpers.rs`, `mm/usercopy.rs`, `kernel/src/sched/scheduler.rs` (pairing/consume flags), `kernel/src/arch/x86_64/syscall.rs` (frame push-order + fastpath), `cap/space.rs` (gmem/dma/vm doors), `vm.rs` (`gmap_perms_from_bits`), `libveridian/src/syscalls.rs` (caller-side contract) | `findings-filed` via the door arms they serve; machinery itself `conformant` |

## B. Surface dispositions

### Door census — CONFORMANT

`abi.rs` allocates `SYS_*` numbers 0–79 (80 slots). Numbers 72, 78, 79 are
never allocated; 67–69 are `SYS_DMA_RESERVED_*` and share one arm that
returns `SYS_ERR_DMA_UNSUPPORTED` — both divergences are documented in
the frozen manifest (`shared/src/syscall_abi.rs:117`: "67–69 return
SYS_ERR_DMA_UNSUPPORTED; 72, 78–79 return `u64::MAX`"). The dispatch is a
single `match syscall_num` over 75 arms ending `_ => { serial; u64::MAX }`
(mod.rs:6266-6269): every number a caller can encode lands either a real
arm or the generic-`MAX` default — **no gap hits a default-arm success**,
**no arm drops its return word** (Rust arms must produce `u64`; the value
returns through live RAX while `syscall_entry`'s `add rsp,8` skips the
saved-RAX slot — verified against `arch/x86_64/syscall.rs` push order).
Number aliasing exists only as reserved-name dual consts
(`SYS_DEVICE_RESERVED_71 == SYS_VCPU_REGS`, 73/74/75/76/77 likewise) —
one number, one arm, two names; documented. The preamble machinery is
uniform: `record_syscall`, `r01e_note_user_entry`, `tcb.syscall_frame`
publish, `arm_ipc_timeout_from_frame` (R15 µs — IPC doors only, the
non-IPC arms refuse an armed R15 by contract), and the `iommu-program`
`drain_faults()` gate for the 60..=69 DMA band.

### Argument validation per class — findings-filed

The doors that dereference userspace all route through the armed-window
usercopy primitives — `SYS_SEND`/`SYS_CALL` extra words
(`copy_from_user` on r8 with `extra_words <= 7` + null check),
cap-CPtr arrays (`resolve_send_caps` bounds `num_caps <= 3`, null check,
copy under `CAP_SPACE`), `SYS_PRINT` chunked `copy_from_user` (≤4096),
`SYS_POLICY_INJECT` `copy_from_user` on the rules struct, every
`RecvOutput`/`FaultSnapshotAbi` via `write_recv_output*`/`copy_to_user*`
under `vspace_registration_state_at` + leaf USER|WRITABLE consults. No
arm dereferences a frame field raw. `try_from` decodes where a bounded
integer crosses: `usize::try_from` for slots (MINT/COPY/MOVE/VM_CREATE/
VCPU_CREATE/DERIVE_GMEM/DMA_DOMAIN_CREATE/VIRTIO_BIND),
`u8::try_from` for DMA_MAP perms (:6029), `decode_priority` for
SET_PRIORITY (`helpers.rs:125`), `u16::try_from` vector in
INTERRUPT_BIND (`r#try`), `gmap_perms_from_bits` reserved-bit rejection
in GMEM_MAP/GMEM_MAP_IOMEM. The class **missed** the narrowing `as`
casts — F-SYS-1-3 — and the IOPORT_ENABLE record uses a `(0,0)`
sentinel a legal claim can equal — F-SYS-1-5.

Reserved-arg posture: `SYS_DEVICE_CLAIM` strictly zero-checks
r9/r12/r13/r14/r15 (`SYS_ERR_CLAIM_INVALID`); `SYS_TCB_FAULT_REPLY`
validates `PATCH_CONTEXT` mask bits and zero-excluded args;
`SYS_TCB_FAULT_GET_SNAPSHOT` checks rdx/r10/r8/r9/r12; most other doors
ignore reserved registers per the manifest's "reserved — ignored,
callers pass 0" rows — asymmetric but documented (A-SYS-1-3).

### Error-encoding discipline — findings-filed

The alphabet is `u64::MAX` generic + 19 typed `SYS_ERR_*` codes
(IPC_TIMEOUT/IPC_COPYOUT/VM_*/DMA_*/RECLAIM_RETAINED/OBJECT_DESTROYED/
DEVICE_*/CLAIM_INVALID/MSI_*/IPC_CANCELLED — abi.rs). Refusals are
uniformly `MAX` or typed; `SYS_CNODE_REVOKE` reports retained objects
via `SYS_ERR_RECLAIM_RETAINED` success-with-information (A-19-5). The
one family that defined a typed code for its own failure mode and then
doesn't return it — the six same-frame `SYS_REPLY_RECV` consume legs —
is F-SYS-1-1. The one bare-`0` refusal left after F-VIRT-REV-1-4's
sweep — `SYS_VIRTIO_READ_ISR`'s `isr_cfg=None` arm — is F-SYS-1-4.
`SYS_VSPACE_CREATE` returns the PML4 phys as the vspace handle —
documented ABI row (`shared` :68, `pml4 / MAX`), consistent with the
cap model's phys-in-`object_ref` convention — A-SYS-1-5.

### Register hygiene on return — findings-filed

The peer-frame write census (mechanical): delivery legs write
rdx=label, rsi=sender_tid/word0, rdi=badge, r8=more-flag, r9=deposited
count (F-ULIB-1-4 — deposited not declared), r12=cap_slots[0]/0,
r13=0 (F-22-2 — "pass 0, do not echo the caller's stale register").
VCPU_RUN writes rdx/r8/r9 (encoded exit), GMEM_MAP_RANGE rdx=pages,
VCPU_REGS rdx=value, DMA_DOMAIN_GETFAULT rsi/rdx/r10, DEVICE_CLAIM
rdx=generation, MSI_BIND rdx/r8, DEVICE_CFG rdx=dword — all documented
output registers. The badge-provenance class holds: `delivered.badge =
endpoint_cap.badge` stamps the SENDER's cap badge (a-ulib-corr), never
the receiver's own. One field still echoes the caller's register into
the woken peer: r14 — F-SYS-1-2. The asm fastpath writes only
rax/rsi/rdi/rdx and never touches r13/r14 (arch `try_fastpath_lookup`),
which both proves the intended shape and creates the divergence the
finding names.

### Wire-shape vs manifest — conformant (with note)

Every manifest row has a handler; every armed door has a manifest row.
The arm set narrows under cargo features (`vspace-map-anon`, `virtio`,
`pci-program`, `iommu-program`, `hypervisor-*`) — a manifest-listed door
can compile out entirely, in which case it lands on `_`/`MAX` or a
feature-stub `MAX` — fail-closed either way, but the manifest never
names the feature mapping (A-SYS-1-4). `abi_gates` pins the twin
constant sets.

## Findings

#### F-SYS-1-1 (m) — the six same-frame SYS_REPLY_RECV consume legs drop the typed `SYS_ERR_IPC_COPYOUT` the ratified C3 contract demands at "EVERY copyout site"

**surface:** error-encoding discipline — `kernel/src/syscall/mod.rs`
SYS_REPLY_RECV arm

**stream:** `SYS_REPLY_RECV` (door 34) pending/consume legs

**reach:** any thread calling `SYS_REPLY_RECV` with pending IPC to
consume and a nonzero r14 out-ptr whose buffer fails `copy_to_user`
(its own vspace).

**bound analysis:** the manifest's C3 clause is unconditional —
"`SYS_ERR_IPC_COPYOUT` … This holds at **EVERY copyout site** —
receiver-context (`SYS_RECV`) and sender-context … alike; a woken
thread never observes a success shape over an unwritten buffer"
(`shared/src/syscall_abi.rs:441-447`). The peer-frame legs honor it:
`SYS_CALL`'s delivery into a REPLY_RECV-blocked server writes
`rx_frame.rax = SYS_ERR_IPC_COPYOUT` (mod.rs:3489), and
SYS_REPLY_RECV's delivery into a blocked client writes
`tx_frame.rax = SYS_ERR_IPC_COPYOUT` (mod.rs:3876, :3935). SYS_RECV's
own two sites return the code (mod.rs:627, :717). But the six legs
where the running server consumes queued/pending messages directly —
`let rx_out_ptr = frame.r14;` at mod.rs:4065, :4165, :4323, :4381,
:4531, :4588 — run `write_recv_output(rx_out_ptr, …)`, log the error
(`"[SYSCALL] SYS_REPLY_RECV copy_to_user failed: {}"`), then write the
register report (`frame.rdx`/`rsi`/`rdi`/`r8`/`r9`/`r12`) and return
`message.words[0]`/`pending.message.words[0]` — a full success shape
over an unwritten buffer. The register report carries word0 + label +
badge + count + cap_slots[0] only: `words[1..8]`, `cap_slots[1..3]`,
and the `length`/`extra_caps` fields exist solely in the failed
copyout — a message with extra words or 2–3 caps is silently
truncated, and because C3 deposits caps before the copyout, the
committed cap slots land in the server's CSpace unnameable (r9 tells it
a count, r12 names only slot 0).

**severity + trigger sketch:** **minor.** Self-inflicted — the server
must pass a bad r14 — but the contract is ratified ABI text and the
failure is silent at the one layer the caller cannot audit: the message
is gone, caps are installed-but-unnamed, and the return word says
success. Trigger: a server whose out-buffer VA is unmapped/faulted
between calls (stack reuse, shared-window teardown) consumes a queued
cap-bearing client message; the caps enter its CSpace anonymously.

**owner suggestion:** in each of the six legs, propagate the
`write_recv_output` `Err` to `return SYS_ERR_IPC_COPYOUT` (or set the
frame's RAX slot to it) after the serial line — the peer legs already
show the shape. Audit lane does not fix.

#### F-SYS-1-2 (m) — peer-frame `r14` echoes the caller's out-pointer into the woken peer's restored registers — provenance fix stopped one field short

**surface:** register hygiene on return — `kernel/src/syscall/mod.rs`
delivery legs

**stream:** `SYS_CALL` delivery + `SYS_REPLY_RECV` reply delivery

**reach:** every successful CALL delivery to a REPLY_RECV-blocked
server and every successful REPLY_RECV reply to a blocked client —
i.e. the normal IPC fast paths, not an edge case.

**bound analysis:** three legs write the *caller's* r14 into the
*peer's* saved frame: `rx_frame.r14 = frame.r14` at mod.rs:3513
(CALL → reply_recv server), `tx_frame.r14 = frame.r14` at mod.rs:3895
(reply → non-CALL leg) and :3947 (reply → CALL client). r14 is the
caller's `RecvOutput` out-ptr — a VA meaningful only in the caller's
vspace. The woken peer's userspace resumes with a foreign pointer in
a register the manifest lists as an *input* of the caller, not an
output of the peer. The same blocks zero r13 under F-22-2's own
comment "pass 0, do not echo the caller's stale register" — the
provenance rule was applied to r13 and missed r14, which carries the
same stale-caller-value shape. The asm fastpath
(`arch/x86_64/syscall.rs` CPU_LOCAL targets write rax/rsi/rdi/rdx
only) preserves the peer's own r14, so the two delivery paths disagree
on what r14 a woken peer sees — an observable fastpath/slowpath ABI
divergence.

**severity + trigger sketch:** **minor.** A REPLY_RECV server resumed
by a CALL reads the client's out-ptr VA in its r14; a client resumed
by a reply reads the server's r14. The values are user VAs — not
dereferenceable cross-domain — but they are cross-domain disclosures
of where the peer parks its IPC scratch buffer, and the clobber breaks
any peer-side code that expects r14 to survive an IPC call unchanged
(the manifest never lists r14 among the written outputs).

**owner suggestion:** leave `peer_frame.r14` untouched (peer keeps its
own out-ptr — the fastpath's actual behavior) or write `0` beside the
r13=0 line, in all three legs. Audit lane does not fix.

#### F-SYS-1-3 (m) — door arguments narrowed by bare `as` casts, bypassing the family decoders the sibling doors use

**surface:** argument validation per class — `kernel/src/syscall/mod.rs`

**stream:** GMEM_MAP_RANGE, VIRTIO_SET_STATUS/SETUP_QUEUE/NOTIFY,
VM_INJECT_INTERRUPT/VM_SET_MSR_INTERCEPT/VM_SET_IO_INTERCEPT

**reach:** any holder of the respective caps (GuestMemory WRITE,
VirtioDevice WRITE, Vm WRITE) passing an out-of-range argument in the
truncated register.

**bound analysis:** the dispatch layer's own convention for bounded
arguments is `try_from`/decoder refusal: `usize::try_from(frame.rdx)`
for slots, `u8::try_from(frame.r8)` → `SYS_ERR_DMA_INVALID` in
SYS_DMA_MAP (:6029), `decode_priority` (`u8::try_from`,
helpers.rs:125), `u16::try_from` for the interrupt vector, and
`gmap_perms_from_bits` (vm.rs:1166) which *rejects* reserved bits
(`bits & !0x7 != 0`). Against that convention these casts silently
truncate:

| door | line | arg | cast | effect |
|---|---|---|---|---|
| GMEM_MAP_RANGE | mod.rs:5976 | r10 perms | `as u8` | skips `gmap_perms_from_bits` — r10 bits ≥8 silently dropped (siblings reject them via `bits & !0x7`) |
| VIRTIO_SET_STATUS | mod.rs:5397 | rsi status | `as u8` | rsi=0x200 truncates to 0 → a device-reset write the caller never asked for; the door never range-checks the status byte |
| VIRTIO_SETUP_QUEUE | mod.rs:5119/:5120 | rsi queue_idx, rdx queue_size | `as u16`/`as u16` | queue_idx aliases mod 2¹⁶; and the IOVA leaf proof reads `frame.rdx` as **u64** (:5066 `queue_size = frame.rdx as u64`) while the hardware program truncates to u16 — the same register read two widths in one arm |
| VIRTIO_NOTIFY | mod.rs:5230/:5240 | rsi queue_idx | `as u16` | `armed_queue_idx != frame.rsi as u16` compares truncated values — rsi=`(k<<16)|q` aliases armed queue q and rings its doorbell |
| VM_INJECT_INTERRUPT | mod.rs:5823 | rsi vector | `as u8` | rsi=0x100|N injects vector N — no range check against the 0..255 vector space |
| VM_SET_MSR_INTERCEPT | mod.rs:5840 | rsi msr, rdx flags | `as u32`/`as u8` | an MSR index ≥2³² or flags ≥2⁸ silently alias a different MSR/flag set |
| VM_SET_IO_INTERCEPT | mod.rs:5855 | rsi port, rdx flags | `as u16`/`as u8` | same for a port ≥2¹⁶ |

None cross a trust boundary stronger than the cap already grants (the
callers own the device/VM), so the bound is confused-caller, not
confused-deputy — but the door layer itself has no narrowing
discipline, and SET_STATUS's truncation can drive a status byte
(reset) the caller demonstrably did not encode.

**severity + trigger sketch:** **minor.** A VMM passing
`vector = 0x1_0000_0020` injects IRQ 0x20; a driver passing
`status = 0x200` resets its device; a MAP_RANGE caller's
`perms = GMAP_PERM_READ | (1<<40)` maps READ instead of failing. All
reachable with a single register write; none escalate privilege beyond
the cap held.

**owner suggestion:** mechanical — replace each `as uN` on a door
argument with `uN::try_from` failing `u64::MAX`/typed code, and route
MAP_RANGE's r10 through `gmap_perms_from_bits` like its siblings.
Audit lane does not fix.

#### F-SYS-1-4 (n) — `SYS_VIRTIO_READ_ISR` returns a clean `0` ISR byte on a malformed device — the F-VIRT-REV-1-4 typed-refusal sweep missed this arm

**surface:** error-encoding discipline — `kernel/src/syscall/mod.rs`
SYS_VIRTIO_READ_ISR arm

**stream:** `SYS_VIRTIO_READ_ISR` (door 42)

**reach:** a VirtioDevice READ holder whose registered entry has
`device.isr_cfg == None` (a device registered without a parsed ISR
capability).

**bound analysis:** mod.rs:5267-5269 — `match e.device.isr_cfg {
Some(isr) => …, _ => return 0 }`. F-VIRT-REV-1-4's fix class —
"refuse typed, never a `0` that reads as a clean byte" — landed on
every sibling: GET_STATUS's `common_cfg=None` → `u64::MAX`, SET_STATUS
same, NOTIFY `queue_armed`/`offset` guards → `MAX`, SETUP_QUEUE
`no-common-cfg` → `MAX`, DMA_UNMAP `iommu-gate-absent` → `MAX`, and
the `pci-program-absent` early-outs everywhere. The ISR arm's missing
parsed-capability case still answers `0` — which a driver reads as
"no interrupt pending" forever, indistinguishable from a healthy
quiescent device.

**severity + trigger sketch:** **nit.** Bounded: the device was
registered without an ISR capability — a malformed handoff state, not
an attack surface — but the manifest-shaped contract the siblings now
honor is exactly "never `0` where the door can't answer."

**owner suggestion:** `_ => return u64::MAX;` (or a typed refusal)
matching the `no-common-cfg` precedent. Audit lane does not fix.

#### F-SYS-1-5 (n) — `SYS_IOPORT_ENABLE` can never record a port-0-only grant: the `(0,0)` empty-slot sentinel is also a legal range

**surface:** argument validation per class — `kernel/src/syscall/mod.rs`
SYS_IOPORT_ENABLE arm + `recompute_ioport_ranges` contract

**stream:** `SYS_IOPORT_ENABLE` (door 32)

**reach:** any thread holding an IoPort cap covering only port 0
(`object_ref` packs start=0,end=0) — port 0 is a real ISA port (legacy
DMA channel-0 address register).

**bound analysis:** mod.rs:2947-2965 — `start = object_ref & 0xFFFF`,
`end = (object_ref >> 16) & 0xFFFF`; the record loop treats `s == 0 &&
e == 0` as *empty slot* (`found_empty`), and the `s == start && e ==
end` "already present" early-return fires on ANY empty slot first —
so a (0,0) claim returns `Ok(())` without ever being recorded. The
only immediate effect is `enable_io_port(0)` when target==current —
the bitmap bit set on this CPU — but the *record* stays empty, so the
next context switch rebuilds the bitmap from `allowed_io_ranges` and
drops the grant; even had it been stored, the switch path's
`end > 0` guard (scheduler.rs:2056) would skip a recorded (0,0).
Two layers agree the grant is unrepresentable — while the door
answers success.

**severity + trigger sketch:** **nit.** A driver claiming the
single-port window {0} gets `0`, sees the port work only until the
next reschedule, then silently loses it with no record to audit —
"fails success" in the temporary direction, then silent revocation.

**owner suggestion:** sentinel on a separate flag (or store the slot
count/`None` option) so (0,0) is a value, not a vacancy marker; or
reject `start == 0 && end == 0` typed if port 0 is to stay
ungrantable. Audit lane does not fix.

## Notes (A-SYS-1)

- **A-SYS-1-1 (n)** — SYS_REPLY_RECV's non-CALL reply leg reads
  `tx_frame.rsi` as the client's out-ptr (mod.rs:3849): for a CALL
  caller rsi is *word0* — a data word, not a pointer. The leg is
  unreachable today (reply pairing binds only through CALL-framed
  deposits — `pair_pending_call`/`commit_reply_wait_state`, and every
  consume flag clears `reply_thread`), and if ever reached the
  `write_recv_output_to_vspace` window check fails closed to
  `SYS_ERR_IPC_COPYOUT`; still, the rsi-as-out-ptr convention is a
  documented-nowhere dead leg.
- **A-SYS-1-2 (n)** — `SYS_RECV` validates its r14 out-ptr at arm
  entry (`validate_optional_user_output`, mod.rs:464); `SYS_CALL`
  never validates the caller's r14 — the failure defers to
  delivery-time `SYS_ERR_IPC_COPYOUT` written into the caller's frame.
  Contract-honest either way, but the doors' entry posture differs.
- **A-SYS-1-3 (n)** — reserved-argument discipline is asymmetric:
  DEVICE_CLAIM rejects nonzero r9/r12/r13/r14/r15, FAULT_REPLY and
  GET_SNAPSHOT zero-check subsets, while the manifest's blanket
  posture is "reserved — ignored, callers pass 0". Strictness is
  safe; the divergence is undocumented.
- **A-SYS-1-4 (n)** — the armed-door set varies with cargo features
  (`vspace-map-anon`, `virtio`, `pci-program`, `iommu-program`,
  `hypervisor-*`): a manifest row can compile out to the `_`/`MAX`
  default or a feature-stub `MAX`. Fail-closed, but the manifest
  carries no feature-mapping column and `abi_gates` pins consts, not
  arm presence.
- **A-SYS-1-5 (n)** — `SYS_VSPACE_CREATE` returns the PML4 phys as the
  vspace handle (documented `pml4 / MAX`, shared:68) — consistent with
  phys-in-`object_ref` cap identity, but worth naming: the ABI leaks a
  kernel-chosen physical address to ring 3 by design.

## C. Coverage matrix

| commissioned surface | probed | outcome |
|---|---|---|
| door census — every SYS_* number → handler, aliasing, gap defaults, dropped return words | mechanical arm enumeration (75 arms / 77 numbers over 0..79), asm push-order vs `SyscallFrame`, `_` arm audit | `conformant` — no aliased handler, no success-on-gap, return word unrepresentable-dropped |
| argument validation — per-door user-pointer revalidation, register-window aliasing, reserved-arg posture | every arm read end-to-end; `copy_*_user`/`validate_*`/`resolve_send_caps`/`try_from` census | F-SYS-1-3, F-SYS-1-5; A-SYS-1-1/2/3 |
| error encoding — typed SYS_ERR_* vs bare 0/MAX/silent | every refusal path vs the abi.rs alphabet; manifest C3 text cross-checked | F-SYS-1-1, F-SYS-1-4; rest `conformant` |
| register hygiene — kernel/peer values into caller-visible regs | full `frame.rXX =` write census, peer-frame legs, fastpath vs slowpath | F-SYS-1-2; F-22-2/F-ULIB-1-1/F-ULIB-1-4 shapes intact |
| wire-shape vs manifest | door table vs armed set incl. cfg(feature) variance, dual-name reserved consts | `conformant`; A-SYS-1-4 |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-SYS-1-1 | m | six same-frame REPLY_RECV consume legs log-and-succeed a failed `write_recv_output` — the only copyout sites that drop `SYS_ERR_IPC_COPYOUT` despite ratified "EVERY copyout site" text |
| F-SYS-1-2 | m | delivery legs write `peer.r14 = caller.r14` (×3) — foreign-VA disclosure + fastpath/slowpath divergence; F-22-2 zeroed r13 in the same blocks |
| F-SYS-1-3 | m | bare `as` narrowing on door args ×7 doors — GMEM_MAP_RANGE skips `gmap_perms_from_bits`; SET_STATUS/SETUP_QUEUE/NOTIFY/INJECT/MSR/IO casts truncate silently |
| F-SYS-1-4 | n | VIRTIO_READ_ISR `isr_cfg=None` returns clean `0` — the F-VIRT-REV-1-4 typed-refusal class missed this arm |
| F-SYS-1-5 | n | IOPORT_ENABLE `(0,0)` empty-slot sentinel equals a legal port-0-only grant — records nothing, `0` success, grant evaporates at next switch |
| A-SYS-1-1 | n | reply leg reads `tx_frame.rsi` (a data word) as client out-ptr — unreachable dead leg, fails closed if reached |
| A-SYS-1-2 | n | CALL never entry-validates r14 while RECV does — deferred to delivery-time IPC_COPYOUT |
| A-SYS-1-3 | n | reserved-arg zero-checks asymmetric across doors (CLAIM/FAULT_* strict, rest ignored) — undocumented posture |
| A-SYS-1-4 | n | armed-door set varies with cargo features; manifest silent on the mapping |
| A-SYS-1-5 | n | VSPACE_CREATE returns raw PML4 phys as handle — documented but a phys-address disclosure by design |

## F. Context register

- Prior fixes verified in place, not re-reported: F-22-2 (r13=0 in
  delivery legs, receive-window inputs removed); F-ULIB-1-1
  (`delivered.badge = endpoint_cap.badge` sender-badge stamp at
  mod.rs:3464 + `pending.message.badge` SENDER stamp at :4185/:4339);
  F-ULIB-1-4 (`tx_frame.r9 = cap_count` deposited-count reporting);
  C3 at RECV both legs + CALL/REPLY_RECV peer legs; F-VIRT-REV-1-*
  (SETUP_QUEUE check→translate→arm order, queue-armed record lifecycle,
  typed refusals); F-39-2-A (retain-before-install + unwind in
  `dma_map_and_record`); F-MEM-REV-1-* (vspace registration consults in
  MAP_FRAME/UNMAP/PROTECT, `register_created_vspace` tombstone stamp);
  A-I1-1/i1-corr2 (BIND_THREAD dying-check + tid re-verify inside hold);
  F-22-13 (MAP_ANON checked_add + zeroed frames + rollback); F-22-16
  (MIGRATE cpu bounds+online gate); A-19-5 (RECLAIM_RETAINED).
- Held carries: none — every named finding is actionable inside
  `kernel/src/syscall/`.
- Threat posture: the commissioned adversary is any ring-3 domain
  holding a cap; the doors' own cap gates (typed cptr + rights +
  isolation) are the confine — every finding above is reachable only by
  a domain already holding the door's cap, so no finding crosses a
  boundary the capability didn't grant (this is why no Major filed).
- TCG-only evidence; never claim hardware. Every filed defect is a
  byte-shape or register-shape provable at source; no hardware leg
  was needed or claimed.

## G. Gaps

- **No dynamic syscall fuzzing** — the gates are the host pin suite +
  `check-abi-freeze.sh`; no leg drives the dispatch table with random
  frames. The finding set is static-shape derived.
- **`cap/space.rs` internals audited only at their door contracts** —
  `device_cfg`, `gmem_map_range`'s window walk, `dma_domain_*` bodies
  were read to the depth the door's own validation reaches; their full
  internals belong to the CAP/COMP lanes' scopes (already covered there).
- **Fastpath** — `try_fastpath_lookup` verified for the IPC doors it
  serves (CALL/REPLY_RECV gating on r10/r9/r15/r14, reply_owed pairing,
  cpu/migration guards); its non-IPC reach is nil by construction.
- **Reserved-arg posture** enumerated, not adjudicated — whether doors
  SHOULD zero-check reserved regs is a contract question for the ABI
  owner, not a defect per se (A-SYS-1-3).

## H. Recommendations

1. Return `SYS_ERR_IPC_COPYOUT` from the six same-frame REPLY_RECV
   consume legs on `write_recv_output` failure — keep the committed
   caps (C3 is honest about no rollback), but never return a success
   word. (F-SYS-1-1)
2. Stop echoing `frame.r14` into peer frames in the three delivery
   legs — leave the peer's own r14 (fastpath behavior) or write 0.
   (F-SYS-1-2)
3. Replace every `as uN` narrowing on a syscall argument with
   `uN::try_from` + typed/generic refusal; route MAP_RANGE perms
   through `gmap_perms_from_bits`. (F-SYS-1-3)
4. `SYS_VIRTIO_READ_ISR`: `isr_cfg = None` → `u64::MAX`, matching the
   sibling arms' typed-refusal posture. (F-SYS-1-4)
5. Represent `allowed_io_ranges` vacancy without colliding with the
   port-0 range (Option-like sentinel), or refuse (0,0) typed.
   (F-SYS-1-5)
6. Document the feature→door mapping in `shared/src/syscall_abi.rs`
   (A-SYS-1-4) and the reserved-arg posture (A-SYS-1-3).

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-syscall-1.cmd.txt`.
TCG-only evidence; never claim hardware.
