# Lane 8 adversarial verify, wave 27 (base c45dcbd61, TESTED only)

Fresh verification of the wave-27 merges. Tests and docs only; no
production change. QEMU absent on host: nothing here claims BOOTED or
INTERACTIVELY VALIDATED. Evidence ceiling is TESTED.

Gates: lane8_wave27 filter 5 pass; lane8_ filter 259 pass
(host cargo from /tmp, CARGO_BUILD_JOBS=3, shared target dir,
RUST_MIN_STACK=67108864).

## 1. Overlap predicate edges (Lane 3 proc26) — PASS, overflow LOW latent

The wave-27 overlap form (space.rs:1759-1761: phys < base + len and
base < phys + flen, plus a live mapping slot) was attacked at the
four edges the proc26 grid did not isolate. Mirror rows, all pinned:

- Zero-length range (len 0): a frame at exactly base clears, as it
  must, because phys < base + 0 is false at phys == base. Disjoint
  frames on both sides also clear. The single flagged shape is a
  frame straddling base (phys below base, phys + flen above base):
  true interval overlap with an empty range is false, so the form
  false-positives there and refuses a destroy it could allow. Safe
  direction only (never a missed mapping), and unreachable: len is
  recomputed in the helper as 1u64 << ut.size_bits() (space.rs:1744)
  and every reachable mint gives size_bits 22 (orders 10 and 10,
  space.rs:29 and the frame order beside it), literal 12 (reserved
  region and fallback), or the framebuffer power of two. Six
  UntypedMemory::new sites total, all inside create_root_cspace.
  Note the helper bypasses UntypedMemory::size (checked_shl in
  untyped.rs), so a hypothetical size_bits >= 64 would panic on the
  plain shift in debug builds rather than yield len 0. No reachable
  len-0 untyped exists; graded shape-only.
- Adjacent at exactly base+len: phys == base+len clears (first
  conjunct false), and a frame ending exactly at base clears
  (second conjunct false). The last in-range page still hits.
- Engulfing: a frame starting before base and ending after
  base+len is detected, including by half-page margins each side.
  Exact-fit and contained frames still hit; unmapped shapes never
  fire, engulfing included.
- Overflow arithmetic: the helper uses plain + on both sums with
  no checked, wrapping, or saturating guard (pinned by absence).
  A wrapping mirror (modeling release-mode wrap; host debug would
  panic instead) shows each wrapped sum alone inverts a true hit
  into a miss: base+len wrapping past u64::MAX misses a frame at
  base, and phys+flen wrapping misses a top straddler whose range
  end lands exactly on MAX. Reachable? No: bases are PMM buddy
  allocations (4 MiB blocks), a boot-region start, the literal
  fallback 0xFEC00000, or the framebuffer address; lens are 4 KiB
  or 4 MiB or the framebuffer rounded size; frame flen is forced
  4 KiB for both Frame and IoMem retype. No sum can approach
  u64::MAX. Recorded LOW latent hardening note (a saturating or
  checked form would close it), not a demonstrated defect; no
  production change in this lane.

## 2. set_affinity recheck bypass (Lane 7 sec25) — PASS (benign last-wins)

The sec25 setter (scheduler.rs:3029-3033) rechecks only generation,
dying, snapshotted state equality, and inactivity before writing
affinity_mask then assigned_cpu. It never rechecks assigned_cpu
(pinned absent from the setter window). So the graded interleaving
is real at the decision level: thread Suspended at snapshot,
concurrent setter moves assigned_cpu, thread goes Ready then
Suspended again (inactive), first setter resumes, state matches,
active is none, and the write proceeds over the concurrent
assignment. Mirror rows pin exactly this decision table.

Grade: no harmful interleaving demonstrated; the bypass is benign.
Three facts carry the grade. First, the mask and assignment writes
sit in one THREADS lock hold with no re-lock between them
(scheduler.rs:3032-3033 inside the lock taken just above), so the
surviving pair always belongs to a single caller and is never torn
across writers; last-wins under the lock is a serial order of the
two setters, and each valid_cpu is the first set bit of its own
caller mask (scheduler.rs:2953). Second, in the away-and-back shape
the thread is unqueued at the write: suspend of a Ready thread
removes its ready-queue entry under the queue lock
(scheduler.rs:2810), so no stale queue entry on the old cpu is
left pointing at a thread whose assignment moved. Third, resume
re-reads assigned_cpu fresh in its retry loop, revalidates it
against the queue it locks, and enqueues only through
push_ready_checked_inner (scheduler.rs:2898), so the next resume
uses whichever assignment survived, with mask and cpu coherent.
The harmful sec25 shape (resumed and claimed, Running or active at
the setter) still refuses via the state and active rechecks. The
mask written after a bypass is caller-intended by construction;
the only visible effect is placement last-wins between two
concurrent affinity requests for an unqueued thread, which the
sec25 audit already documented. No defect demonstrated; pins and
this grade only.

## 3. SVM absence recount (Lane 4 linuxboot26) — PASS

Independent recount in svm.rs (3682 lines at this base): LINUX_CMDLINE
0, validate_linux_cmdline 0, build_linux_guest_ 0, comments included.
Positive controls in vmx.rs: each needle occurs there (LINUX_CMDLINE
family, the validate_linux_cmdline definition, the build_linux_guest_
ACPI builder family), so the zero is not vacuous. The SVM guest
constructor still reaches preparation exactly once through
prepare_real_linux_guest_for_backend with the LinuxPrep wrap
(svm.rs:2080-2081). The Lane 4 claim holds verbatim.

## 4. LINE_MAX 128+1 behavioral (Lane 1 shell25) — PASS

Own fixture, independent of the shell25 pattern: a fresh LineEditor
fed 128 printable letter-cycle bytes through route_byte (the guest
wiring). Each byte inserts with len and cursor growing in lockstep
to exactly 128 (LINE_MAX literal 128 at shell_lineedit.rs:67), the
line byte-exact, invariant holding after every byte. The 129th and
130th printables (exclamation, tilde; both absent from the fixture
alphabet) return editor-owned no-op events: len stays 128, cursor
stays 128, line intact. Behavioral confirmation of the shell25
boundary at the exact task shape; no divergence found.

Pins: kernel/tests/r01a-host/src/lane8_wave27_pins.rs (5 tests,
registered in lib.rs). No production code changed.
