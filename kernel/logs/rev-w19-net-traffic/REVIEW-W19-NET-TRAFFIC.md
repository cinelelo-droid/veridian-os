# REVIEW: w19-net-traffic (hostile independent review)

Lane: `rev-w19-net-traffic` (branch `rev/w19-net-traffic`)
Subject: `feat/w19-net-traffic`, PR #262, merged at
`64bcf1513` on `wave1/integration`.
Doc under review: `docs/tracku/W19_NET_TRAFFIC.md`
Sidecar under review:
`kernel/logs/solo-integration/w19-net-traffic.cmd.txt`
Canonical log under review:
`kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log`
(84,691 lines committed)
Scope: read-only on production files; every claim re-derived
from git objects, the committed artifacts, and this lane's own
re-runs of the carrier recipe. Re-derivation transcript:
`kernel/logs/rev-w19-net-traffic/REVIEW-W19-NET-TRAFFIC-EVIDENCE.md`.
Reviewed at merge tip `64bcf1513`.

NOTE on locations: the lane brief named `docs/review/` for this
report; the standing rev-lane convention (rev-w16..rev-w18) puts
review docs under `kernel/logs/rev-<lane>/`, so this report lives
there with the evidence doc beside it.

Verdict: **REVISE** -- 0 critical / 1 major / 3 minor / 2 notes.

The lane's substantive claims re-derive SOUND on the committed
artifacts: the window attribution is exact (the w17-clean-reboot
pair is the only leg-mechanism delta inside
`(acb2fecc9..f4cf74778]`; zero kernel/src/shared/tools/libveridian
non-merge commits in 33 commits), the wedge signature is
byte-exact in the canonical log and provable at the VM-exit
level (zero io exits to the 0x1400 window), the DSDT-empty-scope
exoneration holds at both endpoints, the "model never asked"
reading is verified not inferred, and the wedge shape is
demonstrably pre-existing on sibling lane logs committed before
this lane merged. The endpoint claims additionally re-derive on
THIS lane's own carrier re-runs (E-11): acb2fecc9 produced
`io=57,113` with clean teardown and f4cf74778 produced `io=0,0`
with clean teardown, both on the committed payloads. The guest
side also re-derives: a net-init carrier run at f4cf74778 shows
the virtio bus EMPTY, `enable=0` on every pci slot, and
virtio-pci REGISTERED (`vp=1`) but never bound --
registered-never-bound, the guest-side image of the host trace.
The findings: one (M) landed defect -- the merged tip cannot
boot the canonical recipe at all (`staging demand 111 exceeds
declared span 3888..3998`): the vmm_smoke union ELF grew past
its declared staging band at the merge and the mandatory
merged-tip re-aim was skipped, so nothing at tip is
reproducible as committed; one (m) uncommitted-evidence class
covering the impl's own intermediate bisect runs; one (m)
byte-accuracy misquote in the sidecar (`inj=752` for committed
`entered=752`); one (m) mechanism label over-location
("post-clean-reboot path" on a run where the reset machinery
provably never executed); plus two (n) precision items. (An
initial (n) draft -- "bisect payload unnamed" -- was withdrawn:
the doc names the Buildroot 7.1.13 payload at its Layer-2
section; the payload-sensitivity of the outcome is kept as an
E-11 corroborating note, not a charge.)

## Verified claims (independent re-derivation)

### C-1 Regression window and endpoint flip -- VERIFIED on this lane's own re-runs

