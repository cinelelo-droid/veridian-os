# REVIEW: w18-starve-bound (hostile independent review)

Lane: `rev-w18-starve-bound` (branch `rev/w18-starve-bound`)
Subject: `feat/w18-starve-bound`, PR #240, merged at
`9efd6aeb0e59bceeb9151789a37687dc519f747b` (lane commits
`eb9bd7ed0` + `a829f7468` over base `bb51ff1de`)
Doc under review: `docs/tracku/W18_STARVE_BOUND.md`
Canonical log under review:
`kernel/logs/w18-starve-bound/carrier-release.host-smp1-m768.log`
Scope: read-only on production files and lane files; every claim
re-derived independently from source and the committed artifacts.
Reviewed at merge tip `9efd6aeb0`.

Verdict: **REVISE** -- 0 critical / 0 major / 4 minor / 0 notes.

The lane's substantive claims all re-derive SOUND: the artifact-drift
root cause is airtight (proven two independent ways below, and the
partial-machinery hypothesis is excluded), the merged-truth
"never-starve" invariant holds for its exception-reflect scope, the
canonical carrier census is verbatim-accurate, the probe is fully
reverted, the lane touched zero production bytes, and all 7 lane pins
are green at tip. The deep-audit's F-DA-1 counterexample does NOT
falsify the lane's invariant -- the invariant is correctly scoped to
exception reflects, which never enter the tail the F-DA-1 trace
starves. The four (m) findings are all against the *boundary text*:
two verbatim census literals disagree with the committed artifacts
(F-1), the residual refuse-class enumeration is false on the same
merged truth (F-2), the residual boundary never discloses F-DA-1's
proven unbounded tail starvation for admitted >=32 commits (F-3), and
the closing evidence narrative misreads the demote print's `exc=`
field (F-4).

## Verified claims (independent re-derivation)

### C-1 Artifact-drift root cause -- SOUND (two independent proofs)

*Proof by ancestry.* `git merge-base --is-ancestor
794f2801922de47380743374f45b978e901fa943
e23461e68a62783791328a59b23f1847fe45d459` exits 1 -- the
w17-clean-reboot tip does NOT contain the w17-inject-starvation fix
`794f28019` (15:07:19Z), though the tip itself is later (17:09:26Z).
The w17-clean-reboot canonical was produced by a kernel whose door
refused every occupied slot shape -- exactly the observed storm.

*Proof by census void.* The committed log
`kernel/logs/w17-clean-reboot/carrier-release.host-smp1-m768.log`
(sha256 `df5d6becf414c2b4...`, 39,719 lines) contains ZERO machinery
lines: `w16 inject defer` x0, `w16 defer` x0, `w17 demote` x0,
`w17 tail` x0, `W17_PEND_*` x0, `w17 starve drop` x0, `age=3` x0
(the only `[HYP]` census prints are `w16 del` x64 -- a pre-w17
delivery print -- plus `vmcs guest`/`selected backend`/`w7 entry`
boot chatter). On merged truth those prints are unconditional
`serial_println!`s -- a parked `staged>=32` head either re-parks with
census or demotes at age 33; a pre-fix binary emits neither because
it has no such code.

*The storm itself, verbatim*: `interrupt inject slot occupied` x512
contiguous (:33476..:39693), closing
`w17r starve bound: 512 refused injects rip=0xffffffff822ac270 vec=14`
at :39694, `w4 run done: exits=5090` at :39696, `w16 done:
pf_exits=517` at :39712.

*Partial-machinery hypothesis excluded.* The brief asked whether the
binary could have carried part of the fix (a probe-flagged build).
No: `794f28019` is a single commit whose kernel diff touches only
`kernel/src/vm.rs` + `kernel/src/cap/space.rs` and adds BOTH
`inject_demotable` and `inject_pending_demotable` -- the door-side
admit and the staged-slot demote ship atomically. Any build with the
demote arm present would have turned each of the 512 vec=14 commits
into a demote+admit (and printed `w17 demote`); the log instead
records 512 plain refuses and zero demote prints. A hypothetical
partial build is an uncommitted hybrid of a single-commit fix --
no committed state explains the log. Artifact drift stands.

