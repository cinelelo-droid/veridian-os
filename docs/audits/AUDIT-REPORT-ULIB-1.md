# AUDIT-REPORT-ULIB-1 — the fourteenth external audit (the userland library + agent-user boundary)

**Engagement:** lane `audit-ulib-1` — the external adversarial audit
cycle over the *userland syscall wrapper* and the *agent-user
boundary*: `libveridian/` — every byte a domain sends or receives
marshals through this wrapper, so a wrapper bug is a silent-lying
syscall — plus `vision_agent/` (the pixel-data handoff path) and
`registry/` (the name→door naming authority's caller-side claim
path) — commissioned by the architect under the thirteen prior
cycles' conventions (anchors re-derived, findings filed with
file:line + reproduction shape, zero fabricated severities,
CONFORMANT never claimed without evidence). Where the audit-vfs-1
cycle audited the *serving* side of the service plane, this one
audits the *marshal boundary itself* — the inline-asm register
contract against the kernel's actual delivery arms.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`397cd8ac` ("merge u/16-fileops"). Branch `audit/ulib-1`. All
file:line cites are at `397cd8ac`, re-derived by content search —
the pin file (`kernel/tests/r01a-host/src/r_ulib_audit1.rs`)
re-derives each load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a caller inside the designed caller set — a spawned
program (badged `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE` endpoint cap),
a service domain (badge-0), and a peer whose wire words the wrapper
must decode honestly: badge/length/cap-slot fields a kernel delivery
path stamps, and a hostile *reply* leg a server can send a client
through `SYS_REPLY_RECV`'s reply half. On the vision_agent: the
registry reply it decodes is the trusted provider-resolution edge —
the adversary is what a *wrong registry answer* (or a wrong decode of
a right answer) hands the agent. On the registry: the registered
object itself plus what the reply-recv decode feeds the dispatch
loop.

**Method:** read-only on source (the lane authors report + host pins
+ ledger row + sidecar only). The whole surface walked end-to-end:
`libveridian/src/syscalls.rs` (1538 lines — every inline-asm door:
the IPC quartet `ipc_send`/`ipc_receive`/`ipc_call`/`ipc_reply_recv`,
the cap ops, the device/virtio/vm families, every `as uN` cast and
every `ret == u64::MAX` sentinel check), `libveridian/src/types.rs`
(172 — `Message`/`RecvOutput` wire layout + `one_word`),
`libveridian/src/ipc.rs` (130 — `ServiceName`/`RegisterRequest`/
`LookupRequest` codecs), `vision_agent/src/main.rs` (109, full),
`registry/src/main.rs` (215, full), and every kernel-side delivery
arm the wrappers decode against: `kernel/src/syscall/mod.rs`
(SYS_RECV :541-730, SYS_SEND/SYS_CALL :3200-3650, SYS_REPLY_RECV
:3658-4391 — all four delivery arms), `kernel/src/syscall/helpers.rs`
(`resolve_send_caps` :434-464, `write_recv_output` :337-365),
`kernel/src/syscall/abi.rs` (`RecvOutput` :798), `kernel/src/ipc/
endpoint.rs` (`send`/`receive` :1100-1180), `kernel/src/ipc/
message.rs` (`MessageRegisters` :60-90), and `kernel/src/sched/
scheduler.rs` (`block_current` :2394-2432, `take_pending_ipc`,
`commit_pending_ipc` :2742-2760).

**Verdict: `findings-filed`** — 8 findings (2 major — the reply-recv
badge provenance is broken on every delivery arm except the CALL
fastpath so the M-U-2a register gate is dead, and two delivery arms
return `rax` alone with no usercopy and no register writes so the
wrapper decodes its own *inputs* as the message while consumed caps
leak unreported; 2 minor; 4 notes), 0 critical. The record moves to
`audit: cycle delivered — findings-filed (0c/2M/2m/4n)`.

---

## A. Surfaces table (anchors re-derived at `397cd8ac`)

