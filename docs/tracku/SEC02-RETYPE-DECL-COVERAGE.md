# SEC-02 — unowned declared-window retype mints (bootcheck Phase 7 Part 4)

**Class:** privilege-boundary / capability mint from an unowned declared
resource.
**Status:** ROOT-CAUSED, not yet fixed. Fix is specified below; the
regression that encodes the invariant is in tree.
**Baseline:** `alpha/integration` @ `3ccab05b9`.

## 1. Demonstrated failure (runtime, observed)

```
[init] --- Phase 7 (Part 4): IoMem & MMIO Guarding ---
[init] ✓ Usable RAM to IoMem rejected correctly
[init] ✓ MMIO to Frame rejected correctly
[init] ERROR: unowned declared-window retype minted a cap!
```

`serial-l2.log:25550-25553` (lane-2 boot tree). Leg source:
`bootcheck/src/gauntlet.rs:2704-2712`.

## 2. Why the first two legs refuse and the third does not

All three legs are `SYS_RETYPE`; the refusal asymmetry is structural, not
incidental:

| Leg | Call | Refusal point | Nature |
|-----|------|---------------|--------|
| 1 | `(slot 1 usable-RAM untyped) -> IoMem` | `cap/space.rs:3386-3388` `if in_usable { return Err("Usable RAM cannot be retyped to IoMem") }` | **unconditional** |
| 2 | `(slot 20 MMIO untyped) -> Frame` | `cap/space.rs:3364` `validate_retype_request` | **unconditional** |
| 3 | `(slot 20 MMIO untyped) -> IoMem` | `cap/space.rs:3396-3422` §1.3 ownership gate | **conditional on a window match** |

Legs 1 and 2 are refused before any inventory is consulted, so they stay
green no matter what the platform wired. Leg 3 is class-legal
(MMIO -> IoMem is exactly the sanctioned pair), so its *only* refusal is
the ownership gate — and that gate is an `if let Some(tree)` block whose
body runs **per declared record that overlaps the retype window**:

```rust
// kernel/src/cap/space.rs:3396
if let Some(tree) = claim_inventory_tree() {
    let retype_window = MmioWindow::new(target_phys, total_size)…;
    for device in tree.devices() {
        if !device.resources().mmio_windows().any(|w| w.overlaps(retype_window)) {
            continue;                    // <-- no record covers the window
        }
        match ownership::owner_of(&device.id()) { … _ => return Err(…) }
    }
}
```

**If no declared record overlaps the window, the loop body never runs and
the retype is admitted** — the documented INV-DD-12 "undeclared foreign
ranges stay retype-legal" rule.

## 3. Root cause: the declared record does not cover the window that is carved

The two bases come from **different derivations**:

- **Authored record** — `kernel/src/platform/wiring.rs:268-275` registers
  `DeviceId(ns=D..., id=2)`, `DeviceType::Generic(0x20)` at
  `hints.reserved_page`, length `0x1000`.
  `hints.reserved_page` is defined at `kernel/src/main.rs:1444-1452` as
  *the first non-Usable memory-map region base*, fallback `0xFEC0_0000`.
- **Slot-20 untyped** — carved at `kernel/src/cap/space.rs:3200-3245`
  from the first **eligible** `Reserved`/`MMIO` region, excluding
  `KERNEL_OWNED_MMIO` (IOAPIC `0xFEC0_0000`, LAPIC `0xFEE0_0000`),
  ACPI-programmed MMIO, bootloader reserved ranges and the framebuffer —
  and since F-UR-6 (`kernel/src/cap/space.rs:3249-3259`) with **no
  fixed fallback**.

Observed at boot:

```
serial-l2.log:1400  [CAP] Created MMIO/Reserved Untyped at slot 20 for phys 0x800000
serial-l2.log:1401  [CAP] Created Framebuffer Untyped at slot 21 for phys 0x80000000 (size_bits=21)
```

Slot 20 is at **`0x800000`**. `hints.reserved_page` is the *first
non-Usable region*, which is not that base. The authored record therefore
describes a window nobody retypes, and the window Ring 3 *can* retype
(`0x800000`) is declared by nobody — so the ownership gate has never
covered it and answers "undeclared, legal".

Ruled out: the inventory is **not** missing. `claim_inventory_tree()`
returns `Some` on this boot —
`serial-l2.log:1186 [PHASE2] platform manifest frozen … installed=true`,
`:1263 … devices=11`. The gate is reachable; it simply finds no covering
record.

