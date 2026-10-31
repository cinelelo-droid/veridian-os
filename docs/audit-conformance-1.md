# audit-conformance-1 — the 36th external audit cycle (the conformance/proof surface itself)

**Engagement:** lane `audit/conformance-1`, the 36th external
adversarial audit cycle for VeridianOS — the first cycle aimed at the
**evidence machinery** rather than a subsystem: `conformance/`
(`assist/src/cases.rs` — the 49-case ASSIST-CONF table; `blk/` — the
28-case BLK-CONF table; the TCG marker harness), `tools/run-*.sh`
(87 QEMU TCG runners), the evidence-gate trio
`tools/check-abi-freeze.sh` + `tools/check_abi_scope.py` +
`tools/freeze_manifest.py` (the ABI-FREEZE-1.0 amendment gate —
audit-evid-1 and audit-evid-rev-1 already fixed their worst findings;
this cycle verifies those fixes hold and enumerates what remains), and
`kernel/tests/r01a-host/` pin-farm mechanics (`successor_admits`, the
census/pin conventions, re-aim markers, suite integrity). Every prior
cycle proved its findings *through* this surface — if the harness
lies, every verdict downstream is vacuous.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`1704cfae`. Branch `audit/conformance-1`. All file:line cites are at
`1704cfae`, re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_conformance_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a lane or contributor authoring commits the gates are
meant to constrain — able to regenerate the committed manifest, write
§13 amendment rows and decision files, and shape ledger/pin text — but
without reviewer attention. The questions: can ABI drift land with the
freeze gate green and no real amendment? Can a pin pass while what it
names has drifted or was never exercised? Can a TCG run print PASS
over a failing leg?

**Method:** adversarial+fidelity, read-only on source (the lane
authors report + host pins + ledger row + sidecar only). Every
mechanism was **proven in a scratch worktree** (`git worktree` at
`1704cfae`): each bypass below was executed — a real wire-value or
dispatch-arm drift committed to a throwaway tree, the gate run
verbatim, RC recorded — never argued from code shape alone. The lane
tree carries zero source edits.

**Verdict: `findings-filed`** — 1 critical, **3 major**, **3 minor**,
**4 notes**. The record moves to `audit: cycle delivered —
findings-filed (1c/3M/3m/4n)`.

The case tables are honest where it matters: every ASSIST wire op and
every tool verb is covered, the verdict tables are byte-pinned
(`expected/model.txt`), and `Mutation` self-checks prove each leg
actually observes its clause. The TCG verdict algebra is fail-closed
per marker chain. The **evidence gate is not sound**: the
manifest-identical short-circuit bypasses the amendment ceremony
entirely, the two newest §13 amendment rows sit unbaked at HEAD and
already act as standing cover for drift they name, and the remaining
scope-check bindings (`mod`/`dispatch` where-alternatives, existential
`any()` over arm-row tokens, decision-file corpus rules) each degrade
coverage to word-matching a marker controls itself. The pin farm's
`successor_admits` union admits separator and generic table labels, so
every END-position pin that reaches for it attests "some admitted row
came last" — including the admit-then-skip variant where a lane's own
cell needles are checked only when its own row happens to be last.

## A. Surfaces table