| surface | anchors (file:line) | verdict |
|---|---|---|
| 1. `libveridian/src/syscalls.rs` — the IPC marshal quartet | `ipc_send` :92-140 (`cptrs[i]=cap.object_ref` :95, `inout("rdi") endpoint` :108); `ipc_receive` :130-158 (`endpoint => _badge` :136 — the rdi out is decoded *and discarded*); `ipc_call` :160-216 (`cptrs[i]` :177, `rdx label => out.label` :197, `r9 => out.extra_caps_count` :200, `r12 cptrs_ptr => out_cap_slots_ptr` :201, `out.badge = 0; out.sender_tid = 0;` :210-211, `cap_slots[0] = out_cap_slots_ptr` :213-215); `ipc_reply_recv` :250-313 (`cptrs[i]` :275, `rdi endpoint => badge` :288, `rsi words[0] => sender_tid` :289, `rdx label => label` :290, `r9 => out.extra_caps_count` :293, `r12 cptrs_ptr => out_cap_slots_ptr` :294, `out.badge = badge` :304, `cap_slots[0] = out_cap_slots_ptr` :309, `length > 1 → u64::MAX` fail-closed :261-264) | **findings-filed** (F-ULIB-1-1 badge provenance; F-ULIB-1-2 rax-only arms; F-ULIB-1-3 `read_volatile` SEND wake; F-ULIB-1-4 reply-leg slot starvation) — the asm decodes registers the kernel arms provably do not write, on shipped server paths |
| 2. `libveridian/src/types.rs` + `libveridian/src/ipc.rs` — wire types + codecs | `RecvOutput` field-identical to kernel `abi.rs` :798 (all-u64, 120 B, same order — verified field-by-field); `one_word(word0, label)` :132 vs kernel `one_word(label, word)` `ipc/message.rs` :72; `ServiceName::from_str` `min(bytes.len(), 32)` :16; `is_wire_formed` :33-39 (all-fields-must-be-set-NUL-terminated); `RegisterRequest::from_message` `length < 5` bound :77 + `from_str` :80-87; `LookupRequest::from_message` :111 + :114 | **findings-filed** (F-ULIB-1-7 from_str truncation; F-ULIB-1-8 one_word arg-order inversion) — the `repr(C)` struct is byte-faithful to the kernel's; the codecs bound and validate what they decode |
| 3. `vision_agent/` — the pixel-data handoff | `ipc_call` decode `words[0]==0 && extra_caps_count>0 → llm_endpoint = cap_slots[0]` :52-54; `virtio_dma_map` `map_res == u64::MAX` complete :69 (kernel virtio doors return 0/MAX only); `from_raw_parts_mut(SHARED_VADDR, 32)` writes a fixed 22-byte payload :77-78; `cap_transfer[0]` mint `rights: CapRights::ALL` + "Includes REVOKE" comment :85-90 | **clean** — *there is no peer-controlled pixel-dimension path*: the handoff writes a fixed probe string into a fixed 32-byte window; width×height×bpp do not exist on this wire (the commissioned "peer-controlled dims" probe has no candidate). The `rights` field is dead metadata — filed under F-ULIB-1-8 |
| 4. `registry/` — the name→door authority's caller-side claim path | `let mut out = RecvOutput::new();` hoisted outside the loop :50; `msg.words[1..4] = out.words[1..4]` + `info.length = out.length` decode :59-66; `out.badge != 0 → status = 5` M-U-2a gate :89-90; dup `NAME_TAKEN` :96-97; m-U-1 revoke sweep `extra_caps_count.min(3)` + `cnode_revoke` :150-155; LOOKUP reply `cap_transfer[0] = Capability{ Endpoint, cptr, WRITE, badge:0 }` :160-190; reply-failure re-arm `ipc_receive` :170-182 | **findings-filed** (F-ULIB-1-1 kills the badge gate; F-ULIB-1-2/F-ULIB-1-3 corrupt the reused `out` — the loop's own shape is the amplifier: one `RecvOutput` serves every iteration, so unwritten fields are the *previous message's*) — append-only + name-bounds already filed (A-V1-5/A-V1-6) — the m-U-1 caller-side narrowing verified live |
| 5. Kernel delivery machinery the wrappers decode against — `kernel/src/syscall/mod.rs` + `ipc/endpoint.rs` + `helpers.rs` | `extra_words > 7` refused :221/:3227; `resolve_send_caps` `num_caps > MAX_EXTRA_CAPS` + null-cptrs refuse :444-447; `write_recv_output` writes the whole 120 B struct from `message.badge` :337-365; `ep.send` `delivered_msg.badge = badge` :1133; `ep.receive` `msg.badge = badge` (=`ipc_badge`) :1165; `ipc_badge` stored :1143. SYS_REPLY_RECV arms: `rx_frame.rdi = endpoint_cap.badge` CALL-fastpath :3478 (correct — sender's cap badge); `tx_frame.r9/r12` reply-leg :3855-3857; `badge: tcb.ipc_message.badge` :3939 + `frame.rdi = next_msg.badge` :3991 (chained — always 0); `Ok((_, _, is_syscall))` + "NO usercopy" :4123-4157 (Site-A Received); `read_volatile(&frame.rax)` :4049 (chained-block wake); `frame.rdi = endpoint_cap.badge` :4206 (pending) + :4347 (Site-B Received); "NO usercopy" `pending.message.words[0]` :4376-4377 (Site-B Blocked→pending) | **findings-filed** (the kernel half of F-ULIB-1-1/1-2/1-3/1-4 — every anchor re-derived, no re-file of F-CAP/F-SCH families: `pop_send`/`pop_recv`/`push_recv`/`take_pending_ipc`/`reply_owed` machinery itself is out of audit scope except where a wrapper-visible field diverges) |
| 6. Cast/arithmetic sweep — `as u16`/`as u32`/`<<` across all three dirs | `Ok(ret as u16)` `virtio_setup_queue` :486; `(namespace << 56) \| (id & 0xFFFF_FFFF_FFFF)` `device_claim_target` :859; `Ok(generation as u32)` `device_claim` :905; `ret == u64::MAX` sentinel arms (`frame_unmap` :538, `vspace_create` :559, `vm_create` `ret >= SYS_ERR_VM_INVALID` :584, `virtio_dma_map` :1237, `dma_domain_create` `>= SYS_ERR_DMA_INVALID` :1392, `virtio_dma_unmap` :1258) — every one verified against its kernel door's return alphabet | **findings-filed** (F-ULIB-1-5 u16 truncate; F-ULIB-1-6 u32 truncate + ns<<56 alias) — the `== MAX`-only checks are *complete*: every audited door returns exactly {0, u64::MAX} or a typed `SYS_ERR_*` the wrapper branches on — no ambiguous-0-into-success anywhere on the sweep |

## B. Surface dispositions

### B.1 — `libveridian` IPC marshal quartet: **findings-filed** (F-ULIB-1-1, F-ULIB-1-2, F-ULIB-1-3, F-ULIB-1-4)

- **The wrapper decodes a register contract the kernel only partly
  honors.** `ipc_reply_recv`'s inline asm declares five inout→out
  channels (rdi→badge, rsi→sender_tid, rdx→label, r9→cap count,
  r12→cap slot 0 :288-294) and trusts the r14 `RecvOutput` struct for
  `length`/`words[1..]`/`cap_slots[1..]`. Walking the four kernel
  delivery arms of SYS_REPLY_RECV (:3658-4391): (a) the SYS_CALL
  fastpath direct-copy (`rx_frame.rax == SYS_REPLY_RECV`, :3392-3495)
  writes all of them + the struct via `write_recv_output_to_vspace`
  :3445 — *the only complete arm*; (b) the owed-reply leg
  (:3725-3880) writes `tx_frame.rax/r9/r12` — the reply *target*, not
  the server; (c) the chained arm (:3899-3998) writes rdx/rsi/rdi/
  r8/r9/r12 + the struct — but `next_msg.badge = tcb.ipc_message.
  badge` :3939 is always 0 (the real badge lives in `tcb.ipc_badge`
  `endpoint.rs` :1143, never consulted); (d) the Site-A Received arm
  (`tx_frame_addr == 0`, :4051-4157) commits caps, consumes the owed
  reply binding, and writes *nothing* — "NO usercopy for registers-
  only SYS_REPLY_RECV return!" :4156; (e) the Site-B arms
  (`reply_owed == None`, :4227-4389) write rdi = the *receiver's own*
  `endpoint_cap.badge` :4347, and the blocked→pending half
  :4376-4377 writes nothing again.
- **`out.badge` on reply_recv is therefore never the sender's cap
  badge** — 0 (chained), the receiver's own badge (pending + Site-B),
  or the server's input cptr echoed back (the two no-copyout arms) —
  only the CALL fastpath delivers it honestly (:3478). Filed as
  **F-ULIB-1-1**; the registry's `out.badge != 0 → REGISTER_DENIED`
  gate is dead on every non-fastpath delivery.
- **Two arms return `rax` alone with the pending/deposit side already
  consumed** — Site-A's `Ok((_, _, is_syscall))` discards the
  deposited `cap_slots`/`cap_count` at :4123 before the bare return,
  and Site-B's pending arm consumes `take_pending_ipc` + pairs the
  reply link then returns `pending.message.words[0]` :4371-4377.
  The asm then maps the server's *inputs* onto `out` (rdi cptr →
  badge; rsi reply-word0 → sender_tid; rdx reply-label → label; r9
  reply-cap-count → extra_caps_count; r12 reply-cptrs-ptr → a server
  stack VA presented as a cap slot) while `out.length`/`words[1..]`/
  `cap_slots[1..]` keep the *previous* iteration's bytes under
  registry's loop-hoisted `RecvOutput::new()` :50. **F-ULIB-1-2**.
- **The chained-block wake path returns `read_volatile(&frame.rax)`
  with no `take_pending_ipc`** (:4044-4049): a `SYS_CALL` producer
  during that block fastpath-writes the server's frame (correct);
  a `SYS_SEND` producer lands `pending_ipc` + unblocks without
  touching the frame (:355-364 install) — the server reads rax =
  **34** (`SYS_REPLY_RECV`) as `out.words[0]` and the pending message
  is never consumed on that path. **F-ULIB-1-3**.
- **The reply leg starves cap slots 1-2**: the reply delivery reports
  `cap_count` (r9, ≤3 by `resolve_send_caps` :444) but deposits only
  `cap_slots[0]` into r12 (:3857) — slots 1..2 land in the client
  CSpace at unreported addresses while `out.cap_slots[1..]` keep
  caller bytes; `write_recv_output` runs only on the reply *target's*
  receive, never on the caller's reply decode. **F-ULIB-1-4**.
- **The send-side marshal is tight where it exists**: `cptrs[i] =
  cap.object_ref` on all three paths (:95/:177/:275) matches the
  kernel's `resolve_send_caps` verbatim — num_caps ≤ 3, null-cptrs
  refused, u64 slots throughout (no u32 slot-id truncation anywhere
  on the wire). The wrapper's own bounds (`length > 1` fail-closed on
  reply_recv :261; `extra_caps > 0 && cptrs_ptr == 0` refuse :120-123/
  :183-186/:277-280) are total.
