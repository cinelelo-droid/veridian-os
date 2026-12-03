# ADR-0016: VB1 v2 — the `PROC` application-execution function family

- **Status: UNRATIFIED — PROPOSED.** This document is a *request for a
  ruling*. It authorises nothing: no wire value it proposes is served by
  any endpoint on this baseline, and the family is implemented only as a
  branch artifact (`alpha/l5-linux-bridge` @ `70808b20d`,
  `shared/src/ldd_app_contract.rs`) pending that ruling.
- **Date:** 2026-12-03.
- **Scope:** `shared/src/vbridge_contract.rs` (frozen v1 — **not
  modified**), `shared/src/ldd_app_contract.rs` (the candidate),
  `vmm_smoke/src/vb1/` (the accepter), the in-guest `vbridge` daemon
  (absent from this tree), `kernel/docs/VBRIDGE-CONTRACT.md` §8.
- **Why this file is not under `docs/ring0/decisions/`:** that directory
  is the ABI-freeze's decision corpus —
  `tools/freeze_manifest.py` hashes *every* file in it
  (`DECISIONS = "docs/ring0/decisions"`, manifest section
  `[decisions docs/ring0/decisions]`), so a file added there is
  ABI-freeze drift until the manifest is regenerated with a §8 record
  row. An **unratified** proposal must not create that drift. On
  ratification this document moves to
  `docs/ring0/decisions/ADR-0016-VBRIDGE-V2-PROC-FAMILY.md` and the
  manifestation is regenerated in the same change.

## 1. Context

ARCH-DECISION-3 **R-LDD-6** — "applications live in the LDD" — makes
the Linux driver domain the home of every application VeridianOS runs.
The LDD's only authored guest code is `vbridge`, a userland daemon that
speaks **VB1** to the Ring-3 `vmm`
(`kernel/docs/VBRIDGE-CONTRACT.md`, frozen at **v1**, window `[1,1]`).

VB1 v1 carries *device* functions: `VB_CLASS_FUNC` /
`VB_OP_FUNC_REQ` / `VB_OP_FUNC_RESP` with `func_class` values
`VB_FUNC_CLASS_BLK` (1) and `VB_FUNC_CLASS_NET` (2). There is no family
that starts a program in the guest, and the v1 accepter refuses anything
else:

```text
vmm_smoke/src/vb1/session.rs:419
    if func_class != VB_FUNC_CLASS_BLK && func_class != VB_FUNC_CLASS_NET {
        return self.violate(h, VB_ERR_UNKNOWN_OP, false);
    }
```

So today the `vmm` can drive a disk through the LDD and cannot run a
program in it. That gap is the whole of the "execute an application
through the Linux domain" contract.

Evidence on this baseline: a real v1 accepter session refuses a `PROC`
export with `VB_ERR_UNKNOWN_OP` while accepting `BLK` on the same
session (`kernel/tests/r01a-host/src/r_l5_bridge.rs`,
`v1_accepter_refuses_the_proc_family_export`).

## 2. Why no existing family suffices

| Candidate | Why it does not work |
|---|---|
| Reuse `VB_FUNC_CLASS_BLK`/`_NET` | both are device-function families whose `func_op` space is the device's own; overloading them would make `blk`'s op 1 mean two things depending on who opened it — a silent alias across a trust boundary |
| A new `VB_CLASS_*` message class | the freeze's own text reserves class values ≥ 2 for "a family that needs non-envelope traffic"; `PROC` needs exactly what the FUNC envelope already gives (fh routing, one response per request, tag correlation, bounded payload) |
| A side channel (file drop, second vsock port) | untyped, unauditable, outside the EN-03 obligations that make this wire a contract (§7: typed errors, no silent success, no raw pointers, bounded everything) |
| Guest-side `vmm`-authored `init` scripts | no exit status, no attribution, no epoch scoping — the host could not tell "started" from "ran and failed" |

The envelope is the right seam: `func_class` is the *family* axis, and a
fourth family is exactly what the allocation was designed to accept.

## 3. Decision requested

Allocate, in a **v2** of the VB1 contract:

1. `VB_VERSION_MIN/MAX` window extended to `[1,2]`; a v2-only peer is
   refused by v1 (`VB_ERR_UNSUPPORTED_VERSION`) and a v1 peer simply
   never sees the family.
