# CORR-W25-PIDFD -- corrective leg of rev-w25-pidfd

The corrective leg closing the findings of
`docs/tracku/reviews/w25-pidfd.md` (VERDICT REVISE --
0C/1M/0m/2n; doc-only review, no rev pin module; merged
at `db1d7d6e5` onto `wave1/integration` ahead of the
`a4483279b` tip this lane branched off). Closure rides
the corr pin `kernel/tests/r01a-host/src/
r_corr_w25_pidfd.rs`, this doc, and the append-only
`## Corrective addendum (corr-w25-pidfd)` at the END of
the review doc -- zero edits to the review doc's
findings, the lane's impl sidecar, and the lane
evidence.

The review's mechanism verdict was SOUND: the pidfd
door's wire marks all landed `ok=1` on the committed
carrier, the census machinery honest, the armed
stage_span fence covers the true demand. The defects
are one falsified provenance clause (M-1), one tracker
miscount already healed integrator-side (nn-1), one
provenance-chain gap already healed integrator-side
(nn-2), plus the disclosed impl-pin re-aim the review's
EXPECTED-RED note prescribed to ride with M-1.

## M-1 -- the union re-measure clause is falsified -- CLOSED

Heal commit `b8d9b4c17`'s `w25-timerfd+w25-pidfd` union
clause in `init/src/loader.rs` records "154 PT_LOAD
pages (122+21+11) + 16 stack + DDENV = demand 171,
band 3888..4059" as a real re-measure. It is not: the
committed union ELF (sha256
`d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e`,
identical at `e641cfbad` and `b8d9b4c17` tree-wise)
measures LOAD1 0x400000/0x7a000 = 122p, LOAD2
0x47a000/0xe4e0 = 15p, LOAD3 0x489000/0xa9c8 = 11p =
148 PT_LOAD, demand 165, required limit 4053. LOAD2's
recorded 21 read the vaddr-to-end span; the "+7 pages"
union growth is really +1 (LOAD1 121 -> 122). Direction
SAFE: 4053 <= 4059, +6 phantom headroom, no staging
denial -- which is why the review graded M not C.

Heal: a `SUPERSEDED (corr-w25-pidfd heal,
F-W25PF-REV-1)` append inside the same clause
mega-line. The falsified literals stay verbatim --
the frozen `r_audit_merge39::stage_span_chain_verified`
pin requires "154 PT_LOAD pages (122+21+11)" and
"demand 171" in the `[union_heal..fm1)` span, so
rewrite-in-place resolves as supersession-append, the
sanctioned form. COMMENT TEXT ONLY: `base:`/`limit:`/
SlotSpan armed literals byte-frozen; removing the
graft yields the removed line byte-identical (scope-
pinned).

## nn-1 -- TRACK-U `ver1idian` miscount -- CLOSED (integrator-side)

The `| w25-pidfd |` row recorded `:44346`; the
committed carrier wire holds the `ver1idian`
byte-mangle at `:44349` (impl sidecar
`kernel/logs/solo-integration/w25-pidfd.cmd.txt`
already correct). Healed integrator-side at
`51524dbfd` ahead of this lane -- the row is
byte-frozen here and re-derived in the corr pin:
carrier line 44349 contains `ver1idian`, and
`| w25-signalfd |` keeps its own `:44346` (the
m-AM39-2 wrong-row class is not re-introduced).

## nn-2 -- arm-cell provenance gap -- CLOSED (integrator-side + corr clause)

The loader-arm cells `5_402` lacked a `Re-aim
(w25-pidfd ...)` holds clause. The integrator union
heal added `Re-aim (integrator, union heals
w25-timerfd + w25-pidfd + rev-w25-pidfd F-nn-2)`;
this lane appends the prescribed corr clause `Re-aim
(w25-pidfd union): arm cell holds 5_260 at +0 loader
lines (union heal added no lines; live recount
confirms)` on all three cells, seated in era position
after the union-heals clause.

## Re-aim -- r_w25_pidfd::stage_span_reaimed

The pin's armed-literal needle was superseded twice:
4052 -> 4059 era heal -> 4096 at the radix-12
repartition `b1b2f4102` (band 3840..4096). Re-anchored
to `limit: 4096` with a heal comment noting the
doc-pinned 154/171 measure is F-1 corrected to
148/165. Nothing else in the pin touched.

## Scope + gates

Declared surfaces: `init/src/loader.rs` clause comment
graft, `kernel/tests/r01a-host/src/lib.rs` (arm clause
+ MODS/ROWS/END admits), `kernel/tests/r01a-host/src/
r_w25_pidfd.rs` (needle re-aim), `TRACK-U-
NATIVE-USERLAND.md` (+1 END row), the review doc
(append-only addendum), `.gitignore` negations, this
doc, the sidecar + evidence dir. ZERO
kernel/src/shared/libveridian/pm/vmm_smoke/tools/
bootloader/crates bytes.

Gates: paired `--lib pidfd` legs base-vs-head comm
diff + `bash tools/check-abi-freeze.sh` + `rustfmt
--edition 2021` own file + US-ASCII -- verbatim tails
+ EXPECTED-RED in `kernel/logs/solo-integration/
corr-w25-pidfd.cmd.txt`; PR base `wave1/integration`.