**Consequence.** Any domain holding a slot-20-shaped MMIO untyped can
retype it to an IoMem capability and map it, with no claim and no
ownership check. The `Generic(0x20)` record that is supposed to gate it
is anchored on the wrong physical page.

## 4. Fix (specified, fail-closed, not yet landed)

The declaration and the carve must be the **same fact**. Two acceptable
shapes; the first is preferred:

1. **Carve follows the declaration.** In the slot-20 carve
   (`cap/space.rs:3200`), if the inventory holds the reserved-page record
   (`ns=…, id=2`), carve at *that* record's window base instead of
   re-deriving; keep the eligibility scan only as the fallback when no
   record is authored. Then `slot20_base == record_base` by construction
   and the gate fires.
2. **One shared predicate.** Extract the eligibility predicate
   (kernel-owned MMIO + ACPI-programmed MMIO + reserved ranges +
   framebuffer exclusions) into one function and call it from both
   `main.rs::boot_resource_hints` (for `reserved_page`) and the carve.
   Weaker than (1): it makes the two agree only while both call sites stay
   in sync — exactly the invariant F-UR-6 already broke once.

Neither shape may weaken the gate, special-case the gauntlet, or make the
bootcheck leg accept a mint. `INV-DD-12` must survive: genuinely
undeclared ranges stay retype-legal.

## 5. Regression in tree

`kernel/tests/r01a-host/src/r_bootcheck_iomem_gate.rs` pins the predicate
with the authored inventory installed and no ownership record:

- `unowned_declared_window_retype_is_refused` — the defect, at the
  Sysret gate: must return
  `"IoMem retype over a declared device window requires ownership"`
  and must not install the cap.
- `unowned_declared_window_retype_is_refused_for_a_minimal_root` — the
  gate is an ownership question, never a profile question (bootcheck
  carries no SystemManager profile, F-E2E-SH-3).
- `undeclared_foreign_window_retype_stays_legal` — INV-DD-12 guard: the
  fix must produce the *right* refusal, not "refuse every IoMem retype".
- `a_released_claim_does_not_admit_the_retype` — `owner_of` must be
  `None` when nothing owns the window.

**Honest scope.** These tests are behavioural over the path-included
`CapabilitySpace`, but they exercise the gate *with a covering record*;
they cannot by themselves catch the coverage defect in §3, because the
mis-anchored record is authored at boot from `BootResourceHints`. The
coverage defect is gated by the bootcheck leg itself
(`[init] ✓ declared-device retype refused without ownership`), which is
the runtime gate. A host-level pin for §3 requires the
declaration-and-carve derivation to be extractable — that is part of the
fix, and the test should be written against the extracted predicate.

**Environment note.** `kernel/tests/r01a-host` does not compile on the
Windows host: `r42_3.rs:30` and `r_e2e_shell_lifecycle.rs:232` use
`std::os::unix::fs::PermissionsExt`, and `build.rs` requires
`R01A_HOST_REPO_ROOT`. Its CI invocation is
`cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path …/r01a-host/Cargo.toml`
(`tools/validate_phase6.sh:67`), i.e. Linux. The regression above is
therefore verified by compilation on Linux only.

---

## 6. Follow-up landed (host-testability gap closed)

### The single definition

`kernel/src/platform/reserved_window.rs` (unconditional, `core`-only,
host-mountable):

```rust
pub struct ReservedWindow { pub base: u64, pub len: u64 }
pub struct Candidate { pub base: u64, pub len: u64, pub blocked: bool }

pub fn decide_reserved_window(
    declared: Option<ReservedWindow>,
    candidates: impl Iterator<Item = Candidate>,
    object_size: u64,
) -> CarveDecision            // Carve(ReservedWindow) | Nothing(NothingReason)
```

Semantics: with a declaration, **only that exact base** is admissible; an
eligible region elsewhere is not a substitute (that substitution *is*
SEC-02). Without one, the first eligible region wins. A declaration the
eligibility scan rejects yields `Nothing(DeclaredBaseNotEligible)` — no
window carved.

### The two call sites

| Site | Consumes |
|------|----------|
| `cap/space.rs` slot-20 carve (~:3280-3340) | calls `decide_reserved_window(declared_window, classify(regions), 0x1000)`; publishes the result into `CARVED_RESERVED_WINDOW` |
| `cap/space.rs` §1.3 gate, `retype_into_slot` (~:3522) | `carved_reserved_window()` — refuses when the retype window overlaps the published window and the caller is not the owner; **refusal-only**, never adds a binding |

