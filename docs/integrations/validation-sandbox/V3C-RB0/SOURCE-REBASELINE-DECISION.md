# V3C-RB0 decision

## Decision

**REBASELINE-REQUIRED.** The committed V3C source surface cannot be reproduced from the pinned authoritative source. The independent run produced `6137d06f8ed3728604cab19c606142d61200fb75a567c28850ae63627aa753b8`, versus committed `8d060b6cf55a5b3667b54a3beb0b086466e2e76d2941906a31dc96a281e9aaf6`; it found 12 mismatched anchors and 12 regenerated-only catalogue rows. Six anchors are stale delivery signatures with normative behavioral impact.

## Authority boundary

RB0 did not rewrite `V3C/**`, source code, Cargo files, the adapter contract, D3/D4 interfaces, or verifier logic. The next authorized phase is V3C-RB1, a source-bound contract rewrite. D2 remains incomplete; D3, D4 and Plane B remain blocked.