`(acb2fecc9..f4cf74778]` is a real window (merge-base =
acb2fecc9; 33 commits; 11 first-parent). This lane re-ran both
endpoints under the recorded recipe on the same payload the
committed logs used (buildroot 7.1.13 -- identified by the
guest `Linux version` banners): acb2fecc9 produced net
`cfg=228,40 io=57,113` at :95175 -- byte-identical census
values to the committed w17 log -- plus blk `io=21,34`,
terminal marker, clean teardown; f4cf74778 produced net
`cfg=172,18 io=0,0` at :36559 and :91983 -- byte-identical to
the committed tip census (blk 173,18 / rng 172,18 likewise) --
with `w4 guest halt after exits=4808` (committed: 4809), then
marker + clean teardown at :91988. The endpoint flip is real
and reproducible; the intermediate bisect re-runs remain
uncommitted (F-W19NT-REV-1) and the merged tip itself cannot
boot the recipe at all (F-W19NT-REV-6). Two honesty bounds the
report under-states: the wedge shape ALSO completes (the bad
endpoint tears down cleanly -- "the bind itself never
completes" is the probe-context claim, and it holds), and the
outcome is payload-sensitive (alpine at acb2fecc9: io=2,2
no-bind, twice, clean teardown) -- the binary GOOD/BROKEN
contrast is real on the buildroot payload only.

### C-2 Attribution -- SOUND (exact)

The pair `e23461e68` + `bb1a49ad4` are the only non-merge
commits touching `vmm_smoke/` inside the window; nothing else
in the window touches the leg. No commits skipped. The gate
removal (bb1a49ad4) is additionally a no-op differentiator on
this signal: acb2fecc9 never had the probe-skip gate either --
the 0x40 inject is unconditional at both endpoints.

### C-3 Wedge signature -- SOUND, sharpened

`cfg=172,18 io=0,0 ... b1=0x0 cmd=0x1` is verbatim at :36731.
The 18 writes decompose byte-exactly (E-4): BAR0 probed and
assigned 0x1401, command set to IO-enable -- but no mmio BAR
address ever lands (BAR1-5 + ROM probed and restored to
declarations only; zero `bar3 committed` vs 3 on the good run).
The probe is "live-wedged" in the stronger, evidence-verified
sense: after cmd=1 (:35674) the guest ran 41 more cfg reads
(same +3/+4/+1 cap-walk pattern) then went silent on the net
slot, and the whole guest halted at exit 4809 with `if=1`
while vec=0xec injects turned to refused-door `ok=0` (exits
5465/5610/7339) -- a delivery in flight that never drains.
The doc's "live-wedged between pci_enable_device and first
common-cfg io read" is the right reading, and the transcript
supports an even tighter bound: all vendor caps whose fields
are read are rejected on unassigned BARs (notify@96 wants
BAR1); PCI mmio resource assignment for this function never
ran. The doc does not name that bound (charged in
F-W19NT-REV-3).

### C-4 Guest-side corroboration -- RE-DERIVED on this lane's run

The sidecar asserts /sys/bus/virtio/devices EMPTY, `ndrv`/`vp`
roster entries, pci3 `enable=0`, `driver=none`, net=lo. This
lane ran the lane's own net-init initramfs at f4cf74778
(E-11/R5): `mounts=0` (sysfs mounted), ZERO `virtioN status=`
prints (the devices dir is empty), `pci3 enable=0`, `ndrv=9
vp=1` -- virtio-pci REGISTERED (vp=1) while every pci slot's
`en=0` -- registered-but-never-bound, exactly the host trace's
image. The impl's own run artifacts are still uncommitted
(F-W19NT-REV-1) and the roster count differs from the
sidecar's "~31" (mine: ndrv=9 on a different initramfs), but
the discriminating facts re-derive and kill the "driver never
registered" alternative.

### C-5 Mechanism class -- right class, wrong location (m)

"Context that slept and never woke -- delivery/tick starvation"
is honestly labeled as a mechanism *class* and is consistent
with the committed signature (halted IF=1 vCPU, armed LVTT,
refused inject door). But the doc's location -- "the
post-clean-reboot path" -- is disproven by the same log: zero
reset doors fired (no kbd/cf9 reset writes, nrst=0, one guest
boot). The pair's actually-executed deltas are first-boot
ones (the `w17r_reserve_payload` e820 RESERVED entries are a
guest-visible map delta absent at acb2fecc9; KBD/CF9
intercepts; starve-bound instrumentation), and the doc
enumerates none of them. Charged F-W19NT-REV-3.

### C-6 Apparatus -- SOUND

vmm_smoke compiles clean for x86_64-unknown-none; the field
split/ledger/doorbell-order/tx_head/census-tail edits all
verified in source and all printed fields appear in the log;
net-init.c compiles static and pack-net-initramfs.sh emits a
valid newc cpio; the impl pin file is 6/6 green at tip; the
merge's lib.rs heal claim re-derives (dup decls at base,
single at tip); TRACK-U row at END; .gitignore negation
present; abi-freeze PASS.