`declared_window` is still read from the authored record (the declaration
is the input). If it is not eligible the carve logs
`[CAP] SEC-02: declared reserved page … is not an eligible Reserved/MMIO
region` and re-decides without it — so slot 20 can never disappear, which
the first (reverted) shape could have done when `hints.reserved_page` is
itself ineligible.

### The test that would have caught SEC-02

`kernel/tests/reserved-window-host/` (standalone crate; mounts only the
predicate; builds on Windows **and** Linux):

```
$ cd / && cargo test --manifest-path .../kernel/tests/reserved-window-host/Cargo.toml
test tests::divergent_declared_base_carves_nothing ... ok
test tests::pre_fix_logic_diverges_from_the_single_definition ... ok
test tests::agreeing_declared_base_carves_and_is_gated ... ok
test tests::a_blocked_declared_base_carves_nothing_even_when_it_is_first ... ok
test tests::a_declared_base_further_down_the_map_is_still_honoured ... ok
test tests::no_declaration_carves_the_first_eligible_region ... ok
test tests::no_eligible_region_carves_nothing ... ok
test tests::a_region_smaller_than_the_object_is_never_carved ... ok
test tests::window_overlap_matches_the_gate_semantics ... ok
test result: ok. 9 passed; 0 failed
```

`pre_fix_logic_diverges_from_the_single_definition` writes the old rule
out and asserts it returns the eligible page `0x800_0000` where the
predicate returns `Nothing` — the divergence is demonstrated, not
asserted in prose.

### r01a-host, run the canonical way (WSL Ubuntu)

`kernel/logs/l7-run-r01a-host.sh` reuses lane 5's mechanism (`cd /`,
`R01A_HOST_REPO_ROOT`, `RUST_MIN_STACK=8388608`):

```
$ MSYS_NO_PATHCONV=1 wsl -d Ubuntu -- bash /mnt/c/.../n7-sec/kernel/logs/l7-run-r01a-host.sh \
      r_bootcheck_iomem_gate -- --test-threads=1
test r_bootcheck_iomem_gate::tests::a_released_claim_does_not_admit_the_retype ... ok
test r_bootcheck_iomem_gate::tests::undeclared_foreign_window_retype_stays_legal ... ok
test r_bootcheck_iomem_gate::tests::unowned_declared_window_retype_is_refused ... ok
test r_bootcheck_iomem_gate::tests::unowned_declared_window_retype_is_refused_for_a_minimal_root ... ok
test result: ok. 4 passed; 0 failed; 16077 filtered out
```

No test is left that does not compile on this host.

### Still boot-gated

- The carve's published window is `None` until the SystemManager cspace
  is built, so the gate's new leg is inert before that — by design, but
  unexercised at runtime.
- No host test sets `CARVED_RESERVED_WINDOW` (the carve is boot-only); the
  gate's published-window leg is therefore covered only by inspection.
  A test-only setter would close this and is the obvious next increment.
- Whether leg 3 now prints `✓ declared-device retype refused without
  ownership` remains lane 8's boot observation. **Nothing here claims
  runtime behaviour.**

---

## 7. CORRECTION — what Lane 8's boot actually proved

Lane 8's integration boot (`i-alpha/kernel/logs/sec02/serial-l8-sec02.txt`,
base `0a8a0a29e`) shows:

```
[SYSCALL] SYS_RETYPE: Usable RAM cannot be retyped to IoMem
[init] ✓ Usable RAM to IoMem rejected correctly
[SYSCALL] SYS_RETYPE: invalid capability pointer          <-- leg 2
[init] ✓ MMIO to Frame rejected correctly
[SYSCALL] SYS_RETYPE: invalid capability pointer          <-- leg 3
[init] ✓ declared-device retype refused without ownership
```

`grep -c "requires ownership"` = **0**. Leg 2 — which never touches the
ownership gate — fails with the *same* message as leg 3. That message is
what an EMPTY source slot produces. So on that tree the window was not
retypeable because **slot 20 had no cap at all**, not because the gate
refused. §6's "the published-window leg is covered" claim is about the
host suite, and it stands; the *runtime* claim did not.

**Cause.** `d4519f39e` pinned the carve to the authored record's base and
carved nothing when that base was not an eligible region. Fail-closed,
but the defence engaged was absence, not ownership.

**This commit (86c00c1c8 + this correction) changes the polarity back:**
`decide_reserved_window` carves the **eligible** page; an ineligible or
missing declaration only re-anchors, it never removes the carve:

