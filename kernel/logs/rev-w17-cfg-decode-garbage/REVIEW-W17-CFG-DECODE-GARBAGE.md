# REVIEW: w17-cfg-decode-garbage (hostile independent review)

Lane: `rev-w17-cfg-decode-garbage` (branch `rev/w17-cfg-decode-garbage`)
Subject: `feat/w17-cfg-decode-garbage`, PR #234, impl head `ddf47aba5ab691a5a13e5053f4e2d54be8e6dcef`
Doc under review: `docs/tracku/W17_CFG_DECODE_GARBAGE.md`
Canonical log under review: `kernel/logs/w17-cfg-decode-garbage/carrier-release.host-smp1-m768.log`
Scope: read-only on production files and lane files; every claim re-derived independently from source and the canonical log. Merge-base vs `wave1/integration`: `ddf47aba5ab691a5a13e5053f4e2d54be8e6dcef` (the impl head itself -- integration is already a descendant of it).

## Verdict: REVISE -- 0c / 0M / 1m / 3n

Every mechanical claim in `W17_CFG_DECODE_GARBAGE.md` re-derives from the
source and the canonical log: no read path can emit `0x83828e19`, the
stale-RDX attribution is correct in mechanism and in git ancestry, the
probe-mask arm window is honest, the BAR slot census is exactly as
documented, the canonical log is fresh and clean at the pinned sha256,
and the zero-production-byte claim holds. One finding is a live defect
on this branch: the rdmsr reply the lane pins as verbatim-correct
truncates the model's own 64-bit MSR answers -- and the lane's own
canonical log carries the truncation. The corrected shape already exists
on the merge target (cross-filed `F-W17PA-REV-1`, closed by
corr-w17-producer-absence at `b9a6517ca`), so the defect pin below
asserts the corrected pair shape and flips green when the merge result
carries it.

## Verified claims (independent re-derivation)

### C-1 No cfg read path can emit `0x83828e19` -- SOUND

Read sources enumerated end to end. `PciCf8::route` (pcihost.rs:187)
serves only `PciFunc::{HostBridge,VirtioBlk,VirtioNet,VirtioRng}` plus
`Absent`/`Disabled`. The CFC read dispatch (linux_leg.rs:5870-5975)
composes `v |= w << (lanes * 8)` from per-function reads, fills dead
lanes with one `0xFF` byte each (`(1u64 << (dead_n * 8)) - 1`), and maps
every non-function outcome through `w11_cfg_decode` (linux_leg.rs:2112)
to `usize::MAX` -> `con::bus_in_default(size)` -- an all-ones fill
(consumer.rs:284: `1 => 0xFF, 2 => 0xFFFF, 4 => 0xFFFF_FFFF`). The
per-function reads return: virtio `cfg_read` image bytes, or the armed
size-probe mask, or the guest-written BAR3 shadow lanes (w12_cfg_read
linux_leg.rs:2330-2354), or a `bus_in_default` on model error; the host
bridge returns its flat image. No read path synthesizes a literal; the
guest's config traffic also could not have produced `0x83828e19` because
it is neither a probe mask (`~0xFF`/`~(0x1000-1)` shapes with type bits
`0x01`/`0x04`/`0x00`), nor an i440FX identity dword, nor an all-ones
fill. `0x83828e19` is unreachable on the read side. Verified.

### C-2 Route decode honest -- SOUND

