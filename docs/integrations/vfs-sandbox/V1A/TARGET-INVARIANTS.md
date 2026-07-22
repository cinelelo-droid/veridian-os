# VFS-1A Target Invariants

Proven by `git diff 60e137633c5b1b203d2f6bfb34a2fdfc35d87ac0..9812fd3e339c3b8cffbfe93188bb7d4c43c6fefa`
(commit VFS-1A-A against its parent). Self-describing capture:
`logs/v1a-invariants.*` (exit 0).

## Functional delta (exactly 8 paths)

```
Cargo.lock                                | +4  (one zero-dependency veridian-vfs-proto stanza)
Cargo.toml                                | +1  ("crates/veridian-vfs-core", member line)
crates/veridian-vfs-core/Cargo.toml       | new (generated stage-1, sha256 867a36c6…)
crates/veridian-vfs-core/src/lib.rs       | new (generated stage-1 shell, sha256 b529d47b…)
crates/veridian-vfs-core/src/error.rs     | new (canonical freeze blob 761edf69…)
crates/veridian-vfs-core/src/types.rs     | new (canonical freeze blob b230fc12…)
crates/veridian-vfs-core/src/security.rs  | new (canonical freeze blob 21345d99…)
crates/veridian-vfs-core/src/ipc.rs       | new (canonical freeze blob f955166e…)
```

## Unchanged (0 diff bytes, verified)

`.cargo/config.toml` (blob `cc819711…` identical), `kernel/`, `bootloader/`,
`init/`, `shared/`, `libveridian/`, `registry/`, `llm_agent/`, `vision_agent/`,
`read_elf/`, `crates/microtensor-core/`, `crates/microtensor-kv-cache/`,
`crates/veridian-validation-core/`, `crates/veridian-state-machine/`,
`crates/veridian-fault-injection/`, `crates/veridian-trace/`, `tools/`,
`tests/`, `scripts/`, `.github/`, `docs/ring0/`,
`docs/integrations/validation-sandbox/**`, `docs/integrations/vfs-sandbox/V0/**`,
hardening paths, V8 paths (0 changed paths matching v8/V8; V8 is not present
in this repository).

## Lock-churn guard

A plain `cargo check -p veridian-vfs-proto --target x86_64-unknown-none` was
run in a fresh target directory BEFORE commit VFS-1A-A; the post-run
`git diff -- Cargo.lock` remained exactly the single zero-dependency stanza
(no `memchr`/`log`/`serde`/`serde_json`/`syn` or other registry movement).
`cargo generate-lockfile` over-resolution was NOT used.

Machine-readable: `TARGET-INVARIANTS.tsv`.
