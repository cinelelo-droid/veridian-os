# AUDIT_MERGE_35 -- first-parent merge-fidelity audit over `728154184..4fc4e7a4d`

Lane `audit/merge-35` (PR base `wave1/integration`) -- the
merge-fidelity audit of the integrator window since
audit-merge-34's own landing `728154184`. Bound = `c25745865`
(the commit right after that landing on the adoption path);
audited tip `4fc4e7a4d`. The bound merge landed off-spine on
the side union chain and was adopted via `2125d81f6`'s P2 edge
(reversed-orientation self-union). The non-merge spine gap
commit `1d72441ab` (rev-w25-syslog-kmsg hostile review, REVISE
0c/0M/1m/2n) is documented + censused, not re-audited.

Window contents: sixty-one commits, twenty-seven merges --
five integrator landings (`c25745865` ext-vcpu-init impl,
premium ext lane -- fused impl+re-proof, ABI row 94 via the
section-8/13 additive amendment; `36c8ac12e` rev-w25-sysv-msq
+ the integrator's F-W25MSQ-REV-2 heal inside the merge on
r_corr_w25_posix_mq; `2125d81f6` rev-w25-syslog-kmsg
self-union + three merge-authored 4042 -> 4043 stage_span
re-aims on the lane's pin/sidecar/evidence; `df6378989`
corr-w25-sysv-sem -- first corr leg carrying a production
byte, w25-sysvsem-init.c emit-after-check reorder, with the
disclosed HEAD-verified 4042/4042 resolution on contested
r_corr_w25_posix_mq; `4fc4e7a4d` corr-w25-sysv-msq) plus
twenty-two ext-vcpu-init lane-side preserve-fusions tabled
under that lane's row.

Verdict: **0c/0M/1m/4n** -- every contested junction file a
true multiset union, zero file drops, zero
resolve-to-one-side, zero dropped added lines either
direction, zero committed conflict markers at tip; the
committed per-merge report is `docs/audits/AUDIT-MERGE-35.md`
(census table, contested-file verification, findings); this
doc is the lane summary.

## Result

- Five landings verified: one containment (`c25745865`, base
  == P1, tree byte-identical to P2 over 539 files), four
  union landings covering 13 contested files (.gitignore /
  TRACK-U / lib.rs at every union + r_corr_w25_posix_mq at
  `df6378989`) -- every union EXACT multiset except the two
  disclosed sites (the df6378989 HEAD-verified resolution
  and the 4fc4e7a4d dup-row artifact).
- TRACK-U `| `-rows 873 -> 879 (+5 lane rows + the m-AM35-1
  dup); `pub mod` decls 1,091 -> 1,096 (+5); every lane
  exactly one END row + one decl + sorted MODS insert; ROWS
  sorted except corr-sysv-msq's disclosed pair-adjacent
  admit (n-AM35-3).
- stage_span chain chronological, live `limit: 4043`
  singleton demand 155 (138 PT_LOAD 113+14+11 + 16 stack +
  DDENV, band 3888..4043); lib.rs arm `=> 5_260` == live.
- Defect-pin classes verified: the integrator heals are
  green-or-honestly-residual (`corr_rev2_stale_needle_not_live`
  residual-red on its discharged 4042 tracker vs am32's 4039
  needle -- n-AM35-4); the corr-sysv-sem 28-red prediction
  self-heals at merge except the honest ordering re-anchor;
  sibling pin edits by corr-sysv-sem are all sanctioned
  live-literal re-aims preserving semantics.
- Paired suite (bound detached vs committed tip): base
  10469p/725f, head 10516p/742f; sorted comm = 5 healed /
  22 new, every new red classified (1 own expected-red
  defect_m_am35_1, 8 successor-scope pins red only inside
  this lane's window -- self-heal at merge, 3 m-AM35-1 dup
  victims, 4 discharged re-anchors, 4 unlanded-fix defect
  pins, 2 self-purity).

## Findings

- **m-AM35-1 (m, integrator-owned, live):** `| w25-sysv-msq |`
  TRACK-U dup-union survival at `4fc4e7a4d` -- stale row
  (:1268, echo-off :44359 claim) beside the corr-corrected
  row (:1269, printk-mute :43187); falsifies three
  first-match readers at tip. `defect_m_am35_1` pins the
  healed singleton state (expected-red).
- **n-AM35-1 (integrator-owned):** corr MODS interleave
  r_corr_w25_sysv_sem < r_corr_w25_sysv_msq (ASCII msq < sem).
- **n-AM35-2 (lane-owned, ext-vcpu-init):** .gitignore carries
  only the `*.log` negation, no `*.txt` pair, while 174 .txt
  files are committed under the evidence dir; sidecar files
  its own gate format (`PASS`/`PAIRED:`) without the
  `test result`/`VERDICT` tail.
- **n-AM35-3 (lane-owned, corr-w25-sysv-msq):** ROWS admit
  pair-adjacent after `| w25-sysv-msq-rev |`, disclosed.
- **n-AM35-4 (integrator-owned):** df6378989 mixed-side pair
  (4042-tracker + 4039-needle adopted together) leaves
  corr_rev2 honestly residual-red -- discharged re-anchor.

Waived inherited: four pre-window TRACK-U dup labels,
`| w25-signalfd |` ROWS dup, rev-lane pair-adjacent
placement, sanctioned supersession re-aims, the wider
discharged re-anchor cohort.

## Own admits

Pin `kernel/tests/r01a-host/src/r_audit_merge35.rs` (10
tests; `defect_m_am35_1` expected-red, all others green);
`pub mod r_audit_merge35;` at lib.rs END + sorted MODS
insert + sorted ROWS insert; TRACK-U +1 END row
`| audit-merge-35 |` chronological; sidecar
`kernel/logs/solo-integration/audit-merge-35.cmd.txt`;
evidence `kernel/logs/audit-merge-35/` (suite logs + sorted
FAILED lists) with `.gitignore` +2 negations. Zero
production bytes authored -- delta is the pin, the two
docs, the ledger row, three lib.rs admit lines, two
.gitignore negations, and the logs.

## Gates (verbatim)

```
cd /tmp && RUST_MIN_STACK=16777216 \
  R01A_HOST_REPO_ROOT=<wt> \
  cargo test --manifest-path \
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
```
paired base-vs-HEAD (tails + comm in the sidecar);
`bash tools/check-abi-freeze.sh`; `cargo fmt --check` on own
file; US-ASCII on every authored file.