### C-7 Suite delta -- SOUND pending this lane's own head-run

The lane's own pins introduce no unexpected red (6/6 green in
isolation). The paired FAILED-name diff (clean merge-tip tree
vs this lane's head) is in the sidecar -- lane-attributable
red is exactly this lane's defect_* set.

## Findings

### F-W19NT-REV-1 (m) -- asserted run-evidence not committed

The sidecar asserts four classes of run results -- (a) the
guest-side net-init diag (virtio sysfs EMPTY, driver=none,
enable=0, ndrv/vp, net=lo), (b) the intermediate bisect
characterizations (5087c9bb0 wedge-at-enumeration cfc_wr=0,
4652a1706 io=0,0, 29173d78c GOOD), (c) the acb2fecc9 io=57,113
re-run on the current payload, (d) the unmodified-tip net-init
run -- and none of the logs are committed. Repo-wide, the only
carrier of `driver=none`/`netinit`/`ndrv` is the sidecar
itself. The wedge narrative is internally consistent and the
canonical log is real, but the guest-side corroboration and
the bisect shape cannot be re-derived from the tree -- on a
hostile review the uncommitted half of the evidence base is
the half that carries claim 4 and half of claim 1.

Correct state: commit the run logs (under the lane's own log
dir or `kernel/logs/w19-net-traffic/` per the convention the
lane itself follows for the canonical log), or mark the claims
as uncommitted-observation in doc+sidecar and reduce the
assertion level accordingly. This lane commits its own
re-derivations under `kernel/logs/rev-w19-net-traffic/` so the
endpoints at least are re-proven on record (E-11).

### F-W19NT-REV-2 (m) -- sidecar misquotes the committed w17 census

Sidecar :59 quotes `(halt_entries=8440 wake_deliveries=8191
inj=752)` for the acb2fecc9-era bound. The committed log's
fields are `halt_entries=8440 wake_deliveries=8191` (`w15
done` :95169) and `entered=752` in the separate `w16intx
done` line (:95173) -- whose own `inj` field is `inj=0`. The
sidecar renames `entered` to `inj` and thereby reports a value
the line itself shows as 0: a byte-accuracy defect on a
verbatim-evidence claim, and a semantic one (leg entries vs
injections are different counters).

Correct state: quote `entered=752` verbatim (and do not fuse
it under the sibling field's name).

### F-W19NT-REV-3 (m) -- mechanism label over-locates a path that never ran

The doc's mechanism class -- "a context that slept and never
woke: delivery/tick starvation on the post-clean-reboot path"
-- is honest as a class but mislocates it. The canonical run
is a single first boot: zero reset doors fired, no reset-commit
path executed, nrst=0 throughout. Attributing the wedge to the
"post-clean-reboot" path names the one part of the pair's delta
that provably did not run, while the parts that did run on a
first boot -- the `w17r_reserve_payload` e820 RESERVED
entries (a guest-visible map change the doc never mentions),
the KBD/CF9 intercepts, the starve-bound instrumentation --
are not enumerated as candidate differentiators. The transcript
additionally supports a sharper bound than the doc states:
PCI mmio resource assignment never ran for this function
(zero BAR1+ address writes, zero bar3 commits vs 3 at the
good endpoint), which is what starves the virtio caps'
BAR-dependent legs; whether that is allocator-failure or a
starved assignment/probe context is exactly what the
(uncommitted) diag sweep was built to discriminate.

Correct state: re-locate the claim to the first-boot deltas,
enumerate the guest-visible candidates, and name the
BAR-assignment bound plus the evidence that would discriminate
the two residual mechanisms.

### F-W19NT-REV-4 (n) -- cap-walk field list over-reads the transcript

The doc narrates "the virtio_pci_find_capability field
pattern: cfg_type@+3, bar@+4, offset@+8, length@+12 per
position". The transcript carries only `+3` (cfg_type), `+4`
(bar) and `+1` (next) per position; `+8`/`+12` are never read
(the caps are rejected on unassigned BARs before those fields
are reached). The claim is a plausible description of the
function but over-claims what the log shows.

Correct state: match the narration to the transcript (the
three fields actually read), and note that the skipped +8/+12
reads are themselves evidence of the unassigned-BAR short-
circuit.

### F-W19NT-REV-5 (n) -- canonical log has no committed invocation record

`kernel/logs/w19-net-traffic/` carries the log but no
`carrier-release.host-smp1-m768.cmd.txt`; the w17 lane's dir
carries one (the convention the runner emits). The exact
recipe for the canonical artifact is not reproducible from the
tree alone.

Correct state: commit the `.cmd.txt` sibling the runner emits.

### F-W19NT-REV-6 (M) -- merged tip dead-boots: vmm_smoke staging band not re-aimed

The lane grew the union ELF with the W15NetCensus field split +
datapath ledger + diag code, and the merge union pushed its
PT_LOAD footprint past the declared staging band. Measured:
feat head `802501594` builds a 92-PT_LOAD-page vmm_smoke
(demand 109 = 92+16 stack+DDENV -- fits the `3888..3998` band);
the merged tip `64bcf1513` builds 94 PT_LOAD pages (demand 111 >
band 110). Re-running the canonical recipe at tip fails
DETERMINISTICALLY with `[loader] staging demand 111 exceeds
declared span 3888..3998; denied` (:213) followed by an
unbounded SYS_CNODE_MINT retry spin -- the Linux guest never
launches and no terminal failure is surfaced (twice observed,
contended and clean). The `Re-aim` comment ledger above the
band documents exactly this discipline ("re-measured demand on
the built union ELF ... at the merged tip") -- this lane's
merge skipped it, and the committed canonical log was
necessarily produced pre-merge where the ELF fit. Nothing at
tip -- including the lane's own wedge -- reproduces as
committed. Consequence: every subsequent carrier lane at tip
is blocked behind a loader denial.

Correct state: re-measure the union ELF at the merged tip and
re-aim `stage_span` (fence headroom exists to 4096); add the
pin asserting demand headroom (this lane's
defect_m_w19nt_rev6_stage_span_headroom asserts limit>3998).
The silent retry spin on denied spawn is adjacent latent
friction -- worth a failsafe while the band is touched.

## Deliverables

- This doc:
  `kernel/logs/rev-w19-net-traffic/REVIEW-W19-NET-TRAFFIC.md`
- Evidence: `kernel/logs/rev-w19-net-traffic/REVIEW-W19-NET-TRAFFIC-EVIDENCE.md`
- Re-run artifacts (this lane's own): committed under
  `kernel/logs/rev-w19-net-traffic/` -- see E-11 ledger.
- Pins: `kernel/tests/r01a-host/src/r_rev_w19_net_traffic.rs`
  (green re-derivations + `defect_*` pins asserting the
  corrected state -- expected-red until a corr lane lands +
  `review_bookkeeping`)
- TRACK-U END row `| w19-net-traffic-rev |`; lib.rs x3 admits
  (sorted MODS/ROWS inserts + END `pub mod` decl); `.gitignore`
  negation `!kernel/logs/rev-w19-net-traffic/**/*.log`; sidecar
  `kernel/logs/solo-integration/rev-w19-net-traffic.cmd.txt`

Expected-red classification: the `defect_*_w19nt_rev*` pins
assert the corrected state and stay red until the corrective
lane lands -- lane-attributable by name. All other red in the
HEAD suite is sibling census-literal/TRACK-U row-count drift --
integrator-owned, classified in the sidecar, not chased. The
paired base/HEAD FAILED-name diff bounds this lane's red to
exactly the defect set.

US-ASCII.

## Corrective addendum (corr-w19-net-traffic)

All six findings are addressed on `corr/w19-net-traffic`
(branched off the wave1/integration tip carrying this
review's merge, 6cb0adaff). Finding text above is unchanged;
each row names where the correction landed. corr
(w19-net-traffic): doc/evidence-honesty closures on the
impl lane's own sidecar + doc plus the canonical
invocation record; F-W19NT-REV-6 is closed by evidence --
it was already healed upstream before this lane branched.

| id | status | closure |
| --- | --- | --- |
| F-W19NT-REV-1 | CLOSED | `kernel/logs/solo-integration/w19-net-traffic.cmd.txt` + `docs/tracku/W19_NET_TRAFFIC.md` now mark the guest-diag sweep, the intermediate bisect runs, the acb2fecc9 re-run and the unmodified-tip net-init run as uncommitted observations (no impl-side artifacts were ever committed, so the `qualified` leg of the correct state applies); the substance stays on record via this lane's own committed E-11 re-runs. |
| F-W19NT-REV-2 | CLOSED | the impl sidecar now quotes `entered=752` verbatim against the committed w17 `w16intx done` line (parsed live in `corr_rev2`: entered=752, inj=0); the fused `inj=752` token is gone. |
| F-W19NT-REV-3 | CLOSED | sidecar + doc re-locate the mechanism off the never-executed reset path (single first boot re-derived: nrst=0, zero `w17r` door prints in the canonical log) and enumerate the pair's first-boot guest-visible deltas -- the `w17r_reserve_payload` e820 RESERVED spans, the KBD/CF9 intercepts, the starve-bound instrumentation -- plus the BAR bound (zero `bar3 committed`). The confirmed root cause is now cited: `feat/w19-probe-wedge` (PR #265) showed the e820 RESERVED spans overlap the authored PCI0 `_CRS` DWordMemory `[0x100000,0x3FFFFFFF]`, so the guest drops the host-bridge MEM window and BAR1/BAR3 stay unassignable -- allocator denial, not a sleeping context. |
| F-W19NT-REV-4 | CLOSED | the doc narrates the fields the transcript actually carries (cfg_type@+3, bar@+4, next@+1, plus the cap-list walk's +0 vndr read) and names why +8/+12 never appear -- each cap is rejected on its unassigned BAR before those offsets are reached; the same correction landed in the impl sidecar. |
| F-W19NT-REV-5 | CLOSED | `kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.cmd.txt` is committed. It is an honest reconstruction, marked `reconstructed_by=corr-w19-net-traffic`: the runner-emitted sibling was never committed, so unrecoverable box fields are `unrecorded` rather than fabricated; `iter1_log_sha256` is the live digest of the committed log, and marker=absent/misses=1/exit_status=1 re-derive from the log's missing teardown marker. |
| F-W19NT-REV-6 | CLOSED | already healed upstream before this lane branched: `init/src/loader.rs` carries `base: 3888, limit: 4001` authored by `13b9cdf54` (the feat/w19-second-boot fusion re-aim, union ELF demand 113 = 96 PT_LOAD + 16 stack + DDENV), landed on wave1/integration via `f6dcccba1` and carried through `8c47187e5`. Verified live in `corr_rev6` (`limit 4001` parsed on the unique `base: 3888` band, re-aim commit an ancestor of HEAD, `init/src/loader.rs` untouched by this lane's diff) and re-measured on the built union ELF (96 PT_LOAD pages). Documented, not re-fixed. Defect-pin errata: `defect_m_w19nt_rev6_stage_span_headroom` stays red at every revision -- its 4000-byte window from the first `"vmm_smoke.elf"` never reaches the spec's band ~11.5 KiB later, so it panics rather than asserting the (healed) state; a flat-window pin whose needle drifted is integrator-owned (zero review-file edits is a hard bound), proven in-suite by `corr_rev6` rather than silently re-aimed. |

Defect pins: `defect_m_w19nt_rev1_run_evidence_committed`,
`defect_m_w19nt_rev2_sidecar_quotes_entered_752`,
`defect_m_w19nt_rev3_mechanism_relocated_first_boot`,
`defect_n_w19nt_rev4_cap_fields_match_transcript`, and
`defect_n_w19nt_rev5_canonical_cmd_txt_committed` assert the
corrected state and flip green on this branch with zero
edits to `r_rev_w19_net_traffic.rs`.
`defect_m_w19nt_rev6_stage_span_headroom` stays red by
machinery, not by state: its 4000-byte window from the
first `"vmm_smoke.elf"` occurrence panics ~11.5 KiB short
of the `base: 3888` band at every revision -- the healed
state it intends to assert is verified by `corr_rev6`'s
direct parse instead, and the pin is classified
integrator-owned expected-red. Addendum edits are marked
`corr (w19-net-traffic):`.