```
decision = decide_reserved_window(declared, regions, 0x1000)
if decision == Nothing(DeclaredBaseNotEligible):
    log "[CAP] SEC-02: declared reserved page … re-anchoring …"
    decision = decide_reserved_window(None, regions, 0x1000)   // always carves
```
So slot 20 exists whenever **any** eligible region exists, and the
published `CARVED_RESERVED_WINDOW` is the same window the gate checks.
An unowned retype over it is refused **by the gate**, with its own
signature — the second defence survives a future path that carves for
another reason.

**Active defence after this commit:** the ownership gate (not absence).
Absence is now only possible when no eligible region exists at all, which
the boot markers distinguish (below).

### Image-versioned markers (`F-L7-SEC02-1`)

Following `[CONSOLE] refusal-gate F-L1-BUSY-1`:

| Wire line | Meaning |
|---|---|
| `[CAP] refusal-gate F-L7-SEC02-1 armed window=0x… len=0x…` | the gate is armed on that window (printed at carve, pre-UART-claim) |
| `[SYSCALL] SYS_RETYPE: refusal-gate F-L7-SEC02-1: unowned IoMem retype over a declared device window refused` | **the gate refused** |
| `[SYSCALL] SYS_RETYPE: invalid capability pointer` | **no cap to retype** — slot 20 empty |
| `[SYSCALL] SYS_RETYPE: Usable RAM cannot be retyped to IoMem` | leg 1 class refusal (unchanged) |