2. `LDA_FUNC_CLASS_PROC = 3` — the first value after the two v1
   allocations.
3. Two `func_op` values inside the existing envelope:
   `LDA_OP_EXEC = 1`, `LDA_OP_STATUS = 2`.

Everything else in v1 (header layout, op tables, ERR space, direction
rules, tag rules) is unchanged.

### 3.1 EXEC

`A→C VB_CLASS_FUNC / VB_OP_FUNC_REQ {fh, func_op = LDA_OP_EXEC, args}`

```text
args:  path_len:u16, argc:u16, path[path_len], { arg_len:u16, arg[arg_len] } * argc
```

Bounds: `path_len ≤ 128`, `argc ≤ 8`, `arg_len ≤ 64`, total ≤ 660
(`LDA_REQ_MAX`), payload consumed **exactly** (v1's `EXPORT` rule).
The path must be absolute: the guest's cwd is not part of this contract,
so "which binary" is never ambiguous.

Response body `{status:u32, job:u32}`: `status = LDA_ST_OK` and a
nonzero job id, or a refusal status with `job = 0`. A refusal carrying
a job id, or an `OK` carrying none, is `MALFORMED` — the host refuses
to invent either.

EXEC answers a **job id** rather than blocking: a program's life is not
a single round trip, and a blocking request would poison the envelope's
`VB_MAX_INFLIGHT` window with one long-lived tag.

### 3.2 STATUS

`A→C VB_CLASS_FUNC / VB_OP_FUNC_REQ {fh, func_op = LDA_OP_STATUS, args}`

```text
args:   job:u32                                  (exactly 4 bytes, nonzero)
body:   status:u32, state:u32, raw:u32           (exactly 12 bytes)
```

`state ∈ {RUNNING 0, EXITED 1, SIGNALED 2}`; `raw` is the guest-measured
`waitpid` status word. The guest is **hostile input** (R-LDD-4/EN-03),
so `raw` is decomposed by the host, never trusted:

* stopped — `(raw & 0xff) == 0x7f`, stop signal in bits 15:8 — and
  `0xffff` (continued) are **not terminal**: the host asks again;
* any bit above 15, a code byte on a kill status (`0x0109`), the core
  bit on an exit, or a signal outside `1..=64` → `MALFORMED`;
* the claimed `state` must agree with the decomposition (a
  `state=EXITED` frame whose word says "killed by SIGKILL" is
  `MALFORMED`), and a `RUNNING` frame carrying a wait status is a
  fabricated outcome.

### 3.3 Epoch-scoped job lifetime

A job id is scoped exactly like every other v1 id (§3.3 of the wire
contract): minted under the session epoch carried in `HELLO_ACK`, dead
when the stream ends. The host keeps a bounded table
(`LDA_JOBS_MAX = 4`) and never sends an EXEC it cannot track
(`LDA_ST_JOBS_FULL`, host-local). When the epoch dies:
`bind_epoch` retires every live job and returns the count, which the
host surfaces to its consumer as `LDA_ST_LOST` — a typed failure for
work abandoned by teardown, never an invented exit code and never a
silent success (§3.6 of the wire contract is the same rule).

### 3.4 Refusal taxonomy (closed, `0..=LDA_ST_COUNT`)

| code | name | emitted by |
|---|---|---|
| 0 | `LDA_ST_OK` | both |
| 1 | `LDA_ST_MALFORMED` | both |
| 2 | `LDA_ST_PATH` (empty / relative / NUL) | guest |
| 3 | `LDA_ST_OVERSIZE` | both |
| 4 | `LDA_ST_NOEXEC` (domain declined) | guest |
| 5 | `LDA_ST_JOBS_FULL` | host |
| 6 | `LDA_ST_JOB_UNKNOWN` (never minted in this epoch, or retired) | both |
| 7 | `LDA_ST_LOST` (epoch died under a live job) | host |
| 8 | `LDA_ST_NOT_TERMINAL` (alive / stopped / continued) | both |
| 9 | `LDA_ST_BAD_STATE` (re-classifying a terminal job) | host |

Same discipline as v1's ERR space: closed, contiguous, one code per
refusal class, no panic and no partial apply on any path.

## 4. What a v1 peer does with it

**Must stay `VB_ERR_UNKNOWN_OP`.** A v1 `vmm` or `vbridge` that receives
an export in class 3 answers exactly as today
(`vmm_smoke/src/vb1/session.rs:419`), and a v1-only peer offered v2
gets `VB_ERR_UNSUPPORTED_VERSION` + close from `negotiate_version`
(`shared/src/vbridge_contract.rs:295`). The proposed family is
unreachable at v1 **by construction**, not by convention — pinned in
`shared/src/ldd_app_contract.rs` (`class_servable_at`,
`export_permitted`) and in the live-accepter pin named in §1.

`vbridge_contract.rs` itself is byte-identical under this proposal:
`VB_VERSION`/`VB_VERSION_MIN`/`VB_VERSION_MAX` stay 1, the op table and
ERR space are untouched, and the candidate lives in its own file.

## 5. Compatibility and rollback

* **Forward:** a v2 peer speaks v1 to a v1 peer (max-of-intersection
  negotiation, v1's own rule) and simply loses the family.
* **Rollback:** delete `shared/src/ldd_app_contract.rs`, its `lib.rs`
  declaration, its host pins and this ADR. Nothing else references the
  family — the accepter, the kernel and the frozen contract were never
  modified. The branch commit is self-contained for exactly this reason.
* **Freeze discipline:** on ratification the v1 tables become "the
  served set at `[1,1]`" and v2 the new ceiling; the change lands in
  `VBRIDGE-CONTRACT.md`'s successor section, `docs/ring0/ABI-FREEZE-1.0.md`'s
  window row, and a regenerated manifest — never as an edit to the
  frozen file (VBRIDGE-CONTRACT §8, "a negotiated minor version inside
  this document's successor, never an edit here").

## 6. Alternatives considered and rejected

* **Host-side only, no guest change**: impossible — the guest is the
  only place a program can be started (R-LDD-3: stock Linux, no
  out-of-tree code; the daemon is the only authored guest code).
* **`fork`/`exec` split across two ops**: the job id already gives the
  host the handle; a second op buys nothing and doubles the refusal
  surface.
* **Streaming the child's stdout/stderr over the wire**: out of scope
  (R-LDD-6 keeps the guest's UI surface inside the guest; the console is
  the serial service). This ADR deliberately does **not** propose an
  output channel.

## 7. Open questions for the architect

| DQ | Question | Lane recommendation |
|---|---|---|
| DQ-PROC-1 | Is a new `func_class` the right axis, or should app execution be a reserved `VB_CLASS_*` of its own? | `func_class` — the envelope already gives fh routing, one-response-per-request and bounded payload |
| DQ-PROC-2 | Should EXEC carry env or cwd? | No — both widen the contract's surface for one caller; the guest's `/init` fixes its own environment |
| DQ-PROC-3 | `LDA_JOBS_MAX = 4` — right bound for one LDD? | Start at 4 (the host's tracking bound, not the guest's process bound); raise only with evidence |
| DQ-PROC-4 | Does `PROC` need a `F-CONF`-style conformance suite before it may be served? | Yes: `F-CONF` for `PROC` before a second provider exists (R-LDD-7 step 1), and the parity checker at `conformance/parity` once two providers do |
| DQ-PROC-5 | Is a v2 wire amendment in scope for 1.x, or does `PROC` wait for the wire-freeze successor phase? | It is the only path to R-LDD-6's applications; the freeze's own mechanism exists for this |

## 8. What is implemented, and where

| Piece | Where | State |
|---|---|---|
| the family (codecs, wait decomposition, job table) | `shared/src/ldd_app_contract.rs` | IMPLEMENTED + BUILT + HOST-TESTED (10 in-file tests, 17 host pins) |
| the gap, proven live | `kernel/tests/r01a-host/src/r_l5_bridge.rs` | `v1_accepter_refuses_the_proc_family_export` |
| interface status of the whole bridge | `kernel/docs/LINUX-BRIDGE-STATUS.md` | 26 rows with `file:line` |
| the guest half (`vbridge`'s `PROC` handler, `fork`/`execve`, vsock binding) | — | **guest-gated**, absent from this tree |