### C-2 Merged-truth "never-starve" mechanism -- SOUND for its scope

Re-walked at tip in `kernel/src/cap/space.rs` (L11382-11416),
`kernel/src/vm.rs` (L1440, L1479-1496, L1507-1600, L1624-1716),
`kernel/src/arch/x86_64/vmxrun.rs` (L141, L301-396, L429-435,
L498-553, L559-561, L578-591, L596-656, L676-690, L793-804,
L854-865):

1. *Door admit, both latch levels.* The door pre-pass computes
   `occupied = (pending.is_some() && !pending_demotable) ||
   latched.any(inject_occupied && !inject_demotable(vector))` and
   returns `InjectOccupied` on it. `inject_pending_demotable`
   (vm.rs:1440) is `matches!(pending_vector, Some(pv) if vector < 32
   && pv >= 32)`; `inject_demotable` (vm.rs:1479-1496) gates
   `vector < 32` then `matches!(staged_inject, Some(v) if v >= 32)`
   on ModelOnly + Vmx, `Svm => false` (no tail). So a `vector<32`
   commit is admitted past a `staged>=32` occupant AND past a
   `pending>=32` latch -- both demote paths verified.
2. *Commit-side demote, both arms identical.* Each
   `inject_interrupt_vcpu` arm runs `if vector < 32 && staged >= 32
   { ... }`: tail dedupe (`w17 tail dup`), else `push((staged,
   staged_inject_code.take()))` -> on overflow `w17 demote drop`,
   else `w17 demote vec={:#x} exc={:#x}` with args `(staged,
   vector)` (vm.rs:1565, :1681); then `staged_inject = None`, the
   unchanged occupied check, the tail supersede scan removing a
   queued copy of the committing vector, and
   `staged_inject = Some(vector); staged_inject_code = code;
   staged_inject_age = 0`.
3. *Park bound.* `W17_STAGED_INJECT_MAX_PARK: u32 = 32`
   (vmxrun.rs:141). The repark arm (L596-656) ages
   `if deferred_vector == staged_slot { staged_inject_age.saturating_add(1) } else { 1 }`;
   `age <= 32` re-parks verbatim (`(*vcpu).staged_inject =
   deferred_vector; staged_inject_age = age;` + `reported_exception`
   restore); past the bound the head dedupes/drops/demotes to the
   tail and every bound-exit arm resets `staged_inject_age = 0`.
   Same-vector parks are therefore hard-bounded at 33; a
   different-vector park restarts at age 1 -- the bound is on the
   *slot occupancy*, per the deep-audit's own phrasing.