`PciCf8::reg()` (pcihost.rs:180) is `u16::from(self.raw as u8 & 0xFC)` --
bits 27:24 (the i440FX extended-register field, cf. PIIX 0xCF8
CONFXADD's ignored high nibble on this model) fold into the
dword-aligned register, so type-1 addresses with ext-reg bits set still
land on the same 256-byte window; `enabled()` is bit 31; `route()`
orders Disabled (clear enable) before Absent (`bus() != 0 ||
func() != 0`) before the dev match. `off = reg() + cfc_off` stays inside
`0..255` for the CFC window the arm clamps. `w11_cfg_decode` maps
VirtioBlk -> slot 0 (00:02.0), VirtioNet -> slot 1 (00:03.0),
HostBridge -> slot 2 (00:00.0), VirtioRng -> slot 3 (00:04.0), every
other outcome `usize::MAX`. Absent-vs-Disabled census split on
`w11_cf8.enabled()` in the `_` arm. Verified.

### C-3 BAR census per mounted function -- SOUND

virtio/pci.rs constants: `IO_BAR = 0` (`IO_BAR_BYTES = 256`, type bit
`0x01`), `NOTIFY_BAR = 1` (`bar_is_64`, type bits `0x04`,
`NOTIFY_MULTIPLIER = 0x1000`), `MSIX_BAR = 3` (`MSIX_BAR_BYTES =
0x1000`). `bar_owner` (pci.rs:529) maps BAR2 -> owner 1 (the high dword
of the 64-bit notify BAR) and BAR4/BAR5 -> `None`; unimplemented slots
read back image zero and drop writes (`return Ok(false); //
unimplemented BAR -- write dropped`, pci.rs:648). The BAR3 (MSI-X)
image is served by the w12 shadow machinery: full-dword BAR3 writes pin
the transport page value while `w12_cfg_read` swaps the guest-written
lanes back into the dword (`w11_bar3_span` + shadow bytes,
linux_leg.rs:2330-2354) -- the read-back is the guest's own dword, the
model retains the pinned feed. The host bridge carries no BARs: `new()`
programs only identity/class/subsystem bytes; `0x10..0x28` reads 0 and
writes drop into `ro_writes`. Verified.

### C-4 64-bit high-dword slot honest -- SOUND

`bar_owner(2) = 1` because `bar_size[2] == 0 && bar_is_64[1] &&
bar_size[1] != 0`. Probe reads of BAR2 return the high half of the
mask (`(mask >> 32) as u32`, pci.rs:544-545); probe reads of BAR1
return `(mask as u32) | 0x04`. A full-dword BAR2 write stores
`value & (mask64 >> 32)` into the image slot (pci.rs:618-637) without
arming through the lo dword's gate. The hi dword is a real separate
config dword, not a mirror. Verified.

### C-5 Probe-mask arm window honest -- SOUND

`cfg_write` (pci.rs:609-649) gates the arm on `size == 4` AND
`value & field_mask == field_mask` (`field_mask != 0`), sets
`bar_probe[owner] = true` and stores nothing; the next full-dword
write clears `bar_probe[owner] = false` and stores the masked base plus
the hardwired type bits on the lo dword (`(value & field_mask) |
type_bits`). The swap only applies while armed (`if
self.bar_probe[owner]` in `cfg_read`, pci.rs:581). Partial (size<4)
writes skip the whole gate and byte-merge raw into the image -- the
bypass is F-W17CG-REV-4. Verified.

### C-6 Stale-RDX attribution + ancestry -- SOUND (mechanism); the pinned reply shape is F-W17CG-REV-1

The rdmsr arm (linux_leg.rs:6161-6184) writes `VCPU_REG_RAX, v` then
`VCPU_REG_RDX, 0` on this branch, carrying the mechanism comment
verbatim: an `rdmsrq_safe` probe on an unmodeled MSR used to read the
guest's pre-exit RDX as the high dword, `base = stale_rdx << 32`
parsed as a phys WARNed inside `__ioremap_caller`. The old canonical
log carries the WARN verbatim: `WARNING: arch/x86/mm/ioremap.c:206`
with `RBP: 83828e1900000000`, `RBX: 000000000083828e`, the call chain
`__parse_discovery_table -> uncore_discovery -> intel_uncore_init`,
`GS:ffff88808c08c000`. Ancestry verified with `git merge-base
--is-ancestor`: `077a21112` (the producer-absence RDX fix) IS an
ancestor of the lane base `f86b3ae70` and is NOT an ancestor of the
inject-starvation impl tip `794f28019` -- the lane's base carries the
fix, the old log's tree did not. Attribution verified.

### C-7 Fresh canonical log -- SOUND

`kernel/logs/w17-cfg-decode-garbage/carrier-release.host-smp1-m768.log`:
sha256 `b185e28ad50c3a7f29c6317dca1e7aa5151676ce0738ed4e29bfd8e8548e6861`
(verified), 84,367 lines, zero hits on `ioremap: invalid physical
address` and on `83828e19`. Frontier chain in order: `w16 pfprobe
begin` (34916) -> `touch/touched/read/touch2/sink=0` -> `pfprobe
continued` (43154) -> `w15 post-userspace bound: 8192 kernel exits,
last user rip=0x479363` (84253) -> `w4 run done: exits=14012
guest_bytes=1625 unsupported_msrs=0` (84345) -> `w15 done:
kernel_hi=1 user_exits=963 init_exits=963 first_rip=0x40216f
@exit=3887 last_rip=0x479363 exc_lines=16` (84360) -> `w16intx done`
(84363) -> `w15net done: cfg=5,0 io=0,0 ...` (84365) -> `exiting;
teardown via SYS_PROCESS_EXIT` (84367). The w13 mechanism census is
verbatim `cf8_wr=87 cf8_rd=2 cfc_wr=0 cfc_rd=84 hb=9 blk=6 net=5 rng=5
absent=59 dis=0 mal=0 ro=0` at both print sites (28962, 84351). `No
irq handler` totals 10 (0.64 x1, 0.32 x1, 0.48 x8). Verified.

### C-8 Pin hygiene + zero production -- SOUND

All 10 lane pins in `r_w17_cfg_decode_garbage.rs` pass on the branch.
`git diff f86b3ae70..ddf47aba5 -- kernel/src shared/ vmm_smoke/` is
empty; the lane touched only its pin file, doc, sidecar, TRACK-U row,
lib.rs admits, gitignore negation, and the canonical log. Verified.

## Findings

### F-W17CG-REV-1 (m) -- the pinned rdmsr reply shape truncates the model's own 64-bit MSR replies

On this branch the reply writes `VCPU_REG_RAX, v` and unconditionally
`VCPU_REG_RDX, 0` after every answered read. `msr_read_kind` is
`msr_write_kind` (consumer.rs:722/738): `0xC000_0100` -> `FsBase` and
`0xC000_0101` -> `GsBase` are modeled MSRs whose shadows are full u64.
For those reads the architecturally correct reply is `EAX = v &
0xffff_ffff`, `EDX = v >> 32`; the pinned shape instead leaves
RAX[63:32] set (where hardware zeroes it) and drops v's entire high
dword. The truncation is live in the lane's own canonical log:
`w8 msr w0xc0000101=0xffff88808c08c000` (L22578) then `w8 msr
r0xc0000101` (L33225) -- the guest reads back `0x000000008c08c000`
for a base it wrote as `0xffff88808c08c000`. Bounded blast radius:
the run closed clean and the truncated answer was not written back,
but any guest path doing `rdmsrl(MSR_GS_BASE)` is mis-served. The
defect is already filed as `F-W17PA-REV-1` and already fixed on the
PR's merge target by corr-w17-producer-absence (`b9a6517ca`:
`VCPU_REG_RAX, v & 0xffff_ffff` + `VCPU_REG_RDX, v >> 32`), so the
charge here is that the lane's `rdmsr_rdx_zero_verbatim` pin ratifies
the pre-corr shape as the fix verbatim -- on the branch's own evidence
it is not the correct shape. The defect pin asserts the pair shape and
guards the merge result.

