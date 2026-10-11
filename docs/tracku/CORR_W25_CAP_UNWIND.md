# CORR_W25_CAP_UNWIND -- corrective lane healing F-SB2-5

Lane `corr-w25-cap-unwind`, branch `devin/1791670500-w25-corr-cap-unwind`, frozen
`BASE = a31b80b39e7a3d80f65b352caf2df994f93df392` (origin/wave1-integration tip
carrying the corr-w25-ld2-residues merge). Production surface: `kernel/src/cap/space.rs`
ONLY. Depends on the records-only audit PR #850 (`w25-audit-cap-unwind`, verdict
0c/0M/0m/1n); F-SB2-5 stays OPEN in `AUDIT_FINDINGS.md` until the integrator flips
it at merge -- this PR landing is what closes it, no earlier review does. F-SD-6
stays MERGED (its observability heal is retained verbatim); F-SB2-4 remains the
separate abi.rs finding (PR #846). The program-time IEC cross-seam
(`cap/space.rs:5491` free on `msi_bind_route` Err vs `iommu/mod.rs:1289..1296`
band-only free after `intel_vtd.rs:1542..1546` writes the authored IRTE + fence
before `iec_invalidate_irte ?`) stays outside this lane under the parent's separate
review. No all-callers-safe claim.

## The heal

All three post-mint refusal arms of `CapabilitySpace::interrupt_msi_bind` ran:

```rust
if !crate::iommu::release_msi_route(&route) {
    crate::serial_println!(
        "[CAP] msi unwind residue: route release miss at vector={vector}"
    );
}
crate::syscall::msi_vector_free(vector);
return <arm Err>;
```

On a `false` verdict the unconditional free recycled the stale route's own
reserved vector: owner-mismatch frees nothing (the live owner keeps its slot and
its own vector -- a distinct allocation) and unprogram/IEC-failure frees the band
slot but leaves the vector reserved with the authored IRTE potentially still
cached. The heal keeps the residue log verbatim and moves the free under the
release `else`:

```rust
if !crate::iommu::release_msi_route(&route) {
    crate::serial_println!(
        "[CAP] msi unwind residue: route release miss at vector={vector}"
    );
} else {
    crate::syscall::msi_vector_free(vector);
}
return <arm Err>;
```

`true` frees (unchanged behaviour on the real verdict); `false` retains the stale
route's vector fail-closed. Honest leak trade-off: retention prefers a reserved
vector over recycling a live-or-un-reverted one; no recover/leak-free guarantee is
claimed. Zero changes before the mint, in the success arm, in the cleanup legs
(`unwind_msi_route`, CDT revoke, cnode remove), or in any returned error variant.

## Sites

| arm | release site (BASE lines) | arm | returned Err |
|-----|--------------------------|-----|--------------|
| 1 | :5554 release / :5559 free | `msi_insert` Err | `return Err(err);` |
| 2 | :5580 release / :5585 free | `insert_derived_cap` Err | `return Err(MsiBindError::CapPlumbing(err));` |
| 3 | :5599 release / :5604 free | `ownership::bind_cap` Err | `return Err(MsiBindError::CapPlumbing("MSI bind claim linkage failed"));` |

Arm 1 stays disclosed defensive/theoretical (`SYS_INTERRUPT_MSI_BIND` holds
`CAP_SPACE` across the whole door); arms 2 and 3 are real reachable refusals
proven by the native-caller tests.

## Evidence classes

- `mod tests` -- per-arm healed-shape re-derivation on comment-stripped scopes;
  frozen `BASE..CONTENT_HEAD` scope pin confined to `cap/space.rs` + own
  pin/doc/lib admits (git exit status gated) + live tip->HEAD kernel/src
  assertion; bookkeeping/records admits; live census cells.
- `mod extracted` -- source-decoded contract proxy for the three
  unwind-suffix witnesses: each arm's authored suffix is extracted verbatim
  from `cap/space.rs` and parity-checked (drift refuses the test), then the
  free policy is DECODED from the extracted bytes: `decode_policy`
  compares the ENTIRE comment-stripped, whitespace-normalized suffix
  against exactly the two complete templates -- the gated `} else { free }`
  heal and the unconditional `} free` defect shape (single
  release/serial/free, exact braces, authored return marker) -- and
  refuses anything else, including an extra trailing unconditional
  free that would mask the defect under a heal prefix. `run_suffix` executes the decoded policy,
  so on unhealed source the false witnesses still reach the REAL
  `MSI_VECTORS` free and fail on `is_allocated` -- a true negative-behavior
  witness, never a "heal absent" bail and never a hard-coded cure. The
  release verdict stays a controlled parameter (no natural IEC-false hook
  exists on host; no new IOMMU test hook, no fake-hardware claim) and an
  Ev trace asserts the serial emission (exact authored literal, exactly
  once) and the returned Err token. Three false-retention witnesses +
  three true-release controls. Labeled precisely: a source-decoded
  contract proxy under adapters -- NOT a production-caller run, NOT a
  dynamic-IEC/unprogram run, NOT hardware; the two native-caller tests
  exercise the true leg only.
- `mod reachability` -- real-caller tests carried over from the audit pin
  unchanged: CDT exhaustion reaches arm 2 and `MAX_DEVICE_BINDINGS` (256)
  capacity reaches arm 3 through the actual `interrupt_msi_bind` door; `true`
  release returns the vector to the allocator and the refused bind leaks no
  registry entry.
- Negative control: in a dedicated separate worktree the three `else` guards
  are reverted to the unconditional free -- the three false-retention
  witnesses fail while the three true controls and the two native-caller
  refusal tests stay green. Uncommitted; never pushed.
- Armed-pin flip: the #850 `defect_capunwind` structural pin (run isolated
  against this lane's healed `cap/space.rs`) flips green.

## Gates

Reproduce (cwd must be outside the repo; `RUST_MIN_STACK` mandatory):

```
cd /home/ubuntu && RUST_MIN_STACK=16777216 \
  R01A_HOST_REPO_ROOT=/tmp/veridian-corr-capu \
  CARGO_TARGET_DIR=/home/ubuntu/.cache/veridian-w25-corr-capu-target \
  cargo test --manifest-path /tmp/veridian-corr-capu/kernel/tests/r01a-host/Cargo.toml \
  --lib r_corr_w25_cap_unwind -- --test-threads=1
```

`cargo check` default + iommu-program rc0; `bash tools/check-abi-freeze.sh`
PASS; rustfmt `--edition 2021` on own files rc0; whole-file rustfmt on
`cap/space.rs` is NOT clean by baseline convention (foreign diffs untouched);
own authored files US-ASCII; conflict-marker scan clean.

CI: all 18 jobs fail on every push with BlobNotFound job logs -- causality
remains UNVERIFIED; do not treat these checks as green.
