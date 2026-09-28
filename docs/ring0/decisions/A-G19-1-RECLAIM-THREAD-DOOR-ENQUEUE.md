# A-G19-1: reclaim-thread door enqueue — SYS_PROCESS_EXIT / SYS_CNODE_REVOKE bodies (w1-reclaim-thread)

- **Date:** 2026-09-28
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Every wire
  stays byte-verbatim: no arg/register shape, no out shape, no error
  code, no cap-authority surface, and no semantic contract of any row
  changed. The only frozen-surface drift is two `body` sha256 cells in
  `[dispatch kernel/src/syscall/mod.rs]` — implementation-body edits
  inside the two door handlers that enqueue deferred-reclaim work to
  the dedicated reclaim thread instead of draining it inline on the
  syscall path. Record-class body amendment; zero wire change.

## Context

G-19-1 (ruled R-20-1, owner the `iommu-program` phase) is the
kernel-mechanism leg deferred by the Phase-19 external audit
(`docs/audits/AUDIT-REPORT-ARCH-1.md`): hardware-bodied object reclaim
ran on syscall paths with IF=1 — the audit's named context violation.
The lane adds a dedicated kernel reclaim thread
(`reclaim_thread_main`, `kernel/src/sched/scheduler.rs`) that drains
the slot-keyed deferred-reclaim queue outside syscall/IF=1 context,
preserving the ratified claim→release→quiesce→revalidate→free drain
shape, epoch+pending atomics, and bounded-poll semantics.

The drain trigger is now a door call at the two pre-existing drain
sites in `kernel/src/syscall/mod.rs`: inside the `SYS_PROCESS_EXIT`
handler body and the `SYS_CNODE_REVOKE` handler body,
`drain_pending_reclaim_via_thread()` claims a bounded batch under
`CAP_SPACE` (the existing claim-side leg, unchanged) and hands the
claims to `RECLAIM_WORK` for the thread — the bodies changed, the wire
did not.

## Surface touched

- `kernel/src/syscall/mod.rs` — `body SYS_PROCESS_EXIT`
  sha256 drift: the handler tail calls
  `drain_pending_reclaim_via_thread()` (claim + hand-off + wake)
  where it previously ran the inline `drain_pending_reclaim()`.
- `kernel/src/syscall/mod.rs` — `body SYS_CNODE_REVOKE`
  sha256 drift: identical change at the revoke-site door.

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| `SYS_PROCESS_EXIT` | arg/register shape, out, errors, authority, semantics | **unchanged** — body-only: drain dispatch moved off the IF=1 path |
| `SYS_CNODE_REVOKE` | arg/register shape, out, errors, authority, semantics | **unchanged** — body-only: drain dispatch moved off the IF=1 path |

## Disposition

§8 record-class amendment: implementation-body change under the
frozen wire. No new row, no changed arg or out shape, no new error
code, no new cap type — no ABI-visible behavior change (the doors
return identically; reclaim still completes under the same
claim→release→quiesce→revalidate→free contract, now on the reclaim
thread's context). Manifest regenerated via
`tools/freeze_manifest.py --amend`.
