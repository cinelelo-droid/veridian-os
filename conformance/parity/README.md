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
# job `inv-sym-parity`): re-runs this crate's tests, then compares every
# pair in conformance/parity/pairs.txt; exit 0 identical / 1 divergent /
# 2 refused, no translation.
tools/check-inv-sym-parity.sh
tools/check-inv-sym-parity.sh --list        # what is being compared
tools/check-inv-sym-parity.sh --self-test   # prove the gate can fail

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

## Adding a function

A function is compared when it has **two provider tables**. Adding it is data,
not code:

1. produce the second provider's table (the suite decides how — BLK-CONF's TCG
   leg extracts `[BLK-CONF]` lines from the boot, ASSIST-CONF's is produced by
   an `AssistLink` provider);
2. add one line to `pairs.txt`: `<function> <provider-a> <provider-b>`;
3. run `tools/check-inv-sym-parity.sh` and `--self-test`.

Two guards keep the list honest:

* **Same provider is refused.** A table whose banner carries
  `provider=<label>` (the `ASSIST-CONF v2` shape) may not be compared with
  another table carrying the *same* label: a provider compared with itself is
  not evidence. Labels are self-declared, so this is a floor, not a proof —
  a hand-relabelled copy of one table still compares as `IDENTICAL`; only
  review can catch that.
* **Declared negatives must diverge.** `pairs-negative.txt` lists pairs that
  MUST come back `DIVERGENT`, checked in `--self-test`. Today that is one
  ASSIST-CONF pair (the reference model vs the same model with
  `Mutation::StickyPull` injected), which is how a second suite — not just
  `blk` — is shown to be measured at all.

### State of the list (2026, this tree)

`pairs.txt` holds **one positive pair: `blk`** (host contract model vs the live
Ring-3 provider under TCG). `assist` has a first-class suite but only one
provider (`ASSIST-CONF v2 provider=model`); its second provider is the
`assistant` domain, which has no host-runnable link — a table for it needs a
TCG client leg of the kind `conformance/blk-tcg-client` provides. That leg is
now scoped and BLOCKED at the suite's provider interface: `AssistLink::call`
takes an arbitrary `tid`, the suite uses 49 distinct ones (`eviction-lru` needs
five owners), and a domain can present at most two real sender tids. Until the
suite is re-shaped to owner slots, an `assist` line in `pairs.txt` would compare
a table with itself — the checker refuses exactly that. Evidence and the three
unblocks: `kernel/docs/L5-ASSIST-TCG-LEG-BLOCKER.md`.

**Known red, not this crate's:** `conformance/assist`'s own
`model_matches_pinned_table` fails on a clean tree — the pinned
`expected/model.txt` says `tool-tag-grammar PASS`, the model at HEAD returns
`FAIL:permitted tag did not parse to its typed call`. Do not regenerate that
table to make the control isolate a single clause; clear the drift in the
assist lane first.