| surface | anchors (file:line) | verdict |
|---|---|---|
| `tools/check-abi-freeze.sh` — gate driver :42-53 | `cmp -s` → `PASS: frozen surface identical` short-circuit at :42-44 runs BEFORE the scope check at :47-53 | **findings-filed** (F-CONF-1-1 — atomic drift+regen bypass, proven) |
| `tools/check_abi_scope.py` — coverage logic :85-250 | `where_alts` mod.rs extras :79-80; `what_keys` :85-127; `key_hit` word-boundary :130-141; `marker_surface_decision` EOF-extension :144-161; `marker_surface_amendment` cells[2] :164-170; decisions-where degeneration :236-237; existential `any()` :246; `lost_markers` fail-closed :206-213 | **findings-filed** (F-CONF-1-2/3/4/5/6 — three proven in worktree) |
| `tools/freeze_manifest.py` — deriver :77-361 | CONST/STATIC `[A-Z0-9_]+` names :77,83; `field_done` trailing-comma rule :231-240; `{`-on-same-line struct rule :350-361 | **findings-filed** (F-CONF-1-11 — latent deriver gaps; all `pub struct` bodies at HEAD carry trailing commas, so inert today) |
| `conformance/assist/src/cases.rs` — 49-case table | `CASE_COUNT=49` :2825 matches 49 `run_case!` sites; 13 cases take `_l` (never touch the provider link) | **findings-filed** (F-CONF-1-10) |
| `conformance/assist/src/{tests.rs,model.rs,expected/model.txt}` | `model_matches_pinned_table` byte-pins the rendered verdict table; 7 `Mutation` self-checks prove legs observe | **CONFORMANT** — the suite can prove its own legs aren't vacuous |
| `conformance/blk/src/{cases.rs,tests.rs,loopback.rs}` | `CASE_COUNT=28` :8; every case drives `L: D3Link` send/recv; `LoopbackProvider::with_mutation` self-checks | **CONFORMANT** |
| `tools/run-*.sh` — TCG runners (87) | uniform verdict algebra: all chain ok-flags AND `o_ok==0`/`p_ok==0`; timeout-124 tolerated by design | **findings-filed** (F-CONF-1-8, F-CONF-1-9 — advisory fail-patterns, `xn` fail-open, empty-chain vacuity, first-occurrence binding) |
| `kernel/tests/r01a-host/src/lib.rs` — `successor_admits` :10129-10874 | MODS exact-match (~250 entries incl. kernel `pub mod` brace decls); ROWS closed-label `starts_with` (~226 needles incl. `\| --- \|`, `\| Item \|`, `\| README \|`); 291 call sites across 160 files | **findings-filed** (F-CONF-1-7) |
| Re-aim convention | 25,289 `Re-aim (…)` markers; sampled `REAIM_COUNT=21` re-derived honest (r_vfscore_r1_corr.rs:41) | **CONFORMANT on sample** — END-pins degrade to `successor_admits` regardless (F-CONF-1-7) |
| Host-suite integrity | `cargo test --lib` only (no `tests/`/`benches/` dirs); 20 `#[ignore]` — 19 virtio C-12 "superseded by C-13" + 1 broker negative baseline; 2 fixture-gated ignores in `assist_engine/tokenizer` | **CONFORMANT** — every ignore carries a documented reason |
| `docs/ring0/ABI-FREEZE-1.0.md` §13 | committed manifest is **2 amendments stale** at HEAD (`u4`, `a-wave4-corr` rows unbaked) — verified by diff | **findings-filed** (F-CONF-1-2 substrate) |

## B. Findings

### F-CONF-1-1 (critical) — the freeze gate's identical-manifest short-circuit bypasses the amendment ceremony entirely: drift + `freeze_manifest.py` regen in one commit passes with zero markers

`tools/check-abi-freeze.sh` derives a fresh manifest, then:

```sh
# check-abi-freeze.sh:42-44
if cmp -s "$MANIFEST" "$DERIVED"; then
    echo "PASS: frozen surface identical to committed manifest"
    ...
# check-abi-freeze.sh:47-53 — the marker scope check runs ONLY when
# the manifests differ
python3 "$ROOT/tools/check_abi_scope.py" ...
```

The entire amendment-marker machinery (`check_abi_scope.py`) executes
only when committed ≠ derived. A commit that drifts the frozen
surface **and** regenerates `conformance/abi-freeze-1.0.manifest.txt`
in the same commit makes them identical — `PASS`, RC=0, zero §13 row,
zero decision file. The gate attests "frozen surface identical to
committed manifest" — which is exactly what an unamended regen
produces.

**Reach proof (run in a scratch worktree at `1704cfae`):** changed
`SYS_ERR_IPC_CANCELLED: u64 = u64::MAX - 19` → `u64::MAX - 90` in
`shared/src/syscall_abi.rs` (a real wire-value change to a frozen
const), ran `python3 tools/freeze_manifest.py -o
conformance/abi-freeze-1.0.manifest.txt`, then `bash
tools/check-abi-freeze.sh` printed `PASS: frozen surface identical to
committed manifest`, RC=0. No amendment marker anywhere. Git history
confirms every real amendment (144c6bf5, ec4301ef, 5827844b) landed
the regen atomically in the same commit — so `check_abi_scope.py` has
never gated a landed change at all; the freeze's only real protection
is reviewer attention on the manifest diff, which the gate neither
requires nor verifies.

