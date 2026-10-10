# REV_CORR_LD2_BOOTINFO -- hostile re-verification of corr-w25-ld2-bootinfo (PR #834)

Lane: `rev-corr-ld2-bootinfo` (record-only). Reviewed merge
`3a11400e50c3f230cb0fd0c81769eb7773034727` onto `wave1-integration`:
a union graft `1615a85c6af51cb2c9838b55daa437579543cb4c` (parents
`c5fe9808c337bd91ebff2143c46a495c89c3c0b6` integration = the
audit-w25-sched merge, `8d72771f9927a046c93b80eadf8ad6c78a82f607`
corr lane tip; merge-base `c5fe9808c` -- the lane had already fused
the integration tip at `03f844899`) followed by the single-parent
integrator heal `3a11400e5` (the disclosed re-aim wave + ledger
flips). Subject: the corr lane's heals of F-LD2-1 (m -- the
initramfs phys window mapped into init's user vspace had no
provenance/ownership check: `honest_len` bounded arithmetic only,
so a BootInfo-declared phys range overlapping the PMM free pool or
kernel-resident frames installed `PRESENT|USER|NO_EXECUTE` into the
SystemManager vspace) and F-LD2-3 (m -- both spawn call boundaries
trusted BootInfo initramfs geometry: `.expect`/`panic!` on
`phys + DIRECT_MAP_OFFSET` and `from_raw_parts(base, size)` with
`size` unvalidated). Reviewed at merged tip `4128429c8` from lane
base `4128429c8` -- ten first-parent commits land between the
reviewed merge and the review tip: corr-w25-io-irte `284215d31`
(PR #835), corr-w25-io-amd `b24960be1` (PR #836) + integrator
follow-up `2b5683557`, corr-w25-sched-switch-reap `518bbb28e`
(PR #837), corr-w25-sched-affinity-wake `5dcf9b86f` (PR #838) +
integrator heals `2fcdfc209`, integrator heals `799ba63ef` (on the
rev-corr-io-amd merge, PR #839 wave), rev-corr-io-irte `a83fd6f65`
(PR #842), rev-corr-sched-switch-reap `35b7432bd` + integrator
heals `4128429c8` (PR #843). Corr doc
`docs/tracku/CORR_W25_LD2_BOOTINFO.md`. Review pin
`r_rev_corr_ld2_bootinfo`; sidecar
`kernel/logs/solo-integration/rev-corr-ld2-bootinfo.cmd.txt`;
evidence `kernel/logs/rev-corr-ld2-bootinfo/`.

## VERDICT: SOUND -- 0c/0M/0m/2n

Both claimed heals re-derive clean and are new in-window. The union
is a real two-parent merge; its first-parent->merge kernel/src
delta is exactly the disclosed heal pair (`loader/mod.rs` +88 net,
`main.rs` +49 net -> `kernel/src` dir_loc 174,805 -> 174,942), and
the lane-tip->merge kernel/src delta is EMPTY -- the lane had
already fused the tip, the union grafted it verbatim, and the
single-parent integrator heal `3a11400e5` touched zero production
bytes (kernel/tests pin re-aims + the AUDIT_FINDINGS flips only).
Union junctions drop zero content lines on .gitignore and TRACK-U;
the `^(<{7}|>{7}|\|{7})` marker scan is empty across every file the
window touched. Two (n) findings are minted on the merged records
-- the heal commit's re-aim substitution corrupted re-aim chain
comments across ~31 pin files (F-LD2B-REV-1), and the corr lane's
sidecar is a zero-byte placeholder (F-LD2B-REV-2); both
comment/records-only, armed red until repaired.

### F-LD2-1 -- re-derived REAL

`kernel/src/loader/mod.rs:127-175` at the merge carries
`pub fn declared_ramdisk_window_base(decl_start: u64, decl_size: u64, win_start: u64, win_len: u64) -> Option<u64>`
with every claimed leg: `decl_size == 0 || win_len == 0` ->
`None`; `win_start.checked_add(win_len)?` / `decl_start.checked_add(decl_size)?` /
`(decl_size + PAGE_SIZE - 1) / PAGE_SIZE * PAGE_SIZE` page-rounding
via `checked_add(PAGE_SIZE - 1)? / PAGE_SIZE * PAGE_SIZE * PAGE_SIZE`;
claimed window inside the declared page span
(`win_start < decl_start || win_end > decl_end` -> `None`);
union-coverage over `boot.reserved_ranges[..n]` with
`n = (boot.reserved_count as usize).min(boot.reserved_ranges.len())`
and `(highest_end - decl_start) / PAGE_SIZE * PAGE_SIZE` needing all
`decl_pages` claimed else `None`; declared kernel-image-span
disjoint (`decl_start < kend && boot.kernel_phys_start < decl_end`
-> `None`); `PMM.lock().free_list_overlaps(decl_start, decl_len)`
-> `None`; base returned as
`win_start.checked_add(DIRECT_MAP_OFFSET)`.

`free_list_overlaps` is a real pre-existing PMM primitive
(`kernel/src/mm/pmm.rs` at merge-base), and every `boot.` field the
gate consults is a real `BootInfo` member (`reserved_count`,
`reserved_ranges: [(u64, u64); 24]`, `kernel_phys_start`,
`kernel_size`, `initramfs_start/size: Option<u64>` -- all present
in `shared/src/boot_info.rs` at merge-base; `initramfs_*` are the
lane's own `03f844899`-era additions, in-tree before the merge).

`honest_len` (:208-239) keeps `(1u64 << 52)` as the arithmetic leg
inside its closure -- `phys_start % PAGE_SIZE != 0`, `len == 0`,
`phys_end <= (1u64 << 52) && va_end <= window_top` -- and now
additionally requires
`declared_ramdisk_window_base(decl_start, decl_size, phys_start, len).is_some()`
inside the same closure, before the
`PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE`
install in `install_user_ramdisk`.

### F-LD2-3 -- re-derived REAL

Both spawn legs in `kernel/src/main.rs` at the merge bind BootInfo
geometry before any direct-map slice: `let initrd_len = usize::
try_from(initrd_size).ok()?` (CM) / `usize::try_from(*initrd_size).ok()`
(legacy) usize-converts the declared size; `end.checked_sub(start)`
+ `end <= u64::MAX - mm::address::DIRECT_MAP_OFFSET` bounds the
arithmetic leg; then
`initrd_len.and_then(|len| loader::declared_ramdisk_window_base(start, len))`
supplies the base. The CM leg's
`.expect("[CM] initramfs physical address overflow")` and the legacy
leg's `panic!("[KERN] initrd physical address overflow with direct
map offset")` are gone tree-wide at the merge (present at base):
a refused window parses as the empty archive
(`[CM] rejected reason=cm-manifest-missing`) or skips the spawn
(`[KERN] WARNING: initrd phys window refused (untrusted geometry).
System will idle.` + early return). Both surviving
`core::slice::from_raw_parts` calls span provenance-gated windows
only (CM `base as *const u8, size`, legacy `base, initrd_size`).

### defect pins and armed surfaces

`r_audit_loader2.rs` is byte-identical merge-base<->merge -- the
defect asserts never moved; the flips ride real source literals.
`defect_ld2_1` finds `PMM` + `reserved` inside its 2500-char
`honest_len` window; `defect_ld2_3` finds all three pre-heal
literals absent. `defect_ld2_2` (no `MIN_USER_VA` in elf.rs),
`defect_ld2_4` (install-refused arm still drops `Err(set)`),
`defect_ld2_5` (ustar name-field-only compare) stay armed per the
sibling-lane contract (corr-w25-ld2-residues in flight).

### Integrator disclosures -- all verified

- `AUDIT_FINDINGS.md`: F-LD2-1/F-LD2-3 rows end `| MERGED |` with
  `| corr-w25-ld2-bootinfo |` assignee at the merge; `| OPEN |` at
  lane tip. The heal commit's ledger minus lines are exactly those
  two rows -- nothing else removed.
- `docs/tracku/reviews/w25-audit-loader.md`: byte-frozen at merge,
  byte-prefix of the base doc + the lane's addendum;
  `| id | status | closure |` intact with `| F-LD2-1 | CLOSED |` /
  `| F-LD2-3 | CLOSED |`. Both sched addenda
  (corr-w25-sched-switch-reap + corr-w25-sched-affinity-wake) each
  appear exactly once with their header tables and CLOSED rows at
  the review tip -- the affinity-wake-era unions duplicated/dropped
  nothing (the earlier identical-header regression was repaired).
- `TRACK-U-NATIVE-USERLAND.md`: `| corr-w25-ld2-bootinfo |` END row
  present at merge.
- `r_corr_w25_ld2_bootinfo.rs`: integrator re-aim tags present
  (`Re-aim (corr-w25-ld2-bootinfo union merge)`, `1_248` / `1_462`
  / `174_942` cells) -- literal cells since superseded by later
  merges per the live-census contract; the chain comments verify.
- `docs/ring0/R0_14_TCB_STATEMENT.md`: loader cell re-aim
  `1_230 -> 1_278`, unsafe `10 -> 12`, total `174,805 -> 174,942`
  / `830 -> 832` all `Re-aim (corr-w25-ld2-bootinfo)`-tagged at the
  merge.
- Census at merge re-derived from blobs: TRACK-U rows 1_248, lib.rs
  `pub mod ` decls 1_462, `fn defect_` sites 1_569, kernel/src
  dir_loc 174_942 (nl 174_941), u31 recipe (250 files, 174_941 nl,
  836 unsafe, 171 asm!), loader/ 1_278, arch/ 21_661 -- every
  disclosed number recounts exact.

### Finding F-LD2B-REV-1 (n, OPEN)

The heal commit `3a11400e5`'s `dir_loc` re-aim substitution
re-matched the old literal `174_805` *inside comments* -- including
inside its own just-inserted output -- corrupting the re-aim chain
across 31 pin files with two defect shapes:

- Nested self-referential new entries (31 files):
  `174_942 /* Re-aim (merge-corr-w25-ld2-bootinfo): 174_942 /* Re-aim
  (merge-corr-w25-ld2-bootinfo): 174_805 -> 174_942 */ -> 174_942 */`.
- Falsified historical `merge-corr-w25-vcpu-lifecycle-order` deltas
  (24 files): `174_754 -> 174_942 /* Re-aim (merge-corr-w25-ld2-
  bootinfo): 174_805 -> 174_942 */ (+51 lifecycle heals ...)` -- the
  +51 attribution only lands 174_805, so the historical entry now
  asserts a delta that never happened; plus one
  `173_954 -> 174_942` in `r_corr_w25_vcpu_lifecycle_order.rs` (+851
  lands 174_805).

Comment-only, zero functional content: the live literal 174,942
recounts exact at the merge (assert `dir_loc, 174_942` is true);
the corrupted comments persist verbatim inside successor re-aims at
review tip. Recorded OPEN / fix lane pending; defect pin
`defect_n_ld2brev1_reaim_chain_corrupted` armed red until a
corrective repairs the chain comments.

### Finding F-LD2B-REV-2 (n, OPEN)

The corr lane's gate sidecar
`kernel/logs/solo-integration/corr-ld2-bootinfo.cmd.txt` is a
zero-byte blob (`e69de29`) at the merge -- committed by the lane's
`99fcf5d98` records commit and never filled anywhere in history --
and still zero-byte at the review tip. Sibling corr sidecars carry
2.5-5.3 KB at their merges; the lane's real gate evidence lives
under `kernel/logs/corr-w25-ld2-bootinfo/` (10 files), so the
defect is confined to the .cmd.txt record itself. Recorded OPEN /
fix lane pending; defect pin
`defect_n_ld2brev2_corr_sidecar_zero_byte` armed red until a
corrective writes the sidecar content.

### Ambient reds (frozen-literal drift, not findings)

Armed `defect_ld2_2/4/5` reds expected by contract. Pin-point
census classes in `r_audit_loader`, `r_audit_loader2`,
`r_audit_sched`, `r_audit_iommu` show live-census drift introduced
by successor merges post-review (the integrator re-aim class --
each stale literal traced to a later PR's wave, not this merge).
`defect_sched*` armed. Old-literal drift in `r_audit_*` siblings.
Pre-existing conflict-marker damage in
`docs/tracku/reviews/w25-fchmodat2.md:152-158` untouched.

## Gate receipts

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_corr_ld2_bootinfo` -- 12/14 green;
  `defect_n_ld2brev1_reaim_chain_corrupted` +
  `defect_n_ld2brev2_corr_sidecar_zero_byte` red as designed
  (armed).
- `bash tools/check-abi-freeze.sh` PASS (zero kernel/src bytes).
- `rustfmt --edition 2021` on the pin file only; US-ASCII on all
  authored records.
