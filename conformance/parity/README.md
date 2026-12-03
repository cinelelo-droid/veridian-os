# INV-SYM parity — the provider-symmetry checker

ARCH-DECISION-3 **R-LDD-7** step 2 / **CRIT-DECAY (d)**:

> A native provider is authorised for `F` iff its `F-CONF` verdict table
> is identical to the LDD provider's (timing rows excluded).

`conformance/blk` produces one provider's verdict table per run. This
crate compares **two** of them, for any function, with no knowledge of
which provider is which. It is the mechanical half of INV-SYM: switching
provider is a manifest swap only when this tool says `IDENTICAL`.

## Run it

```text
# THE GATE (the same entry point CI runs -- .github/workflows/host.yml
# job `inv-sym-parity`): re-runs this crate's tests, then compares the
# pairs; exit 0 identical / 1 divergent / 2 refused, no translation.
tools/check-inv-sym-parity.sh

# further pairs, or the checker directly
tools/check-inv-sym-parity.sh A.txt B.txt
# the shipped BLK-CONF tables for the two providers on this tree
cargo run --manifest-path conformance/parity/Cargo.toml -- \
    conformance/blk/expected/loopback-host.txt \
    conformance/blk/expected/native-tcg.txt

# tests (host-native on Windows and Linux: no deps, no unix-only code)
cargo test --manifest-path conformance/parity/Cargo.toml
```

Exit codes: `0` identical, `1` divergent (one finding per line on
stdout), `2` refused (unreadable/malformed table, or two different
suites).

## Output

```text
IDENTICAL cases=28 excluded=0
DIVERGENT cases=28 excluded=1 findings=2
store-readback	VERDICT	first=PASS	second=FAIL:short-write
ldd-extra-case	EXTRA-IN-SECOND	second=PASS
REFUSED source=… cause=line 7: verdict is not PASS / FAIL:<r> / SKIP:<r>: "hello\tpass"
```

## Decisions

| Decision | Why |
|---|---|
| Compare **verdict class** per case, key on the case name | order is not semantic; a `FAIL:<reason>` names the provider's own failure path |
| `timing-` prefix excluded by default, exemption **counted** | R-LDD-7 excludes timing rows; a silently dropped row is how two providers come to look identical for the wrong reason |
| Different suite banners → **refused** | CRIT-DECAY (d) is "the same conformance suite", not "two tables" |
| Refusal on duplicate case / lying `summary` / bad shape | evidence integrity: the table is the whole basis of the ruling |
| Arguments are positional `first`/`second`, never "reference"/"candidate" | a checker that privileges one side lets a provider become the standard by accident; swapping must mirror the report and cannot change the verdict |
| `--strict-reason` | same class, different wording is not a CRIT-DECAY (d) divergence — but a reviewer may want to see it |

## What this does not do

It does not run a suite, drive a provider, or authorise a migration.
`IDENTICAL` is a precondition for the architect's ruling, not the
ruling. The oracle for a function is still its `F-CONF` suite (BLK-CONF
v3 today); this crate only decides whether two runs of that oracle
agree.
