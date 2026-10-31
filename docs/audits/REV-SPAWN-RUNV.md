# REV-SPAWN-RUNV — adversarial review of the merged spawn-runv feature

Date: 2026-09-27. Branch `rev/spawn-runv-1` off `hoplite/parion-f1e092d0`
tip `eaded5ce` (the feature under review is merged: `feat/spawn-runv`
commits `eb378536..bdad58de`, merge `a298651b`; manifest/re-aim merges
`d1083f8f`, `eaded5ce`). Review lane — read-only: findings filed, no
code fixed (pin module + this report + ledger row + sidecar only; zero
kernel/init/src bytes moved). Commit `spawn-runv-rev-1: ×N`; pins module
`r_rev_spawn_runv` (`kernel/tests/r01a-host/src/r_rev_spawn_runv.rs`).

Under review: `docs/tracku/SPAWN-RUNV.md` — Track U Wave B1,
`SPAWN_OP_RUNV 0x7B` + `SPAWN_OP_ARG 0x7C` argv/envp transport through
the pm door, delivered to the child via the DDENV v3 `args` block.

Verdict: **REVISE** — `0c/1M/2m/1n` (0 critical / 1 major / 2 minor /
1 note). The transport's spine is sound — strict codec, bounds before
arm, seq-ordered commit through RUN's own leg, DDENV delivery on the
unconditional stamp leg, typed refusals everywhere, deposits revoked
per message — but the lapse discipline was applied at the wrong level:
the armed ArgStage is the ONLY bound-epoch state a foreign (non-bound)
sender can mutate, so any tid that can reach the `pm` endpoint can
abort a holder's in-flight RUNV without ever holding the epoch.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-RUNV-1 | M | `init/src/spawn_door.rs:944-946,1168-1170` vs `:950-1007` | pre-dispatch `if op != SPAWN_OP_ARG { stage.lapse(); }` runs BEFORE the sender-binding checks (`bound_tid == 0` → `no-hello`, `bound_tid != sender` → `busy`), and the post-dispatch `reply low32 == ERR → stage.lapse()` catches the busy ERR a foreign ARG earns — so EVERY foreign op, refused or not, destroys the bound holder's armed stage. The Pull has the correct discipline: every `pull.lapse()` sits inside a bound-sender arm (HELLO success :983 after the busy gate :974, CLOSE :997-999, per-op arms :1067/:1071/:1082/:1117 — none reachable by a foreign sender). Reachable by the weakest caller class: a spawned program holds the lookup-scoped registry door (`registry_door` mint, child slot 96) and can `lookup_service(REG,"pm",..)` then send any op — each send busy-refuses but still lapses the shell's staged RUNV; a send loop races every `run` retry. Effect is abort-only — a foreign ARG never reaches `op_arg` (busy precedes dispatch) so argv content cannot be poisoned, and a lapsed stage never half-commits — but the contract's "a sender other than the bound tid takes busy" (an effect-free refusal) is broken, and the cheap no-epoch interference is strictly stronger for this transaction than the documented A-I1-6 epoch-hold residual (which needs a won HELLO race). Fix is mechanical: lapse the stage inside the bound-sender branch like the pull does. | spawn-runv's own lapse wiring — the feature introduced the pre-auth mutation |
| R-RUNV-2 | m | `docs/tracku/SPAWN-RUNV.md:21-22` vs `init/src/spawn_door.rs:679-684`, `shared/src/spawn_contract.rs:169-171` | doc claims "`argc == envc == 0` commits immediately at RUNV" — the wire refuses it: `argc < 1` is `malformed` (argv[0] POSIX convention), so the zero-entry RUNV commit path does not exist. A client implementing to the doc is refused typed. | doc/code drift from the feature lane |
| R-RUNV-3 | m (pre-existing v1 shape, surfaced here) | `init/src/spawn_door.rs:393` vs `shared/src/d3_contract.rs:462-494` | `decode_name` takes the first NUL as length and charset-checks `field[..len]` but never checks the tail: `fetch\0PADPAD` decodes to `fetch` and spawns `user-fetch.elf` — interior-NUL wire names silently truncate. The vfs door's `d3_wire_name_ok` (A-V1-6) refuses exactly this shape ("`a\0x`/`a\0y` can never truncate onto `a`'s object"). No authority gain — the caller could name `fetch` directly — but the pm door now diverges from the wire-hygiene precedent for an identical 4-word name field, and RUN shares the decoder so the gap predates this feature. | pre-existing; RUNV inherits it for the name field (its OWN entry fields are strict via `spawn_entry_decode`'s zero-tail check) |
| R-RUNV-4 | n | `init/src/spawn_door.rs:737-738`, `shared/src/spawn_contract.rs:201-220`, `user/fetch/src/main.rs:173-179` | `argv[0]` is caller-authored convention, never corroborated: the door does not check `argv[0] == name` (a pm-class caller can stage `user-fetch.elf` with `argv[0]="anything"` — execve-latitude, but a child must not self-identify from argv[0]). Empty argv entries are admissible: an all-zero field decodes `Some(0)` and envp's `=`≥1 rule has no argv analog. Both are honest-by-convention gaps worth recording, not defects to fix. | recorded trust-property limits |

## Verified clean (mechanism level — pins bind these shapes)

**Sequence confusion (angle 1) — clean except R-RUNV-1.** The stage is
strictly epoch-scoped for *content*: `op_arg` is reachable only inside
the `bound_tid == sender` branch (`spawn_door.rs:1008`), so a foreign
ARG earns `busy` before touching `stage.args` — no seq continuation or
envc→argv spill across requesters is possible. Within an epoch, `seq !=
stage.next_seq || seq >= total()` (`:725-728`) is strict order with no
gap/dup/wrap path; `seq < argc` (`:737`) splits argv/envp on the
arm-time counts, which `op_runv` fixes before arming. A holder's own
re-RUNV abandons and re-arms (`stage.args = args; stage.next_seq = 0;
stage.armed = true` at `:696-700` overwrites wholesale — no residue
from a lapsed stage can leak into a later RUNV).

