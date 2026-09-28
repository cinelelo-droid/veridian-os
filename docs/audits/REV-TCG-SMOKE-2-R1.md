# REV-TCG-SMOKE-2-R1 — hostile review of merged `corr/tcg-smoke-2-r1`

Reviewed object: merge `41e2c168` on `hoplite/parion-f1e092d0` (squash
`7d127ee7` — corrective closing REV-TCG-SMOKE-2-1's 2m+4n on
`tools/check-boot-smoke.sh`; pins `r_tcg_smoke2_r1.rs`, doc
`docs/tracku/TCG-SMOKE-2.md`, wire evidence
`kernel/logs/solo-integration/tcg-smoke-2-r1.serial.log` +
`tcg-smoke-2-r1.cmd.txt`). Read-only on production files. Merge fidelity
verified: `git diff 7d127ee7 41e2c168` on every lane-touched file is
empty — the lane's diff survived the merge byte-for-byte.

**Verdict: SOUND — 0c/0M/1m/2n.**

The repaired markers cannot pass without the probed capabilities
actually working: ` state=live` has exactly one wire producer in the
tree — the spawn-ACK tail write at `shell/src/main.rs:653`, emitted only
under `class == sc::SPAWN_OP_ACK` — so the spawn leg now proves a real
ACK landed, and the conjuncted `probe_run_exit_answered` binds
`wait pid=N exited code=7` on one line to a pid a
`spawned bye pid=N state=live` line actually carried. The ps census is
bounded above (foreign live-row names fail as `ps_census_extra=`), and
the committed serial evidence was replayed against the asserted shapes.
The minor re-opens an evidence-integrity class the lane itself closed;
neither nit can lift the gate's verdict.

## Claim-by-claim disposition

* **` state=live` sole-sourced from the ACK tail write** — VERIFIED.
  Writer census over the whole tree: ` state=live` is produced only by
  `let live = b" state=live\r\n"` at `shell/src/main.rs:653`, appended to
  the `build_dec_tail(b" pid=", payload)` tail inside `cmd_run`'s
  `SPAWN_OP_ACK` arm (`:646-655`). No boot line produces it — the
  loader/init banners print `spawned successfully`/`Process spawned and
  scheduled` (log:394/405/415/429/451), and every kernel `state={:?}` /
  `state=` print renders a capitalized Debug variant (`Blocked`,
  `Running`) — never lowercase `live`. The committed r1 log carries
  `state=live` exactly once, on `spawned bye pid=8 state=live`
  (log:496). pm, userland_rt, init, registry, user/bye: zero producers.
  One caveat recorded as n-TS2R1-1 — the census pin is scoped to the
  `b" state=live` literal in `shell/src/main.rs` only.
* **A boot line can still produce the marker** — REFUTED (composite
  leg). `marker_span` is order-only, and `spawned `/`bye`/` pid=` remain
  borrowable cross-line (boot banners, the `veridian> run bye 7` echo,
  `wait pid=`). But ` state=live` is the only producer-bound fragment
  needed: within this probe set `run bye 7` is the sole spawnable
  command, so a ` state=live` on the wire *is* a bye ACK. The leg
  `probe_run_answered` additionally conjuncts
  `probe_run_exit_answered`, which greps the full anchored line
  `spawned bye pid=[0-9]+ state=live[[:space:]]*$` — a mangled or absent
  bye ACK fails the leg outright.
* **pid-binding under reuse / multi-digit pids** — VERIFIED.
  `probe_run_exit_answered` extracts every ACK'd pid via
  `grep -aoE 'spawned bye pid=[0-9]+ state=live[[:space:]]*$'`
  (`[0-9]+` is width-free — two-digit pids safe) and requires
  `wait pid=${pid} exited code=7[[:space:]]*$` on ONE line: the
  space-terminated `${pid}` cannot prefix-collide (`8` never matches
  `18`), and `code=7` is the ARG-carried value bye was given. Under pid
  reuse the predicate degrades only to "some ACK'd pid exited 7" —
  every `wait pid=` line on the wire is a bye verdict (pm_wait_report
  runs solely under the ACK arm; `run nosuchprobe` never ACKs), so the
  semantics stay exact in this gate. A `running`/`lapsed` verdict
  satisfies nothing; `run-exit` stays the elif under `run-spawn`.
