## Summary

<!-- What changed and why. Lane work names its lane (branch + commit
     prefix per CONTRIBUTING.md). A wire change names the §13 amendment
     row or the new docs/ring0/decisions/ file that carries it. -->

## Evidence

<!-- Evidence is a log or a pin, never prose (CONTRIBUTING.md). Paste
     verbatim — suite count, the freeze guard, TCG legs:

     - Host pin suite (neutral cwd): `cd /tmp && RUST_MIN_STACK=16777216
       cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml`
       → the `test result: ok. NNNN passed; 0 failed` line
     - `tools/check-abi-freeze.sh` → the PASS line (required before push;
       CI re-runs it via .github/workflows/abi-freeze.yml)
     - `cargo check -p veridian-kernel --target x86_64-unknown-none`
       (+ the multi-package/feature check if a feature or member moved)
     - `python3 tools/manifest.py check` (if the userland composition moved)
     - TCG legs: runner command + log path + marker-chain state verbatim
       (e.g. `iter1_marker_chains=all_present_in_order`, exit status)

     A leg that could not run names its gate: `not run — gated on X`,
     verbatim. -->

## Boundary check

<!-- Which 1.0 boundary list does this change touch —
     docs/ring0/R0_14_BOUNDARY_1.0.md:

     - supported (§3): an evidenced cell moved — name the row
     - gated (§4): a parked leg was exercised or re-parked — name the row
     - refused (§5): untouched — a refused item is amendment-class, never a PR
     - none: docs/pins/infra only — say so -->

## Carries

<!-- Named carries affected — the gate audit's carry ids (C/M/m/n
     findings, A-/F-/G- rows, §4.3's open set) and this lane's own
     bookkeeping: sidecar at kernel/logs/solo-integration/<lane>.cmd.txt
     and the ledger row appended at END. Write "none" if the change
     rides no carry. -->