4. *Pending + priority.* The consume head is `staged.or(pending)`
   (a `pv<32` latch is unreachable past the door, so the pending
   take can't starve behind staging), and the priority swap
   (L374-382) promotes a `<32` tail head ahead of a `>=32` staged
   head. Exception heads select `ty=3` (L429-435) and the `ty == 3`
   arm injects unconditionally (L584-591) -- no defer path.
   Union-conflict survival verified: `0b0111`+IF deliverable gate
   (L498), NMI defer (L578-580), park channel (L559-561), both
   entry-fail relatches (L793-804, L854-865).

*Boundedness of the remaining <32 refuse.* A `vector<32` commit CAN
still refuse against a `staged<32` head (exc-behind-exc / behind a
staged NMI -- the doc's own piece-2 case) or a `pv<32` latch. Those
heads are non-demotable but bounded: each arm `ty=3` and injects on
the next eligible consume, and every consume frees the slot, so a
<32 head lives at most until its next delivery -- recurring free
windows arrive every ~34 pass slots worst-case (32 park bound + the
demote transitions). No indefinite <32 starvation; verified.

### C-3 F-DA-1 adjudication -- invariant SURVIVES; boundary text overclaims

The brief flagged the deep-audit's F-DA-1
(`kernel/logs/deep-interrupt-audit/DEEP-AUDIT-INTERRUPT-DELIVERY.md`
L133-163; pin `defect_da1_older_tail_cannot_starve_behind_new_commits`
still expected-red on this tree) as a live objection to the lane's
"never indefinite" claim. Adjudication:

*The lane's invariant is scoped correctly.* Its claim is that a
mandatory exception reflect can never starve. F-DA-1 starves a
*tail element* -- an already-admitted `>=32` commit queued behind
fresh commits (T=[A=0x30]; door(B=0x31) admitted while the head is
empty; consume delivers B; repeat -- the door never inspects T and
promotion only fires when consume finds `head=None`). Exceptions
never enter that tail: the only tail producers are the door demote
(`staged>=32` only -- a `<32` head is never demoted), the repark
demote/dedupe (`>=32` heads), pend-queued `pv` (`pv<32` unreachable
past the door), requeue of deferred `ty=0` heads (`>=32` by type
selection), and NMI defer (vector 2 -- a `<32` shape, but NMI is not
an exception reflect and its path is the dedicated defer channel).
A `<32` reflect head also never *waits behind* the tail -- the door
ignores T, and the priority swap promotes `<32` T[0] ahead of a
`>=32` staged head, never behind one. F-DA-1 is a property of the
`>=32` tail channel; the lane's scoped claim -- "exception reflects
never starve" -- is not refuted by it.

*Where the doc overclaims* is the residual boundary it then draws
(F-2/F-3 below): having correctly scoped the invariant, the text
presents the single door-refuse class as the complete residual and
says asyncs "must wait" -- silent on the proven, reachable, unbounded
starvation an admitted `>=32` commit can suffer once tail-queued.
The verdict survives; the boundary text does not.

### C-4 Lane carrier log + probe revert -- SOUND

Canonical `carrier-release.host-smp1-m768.log`: sha256
`71311ec6fffb3b7ada83ca6829b222b51c82b65426c1e8752e5ceeef7d39943a`,
71,260 lines, zero `w18 occ` probe lines (instrumentation reverted
before commit). Independent census, all verbatim:

- `w16 inj v=0xe` x32 / `w16 ref v=0xe` x0 -- every vec=14 reflect
  committed, none refused;
- `w17r starve bound` x0 -- the bound never fires on merged truth;
- `interrupt inject slot occupied` x1 at :26931, immediately after
  `w16intx fire pin=2` at :26930;
- `[HYP] w17 demote vec=0xec exc=0xe` x2 (:25341, :25952), each
  followed by `w17 tail dup vec=0xec` (:25345, :25956);
- `[HYP] w17 demote vec=0xec age=33` x4 (:26396, :26562, :26728,
  :26894) -- the park bound cycling the survivor;
- `[HYP] w16 inject defer vec=0xec window=true` x8
  (:26228..:26270);
- closing census :71237 `w4 run done: exits=12291
  guest_bytes=1577`, :71252 `kernel_hi=1 user_exits=68
  init_exits=68`, :71253 `w16 done: pf_exits=32`, :71255 `w16intx
  done: ... defer=1 ...`.

Probe log `carrier-release.host-smp1-m768.probe.log` (34,576 lines,
sha256 `362b6f2d3f778544...`): the two occupancy lines at
:26930-26931 read `w18 occ vec=0x30 pend=None` and `w18 occ vcpu
staged=Some(236) age=6 code=None taillen=0 tail0=None rexc=None` --
an async vector 0x30 refused behind parked `staged=0xec` at `age=6`,
no pending latch, tail empty. A legit refuse shape; census matches
the lane's claim.

### C-5 Zero production bytes + pin hygiene -- SOUND

`git diff --name-only` across the recorded merge pair
(`9efd6aeb0^1 = 11f4f700c71..` -> `9efd6aeb0`) lists only:
`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
`docs/tracku/W18_STARVE_BOUND.md`, the two lane logs + cmd file,
the sidecar, `kernel/tests/r01a-host/src/lib.rs` (x3 admits) and
`r_w18_starve_bound.rs`. Zero `kernel/src/`/`shared/`/`tools/`/
`vmm_smoke/` bytes. The `w18 occ` probe print appears in no
production source. Lane's 7 pins run green at tip (7/7). TRACK-U
row, lib.rs x3, `.gitignore` negation, sidecar all present.

## Findings

### F-W18SB-REV-1 (m): stale verbatim census literals disagree with the committed artifacts

The doc says the pre-fix census void was checked "across 84k+ lines"
(doc L39) -- the w17-clean-reboot canonical is 39,719 lines; the
lane's own sidecar says 39,719 correctly, so the doc is internally
inconsistent. The `84,141`-line figure belongs to the
w17-inject-starvation log -- the stale figure transposed a sibling
artifact's size. The same "84k+ lines" wording was propagated into
the lib.rs END comment for `r_w18_starve_bound`.

The doc (L132), sidecar, TRACK-U row and merge-commit message all
cite the pre-fix run ending at `exits=5095`; the committed log's
`w4 run done` reads `exits=5090` (:39696). The sibling review
already established the true figure
(`defect_m_w17cr_rev2_tracker_row_stale_figures`); this lane
re-propagated the stale value into a new doc, a new sidecar, a new
TRACK-U row, and a merge commit message.

Neither stale figure changes the verdict -- but a verification lane
whose entire method is re-derivation cannot ship census literals
that fail re-grep against the artifacts it cites.

### F-W18SB-REV-2 (m): "the only refuse class left is >=32-over->=32" is a false enumeration

Doc L79 (and sidecar L64-65, TRACK-U row) claims the occupied
pre-pass leaves exactly one refuse class. The formula it just
verified says otherwise: `occupied` is true for EVERY occupied
shape except `vector<32`-over-`staged>=32` and
`vector<32`-over-`pending>=32`. The real residual refuse classes on
merged truth are: `<32` over `staged<32` (exception behind a staged
exception/NMI -- the doc's own piece-2 names vec=14 refuses behind
a staged NMI), `>=32` over `staged<32` (async behind a parked
exception/NMI), `>=32` over `staged>=32` (the class the doc names),
plus the pending-latch shapes (`any` over `pv<32`; `<32`/`>=32`
over `pv>=32` only when the vector rule fails). vm.rs's own
`inject_demotable` doc comment names them: "an async commit, an
exception behind an exception or NMI ... still refuses visibly".
The enumeration is off by several classes and is contradicted by
the doc's own mechanism text two sections earlier.

### F-W18SB-REV-3 (m): the residual boundary never discloses the proven F-DA-1 tail starvation

C-3 established the lane's invariant survives F-DA-1 because it is
exception-scoped. But the residual section still presents ">=32
commits may wait" as a *transient* cost -- the complete boundary is
door-refuse plus bounded waiting. F-DA-1 is a proven reachable
trace (audit doc L133-163) in which an admitted `>=32` commit
starves *indefinitely* in `staged_inject_tail` behind fresh
commits, because the door never inspects T and `T[0]` promotion
only fires when consume finds `head=None`. "Asyncs must wait" is
literally true but understates the proven case: some asyncs wait
forever, on this exact merged truth, by the audit's own pinned
counterexample. A hostile-verification doc that quotes "never
indefinite" for the exception class must bound the async class
honestly -- at minimum naming F-DA-1 and the tail channel. The pin
`defect_da1_older_tail_cannot_starve_behind_new_commits` remains
expected-red on this tree; the lane's residual text reads as if it
were green.

### F-W18SB-REV-4 (m): the closing narrative misreads `w17 demote vec=0xec exc=0xe`

Doc L100-102: "a vec=14 reflect commit demoted the parked 0xec head
through the door-side arm, carrying the exception code into the
tail". The print's `exc=` field is the *committing vector* -- the
source (vm.rs:1565/1681) prints `(staged, vector)`, so `exc=0xe` is
vector 14, not an error code. And nothing about the *exception*
rides into the tail: the pushed element is `(staged,
staged_inject_code.take())` (vm.rs:1549/1665) -- the demoted head's
own code slot, `None` for an ext-int 0xec. The committing
exception's code is written to `staged_inject_code` of the NEW
staged head (`staged_inject = Some(vector); staged_inject_code =
code`), the opposite destination. The sentence conflates field,
payload, and destination in the lane's central closing evidence.

## Deliverables

- This doc:
  `kernel/logs/rev-w18-starve-bound/REVIEW-W18-STARVE-BOUND.md`
- Pins: `kernel/tests/r01a-host/src/r_rev_w18_starve_bound.rs` --
  green re-derivation pins (provenance by ancestry + census void,
  merged-truth mechanism incl. F-DA-1 scoping, canonical + probe
  censuses, zero-production-byte diff over the recorded merge
  pair), four expected-red `defect_m_w18sb_rev*` pins binding the
  corrected states for F-1..F-4, and `review_bookkeeping`.
- `lib.rs` x3 admits: sorted MODS `r_rev_w18_starve_bound`, sorted
  ROWS `| w18-starve-bound-rev |`, END `pub mod` decl + comment.
- TRACK-U END row `| w18-starve-bound-rev |` +
  `kernel/logs/solo-integration/rev-w18-starve-bound.cmd.txt` +
  `.gitignore` negation `!kernel/logs/rev-w18-starve-bound/**/*.log`.

Expected-red classification (defect pins assert the CORRECT state):
all four `defect_*` pins red at review time, green when a corr lane
repairs the doc/sidecar/TRACK-U/lib.rs wording. Verbatim gate tails
and the base/HEAD failure-list diff are in the sidecar.

## Corrective addendum (corr-w18-starve-bound)

All four findings are addressed on `corr/w18-starve-bound`
(branched off the integration tip carrying this review's merge).
Finding text above is unchanged; each row names where the
correction landed.

| id | status | closure |
| --- | --- | --- |
| F-W18SB-REV-1 | CLOSED | every propagation surface now reads the committed artifacts: the doc's census-void span is the artifact's own 39,719 lines (the stale figure transposed the sibling w17-inject-starvation log's size), the lib.rs `r_w18_starve_bound` END comment likewise, and the pre-fix `w4 run done` reads `exits=5090` (:39696) in the doc, the lane sidecar, and the `| w18-starve-bound |` TRACK-U row -- each edit marked `corr (w18-starve-bound):`; the merge-commit message's stale figure stands as history. |
| F-W18SB-REV-2 | CLOSED | the residual-boundary paragraph now enumerates every class the occupied pre-pass rejects: vector<32 over staged<32 (the doc's own NMI case), >=32 over staged<32, >=32 over staged>=32, the non-demotable pending-latch shapes, and SVM `V_IRQ` -- matching vm.rs's own `inject_demotable` comment; the sidecar's refuse lines and the TRACK-U row carry the same complete list. |
| F-W18SB-REV-3 | CLOSED | the residual boundary now names the deep-audit's proven F-DA-1 trace (audit doc L133-163; `defect_da1_older_tail_cannot_starve_behind_new_commits`, still expected-red on this tree): an admitted >=32 commit can starve indefinitely inside `staged_inject_tail` because the door never inspects T and promotion only fires on `head=None` -- "asyncs must wait" is now bounded at the door and disclosed unbounded in the tail channel. |
| F-W18SB-REV-4 | CLOSED | the closing narrative now reads `exc=` as the committing vector (the print's args are `(staged, vector)`, so `exc=0xe` is vector 14); the tail element carries the demoted head's own `staged_inject_code` (`None` for the ext-int 0xec), and the committing exception's code rides the new staged head's `staged_inject_code` -- corrected in the doc and the sidecar. |

Defect pins: `defect_m_w18sb_rev1_stale_verbatim_figures`,
`defect_m_w18sb_rev2_refuse_enumeration_incomplete`,
`defect_m_w18sb_rev3_tail_starve_residual_unscoped`, and
`defect_m_w18sb_rev4_demote_exc_field_misread` assert the
corrected state and flip green on this branch with zero edits to
`r_rev_w18_starve_bound.rs`. The impl lane's own stale literals
(in `r_w18_starve_bound.rs` doc comments) are re-aimed in place
with `Re-aim (corr-w18-starve-bound)` tags; sibling
census/TRACK-U literal drift stays integrator-owned expected-red,
classified in the corr sidecar.