### F-W17CG-REV-2 (n) -- doc narrative over-claims the frontier

The doc states the guest "passes `Freeing unused kernel image` and the
ptdump check". The canonical log's cmdline boots `rodata=off`
(L16641), which disables the ptdump rodata check, and neither
`Freeing unused kernel image` nor any ptdump/rodata WARN appears at
loglevel=3 -- the literal has zero hits. The frontier substance is
independently proven by stronger markers (pfprobe completion, `w15
post-userspace bound`, `user_exits=963`), so only the narrative is
loose.

### F-W17CG-REV-3 (n) -- this lane's integration merge leaked a diff3 block into `.gitignore`

The merge of this lane into wave1/integration (`794a0ecaa`) committed
an unresolved diff3 block into `.gitignore` lines 61-70 (`<<<<<<<`,
`||||||| f86b3ae70`, `=======`, `>>>>>>> origin/feat/w17-cfg-decode-garbage`);
the integrator healed it at `7618c9ba7`. The lane's own committed
`.gitignore` is clean at both `f86b3ae70` and `ddf47aba5` -- an
integrator-side conflict-resolution slip during this lane's merge, not
a lane artifact. Noted so the audit sweep knows the provenance.

### F-W17CG-REV-4 (n) -- partial BAR writes byte-merge raw into the image

A size<4 write to an implemented BAR skips the probe gate entirely and
byte-merges `value` verbatim into `cfg[]` (pci.rs:641-646): it can set
or clear the hardwired type bits (BAR0's `0x01` I/O bit, BAR1's `0x04`
64-bit bits) without passing the state machine. Unreachable on the
evidence -- PCI enumeration probes are full-dword and `cfc_wr=0` in
the canonical log -- but the model's contract is weaker than real
i440FX cfg-write semantics for byte/word BAR traffic.

## What the verdict asks

No impl-lane rework for F-W17CG-REV-1: the corrected reply pair is
already on `wave1/integration` (corr-w17-producer-absence,
`b9a6517ca`); the expected-red `defect_m_w17cg_rev1_rdmsr_reply_pair_shape`
pin in `kernel/tests/r01a-host/src/r_rev_w17_cfg_decode_garbage.rs`
asserts that shape and closes when the merge result carries it. The
three notes carry n-pins binding current truth; none is charged to the
lane beyond documentation accuracy (F-W17CG-REV-2).

## Evidence tail

- canonical log sha256
  `b185e28ad50c3a7f29c6317dca1e7aa5151676ce0738ed4e29bfd8e8548e6861`,
  84,367 lines, 0 `ioremap: invalid physical address`, 0 `83828e19`.
- `git merge-base --is-ancestor 077a21112 f86b3ae70` -> yes;
  `git merge-base --is-ancestor 077a21112 794f28019` -> no.
- `git diff f86b3ae70..ddf47aba5 -- kernel/src shared/ vmm_smoke/` -> 0 bytes.
- live truncation: L22578 `w8 msr w0xc0000101=0xffff88808c08c000`,
  L33225 `w8 msr r0xc0000101`.
- `.gitignore` diff3 block present at `794a0ecaa` (lines 61-70),
  absent at `f86b3ae70`, `ddf47aba5`, and `7618c9ba7`.
- impl pins: 10/10 green on `ddf47aba5`.
