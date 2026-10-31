# AUDIT-MERGE-33 -- lane-fidelity audit of `a16e9c434..80d2768a0`

**Lane:** `audit/w25-merge-33` | **Window:** `a16e9c434..80d2768a0`
on `wave1/integration` (the integrator window since audit-merge-32's
landing at `f2615a919` + the gap heal chain ending at `a16e9c434`;
the two gap merges `0776ed580` feat/w25-tcp-listen + `f2615a919`
rev/audit-merge-32 between audit-32's audited tip `d826473ef` and
this window's base are documented, not re-audited) | **Verdict:
0c/0M/3m/0n**

## Method

Every merge commit in the window was independently verified as a
union resolution: for each merge `M` with parents `(P1, P2)` and
merge-base `B`, every file changed by either side against `B` was
classified by blob hash (`git ls-tree` per side per path; missing
paths classify ABSENT, never blob-faked): sides-agree, adopt-P1,
adopt-P2, reverted-to-base, or true 3-way. Containment landings
(base == P1 or result tree byte-identical to P2) short-circuit
clean. True 3-way files were re-derived as multiset unions of the
two sides' line deltas over the base (`Counter(B) - dels(P1) -
dels(P2) + adds(P1) + adds(P2)` vs `Counter(result)`); surviving
lines must all trace to a side's add or a base survivor, and dropped
lines must trace to a side's delete. Both-sides' TRACK-U admits must
each appear post-merge; END appends must be chronological by landing
order; MODS/ROWS admits sorted; decls deduplicated; every junction
file marker-free. Census and recount literals (`init/src/loader.rs`
stage_span band, the `"init/src/loader.rs" =>` census arm, the 24
pinned file cells, TRACK-U/decl censuses) were re-counted live at
the window tip. The census-prefix collision sweep enumerated all
216 TRACK-U label prefix pairs at tip (feat/rev/corr triples +
historical labels) plus the persona census-mark namespace.
Expected-red enumeration uses the sorted FAILED-name diff between
paired base (`a16e9c434`) and tip host-suite runs -- never totals.

## Merge census

Fifty merge commits in the window: thirty-seven first-parent spine
landings and thirteen lane-side fusions reachable inside the landed
lanes' ancestry. Eight non-merge spine commits are janitorial
heals or lane-authored landing+heal singles, documented under
Heals. Two gap merges sit between audit-32's audited tip and the
window base: `0776ed580` (feat/w25-tcp-listen landing -- authored
the same marker-orphan + dup-row class healed in-gap by
`5cf5f491d`/`1e0ea236a`, and `03d6a56a6` re-aimed the loader arm)
and `f2615a919` (rev/audit-merge-32 landing, P2-contains-P1).

| sha | subject | orientation | union verdict |
|-----|---------|-------------|---------------|
| `63ca659c1` | Merge remote-tracking branch 'origin/rev/w25-tcp-listen' into wave1/integration | integration (P1 `a16e9c434`, P2 `621067dd1`; base `a16e9c434` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `97ff5fcc3` | Merge origin/wave1-integration into feat/w25-signal-delivery | lane-side fusion (P1 `c1d3de534` lane tip, P2 `a16e9c434` window base; base `d826473ef`) | union-complete modulo sanctioned lane re-aims (TRACK-U row + doc + loader `stage_span` re-aim block + sidecar + own pin narration all carry `Re-aim (w25-signal-delivery)`/union provenance) |
| `f731bb039` | Merge remote-tracking branch 'origin/feat/w25-signal-delivery' into wave1/integration | integration (P1 `63ca659c1`, P2 `d741ea623`; base `63ca659c1` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `d741ea623` | Merge origin/wave1-integration into feat/w25-signal-delivery (rev-w25-tcp-listen window) | lane-side fusion (P1 `97ff5fcc3`, P2 `63ca659c1`; base `a16e9c434`) | union-complete modulo sanctioned sidecar re-derivation (38-line sidecar delta re-measured on the fused tree) |
| `3615b1612` | Merge remote-tracking branch 'origin/corr/w25-tcp-listen' into wave1/integration | integration (P1 `f731bb039`, P2 `a64dc324b`; base `63ca659c1`) | union-complete |
| `de260a897` | Merge remote-tracking branch 'origin/rev/w25-signal-delivery' into wave1/integration | integration (P1 `3615b1612`, P2 `ab0e1e5ff`; base `f731bb039`) | union-complete |
| `b202c7d21` | Merge remote-tracking branch 'origin/feat/w25-fork-exec' into wave1/integration | integration (P1 `de260a897`, P2 `772576788`; base `3615b1612`) | union-complete |
| `077ec7088` | Merge remote-tracking branch 'origin/feat/w25-udp-datagram' into wave1/integration | integration (P1 `b202c7d21`, P2 `4ed8327e3`; base `a16e9c434`) | union-complete modulo sanctioned union re-aims (loader `limit: 4024` -> `4025` demand-137 re-measure + census arm `5_166` -> `5_173`, both `Re-aim`-marked) |
| `f2ac8435a` | Merge remote-tracking branch 'origin/wave1/integration' into corr/w25-signal-delivery | lane-side fusion (P1 `cec641c26` lane tip, P2 `077ec7088` spine; base `de260a897`) | union-complete |
| `1ba79679b` | Merge remote-tracking branch 'origin/corr/w25-signal-delivery' into wave1/integration | integration (P1 `077ec7088`, P2 `f2ac8435a`; base `077ec7088` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `22d761b78` | Merge remote-tracking branch 'origin/rev/w25-udp-datagram' into wave1/integration | integration (P1 `f0a51649e`, P2 `a5689edc0`; base `077ec7088`) | union-complete |
| `1940d880f` | Merge remote-tracking branch 'origin/wave1/integration' into rev/w25-fork-exec | lane-side fusion (P1 `13674306c` lane tip, P2 `22d761b78` spine; base `b202c7d21`) | union-complete modulo sanctioned self-pin re-aims (`r_rev_w25_fork_exec` stage/literal needles re-anchored to derived emit pieces) |
| `38b43822b` | Merge remote-tracking branch 'origin/rev/w25-fork-exec' into wave1/integration | integration (P1 `22d761b78`, P2 `1940d880f`; base `22d761b78` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `072651219` | Merge remote-tracking branch 'origin/corr/w25-fork-exec' into wave1/integration | integration (P1 `38b43822b`, P2 `a3dea2e00`; base `38b43822b` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `a2d6a852d` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-mount-fs | lane-side fusion (P1 `9fa35faaf` lane tip, P2 `493ad8ef1` spine; base `f0a51649e`) | union-complete |
| `ab34c4e5a` | Merge remote-tracking branch 'origin/feat/w25-mount-fs' into wave1/integration | integration (P1 `493ad8ef1`, P2 `a2d6a852d`; base `493ad8ef1` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `0145bbc33` | Merge remote-tracking branch 'origin/feat/w25-fileio-persist' into wave1/integration | integration (P1 `d2bac3491`, P2 `272e6923a`; base `5ed91b5c8`) | union-complete modulo sanctioned union re-aims (loader `limit` + census arm `5_183` -> `5_194` `Re-aim`-marked; `r_audit_merge24`/`r_audit_merge32`/`r_corr_w25_fd_notify` pin literals integrator-re-aimed) |
| `f24404072` | Merge feat/w25-mmap-fault onto wave1/integration | integration (P1 `0145bbc33`, P2 `2b52e1879`; base `493ad8ef1`) | union-complete modulo sanctioned union re-aims (loader band + arm `Re-aim`-marked) |
| `d7777a35a` | Merge rev/w25-mount-fs onto wave1/integration | integration (P1 `35c5a61cc`, P2 `b2758040d`; base `d2bac3491`) | union-complete |
| `2382535c6` | Merge rev/w25-fileio-persist onto wave1/integration + FEATURED stage_span heal | integration (P1 `d7777a35a`, P2 `269e21327`; base `0145bbc33`) | union-complete modulo sanctioned FEATURED union re-measure (`limit` + arm `Re-aim`-marked; `r_audit_merge32` literals re-aimed) |
| `4fffa2ca8` | corr-w25-udp-datagram: merge union onto w25-mount-fs+fileio+mmap | lane-side fusion (P1 `de5a8f8f2` lane tip, P2 `35c5a61cc` spine; base `22d761b78`) | union-complete modulo sanctioned corr-lane re-derivations (TRACK-U row + `CORR_W25_UDP_DATAGRAM.md` + sidecar + `r_rev_w25_udp_datagram` pin literals -- all carry `Re-aim`/re-derived marks) |
| `00df5a24f` | corr-w25-udp-datagram: merge union onto rev-w25-mount-fs | lane-side fusion (P1 `015f97d9d`, P2 `d7777a35a`; base `35c5a61cc`) | union-complete |
| `566cc7f79` | corr-w25-udp-datagram: merge union onto rev-w25-fileio-persist heal | lane-side fusion (P1 `00df5a24f`, P2 `2382535c6`; base `d7777a35a`) | union-complete modulo sanctioned union re-aims (loader `limit` re-measure marked) |
| `954d1eba4` | Merge remote-tracking branch 'origin/corr/w25-udp-datagram' into wave1/integration | integration (P1 `2382535c6`, P2 `566cc7f79`; base `2382535c6` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `b102a3349` | Merge remote-tracking branch 'origin/rev/w25-mmap-fault' into wave1/integration | integration (P1 `1fa3fa2b9`, P2 `b59fc9cb2`; base `1fa3fa2b9` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `62bea4dad` | Merge corr/w25-fileio-persist onto wave1/integration | integration (P1 `b102a3349`, P2 `50922ec1e`; base `2382535c6`) | union-complete |
| `735da525b` | Merge corr/w25-mount-fs onto wave1/integration | integration (P1 `62bea4dad`, P2 `a848a8d8c`; base `d7777a35a`) | union-complete |
| `e2dd6ab29` | Merge remote-tracking branch 'origin/wave1/integration' into corr/w25-mmap-fault | lane-side fusion (P1 `b38a76714` lane tip, P2 `735da525b`; base `b102a3349`) | union-complete |
| `eb86f8ab9` | Merge remote-tracking branch 'origin/corr/w25-mmap-fault' into wave1/integration | integration (P1 `735da525b`, P2 `e2dd6ab29`; base `735da525b` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `859d6fa8c` | w25-unix-socket: merge union onto corr-w25-mount-fs tip | lane-side fusion (P1 `c3d2ef190` lane tip, P2 `735da525b`; base `1fa3fa2b9`) | union-complete (bookkeeping unions x3 gitignore/TRACK-U/lib.rs END decls; stage_span band held 4029 -- lane's own demand-141 re-aim; linux_leg w25ux arms untouched) |
| `9c6c83a1c` | w25-unix-socket: merge union onto corr-w25-mmap-fault tip | lane-side fusion (P1 `859d6fa8c`, P2 `eb86f8ab9`; base `735da525b`) | union-complete (TRACK-U row + lib.rs END decl unions; band held) |
| `1751b6438` | Merge remote-tracking branch 'origin/feat/w25-unix-socket' into wave1/integration | integration (P1 `eb86f8ab9`, P2 `234ff9e71`; base `eb86f8ab9` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `3cd7bd761` | merge: w25-fd-notify onto wave1/integration (+ heals) | integration (P1 `f1f5cf8ad`, P2 `7f3ddec1e`; base `735da525b`) | union-complete modulo sanctioned union re-aims (loader `limit: 4029` -> `4030` FEATURED demand-142 + arm `5_218` -> `5_225` + pin literal re-aims, all `Re-aim`-marked) |
| `24dd6804f` | merge: rev-w25-unix-socket onto wave1/integration | integration (P1 `3cd7bd761`, P2 `5dd9a4cd4`; base `f1f5cf8ad`) | union-complete |
| `c1956558f` | Merge remote-tracking branch 'origin/corr/w25-unix-socket' into wave1/integration | integration (P1 `24dd6804f`, P2 `dcad0317f`; base `24dd6804f` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `1ca319e96` | merge: rev-w25-fd-notify onto wave1/integration | integration (P1 `c1956558f`, P2 `b3cdad5af`; base `3cd7bd761`) | union-complete |
| `278cb16ad` | Merge remote-tracking branch 'origin/corr/w25-fd-notify' into wave1/integration | integration (P1 `1ca319e96`, P2 `04f02eb66`; base `1ca319e96` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `07be3ab5a` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-fifo-pipe | lane-side fusion (P1 `2e5f17560` lane tip, P2 `9a5f0d61d` spine; base `1ca319e96`) | union-EXCESS **authored m-AM33-1**: orphaned diff3 base-marker `||||||| 1ca319e96` + verbatim replay of TRACK-U rows :989-1226 (232 rows) appended as a second copy; also authored the lane's own sanctioned `Re-aim`-marked union re-measure (loader `4031` -> `4032` demand 144, pin/sidecar re-derivations) |
| `9a5f0d61d` | merge: w25-pthread onto wave1/integration (+ heals) | integration (P1 `1e79969eb`, P2 `fc6efa04f`; base `eb86f8ab9`) | union-DEFICIENT **authored m-AM33-3**: init/src/loader.rs resolved adopt-P1 wholesale, dropping P2's `Re-aim (w25-pthread)` provenance block + the `limit: 4029` -> `4031` re-aim (the lane's green pin went red); healed in-window by `d0d93906c` |
| `1e79969eb` | merge: w25-file-mmap onto wave1/integration (+ heals) | integration (P1 `278cb16ad`, P2 `1ba843add`; base `62bea4dad`) | union-complete modulo sanctioned union re-aims (loader `4030` -> `4031` FEATURED demand-143 + arm `5_225` -> `5_238` + fd-notify pin literal re-aims, all `Re-aim`-marked) |
| `83c74d96a` | merge: w25-epoll onto wave1/integration (+ heals) | integration (P1 `d0d93906c`, P2 `8b93c31ec`; base `278cb16ad`) | union-complete modulo sanctioned union re-aims (loader `4031` -> `4032` FEATURED demand-144 + arm `5_246` -> `5_259` + pin literal re-aims, all `Re-aim`-marked) |
| `15ca3c5e3` | Merge remote-tracking branch 'origin/wave1/integration' into feat/w25-fifo-pipe | lane-side fusion #2 (P1 `07be3ab5a`, P2 `83c74d96a`; base `9a5f0d61d`) | union-complete modulo sanctioned re-measure (own TRACK-U row re-derived demand 144 -> 145 + loader `4032` -> `4033` + pin/sidecar literals; the m-AM33-1 replay block carried through untouched) |
| `9c95ccac8` | Merge remote-tracking branch 'origin/feat/w25-fifo-pipe' into wave1/integration | integration (P1 `83c74d96a`, P2 `15ca3c5e3`; base `83c74d96a` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) -- propagates the m-AM33-1 replay to the spine |
| `6eaf389cf` | Merge remote-tracking branch 'origin/rev/w25-file-mmap' into wave1/integration | integration (P1 `528b8c25d`, P2 `ce42f8801`; base `528b8c25d` == P1) | union-complete (P2-contains-P1; result tree byte-identical to P2) |
| `1e5819442` | merge: rev-w25-pthread onto wave1/integration | integration (P1 `6eaf389cf`, P2 `3a197f64c`; base `9a5f0d61d`) | union-complete |
| `77a56281c` | merge: rev-w25-epoll onto wave1/integration | integration (P1 `1e5819442`, P2 `3d6c237d0`; base `528b8c25d`) | union-complete |
| `a75b429b9` | merge: rev-w25-fifo-pipe onto wave1/integration | integration (P1 `77a56281c`, P2 `245d0b7ba`; base `528b8c25d`) | union-complete |
| `93f257187` | merge: corr-w25-file-mmap onto wave1/integration | integration (P1 `a75b429b9`, P2 `cb4c1682f`; base `6eaf389cf`) | union-complete |
| `436673d2b` | merge: corr-w25-fifo-pipe onto wave1/integration | integration (P1 `93f257187`, P2 `9e3a1d1ea`; base `a75b429b9`) | union-complete |
| `80d2768a0` | merge: corr-w25-pthread onto wave1/integration | integration (P1 `436673d2b`, P2 `6fd72d93f`; base `1e5819442`) | union-EXCESS **authored m-AM33-2**: orphaned diff3 base-marker `||||||| 1e5819442` + four duplicated TRACK-U END rows (`| w25-file-mmap |` + `| w25-pthread |` each duplicated again -- tripled at tip) |

Landing mechanics: thirty-seven lanes carry dedicated integration
merges on the spine this window. Fourteen land by containment (base
== P1, result tree byte-identical to P2): `63ca659c1`, `f731bb039`,
`1ba79679b`, `38b43822b`, `072651219`, `ab34c4e5a`, `954d1eba4`,
`b102a3349`, `eb86f8ab9`, `1751b6438`, `c1956558f`, `278cb16ad`,
`9c95ccac8`, `6eaf389cf` -- in every case the lane fused the spine
first, so the landing adopted the lane tip wholesale. Twenty merges
are union-clean resolutions with zero contested-file deltas; the
remaining sixteen carry union deltas -- thirteen sanctioned re-aim
unions and the three charged defects.

## Per-merge union verification

All 50 merges re-derived per-file by blob-hash census (method
above). The 34 non-delta merges (14 containment + 20 union-clean)
are enumerated in the census table; the 16 union-delta merges are
detailed here:

- `077ec7088` (feat/w25-udp-datagram landing): loader `limit: 4024`
  -> `4025` union re-measure + arm `5_166` -> `5_173` fold -- both
  `Re-aim (merge w25-udp-datagram onto wave1/integration)` marked.
- `0145bbc33` (feat/w25-fileio-persist landing): loader band + arm
  `5_183` -> `5_194` re-aims; `r_audit_merge24`/`r_audit_merge32`/
  `r_corr_w25_fd_notify` pin literals integrator-re-aimed (each edit
  `Re-aim (integrator)` marked).
- `f24404072` (feat/w25-mmap-fault landing): loader band + arm
  re-aims (`Re-aim`-marked union re-measure demand 137).
- `2382535c6` (rev-w25-fileio-persist landing + FEATURED heal):
  `limit` FEATURED re-measure + arm re-aim + `r_audit_merge32`
  literal re-aims (`Re-aim (integrator)` marked).
- `3cd7bd761` (w25-fd-notify landing): `4030` demand-142 re-measure
  + arm + w25-fd-notify/w25-unix-socket pin literals re-aimed.
- `1e79969eb` (w25-file-mmap landing): `4031` demand-143 + arm
  `5_238` + fd-notify rev/corr pin literal re-aims.
- `83c74d96a` (w25-epoll landing): `4032` demand-144 + arm `5_259` +
  epoll/pthread/fd-notify pin literal re-aims.
- `15ca3c5e3` (feat/w25-fifo-pipe fusion #2): own TRACK-U row +
  doc + sidecar re-derived demand 144 -> 145; loader `4032` ->
  `4033` + pin literals; the inherited m-AM33-1 block untouched.
- `97ff5fcc3` + `d741ea623` (feat/w25-signal-delivery fusions):
  own row/doc/loader/sidecar/pin re-derivations on the fused tree
  (`Re-aim (w25-signal-delivery)` + union provenance).
- `1940d880f` (rev/w25-fork-exec fusion): own rev-pin stage-literal
  re-anchors + arm re-aim.
- `4fffa2ca8` + `566cc7f79` (corr/w25-udp-datagram fusions): corr
  doc + sidecar + `r_rev_w25_udp_datagram` literal re-derivations.
- `07be3ab5a` (feat/w25-fifo-pipe fusion #1): **defect m-AM33-1** --
  TRACK-U `||||||| 1ca319e96` orphan + 232-row block replay
  (wholesale second copy of :989-1226); the merge's legitimate
  union content (fifo row re-derived, loader `4032`, pin/sidecar)
  is also present and sanctioned -- the defect is the excess bytes.
- `9a5f0d61d` (w25-pthread landing): **defect m-AM33-3** -- loader
  resolved adopt-P1 wholesale (P2's `Re-aim (w25-pthread)`
  provenance + `4029 -> 4031` band dropped); lib.rs arm edit kept
  P1's `5_218` cell. Healed in-window by `d0d93906c`.
- `80d2768a0` (corr-w25-pthread landing): **defect m-AM33-2** --
  TRACK-U `||||||| 1e5819442` orphan + second copy of the
  `| w25-file-mmap |`/`| w25-pthread |` END rows appended after
  the real END region (tripled at tip).

## Cross-window checks

(a) **Dropped HEAD-side decls** -- none. Every window lane's
`pub mod r_*;` appears exactly once at tip (37 window decls +
`r_audit_merge33` on this branch), in first-parent landing order at
END; multiset unions line-set complete on lib.rs for all 50 merges;
per-decl-block comment tails intact.

(b) **Stale surviving impl-rows vs corr-edited theirs** -- none.
Every corr landing kept the corrected side; the two charged TRACK-U
excesses (m-AM33-1 replay, m-AM33-2 quad rows) are additive copies
of already-live rows, not variant rewrites. No frozen row was
rewritten this window.

(c) **Residual conflict markers / orphaned fragments** -- two live
in-window instances, both TRACK-U ledger mechanism defects:
m-AM33-1 (`||||||| 1ca319e96` at :1459, authored by `07be3ab5a`)
and m-AM33-2 (`||||||| 1e5819442` at :1463, authored by
`80d2768a0`). All other junction files marker-free at tip: zero
`|||||||`/`<<<<<<<`/`=======`/`>>>>>>>` line-starts in
`init/src/loader.rs`, lib.rs, `.gitignore`,
`vmm_smoke/src/linux_leg.rs`, `vmm_smoke/src/linux_leg/smp_entry.rs`,
`docs/ring0/ABI-FREEZE-1.0.md`. This is the m-AM32-1/`
0776ed580`-gap class recurring on the .md surface -- the wave's
union tooling keeps leaking the diff3 base marker into merged
TRACK-U output.

(d) **Dup `pub mod` decls** -- none (zero duplicate `pub mod`-leading
line text at tip; the sanctioned cfg-exclusive `iommu` pair differs
in line text).

(e) **TRACK-U label census** -- 809 `| `-rows at window base ->
1,082 at tip: +37 window lanes + 236 defect-surplus rows (232 from
the m-AM33-1 replay + 4 from the m-AM33-2 quad-dup). Dup labels at
tip: 242 = 8 pre-window inherited + 232 replayed + 2 tripled.
Accounting closes exactly.

(f) **Census/recount literal drift** -- honest at tip. Loader
stage_span band walked `limit: 4024` -> `4033` over the window
(demand 136 -> 145 FEATURED re-measures, nine union re-aims each
`Re-aim`-marked in the live provenance chain); `"init/src/loader.rs"
=> 5_260` arm == live recount (5,260 lines); all 24 pinned
file-census cells verified `wc -l`-exact at tip. Frozen-literal
chronic reds unchanged in class: prior audit lanes' census pins lag
by the +37/+236 in-window growth (each audit lane re-aims its own).

(g) **Census-prefix collision sweep** -- clean. 216 TRACK-U label
prefix pairs enumerated at tip (every label sharing a common stem
with a sibling); all systematic feat/rev/corr triples and
historical audit families, zero exploitable collisions (no two
distinct lanes emit a `| <label> |` row that another lane's pin
could misattribute). The one shared persona census-mark stem
`w25fp ` (w25-fileio-persist `w25fp done: img=`/`w25fp fed gen=`/
`w25fp-`dash marks vs w25-fifo-pipe `w25fp <stage>` space-form +
`w25fp done: ini=`) is disclosed + disambiguated inside
`r_w25_fifo_pipe.rs` itself (its own pin asserts the ordering and
the distinct done-line keys) -- non-exploitable by construction,
documented not charged.

## Heals

In-window spine heals (six janitorial + two lane-authored
landing+heal single-parent commits):

- `f0a51649e` -- `defect_n_w25sig_rev1` re-anchors re-aimed to the
  derived emit pieces (the hardcoded stage-field literals were the
  defect evidence itself; the corr derives the fields).
- `493ad8ef1` -- `defect_n_w25fx_rev{1,3}` re-anchors re-aimed the
  same way (bare-statement spellings move to checked call sites,
  semantics preserved).
- `a2d6a852d`'s P1-side: `d2bac3491` -- defect literal re-aims for
  the w25-mount-fs union (`defect_m_am32_1` band 4025 -> 4027,
  `defect_am24_2` loader recount 5_173 -> 5_183).
- `35c5a61cc` -- union w25-mmap-fault fused band 3888..4025
  (demand 137), loader arm 5_206, `defect_m_am32_1` +
  `defect_am24_2` re-aims.
- `f1f5cf8ad` + `1fa3fa2b9` -- single-parent landing+heal commits
  ("Merge ... + heals" / "Merge corr/..." subjects, one parent):
  the w25-unix-socket and corr-w25-udp-datagram landing content
  carried on spine commits.
- `d0d93906c` -- restores the `Re-aim (w25-pthread)` provenance
  block dropped by `9a5f0d61d`'s adopt-P1 resolution + re-aims the
  `r_w25_pthread` pin needle to the union literal (commit message
  discloses "Left unstaged at merge -- follow-up"). Discharges
  m-AM33-3 in-window.
- `528b8c25d` -- w25-fifo-pipe union literal post-merge re-aims
  (pin + arm literals to the merged-tree measure).

Gap heals (between `d826473ef` and the window base, documented not
charged): `5cf5f491d` removed the `||||||| 79976ee71` orphan +
dup `| w25-vcpu-inject |` row authored by `0776ed580` (the same
m-class this window's two TRACK-U defects repeat); `1e0ea236a`
dedup'd a second w25-vcpu-inject row variant; `03d6a56a6` re-aimed
the loader arm `5_127` -> `5_135`; `815d9d711` restored
n-AM32-2's honest admit predecessors (pin green at window base);
`3657873bc` re-aimed `defect_m_am32_1`'s literal 4022 -> 4024;
`a16e9c434` (the window base commit itself) healed the ee1cbf3a
ledger row + re-aimed 14 stale sanctioned-exception pins +
`defect_am24_2` literal 5_016 -> 5_135.

This lane authored zero heals.

## Findings

**m-AM33-1** -- `07be3ab5a` (feat/w25-fifo-pipe lane fusion #1)
authored an orphaned diff3 base-marker line `||||||| 1ca319e96`
plus a verbatim second copy of TRACK-U rows :989-1226 (232 rows,
`| w14-console-echo |` through `| w25-fd-notify-rev |`) appended
after the original block. The marker and replay both ride live at
tip (`:1459`, rows `:1227-1458`); every label inside the copied
block is duplicated (234 dup labels = 232 replay + 2 of the
m-AM33-2 surplus). The merged state is a corrupt ledger: no reader
breaks (it is a .md file), but label-unique census assumptions and
any `find(first)` consumer see the replayed copy first. Authored by
the merge resolution itself (neither parent carries the marker or
the second copy). Pinned `defect_m_am33_1_tracku_marker_replay`
asserting the healed state -- expected-red until integrator heal.

**m-AM33-2** -- `80d2768a0` (corr-w25-pthread landing) authored a
second orphaned base-marker `||||||| 1e5819442` (:1463) plus four
duplicated END rows: `| w25-file-mmap |` and `| w25-pthread |`
each copied again after their END-region rows (tripled at tip).
Same mechanism class as m-AM33-1 at smaller amplitude. Pinned
`defect_m_am33_2_tracku_marker_quad_rows` asserting the healed
state -- expected-red until integrator heal.

**m-AM33-3** -- `9a5f0d61d` (w25-pthread landing) resolved
init/src/loader.rs by adopt-P1 wholesale: the P2 lane's `Re-aim
(w25-pthread)` provenance block and its `limit: 4029` -> `4031`
band re-aim were discarded, and the lane's green
`stage_span_reaimed` pin went red on its stale `4029` needle.
Healed in-window by `d0d93906c` (self-documented follow-up):
provenance restored verbatim with the honest supersession note
("lane measure recorded verbatim, supersession not a defect") and
the pin re-aimed to the live union literal (`"limit: 4033"` at
tip). Pinned `defect_m_am33_3_pthread_union_reaim_dropped`
asserting the healed state -- GREEN at tip by design.

**defect_* ledger sanity** -- 659 `defect_*` fns in the tree at
tip. Base-suite red set: 39 `defect_*` failures at `a16e9c434`
(open rev findings + chronic classes). Every in-window rev lane's
defect pins are verbatim in file and red-by-design (66 pin names
enumerated across the 13 rev-lane pin files); the 12 landed corr
lanes discharge their frozen sets by real fixes + verbatim flips;
n-AM32-2 discharged in-gap by `815d9d711` (green at window base);
m-AM33-3 discharged in-window by `d0d93906c`; `defect_M_w25pt_rev1`
recorded cured-but-frozen-red by corr-w25-pthread (frozen
rev-domain literals superseded by `limit: 4033` -- disclosed in its
END decl comment).

**Waived / not charged:** the 8 pre-window TRACK-U label
duplications (inherited at base, documented by audit-21); the
`w25fp ` persona-mark stem share (disclosed + disambiguated by the
fifo lane's own pin -- see (g)); `f1f5cf8ad`/`1fa3fa2b9`
single-parent "Merge ... + heals" spine commits (landing content
carried without a merge node -- packing convention, union content
verified at their child merges); frozen census/arm literal drift in
prior lanes' pins (the sanctioned expected-red class each audit
lane re-aims at its own tip); abi-freeze `ee1cbf3a` chronic.

**Expected-red enumeration:** `defect_m_am33_1_*` +
`defect_m_am33_2_*` stay red until integrator-corrected;
`defect_m_am33_3` green at tip (in-window heal); all other own
pins green at tip. Paired host-suite runs (detached base at
`a16e9c434` vs this lane's tip): base 9,807 passed / 654 failed;
head 10,108 passed / 776 failed (clean-tree re-run, two runs
identical). Sorted FAILED-name diff: **1 healed**
(`r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes`),
**123 new-red -- all classified, zero unexplained**: 19
`window_lanes_admitted` + 48 frozen `ledger_row*`/sidecar/report
literals (this lane's admit + END row + sidecar reposition every
prior lane's frozen census) + 11 stage_span/arm supersessions +
31 corr/impl scope + hygiene + persona/bookkeeping drift + 10
in-window rev-lane `defect_*` (live at their landings) + 4
TRACK-U-replay consequences (`heal_m_am15_1`/`heal_m_am17_2`
dup-row dedups undone by the replay; `defect_am11_1`/
`defect_am30_1` residual-marker heals live again via m-AM33-1/2)
+ 2 own expected-red `defect_m_am33_1/2`. Raw lists live in
`kernel/logs/audit-merge-33/{base,head}-{suite,failed}.log` plus
`healed.log` / `new-red.log`; the sidecar
`kernel/logs/solo-integration/audit-merge-33.cmd.txt` carries the
verbatim `test result:` tails + the EXPECTED-RED list.
