# REVIEW-W3-LINUX-GUEST-R2 — hostile independent review of `w3-linux-guest-r2`

Lane under review: `feat/w3-linux-guest-r2` @ `c36cde67` (PR #53), base
`wave1/integration` tip `175cde45`. Claim: KI-2's honest floor achieved —
the release linux-guest carrier (`vmm_smoke` + authored `blob.bin` riding
the bzImage-bearing initramfs tar) ran the real VMCS path end-to-end under
nested-VMX KVM on 3/3 reps (`-cpu Icelake-Server-v5,+invtsc,+vmx` ×2 +
`-cpu host` ×1); the debug carrier parks at KV-U-1 (W1's ring-3 finding,
"root-caused" here via gdb on the QEMU stub: leaked `CORE_QUEUES[0]`
spin-mutex → failed-`try_lock` 10 µs re-arm storm); the literal `/init`
leg stays parked on carrier coverage (inert tar members, gmem window
960 frames ≈ 3.75 MiB < ~14 MiB bzImage, "no domain-side bzImage
consumer"). 2m + 3n findings.

**Verdict: REVISE — 0c/0M/2m/3n.** Every headline claim re-derives on
the committed evidence — the release serials carry the full ordered
VMCS matrix to a real teardown marker on 3/3 nested-VMX reps, the debug
park is committed verbatim, every sha256 recomputes, the diff touches
zero production bytes, and the lane grammar is clean. But the KV-U-1
root-cause section asserts a gdb attach trail that is not committed
anywhere, and it names a specific failure class ("leaked guard on a
dead context") that the committed evidence does not discriminate from
the un-wedged alternatives the source itself documents. Two nits on
the parked-leg bounds (bzImage consumer wording, sideband temporal
bound) and one on a stale suite verbatim.

## Method (independent; nothing trusted from the lane's own pins)

All re-verification is against the lane head `c36cde67`, read-only on
production files. Reviewer re-execution runs in this lane's own run-root.

1. **Committed-evidence re-verification** — every asserted marker
   re-grepped in the committed serials with ORDER checked (not just
   presence); every `.cmd.txt` field re-read; every recorded
   `iter1_log_sha256` recomputed over the committed file; the sideband
   file's line classes counted.
2. **Independent re-execution** — `tools/run-w3-linux-guest-r2.sh`
   re-run on this host (`/dev/kvm` rw, vmx ×16, QEMU 6.2.0, OVMF 4M)
   against a fresh `target/linux-guest/` payload built by the lane's
   own `tools/linux-guest/build.sh` (buildroot 2026.08; tarball sha256
   `87aaca41…` verified by the script's pin).
3. **Source verification** — `kernel/src/sched/scheduler.rs`
   (timer_tick 2259-2288, schedule_next_timer 2369-2403,
   rollback_expired_migrations 1297-… , rollback_timed_out_migration
   1241, start() 3082-…), `kernel/src/arch/x86_64/timer.rs`
   (IRQ-entry print bound t≤3, EOI-before-sched, blocking
   `current_cpu_index`→`R02BI1_FROZEN_TOPOLOGY.lock()`),
   `kernel/src/arch/x86_64/interrupts.rs` (the #NM handler's blocking
   `CORE_QUEUES[cpu_id].lock()` at :184/:218 — documented in-source
   at scheduler.rs:4647 as a self-deadlock), `vmm_smoke/src/main.rs`
   (window radix, `include_bytes!("../payload/blob.bin")`, `mod boot;`
   with zero `boot::` call sites), `tools/run-w3-linux-guest-r2.sh`
   (marker table, per-rep cmd.txt writer, tar staging).
4. **Lane grammar + diff audit** — lib.rs END decl + sorted
   MODS/ROWS inserts re-checked positionally; TRACK-U END row;
   `git diff --name-only 175cde45..c36cde67` scanned for production
   paths (zero hits: kernel/src, shared/src, init/src,
   bootloader/src, abi/ all clean — 17 files, 52,795 insertions,
   evidence + tools + docs + pins only).

## VERIFIED (the headline claims, held)

- **(a) The release carrier ran the VMCS path end-to-end under
  nested-VMX KVM, 3/3 reps.** All three committed serials carry the
  same ordered chain — `[HYP] selected backend=VMX` → `VMXON ok` →
  `VMCS controls ok` → `VMCS host/guest state ok` → `VM-entry
  vmlaunch phys=0x1bf72000` → `vcpu_run[0] exit=CPUID`
  (reason=0xa) → `vcpu_run[1] exit=IO p0=0x10100e9` (qual=0xe90000,
  the 0xe9 debug-console port) → `vcpu_run[2] exit=MSR
  p0=0xc0010114` (reason=0x1f RDMSR) → `vcpu_run[3] exit=MSR
  p0=0x1c0010114` (reason=0x20 WRMSR — the lane's p0 packs the
  access-direction bit, consistent) → `vcpu_run[4] exit=
  EPT_VIOLATION p0=0x6000` (reason=0x30 qual=0x181, door-shifted)
  → `vcpu_run[5] exit=HALT` → `guest exit matrix observed
  (K-class)` → inject(0x40)/pause/kick matrix with the refusal
  band (`VM_UNSUPPORTED`/`VM_DENIED`/`VM_INVALID`) → post-kick
  EPT → `gmem_unmap` ×2 + `re-unmap refused` → `window cnode
  revoked` → `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`.
  The teardown marker is real — it follows the full teardown band
  and nothing follows it in-file. Rep coverage is exactly as
  claimed: two `Icelake-Server-v5,+invtsc,+vmx` reps + one `host`
  rep, each with a per-rep `.cmd.txt` recording
  `backend=nested-VMX-KVM-Intel`, verbatim `carrier_cpu=`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`. **Independent re-execution on this host
  reproduced the full chain to the teardown marker on all reps
  (see below).**
- **(b) The KV-U-1 defect is real and correctly bounded — the
  named sub-mechanism is over-specified (F-1, F-2).** The debug
  carrier serial (`carrier.icelake-vmx-smp1-m512.log`) is committed
  verbatim: HYP probe passes (`backend=VMX`, unrestricted_guest),
  `[SCHED] Scheduler started`, ticks 1-3 print (the handler-entry
  debug print is bounded t≤3 in `timer.rs:60-62` — silence after
  tick 3 is by design, not evidence of handler absence), then ends
  abruptly (the two kv-smoke parked serials do carry the runner's
  `terminating on signal 15` timeout kill line). `local_ticks=0` would
  prove zero successful `try_lock`s (the counter advances only
  inside the `Some(mut q)` arm at :2260-2261) and
  `last_programmed_delay=1` proves exactly one successful arm —
  `start()`'s (`schedule_next_timer` writes `delay=1` whenever
  `ready_count>0`, :2396-2399) — so "the queue is held continuously
  from the first armed tick" is exactly what the asserted gdb state
  would establish IF the attach data were committed (it is not —
  F-1). The re-arm else-branch (`scheduler.rs:2283-2287`,
  `set_oneshot(10)`) and the unconditional per-tick
  `rollback_expired_migrations` (:2362, reaching the blocking
  `CORE_QUEUES[source_cpu].lock()` at :1241 and a 256-slot
  `THREADS[i].lock()` scan) are all real at source. What the
  evidence does NOT discriminate: *which* context holds the queue
  and *in what state* — "leaked guard on a dead context" is the
  least-supported of the consistent hypotheses (F-2).
- **(c) The parked `/init` bound holds at source — one wording
  over-absolute (F-3).** The runner stages
  `vmm_smoke.elf bzImage initramfs.cpio` into one ustar archive
  (runner :273) — the bzImage and initramfs.cpio are inert members;
  the only executed artifact is `vmm_smoke.elf`, whose guest payload
  is the checked-in 4 KiB `payload/blob.bin` (`include_bytes!`,
  main.rs:146). The r30-2 gmem window is a radix-10 cnode
  (`WIN_RADIX_BITS: u64 = 10`, main.rs:332) filled to grant
  exhaustion (`break; // grant exhausted — the real ceiling`,
  main.rs:347); the committed serial shows `r30-2 window frames=960`
  ≈ 3.75 MiB — under the ~14 MiB bzImage either way (and the
  radix-10 ceiling caps the window at 4 MiB regardless of grant).
  "No domain-side bzImage consumer" is accurate at runtime but
  over-absolute as worded: `vmm_smoke::boot` (Phase 30.3 —
  bzimage.rs + zeropage/gdt/acpi/entry builders) is compiled into
  the carrier crate via `mod boot;` (main.rs:40) and exercised by
  the r30_3 host pin; it simply has zero `boot::` call sites on this
  leg's runtime flow (its own header files the live wire as
  K-parked).
- **(d) Evidence-class honesty holds.** Ran vs parked labels are
  correct per leg: the three release serials are ran-class (all
  reach the teardown marker), the debug carrier + both kv-smoke
  serials are parked-class (the kv-smoke pair ends at the committed
  `terminating on signal 15` timeout kill with no vmlaunch/marker;
  the debug carrier ends abruptly at tick-3 — same park shape, the
  kill line just isn't committed for that leg), the no-`+vmx`
  carrier is the env-gate leg (fail-closed
  `UnsupportedCpu` panic at `kernel/src/main.rs:1592`). Every
  `iter1_log_sha256` in the three sidecars recomputes exactly over
  the committed serial it names (`417f67da…`, `8e1b2329…`,
  `7ed50d72…`). The sideband is committed and is a uniform
  50,010-line `Invalid read|write at addr 0xFED4…`/`reason:
  rejected` stream — the early-boot OVMF TPM-probe class the doc
  asserts — though its composition and temporal bound are both
  asserted slightly past the file's content (F-4). One stale verbatim: the sidecar
  records `6998 passed; 39 failed` while an identical-tip
  reproduction produces `6999 passed; 38 failed` — every red is the
  declared census-drift class, so the substance holds (F-5).
- **(e) Lane grammar clean.** `pub mod r_w3_linux_guest_r2;` at
  lib.rs END with the lane comment block; `"r_w3_linux_guest_r2"`
  sorted into MODS after `r_w2_vcpu_sregs_72`;
  `"| w3-linux-guest-r2 |"` sorted into ROWS after
  `| w2-vcpu-sregs-72 |`; TRACK-U END row `| w3-linux-guest-r2 |`
  present (census 462→463); sidecar
  `kernel/logs/solo-integration/w3-linux-guest-r2.cmd.txt` carries
  TIMESTAMP/BASE/BRANCH/VERDICT/SCOPE/ENV PROBE sections with
  RAN+PARKED evidence verbatim; PR base `wave1/integration`.
  The pin file `r_w3_linux_guest_r2.rs` is 8 tests, all green on
  the identical tip.
- **Zero production bytes.** `git diff --name-only
  175cde45..c36cde67` = 17 files: TRACK-U (+1 row), the lane doc,
  the sidecar, 12 files under `kernel/logs/w3-linux-guest-r2/`,
  lib.rs (+16), the pin file, `tools/run-w3-linux-guest-r2.sh`
  (+479). Zero `kernel/src`, `shared/src`, `init/src`,
  `bootloader/src`, `abi/` bytes.

## Independent re-execution

Runner: `bash tools/run-w3-linux-guest-r2.sh` on this host —
`/dev/kvm` rw (chmod 666 per the lane's env note), `kvm_intel
nested=Y`, vmx count 16, QEMU 6.2.0, OVMF 4M vars copy per the
runner's own flow. Payload rebuilt locally by
`tools/linux-guest/build.sh` (buildroot 2026.08 pinned tarball).

- **Payload**: `bzImage` 14,513,152 B with `HdrS` magic at 0x202
  (size + protocol bytes exactly as claimed);
  `initramfs.cpio` 1,881,600 B, sha256 `a932d872…` — **byte-identical
  to the initramfs hash the W1 review cited as uncommitted**
  (its pair `cb96e81b…`/`a932d872…`), so the deterministic
  buildroot chain reproduces and independently corroborates half
  of W1's missing pair.
- **Release carrier 3/3** (`--release --smp 1 --memory 512`,
  `Icelake-Server-v5,+invtsc,+vmx` x2 + `host` x1, 200 s each):
  `terminal_marker=observed`, `marker_misses=0` on every rep;
  sidecars written per rep. The full exit matrix — VMCS controls
  (`pin=0x16 proc=0x852061f2 secondary=0x82 exit=0x36ffb
  entry=0x11fb`), all six ordered exits (0xa CPUID, 0x1e IO,
  0x1f/0x20 MSR, 0x30 EPT_VIOLATION, 0xc HALT) with identical quals
  and RIPs, both vcpu_run param pairs, `guest exit matrix observed
  (K-class)`, post-kick EPT_VIOLATION, and the teardown marker —
  is **byte-identical** to the committed serials on both cpu
  models. Residual diffs are allocator/firmware nondeterminism
  only (PML4/initrd phys addrs, PMM frame counts ±3, memory-map
  entry count, LAPIC calibration ticks, one interleaved serial
  line — see below) plus one ordering shift of init's
  `Initramfs loaded successfully` line.
- **Debug carrier 1/1** (same cpu, `--timeout 200`): the KV-U-1
  park **reproduces** — HYP probe passes, `[SCHED] Scheduler
  started`, `[TIMER DEBUG] cpu=0 tick=1..3`, then silence until
  the runner's timeout kill; no vmlaunch, no marker, matching the
  committed `carrier.icelake-vmx-smp1-m512.log` shape.
- **Serial interleave note**: vmm_smoke's first `alive` line reads
  `tid=[init] File 'pm.elf' not found in initramfs.` in all three
  committed serials and in my rep-1, but `tid=9` in my reps 2-3 —
  a benign print-interleaving race between init's PM-lookup error
  and vmm_smoke's alive line (the committed logs are therefore
  plausible serial captures, not fabricated text; both forms
  reproduce).

## FINDINGS

**F-W3-LINUX-GUEST-R2-1 (m) — the KV-U-1 gdb attach trail is asserted
but never committed.**

The KV-U-1 section ("mechanism root-caused this lane (gdb on the
QEMU stub)") asserts attach-point data as fact: the queue state
(`ready_count=3`, `current=Some(0)`, `local_ticks=0`,
`last_programmed_delay=1`), the residency claim ("BSP sits ~100 %
inside `timer_tick` → `rollback_expired_migrations`"), and a
negative breakpoint claim ("the boot thread's post-`start()`
`loop { hlt }` breakpoint never hits"). No gdb transcript, watchpoint
trail, or breakpoint log is committed under
`kernel/logs/w3-linux-guest-r2/` — the dir carries serials, one
sideband, and sidecars only. These quantities are load-bearing: they
are the only cited basis for "permanently held from before/at the
first armed ~1 µs tick" over the weaker "fails often". This is the
same class as F-W1-LINUX-GUEST_KVM-1 (uncommitted sideband
quantification asserted as evidence), which this lane itself cites
as the rule it is operating under.

FIX: commit the attach transcript (e.g.
`kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt` with the queue dump +
backtrace), or mark the gdb quantities as uncommitted local
observations. Expected-red pin
`defect_m_w3lgr2_1_uncommitted_gdb_trail`.

**F-W3-LINUX-GUEST-R2-2 (m) — "leaked guard on a dead context" is
over-named; the committed evidence establishes a continuously-held
queue, not a dead context.**

Even taking the asserted queue state verbatim, the observables
discriminate only "held from the first armed tick". The specific
claim — the guard leaked *on a dead context* — is inconsistent with
the two most plausible wedge classes the source itself documents,
both of which produce identical observables on a LIVE context:

- A holder wedged spinning on a nested blocking lock while holding
  the queue — `schedule_next_timer` takes `THREADS[cur_idx].lock()`
  at scheduler.rs:2376 under the queue lock, and the unconditional
  per-tick `rollback_expired_migrations` reaches
  `CORE_QUEUES[source_cpu].lock()` at :1241 inside IRQ context;
- A handler wedged on a nested blocking lock while a preempted
  holder's guard stays held — the #NM handler's blocking
  `CORE_QUEUES[cpu_id].lock()` (interrupts.rs:184/:218) is documented
  in-source at scheduler.rs:4647 as exactly this self-deadlock
  ("re-locks this very queue"), and the IRQ path itself takes the
  blocking `R02BI1_FROZEN_TOPOLOGY` lock via `current_cpu_index()`
  on every tick entry (timer.rs:56).

Notably, mere preemption starvation cannot produce the sustained
storm the doc narrates — between handler completions the holder
resumes and drops the guard — so the evidence (if the storm is
real) actually argues *for* a wedge; but which wedge, and whether
"storm" or "wedged-inside-handler", is exactly what the uncommitted
gdb attach was positioned to settle and did not record. "Dead
context" is also loose — nothing kills the context in any of these
classes; a live spin is not dead.

FIX: either commit the discriminator (the holder's backtrace/RIP at
attach — one `bt` settles which leg) or bound the claim: "the queue
is held continuously from the first armed tick; holder state
unestablished — candidate wedges below". Expected-red pin
`defect_m_w3lgr2_2_kvu1_mechanism_overnamed`.

**F-W3-LINUX-GUEST-R2-3 (n) — "no domain-side bzImage consumer
exists" is over-absolute.**

`vmm_smoke::boot` — a bzImage parser plus zeropage/GDT/ACPI/entry
builders (Phase 30.3) — is compiled into the carrier crate
(`mod boot;` at main.rs:40, non-cfg-gated) and exercised by the
r30_3 host pin. It has zero `boot::` call sites on this leg's
runtime flow and its own header files the live wire as K-parked —
so the *bound* is right (nothing consumes the bzImage on this
carrier leg) but the claim as worded denies a consumer that exists
in the same crate. FIX: "no bzImage consumer is wired on this
carrier leg (`vmm_smoke::boot` exists parked)". Expected-red pin
`defect_n_w3lgr2_3_bzimage_consumer_overclaim`.

**F-W3-LINUX-GUEST-R2-4 (n) — the sideband's "ceases before the
stall" bound and its read count are asserted slightly past the
file.**

The committed `kv-u1-sideband.icelake-smp1-m512.log` is 50,010
uniform reject lines — every line a guest_errors TPM-TIS reject,
zero `int` records at all (despite the `-d int,guest_errors` flag
claim), zero timestamps, zero phase markers. Two precision gaps:
(a) the doc's "50,006 `Invalid read at addr 0xFED40000`" folds in
2 `Invalid write` lines — the file's exact composition is 50,004
reads + 2 writes at the base + 4 reads at +0x14/+0x30; (b) "an
early-boot burst that ceases before the stall — during the stall,
zero guest_errors/int activity" asserts a temporal boundary nothing
in-file locates: the burst ceasing is visible only as the file's
end. Both claims are plausible (OVMF TPM probes are early-boot;
the read/write split is immaterial) but, as committed, each is the
unbounded version of itself. FIX: bound the sentence to the
committed content ("50,006 ops — 50,004 reads + 2 writes — at the
TPM-TIS base + 4 reads, an early-boot burst-class capture; the
stall window is not locatable in-file"), or commit a capture that
marks the window. Expected-red pin
`defect_n_w3lgr2_4_sideband_temporal_bound`.

**F-W3-LINUX-GUEST-R2-5 (n) — the sidecar's verbatim suite tail is
stale by one.**

`kernel/logs/solo-integration/w3-linux-guest-r2.cmd.txt:100` records
`test result: FAILED. 6998 passed; 39 failed`; a reproduction on the
identical tip produces `6999 passed; 38 failed`. All 38 reproduced
reds are the declared batched lane-head census class
(463-vs-frozen-462 TRACK-U drift), so the claim's substance holds —
the recorded numbers are simply one revision stale (presumably
pasted from a mid-development run where the lane's own bookkeeping
test was still red). FIX: re-record the verbatim tail or annotate
it. Expected-red pin `defect_n_w3lgr2_5_suite_verbatim_stale`.

## SOUND-in-part summary

The ran-class claim survives hostile re-derivation completely: the
ordered VMCS matrix, the six named exits with correct reasons/quals,
the inject/pause/kick band, the teardown sequence, the rep coverage,
the sidecar fields, and every sha256 all verify — and the legs
reproduce on independent re-execution. The parked-class claims are
honestly labeled and verbatim. The KV-U-1 *defect* (a scheduler
lock-ordering wedge under KVM debug timing, kernel-src and correctly
left unfixed here) is real and correctly bounded. What needs
revision is the *evidence discipline* around it: commit the gdb
trail or qualify it (F-1), and bound the mechanism to what is
established (F-2). The three nits are wording-only.

**Recommended action: REVISE — doc/labels, not code.** The lane's
substance (a real end-to-end VMCS run under nested-VMX KVM, and the
honest parking of what did not run) stands. A corr pass on the lane
doc — commit or qualify the attach data, re-name the mechanism
bound, tighten the two bounds sentences, refresh the sidecar tail —
closes all five findings without touching code.

Review pins: `kernel/tests/r01a-host/src/r_rev_w3_linux_guest_r2.rs`
(runner contract, ordered-matrix ×3, rep coverage + recomputed
sha256s, parked-leg verbatim, KV-U-1 source anchors, /init bound
clauses, evidence-class honesty, lane grammar + zero-production
diff, 5 expected-red defect pins, bookkeeping — 13 tests). Gates:
verbatim tails in
`kernel/logs/solo-integration/rev-w3-linux-guest-r2.cmd.txt`.

## Corrective addendum — `corr/w3-linux-guest-r2`

Per-finding closure on this corrective head:

| Finding | Closure |
|---|---|
| F-W3-LINUX-GUEST-R2-1 (m) | **Closed.** The attach trail is committed verbatim at `kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt` — a fresh reproduction on this lane's kernel image: 11 residency attaches (all inside `timer_tick`, split between the `try_lock` else-branch `set_oneshot(10)` re-arm at scheduler.rs:2287 and the unconditional 256-slot `rollback_expired_migrations` `THREADS[i].lock()` scan at :1299-1336), the `CORE_QUEUES[0]` dump (lock `0x01`, `ready_count=3`, `current=Some(0)`, `local_ticks=0`, `last_programmed_delay=1`), the in-flight IRQ-frame decode, the base-context stack chain, and the hlt-loop breakpoint negative. `defect_m_w3lgr2_1` green. |
| F-W3-LINUX-GUEST-R2-2 (m) | **Closed — discriminator committed, leg named.** The review's fixed shape offered "bound the claim or commit the discriminator"; the corr pass committed it: the base of the IRQ stack decodes to `_start` → `kernel_main` → `sched::scheduler::start` → `MutexGuard<CoreQueue>::deref_mut` → `schedule_next_timer` → `set_oneshot` → `lapic_set_oneshot` → `lapic_write` — a LIVE, preempted context frozen mid-hold inside `start()`'s first timer programming (scheduler.rs:3091-3097), not a dead-context leak. Wedge sustain named: the only path that could drop the queue (`timer_tick_inner` → `execute_switch`) is gated by the same `try_lock`, so the frozen frame never reschedules. Nested-IRQ sustain evidenced (preempted RIP inside `lapic_write`, `rflags` IF=1). `defect_m_w3lgr2_2` green. |
| F-W3-LINUX-GUEST-R2-3 (n) | **Closed.** Bound rewritten to "No bzImage consumer is wired on this carrier leg" — `vmm_smoke::boot` named as the compiled-in, unwired consumer (`mod boot;` at `vmm_smoke/src/main.rs:40`, r30_3 host pin, zero `boot::` call sites on the leg). `defect_n_w3lgr2_3` green. |
| F-W3-LINUX-GUEST-R2-4 (n) | **Closed.** Sideband claim bounded to file content: 50,010 lines = 50,004 `Invalid read` + 2 `Invalid write` at `0xFED40000` + 4 reads at `+0x14`/`+0x30`; early-boot burst-class, no timestamps, zero `int` records — the stall window is not locatable in-file. `defect_n_w3lgr2_4` green. |
| F-W3-LINUX-GUEST-R2-5 (n) | **Closed.** Sidecar gate-1 tail records the identical-tip reproduction (6999 passed; 38 failed; all census-drift class) and annotates the earlier `6998 passed; 39 failed` as a stale mid-development record. `defect_n_w3lgr2_5` green. |

Corr conventions: pins at
`kernel/tests/r01a-host/src/r_corr_w3_linux_guest_r2.rs` (7 tests);
`pub mod r_corr_w3_linux_guest_r2;` at lib.rs END + sorted MODS/ROWS
admits; TRACK-U END row (census 464→465) + impl/rev Evidence cells
amended; sidecar
`kernel/logs/solo-integration/corr-w3-linux-guest-r2.cmd.txt`; corr
doc `docs/tracku/CORR_W3_LINUX_GUEST_R2.md`. Zero production bytes —
evidence/docs/pins only; `tools/check-abi-freeze.sh` rc=0.
