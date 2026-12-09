# Lane 8 — Security Regression Verification: F-BH2-1/2/4 kernel-window ownership (PR #902)

Date: **09/12/2026**. Verifier: Lane 8 (`orch/lane8-ownverify`).
Scope: EXACTLY ONE fix — physical-reservation ownership of the relocated
kernel window, PR #902 (commits `27e522a34` / `d5e60fe80`), on tip SHA
`ee39aafe36` (`origin/solo-integration`, includes the Wave-1 F-BH2-7 record
plus Lane 9 runner). Prior evidence re-executed from
[2026-11-05-kernel-window](../2026-11-05-kernel-window.md), which the
orchestrator never re-ran (no toolchain then).

Verdict: **VERIFIED** — the fix is present, every re-runnable gate passes,
and the committed tail test is proven to discriminate (see §3).
QEMU-gated items are **CONDITIONAL** (see §4). No test was added: none is
warranted (§5). No fix code touched; `git status` clean except the record.

## 1. Fix presence on the tip

- `git merge-base --is-ancestor 27e522a34 HEAD` → in HEAD (YES).
- `git merge-base --is-ancestor d5e60fe80 HEAD` → in HEAD (YES).
- Producer `bootloader/src/main.rs:302-332` (`claim_kernel_window`): tries
  the 2 MiB fixed base first, else one atomic
  `AllocatePages(Address(base), …)` per `candidate_in` fallback; comment on
  line 326 states failed candidates retain no pages (F-BH2-4), relocation
  replaces the fixed reservation (F-BH2-2).
- Consumer `kernel/src/mm/mod.rs:77-92`: rebuilds the window with
  `KernelWindow::for_image(boot_info.kernel_size)`, reserves
  `window.range_at(boot_info.kernel_phys_start)` — never a fixed base —
  and asserts the linked image fits inside the claimed window (F-BH2-1).

## 2. Gates re-run (all TESTED, all pass)

Env: Linux x86_64, `nightly-2026-09-02`, `rustc 1.100.0-nightly
(5db7f4be8 2026-09-01)`, `miri 0.1.0 (5db7f4be8a 2026-09-01)`.
Host/Miri runs launched from `/tmp` so the repo's freestanding `build-std`
in `.cargo/config.toml` is not inherited (same precaution as the original
evidence). `qemu-system-x86_64` absent (verified via `command -v`).

| Gate | Command | Result |
|---|---|---|
| `veridian-shared` host | `(cd /tmp && cargo test --manifest-path "$repo/Cargo.toml" -p veridian-shared --target x86_64-unknown-linux-gnu)` | 15 passed, 0 failed — incl. all 4 `kernel_window` tests |
| Miri `veridian-shared` | `(cd /tmp && cargo miri test --manifest-path "$repo/Cargo.toml" -p veridian-shared --target x86_64-unknown-linux-gnu)` | 15 passed, 0 failed |
| Miri recursive | `(cd /tmp && MIRIFLAGS=-Zmiri-recursive-validation cargo miri test --manifest-path "$repo/Cargo.toml" -p veridian-shared --target x86_64-unknown-linux-gnu)` | 15 passed, 0 failed |
| `r01a-host` | `(cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path "$repo/kernel/tests/r01a-host/Cargo.toml" -- --test-threads=1)` | 948 passed, 0 failed, 19 ignored; doctests 19 passed (matches Wave-1 counts exactly) |
| Bootloader UEFI debug | `cargo build -p veridian-bootloader --target x86_64-unknown-uefi` | pass (pre-existing `core` future-compat warnings only) |
| Bootloader UEFI release | `cargo build -p veridian-bootloader --target x86_64-unknown-uefi --release` | pass |
| Kernel | `cargo build -p veridian-kernel --target x86_64-unknown-none` | pass |
| Format/diff | `rustfmt --check` on `shared/src/kernel_window.rs`, `bootloader/src/main.rs`, `kernel/src/mm/pmm.rs`; `git diff --check` | clean; `git diff --check` exit 0 |

## 3. Regression-test genuineness probe (scratch edit, reverted, not committed)

`relocated_kernel_tail_is_never_imported_as_free`
(`kernel/tests/r01a-host/src/phase2_tests/pmm_reservation.rs:251`) reserves
the full `(kernel_start, mapped_end)` window and asserts the file tail
`file_end..mapped_end` is never handed out. Temporarily narrowing the
reservation to the pre-fix shape `(kernel_start, file_end)` makes the test
FAIL (`assertion left == right failed` at line 262 — tail pages leak into
the pool); restoring the full window makes it pass. The file was restored
byte-identical (`git status` clean). So the committed test genuinely
discriminates the F-BH2-1 property. The four `kernel_window` unit tests
pin exact bounds (`byte_len`, alignment, `None` on unaligned/overflowing
inputs, candidate fit without crossing) and fail on any bound relaxation
by direct assertion.

## 4. CONDITIONAL (not re-run; missing piece named)

- QEMU/TCG relocation boots (256 MiB / 512 MiB ownership markers, 64 MiB
  OOM-refusal `No contiguous firmware-owned kernel window available`):
  `qemu-system-x86_64` is NOT installed (another lane owns QEMU; not
  installed here). No substitution by host tests — the UEFI producer
  `claim_kernel_window` and the kernel consumer in `mm/mod.rs` execute
  only under firmware/QEMU.
- CI: no local CI re-run; results above are local only.

## 5. Gaps found

None warranting a test change. Reasoning: the host-testable layer (window
math + PMM honoring a full-window reservation) is covered by discriminating
tests (§3); the UEFI-only layers (producer claim size, consumer reservation
construction) cannot execute on host/Miri by construction and are covered
only by the CONDITIONAL QEMU gates above. Strengthening those would require
refactoring the fix implementation behind a test seam — explicitly out of
scope for Lane 8 (recommendation for Lane 7, not a committed change).

Pre-existing, out of scope: `rustfmt --check` on the `kernel/src/mm` module
tree reports drift in `kernel/src/mm/tlb.rs:638` (untouched by this lane,
present on the tip; left alone per file-area rule).
