# A-D1-6 — manifest/doc-hash rebake after intra-amendment doc polish

Ordering record, not a new ABI decision. The A-D1-6 amendment
(`docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md`, §13 row
`w5-sharedframe-nested`) already names the row-81 RDI surface
(`SYS_SHAREDFRAME_DERIVE`'s source-cap alphabet adjoined beside the
kept `GuestMemory` leg, dispatch arm unchanged). One document edit
landed *after* that amendment's first gated bake and inside the
same amendment's polish window — the decision file gained the
ADR-0002 lifecycle carry-verbatim bullet (the revocation/IPC
contract the scope check cites). This marker only names the
resulting hash drift the gated regen requires be named: the
`[decisions]` sha256 row of `A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md`.

## Surface touched

- `docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md` — content
  sha256 row in `[decisions]` only (the ADR-0002 lifecycle bullet
  adjoined; the amendment's wire surface is unchanged). No const,
  arm, body, or reserved-row surface drifts beyond the
  A-D1-6-recorded row 81 RDI field.
