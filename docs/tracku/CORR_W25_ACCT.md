# corr-w25-acct -- corrective lane for rev-w25-acct

The corrective lane closing all nine findings of
`docs/reviews/REVIEW-W25-ACCT.md` (REVISE 0c/0M/1m/8n;
review merged at `123dc87c0` onto `wave1/integration`,
merge of PR #473). Branched off `origin/wave1/integration`
tip `123dc87c0`, so the lane base IS the reviewed tree;
PR base `wave1/integration`.

## Finding -> fix map

| Finding | Severity | Fix surface(s) | What changed |
|---|---|---|---|
| F-W25AC-REV-1 | m | `docs/tracku/W25_ACCT.md` | Evidence paragraph names the real carrier: Alpine linux-virt `6.6.14-0-virt` (the log's own banner at :7242), replacing the buildroot 7.1.13 claim. |
| F-W25AC-REV-2 | n | `kernel/logs/solo-integration/w25-acct.cmd.txt` | Census cite reads `w25ss :90236` (the real wire mark). The defect pin's `!leg.contains("w25sh")` re-anchor is born-broken -- linux_leg.rs legitimately carries the w25-guest-shell machinery; classified integrator-owned, re-derived in-pin. |
| F-W25AC-REV-3 | n | sidecar + TRACK-U `| w25-acct |` row | Both cite `acct_update_integrals` (the doubled-underscore form never existed -- inlined inside acct_collect; re-derived off the committed bzImage). |
| F-W25AC-REV-4 | n | `tools/linux-guest/src/w25-acct-uart.h` | ac_version comment records the wire byte `0x03` (ACCT_VERSION | byteorder 0x00 LE) and tags the uapi's 0x80 bit BIG-endian -- was wrong on value AND tag. |
| F-W25AC-REV-5 | n | `tools/linux-guest/src/w25-acct-uart.h` | ac_etime comment names AHZ/USER_HZ ticks, not "elapsed seconds" (etx decodes 429.0 ticks = 4.29s). |
| F-W25AC-REV-6 | n | `tools/linux-guest/src/w25-acct-init.c` | Three `~0.3s` comments now read ~3s / 3.03s, matching measured `ut=303` AHZ ticks; the loop bound is unchanged. |
| F-W25AC-REV-7 | n | `kernel/logs/w25-acct/carrier-release.host-smp1-m768.cmd.txt` (new) + sidecar cite | Runner record committed beside the log -- an honestly-marked reconstruction (`unknown` for unrecorded fields) carrying the verifiable `iter1_log_sha256=5861886b...`; the sidecar cite resolves to the committed path, `/tmp` cite gone. |
| F-W25AC-REV-8 | n | `tools/linux-guest/src/w25-acct-init.c` + sidecar claims | Gates pin the wire verbatim: `(fl & 0x03) == 0x03` (AFORK|ASU), `vr == 0x03` (whole byte, unmasked), `nrec == 1` (zero strays) -- tagged `/* Re-aim (corr-w25-acct): ... */`; the sidecar's byte-exact claim replaced with the actual checked/unchecked field sets. Tightened gates still evaluate true on the committed wire (fl=03, vr=03, nrec=1) -- no corrective re-run owed. |
| F-W25AC-REV-9 | n | `docs/tracku/W25_ACCT.md` | New "Not exercised (the acct surface's negative space)" section enumerates the unexercised surface verbatim (directory arm, acct(NULL) unarmed, re-arm switch, multi-exit ordering, zero-utime, AFORK-on-execve, the unchecked record fields ac_gid/ac_tty/ac_btime/ac_stime-value/ac_mem/ac_io/ac_rw/ac_minflt/ac_majflt/ac_swaps/ac_etime-value). |

## Scope + re-derivation

* The lane delta is confined to the declared surfaces: the
  lane doc, the impl sidecar, the TRACK-U `| w25-acct |`
  row, the two persona files (`w25-acct-init.c`,
  `w25-acct-uart.h`), the committed runner record, the
  append-only review addendum, the TRACK-U END row, the
  lib.rs x3 admits, the `.gitignore` negations, this doc,
  the corr pin, the corr sidecar, and corr gate logs.
* ZERO `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke` bytes -- the review's dispositions named no
  carrier re-run and no census-arm fix; the born-broken
  rev2 leg clause is classified, not healed (healing it
  would mean deleting another lane's census machinery).
* The frozen review pin file
  `kernel/tests/r01a-host/src/r_rev_w25_acct.rs` and the
  impl pin `r_w25_acct.rs` are byte-identical -- the impl
  pin never needled the loose gate text, so no sanctioned
  literal re-aims were owed.
* `r_corr_w25_acct.rs` carries per-finding behavioral
  re-derivations: the banner re-anchor, a fresh kallsyms
  decompress off the committed bzImage, the wire's own
  `fl=03`/`vr=03`/`nrec=1`/`ut=303`/`etx` fields re-anchored
  against the tightened gates, the committed record's
  sha256 matched to the log, the born-broken `w25sh`
  machinery re-derived, plus `corr_defect_pins_verbatim`,
  `corr_scope_records_and_declared_surfaces_only`, and
  `corr_bookkeeping`.
* The append-only `## Corrective addendum (corr-w25-acct)`
  in the review doc records all nine CLOSED; the findings
  section is untouched.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head; the FAILED diff is the eight healed defect
  flips (rev2's born-broken re-anchor stays red at both
  ends, classified integrator-owned).
* `bash tools/check-abi-freeze.sh`
* `gcc -static -nostdlib -ffreestanding -fsyntax-only`
  on `w25-acct-init.c`
* `cargo fmt` on `r_corr_w25_acct.rs`
* US-ASCII sweep on every authored surface (`--` not the
  em-dash, `section-` not the section sign).

Verbatim tails + the EXPECTED-RED bookkeeping live in
`kernel/logs/solo-integration/corr-w25-acct.cmd.txt`; gate
logs land under `kernel/logs/corr-w25-acct/`.

CI note: tcg-boot-smoke systemic billing red, identical on
merged siblings.