### F-CONF-1-2 (major) — unbaked §13 rows at HEAD act as standing cover for any drift their "Surface touched" cells name

`check_abi_scope.py` builds `new_markers` from §13 rows in *derived
minus committed* manifest sets (:218-223). At `1704cfae` the committed
manifest is already **2 amendments stale**: the `u4` and
`a-wave4-corr` §13 rows exist in `docs/ring0/ABI-FREEZE-1.0.md` but
were never baked into `conformance/abi-freeze-1.0.manifest.txt`
(verified by diff). Their Surface-touched cells —
`kernel/src/syscall/mod.rs`, `SYS_TCB_BIND_THREAD`, dispatch-table
prose — are live marker corpora for anyone.

**Reach proof (worktree):** with **zero new amendment**, drifted the
`SYS_TCB_BIND_THREAD` dispatch arm body (`return u64::MAX` → `return
0` on the bad-tid path — a refusal→success wire-shape change), then
`bash tools/check-abi-freeze.sh` printed `PASS (amendment-backed
drift): 2 drifted row(s) covered by 2 new marker(s)`, RC=0. The stale
`u4`/`a-wave4-corr` marker text covered the drift. Because the gate
never forces a manifest regen to retire stale markers, every unbaked
§13 row is indefinite standing cover for whatever it happens to name.

### F-CONF-1-3 (major) — `mod`/`dispatch` where-alternatives make the file-binding vacuous for `kernel/src/syscall/mod.rs`

```python
# check_abi_scope.py:79-80
if base == "mod.rs":
    out += ["syscall/mod.rs", "dispatch"]
```

For the highest-value file in the frozen set (the syscall dispatcher),
the where-group admits bare `"mod"` and `"dispatch"` as case-folding
substrings of the marker corpus. `"mod"` is a substring of "module",
"model", "modify", "mode"; `"dispatch"` appears in any sentence about
the dispatch table. A marker need never name the file.

**Reach proof (worktree):** drifted `body SYS_SEND sha256:…` (changed
`return u64::MAX` → `return 0u64` inside the SYS_SEND arm) and covered
it with a §13 marker whose Surface cell read `module tweak for
SYS_SEND only` — no filename, no path. `PASS`, RC=0.

### F-CONF-1-4 (major) — existential `any()` over arm-row tokens: one named member covers a whole-arm membership drift

`what_keys` keys `arm `/`body ` rows on **every** `SYS_*` token in the
pattern (:104-116), but coverage is existential: `any(key_hit(k,
corpus) for k in what)` (:246). For a multi-door arm like
`SYS_DMA_RESERVED_67 | SYS_DMA_RESERVED_68 | … =>`, a marker naming
any one token covers edits to the whole row — including adding or
removing sibling doors.