* **`ps_census_extra` under seeded-row ordering shifts** — VERIFIED
  sound for ordering. The extra detector greps
  `  pid [0-9]+ live [^[:space:]]+`, takes `$4` per row, `sort -u`s —
  the bound is a name set, so permutation and duplication are
  irrelevant; any name outside `PROBE_PS_ROWS ∪ {bye}` prints to the
  sidecar as `ps_census_extra=` and fails the leg (`ps` class). pm has
  no self-row (it is the door owner — the 7 rows are init's recorded
  census), so the bound is not hair-triggered by a healthy boot. The
  name-set scope leaves one residual — n-TS2R1-2.
* **Stale-forged fresh serial log** — PARTIALLY BOUND. The gate
  truncates `$log_path` before splicing QEMU's pipe (`: > "$log_path"`
  script:540, splice :544), so *live-run* staleness is impossible; and
  the reviewed lane's `tcg-smoke-2.serial.log` is now content-pinned in
  both `r_tcg_smoke2.rs` (probe answers + 7 rows) and
  `r_rev_tcg_smoke2_1.rs` (verbatim lines). **But** the corrective's own
  evidence `tcg-smoke-2-r1.serial.log` is pinned by
  `anchor_path(SERIAL).is_file()` alone — the m-TS2-2 defect class,
  re-opened on the fixer's own log. m-TS2R1-1.
* **Re-derived defect pins on the pre-fix tree** — VERIFIED
  non-vacuous. Parent `58868683` carries the borrowable markers
  (`PROBE_RUN_SPAWN_MARKER="spawned |bye| pid="`,
  `PROBE_RUN_EXIT_MARKER="wait pid=| exited code=7"`,
  `PROBE_BOGUS_MARKER="run |nosuchprobe|: |no-such-program"`, no census
  bound). Running the tip-built defect/nit pins with
  `R01A_HOST_REPO_ROOT` pointed at the `58868683` worktree:
  `defect_spawn_marker_not_bound_to_ack`, `defect_serial_log_content_pinned`,
  and `nits_bound_at_current_truth` all FAIL there — the re-derivation
  binds the repaired shape, not the defective one (tails in
  `kernel/logs/solo-integration/rev-tcg-smoke-2-r1.cmd.txt`).

## Findings

* **m-TS2R1-1 (m)** — the lane's own committed serial evidence is
  existence-pinned only: `r_tcg_smoke2_r1.rs` checks
  `anchor_path("…/tcg-smoke-2-r1.serial.log").is_file()` and never reads
  a byte of it, and the sidecar carries no `log_sha256=` row (the feat
  lane's sidecar bound its log by sha). A stale, truncated, or forged
  r1 log passes every host pin — precisely the m-TS2-2 mechanism this
  lane closed for the *reviewed* log. Cannot lift the verdict (the live
  gate re-derives the markers at run time); evidence-integrity gap.
  Fix shape: `read_anchor` the r1 log and assert the probe answers
  (`spawned bye pid=`, ` state=live`, `wait pid=… exited code=7`,
  `run nosuchprobe: no-such-program`, all seven `  pid N live <name>`
  rows) + bind `log_sha256=` in the sidecar.
* **n-TS2R1-1 (n)** — the sole-producer pin counts
  `b" state=live` literals in `shell/src/main.rs` only. A second
  producer landing in another file (pm/kernel/init emit serial too) or
  assembled in a different literal shape (`b" pid=8 state=live\r\n"`
  fused, `push_str` fragments, hex escapes) evades the count and silently
  re-borrowable-izes the marker — the pin guards the producer site, not
  the producer set.
* **n-TS2R1-2 (n)** — `probe_ps_census_extra` bounds live rows by
  *name* (`[[ "$name" == "$n" ]]` over seeds ∪ `bye`): a live row under
  an extra or duplicate pid carrying a seeded name
  (`  pid 99 live registry`, a domain recorded live twice) passes the
  bound. The census detects foreign names, not foreign rows; pid-set
  binding would need the seed pids, which are not pinned anywhere.
