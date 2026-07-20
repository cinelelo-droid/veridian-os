# Canonical Source Decision (V0.R1 — SUPERSEDES V0)

## Outcome: A — Exact final Stage 7G.R1 source reconstructed and authenticated

## Base vs Final (critical correction)

```
8babec = authenticated clean base
8babec != final Stage 7G.R1 until the final functional patch is applied
```

The V0 decision authenticated 8babec25 (phase-4h-complete) as the source. That
was INCORRECT as the final source — it is only the base. The final Stage 7G.R1
adds 8 functional source changes, 6 handle-delivery opcodes (12 -> 18), and
344 tests (825 -> 1169).

## Final source reconstruction

```
base commit            = 8babec2548a9662358a0795f1be2ffddafffb9c9 (phase-4h-complete)
final patch            = 8e7cbdc4c127e184e83435c525853a293dc852f04bfefd340e95fd361cdc16cf
patch type             = ordinary diff (no From/Subject), 11 paths, 8 functional
application            = git apply --index (exit 0, clean)
reconstruction worktree= /mnt/c/Users/leo1l/veridian-vfs-stage7g-r1-reconstructed
source-freeze commit   = c04034e238a4b1acb800988eaacff9fd91543059 (local provenance commit, parent 8babec2)
```

The source-freeze hash is a LOCAL provenance commit; it does not masquerade as
an upstream historical commit.

## Verification against the final audit package

The exact ZIP container (expected SHA256 666cde20…) was NOT FOUND despite an
exhaustive SHA256 search. However, the package CONTENT (the extracted audit
tree at veridian-vfs-stage7g-r1-documentation-reconciliation-v1-final-audit)
WAS recovered. A deterministic normalized mirror (CRLF->LF) was compared to the
reconstructed Git tree:

```
source/build/docs files compared = 23
match                            = 23
byte mismatches                  = 0
missing                          = 0
extra (recon vs package)         = 0
(.git worktree-pointer differs — metadata, not package content)
```

The reconstructed final source is byte-for-byte identical to the recovered
package content. The final Stage 7G.R1 source is therefore authenticated.

## ZIP container caveat (transparent)

The ZIP container itself (666cde20…) could not be located; only its extracted
content is available. Source authenticity rests on base+patch reconstruction
verified byte-for-byte against that recovered content, not on the container.

## V0.R3 crate-boundary lock (addendum)

The reconstructed byte-exact source is imported as ONE crate,
`crates/veridian-vfs-core` (package name `veridian-vfs-proto`, byte-exact
mandated by the lib.rs doctest). The separate protocol/server split is REJECTED
because security.rs's four `pub(crate)` handle-delivery items cannot cross a
crate boundary (see CRATE-BOUNDARY-AUDIT.md). No source byte is edited; crate
naming and layout are the only V0.R3 decisions layered on this provenance.
