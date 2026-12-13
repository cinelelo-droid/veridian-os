# Pre-push gate plan — one entry point for check-all + host suites + bare-metal builds

Lane 9, wave48 prep (2026-12-13). **Tiers 0–3 implemented after this
plan** — the default run is now the full pre-push gate (bootloader
only with `--full`). Tiers 0–1: `tools/pre-push.sh --quick`, real PASS rc=0 in
1m33s at load ~6.4 on lane tip (tier0 48s, shared 10s/200 tests,
vfs-proto 35s/1430 tests — base counts on this branch). Tier 2:
init/kernel/kernel-hypervisor/llm_agent/libveridian bare-metal
builds with artifact size+sha256 recorded per gate, bootloader only
with `--full` (or explicit `--only bootloader`). Tier 3: r01a full
via `tools/run-r01a-host.sh` unfiltered, dedicated
`target/gate-pre-push/cargo-r01a` target dir (607 MiB after first
build), `CARGO_NET_OFFLINE=true`, TMPDIR-in-repo/missing guarded as
INCOMPLETE (wrapper cds to TMPDIR; inside the repo is the E0152
trap), suite `test result:` line recorded in the summary with no
hardcoded census. Stub fixtures `tools/test_pre_push.sh` 54/54.
**First real tier-3 measurement (lane tip, load ~1.7, jobs=2):
cold dedicated target 56 s gate / 57.4 s wall, warm re-run 2 s;
suite execution itself 2.28 s cold / 1.73 s warm — compile-bound
only when cold, far inside the §5 ≤8 min tier-3 budget.**
Result on this lane tip: **2335 passed / 7 failed / 19 ignored**
(2361 total), gate FAIL rc=1 — the 7 failures are exactly the
integrator-owned census flips from Lane 9's own wave47 fixture
changes (serial suite 69→76 ×3 pins wave37/38/39; first-boot
harness textual ok-site census 25→29 ×4 pins wave31/32/33/36),
listed in the integration checklist §3 and deliberately not
flipped on the lane. Default/`--full` runs therefore exit 1 on
this tip until integration flips them (2335+7 = 2342 passed would
match the wave46 baseline); that red is the gate working, not a
tier-3 defect. Real `--only tier2` PASS rc=0 in
1m36s warm at load ~3.3 (init 1s/9253664 B, kernel 47s/12520248 B,
kernel-hypervisor 13s/24851536 B, llm_agent 1s/5903016 B,
libveridian 35s/231968 B rlib); first cold tier-2 run totalled
~4m04s of gate time. `--only bootloader` PASS 50s/244224 B
(build-std supplies core/alloc for the UEFI target). `--only` runs
are labelled PARTIAL. Tier-2 traps measured during implementation:
`.cargo/config.toml` target rustflags link `kernel/linker.ld` into
every `x86_64-unknown-none` binary (init fails undefined
`__init_image_end`), so init/llm_agent build with the boot runners'
per-package `RUSTFLAGS` (init/linker.ld, agent.ld); empty
`RUSTFLAGS=""` env also replaces config rustflags (kernel fails
undefined `__kernel_end`) — the gate unsets it instead. Target dirs
are per-rustflags-class under `target/gate-pre-push/cargo-baremetal/`
(kernel pair shares); 1.6 GiB after first builds — size reported in
every summary. Lane 8 ressalvas folded in: tier-1 scratch asserted
outside the repo (TMPDIR-in-repo verified INCOMPLETE rc=2, not
E0152), hardcoded shared manifest drift-pinned against
shared/Cargo.toml + workspace.package, scratch-copy errors checked. Passing any gate named
here is TESTED/BUILT evidence only — nothing here boots a guest.
Correction measured during implementation: neutral CWD does **not**
escape `.cargo/config.toml` build-std for workspace members, and
neither does a scratch dir inside the repo (cargo config discovery
walks manifest ancestors); tier 1 therefore uses a scratch copy
outside the repo tree with a standalone manifest, artifacts in
`target/gate-pre-push/cargo-host`.
Base: `orch47/lane9` `70aad4f35`. Companion documents:
`2026-12-13-wave47-integration-checklist.md` (the manual procedure this
plan automates), `2026-12-13-lane9-wave47-anchored-evidence-sweep.md`.

## 1. Problem

Today the pre-integration/pre-push procedure is three separate manual
steps, in checklist order:

1. `tools/check-all.sh` — 9 lightweight gates (fixtures, ABI freeze,
   cspace slots, inv-sym parity, D1 image pin).
2. Cargo host suites — r01a full (`tools/run-r01a-host.sh`),
   `veridian-vfs-proto --lib`, `veridian-shared` full.