**Stage lapse + revoke correctness (angle 2) — sound apart from the
pre-auth placement.** `revoke_deposits(&out)` runs at `spawn_door.rs:936`
BEFORE every dispatch — no refusal arm can return ahead of it. Every
`op_arg` refusal routes through the `malformed` closure (`:714-717`)
which lapses; every non-ARG op lapses at `:944`; every ERR reply lapses
at `:1168`; the commit leg lapses after `spawn_named` returns (`:755`),
committed-or-refused. CLOSE/HELLO kill the stage via the pre-dispatch
lapse even for the bound holder (epoch-end semantics). A stage held
across holder death dies on the next message regardless of its class.
No path leaves a half-armed or stale-content stage.

**Codec (angle 3) — strict.** `spawn_entry_decode`
(`shared/src/spawn_contract.rs:201-220`) requires an in-field NUL
(all-32-nonzero → `None`), printable-ASCII `0x20..=0x7E` before it, and
a zero tail after it (dirty-tail → `None`). `spawn_entry_pack`
(`:182-195`) refuses `len >= 32` (31B + NUL is the exact boundary) and
any unprintable byte, re-zeroing `out` on refusal. ARG reserved words
`w[6]/w[7]` must be 0; RUNV `w[7]` must be 0; short wires (`length <
6`/`7`) refuse malformed. `argc ∈ 1..=8`, `envc ∈ 0..=8` enforced
before the arm (`:679-684`); `seq == 8` under `argc=8,envc=0` hits
`seq >= total` → malformed. `seq` truncation (`as usize`) is exact on
x86_64 and bounded by `next_seq ≤ 16`. The one loose field is the RUNV
*name* (R-RUNV-3) — the entry fields themselves are airtight.

**DDENV delivery (angle 4) — sound.** `Ddenv` gains `args` at offset
1104 (16B header + 8×136B devices; `size_of::<Ddenv>()` = 1632, inside
the 4KiB page) — pinned structurally, not trusted from the doc.
`spawn_driver_domain` stamps `env.args = *a` (`init/src/loader.rs:3529-3531`)
on the unconditional DDENV leg after `env = Ddenv::new()` (`:3411`),
and `write_bytes(SCRATCH, 0, 4096)` (`:3536`) zeroes the frame before
the struct write — a RUN/boot/claim spawn (`args: None`, main.rs:845)
delivers a stamped-empty `DdenvArgs::new()` block (`argc==0`, magic
"ARGV" v1 present) over a zeroed page, so no stale or unwritten bytes
are ever readable. The child's `ddenv_args` (`userland_rt/src/lib.rs:118-129`)
checks page magic+`DDENV_VERSION==3` AND `DDENV_ARGS_MAGIC`/`VERSION`
before lending `&'static DdenvArgs`; `arg(i)`/`env(i)` bound on
argc/envc and return `None` past count — a corrupt page reads `None`,
never a panic. Child mapping is read-only (`vspace_map_frame(.., 0)` at
loader.rs:3540).

**Wire (angle 5) — closed.** Request band `0x70..=0x7C` contiguous;
`0x7D+` falls to the `_` arm → `unknown-op`. `epoch_ver < 3` on RUNV
or ARG → `unsupported-version` typed (`:1072-1077`, `:1083-1088`) — a
pre-v3 session mis-parses nothing. The caller-class gate covers
RUNV|ARG on their own arm (`:1059-1065`) before the version check —
a spawned-program or non-pm caller is `forbidden`, never staged. ARG
flow control is strict `ACK|next_seq` per non-final push; the door is
single-threaded reply-bound so two pushes cannot interleave
mid-processing. The client's `spawn_runv`
(`libveridian/src/syscalls.rs:1610-1688`) pre-validates every entry
against the contract bounds before the RUNV goes out — the wire can
never carry a shape the door must refuse mid-stage.

**Consumer (angle 6) — bounded end to end.** `run <name> [args…]`
(`shell/src/main.rs:541-595`) tokens: name ≤ 28B, ≤7 tail tokens each
< 32B, over-budget → typed clip refusal before the wire. `fetch`'s
`argv[1]` path override (`user/fetch/src/main.rs:172-182`) is confined
to printable ASCII by the wire codec — no control byte can ride argv
into the `[FETCH] argv1=` console line (ESC/CR/LF are outside
`0x20..=0x7E`). Traversal dies at the vfs door, not the spawn door:
`..`, `/`, `:` and interior-NUL names all earn `d3_wire_name_ok`'s
typed `malformed` (`vfs_server/src/main.rs:668-671`). And argv is
operator-authored in the only in-tree flow (shell is the sole pm
client) — there is no privilege boundary the path crosses that the
caller didn't already hold.

**Registry/table coherence (angle 7) — coherent.** RUNV commits
through `spawn_named` verbatim — `proc_table::record(name, band.cnode_slot)`
produces the same `[pid, state|exit<<32, name_w0..w3]` row RUN
produces; `record_tid` marks the band's spawned tid for the M-U2-3
gate identically; `proc-table-full` rolls the spawn back the same way.
LIST/STATUS read the table shape unchanged — RUNV-vs-RUN is (correctly)
not a row distinction.

## Non-vacuity

Each pin's needle was verified against the merged tree at `eaded5ce`
(line-level greps quoted above); the defect pins assert the CURRENT
(defective) shapes so a corrective that moves the lapse behind the
sender check, rejects the doc's zero-arg commit claim, or adds the
name-tail check flips them red.
