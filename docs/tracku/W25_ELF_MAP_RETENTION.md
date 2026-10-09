# ELF failed-install data lifetime

Branch corr/w25-elf-map-retention starts at the clean combined base
6b037fe8: integration adaf5a7cf2902f9e80dc2bfc4bd1aa53b3e5117d and
published dependency head 30f08222072531c71e575110907c3cfa2b4d0a36.
Five integration conflicts are metadata unions; both parent admission
multisets and historical row comments are preserved. Core lifetime
sources and frozen surfaces are byte-identical to the published head.
Active cluster/total line cells are re-derived at the combined tree.

F-ELF-RET-1 (P2, fault-conditioned hardening): load_elf's new-page
map-error arm unconditionally frees its just-allocated frame. A failed
map can publish the leaf before its rollback, and a restored-away PTE
does not prove invalidation. The frame has not joined loaded_pages and
the restored tree cannot find it during later teardown. The complete
loader/VMM replay observes this premature free after scripted failed
invalidation. Known roottask and component callers create a fresh VSpace
before loading; this report does not establish a remotely running binder,
a user-reachable timeout exploit or a hardware cache event on that path.
The fix makes the consumer obey the existing map-error lifetime contract.

The loader now captures map_err and uses the shared, fail-closed
map_page_error_allows_frame_reclaim classifier before PMM free. Proven
safe walk/allocation failures still reclaim the data page. Uncertain,
shootdown and unknown error classes retain it; the existing conservative
classification also retains data after the mapper's first shootdown
fails even if its retry acknowledges rollback. No classification is
widened. Previously mapped prefixes and overlap-remap frames retain their
existing teardown ownership. The loader still returns None on refusal.

F-ELF-RET-2 (P3, diagnostic hardening): the old free attempt discarded a
PMM refusal with let _ =. The safe-free leg now logs a refused refund,
keeping the frame allocated and the same None result. The original map,
remap and allocation refusal messages remain present.

Only one production error block in kernel/src/loader/elf.rs changes,
with +8 lines. Original CRLF bytes are preserved throughout that file;
diff whitespace verification permits carriage returns at line endings,
while continuing to reject spaces/tabs at line ends. The load_elf
signature, file-copy/zeroing logic, parser and reserved-window gates,
mapping flags, cache-color argument and existing generic VMM bodies are
unchanged. No unsafe site, lock, queue or syscall is added. The ABI
manifest unchanged claim names conformance/abi-freeze-1.0.manifest.txt;
frozen dispatch bodies, wires and amendment records remain byte-identical.

The driver compiles the complete current ELF source, including its actual
flag/overlap/entry helpers. It copies actual loader, inventory, user-range
and component reserved-window constants. The only module alias supplies
the connected shared crate's copied constant. VMM install, journal,
rollback, translation and classifier bodies are current production text.
Aligned heap backing, allocator bookkeeping, serial collection and
scripted TLB outcomes are host adapters. Every allocation starts poisoned;
production table/data zeroing runs before bytes are observed. No physical
allocator implementation, full spawn/unwind, user-mode execution or
hardware TLB is executed by the replay. There is no hardware or boot claim.

Default replay baseline: 53 passed / 6 failed out of 59 common tests.
Five failures witness uncertain data returned to PMM; the sixth witnesses
the discarded safe-free error. Corrected default: 59 passed / 0 failed.
The component-manifest profile adds the actual component-stack reserved
band refusal: baseline 54 passed / 6 failed out of 60, corrected 60/0.
All 46 earlier stack lifetime/zeroing/cleanup cases remain in both profiles.
The 13 new common ELF cases cover whole-page slack/BSS zeroing and file
copy, allocator OOM, partial table OOM with ACK/timeout, initial and retry
shootdowns, prior-leaf restoration, refused free, second-page failure,
overlap permission upgrade, and malformed/reserved-window refusals.

Unproven pages have no recovery queue and stay reserved conservatively.
Retention does not tombstone an unrelated caller-owned VSpace. The
complete loader's None result and caller teardown behavior are unchanged.

The clean-base selected host run gives 90 passed / 3 failed. Two failures
are historical audit-pin/OPEN-ledger assertions already contradicted by
merged loader heals. The third is a live historical census assertion:
component fixes already move its 62-file scope from expected 19080 to
observed 19088. Their historical assertions are preserved. The related
heal_ld5 pin's former five-line unconditional-free window is re-aimed to
the complete classified error arm, keeping its honest-refusal and safe
refund assertions and requiring the classifier before free. This avoids
adding a failure solely because the strengthened error arm is longer.

The corrected selected host run gives 95 passed / 3 failed in 11.53s,
including all five new pins; the clean baseline gave 90/3 in 11.97s.
All 93 existing names retain their status. Two normalized failure
witnesses match exactly; the inherited census failure observes 19096
instead of 19088, precisely the new +8 ELF lines, while its expected
19080 remains unchanged. No new selected failure is added. Both receipts
and the machine-readable comparison are checked in.

Three generated-source negative controls all compile and fail with exit
101: forcing free on uncertain errors fails five lifetime cases; keeping
safe errors fails the safe-reclaim and refused-refund cases; discarding
the free-refusal diagnostic fails its explicit-report case. They leave
production files untouched and use the same bounded host backing.

Default kernel check, the eleven-package featured check, and featured
kernel release pass on nightly-2026-09-02 for x86_64-unknown-none (5.47s,
10.03s, 25.98s). The featured profile includes component-manifest,
bringup-self-tests, vspace-map-anon, both hypervisors and the topology/
PCI/IOMMU flags. Compiler warnings remain in the logs. Both replay
production-source hash sets match HEAD; unchanged-source receipts prove
the single-block boundary. Active loader lines are 1035 and tracked
kernel/src newline total is 168095 over the same 250 Rust files; the
pre-existing non-UTF8 test.rs is counted by bytes.

Validation logs live in kernel/logs/w25-elf-map-retention/ and the lane
sidecar. Committed content 94d4e87b passes the ABI gate: frozen surface
identical and regeneration provenance verified, with no manifest-touching
transition, amendment or rebake. Receipt-only updates preserve all tested
production and fixture bytes. The full ambient host suite is not rerun
or claimed green; no global failure count is
inferred. Integration pending; feature-branch publication only.
