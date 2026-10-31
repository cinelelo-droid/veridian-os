# conformance/fuzz — FINDINGS (Phase 39.3)

Disposition ledger for the 39.3 fuzz lane. Every corpus case was
authored against the contract source first, then pinned to the
observed verdict after a per-line audit — a pinned verdict is a
contract assertion, and any later drift replays as `DRIFT`/`FINDING`
from `fuzz-run`.

**Verdict: NONE.** 114 committed cases + 85 000 seeded-sweep inputs
(20 000 × d3-wire, n1-vb-wire, virtq-desc, pci-cfg-write; 5 000 ×
vsock-frames) ran without panic, hang, OOB read/write, or unhandled
refusal. Every hostile input lands as a typed error or an absorbed
protocol answer; no defect found. (Sweep count corrected at
39-rev-corr: measured 85,000 — the formula's own sum; the verdict
line read "105 000".)

## Audit notes (contract-consistent behaviors worth recording)

| case | observation | disposition |
|---|---|---|
| n1-vb-wire `012-bye-closes` | `s-ev:Bye:0;s-ev:Closed;s-ev:Closed` — the BYE dispatch pushes `Closed` and the stream's post-close drain surfaces a second `Closed`. Duplicate teardown event, idempotent consumers; matches `session.rs:261-267` + the feed's close path. | not a defect — pinned |
| n1-vb-wire `014-connector-side` | `SessionOpen:7:0` then `Closed` — the connector accepts HELLO_ACK (tag 1 resolves our minted HELLO), then the EXPORT_ACK names tag 2 (never live: `send_export` from `HelloSent` is `Err`, per `connector.rs:570` → `send_req`'s state gate) → `VB_ERR_REQ_UNKNOWN` kills the stream. Honest REQ_UNKNOWN coverage. | not a defect — pinned |
| vsock-frames `021-conn-full` | 10 REQUESTs past `MAX_CONNS=8` — the 9th+ are answered by a protocol RST inside `Ok` (emit_rst is a packet answer, not a fault), so the verdict stays `ok`. The refusal IS exercised — it is just not distinguishable in the verdict string. | not a defect — coverage exercised; verdict coarse |
| virtq-desc `022-avail-slot-oob` | avail ring pointing at an unwritten (zero) desc yields `pop:h7:n1:t0` — an empty-but-valid chain. Zero-desc decode is in-RAM by definition; nothing consumed unsafely. | not a defect — pinned |
| virtq-desc `029-layout-wrap` | `0xFFFF_FFFF_FFFF_F000` desc base reports `AreaOutOfRange{Desc}`, not `AreaOverflow` — the area-range check subsumes the wrap at this ordering. The `AreaOverflow` variant exists for other orderings. | not a defect — pinned |
| pci-cfg-write `006-bar64` | writing the LO dword of a Mem64 BAR commits the base folded with the shadow's already-stored HI dword (`0x200000004000`) — the shadow's documented 64-bit base semantics. | not a defect — pinned |
| d3-wire `010/014/022/023/024/025/026/027` | a-d3-corr realigned the harness (F-D3-A-7): v1 `0x30` HELLO no longer binds (only `D3_VFS_HELLO`), `want` models `min(avail, len)` off the planted stage, Lapsed spans the kernel error band, and the ERR sentinel is exact. Eight rows regenerated per P39-R8 — intentional semantics, not drift. | not a defect — regenerated |

## Transfers mined from `kernel/src/guest_control/fuzz_harness.rs`

Carried into the corpus + sweeps: random-bytes decode totality;
valid-then-corrupt field mutation; multi-decoder sweeps; packed-field
policy fuzz; length/index/sequence attacks; and the SplitMix64 PRNG
verbatim (`src/prng.rs`). Recorded in README + the 39.3 ledger row.