3. Bare-metal builds — `init`, `veridian-kernel` (+ hypervisor-linux
   feature config), `llm_agent`, `libveridian`, `veridian-bootloader`
   (UEFI target, only when a boot attempt needs it).

Each step has its own invocation traps (below), its own log location
(or none), and no aggregate verdict. The integrator runs them from the
checklist and assembles the result by hand. That worked for wave47
because Lane 8 cross-verified everything; it does not scale to a
routine pre-push habit, and a forgotten step is indistinguishable from
a passed one.

Goal: **one documented command**, `tools/pre-push.sh` (proposed name;
not yet implemented), that runs all of the above cheapest-first,
prints one summary table with per-gate verdict and duration, and
exits with the same aggregate semantics `check-all.sh` already
defines. ESP pin and guest boot stay manual (§6).

## 2. Measured evidence this plan is budgeted from

Host class: **4 CPU, 7.8 GiB RAM** (this host). All numbers below are
from wave47 runs on it; anything not measured is marked as such.

### 2.1 check-all (9 gates), warm, load ~2–6

Full matrix run on lane tip `7c2d44527`: **9 PASS / 0 FAIL /
0 INCOMPLETE, rc=0**. Per-gate durations derived from sequential log
mtimes in `target/gate-check-all/` (gate N's duration ≈ mtime
difference to gate N−1; first gate's start unrecorded):

| Gate | Measured |
|---|---|
| fixtures-first-boot | start unrecorded (log ends the sequence start) |
| fixtures-s10 | ~41 s |
| fixtures-phase4-esp | ~43 s |
| fixtures-serial | ~3 s (76 tests) |
| fixtures-anchored-evidence | ~6 s (48 ok) |
| abi-freeze | <1 s |
| cspace-slots | ~0.5 s |
| inv-sym-parity | ~1.4 s warm (checker already compiled) |
| image-pin | ~1 s (D1 double-build, python3 only) |

Whole matrix ≈ **2 min warm**. Two caveats measured the same day:

- Under extreme parallel-lane load (load ~13–14, RAM full, swap),
  fixture gates flaked on timeouts (first-boot 58/8, s10 23/6,
  phase4-esp 32/32) and passed on immediate re-run; each
  `inv-sym-parity` cargo invocation took **9–11 min** despite
  compiling in seconds. The matrix is only a 2-minute gate on an
  uncontended host.
- A fresh shell without `~/.cargo/bin` on PATH failed parity with
  exit 127 (`cargo: command not found`) even though the toolchain was
  installed; fixed in `70aad4f35` (rustup-bin fallback). Any new entry
  point must inherit that discovery, not re-derive it.

### 2.2 Host suites

- **vfs-proto**: test execution 2.1–2.8 s (1439 tests); the cost is
  compilation — 1m37s–3 min per filtered build under load, and one
  25m29s compile under memory thrash with 9 lanes. Warm incremental
  rebuild after a one-file change is the normal case.
- **shared**: execution is seconds (224 tests); one standalone build
  took ~23 min at load ~13. Same conclusion: compile-bound.
- **r01a**: filtered build+run at `CARGO_BUILD_JOBS=1`, lane-local
  target: **4m54s** (Lane 8 pins, load ~3–5). Full suite measured
  at tier-3 implementation (2026-12-13, lane tip, load ~1.7,
  jobs=2): **cold dedicated target 56 s, warm 2 s; execution
  2.28 s / 1.73 s** (2335 passed / 7 census-flip failures / 19
  ignored on that tip — see header). Execution is seconds, not
  minutes; the §5 tier-3 budget stands with large headroom. The
  earlier OOM kills were contention, not suite size.
- Duplication note: r01a includes `vb_decide`/`vb_frame_bounds` via
  `#[path]`, so shared tests execute twice in a full run. Keep both:
  the standalone shared run proves the crate as a crate; r01a proves
  the included copy. The cost is seconds of execution.

### 2.3 Bare-metal builds

- `cargo check -p init --target x86_64-unknown-none`: **2m41s** under
  lane load (Lane 1). Full `cargo build` (codegen+link) will be
  longer; exact figure NOT MEASURED here.
- Kernel check with `--features
  hypervisor-linux-smoke,linux-guest-embedded-payload` rc=0 twice
  (Lane 4); duration not recorded.
- Toolchain prerequisites measured on this host: pinned
  `nightly-2026-09-02`, components `rust-src`, `llvm-tools-preview`,
  `rustfmt`, `clippy`, target `x86_64-unknown-none` (per
  `rust-toolchain.toml`). Concurrent component installs by several
  lanes conflicted and rolled back — the gate must assume the
  toolchain is installed, verify, and fail with a clear message
  rather than installing anything itself.

### 2.4 Environment traps the entry point must encode once

1. **E0152 build-std trap**: repo `.cargo/config.toml` sets
   `[unstable] build-std`; cargo applies it by CWD, breaking host
   suites run from inside the repo (`duplicate lang item`). r01a's
   wrapper cds out; vfs/shared were run from scratch copies outside
   the workspace config. The pre-push script must run every host
   suite from a neutral CWD with `--manifest-path`, and bare-metal
   builds from the repo root (where build-std is wanted). One script
   encoding both directions removes the most-repeated wave47
   workaround.
2. **Shared `CARGO_TARGET_DIR` contamination**: a shared target dir
   accumulated build-std `core` artifacts that broke host builds, and
   lock contention serialised lanes. Pre-push runs alone: use a
   dedicated target dir per suite class (host vs bare-metal), never
   the lanes' shared one. Disk: target dirs are the growth item;
   the script should print their sizes in the summary.
3. **`/tmp` is a 512 MiB tmpfs** and filled mid-run twice. Logs and
   target dirs go under repo `target/`, never `/tmp`.
4. **OOM**: rustc was OOM-killed at load ~14 with 9 lanes on
   7.8 GiB. Pre-push is a solo activity: `CARGO_BUILD_JOBS=2`
   default (measured safe), documented override, and the summary
   records jobs + load average at start so a flake is diagnosable.
5. **Fixture flakes under load** (§2.1): one automatic re-run of a
   failed fixture gate, reported as `PASS (flake re-run)` vs
   `FAIL` — the checklist's manual rule ("one re-run, then it's
   real"), encoded. Never re-run cargo suites automatically; a red
   suite is a red suite.

## 3. Proposed structure: tiers, cheapest first

`tools/pre-push.sh [--quick] [--full] [--only TIER|GATE]...
[--keep-going] [--list]`

| Tier | Contents | Why here |
|---|---|---|
| 0 | `tools/check-all.sh` (9 gates, unchanged) | ~2 min warm; catches evidence/ABI/slot/pin regressions before any compile |
| 1 | shared full suite; vfs-proto `--lib` | Small crates, seconds of execution; compile is the cost, incremental after tier 0's parity checker build |
| 2 | Bare-metal: `init`, `veridian-kernel`, kernel hypervisor-linux config, `llm_agent`, `libveridian`; `veridian-bootloader` only with `--full` | BUILT evidence; init check measured 2m41s under load, expect less solo. `cargo check` vs `build`: build, because ELF size/hash recording is part of the checklist and check produces neither |
| 3 | r01a full via `tools/run-r01a-host.sh` | Heaviest compile (filtered build alone 4m54s at jobs=1); includes census pins that flip per wave, so it is also the most likely legitimate red — run it last, after everything cheaper is green |

Ordering rationale: fail as cheaply as possible. A census flip or
ABI break should cost 2 minutes, not a full r01a compile. Within
tier 2, init before kernel (smaller, and shell/init diffs are the
most frequent), hypervisor config after plain kernel (shares most
artifacts).

Modes:

- default = tiers 0–3. This is the pre-push gate.
- `--quick` = tiers 0–1 only, for mid-lane sanity. Summary must
  print `QUICK: tiers 2-3 not run` — a quick pass must never read
  as a full pass.
- `--only` mirrors check-all's, validated before anything runs.
- Fail-fast between tiers by default (a tier-0 FAIL stops the run;
  compiling for 20 minutes to confirm a known-red tree is waste),
  `--keep-going` runs everything and reports all verdicts, for
  integration days. Within tier 0, check-all's run-all semantics
  are unchanged.

## 4. Verdict and exit semantics (reuse, do not invent)

Identical to check-all, extended to tiers:

- `0` — every selected gate PASS.
- `1` — at least one FAIL (FAIL outranks INCOMPLETE).
- `2` — no FAIL, at least one INCOMPLETE (exit-2 gate, e.g.
  `MISSING-NEGATIVE-CONTROL` if self-test is ever included), or
  usage error. INCOMPLETE is its own summary state, never PASS.

Per-gate summary line: name, verdict, duration, log path. Logs under
`target/gate-pre-push/<gate>.log`; tail of non-passing logs inline,
as check-all does. The summary also records: HEAD SHA, toolchain
channel, `CARGO_BUILD_JOBS`, load average, target-dir sizes — the
facts wave47 reports kept needing after the fact.

Census expectations (r01a total, vfs 1439, shared 224, serial 76…)
are **not** hardcoded in the script. Suites report their own counts;
the script records them in the summary for the dashboard. Hardcoded
counts in a gate script rot every wave and turn the gate into a
census-flip chore; the pins inside r01a already enforce the counts
that matter.

## 5. Runtime budget (4 CPU / 7.8 GiB, solo, warm caches)

| Tier | Budget (warm) | Basis |
|---|---|---|
| 0 check-all | ≤ 3 min | measured ≈2 min |
| 1 shared + vfs | ≤ 3 min | execution seconds; incremental compile |
| 2 bare-metal builds | ≤ 8 min | init check 2m41s under load; 5 builds, shared artifacts |
| 3 r01a full | ≤ 8 min | measured cold 56 s / warm 2 s at jobs=2, load ~1.7; execution ~2 s |
| **Total default** | **≤ 20 min warm** | sum, with headroom |
| Cold (fresh target dirs) | ≤ 45 min, once | full dependency+suite compiles; not a per-push cost |

Rules that keep the budget honest:

- If a tier exceeds budget on an uncontended host, that is a finding
  to record (compile-time regression or budget error), not a reason
  to raise the budget silently.
- Contended runs (other lanes building) are **not budgeted** —
  measured inflation is 5–10× and fixture flakes appear. The script
  warns if load average at start exceeds ~6.
- `--quick` budget ≤ 6 min warm; that is the mid-lane habit the
  full gate cannot be.

## 6. What stays manual, and why

- **ESP pin** (`tools/build-esp.sh --check-pin`): needs cargo-built
  payloads staged in a specific layout; payloads embed paths, so the
  pin is path/toolchain-bound and drift after init/llm_agent changes
  is expected, requiring a deliberate re-pin from a canonical staged
  build with old/new digests recorded. Automating the check without
  automating canonical staging would produce routine red that trains
  people to ignore the gate. Manual, at integration, per checklist.
- **Guest boot** (`tools/first_boot_harness.sh --accel tcg`): a boot
  attempt is an experiment judged by serial evidence, with run-id,
  output dir, and marker judgement; TCG timing is load-sensitive and
  timeout-idle (124) is not a pass. It also needs staged ESP +
  bootloader. Manual, owned by the boot lane; pre-push green must
  never be phrased as boot evidence.
- **inv-sym-parity `--self-test`**: expected rc=2
  `MISSING-NEGATIVE-CONTROL` until the assist crate lands
  (conformance tables absent from this tree; fabricating them would
  be false evidence). Available via check-all `--with-self-test` for
  integration days; not in the default pre-push path, where a
  permanent INCOMPLETE would mask a new one.
- **Push itself**: the gate informs; a human (or the integrator
  agent, within its authorisation) pushes. No auto-push, no
  `--no-verify` culture: if the gate is red, the fix is in the
  tree or in a recorded, explained census flip — not in bypassing.

Optional later: a `.git/hooks/pre-push` shim that calls the script.
Deliberately not part of the first implementation — hooks are
per-clone, invisible in review, and would surprise lane worktrees
that push lane branches mid-wave. Document the shim in the script
header for whoever wants it on the integration clone.

## 7. Implementation order (when authorised; not this task)

1. Add per-gate timing to `check-all.sh` summary (small, testable
   against stubs via `--gate-dir`).
2. `tools/pre-push.sh` skeleton: tier table, `--list/--only/--quick/
   --keep-going`, summary + exit semantics, stub-gate fixture tests
   mirroring `test_s10_matrix.sh` style (all-green, tier FAIL stops,
   INCOMPLETE never PASS, quick-mode labelling).
3. Tier 1 wiring: neutral-CWD host suite invocations, dedicated
   target dirs, E0152 regression fixture (run from repo root, must
   still pass).
4. ~~Tier 2 wiring: bare-metal builds + ELF size/sha256 recording.~~ Done (see header).
5. ~~Tier 3 wiring: r01a wrapper as-is.~~ Done (see header; measured cold 56 s / warm 2 s).
6. First full run on the integrated wave47 tip: record every tier
   duration, replace NOT MEASURED figures above, adjust budgets
   from evidence.
7. Checklist/dashboard docs point at the one command; manual steps
   shrink to ESP pin + boot + census flips.

Each step is a lane-sized commit with fixture evidence; step 6 is
the first time the budget table becomes a claim instead of a plan.

## 8. Risks

- **False confidence**: a green pre-push is TESTED+BUILT, never
  BOOTED. The summary's final line must say so, every run.
- **Compile-time creep**: r01a grows every wave (+24 tests from
  Lane 5 alone in wave47, via `#[path]` inclusion). Tier 3 will
  eventually dominate; the budget rule in §5 exists to surface that
  as a measured trend, and `--quick` keeps a usable inner loop.
- **Target-dir disk growth**: five bare-metal builds + three host
  suites on a disk that already filled `/tmp` twice. Dedicated dirs
  + size reporting; periodic `cargo clean` is an operator decision,
  not script behaviour.
- **Gate rot**: if census counts, gate names, or suite commands
  change and the script is not updated in the same commit, the gate
  silently tests the wrong thing. Mitigation: `--list` output is
  the documented contract; checklist references it, not a copy.
