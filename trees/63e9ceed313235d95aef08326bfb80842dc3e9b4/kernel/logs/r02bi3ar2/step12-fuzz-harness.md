# Step 12 — FUZZ harness for packed epoch-state CAS classifiers

Date: 2026-08-10

## Scope

New host-only libFuzzer harness `kernel/tests/r02bi3ar2-fuzz/` exercising the
production R2 packed epoch-state-cause CAS authority (`bootstrap_slot.rs`) by
`#[path]` inclusion — the fuzz targets run the exact kernel classifiers, not a
rewritten copy. Two targets:

- `word_classifier`: arbitrary `(u64 word, u64 epoch, u8 target)` triples into
  the pure decoders and classifiers. Asserts decode never panics and never
  yields an out-of-range epoch; invalid raw state/cause decode to the typed
  `None` fallbacks (`CommitPoisoned`/`InvariantPoison`); `classify_advance` /
  `classify_deadline_step` / `classify_quarantine` agree with an independent
  oracle reimplementation; constructible valid words round-trip pack/decode.
- `op_sequence`: arbitrary operation sequences (`Prepare`, `AdvanceBsp`,
  `AdvanceAp`, `AdvanceHelper`, `ArbitrateDeadline`, `Quarantine`,
  `HelpCommitChain`, `Reuse`) against a real `ApBootstrapControlR2`. Asserts
  after every op: decoded state is always a real ApBootState (never
  `CommitPoisoned`); epoch non-decreasing; terminal absorbing (no
  advance/commit/quarantine/reuse success after, arbitration reports
  `AlreadyTerminal`); `OnlineCommitted` reachable only through the legal commit
  chain; no panic and no poison cause ever materializes.

## Crate layout

```
kernel/tests/r02bi3ar2-fuzz/
  Cargo.toml            own [workspace], edition 2024, publish=false
  Cargo.lock            committed
  src/lib.rs            facade: re-exports smp_bootstrap_model, #[path] includes
                        bootstrap_slot.rs (both core-only)
  fuzz/Cargo.toml       libfuzzer-sys = "=0.4.13", two [[bin]] targets
  fuzz/Cargo.lock       committed
  fuzz/corpus/word_classifier/   empty, won, terminal   (3 seeds)
  fuzz/corpus/op_sequence/       empty, boot             (2 seeds)
tools/fuzz-r02bi3ar2.sh         build + run wrapper
```

## Build note (build-std conflict)

The worktree-root `.cargo/config.toml` sets `[unstable] build-std =
["core","alloc","compiler_builtins"]` for the freestanding kernel. libfuzzer-sys
and `arbitrary` require real `std`, so inheriting that config produces a
duplicate `core` lang item (E0152). A nested `.cargo/config.toml` does **not**
fix it: `build-std` is an array key and cargo *merges* (appends) arrays across
config files rather than overriding. cargo-fuzz hardcodes its own `--config`
and offers no `unstable.build-std` override. Resolution: build from a neutral
cwd (`/tmp`) with `--config 'unstable.build-std=[]'` plus cargo-fuzz's exact
sancov RUSTFLAGS, then invoke the built binary directly. Encapsulated in
`tools/fuzz-r02bi3ar2.sh`.

Sanitizer flags used (matching cargo-fuzz defaults): `-Zsanitizer=address`,
`-Cpasses=sancov-module`, `-Cllvm-args=-sanitizer-coverage-level=4`,
`-inline-8bit-counters`, `-pc-table`, `-trace-compares`,
`-simplifycfg-branch-fold-threshold=0`, `-sanitizer-coverage-stack-depth`,
`-Cdebug-assertions`, `-Ccodegen-units=1`. `ASAN_OPTIONS=detect_odr_violation=0`.

## Acceptance results

- Both targets build successfully (ASan + sancov coverage, release + debuginfo).
- `word_classifier`: **59,402,644 execs / 601s**, cov 178, ft 180,
  peak RSS 536 Mb, **0 crashes, 0 timeouts**.
- `op_sequence`: **5,292,933 execs / 606s**, cov 175, ft 1070,
  peak RSS 445 Mb, **0 crashes, 0 timeouts**.
- No artifacts (crash/timeout units) produced by either target.
- Run logs: `kernel/logs/r02bi3ar2/fuzz/run.log` (word_classifier),
  `kernel/logs/r02bi3ar2/fuzz/op_sequence_run.log`.

## Notes

- The op_sequence target initially revealed a **false-positive in the harness**,
  not a kernel defect: it generated `TerminalCause::InvariantPoison` (3) as a
  quarantine cause and simultaneously asserted that cause may never appear on a
  `Quarantined` word. `InvariantPoison` is the reserved decode-fallback for
  invalid cause bits and is never a value a valid build may write. Fixed by
  restricting generated quarantine causes to the two real non-`None` causes
  (`Timeout`, `PayloadRejected`). No kernel code changed.
- `bash -n tools/fuzz-r02bi3ar2.sh` => SYNTAX_OK.
- Corpus restored to the committed seed set after fuzzing (fuzzer-generated
  units that grew to ~1139 files are run artifacts, not seeds).