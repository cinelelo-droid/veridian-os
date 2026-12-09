# Lane 8 — Security Regression Verification: F-BH2-7 BootInfo init (PR #901)

Date: **09/12/2026**. Verifier: Lane 8 (`orch/lane8-secverify`).
Scope: EXACTLY ONE fix — F-BH2-7 BootInfo init, PR #901
(commits `70363cfd0` / `859045935`), on pinned SHA `beada4ab9a`.
Prior evidence re-executed from
[2026-11-05-bootinfo](../2026-11-05-bootinfo.md), which was authored
but never re-run by the orchestrator (no toolchain then).

Verdict: **VERIFIED** — every re-runnable gate passes on the pinned SHA.
QEMU-gated items are **CONDITIONAL** (see §4).

## 1. Fix presence on the pinned SHA

- `git merge-base --is-ancestor 70363cfd0 HEAD` → in HEAD.
- `git merge-base --is-ancestor 859045935 HEAD` → in HEAD.
- Producer `bootloader/src/main.rs:200-201` uses the fixed pattern:
  `MaybeUninit<BootInfo>` + `.write(BootInfo::empty())` before any
  `&mut BootInfo` exists. No direct `&mut *ptr` over firmware pages.

## 2. Gates re-run (all TESTED, all pass)

Env: Linux x86_64, `nightly-2026-09-02`, `rustc 1.100.0-nightly
(5db7f4be8 2026-09-01)`. Host/Miri runs from `/tmp` so the repo's
freestanding `build-std` in `.cargo/config.toml` is not inherited
(same precaution as the original evidence). `qemu-system-x86_64`
absent; Miri component installed via
`rustup component add miri --toolchain nightly-2026-09-02-x86_64-unknown-linux-gnu`
(`miri 0.1.0 (5db7f4be8a 2026-09-01)`).

| Gate | Command | Result |
|---|---|---|
| `veridian-shared` host | `(cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path "$repo/Cargo.toml" -p veridian-shared --target x86_64-unknown-linux-gnu --no-fail-fast -- --test-threads=1)` | 15 passed, 0 failed (was 5 at evidence time; later fixes added 8 more; all 3 BootInfo regression tests pass) |
| `r01a-host` | `(cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path "$repo/kernel/tests/r01a-host/Cargo.toml" --no-fail-fast -- --test-threads=1)` | 948 passed, 0 failed, 19 ignored; doctests 19 passed (was 944+19 at evidence time; +4 from later fixes, ignored set unchanged) |
| Miri `veridian-shared` | `(cd /tmp && cargo miri test --manifest-path "$repo/Cargo.toml" -p veridian-shared --target x86_64-unknown-linux-gnu)` | 15 passed, 0 failed |
| Miri recursive | `(cd /tmp && MIRIFLAGS=-Zmiri-recursive-validation cargo miri test --manifest-path "$repo/Cargo.toml" -p veridian-shared --target x86_64-unknown-linux-gnu)` | 15 passed, 0 failed |
| Bootloader UEFI debug | `cargo build -p veridian-bootloader --target x86_64-unknown-uefi` | pass (PE32+ path unchanged; pre-existing `core` future-compat warnings only) |
| Bootloader UEFI release | `cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release` | pass |
| Kernel | `cargo build -p veridian-kernel --target x86_64-unknown-none` | pass |
| Format | `rustfmt --check --edition 2024 shared/src/boot_info.rs bootloader/src/main.rs; git diff --check` | both exit 0 |

## 3. Regression-test genuineness probe (scratch, `/tmp/bh27-probe`, not committed)

Replicated the pre-fix vs fixed producer patterns against the pinned
SHA's own `veridian-shared` types under Miri:

- Old pattern (`&mut *ptr` over `0xFF`-filled storage) + plain Miri →
  exit 0 (confirms the original note: plain mode does NOT diagnose).
- Old pattern + `MIRIFLAGS=-Zmiri-recursive-validation` → UB error:
  `constructing invalid value of type &mut veridian_shared::BootInfo:
  at .<deref>.memory_map.entries[0].kind.<enum-tag>, encountered
  0xffffffff, but expected a valid enum tag` — byte-identical
  signature to the original reproducer.
- New pattern + recursive validation → exit 0.

So the committed `initialize_dirty_firmware_storage`
(`shared/src/boot_info.rs:248`) is a genuine regression test: it
fails pre-fix and passes post-fix in both Miri modes. The other two
BootInfo tests (`initialize_uninitialized_storage`,
`initialized_reservations_remain_fail_closed`) pin the empty-state
contract (`magic == 0`, `!is_valid()`, all-Reserved map) and the C-7
fail-closed reservation bound.

## 4. CONDITIONAL (not re-run; missing piece named)

- QEMU/TCG boot, usable shell, soak: `qemu-system-x86_64` not
  installed (another lane owns QEMU; not installed here). `/dev/kvm`
  exists but is unusable without QEMU. No substitution by host tests.
- CI: no workflows under `.github/workflows` on this SHA; results
  above are local only.

## 5. Gaps found

None. Fix present, pattern-matched in the UEFI producer, covered by a
proven-discriminating regression test, all re-runnable gates green.
No test file was added or changed: strengthening was not warranted
(the UEFI producer itself cannot execute on host/Miri by construction;
its coverage is build gates + §3 pattern proof + the CONDITIONAL QEMU
boot above).