- **No arm-before-validate (F-VIRT-1-1 class):** every cap CPtr array
  is copied from user *into the kernel build* before `msg` is armed —
  the resolve failures bail before any message is constructed; no
  userland equivalent of the setup-queue commit-before-check exists.
  Verified on all four IPC arms.

### B.2 — `types.rs`/`ipc.rs` wire codecs: **findings-filed** (F-ULIB-1-7, F-ULIB-1-8)

- **`RecvOutput` is byte-faithful**: all-u64 field order identical to
  kernel `abi.rs` :798-807 — `repr(C)` 120 B both sides, `words[8]`,
  `cap_slots[3]`; the `length`/`extra_caps_count` widening to u64 is
  the sanctioned ABI shape. Alignment is a non-issue (pure u64
  fields, no packing ambiguity). Verified field-by-field, not by
  sizeof assertion.
- **The codecs bound everything they decode**: `from_message` demands
  `length >= 5` on both request types (:77/:111) and `is_wire_formed`
  refuses non-NUL-terminated or non-zero-free ServiceName slots
  (:33-39). The unbounded-name family A-V1-5 reported is closed on
  the *decode* side by the length gate.
- **`ServiceName::from_str` truncates silently** (:13-19): a >32-byte
  name becomes the first 32 bytes, no error channel exists — every
  in-tree name is short, but the silent-collapse class it feeds is
  filed as **F-ULIB-1-7**.
- **`one_word` is inverted vs the kernel**: userland
  `one_word(word0, label)` (:132) vs kernel `one_word(label, word)`
  (`ipc/message.rs` :72) — no callers today; a latent copy-paste
  trap — **F-ULIB-1-8** (with the `cap_transfer` dead-metadata half).

### B.3 — `vision_agent`: **clean**

- **The commissioned "peer-controlled pixel dims" probe has no
  candidate**: the agent receives one endpoint cap via the registry
  LOOKUP reply (`words[0]==0 && extra_caps_count>0 → cap_slots[0]`
  :52-54) and writes a *fixed* 22-byte probe string through
  `from_raw_parts_mut(SHARED_VADDR, 32)` :77-78 — no width, height,
  or bpp field exists anywhere on this wire; `SHARED_VADDR` is a
  fixed mapping bound, not a peer dimension. There is nothing to
  overflow.
- **The `u64::MAX` sentinel check is complete**: `map_res ==
  u64::MAX` :69 covers the kernel door's entire return alphabet
  ({0, MAX}); no `0`-into-success hole.
- **The registry-reply trust edge is the designed boundary**: a
  wrong `cap_slots[0]` hands the agent a wrong provider endpoint —
  that's what the A-V1-1 deposit-verbatim finding files on the
  registry side; the agent's decode itself is minimal and correct
  under the shape it checks (`extra_caps_count > 0` before reading
  the slot). The `cap_transfer[0]` mint it sends carries
  `rights: CapRights::ALL` — dead metadata on the wire (only
  `object_ref` marshals) — folded into **F-ULIB-1-8**.

### B.4 — `registry`: **findings-filed** (F-ULIB-1-1 consequence; loop shape amplifies F-ULIB-1-2/1-3)

- **The M-U-2a badge gate is real code on a dead input**:
  `if out.badge != 0 { status = 5 }` :89-90 — a spawned badged
  program is supposed to be refused REGISTER. With F-ULIB-1-1 the
  gate reads 0 (chained), the registry's own endpoint badge
  (pending/Site-B), or the registry's own cptr (the no-copyout arms)
  — every path either lies open or, where the value is nonzero,
  measures the wrong party. A badged caller's REGISTER succeeds on
  every delivery arm except the CALL fastpath.
