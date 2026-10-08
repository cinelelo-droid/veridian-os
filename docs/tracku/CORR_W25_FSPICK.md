# corr-w25-fspick -- heal rev-w25-fspick findings

Corrective leg for the hostile review `rev-w25-fspick`
(verdict REVISE -- 0C/0M/2m/0nn; review doc
`docs/tracku/reviews/w25-fspick.md`; the review merged at
`2324b0e99` onto `wave1/integration`; this lane branched
off the integration tip `f934b5f80`). Both findings were
doc-grade record defects -- the lane's measured substance
(34/34 `w25pi` marks, the verb/flag taxonomy, the cnt
ledger, the census graft, the fence arithmetic) was
re-derived TRUE. This lane corrects the records; zero
production bytes.

## Findings + closures

- **F-W25PI-REV-1 (m) -- grafted ELF sha recorded "on the
  merged tip" reproduces only on the lane tip.** CLOSED:
  the loader.rs clause comment and the impl sidecar's
  `(5) FENCE:` section now record each sha with its own
  tree -- BASELINE `b2c17f4f..` at merge base `0739b3ed7`,
  GRAFTED `76401d0a..` on the LANE TIP `91aa2920b`, GRAFTED
  `1b24dde5b3191d28623f429100083796e1406b52f26783e12d09ea20c66467db`
  on the merged tip `44a513b88` (w25mv graft present).
  This lane rebuilt the FEATURED union ELF three ways on
  detached worktrees (`kernel/logs/corr-w25-fspick/
  elf-reverify.txt`): merged tip reproduces `1b24dde5..`
  byte-exact, lane tip reproduces `76401d0a..` byte-exact,
  and the current tip `f934b5f80` builds `1db528ca..`
  (194 PT_LOAD / demand 213 via the w25mh graft -- band
  still +43; disclosed as drift, not a finding). The
  DELTA-ZERO page verdict survives on every measured tree.
  Pin healed: `defect_F_w25pi_rev1_elf_sha_provenance`.
- **F-W25PI-REV-2 (m) -- "-EBUSY while a pick fd is held"
  misattributes the mount pin.** CLOSED: `host-probe.log`
  and `W25_FSPICK.md` now attribute the teardown `-EBUSY`
  to the held O_PATH/open dir fds (`ofd`/`ofd2`, the
  persona's own second pins) and record pick-fd-alone ->
  `umount2 = 0`. This lane's own strace'd isolation probe
  (`kernel/logs/corr-w25-fspick/corr-probe.{c,log,strace}`,
  glibc `syscall()`, scratch `/tmp/corr-pi-probe` only,
  `sudo -n unshare --fork --pid --mount-proc`) measures:
  pick fd alone -> `umount2 = 0` (L1); `O_PATH` dir fd
  alone -> `-16` (L2); pick + `O_PATH` held -> `-16`, then
  closing the `O_PATH` fd while the pick fd stays held ->
  `0` (L3 -- the pin followed the `O_PATH` fd, decisive);
  plain `O_RDONLY|O_DIRECTORY` -> `-16` (L4); `O_PATH` on
  a subdir -> `-16` (L5); cwd inside -> `-16` (L6); a
  post-RECONFIGURE pick fd -> `0` (L7). Pin healed:
  `defect_F_w25pi_rev2_pickfd_pin_attribution`.

## Discipline kept

- Surfaces touched: only the lane's own record surfaces --
  `init/src/loader.rs` clause COMMENT text (never the armed
  literals or the `limit:` line shape),
  `kernel/logs/solo-integration/w25-fspick.cmd.txt` FENCE
  section, `kernel/logs/w25-fspick/host-probe.log`,
  `docs/tracku/W25_FSPICK.md`, the review doc's append-only
  `## Corrective addendum (corr-w25-fspick)` -- plus this
  lane's own corr records (doc, pin, sidecar, TRACK-U END
  row, lib.rs admits, `.gitignore` negations,
  `kernel/logs/corr-w25-fspick/` evidence).
- ZERO kernel/src / shared / libveridian / pm / init code /
  bootloader / crates / vmm_smoke / tools bytes. The
  review pin file and the review doc's findings sections
  are byte-frozen (asserted by
  `corr_defect_pins_verbatim`); the review evidence dir is
  untouched.
- `tools/linux-guest/src/w25-fspick-init.c` keeps its
  frozen `ebs` comment shape -- it is a production byte
  outside the grant; the corrected record lives in the
  probe log + lane doc + this doc.
- TRACK-U `| w25-fspick |` impl row verified honest as
  written (its FENCE text already named "this lane's tip";
  `ebs` reads "-EBUSY pinned teardown" without pick-fd
  attribution) -- no edit needed or made.

## Gates

- scoped pin suite `r_corr_w25_fspick` + the module pair
  (`r_rev_w25_fspick` defect pins green): verbatim tails in
  `kernel/logs/solo-integration/corr-w25-fspick.cmd.txt`.
- paired base-vs-head suite diff: base = `f934b5f80`
  (dispatch tip), head = this lane's tip; only the two
  own `defect_*` pins flip red -> green.
- `bash tools/check-abi-freeze.sh`, `cargo check -p init`,
  rustfmt on own file, US-ASCII on all authored surfaces.
