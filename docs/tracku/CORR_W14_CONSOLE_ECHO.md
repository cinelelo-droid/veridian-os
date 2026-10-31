# CORR W14 console-echo -- lane record

The corrective leg of `corr/w14-console-echo`: closes all five
findings of the hostile review `rev-w14-console-echo`
(`docs/reviews/REVIEW_W14_CONSOLE_ECHO.md` -- verdict REVISE
0c/1M/0m/4n, review PR #190 of impl lane PR #187). Branched off
the review head `a4a4335bc`; the `wave1/integration` tip
`220ecf982` is already inside via the review-start fuse
`b8563d097`, so the corr-start fusion is a no-op fast-forward.
Every `defect_*_w14ce_rev*` pin asserts the correct state and
flips green through the artifact fixes below -- zero edits to
the review pin file or the review doc's findings (the
append-only corrective addendum marks each CLOSED).

## Findings closed

| id | sev | closure |
| --- | --- | --- |
| F-W14CE-REV-1 | M | the ADR + lane doc now name the payload the carrier actually boots -- `target/linux-guest/initramfs.cpio` (the LDD buildroot initramfs `tools/run-w3-linux-guest-r2.sh` stages into the boot tar) -- and its real init shape: the `/init` shell script `tools/linux-guest/rootfs-overlay/init` banners `veridian-ldd guest: /init reached` then `exec /bin/sh` on `/dev/console` (ttyS0 under the last-`console=` cmdline). The park is re-framed temporal -- the `kernel_init` halt precedes init exec -- not structural; the lib.rs END comment and the impl sidecar carry the same correction. |
| F-W14CE-REV-2 | n | `init_seen` re-needled to `veridian-ldd guest: /init reached` -- the marker the staged payload's `/init` actually prints -- on both scan sites (the per-line flush and the end-of-leg tail flush). The impl pin's needle list is re-aimed to the same string (tagged); the field name `init_seen=` survives because the committed log's census line is pinned verbatim. |
| F-W14CE-REV-3 | n | `rx_lines` now counts `[guest]` lines carrying either staged script's token -- `w13-rx` plus `W14_SCRIPT`'s `w14-probe`/`w14dd`/`w14-done` (both scripts ride the same wire) -- on both flush sites. |
| F-W14CE-REV-4 | n | `.gitignore` gained `!kernel/logs/w14-console-echo/**/*.log` under the w14 lane block -- after the blanket `*.log` so last-match-wins applies, matching every sibling carrier lane. |
| F-W14CE-REV-5 | n | `w14_tx_echo` keeps its pinned field name (the seven-field census line in the committed log stays verbatim) and discloses the bound on every surface -- leg comments, the census fn doc, the ADR, the lane doc, the impl sidecar, the impl pin header: post-drain TX whose gate opens on the first deliver+drain and never closes, so post-input printk counts; the field is not echo-verified. |

## Discipline kept

- `r_rev_w14_console_echo.rs`: zero bytes -- the defect pins assert
  the correct state and flip green through the artifact fixes.
- `docs/reviews/REVIEW_W14_CONSOLE_ECHO.md`: append-only corrective
  addendum; findings untouched.
- `vmm_smoke` is test-domain: zero `kernel/src`/`shared/` bytes.
- Green-pin surfaces preserved verbatim: the committed log's
  `w14 echo done: rx_in= irq4= inj4= rx_rd= tx_echo= rx_lines=
  init_seen=` census line (log not regenerated), the single
  `queue_input(` producer, `queue_staged(` bounded, `w13 script
  armed n=` 1x, `w14_echo_census(` 3x (def + both call sites) with
  `w9_halt_census` inside the pinned latch window, no `stdin`
  substring in the leg, loader `base: 3888,`/`limit: 3977,` and
  the lib.rs `"init/src/loader.rs" => 4_917` cell.
- The impl lane's TRACK-U row is left verbatim (append-only
  ledger); the truth corrections land on the named surfaces --
  lib.rs END comment, impl sidecar, impl pin header.

## Gates

Re-derived at this lane's HEAD; verbatim tails in
`kernel/logs/solo-integration/corr-w14-console-echo.cmd.txt`.

- serial suite
  (`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib`): own + rev pins green; the five `defect_*_w14ce_rev*`
  pins flipped to green through the artifact fixes.
- `bash tools/check-abi-freeze.sh`: PASS (zero `kernel/src` +
  `shared/` bytes).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`: clean.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the new pin file.
- US-ASCII on all authored lines (`r_corr_w14_console_echo.rs` +
  this doc pinned `is_ascii`).
- EXPECTED-RED (integrator-owned, classified in the sidecar):
  census-literal drift on the +1 TRACK-U row (the `rows == 603`
  class) and any sibling literal re-aims the integrator lands.