- **The loop-hoisted `RecvOutput::new()` :50 makes staleness
  persistent**: `msg` is rebuilt per iteration from `out` (:57-66)
  but `out` is written only where the kernel arm writes registers —
  `length`/`words[1..]`/`cap_slots[1..]` are *previous-message*
  bytes on every rax-only arm, and `msg.info.length = out.length
  as usize` :65 then asserts a stale length into the decoder bound
  (`length < 5` passes on a previous REGISTER's 5+). A LOOKUP
  following a corrupted iteration resolves the *previous* name's
  words — a confused-deputy-shaped stale replay, self-contained in
  one loop variable's lifetime.
- **Caller-side narrowing verified live (the commissioned F-CAP-REV
  check)**: the m-U-1 revoke sweep `for i in 0..out.extra_caps_count.
  min(3) { if !(kept && i==0) { cnode_revoke(out.cap_slots[i]) } }`
  :150-155 bounds the deposited-cap claim surface — non-kept slots
  are revoked per iteration, so a hostile REGISTER reply can't
  accumulate unclaimed caps in the registry's CSpace past the
  iteration that processed it (they persist only until the next
  loop). Paired with dup→`NAME_TAKEN` :96 and the `cap_transfer[0]`
  WRITE-mint intent :160-190 (itself dead on the wire — A-V1-1, not
  re-filed).
- **Append-only + name-plane posture already on record**: A-V1-5
  (no dedup/unregister), A-V1-6 (first-NUL/non-UTF8 aliasing) —
  re-verified at anchor, not re-filed.

### B.5 — kernel delivery machinery (audit scope: the wrapper-visible contract): **findings-filed**

- **Send-side bounds are total**: `extra_words > 7` refused at both
  SYS_SEND (:221) and SYS_CALL (:3227); `resolve_send_caps` refuses
  `num_caps > 3` and a null cptrs pointer (:444-447); `cap_count`
  saturates at `MAX_EXTRA_CAPS`. The wrapper's own pre-checks make
  unreachable what the kernel already refuses — defense in depth,
  no hole.
- **`write_recv_output` is the honest channel**: the full 120 B
  struct, `badge: message.badge` :347-356 — every arm that runs it
  carries the badge the *message* carries (sender's on the send
  pending path, kernel-0 on call pendings via `msg.clone()` :3354 —
  an asymmetry noted in F-ULIB-1-1's bound analysis).
- **The out-of-scope kernel machinery was consulted only where it
  defines the contract**: `pop_send`/`pop_recv`/`push_recv`,
  `take_pending_ipc`, `pair_pending_call`, `reply_owed`/`reply_thread`
  pairing — the F-SCH/F-SCH-REV audit families own those internals;
  this lane files only what reaches the wrapper's decoded fields.

### B.6 — the cast sweep: **findings-filed** (F-ULIB-1-5, F-ULIB-1-6)

- **Every `ret == u64::MAX` check verified against its door's return
  alphabet**: `frame_unmap` :538, `vspace_create` :559, `virtio_
  dma_map` :1237, `virtio_dma_unmap` :1258 — kernel doors return {0,
  MAX} only; `vm_create` `ret >= SYS_ERR_VM_INVALID` :584 and
  `dma_domain_create` `>= SYS_ERR_DMA_INVALID` :1392 threshold-check
  the typed-error band correctly (band floor is the check). No
  ambiguous-0 success anywhere.
- **Two real truncation/aliasing sites**: `virtio_setup_queue`
  `Ok(ret as u16)` :486 silently drops the kernel's u64 notify offset
  (today's consumer ignores the return — kernel doorbells itself —
  informational; n), and the device-claim pair: `generation as u32`
  :905 truncates a u64 generation; `(namespace << 56)` :859 silently
  aliases namespaces ≥ 256 — pack inputs never validated (n).

## Findings

#### F-ULIB-1-1 — `ipc_reply_recv`'s `out.badge` never names the sender: four delivery-arm provenances, all wrong (0 from `tcb.ipc_message.badge`, the receiver's own `endpoint_cap.badge`, an input-echo, or garbage) — only the CALL fastpath delivers the caller's cap badge; the registry's M-U-2a `out.badge != 0 → REGISTER_DENIED` gate is dead on every non-fastpath delivery (major — an identity field systematically false on the shipped server idiom)

- **surface:** `libveridian/src/syscalls.rs` :288 `inout("rdi")
  endpoint => badge` + :304 `out.badge = badge` — the wrapper maps
  rdi to the badge field on every arm. Kernel provenance by arm
  (`kernel/src/syscall/mod.rs`): **(a) CALL fastpath** :3478
  `rx_frame.rdi = endpoint_cap.badge` — `endpoint_cap` resolved from
  the *caller's* frame.rdi (:3200s arm) = the sender's minted cap
  badge — **the only correct value**; **(b) chained arm** :3939
  `badge: tcb.ipc_message.badge` built into `next_msg` then :3991
  `frame.rdi = next_msg.badge` — `ipc_message` is the kernel-built
  `one_word` message, `.badge` always 0; the sender's real badge sits
  in `tcb.ipc_badge` (`kernel/src/ipc/endpoint.rs` :1143, set by
  `ep.send` :1133 `delivered_msg.badge = badge`) — **never consulted
  → delivers 0**; **(c) pending arm** :4206 `frame.rdi =
  endpoint_cap.badge` — here `endpoint_cap` is the *server's* cap on
  its own endpoint — the receiver's badge, not the sender's (the
  in-line comment "Wait, actually pending.message has no badge" is
  additionally wrong: `pending.message.badge` was stamped by the send
  path — but the code writes the receiver's anyway, trampling the
  correct struct value `write_recv_output` produced at :4190s);
  **(d) Site-B Received arm** :4347 `frame.rdi =
  endpoint_cap.badge` — same wrong-source overwrite of a correct
  `write_recv_output` struct write at :4333-4343; **(e) the two
  no-copyout arms** (F-ULIB-1-2) — rdi keeps the server's *input*
  endpoint cptr → `out.badge` = a slot number. Consumer:
  `registry/src/main.rs` :89-90.
- **stream:** the server-side receive idiom — every service domain
  that replies with authority (`registry`, and any server using
  reply_recv) decodes client identity through this channel; the
  badge is the only "who is calling" bit the wire carries.
- **reach:** `out.badge` is the sender's cap badge on exactly one arm
  of five. On the registry the consequence is concrete: the M-U-2a
  gate `out.badge != 0 → status = 5` was designed so a spawned
  program (badged `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE` by init's
  mint) cannot publish names — a badged client's REGISTER is refused
  only if its message happens to arrive through the CALL fastpath
  (server blocked in reply_recv at send time); the same message
  queued (chained arm → 0) or delivered through the pending/Site-B
  arms (→ registry's own badge, registry's own cptr) reads as an
  unbadged service domain and is accepted. A spawned program can
  register any unclaimed name — a naming-authority integrity hole on
  the plane the badge gate was built to close. A sibling provenance
  asymmetry on the SYS_RECV pending path: `message: msg.clone()`
  stores the pre-stamp message (badge 0) for CALL-sourced pendings
  (:3354), while `delivered_msg.clone()` carries the real badge on
  the SEND path (:361) — so even `ipc_receive`'s struct-side badge
  loses the identity for call clients.
- **bound analysis:** the defect is unconditional — every delivery
  arm is inspected, no arm delivers the sender's cap badge to rdi
  except the fastpath; the struct channel is right on the arms that
  run `write_recv_output` (pending send-source, Site-B) but the
  wrapper's own `out.badge = badge` :304 overwrites it with the
  wrong-source register. Bounded by construction to `out.badge`
  alone — `sender_tid`/`label`/`words[0]` are correct on the arms
  that write registers — and bounded away from critical by the
  trigger shape (the consequence is authority-scope confusion, not
  memory safety: a badged program can publish but cannot receive).
- **severity + trigger sketch:** **major** — a provenance field is
  systematically wrong on the mainline server idiom, deterministically
  reproducible (badge=N REGISTER through the queued arm → accepted).
  Not critical: the gate's deadness grants a naming capability, not
  a capability the badge model withheld; the worst consequence is a
  squatted/spoofed service name for subsequent LOOKUPs.
- **owner suggestion:** single source of truth in the kernel — write
  `frame.rdi = pending.message.badge`/`delivered_msg.badge` (i.e.
  `tcb.ipc_badge` where the message is kernel-built) on every arm,
  matching what `write_recv_output` already puts in the struct; then
  the wrapper's `out.badge = badge` becomes redundant and the struct
  alone is authoritative. Audit lane does not fix.

#### F-ULIB-1-2 — two `SYS_REPLY_RECV` delivery arms return `rax` alone — "NO usercopy for registers-only SYS_REPLY_RECV return!" runs after the deposit commit and the reply-binding consume, so the server decodes its own *inputs* as the delivered message and a reused `RecvOutput` replays the previous iteration's length/name/cap slots (major — input-echo decode + stale-field replay + unreported CSpace deposit churn)

- **surface:** `kernel/src/syscall/mod.rs` — **Site-A** (`tx_frame_
  addr == 0`, :4051-4157): `ep.receive` Received arm ends
  `// NO usercopy for registers-only SYS_REPLY_RECV return!`
  `message.words[0]` :4156-4157 — after `Ok((_, _, is_syscall))`
  :4123 discarded the committed `cap_slots`/`cap_count` and after
  `reply_owed.take()` :3725 consumed the owed binding; **Site-B**
  (`reply_owed == None` blocked→pending, :4358-4387): `take_pending_
  ipc` consumed + `pair_pending_call` paired at :4364-4371 then
  `// NO usercopy for registers-only SYS_REPLY_RECV return!`
  `pending.message.words[0]` :4376-4377 — nothing written there
  either. Wrapper: `libveridian/src/syscalls.rs` :288-310 — rdi/
  rsi/rdx/r9/r12 read the *server's own reply inputs* (the rdi
  cptr → badge, the rsi reply-word0 → sender_tid, the r9 reply
  cap-count → extra_caps_count, the r12 reply-cptrs ptr → a server
  stack VA presented as `cap_slots[0]`); the r14 struct pointer is
  untouched so `out.length`/`out.words[1..8]`/`out.cap_slots[1..2]`
  keep whatever the caller initialized — under
  `registry/src/main.rs` :50's loop-hoisted `RecvOutput::new()`,
  the *previous message's* bytes. Decode: `msg.info.length =
  out.length` :65 + `msg.words[1..4] = out.words[1..4]` :60-63.
- **stream:** the server's own dispatch loop — the rax-only arms fire
  on kernel-state edges (owed reply target with no live frame —
  defended twice at :3414-3415 and :3792-3793 as reachable; the
  `reply_owed == None` blocked→pending wake is *routine*: a plain
  send-only client, or a server whose last reply leg dropped the
  binding at :3745-3757, takes Site-B on every iteration).
- **reach:** the server sees `out.words[0]` = the real word0 (rax is
  honest) while every decoded metadata field is a lie and every
  extra field is the previous client's bytes. On the registry: a
  corrupted iteration's `msg.info.length`/`words[1..4]` replay the
  *previous* iteration's name — a LOOKUP can mint a service cap for
  a name the current caller never sent, to a caller asking a
  different name; `out.extra_caps_count` = the server's own reply
  cap-count (0 → `cap_slots[0]` write skipped :309 — lucky) or the
  input value; and caps the *real* message deposited land in the
  server CSpace at slots the server never learns (the Site-A arm
  consumed the deposit and reported nothing — an unreported-slot
  leak that compounds under the m-U-1 sweep only if a later
  iteration's stale `extra_caps_count` happens to name them).
  Separately, the owed reply target whose binding was consumed is
  left BlockedOnReceive with no reply ever coming.
- **bound analysis:** two arms, one shape — the defect class is
  "delivery announced, payload never copied"; Site-A additionally
  drops a reply the client is wedged waiting for. Bounded to
  fields-not-rax; bounded away from critical because the trigger for
  Site-A is a defended kernel edge and Site-B needs a no-owed
  iteration — but Site-B is reachable on any send-only workload or
  post-drop state, i.e. not adversary-controlled yet routine.
- **severity + trigger sketch:** **major** — the shipped server idiom
  has two arms that deliver a message the wrapper structurally
  cannot decode (asm reads inputs, struct unread), and the deposit
  they committed is unreported. Trigger sketch: a service domain
  that drops its owed binding (post-:3757 ReplyFailed/dropped leg)
  or serves a send-only client — the next reply_recv blocks in
  Site-B, a producer wakes it, and the served message is
  `words[0]`-honest, everything-else-stale. Deterministic from the
  arm shape.
- **owner suggestion:** make both arms do what Site-A's sibling
  pending arm already does at :4188-4217 — `write_recv_output` +
  rdx/rsi/rdi/r8/r9/r12 register writes before the return — or route
  every delivery through a single copyout helper; the "NO usercopy"
  comments should not survive a fix (the label field and cap slots
  are not optional metadata). Audit lane does not fix.

#### F-ULIB-1-3 — the chained-block resume reads `frame.rax` verbatim: a `SYS_SEND` producer landing `pending_ipc` on the reply_recv-blocked server delivers **34** (`SYS_REPLY_RECV` itself) as `out.words[0]` — the fastpath frame write exists only for `SYS_CALL` producers — and the pending message is never consumed on that path (minor — garbage opcode + a deferred/stale re-delivery via the F-ULIB-1-2 arm)

- **surface:** `kernel/src/syscall/mod.rs` :4039-4049 — the owed-
  reply arm's no-queued-client else: `ep.push_recv(server_idx)` :
  4044 → `block_current(BlockedOnReceive)` → wake checks → `unsafe
  { core::ptr::read_volatile(&frame.rax) }` :4049 — with *no*
  `take_pending_ipc`/`pair_pending_call`/`write_recv_output` on the
  resume path. The producer arms: `SYS_CALL` Delivered →
  `rx_frame.rax == SYS_REPLY_RECV` → the :3434-3495 closure writes
  `rx_frame.rax/rdx/rsi/rdi/r9/r12` directly — resume reads the real
  word0 (correct); `SYS_SEND` Delivered → `ep.send` →
  `set_pending_ipc` :355-362 + `unblock_thread` — *nothing writes
  the server's frame* — `frame.rax` still holds the syscall number
  `SYS_REPLY_RECV` = 34 (`shared/src/syscall_abi.rs` :172). The
  sibling in the same function that does consume the pending is
  Site-B's Blocked arm :4364-4377.
- **stream:** server reply loop, idle-blocked window after a reply
  leg.
- **reach:** the wake is consumed as a real delivery —
  `out.words[0]` = 34, which no valid opcode equals (the wire
  alphabet's op values are 1/2/etc.) → registry `UNKNOWN_OP` →
  `status = 2` BAD_OP → reply word0 written for *nobody* (reply_owed
  is None — `pair_pending_call` never ran) → the reply is dropped
  and the *actual* pending message sits installed in
  `tcb.pending_ipc`, unconsumed — deferred until a later block takes
  a `take_pending_ipc` arm, where it re-enters through Site-B's
  no-copyout path (F-ULIB-1-2): the SEND's word0 delivered one
  iteration late, everything else still wrong. A CALL producer in
  the same window is delivered correctly — the asymmetry is
  per-producer-class, invisible from the server's decode.
- **bound analysis:** bounded to fire-and-forget senders hitting the
  exact chained-block window; the effect compounds with F-ULIB-1-2
  (the lost pending's eventual consume is itself a stale-decode).
  Not adversary-forgeable (needs the timing window) but not a
  fabricate-only path — any second in-tree `ipc_send` client to a
  reply_recv server exercises it.
- **severity + trigger sketch:** **minor** — garbage opcode + a lost
  (deferred) message + a spent reply slot for a send client; no
  memory-safety or authority consequence beyond the F-ULIB-1-2
  composition. Trigger: `ipc_send` to a service while it sits
  blocked in the chained arm — reproducible by timing, not by a
  crafted word.
- **owner suggestion:** the resume path needs the same
  `take_pending_ipc` + pair + copyout shape as :4364-4377 (and
  :4188-4217), or the arm needs a comment-free `read_volatile`
  contract — "the waker wrote the frame" is only true for CALL
  producers. Audit lane does not fix.

#### F-ULIB-1-4 — the CALL reply leg starves cap slots 1-2: the kernel reports `cap_count` (≤3) but deposits only `cap_slots[0]` into r12 — slots 1..2 land in the client's CSpace at unreported addresses while `out.cap_slots[1..]`, `out.length`, and `out.words[1..]` keep caller-initialized bytes (the r14 struct is never written for the reply target) (minor — unreported CSpace churn + stale decode on reused `out`)

- **surface:** `kernel/src/syscall/mod.rs` :3855-3866 — the reply
  delivery writes `tx_frame.r9 = cap_count as u64` and
  `tx_frame.r12 = cap_slots[0]` — one slot of three — inside the
  `tx_frame.rax == SYS_CALL` regs-only arm (no `write_recv_output`
  there; the `r14` struct write exists only for the server's
  *receive* side and for `rax != SYS_CALL` reply targets :3811-
  3853). Wrapper: `libveridian/src/syscalls.rs` :200-215 — the asm
  returns `extra_caps_count` (r9) and `cap_slots[0]` (r12); `out.
  cap_slots[1]`/`[2]` never touched; `out.length` and `out.
  words[1..8]` never touched (`ipc_call` sets only `out.label`,
  `words[0]`, `extra_caps_count`, `cap_slots[0]` — :197-215 —
  `out.badge = 0; out.sender_tid = 0` zeroed :210-211 but the rest
  keep caller bytes, stale if `out` is reused).
- **stream:** the client side of request/response — any caller
  whose reply carries caps (the registry LOOKUP reply is exactly
  this: `cap_transfer[0]` deposited back).
- **reach:** a reply carrying 2-3 caps deposits all of them
  (`resolve_send_caps` → `ipc_deposit` path commits the full
  `cap_slots` array into the caller's CSpace — the kernel knows
  where slots 1 and 2 went) but reports only `cap_slots[0]` — the
  extra slots churn CSpace invisibly to the caller: no error, no
  address, unreachable-but-committed caps accumulating per call.
  And a client reusing `out` across calls reads the previous reply's
  `length`/`words[1..]`/`cap_slots[1..]` while `extra_caps_count`
  truthfully claims the new count — an internally inconsistent
  struct (count=3, only slot 0 fresh).
- **bound analysis:** bounded by `MAX_EXTRA_CAPS = 3` — at most two
  unreported slots per call; bounded by the client's own CSpace
  capacity (fail-closed on full). Not memory-unsafe; the consequence
  is silent authority the caller can't revoke (it never learns the
  slot) plus the stale-field hazard.
- **severity + trigger sketch:** **minor** — a capability deposited
  without a reported address is a leak, not a grant-escalation; the
  stale-field half is the same `out`-reuse pattern as F-ULIB-1-2
  with a narrower blast radius. Trigger: any `ipc_call` whose reply
  message transfers more than one cap — constructible today via a
  service that replies with a multi-cap `cap_transfer` (none in-tree
  does — single-cap LOOKUP only).
- **owner suggestion:** the reply arm should write `cap_slots[1]`
  and `cap_slots[2]` the way the receive arm does — e.g. r12 plus
  two more registers (r13/r14 are already reserved/in-use — the ABI
  needs a documented slot) or commit to a struct write on the reply
  leg too. At minimum the wrapper should zero `cap_slots[1..]` and
  `length`/`words[1..]` when the arm is regs-only.
  Audit lane does not fix.

#### F-ULIB-1-5 — `virtio_setup_queue` returns `Ok(ret as u16)`: the kernel's doorbell offset is a u64 BAR-relative value and the `as u16` silently truncates it (note — informational today; the kernel writes doorbells itself)

- **surface:** `libveridian/src/syscalls.rs` :486 — `Ok(ret as u16)`
  on the `SYS_VIRTIO_SETUP_QUEUE` reply; kernel side returns the
  computed `notify_off` (`notify.offset + queue_notify_off *
  multiplier` — bounded only by `off + 2 <= bar_len` at
  `kernel/src/syscall/mod.rs` :4846-4850 — i.e. only by the BAR
  window size, which can exceed 64 KiB on multi-queue devices).
- **stream:** virtio queue setup — the doorbell-address return
  channel.
- **reach:** the u16 result aliases the true offset mod 64 KiB — a
  caller that doorbells via the returned offset writes the wrong MMIO
  location. Today the kernel performs the notify itself
  (`virtio_notify_queue` door path) and no in-tree caller uses the
  return value — the lie is dormant, not live.
- **bound analysis:** bounded by whether any consumer trusts the
  return — none today; the kernel's own write path uses the full
  stored offset. Filed for the marshal-honesty record: a u64→u16
  narrowing on a hardware offset is a real truncation waiting for a
  consumer.
- **severity + trigger sketch:** **note** — dead-path today; widens
  to minor the moment a caller uses the return for doorbells.
- **owner suggestion:** widen the wrapper's return type (or the
  door's declared alphabet) to `u64`. Audit lane does not fix.

#### F-ULIB-1-6 — the device-claim pack truncates and aliases: `device_claim` returns `Ok(generation as u32)` on a u64 generation, and `device_claim_target` packs `(namespace << 56) | (id & 0xFFFF_FFFF_FFFF)` — a namespace ≥ 256 aliases without error (note — both callers' domains are small today; the pack has no validation)

- **surface:** `libveridian/src/syscalls.rs` :905 `Ok(generation as
  u32)` — `SYS_DEVICE_CLAIM`'s generation channel narrowed u64→u32;
  :859 `device_claim_target`'s pack — `namespace` occupies bits
  63..56 (8 bits) with no `namespace < 256` check and `id` masked to
  48 bits with no `id < 2^48` check (the mask silently drops high
  bits rather than refusing).
- **stream:** device-claim authority plumbing (domain→cnode claim).
- **reach:** a generation past 2^32 wraps the returned anti-alias
  token (2^32 claims is implausible in-tree; the `u32` return type
  asserts a bound the kernel doesn't keep); a `device_claim_target`
  caller passing namespace ≥ 256 gets a packed word that decodes to a
  *different* (namespace, id) — aliasing two domains to one cnode
  claim without error. Neither is reachable with today's small fixed
  namespace/id constants.
- **bound analysis:** bounded by the pack's input domain — in-tree
  namespaces are small constants; the alias requires a caller to
  pass ≥256. The `& 0xFFFF_FFFF_FFFF` half silently truncates rather
  than refusing — same class as F-ULIB-1-7.
- **severity + trigger sketch:** **note** — latent; the input domain
  is caller-controlled constants, not wire fields.
- **owner suggestion:** assert `namespace < 256 && id < (1 << 48)`
  (or return `Result`) at pack time; widen the generation return to
  u64 to match the door. Audit lane does not fix.

#### F-ULIB-1-7 — `ServiceName::from_str` silently truncates names > 32 bytes: `let len = core::cmp::min(bytes.len(), 32)` produces a different name than the caller asked for, with no error channel (note — every in-tree name is short; the silent-collapse class is the A-S1/A-V1-6 residual pattern)

- **surface:** `libveridian/src/ipc.rs` :13-19 — `from_str` builds
  `ServiceName` by `min(bytes.len(), 32)` copy + zero-fill; the
  caller gets a `Self`, never a `Result`. The *wire-formed* check
  `is_wire_formed` :33-39 validates NUL placement on the wire side —
  a truncated name is wire-formed, just wrong.
- **stream:** client-side name construction for REGISTER/LOOKUP.
- **reach:** two distinct long names sharing a 32-byte prefix
  register/lookup the same service row — a squash-to-prefix aliasing
  of the same class as the first-NUL aliasing filed as A-V1-6 (and
  the registry's append-only posture under A-V1-5 makes the squatted
  prefix permanent). In-tree callers use short constants; the hazard
  is for a future caller passing a peer-derived name.
- **bound analysis:** pure construction-side aliasing; bounded by the
  32-byte prefix collision domain. Not exploitable by today's wire
  alphabet (both request codecs bound `length >= 5` and
  `is_wire_formed` refuses malformed wire forms — the truncation
  happens before the wire).
- **severity + trigger sketch:** **note** — a constructor that can't
  fail will always truncate silently; parity with how `from_message`
  fails closed.
- **owner suggestion:** `TryFrom`-style `from_str -> Result` (or an
  assert); at minimum a `len > 32` debug-print.
  Audit lane does not fix.

#### F-ULIB-1-8 — `cap_transfer[i]`'s `cap_type`/`rights`/`badge` fields are dead metadata — only `cap.object_ref` marshals — and `one_word`'s argument order is inverted vs the kernel's: two latent API traps on the marshal surface (note — the A-V1-1 class on the userland side; no callers of `one_word` today)

- **surface:** `libveridian/src/syscalls.rs` `cptrs[i] =
  cap.object_ref` :95/:177/:275 — the entire marshal of a
  `Capability` is its object_ref cptr; `cap_type`, `rights`, and
  `badge` never leave the struct. `registry/src/main.rs` :160-190
  writes `rights: CapRights::WRITE` into the LOOKUP reply's
  cap_transfer (the A-V1-1 dead-narrowing); `vision_agent/src/main.
  rs` :85-90 writes `rights: CapRights::ALL` with the comment
  "Includes REVOKE for cross-root transfer" — an actively misleading
  assertion of authority that never reaches the wire. And
  `libveridian/src/types.rs` :132 `pub fn one_word(word0: u64,
  label: u64)` vs kernel `ipc/message.rs` :72 `pub fn one_word(
  label: u64, word: u64)` — same function name, swapped parameter
  order.
- **stream:** the message-construction plane — every cap_transfer
  writer and any future `one_word` caller.
- **reach:** a reader of `vision_agent`'s mint sees `ALL`+REVOKE and
  believes the transferred cap carries them — the deposit actually
  transfers whatever the *source* cap held (`resolve_send_caps`
  clones the resolved cap verbatim; only GRANT gates it). On
  `one_word`: a future userland caller porting kernel-side
  `Message::one_word(label, word)` call sites compiles fine and
  swaps the fields — a silent label/word inversion bug shipped by
  type-check-clean code.
- **bound analysis:** both are latent — no live exploit; the
  cap_transfer dead-field is a documented finding already (A-V1-1)
  whose userland side is filed here for the marshal-audit record;
  `one_word` has zero callers.
- **severity + trigger sketch:** **note** — API-shape hazards, not
  live paths.
- **owner suggestion:** delete or fix the unused `one_word` (rename
  to `one_word_wl` or match the kernel order); document on
  `cap_transfer` that only `object_ref` marshals so future writers
  don't mint declarative rights. Audit lane does not fix.

## C. Coverage matrix (surface × bound class — the marshal/authority surface)

| surface | marshal bound | cap-slot fidelity | error-path decode | register contract | provenance |
|---|---|---|---|---|---|
| `ipc_send` | `extra_caps ≤ 3` + null-cptrs refuse :120-123; `cptrs[i]=object_ref` :95 | full — kernel `resolve_send_caps` :444-447 mirrors | MAX-only return, complete | all regs written by asm | n/a (one-way) |
| `ipc_receive` | none needed (no caps sent) | r14 struct read — `RecvOutput` layout verified identical `abi.rs` :798 | MAX-only return | rdi badge decoded but **discarded** :136 — struct badge is authoritative | badge=0 on CALL pendings (`msg.clone()` :3354) vs real on SEND pendings (:361) — asymmetric |
| `ipc_call` | `extra_caps ≤ 3` :183-186 | **slot 0 only** reported :213-215; slots 1-2 unreported (F-ULIB-1-4) | `u64::MAX` → err | rdx/r9/r12 written by reply arm :3855-3866 | `out.badge=0`/`sender_tid=0` stubbed :210-211 — correct shape (a reply has no badge) |
| `ipc_reply_recv` | `extra_caps ≤ 3` :277-280; `length>1` refuse :261 | slot 0 only — same starvation | `u64::MAX`/timeout legs typed | **arms (b)-(e) write wrong/nothing** — F-ULIB-1-1/1-2/1-3 | badge wrong on 4 of 5 arms |
| `ServiceName`/`from_message` codecs | `length ≥ 5` :77/:111 + `is_wire_formed` :33-39 — total on decode | n/a | n/a | n/a | `from_str` truncates :16 (F-ULIB-1-7) |
| `vision_agent` | fixed 22 B / 32 B window — no peer dims | `cap_slots[0]` guarded by `extra_caps_count>0` :52-54 | `== MAX` complete :69 | n/a | registry reply trusted per design |
| `registry` dispatch | `out` reused :50 — stale amplifier (F-ULIB-1-2) | m-U-1 sweep :150-155 bounds claim surface | 0-6 status alphabet total | depends on (b)-(e) — dead gate | `out.badge` never sender's — F-ULIB-1-1 |

## D. Reproduction notes

| finding | mechanism | anchors | severity | observability |
|---|---|---|---|---|
| F-ULIB-1-1 | `rdi = next_msg.badge` (0) / `rdi = endpoint_cap.badge` (receiver's) / input-echo; wrapper `out.badge = badge` tramples the struct | `kernel/src/syscall/mod.rs`:3991,:3939,:4206,:4347,:3478; `kernel/src/ipc/endpoint.rs`:1133,:1143,:1165; `libveridian/src/syscalls.rs`:288,:304; `registry/src/main.rs`:89-90 | **major** — badge gate dead on 4/5 arms; badged client's REGISTER accepted off the fastpath | deterministic — trace rdi per arm; host-provable against the asm map |
| F-ULIB-1-2 | two rax-only arms (`Ok((_,_,is_syscall))` discards deposit; `take_pending_ipc` consumed, nothing written) → wrapper reads inputs + stale `out` fields | `mod.rs`:4051,:4123,:4156-4157,:4371,:4376-4377; `syscalls.rs`:288-310; `registry/src/main.rs`:50,:65 | **major** — stale-name replay, unreported cap slots, wedged owed client | deterministic from arm shape; Site-B reachable on any no-owed iteration |
| F-ULIB-1-3 | chained-block resume `read_volatile(&frame.rax)`; SEND producer → pending_ipc, frame never written → rax=34 | `mod.rs`:4044,:4049,:355-362,:3434-3495; `shared/src/syscall_abi.rs`:172 | **minor** — garbage opcode + deferred redelivery | timing-window — `ipc_send` during a reply_recv block |
| F-ULIB-1-4 | reply leg writes r9=count + r12=slot0 only; r14 struct never written for CALL target | `mod.rs`:3855-3866; `syscalls.rs`:200-215 | **minor** — 1-2 unreported deposited slots per call + stale fields | deterministic — multi-cap reply needed; no in-tree producer today |
| F-ULIB-1-5 | `Ok(ret as u16)` on a u64 BAR offset | `syscalls.rs`:486; `mod.rs`:4846-4850 | **note** — dormant, no consumer | static |
| F-ULIB-1-6 | `generation as u32`; `(namespace << 56)` unvalidated pack | `syscalls.rs`:905,:859 | **note** — latent, small input domain | static |
| F-ULIB-1-7 | `min(bytes.len(), 32)` silent truncate | `ipc.rs`:16 | **note** — prefix aliasing | static |
| F-ULIB-1-8 | `cptrs[i]=object_ref` only marshal; `one_word(word0,label)` vs kernel `(label,word)` | `syscalls.rs`:95,:177,:275; `types.rs`:132; `kernel/src/ipc/message.rs`:72; `vision_agent`:85-90 | **note** — dead metadata + arg-order trap | static |

Counts: 0 critical / 2 major / 2 minor / 4 notes.

## E. Findings summary

| id | severity | title shape |
|---|---|---|
| F-ULIB-1-1 | **major** | reply_recv `out.badge` never the sender's — 4/5 wrong provenances; M-U-2a register gate dead |
| F-ULIB-1-2 | **major** | two rax-only "NO usercopy" arms — input-echo decode + stale `out` replay + unreported deposits |
| F-ULIB-1-3 | minor | chained-block SEND wake reads raw `frame.rax` → opcode 34; pending never consumed |
| F-ULIB-1-4 | minor | CALL reply starves `cap_slots[1..]` — unreported deposits + stale `out` fields |
| F-ULIB-1-5 | note | `virtio_setup_queue` `as u16` — dormant doorbell-offset truncation |
| F-ULIB-1-6 | note | `device_claim` `as u32` gen + `ns << 56` unvalidated pack aliasing |
| F-ULIB-1-7 | note | `ServiceName::from_str` silent >32 B truncation |
| F-ULIB-1-8 | note | `cap_transfer` rights/badge dead on the wire + `one_word` arg-order inversion |

## F. Context register (documented, sanctioned, bounded — not findings)

- **The SEND-side marshal honesty:** `cptrs[i] = cap.object_ref`
  verbatim on all three IPC ops is the declared contract — the
  narrowing intent lives in fields that provably don't marshal
  (A-V1-1's class), but the marshal itself is faithful to the ABI;
  `resolve_send_caps`'s `num_caps ≤ 3` and null-cptrs refusal
  (:444-447) are the kernel's own belt.
- **`extra_words ≤ 7`**: refused at :221 and :3227 — the
  `msg.words[1..(1+n)]` slice bound is exact; no wrap candidate on
  the `1 + extra_words` add (n ≤ 7 by guard).
- **`RecvOutput` ABI fidelity:** field-for-field identical to the
  kernel's `repr(C)` `abi.rs` :798 — verified per field; the u64
  widening of `length`/`extra_caps_count` is sanctioned.
- **`== u64::MAX`-only error checks:** verified complete per door —
  `frame_unmap`/`vspace_create`/`virtio_dma_map`/`virtio_dma_unmap`
  return exactly {0, MAX} kernel-side; `vm_create`/`dma_domain_
  create` threshold-check the typed-error band floor. No `0`-into-
  success ambiguity anywhere in the sweep.
- **The `is_syscall` producer pairing:** `pair_pending_call` +
  `reply_owed`/`reply_thread` — the F-SCH family owns the internals;
  this lane verified only the wrapper-visible consequence (which arm
  writes which register).
- **vision_agent `SHARED_VADDR` fixed window:** the 32-byte map +
  22-byte payload are compile-time constants — no peer field feeds
  a bound; recorded for the commissioned "pixel dims" probe.
- **`msg.info.length = out.length as usize` (:65)**: the u64→usize
  narrowing is value-faithful on x86_64 (usize=u64); not a
  truncation.
- **Prior-fix families consulted and not re-filed:** F-CAP-*/REV
  (deposit narrowing — the caller-side sweep verified live at
  registry :150-155), F-SCH-*/REV (IPC identity/cursors — `take_
  pending_ipc`/`pair_pending_call` internals), F-VIRT-*/REV
  (virtio), A-V1-1/5/6 (registry mint/name posture), A-G1-*, the
  F-MEM/F-SCH/F-39-2/F-LLM/F-ARCH/F-BOOT/F-D3/F-SHELL families —
  each checked where it touches the marshal boundary, none
  re-asserted.

## G. Gaps (named honestly)

- **No TCG leg exercises F-ULIB-1-1/1-2/1-3 live** — all three are
  arm-shape provable (the pin asserts the absence of register writes
  per arm) but no in-image reproducer drives a badged REGISTER
  through the queued arm or a SEND into the chained-block window;
  named, not fabricated.
- **`syscall_frame == 0` reachability on the Site-A arm is asserted
  but not constructed** — the kernel guards it (:3414-3415,
  :3792-3793) as reachable (a blocked TCB without a live frame —
  e.g. migration/teardown edges); `tcb.rs` :514 initializes it 0
  and nothing clears it post-entry; the arm is treated as
  defended-but-broken rather than dead, honestly noted.
- **The pending message's `badge` provenance for SYS_RECV** — the
  `msg.clone()`-vs-`delivered_msg.clone()` asymmetry (:3354/:361)
  is noted inside F-ULIB-1-1's bound analysis rather than filed
  separately: it's the same provenance class.
- **F-ULIB-1-4's reach is producer-gated** — no in-tree service
  replies with >1 cap today; the starvation is ABI-real but
  consequence-empty until a multi-cap replier exists. Filed minor,
  honestly.
- **`user/` and `llm_agent/` wrapper call sites** — audited for
  `cap_transfer`/`out` reuse patterns where they intersect the
  findings (vision's :85-90 mint cited); a full per-caller sweep of
  every `ipc_call` site is the caller-side complement, not this
  lane's surface.
- **Parallel lanes untouched:** U16 (`shell/` fileops — merged at
  HEAD `397cd8ac`), any in-flight corrective lanes — read-only to
  this lane; nothing in-flight cited as landed.

## H. Recommendations (corrective lane shapes)

- **F-ULIB-1-1 → `corr/ulib-badge-1`:** one kernel-side fix kills
  all four arms — every `frame.rdi = X` on a reply_recv delivery
  becomes `frame.rdi = <the delivered message's badge>`:
  `tcb.ipc_badge` on the chained arm (:3939/:3991 — read the field
  `ep.send`/`ep.receive` stamp, not `ipc_message.badge`),
  `pending.message.badge` on :4206 and the :3478-equivalent on
  Site-B :4347 (which today tramples `write_recv_output`'s correct
  struct value). Once the struct and the register agree, the
  wrapper's `out.badge = badge` is provably redundant. Also unify
  the SYS_RECV pending provenance (`delivered_msg` shape for call
  pendings).
- **F-ULIB-1-2 → `corr/ulib-copyout-1`:** delete both "NO
  usercopy" returns — route every Received/pending delivery through
  the shared copyout shape Site-A's *other* arm already runs
  (:4188-4217): `write_recv_output` + rdx/rsi/rdi/r8/r9/r12.
  The label/cap-slot fields are not optional metadata.
- **F-ULIB-1-3 → fold into ulib-copyout-1:** the chained-block
  resume needs the `take_pending_ipc`+pair+copyout consume, or the
  `read_volatile` contract needs its "waker writes the frame"
  precondition to actually hold for SEND producers (it can't —
  `ep.send`'s Delivered arm never writes the receiver frame by
  design).
- **F-ULIB-1-4 → ABI decision:** either extend the reply-leg
  register map (r13 currently reserved-0 at :3493 — a documented
  slot exists) to carry slots 1-2, or write the RecvOutput struct
  for the reply target too; the wrapper can belt it by zeroing
  `out.length`/`words[1..]`/`cap_slots[1..]` when the arm is
  regs-only.
- **F-ULIB-1-5/1-6/1-7/1-8 → the nit pack:** widen `virtio_setup_
  queue` to u64; `Result`-ify or assert `device_claim_target`'s
  pack and the `from_str` bound; delete/rename the unused
  `one_word` or match the kernel arg order; document `cap_transfer`'s
  object_ref-only marshal.
- **Suite note:** the F-ULIB pins re-derive every anchor at
  whatever HEAD they run — the corrective lanes land free of pin
  churn except where a fix changes the pinned line (the pin asserts
  the defect; the corrective flips it, same convention as the
  prior cycles).

## I. Verdict

**`findings-filed` — 0 critical / 2 major / 2 minor / 4 notes.**

The userland wrapper's send-side marshal is honest — bounded
caps, verified-against-door error sentinels, a `RecvOutput` ABI
that is byte-faithful, and codecs that bound everything they
decode. The failure lives at the *delivery-contract* level: the
kernel's SYS_REPLY_RECV has five delivery arms, and only one of
them (the CALL fastpath) delivers the register map the wrapper's
asm decodes — `out.badge` is the sender's identity on exactly that
one arm and garbage on the other four, two arms return `rax` with
no copyout at all (decoding the server's inputs as the message,
over a loop-persistent `out` that replays the last client's
fields), and a `read_volatile` resume delivers the syscall number
itself as word0 to SEND-producer wakes. The registry's M-U-2a
badge gate — the mechanism that was supposed to keep spawned
programs out of the naming authority — is dead on every path but
the fastpath. Everything else is the audit's small-caliber class:
a dormant u16 doorbell truncation, a u32 generation narrow, an
unvalidated namespace pack, a silent name truncation, and two
dead-field API traps.

The lane's HOLD discharges: `audit: cycle delivered —
findings-filed (0c/2M/2m/4n)`.
