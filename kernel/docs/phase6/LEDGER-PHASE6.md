# LEDGER-PHASE6.md — Phase 6 component wiring: step ledger

Branch: `solo-integration` (base `phase5-reconciled`). Architect-of-record:
solo phase-7 line. Every step lists its commit, gates, and deviations from
PLAN-PHASE6.md as adjudicated.

## Steps

| Step | Commit | State | Notes |
|---|---|---|---|
| S0 baseline | (phase-6 lineage) | done pre-merge | plan + evidence committed with the plan |
| S1 F-16 hard gate | (phase-6 lineage) | done pre-merge | rights-subset validation at declaration |
| S2 multi-component model | (phase-6 lineage) | done pre-merge | BootSpec/ComponentEntry model |
| S3a wiring 4a–4h | `43a58b6` | done | resolve/pin/spawn pipeline; identity gate byte-proven; ADR-0005 correction: Minimal roots, NOT `create_process_root_cspace` |
| S3b collection | `764d08a` | done | VCMC offset-table walker; sealed parser untouched |
| S4 gates + boot | `98117e9`, `5894085` | done | R-14 host evidence; compile matrix 6/6; sha2 force-soft unblocks feature binaries; fail-closed boot evidence |
| S4-corrected (RootTask) | `19520a4` (Devin, co-lineage) | done | ABI 1.0 + role in shared; RootTask = ordinary ring-3 component; VMX/SVM stays ring-0 |
| S4-tail real boot | `ad2e763` | done | roottask/ payload pinned + booted; PMM self-deadlock fixed (review-by-boot) |
| S5 ABI first-class | `71c98aa` | done | INV-POSIX/drift/dense gates; UNSTABLE marking; COMPONENT-ABI.md |
| S6 broker mediation | `6f8c05e` + `19520a4` | done | deliver_mmio/irq/dma_domain; MMIOGrant; register_device requires a grant |
| S6-close swap evidence | `d50ddddc` | done | two-frame collection boots RootTask + provider_svc; atomicity preflight |
| S7 fuzz + validators + closure | this commit | done | consumer fuzz ≥1M/0 crashes; twin validators 13 PASS + 2 BLOCKED-on-host |

## Architect adjudications (deviations from the original plan text)

1. **ADR-0005 supersedes the S3 plan's `create_process_root_cspace`**:
   components get MINIMAL roots; authority beyond self-CNode + bootstrap
   untyped arrives only by explicit grant (S6 delivery), never by the
   manifest alone.
2. **Abstract capability requests are not minted as capabilities in S3**:
   F-16 validates and records them; minting without concrete kernel objects
   would be authority theater. Concrete delivery landed in S6.
3. **Magic layer**: the inherited skeleton validated VCMF magic and parsed
   the same bytes — no successful consume was ever possible. Fixed in S4:
   magic is the wrapper convention; parsing operates on the document text.
4. **VMM-as-component premise superseded** (S4-corrected): components are
   ordinary ring-3 ELF/VSpace/CSpace subjects; VMX/SVM remains a separate
   ring-0 isolation mechanism. RootTask is the first real component.
5. **S3 atomicity**: the documented spawn-then-reject gap was demonstrated
   live (bad frame 1 rejected after frame 0 ran); closed for
   manifest-controlled errors by the preflight phase. Residual until A1/A2:
   spawn-time failures mid-loop (documented in PLAN-PHASE7).
6. **Identity-gate methodology**: fresh-vs-fresh builds only. Incremental
   target dirs produced misleadingly small diffs once (S6 review); the
   validator's CHECK-10 uses a dedicated target dir after the shared-dir
   overwrite false-fail.

## Charset constraints learned live (manifest authoring)

- Pin keys and initramfs member names must satisfy the NativeSymbol
  charset `[A-Za-z0-9_]` — no dots (`roottask.elf` rejected
  cm-manifest-truncated at the frame parse).
- ComponentId segments reject underscores (`org.veridian.provider_svc`
  rejected; `org.veridian.providersvc` + member `provider_svc` is the
  working split).
- Array fields (`capability_requests`) precede `[entrypoint]`; request
  elements are colon-separated (`service:<id>:<invoke>`).

## Gates at closure

See `kernel/logs/solo-integration/phase6-validator.cmd.txt` (twin
validator output) and the two boot sidecars. Host-gated opens (no waiver):
WS4-CANON-1 23/23 (KVM) and PS1 twin native execution (PowerShell 5.1).
