# w25-loader-harden -- F-ELF-1 + F-TAR-1 + F-BOOT-1 + F-SPAWN-1 + F-SPAWN-2 + F-VIRTIO-1

Kernel-fix lane closing six loader/boot audit findings
(docs/tracku/AUDIT_FINDINGS.md, `w25-loader-harden | IN-LANE`).
Branched off `origin/wave1/integration` tip `e18cb3b84`.

Grant: `init/src/loader.rs` + `init/src/tar.rs` +
`bootloader/src/main.rs`, edits only inside the cited functions.
The `stage_span` `base:`/`limit:` mega-line in loader.rs is a
frozen union surface -- absent from this lane's diff (verified;
receipt in the sidecar).

## F-ELF-1 (P1) -- unaligned `p_vaddr` underflowed the file offset

`spawn_driver_domain`'s PT_LOAD copy loop computed
`file_off_base = phdr.p_offset + (page_vaddr - phdr.p_vaddr)`.
`start_page = p_vaddr & !0xFFF` rounds the base DOWN, so an
unaligned `p_vaddr` makes the first `page_vaddr < p_vaddr`: the
subtraction underflows u64, and the wrapped value could still
pass `file_pos < copy_file_end && file_pos < elf_data.len()` --
wrong bytes staged silently.

Fix: derive the file offset per byte from the VIRTUAL address --
`vaddr_here = page_vaddr + byte`; `vaddr_here < phdr.p_vaddr`
skips the head fragment (it stays zeroed);
`phdr.p_offset.checked_add(vaddr_here - phdr.p_vaddr)` keeps a
hostile offset a skip, never a wrap. The pinned
`let copy_file_end = phdr.p_offset + phdr.p_filesz;` and the
`file_pos < copy_file_end && file_pos < elf_data.len()` bound
pair stand verbatim. Same shape as pm_loader's F-PMINT-1 arm
and this file's own virtio staging loop.

## F-TAR-1 (P2) -- checked TAR arithmetic

`init/src/tar.rs`: `parse_octal` is `Option`-typed -- each
accumulate step is `checked_mul(8)` + `checked_add`, so a field
wider than `usize` is malformed (`None`), never a wrapped value.
A `member_span` helper clamps the declared `size` to the
archive's real tail (`min(size, len - data_start)`), and every
offset advance is a `checked_add` chain that ends the walk
(`find_file` answers `None`; `visit_members` breaks). Member
slices come back through `self.data.get(..)` -- a bound re-check,
never a raw index.

## F-BOOT-1 (P1) -- kernel deposit is fail-closed

The per-page `AllocateType::Address` claim counted unclaimed
pages and then only `log::warn!`ed before copying anyway -- the
kernel could be written over firmware-owned pages, with the
pending-reserved push only shielding OUR later allocations.
`unclaimed != 0` now panics `[BOOT] {unclaimed}/{kernel_pages}
kernel deposit pages pre-owned -- refusing to boot (F-BOOT-1
fail-closed)`. The `AllocateType::Address(phys)` claim still
precedes the copy and still feeds `PendingReservedSink::push`
(the pinned shape is intact).

## F-SPAWN-1 (P1) -- declared payload that cannot stage denies the spawn

Contract ruling (integrator): a spawn spec that declared
tar-member payload slots MUST stage them -- running payload-less
with declared slots is a contract violation.
`PayloadStage::Failed` now prints `payload staging FAILED --
spawn denied`, calls `spawn_unwind(spec, stage + 1, claimed,
true)`, and returns false -- the TCB never starts. The
no-archive/no-grants `_` arm denies identically (unreachable
in-tree: the only payload spec rides a grant band with the boot
archive; contract-consistent extension of the ruling).

`PayloadStage::Absent` keeps the payload-less contract -- it is
the evidenced "no member" leg, not a violation.

## F-SPAWN-2 (P1) -- payload slots unwind