**Reach proof (worktree):** appended `crate::syscall::abi::
SYS_DEVICE_RESERVED_72` to the `SYS_DMA_RESERVED_67|68|69` arm pattern
— a real wire-membership change (door 72's refusal semantics changed).
A marker naming **only** `SYS_DMA_RESERVED_67` + `dispatch` covered
all 8 drifted manifest rows; `PASS`, RC=0. The gate asked for "names
the row" and got "names one token of the row".

### F-CONF-1-5 (minor) — decision-file `where` degenerates: the filename satisfies both factors

For `kind=="decisions"` drift (an existing decision file's content
hash changed), the where group is forced to `[[DECISIONS_DIR,
"decisions/", row.split(" ",1)[0]]]` (:236-237) — which includes the
filename itself. `what_keys` for decisions is `[name,
name-minus-.md]` (:92-94). A new decision file whose corpus merely
mentions `ADR-XXXX.md` therefore satisfies *both* factors — covering
an arbitrary rewrite of that file's content. Code-confirmed: any
marker corpus containing `decisions/ADR-0003.md` covers a rewrite of
`ADR-0003.md`.

### F-CONF-1-6 (minor) — decision-file corpus runs to EOF; nothing bounds what a marker may name

`marker_surface_decision` (:144-161) accepts a `**bold**` pseudo-
heading for the "Surface touched"/"Referenced rows" section and
terminates the corpus only at the next `^#{1,6}` ATX heading — a
section without a following heading extends the corpus to EOF. Corpus
size is unbounded and content unchecked: a fabricated decision file
can enumerate every file + `SYS_*` token on the surface and cover any
drift. Verified (worktree): a fabricated marker with **unrelated**
prose correctly FAILs (`FAIL: drifted rows are not named by any new
amendment marker` — the F-EVID-REV-1-2 fix holds), but the gate
attests *naming*, never *truth* — a fabricated marker that simply
lists the surface passes.

### F-CONF-1-7 (minor) — `successor_admits` admits separator and generic table rows; 291 END-position pins degrade to "some admitted row"

`successor_admits`' ROWS (lib.rs:10637+) admits `"| --- |"`,
`"| ------ |"`, `"| Item |"`, `"| Need |"`, `"| Option |"`,
`"| Step |"`, `"| README |"`, `"| CI |"` — separator rows and generic
headers satisfy "the last ledger row is a successor". MODS admits
kernel-internal `pub mod` brace decls (`"acpi {"`, `"iommu {"`, …)
alongside lane modules. 291 call sites across 160 pin files reach for
it. Worse, the r_kvcache_audit1 shape gates a lane's own-row cell
checks **behind** the admit:

```rust
// r_kvcache_audit1.rs:141-152 — verbatim shape replicated across lanes
assert!(last.starts_with("| audit-kvcache-1 |") || crate::successor_admits(last));
if last.starts_with("| audit-kvcache-1 |") {
    for needle in [ ... the lane's own cell needles ... ] { ... }
}
```

On the admit path the lane's own row may be absent entirely — the pin
passes on the previous lane's row (or a `| --- |` separator) and the
per-cell evidence needles are never checked. The closed-label ROWS
needles do correctly prevent the `"| G23 |"` vs `"| G230 |"` prefix
collision (the closing `|` is part of the needle), and MODS is
exact-match — the mechanism is sound for *which* rows count; it is
vacuous about *what* the row says.

### F-CONF-1-8 (note) — TCG fail-pattern scan is advisory-only; `xn` windows fail open

In `run-g27-tcg.sh` (the shape is replicated across the 87 runners):
the FAIL/PANIC/`panic`/`unhandled`/`MISMATCH`/`verb not allowed`
pattern loop (:1184-1196) echoes hits to the sidecar but **never feeds
`overall_status`** — verdict requires only the chain ok-flags +
`o_ok==0` (:1304-1315). A kernel PANIC mid-iteration is recorded, not
gated. Additionally `xn` (absence checks, :1046-1053) exits 0 both
when the emit-marker window never opens and when it is truncated by an
unanchored `/TOOL_SPLICED/` from either domain — a refused leg that
wrongly executed could hide behind a truncated window. Paired `xc`
checks mostly compensate; the mechanism itself is fail-open. (For
`xc`, truncation is fail-closed — false FAILs, the safe direction.)
The `leg .*: PASS`-within-2-lines suppression in the fail-pattern loop
also whitelists a FAIL print that a leg then overwrites with PASS.

### F-CONF-1-9 (note) — `scan_chain` attests an empty chain; repeated markers bind first occurrence

`scan_chain` (run-g27-tcg.sh:723-745): `chain_ok` starts 1 and an
empty marker list never enters the loop → `return 0` → the ok-flag
sets with zero evidence. All in-tree chains are non-empty today —
the hazard is structural. Also, non-`nth` chains bind `head -n1`
(first occurrence): a stale copy of a marker from an earlier leg
satisfies a chain while the leg meant to emit it never ran — the
code's own comment admits it (:780-781 "a first-occurrence gate can
bind a stale pre-window marker"); `scan_nth_chain` fixes it for
CHAIN_G27 only.

### F-CONF-1-10 (note) — 13 of 49 assist conformance cases never touch the provider link

`c_tool_tag_grammar`, `c_tool_tag_hostile_prose`, `c_tool_bounds`,
`c_tool_refusal_shape`, `c_tool_write_grammar`,
`c_tool_write_name_grammar`, `c_tool_write_bounds`, `c_mem_line_render`,
`c_mem_compose_order`, `c_mem_compose_total_cap`, `c_mem_hist_first`,
`c_mem_evict`, `c_no_mem` take `_l: &mut L` and exercise only the
shared `veridian_shared::assist_toolcall`/`mem` tables against the
local contract model — a provider could pass 13/49 legs with zero
door interaction. They attest the shared convention alphabet (which
the real assistant does share), and the `Mutation` self-checks +
byte-pinned `expected/model.txt` keep the suite honest — so note, not
defect. The attestation boundary deserves naming in the table itself.

### F-CONF-1-11 (note) — `freeze_manifest.py` residual deriver gaps (latent at HEAD)

Named in its own comments and confirmed live in code: `field_done`
requires a trailing `,` at depth 0 (:231-240) — a `pub struct`'s last
field without a trailing comma (legal Rust) is silently dropped from
its manifest row, so edits to it are invisible to the gate; a `pub
struct`/enum head with `{` on the next line emits a `NAME ;` unit row
(:350-361) hiding all member drift; `CONST_RE`/`STATIC_RE` require
`[A-Z0-9_]+` names (:77,83) — a lowercase `pub const`/`static` is
invisible; impl heads spanning lines never register (`{` required on
the head line, :91). Verified latent: all three `pub struct` bodies in
`shared/src/syscall_abi.rs` carry trailing commas and same-line braces
at `1704cfae`.

## C. Class cross-check (the eight axes)

| axis | result |
|---|---|
| 1. marker attestation vs behavioral truth | 36/49 assist cases drive the link (send/recv/observed reply); 13 are grammar-only (F-CONF-1-10); mutation self-checks prove legs observe — **non-vacuous where it matters** |
| 2. coverage holes | every `ASSIST_OP_*` request verb (HELLO/PROMPT/PROMPT_CHUNK/PROMPT_COMMIT/NEXT/ABORT/RESET/CLOSE/SAVE + unknown/reply-as-request) has a case; all 23 `TOOL_VERBS` + 9 `TOOL_RUN_VERBS` parse in `c_tool_tag_grammar`; TCG `cmd=` legs cover every HELP_TEXT verb except `domains`, `hello`, `?`, `case` (trivial/alias verbs; `domains`→`cmd_ps`, `hello`→static line) — **no functional verb is case-less** |
| 3. pin-vacuity classes | 113 `assert!(x >= N)` floors and 7,752 `.contains("…")` needles in r01a-host; sampled floors honest; F-CONF-1-7 is the systematic vacuity |
| 4. `successor_admits` soundness | closed-label needles block `G23`/`G230` collisions; MODS exact-match; but admit set includes `| --- |`/generic labels and the admit-then-skip own-row guard (F-CONF-1-7) |
| 5. evidence-gate soundness | **unsound** — F-CONF-1-1..6; the F-EVID-1/F-EVID-REV-1 fixes verified holding (fabricated-unrelated marker FAILs, `§3` does not ride `§30`, lost markers fail closed, `where`-then-`what` two-factor order) |
| 6. TCG harness adversarial | F-CONF-1-8, F-CONF-1-9; verdict algebra otherwise fail-closed (ok-flags init 0, set only by scans); timeout-124 is the designed tolerated exit |
| 7. re-aim honesty | sampled `REAIM_COUNT=21` vs 21 markers on disk — honest; 25,289 markers total; re-aim prose documents admit provenance, not re-derived numbers; END-pins degrade to F-CONF-1-7 anyway |
| 8. host-suite integrity | no `tests/`/`benches/` targets; 20 `#[ignore]` all documented (19 virtio C-12-superseded, 1 intentional-panic negative baseline); 2 fixture-gated ignores in tokenizer; CASE_COUNT matches run_case! count in both suites |

## D. Verified CONFORMANT (honest negatives — checked, no finding)

- `check_abi_scope.py` `lost_markers` (:206-213): removing or
  rewriting a committed §13/decision record fails closed — verified
  in worktree.
- `key_hit` word-boundary (:130-141): `§3` does not ride `§30`,
  `SYS_..._67` does not ride a `670` token, `D3_OP_HELLO` does not
  ride `D3_OP_HELLO_EXTENDED` — verified by code + the
  fabricated-marker run failing on substring-only prose.
- `marker_surface_amendment` fail-closed on <3 cells (:164-170).
- Intended path works: a §13 marker naming file + drifted key covers
  exactly and passes — verified in worktree.
- `conformance/assist`: `model_matches_pinned_table` byte-pins the
  rendered 49-row table to `expected/model.txt`; 7 `Mutation`
  self-checks (StrictClose/NoBusyOnForeign/StickyPull/SaveOnV1/
  LooseHelloFlags/DropToolTurns) prove each leg observes its clause;
  `CASE_COUNT=49` == 49 `run_case!` sites.
- `conformance/blk`: all 28 cases drive `D3Link` send/recv;
  `LoopbackProvider::with_mutation` self-checks present.
- TCG verdict algebra uniform across sampled runners (run-u4-shell,
  run-blk-conf, run-g15, run-g27): ok-flags init 0 and set only by
  successful scans; QEMU exit ∉ {0,124} flips `overall_status`.
- Host suite: `cargo test --lib` is the only target; no dead
  doctest/integration pins; all `#[ignore]` documented.
- `successor_admits` MODS is exact-match (`MODS.contains(n.trim())`
  after `pub mod ` strip) — no prefix aliasing in the mod list.
- The re-aim convention samples honest (`REAIM_COUNT=21` ==
  on-disk count).

## E. Reproduction notes

Every bypass was executed in a scratch worktree (`git worktree add
/tmp/vt-audit 1704cfae`) — zero bytes touched on the lane tree:

```
# F-CONF-1-1 — drift + regen bypass
sed -i 's/SYS_ERR_IPC_CANCELLED: u64 = u64::MAX - 19/SYS_ERR_IPC_CANCELLED: u64 = u64::MAX - 90/' \
    shared/src/syscall_abi.rs
python3 tools/freeze_manifest.py -o conformance/abi-freeze-1.0.manifest.txt
bash tools/check-abi-freeze.sh
# → "PASS: frozen surface identical to committed manifest"  RC=0  (zero markers)

# F-CONF-1-2 — stale-marker standing cover (zero new amendment)
sed -i 's/return u64::MAX/return 0/' <SYS_TCB_BIND_THREAD arm in kernel/src/syscall/mod.rs>
python3 tools/freeze_manifest.py -o conformance/abi-freeze-1.0.manifest.txt
bash tools/check-abi-freeze.sh
# → "PASS (amendment-backed drift): 2 drifted row(s) covered by 2 new marker(s)"  RC=0

# F-CONF-1-3/4 — marker-name degradation
#   drift body SYS_SEND → marker "module tweak for SYS_SEND only" covers (mod ⊆ module)
#   extend SYS_DMA_RESERVED_67|68|69 arm with SYS_DEVICE_RESERVED_72 →
#   marker naming only "SYS_DMA_RESERVED_67 … dispatch" covers all 8 drifted rows

# F-CONF-1 counter-run — fabricated unrelated marker correctly FAILs:
#   "a-fake-corr | audit/test | totally unrelated prose | record-class filler"
#   → "FAIL: drifted rows are not named by any new amendment marker"  RC=1
```

## F. Pins

`kernel/tests/r01a-host/src/r_conformance_audit1.rs` — per-finding
defect anchors (the offending shapes verbatim so a fix flips them),
conformant anchors (the mechanisms verified holding), and
report/ledger/sidecar/mod-END pins. `pub mod r_conformance_audit1;`
at lib.rs END; `"r_conformance_audit1"` added to `successor_admits`
MODS and `"| audit-conformance-1 |"` to ROWS (sorted inserts).

## G. Gates

```
cd /tmp && RUST_MIN_STACK=16777216 cargo test \
    --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-kernel
```

Results and verbatim transcripts: `kernel/logs/solo-integration/
audit-conformance-1.cmd.txt`.