The refusal rides the error string rather than a `serial_println!` inside
`retype_into_slot`, deliberately: that path is already proven to reach
the wire post-claim (Lane 8's log carries `SYS_RETYPE` lines there),
whereas an extra print under `CAP_SPACE` would add a lock-order question.

### One boot command

From the tree root (Git Bash), on a tree containing this commit:

```bash
bash tools/check-boot-smoke.sh --init-features blk-conf-profile \
    --timeout 1500 --memory 256M \
    --log kernel/logs/sec02/serial-l8-sec02-gate.txt
```

Then, in that log:

- `[CAP] refusal-gate F-L7-SEC02-1 armed window=` present → the image
  carries the gate and a window exists.
- the leg-3 `SYS_RETYPE` line immediately before
  `✓ declared-device retype refused without ownership` must contain
  `refusal-gate F-L7-SEC02-1`. That is the pass condition for
  "the gate refused".
- If instead it contains `invalid capability pointer`, the gate was not
  what refused (empty slot) — the §7 regression, not a pass.
- If `armed` is absent **and** no `[CAP] Created MMIO/Reserved Untyped at
  slot 20` line appears, no eligible region existed at all; that is a
  third state and must be reported as such, not read as a gate pass.

**Not claimed:** none of this has been booted from this branch. The
runtime pass remains Lane 8's observation.

---

## 8. Defence in depth: every carve that hands Ring 3 a retypeable window

### The inventory (only two sites exist today)

Both are in `cap/space.rs::create_root_cspace`, which mint foreign
(CapType::Untyped) caps over physical windows into the bootstrap root.

| # | Carve | Window | Ring 3 can retype to | Protection before this commit |
|---|-------|--------|----------------------|-------------------------------|
| 1 | slot 20 `BOOTSTRAP_ROOT_MMIO_RESERVED_SLOT` (`space.rs:3407`), carve publishes at `space.rs:3372` | first **eligible** Reserved/MMIO page, 4 KiB | IoMem, Frame | published window + `Generic(0x20)` record → gate |
| 2 | slot 21 (hardcoded `21`), carve publishes at `space.rs:3460` | `fb.address`, `size = 1 << floor_log2(fb.size)` — the **entire** framebuffer | IoMem, Frame | **only the first 4 KiB**: the `Display` record's window is authored `len = 0x1000` at the fb base (`platform/wiring.rs:256,260`) |

**Site 2 is a live, unowned-MMIO surface, not a future risk.** The console
server retypes it to IoMem page-by-page for 1000 pages
(`bootcheck/src/payload_console.rs:304-306`) and *spins* on refusal
(`CON_ERR_RETYPE` → `loop { yield }`), and no domain claims the `Display`
record. Gating it today would break the console, so it is **not** gated —
but it is no longer silent: the carve now publishes an explicit
`GatePolicy::Exempt("console display path …")`.

The single-page scope is a *deliberate, documented* decision, not an
oversight -- `platform/wiring.rs:247-253` states: "The declared window is
a single page at the fb base -- the claim anchor for ownership of the
display device. The pixel buffer is NOT claimed through this window [...]
the buffer itself is reached through the slot-21 untyped + per-page map
path the console already uses." That is exactly why the right move here
is to make the exemption explicit and reasoned rather than to gate a path
the console depends on. Narrowing it is a design change (bounded IoMem
claim windows, ref 26.5) belonging to the console/claim lane, not a
security fix to be smuggled in here.

### The mechanism is keyed off the carve decision, not the slot number

`PublishedWindows` (`platform/reserved_window.rs`) is a 4-slot set of
`{ window, device_id, policy }`. Both carves publish. The gate asks
`gated_carved_window(target_phys, total_size)` — i.e. *"does this retype
land inside a window some carve installed, and is that window gated?"* —
with **no knowledge of slot 20**. A carve added tomorrow is covered the
moment it publishes, and `policy` is a required field, so a new carve
cannot be silently ungated: it must choose `RequireOwnership` or name the
reason it is `Exempt`.

Answered: *"what protects a window created by another path tomorrow?"* —
nothing did; now the publication step does, by construction.

### Ordering: the set is populated before any Ring 3 context exists

Proven from source, not assumed:

1. `CARVED_WINDOWS` is a zero-initialised `Mutex<[None; 4]>`
   (`space.rs:2216`), so before any carve `gated_carved_window` returns
   `None` and the leg is inert — the *record* leg still guards. There is
   no interval in which an unarmed gate is the only defence.
2. Both carves run inside `create_root_cspace(profile)` (fn at
   `space.rs:3034`; publishes at `space.rs:3372` and `space.rs:3460`),
   and both precede the function's `Ok(root_cap)` return.
3. `create_root_cspace(SystemManager)` has exactly one non-test caller:
   `loader::spawn_user_process` (`kernel/src/loader/mod.rs:260`), inside
   the construction of init's address space — before the user half is
   mapped (`F-LS-4 ordering` comment at `loader/mod.rs:257-259`).
4. The gate is reachable only through `SYS_RETYPE`, which requires a live
   Ring-3 caller with a registered cspace root — possible only after
   `spawn_user_process` returns and the scheduler dispatches it.

So publication strictly happens-before any `SYS_RETYPE` that could
inspect it. Domains created later re-run the same carves, which resolve
to the same pages and are deduped by value (see below).

### The dedupe bug this review caught

`publish` originally appended. Every cspace root creation re-runs the
carves (init, then each spawned domain's `Minimal` root), so after four
roots the 4-slot set would fill and the fifth `publish` would return
`false` — which the carve treats as a hard failure. That would have made
**cspace creation start failing for the fifth domain**, a boot-breaking
regression introduced by a bookkeeping array. `publish` is now idempotent
by value; pinned by `republishing_the_same_window_is_idempotent`.

### Observed

`kernel/tests/reserved-window-host`: **13 passed, 0 failed** (7 carve
decision + 6 published-set/policy). `r01a-host r_bootcheck_iomem_gate`:
**7 passed**. Kernel builds: default `STATUS=0`, production features
`STATUS=0`. No runtime claim: the fb exposure and the gate's behaviour
remain Lane 8's to observe.

---

## 9. SEC02-NARROW-1 — narrowing the framebuffer exposure (proposal + partial implementation)

Status: **derivation IMPLEMENTED and host-tested; the record flip is NOT applied**
and is blocked on a console-lane change. `GatePolicy::Exempt` on the slot-21
carve stays until the record covers the buffer.

### 9.1 What was actually wrong (the discarded length)

The framebuffer was named by **three** independent derivations:

| Site | Base | Length | Consumed by |
|---|---|---|---|
| slot-21 carve, `cap/space.rs:3435` | raw `fb.address` | `1 << checked_ilog2(fb.size)` (floor, F-CNODE-1-4) | the Untyped Ring 3 retypes |
| hint, `main.rs:1432` | aligned down | `(end-base).next_power_of_two()` (ceil, **can exceed the buffer**) | only `wiring.rs` |
| `Display` record, `platform/wiring.rs:252` | hint's base | **hardcoded `0x1000`** — the hint's length was bound as `_len` and discarded | the §1.3 ownership gate |

So the record described 4 KiB of a ~4 MiB buffer, and the carve published a
window with a *different base* whenever the GOP base was not page-aligned.
The correct length was already computed one frame earlier and thrown away.

### 9.2 Implemented (needs no console change)

`reserved_window::derive_framebuffer_window(fb_base, fb_size) ->
Option<FramebufferDerivation { window: ReservedWindow, size_bits: u8 }>` is now
the single derivation: page-aligned base (aligned down), page-aligned span
covering the buffer, **floor** power-of-two length inside that span
(F-CNODE-1-4 preserved), `None` for a zero-sized buffer or an overflow.

Both the slot-21 carve (`cap/space.rs`, base + `size_bits` + the published
window) and the inventory hint (`main.rs`) now consume it, so the carve and the
hint can no longer disagree and the record has an exact value to adopt.

Host tests (`kernel/tests/reserved-window-host`, 5 new): the 3 MiB buffer
derives 2 MiB not `0x1000`; the base is aligned down; the window never escapes
the aligned span and is a power of two (six sizes incl. an unaligned base); an
inexpressible buffer derives nothing; and **published == declared for both
carves**.

### 9.3 Not applied, and why — the record leg ignores `GatePolicy`

The §1.3 record leg (`cap/space.rs`, the `claim_inventory_tree()` walk) refuses
an unowned `IoMem` retype that overlaps **any** authored record window and does
**not** consult `GatePolicy`. Only the *published-window* leg honours `Exempt`.

Consequence: widening the `Display` record to the derived length would make the
gate refuse the console's own unclaimed retype
(`bootcheck/src/payload_console.rs:304-306`, 1000 pages, spins on refusal)
across the whole buffer. A one-line "improvement" to a policy field would take
out the display path.

**Findings a reviewer should see, in order of importance:**

1. **The 4 KiB record already conflicts with the console.** Its base equals the
   console's page-0 retype target, so that retype is refused *today* whenever
   the inventory is installed and a framebuffer hint exists. The 4 KiB window
   does not "protect the display device"; for the console it is an obstacle
   over exactly one page.
2. **No log I hold proves the console retype succeeds.** `serial-l2.log`
   contains zero `console-srv` lines; `n2-vfs/kernel/logs/sec02/` does not
   exist on this host. Whether that payload path is exercised, or is already
   broken, is unestablished. Do not infer "the console works" from a boot that
   never ran it.
3. Therefore the exposure is *recorded*, not *narrowed*: `Exempt` with a named
   owner (`FRAMEBUFFER_DEVICE_ID`) and this design.

### 9.4 The narrowing design (concrete)

**What the record must declare.** Exactly `derive_framebuffer_window(...).window`
— already computed; the change is `try_with_mmio_window(phys, _hint_len)` at
`platform/wiring.rs`, one line, once the conditions below hold.

**What the claim protocol needs.** A claim over the `Display` device whose
window may exceed 4 KiB. Today claimable `IoMem` windows are bounded to 4 KiB
because `MAP_FRAME` maps one frame per call (ref 26.5, same comment), while
ownership is tracked per *device* (`ownership::owner_of(&device.id())`), not per
page. So authority granularity is already the device; only the *expressibility*
bound is 4 KiB. Narrowing needs the claim to express a multi-page window
(a range claim, or N 4 KiB sub-claims recorded against one device), **without**
changing the retype object shape the console uses.

**What the console leg must change.** `SYS_CLAIM(Display)` covering the buffer
*before* the first `SYS_RETYPE`, and handle a refusal as a hard error rather
than `loop { yield }`. Then the record leg admits its retypes as the live owner.

**Two-lane dependency (ordered, each step independently reversible):**

1. *Console lane*: claim the `Display` record before the page loop; report the
   claim result on serial. (No kernel change needed.)
2. *This lane*: `wiring.rs` adopts `_hint_len`; the record then covers the
   whole carved window and `published == declared` is true at the real sites,
   not just in the derivation.
3. *This lane*: slot-21 `GatePolicy::Exempt(..)` → `RequireOwnership`, which is
   only safe after (1), and after (2) makes the gate actually cover the buffer.

**Do not reorder 1 and 2.** (2) before (1) is the display-breaking change this
section exists to prevent.

### 9.5 Residual risk until all three land

A domain with slot 21 (or any domain that carves the fb) can retype the whole
framebuffer to `IoMem`/`Frame` without owning `Display` — 3.99 MiB of MMIO
retypeable by an unowned caller, which is a DMA/MMIO surface, not merely
information disclosure. The carve records it with a named owner and this
design; it is **unproven at runtime** whether the console path that depends on
it currently works at all.
