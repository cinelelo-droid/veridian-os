# L8 — review intake log (Tasks 8.2: L7 and L3 kernel deliveries)

Owner: L8 verification lane (`orch3/lane8-verify`). Interleaves with 8.1:
when an entry is `PENDING`, it preempts triage work (plano-v2 §3, L8/8.2).

## How to use

One row per delivery announced for review. Fill: date, lane, branch, SHA,
what changed (files), tests/boot evidence the lane supplied (class:
IMPLEMENTED / BUILT / TESTED / BOOTED / INTERACTIVELY VALIDATED, labelled
TCG-CI or KVM-local per plano-v2 §2), verdict, and notes (exploit path,
concurrency, pins realigned).

Verdicts: `APPROVE` / `REQUEST CHANGES` / `REJECT` / `PENDING`.

## Log

| Date | Lane | Branch @ SHA | Delivery | Evidence supplied | Verdict | Notes |
|---|---|---|---|---|---|---|
| 2026-12-10 | — | — | Log opened; no L7 or L3 delivery announced to L8 yet this round | — | PENDING (empty) | L7 queue first item is 7.1 (`map_page_no_flush` under `PAGE_TABLE_EDIT_LOCK`); L3 queue first items are lifecycle-in-boot (3.1–3.3). Add a row when the architect announces a delivery. |

## Standing review checks (per delivery)

1. Run the touched tests myself; do not trust the lane's log alone.
2. Runtime-affecting change: require tcg-smoke CI on the pushed SHA or
   KVM-local smoke (labelled); a local TCG red with the known P0 signature
   (banner `veridian shell (u4)` without prompt + `[CONSOLE] ERR streak`)
   does not block; any other red signature blocks (plano-v2 §2).
3. No string-count census tests as evidence (R2); broken census pins need a
   `Re-aim (laneN): a -> b` note in the same commit.
4. Ports from `solo-integration` need the R4 table (APLICA-SE / JÁ CORRIGIDO /
   NÃO EXISTE with `file:line` in `integration-next`) and a cited origin commit.
5. File ownership: flag anything outside the lane's scope (plano v1 §6)
   instead of reviewing it as in-scope.