`spawn_unwind` gained a `spec.payload.is_some()` block revoking
`PAYLOAD_WINDOW_PARK` (262), `PAYLOAD_STAGE_FRAME` (263),
`PAYLOAD_INFO_FRAME` (264), `PAYLOAD_HDR_FRAME` (265) -- placed
after the mem-grant leg and before the stage-span band.
Idempotent on empties (a pre-staging abort leaves the slots
free; revokes are typed `Err`s). Payload state inside the child
-- the moved window cap, the grant-band copies -- dies with
`spec.cnode_slot`'s cascade at the bottom of the ladder.

Documented residual: the phys-addressed VSpace has no destroy
verb -- the only reclamation is `SYS_TCB_DELETE`'s last-binder
teardown, covered by the `tcb_delete` leg on post-bind aborts;
a pre-bind abort leaves the VSpace spend-once (the established
residual the unwind docs already name).

## F-VIRTIO-1 (P2) -- `virtio_unwind` ladder

`spawn_virtio_driver` had ~20 bare `return`s after
`vspace_create`, each leaking the VSpace, TCBs, CNode, minted
caps, endpoints and staged frames. New `virtio_unwind(cnode_slot,
tcb_slot, frame_hi, tcb_bound)` rides every abort past the VSpace
mint:

- staged frame caps `VIRTIO_DRIVER_FRAME_BASE..frame_hi`
  (`frame_hi = current_frame_slot`, `+1` on arms whose failing
  step may have left the in-flight slot populated -- the combined
  retype-or-map arm, mid-copy failures, child-map/stack-map
  failures);
- provider TCB (init slot 232), client endpoint (331), provider
  endpoint (330);
- `tcb_delete(tcb_slot)` only under `tcb_bound` (the final chain
  records whether `tcb_create` bound a thread);
- `cnode_revoke(tcb_slot)`, then `cnode_revoke(cnode_slot)` last --
  the CNode revoke cascades every minted member (self/registry/
  provider/client caps AND the broker-minted VirtioDevice).

The `vspace_create`-failure arm itself stays bare -- nothing is
allocated yet. Same documented VSpace residual as F-SPAWN-2.

## Pins

`kernel/tests/r01a-host/src/r_fix_loader_harden.rs` -- 8 tests:
fixed-shape needles (checked-derive, Option octal, fail-closed
panic, deny-before-start ordering, payload-gate revokes, the
virtio ladder order + every-return-covered count), the
`BASE..LANE_HEAD` declared-files scope guard, the frozen
mega-line diff check, and lane bookkeeping (TRACK-U END row,
lib.rs x3 admits, doc/sidecar/gitignore, US-ASCII).

## Sanctioned re-aims (each tagged `Re-aim (w25-loader-harden)`)

- `r_i_rev1.rs`, `r_i1_corr2.rs`, `r_i_audit1.rs` -- the
  `file_off_base` residual needle swapped for the fixed-shape
  `checked_add(vaddr_here - phdr.p_vaddr)` + head-skip literal
  (the pins' own comments anticipated this lane's fix).
- `lib.rs` `expected_count` census: `init/src/loader.rs` 5_292 ->
  5_402 (three armed cells), `init/src/tar.rs` 113 -> 125 -- live
  recounts at lane tip.
- `r_audit_pmint.rs` -- the init<->pm tar twin pin re-aimed:
  `pm/src/tar.rs` (outside this lane's grant) is pinned to its
  lane-base blob via `git show
  e18cb3b84e39087bd7cc5b94d35ef471f65deb2b:pm/src/tar.rs` -- the
  F-TAR-1 hardening landed init-side only; the pm twin's own
  grant is pending.

## Gates

`cargo check -p init`, `cargo check -p veridian-bootloader`,
`cargo check -p veridian-kernel`, the paired r01a-host suite
(base vs lane-head), `bash tools/check-abi-freeze.sh`, rustfmt
on the touched files, US-ASCII on authored surfaces -- verbatim
tails in `kernel/logs/solo-integration/w25-loader-harden.cmd.txt`
and `kernel/logs/w25-loader-harden/`.
