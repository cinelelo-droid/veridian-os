#!/usr/bin/env python3
"""V3D domain contract authoring tool.

Writes the five normative D3 contract tables, the decision seed and the
phase README from explicit per-domain row data.  At runtime it loads:

  * V3D/surfaces/V3D-SOURCE-INVENTORY.tsv  (blob8 authority ids)
  * V3C/SOURCE-SURFACE.json                (sanctioned L1 authority id set)
  * V3C/IGNORED-FIELDS.tsv                 (sanctioned L2 ignored-field ids)
  * V3C/D3-REQUIRED-SNAPSHOT-INTERFACE.tsv (verbatim adapter_operation strings)

and self-checks every cross-reference before writing.  Output is
deterministic and canonically sorted by primary key.
"""
from __future__ import annotations

import csv
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]                     # V3D
VS = ROOT.parent                                               # validation-sandbox
V3C = VS / "V3C"
CONTRACTS = ROOT / "contracts"

# ---------------------------------------------------------------- loading
inv = list(csv.DictReader(open(ROOT / "surfaces/V3D-SOURCE-INVENTORY.tsv"), delimiter="\t"))
BLOB8 = {r["file_path"].rsplit("/", 1)[1]: r["git_blob"][:8] for r in inv}
SURVEY = {k: f"V3D-SURVEY-{v}" for k, v in BLOB8.items()}

surface = json.loads((V3C / "SOURCE-SURFACE.json").read_text(encoding="utf-8"))
SANCTIONED_L1 = set()
for grp in ("entry_points", "supporting_source_facts", "l0_facts"):
    for e in surface[grp]:
        aid = e.get("authority_id")
        if aid:
            SANCTIONED_L1.add(aid)
IGN_L2 = set()
for r in csv.DictReader(open(V3C / "IGNORED-FIELDS.tsv"), delimiter="\t"):
    if r.get("authority_id"):
        IGN_L2.add(r["authority_id"])
D3C = {r["interface_id"]: r for r in csv.DictReader(open(V3C / "D3-REQUIRED-SNAPSHOT-INTERFACE.tsv"), delimiter="\t")}
assert sorted(D3C) == [f"D3-IF-{i:03d}" for i in range(1, 11)], sorted(D3C)

SECTIONS = ["processes", "contexts", "process_contexts", "context_epochs", "process_creds",
            "handles", "deliveries", "delegations", "namespace_bindings", "mount_topology",
            "namespace_topology", "framing_reserved", "excluded_volatile", "digest_framework"]

# ------------------------------------------------- SNAPSHOT-STATE-COMPONENTS
SSC_HEADER = ["component_id", "component_name", "source_file", "source_owner", "state_kind",
              "key_type", "value_type", "volatility_class", "lifecycle_behavior",
              "model_counterpart", "snapshot_section", "ordering_rule", "d3_interface",
              "deletion_event", "source_authority", "authority_level"]

def ssc(cid, name, file, owner, kind, key, value, vol, life, model, section, order, d3, dele, auth, level):
    return [cid, name, file, owner, kind, key, value, vol, life, model, section, order, d3, dele, auth, level]

SSC = [
    ssc("SSC-001", "VfsServer.process_namespaces", "src/server.rs", "VfsServer;ProcessNamespaceMap", "slot-table",
        "ProcessId", "(pid, namespace_id) binding slot", "durable",
        "pid binding persists until cleanup unbind; rebind overwrites the same slot atomically",
        "namespace_binding_set", "namespace_bindings", "ascending by bound pid", "D3-IF-001",
        "CLEANUP-NAMESPACE-UNBIND", "L1-DIRECT-001", "L1"),
    ssc("SSC-002", "VfsServer.process_contexts", "src/server.rs", "VfsServer", "btreemap",
        "ProcessId", "SecurityContextId binding", "durable",
        "pid to context binding persists until cleanup security unbind",
        "process_context_binding_map", "process_contexts", "ascending by pid", "D3-IF-008",
        "CLEANUP-SECURITY-UNBIND", "L1-HELPER-002", "L1"),
    ssc("SSC-003", "VfsServer.open_files", "src/server.rs", "VfsServer", "btreemap",
        "handle key", "OpenFileEntry {activation, driver handle, object reference}", "durable",
        "entry activation transitions Active / PendingDelivery / PendingMove until close removes it",
        "open_file_activation_map", "handles", "handles ascending within pid", "D3-IF-004",
        "CLOSE-ENTRY-REMOVAL", "L1-DIRECT-010", "L1"),
    ssc("SSC-004", "VfsServer.delivery_table", "src/server.rs", "VfsServer;HandleDeliveryTable", "btreemap",
        "HandleDeliveryId", "HandleDeliveryRecord {mode, state, source_terminal_ack, target_claim_ack, source_epoch, target_epoch, offer_request_id}", "durable",
        "receipt record exists from offer commit until terminal acknowledgement deletion or cleanup deletion",
        "delivery_receipt_map", "deliveries", "ascending by HandleDeliveryId", "D3-IF-005",
        "ACK-DELETE;CLEANUP-TERMINAL-RECEIPTS;CANCEL-COMMIT-DELETE", "L1-DIRECT-023", "L1"),
    ssc("SSC-005", "VfsServer.delegation_table", "src/server.rs", "VfsServer", "btreemap",
        "delegation key", "rights delegation entry", "durable",
        "delegation exists from offer allocation until cancel removes it or cleanup revokes it",
        "delegation_accounting_map", "delegations", "ascending by delegation key", "D3-IF-002",
        "CANCEL-DELIVERY-REMOVE;CLEANUP-REVOKE-DELEGATIONS", "L1-DIRECT-014", "L1"),
    ssc("SSC-006", "VfsServer.offer_replay_dedup_view", "src/server.rs", "VfsServer", "derived-view",
        "(source pid, request_id)", "existing HandleDeliveryId", "derived",
        "find_offer scans delivery records; the view is fully derived from SSC-004 and holds no extra state",
        "offer_replay_dedup_view", "deliveries", "derived from SSC-004 order", "D3-IF-005",
        "", "L1-DIRECT-023", "L1"),
    ssc("SSC-007", "VfsServer.cleanup_report_values", "src/server.rs", "VfsServer", "value-type",
        "not applicable", "CleanupReport {closed_handles, revoked_delegations, removed_delegations, cancelled_deliveries, failed_delivery_cancellations, namespace_unbound, security_unbound}", "ephemeral",
        "pure return values of one CleanupProcess call; never stored in live state",
        "cleanup_report_projection", "excluded_volatile", "not applicable", "D3-IF-002",
        "", "L1-DIRECT-002", "L1"),
    ssc("SSC-008", "SecurityContextTable.entries", "src/security.rs", "SecurityContextTable", "slot-table",
        "SecurityContextId", "shared context {credentials, epoch}", "durable",
        "context persists until RemoveSecurityContext removes an unbusy entry",
        "shared_context_map", "contexts", "ascending by SecurityContextId", "D3-IF-003",
        "REMOVE-CONTEXT-ENTRY", "L1-HELPER-012", "L1"),
    ssc("SSC-009", "SecurityContextTable.next_id", "src/security.rs", "SecurityContextTable", "counter",
        "not applicable", "u64 allocation cursor", "forbidden-internal",
        "WRITE 1 of the paired context setup; internal allocation state whose only observable effect is the allocated id",
        "none (only allocated ids are observable)", "excluded_volatile", "not applicable", "D3-IF-003",
        "", "L1-HELPER-012", "L1"),
    ssc("SSC-010", "SecurityContextTable.context_epochs", "src/security.rs", "SecurityContextTable", "btreemap",
        "SecurityContextId", "SecurityEpoch u64", "durable",
        "epoch per context; incremented by revocation; entries retired when their context is removed",
        "context_epoch_map", "context_epochs", "ascending by context id", "D3-IF-009",
        "RETIRE-ON-CONTEXT-REMOVE", "L1-DIRECT-019", "L1"),
    ssc("SSC-011", "ProcessSecurityMap.bindings", "src/security.rs", "ProcessSecurityMap", "btreemap",
        "ProcessId", "context-scoped credentials view", "durable",
        "pid credential binding persists until cleanup security unbind; all aliased pids observe context updates",
        "process_credential_binding_map", "process_creds", "ascending by pid", "D3-IF-008",
        "CLEANUP-SECURITY-UNBIND", "L1-DIRECT-018", "L1"),
    ssc("SSC-012", "ProcessSecurityBindingTable.slots", "src/security.rs", "ProcessSecurityBindingTable", "slot-table",
        "ProcessId", "pid to context binding slot", "durable",
        "direct binding slot written by BindProcessContext step 7; duplicate pid is AlreadyExists",
        "process_context_binding_slots", "process_contexts", "ascending by pid", "D3-IF-008",
        "CLEANUP-SECURITY-UNBIND", "L1-HELPER-003", "L1"),
    ssc("SSC-013", "HandleDeliveryRecord.offer_request_id", "src/server.rs", "HandleDeliveryTable", "derived-view",
        "delivery key", "u64 copied from the offer request id", "derived",
        "field value is determined by copying the originating offer request id at record creation; lifecycle follows SSC-004",
        "offer_request_link", "deliveries", "per-record field of SSC-004", "D3-IF-005",
        "", "L1-DIRECT-023", "L1"),
    ssc("SSC-014", "VfsClient.fd_table", "src/client.rs", "VfsClient;FileDescriptorTable", "slot-table",
        "FileDescriptor slot", "FdEntry {handle, flags, mode}", "durable",
        "fd entries installed on InsertHandle and claim; released on close; positional slot indices are FORBIDDEN comparison data",
        "client_fd_entry_map", "handles", "entries compared as handle-keyed set; slot indices excluded", "D3-IF-004",
        "CLOSE-FD-RELEASE", SURVEY["client.rs"], "L1"),
    ssc("SSC-015", "VfsClient.next_request_id", "src/client.rs", "VfsClient", "counter",
        "not applicable", "u64 monotonic request id allocator", "d4-dependent",
        "adapter-owned monotonic sequence; raw value compared only through the D4-IF-007 allocator contract",
        "request_id_sequence (via D4-IF-007)", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["client.rs"], "L1"),
    ssc("SSC-016", "VfsClient.pending_delivery_claims", "src/client.rs", "VfsClient", "btreemap",
        "target delivery key", "PendingDelivery target entry", "durable",
        "target entry exists while the delivery is Pending; becomes Active handle state at claim; removed at cancel",
        "target_pending_delivery_map", "deliveries", "ascending by delivery id", "D3-IF-005",
        "CLAIM-ACTIVATE;CANCEL-REMOVE-PENDING", SURVEY["client.rs"], "L1"),
    ssc("SSC-017", "VfsClient.handle_move_offer_tracking", "src/client.rs", "VfsClient", "btreemap",
        "handle key", "move offer observation and recovery state", "ephemeral",
        "move offer tracking exists between offer and dual-ack completion; observe and recover operations repair it",
        "move_offer_tracking_map", "deliveries", "per-record within deliveries", "D3-IF-006",
        "MOVE-ACK-COMPLETE", SURVEY["client.rs"], "L1"),
    ssc("SSC-018", "VfsClient.registered_fd_view", "src/client.rs", "VfsClient", "derived-view",
        "VfsHandle", "registered FileDescriptor", "derived",
        "register_handle_as_fd view derived from the fd table; no state beyond SSC-014",
        "fd_registration_view", "handles", "derived from SSC-014", "D3-IF-004",
        "", SURVEY["client.rs"], "L1"),
    ssc("SSC-019", "InProcessVfsTransport.queues", "src/inprocess_transport.rs", "InProcessVfsTransport", "queue",
        "not applicable", "in-flight request and response frames", "ephemeral",
        "in-flight frames exist only between send and completion; every declared observation point requires drained queues",
        "none (quiescence obligation)", "excluded_volatile", "assert empty at observation", "D3-IF-010",
        "", SURVEY["inprocess_transport.rs"], "L1"),
    ssc("SSC-020", "MockTransport.scripted_replies", "src/mock_transport.rs", "none (test fixture)", "queue",
        "script index", "scripted reply frames", "harness-runtime",
        "deterministic fixture reply script; harness state, never live VFS state",
        "fixture_reply_script", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["mock_transport.rs"], "L1"),
    ssc("SSC-021", "fs_mock.driver_backing_store", "src/fs_mock.rs", "none (test fixture)", "btreemap",
        "object reference", "mock node and object content", "harness-runtime",
        "deterministic fixture object store backing the mock driver; harness state only",
        "fixture_object_store", "excluded_volatile", "not applicable", "D3-IF-004",
        "", SURVEY["fs_mock.rs"], "L1"),
    ssc("SSC-022", "MockUserMemory.regions", "src/memory.rs", "MockUserMemory;Region", "btreemap",
        "region key", "Region {base address, size, kind}", "forbidden-internal",
        "emulated host memory regions; base addresses are volatile host pointer values and must never enter the snapshot",
        "none (host pointer class)", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["memory.rs"], "L1"),
    ssc("SSC-023", "MountTable.entries", "src/mount.rs", "MountTable;MountEntry", "btreemap",
        "MountId", "MountEntry {mount_point, mount_id, driver_id, flags}", "durable",
        "mount entries persist for the fixture lifetime; no live unmount exists in the frozen surface",
        "mount_entry_map", "mount_topology", "ascending by MountId", "D3-IF-010",
        "", SURVEY["mount.rs"], "L1"),
    ssc("SSC-024", "MountRegistry.drivers", "src/mount.rs", "MountRegistry", "btreemap",
        "FsDriverId", "driver registration", "durable",
        "driver registrations persist for the fixture lifetime",
        "driver_registration_map", "mount_topology", "ascending by FsDriverId", "D3-IF-010",
        "", SURVEY["mount.rs"], "L1"),
    ssc("SSC-025", "NamespaceTable.entries", "src/namespace.rs", "NamespaceTable", "btreemap",
        "NamespaceId", "namespace entry with flags", "durable",
        "namespace entries persist for the fixture lifetime; cleanup unbinds process bindings (SSC-001), not namespace entries",
        "namespace_entry_map", "namespace_topology", "ascending by NamespaceId", "D3-IF-001",
        "", SURVEY["namespace.rs"], "L1"),
    ssc("SSC-026", "NamespaceView.resolution_view", "src/namespace.rs", "NamespaceView", "derived-view",
        "path key", "NamespaceResolution tuple", "derived",
        "resolution is computed per lookup from SSC-023 and SSC-025; no cached state is held",
        "namespace_resolution_view", "namespace_topology", "derived; no stored order", "D3-IF-001",
        "", SURVEY["namespace.rs"], "L1"),
    ssc("SSC-027", "path.normalization_domain", "src/path.rs", "NormalizedPath;PathComponents;PathKind", "static-domain",
        "not applicable", "normalized path values", "static",
        "stateless path normalization logic over value types; no persistent structure; re-derivation is deterministic",
        "path_normalization_domain", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["path.rs"], "L1"),
    ssc("SSC-028", "ipc.VfsMessageHeader_framing", "src/ipc.rs", "VfsMessageHeader", "value-type",
        "not applicable", "header {request_id, payload_size, opcode}", "derived",
        "per-message framing; request_id is D4-dependent, payload_size is a per-opcode constant",
        "message_framing_projection", "framing_reserved", "canonical field order", "D3-IF-010",
        "", SURVEY["ipc.rs"], "L1"),
    ssc("SSC-029", "ipc.reserved_fields", "src/ipc.rs", "VfsMessageHeader", "static-domain",
        "not applicable", "reserved byte fields in request and response DTOs", "static",
        "adapter-emitted reserved fields must be zero; live side validates them",
        "reserved_zero_invariant", "framing_reserved", "not applicable", "D3-IF-010",
        "", SURVEY["ipc.rs"], "L1"),
    ssc("SSC-030", "error.VfsError_domain", "src/error.rs", "VfsError", "static-domain",
        "not applicable", "40 VfsError variants", "static",
        "constant error domain; outcome classification vocabulary, not snapshot state",
        "error_domain", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["error.rs"], "L1"),
    ssc("SSC-031", "types.identity_domain", "src/types.rs", "VfsHandle;ProcessId;FileDescriptor", "static-domain",
        "not applicable", "u64 newtype identity representations", "static",
        "identity value types; raw cross-side u64 equality is defined only through D4 mapping",
        "identity_type_domain", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["types.rs"], "L1"),
    ssc("SSC-032", "harness.FaultController_campaign", "verification-harness", "FaultController", "counter",
        "not applicable", "CampaignReport {total_points_observed, successful_rollbacks, violations, final_state, injected_faults, outcomes}", "harness-runtime",
        "fault campaign observation metadata maintained by the verification harness; never VFS state",
        "none (observation metadata)", "excluded_volatile", "not applicable", "D3-IF-007",
        "", "SURFACE-KEY-FAULT_CONTROLLER", "L1"),
    ssc("SSC-033", "harness.InjectedFault_records", "verification-harness", "FaultController", "btreemap",
        "fault point", "InjectedFault {point, occurrence, phase}", "harness-runtime",
        "injection log maintained by the harness; never VFS state",
        "none (observation metadata)", "excluded_volatile", "not applicable", "D3-IF-007",
        "", "SURFACE-KEY-FAULT_CONTROLLER", "L1"),
    ssc("SSC-034", "trace.SnapshotDto_mirror", "trace-schema", "SnapshotDto", "value-type",
        "not applicable", "generic 10-field trace serialization DTO", "forbidden-internal",
        "generic trace serialization form; FORBIDDEN as the differential comparison medium; the D3 interface replaces it",
        "none (forbidden comparison medium)", "excluded_volatile", "not applicable", "D3-IF-010",
        "", "L2-IGNORED_FIELDS-TRACE_SNAPSHOTDTO_FIELDS-017", "L2"),
    ssc("SSC-035", "lib.crate_wiring", "src/lib.rs", "none", "static-domain",
        "not applicable", "crate re-exports", "static",
        "crate root wiring; no owned state",
        "crate_wiring", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["lib.rs"], "L1"),
    ssc("SSC-036", "manifest.crate_manifest", "Cargo.toml", "none", "manifest",
        "not applicable", "dependencies and no_std feature surface", "static",
        "crate manifest; the no_std surface is the basis for the timestamp absence rule",
        "crate_manifest", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["Cargo.toml"], "L0"),
    ssc("SSC-037", "example.sizes_prints", "examples/sizes.rs", "none", "static-domain",
        "not applicable", "compile-time size prints", "static",
        "example binary; no live state",
        "none", "excluded_volatile", "not applicable", "D3-IF-010",
        "", SURVEY["sizes.rs"], "L0"),
    ssc("SSC-038", "fd_table.structure_domain", "src/fd_table.rs", "FileDescriptorTable;FdEntry;FdSlot", "slot-table",
        "FileDescriptor slot", "FdEntry {handle, flags, mode} over private FdSlot states", "durable",
        "fd table structure declared here and operated through VfsClient (SSC-014); positional FdSlot indices are FORBIDDEN comparison data",
        "fd_table_structure", "handles", "entries compared as handle-keyed set; slot indices excluded", "D3-IF-004",
        "CLOSE-FD-RELEASE", SURVEY["fd_table.rs"], "L1"),
]

# ------------------------------------------------ SNAPSHOT-NORMALIZATION-RULES
SNR_HEADER = ["rule_id", "rule_name", "volatile_class", "applies_to_components", "applies_to_fields",
              "normalization_action", "deterministic_substitute", "application_stage",
              "verification_predicate", "ignored_field_basis", "authority_level"]

def snr(rid, name, vc, comps, fields, action, subst, stage, pred, basis, level="L2"):
    return [rid, name, vc, comps, fields, action, subst, stage, pred, basis, level]

SNR = [
    snr("SNR-001", "scrub-host-pointers", "host-pointer", "SSC-022",
        "Region base addresses; raw driver handle pointer values", "exclude-from-snapshot",
        "none: never captured", "pre-encoding",
        "no normalized field matches a hex pointer literal or host address form",
        "V3B pointer prohibition; memory.rs fixture class", "L2"),
    snr("SNR-002", "canonical-map-ordering", "map-ordering",
        "SSC-001;SSC-002;SSC-003;SSC-004;SSC-005;SSC-008;SSC-010;SSC-011;SSC-016;SSC-023;SSC-024;SSC-025",
        "all map-backed snapshot sections", "canonical-sort",
        "BTreeMap key order is the canonical order", "pre-encoding",
        "every map section serializes in ascending key order",
        "D3-IF-001/003/004/005/008 ordering requirements", "L2"),
    snr("SNR-003", "request-id-renumber", "sequence-number", "SSC-015;SSC-028",
        "VfsMessageHeader.request_id; client next_request_id raw value", "d4-renumber",
        "dense sequence from zero via the D4-IF-007 allocator contract", "diff-time",
        "raw request ids are never compared directly; monotonic advance and overflow are checked",
        "IGNORED-FIELDS VfsMessageHeader.request_id D4-DEPENDENT (D4-IF-007)", "L2"),
    snr("SNR-004", "exclude-next-id-counter", "internal-counter", "SSC-009",
        "SecurityContextTable.next_id", "exclude-from-snapshot",
        "none: only allocated ids are observable downstream", "pre-encoding",
        "next_id never appears in the normalized snapshot",
        "IGNORED-FIELDS SecurityContextMap.next_id FORBIDDEN (IF-12)", "L2"),
    snr("SNR-005", "exclude-fd-slot-indices", "positional-index", "SSC-014",
        "FdSlot positional indices", "exclude-from-snapshot",
        "entries compared as a handle-keyed set", "pre-encoding",
        "no slot index value appears in comparison data",
        "IGNORED-FIELDS fd-table slot indices FORBIDDEN (IF-13, D4-IF-006)", "L2"),
    snr("SNR-006", "timestamp-absence", "timestamp", "*",
        "any wall-clock or timestamp field", "assert-absence",
        "none: the canonical crate is no_std with no time API", "pre-encoding",
        "dependency audit shows no time-providing crate and no timestamp fields",
        "IGNORED-FIELDS wall-clock / timestamp fields FORBIDDEN (IF-14)", "L2"),
    snr("SNR-007", "reserved-zero-assert", "reserved-bytes", "SSC-029",
        "OfferHandleRequest.reserved; ClaimHandleResponse.reserved; ObserveHandleMoveResponse.reserved0/reserved1; AcknowledgeHandleMoveRequest.reserved0/reserved1",
        "assert-zero", "zero bytes in every adapter-emitted message", "diff-time",
        "all reserved fields compare equal to zero",
        "IGNORED-FIELDS reserved fields COMPARE (IF-01..IF-04)", "L2"),
    snr("SNR-008", "payload-size-constant", "framing-field", "SSC-028",
        "VfsMessageHeader.payload_size", "assert-constant",
        "per-opcode constant derived from the payload_size_only definition", "diff-time",
        "payload_size equals the type constant for every captured frame",
        "IGNORED-FIELDS VfsMessageHeader.payload_size COMPARE (IF-08)", "L2"),
    snr("SNR-009", "cleanup-counters-normalize", "derived-counter", "SSC-007",
        "CleanupReport.closed_handles; revoked_delegations; removed_delegations; cancelled_deliveries",
        "normalize-return-domain", "model-expected counts compared in the response domain", "response-domain",
        "each successful removal count equals the model expectation; counts are never snapshot state",
        "IGNORED-FIELDS CleanupReport successful removal counts NORMALIZE (IF-20)", "L2"),
    snr("SNR-010", "cleanup-report-compare-fields", "derived-counter", "SSC-007",
        "CleanupReport.failed_delivery_cancellations; namespace_unbound; security_unbound",
        "compare-exact", "model-expected values compared in the response domain", "response-domain",
        "the failure-barrier counter and both unbind booleans compare exactly",
        "IGNORED-FIELDS CleanupReport fields COMPARE (IF-11/IF-18/IF-19)", "L2"),
    snr("SNR-011", "transport-quiescence", "in-flight-message", "SSC-019;SSC-020",
        "transport queue frames", "assert-empty-at-observation",
        "empty queues at every declared observation point", "observation-point",
        "in-flight queues are empty at every observation point",
        "FP-VFS-005 AFTER_RESPONSE_BEFORE_SNAPSHOT quiescence", "L2"),
    snr("SNR-012", "exclude-derived-resolution", "derived-cache", "SSC-026;SSC-027;SSC-006;SSC-018",
        "resolution and registration derived views", "exclude-from-snapshot",
        "deterministic recomputation from durable sections", "pre-encoding",
        "no derived-view content appears as independent snapshot state",
        "path.rs and namespace resolution are stateless derivations", "L2"),
    snr("SNR-013", "exclude-harness-state", "harness-state", "SSC-020;SSC-021;SSC-032;SSC-033",
        "fixture scripts; campaign reports; injected fault records", "exclude-from-snapshot",
        "none: observation metadata is never VFS state", "pre-encoding",
        "harness and fixture state never appears in the normalized snapshot",
        "fault_controller surface separation (SOURCE-SURFACE)", "L2"),
    snr("SNR-014", "forbid-trace-dto-medium", "comparison-medium", "SSC-034",
        "trace SnapshotDto 10-field generic form", "exclude-as-medium",
        "the D3 interface projections are the comparison medium", "diff-time",
        "differential inputs never contain a trace DTO serialization",
        "IGNORED-FIELDS trace SnapshotDto fields FORBIDDEN as medium (IF-15)", "L2"),
    snr("SNR-015", "d4-identity-mapping", "cross-side-identity", "SSC-031;SSC-003;SSC-014",
        "raw VfsHandle u64; raw ProcessId u64", "d4-renumber",
        "D4-IF-001/D4-IF-004 registration maps", "diff-time",
        "cross-side identity equality holds only through the D4 maps; raw u64 direct equality is forbidden",
        "IGNORED-FIELDS raw VfsHandle/ProcessId equality D4-DEPENDENT (IF-16/IF-17)", "L2"),
    snr("SNR-016", "offer-request-id-derived", "derived-counter", "SSC-013",
        "HandleDeliveryRecord.offer_request_id", "derived-value-assert",
        "value equals the originating offer request id", "diff-time",
        "offer_request_id equals the original offer rid for every captured record",
        "IGNORED-FIELDS HandleDeliveryRecord.offer_request_id COMPARE (IF-06)", "L2"),
    snr("SNR-017", "claim-flags-derived", "derived-counter", "SSC-004",
        "ClaimHandleResponse.flags", "derived-value-assert",
        "mode-derived expected flag bits", "diff-time",
        "claim flags equal the mode-derived expectation",
        "IGNORED-FIELDS ClaimHandleResponse.flags COMPARE (IF-07)", "L2"),
    snr("SNR-018", "deleted-record-absence", "deleted-record",
        "SSC-001;SSC-002;SSC-004;SSC-005;SSC-010;SSC-011;SSC-016;SSC-017",
        "terminal receipts after acknowledgement deletion; delegations after cancel; pending entries after resolution; pid bindings and credentials views after cleanup unbind; epochs of removed contexts after cleanup",
        "absence-after-deletion", "the deleted record is absent and must not be required post-state", "observation-point",
        "records are absent at every point strictly after their deletion event and no post-deletion point requires them",
        "DELIVERY-RECEIPT-LIFECYCLE LIFE-03/09/11; CLEANUP unbind (VAL-INV-035)", "L2"),
    snr("SNR-019", "rollback-state-equivalence", "partial-mutation", "SSC-003;SSC-008",
        "prepared activations; paired context writes between WRITE 1 and WRITE 2",
        "rollback-state-equivalence", "pre-operation state restored by rollback", "post-rollback",
        "the post-rollback snapshot equals the pre-operation snapshot",
        "FP-VFS-003 FaultPhase::PreCommitRollbackRequired", "L2"),
    snr("SNR-020", "canonical-encoding", "encoding", "*",
        "the complete normalized snapshot document", "encoding-canonicalize",
        "fixed field order per interface row; canonical integers; no whitespace variation", "pre-digest",
        "identical state yields byte-identical encoding and identical digest across captures",
        "D3-IF-010 canonical encoding and digest requirement", "L2"),
    snr("SNR-021", "projection-lists-sorted", "list-ordering", "SSC-001;SSC-008;SSC-025",
        "processes projection list; contexts projection list", "canonical-sort",
        "ascending order by model ProcessId / SecurityContextId", "pre-encoding",
        "projection lists are strictly ascending",
        "D3-IF-001/D3-IF-003 ordering requirements", "L2"),
    snr("SNR-022", "deliveries-key-order", "map-ordering", "SSC-004",
        "deliveries map keys", "canonical-sort",
        "ascending by HandleDeliveryId via D4-IF-005", "pre-encoding",
        "delivery keys are strictly ascending",
        "D3-IF-005 ordering requirement", "L2"),
    snr("SNR-023", "handles-per-pid-order", "map-ordering", "SSC-003;SSC-014",
        "per-pid handle vectors", "canonical-sort",
        "ascending by model VfsHandle within each pid", "pre-encoding",
        "per-pid handle vectors are strictly ascending",
        "D3-IF-004 ordering requirement", "L2"),
    snr("SNR-024", "epoch-compare-exact", "epoch-value", "SSC-010",
        "context_epochs values", "compare-exact",
        "epoch integers compared exactly; staleness derived by comparison", "diff-time",
        "current epochs compare exactly and stale holders are determinable",
        "D3-IF-009; ROLLBACK-COMMIT-POINTS RevokeContextEpoch COMPARE", "L2"),
]

# ------------------------------------------------ SNAPSHOT-OBSERVATION-POINTS
SOP_HEADER = ["point_id", "point_name", "trigger_kind", "trigger_source", "preconditions",
              "required_state", "forbidden_state", "deleted_before_point", "rollback_obligation",
              "quiescence_predicate", "d3_interfaces", "fault_point_basis", "authority_level", "notes"]

DURABLE_SET = "SSC-001;SSC-002;SSC-003;SSC-004;SSC-005;SSC-008;SSC-010;SSC-011;SSC-014;SSC-016;SSC-017;SSC-023;SSC-024;SSC-025"

def sop(pid, name, kind, src, pre, req, forb, dele, roll, qui, d3, fp, notes, level="L2"):
    return [pid, name, kind, src, pre, req, forb, dele, roll, qui, d3, fp, level, notes]

SOP = [
    sop("SOP-001", "OBS-BEFORE-REQUEST", "fault-point-aligned",
        "FP-VFS-001 adapter call site before request construction",
        "previous operation snapshot already captured; transport queues drained",
        DURABLE_SET,
        "any mutation belonging to the next operation",
        "", "none",
        "transport empty; snapshot equals the previous post-operation snapshot",
        "D3-IF-010", "FP-VFS-001",
        "pre-operation baseline identical to the previous post-operation snapshot"),
    sop("SOP-002", "OBS-AFTER-ADMISSION", "fault-point-aligned",
        "FP-VFS-002 future per-handler checkpoint after admission",
        "live admission checks have passed; no mutation has occurred",
        DURABLE_SET,
        "any mutation write",
        "", "none: no mutation exists to roll back",
        "live pre-state unchanged from SOP-001",
        "D3-IF-010", "FP-VFS-002",
        "snapshot equivalence with SOP-001 is the acceptance predicate"),
    sop("SOP-003", "OBS-PRE-COMMIT-PARTIAL", "fault-point-aligned",
        "FP-VFS-003 checkpoint between paired or multi-commit writes",
        "a paired or multi-commit operation is mid-flight",
        "", "treating a torn write prefix as final state",
        "", "PreCommitRollbackRequired: restore pre-operation state",
        "the post-rollback snapshot equals the SOP-001 snapshot",
        "D3-IF-007;D3-IF-010", "FP-VFS-003",
        "no new required post-state at this point; observation only"),
    sop("SOP-004", "OBS-POST-COMMIT-PRE-RESPONSE", "fault-point-aligned",
        "FP-VFS-004 response-assembly checkpoint after commit",
        "all operation commits are durable",
        DURABLE_SET,
        "treating committed state as roll-backable: PostCommitStateCommitted is terminal",
        "", "none: PostCommitStateCommitted",
        "committed state present and equal to the model post-commit expectation",
        "D3-IF-005;D3-IF-007;D3-IF-010", "FP-VFS-004",
        "terminal: no blind replay of non-idempotent operations after this point"),
    sop("SOP-005", "OBS-POST-RESPONSE", "fault-point-aligned",
        "FP-VFS-005 adapter response-handling path after response receipt",
        "the adapter has received the operation response",
        DURABLE_SET,
        "harness state in the snapshot; trace DTO comparison medium",
        "", "none: snapshot capture never mutates live state",
        "transport queues drained; live state is final for the operation",
        "D3-IF-001;D3-IF-002;D3-IF-003;D3-IF-004;D3-IF-005;D3-IF-006;D3-IF-007;D3-IF-008;D3-IF-009;D3-IF-010",
        "FP-VFS-005",
        "primary observation point; post-operation snapshot must equal the model expectation"),
    sop("SOP-006", "OBS-PRE-DELETE-TERMINAL-RECEIPT", "lifecycle-pre-delete",
        "pre-delete hook inside acknowledge_target_claim, second Move acknowledgement, and cleanup_terminal_receipts",
        "a terminal receipt record exists and its deletion is about to run",
        "SSC-004;SSC-005;SSC-013",
        "capturing the receipt after the deletion call",
        "", "none",
        "the record is fully visible with both acknowledgement flags; deletion follows immediately",
        "D3-IF-002;D3-IF-007", "FP-VFS-005",
        "VAL-INV-035 anchor: the receipt MUST be captured here because the live source deletes it next"),
    sop("SOP-007", "OBS-POST-ACK-DELETION", "lifecycle-post-delete",
        "receipt deletion after Copy target acknowledgement or Move second acknowledgement",
        "the acknowledgement deletion has completed",
        DURABLE_SET,
        "requiring the deleted receipt record as post-state",
        "SSC-004 (the acknowledged record only); SSC-017 (completed move tracking entries only)",
        "none",
        "record absence is the deterministic expectation",
        "D3-IF-007", "FP-VFS-005",
        "no post-deletion receipt observation exists in the source; absence is compared"),
    sop("SOP-008", "OBS-POST-TRANSACTION-ROLLBACK", "fault-point-aligned",
        "rollback completion after an FP-VFS-003 injected fault",
        "PreCommitRollbackRequired rollback has executed",
        DURABLE_SET,
        "partial writes; prepared uncommitted activations",
        "SSC-003 (prepared activation prefix); SSC-008 (torn pair prefix)",
        "already applied: pre-operation state restored",
        "snapshot equals the SOP-001 pre-operation snapshot",
        "D3-IF-007;D3-IF-010", "FP-VFS-003",
        "rollback equivalence is verified by snapshot equality"),
    sop("SOP-009", "OBS-POST-CLEANUP-BARRIER", "barrier-post-cleanup",
        "CleanupProcess successful return Ok(CleanupReport)",
        "cleanup committed at return: all pid-owned live resources reclaimed",
        "SSC-001;SSC-002;SSC-003;SSC-008;SSC-010;SSC-011;SSC-023;SSC-024;SSC-025",
        "requiring pid-owned terminal receipts, delegations, or pending entries deleted by cleanup",
        "SSC-004 (pid-owned terminal receipts only); SSC-005 (pid delegations only); SSC-016 (pid pending entries only); SSC-001 (pid binding only); SSC-002 (pid entries only); SSC-011 (pid security bindings only); SSC-012 (pid binding slots only); SSC-010 (epochs of removed contexts only); SSC-014 (pid-owned fd entries only); SSC-038 (structural fd view of the same entries only)",
        "none: no live rollback exists; frozen completion semantics",
        "report counters and unbind booleans compared in the response domain",
        "D3-IF-002;D3-IF-010", "FP-VFS-005",
        "receipt presence after cleanup follows the lifecycle table, never a post-deletion requirement"),
    sop("SOP-010", "OBS-REPLAY-RECONCILE", "reconcile-only",
        "duplicate InsertHandle or terminal claim replay surfacing AlreadyExists / terminal replay result",
        "a replay surfaced a terminal duplicate outcome",
        DURABLE_SET,
        "any new state attributed to the rejected replay",
        "", "none",
        "snapshot equals the pre-replay snapshot",
        "D3-IF-004;D3-IF-010", "FP-VFS-005",
        "SNAPSHOT-RECONCILE-ONLY class: reconciliation by comparison, not by new mutation"),
]

# ------------------------------------------------ SNAPSHOT-DIFFERENTIAL-RULES
SDR_HEADER = ["rule_id", "rule_name", "snapshot_section", "predicate_kind", "model_projection",
              "live_projection", "normalization_dependencies", "mismatch_classification",
              "severity", "authority_level", "notes"]

def sdr(rid, name, section, kind, model, live, deps, mismatch, notes, sev="fatal", level="L2"):
    return [rid, name, section, kind, model, live, deps, mismatch, sev, level, notes]

SDR = [
    sdr("SDR-001", "processes-list-equality", "processes", "sorted-sequence-equality",
        "model registered process id list", "live processes projection sorted ascending",
        "SNR-002;SNR-021", "ordering;content",
        "strict ascending order per D3-IF-001"),
    sdr("SDR-002", "contexts-list-equality", "contexts", "sorted-sequence-equality",
        "model shared context id list", "live contexts projection sorted ascending",
        "SNR-002;SNR-021", "ordering;content",
        "strict ascending order per D3-IF-003"),
    sdr("SDR-003", "process-contexts-map-equality", "process_contexts", "d4-mapped-equality",
        "model pid to context binding map", "live binding map with identities via D4-IF-001/003",
        "SNR-002;SNR-015", "content;identity",
        "raw pid u64 equality forbidden; D4 mapping defines identity"),
    sdr("SDR-004", "context-epochs-map-equality", "context_epochs", "exact-map-equality",
        "model epoch per context", "live context_epochs values",
        "SNR-002;SNR-024", "content",
        "epochs compared exactly; staleness derived per SNR-024"),
    sdr("SDR-005", "process-creds-view-equality", "process_creds", "exact-map-equality",
        "model alias-expanded pid to credentials view", "live normalized credentials view",
        "SNR-002;SNR-015", "content",
        "all pids aliased to a context observe the context-scoped value"),
    sdr("SDR-006", "handles-section-equality", "handles", "d4-mapped-equality",
        "model per-pid handle entries {rights, activation}", "live per-pid vectors sorted by handle",
        "SNR-002;SNR-015;SNR-023", "structure;content;activation",
        "activation states active / pending-delivery / pending-move are enum-compared"),
    sdr("SDR-007", "deliveries-section-equality", "deliveries", "exact-map-equality",
        "model receipt map while records exist", "live records with absence at post-deletion points",
        "SNR-002;SNR-016;SNR-017;SNR-018;SNR-022", "presence;content;deletion",
        "VAL-INV-035: a missing pre-delete receipt is fatal; requiring a post-deletion record is fatal"),
    sdr("SDR-008", "delegations-section-equality", "delegations", "exact-map-equality",
        "model delegation accounting", "live delegation table projection",
        "SNR-002;SNR-018", "presence;content",
        "delegation removal at cancel and revocation at cleanup are absence-compared"),
    sdr("SDR-009", "namespace-bindings-equality", "namespace_bindings", "exact-map-equality",
        "model pid to namespace binding set", "live binding slots",
        "SNR-002", "content",
        "rebind overwrites cleanly; binding presence per D3-IF-001"),
    sdr("SDR-010", "mount-topology-equality", "mount_topology", "exact-map-equality",
        "model mount and driver registration", "live MountTable and MountRegistry",
        "SNR-002", "content",
        "mount topology is stable across the fixture lifetime"),
    sdr("SDR-011", "namespace-topology-equality", "namespace_topology", "exact-map-equality",
        "model namespace entries", "live NamespaceTable",
        "SNR-002", "content",
        "resolution views are derived and excluded per SNR-012"),
    sdr("SDR-012", "framing-reserved-equality", "framing_reserved", "zero-constant-equality",
        "model framing constants and zero reserved bytes", "live reserved fields and payload size constants",
        "SNR-003;SNR-007;SNR-008", "framing",
        "reserved bytes zero; payload_size per-opcode constant; request id D4-renumbered"),
    sdr("SDR-013", "excluded-volatile-absence", "excluded_volatile", "absence-equality",
        "model: every excluded class empty", "live: no host pointers, counters, harness, in-flight, or trace-medium content",
        "SNR-001;SNR-004;SNR-005;SNR-006;SNR-011;SNR-012;SNR-013;SNR-014", "volatility-leak",
        "any volatile content in this section is a fatal leak"),
    sdr("SDR-014", "digest-determinism", "digest_framework", "digest-determinism",
        "model snapshot digest", "live normalized snapshot digest",
        "SNR-020", "encoding",
        "same state yields the same digest across independent captures per D3-IF-010"),
]

# ------------------------------------------------ D3-SNAPSHOT-INTERFACE-SPEC
IF_HEADER = ["interface_id", "interface_kind", "interface_name", "owner", "signature_contract",
             "pre_state_obligation", "post_state_obligation", "ordering_contract",
             "terminal_visibility_contract", "digest_contract", "adapter_operation",
             "v3c_basis", "authority_level"]

IFACE = [
    ["D3-IF-001", "dto-section-contract", "NormalizedVfsSnapshot::{processes, namespace_bindings}",
     "RealVfsAdapter",
     "dto-section(processes: sorted ProcessId list; namespace_bindings: pid to NamespaceId map)",
     "pre-op fields required: processes list and binding presence for the target pid",
     "binding pid to fixture namespace present; processes contains the pid",
     "processes ascending by model ProcessId; bindings sorted by pid",
     "not applicable", "snapshot digest per D3-IF-010",
     D3C["D3-IF-001"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-001", "L2"],
    ["D3-IF-002", "visibility-obligation", "NormalizedVfsSnapshot::{deliveries, delegations, handles} with pre-cleanup receipt exposure",
     "RealVfsAdapter",
     "visibility(pre-cleanup terminal receipts; post-cleanup owner maps)",
     "pid entries in process_handles, deliveries, process_contexts before cleanup",
     "all live pid-owned entries removed; receipt presence follows the lifecycle table",
     "pid-sorted removal observation plus pre-cleanup receipt hook",
     "terminal receipts MUST be exposed before cleanup_terminal_receipts deletes them",
     "snapshot digest per D3-IF-010",
     D3C["D3-IF-002"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-002", "L2"],
    ["D3-IF-003", "dto-section-contract", "NormalizedVfsSnapshot::{contexts, context_epochs}",
     "RealVfsAdapter",
     "dto-section(contexts: sorted SecurityContextId list; context_epochs: context to epoch map)",
     "contexts list and context_epochs entry for the context",
     "context added with initialized epoch, removed, or epoch incremented per operation",
     "contexts ascending by model SecurityContextId; epochs per context",
     "removed contexts disappear from contexts while epoch retirement is respected",
     "snapshot digest per D3-IF-010",
     D3C["D3-IF-003"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-003", "L2"],
    ["D3-IF-004", "dto-section-contract", "NormalizedVfsSnapshot::handles",
     "RealVfsAdapter",
     "dto-section(handles: pid to sorted handle entries {handle, rights, activation})",
     "process_handles[pid] before insertion",
     "entry {handle, rights, activation} present under the pid",
     "handles within a pid ascending by model VfsHandle",
     "activation states active / pending-delivery / pending-move visible",
     "snapshot digest per D3-IF-010",
     D3C["D3-IF-004"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-004", "L2"],
    ["D3-IF-005", "dto-section-contract", "NormalizedVfsSnapshot::deliveries",
     "RealVfsAdapter",
     "dto-section(deliveries: HandleDeliveryId to record {mode, state, ack flags, epochs})",
     "deliveries map before the operation",
     "record added Pending or transitioned Claimed/Cancelled with full fields while present",
     "deliveries keyed ascending by model HandleDeliveryId (D4-IF-005)",
     "terminal state visible at the declared pre-deletion point; deletion is absence-compared",
     "snapshot digest per D3-IF-010",
     D3C["D3-IF-005"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-005", "L2"],
    ["D3-IF-006", "visibility-obligation", "NormalizedVfsSnapshot::handles source activation and delivery phase",
     "RealVfsAdapter",
     "visibility(source handle activation; delivery COPY/MOVE phase)",
     "source handle activation before the operation",
     "source activation pending-move after offer and restored after Move cancellation",
     "per-process handle ordering per D3-IF-004",
     "the COPY/MOVE phase of each affected delivery MUST be visible",
     "snapshot digest per D3-IF-010",
     D3C["D3-IF-006"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-006", "L2"],
    ["D3-IF-007", "visibility-obligation", "NormalizedVfsSnapshot::deliveries pre-delete terminal view",
     "RealVfsAdapter",
     "visibility(terminal state plus both acknowledgement flags before deletion)",
     "delivery state before each terminal transition or destruction",
     "terminal state and both acknowledgement flags visible before deletion",
     "state ordering per D3-IF-005 and lifecycle trigger order",
     "pre-delete terminal receipts MUST be observable; a missing pre-delete record is fatal",
     "snapshot digest per D3-IF-010",
     D3C["D3-IF-007"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-007", "L2"],
    ["D3-IF-008", "dto-section-contract", "NormalizedVfsSnapshot::{process_contexts, process_creds}",
     "RealVfsAdapter",
     "dto-section(process_contexts: pid to context map; process_creds: normalized credentials view)",
     "process_contexts plus context-scoped credentials and determined alias set",
     "pid to context entries and normalized process_creds view across aliased pids",
     "context ids sorted; pids sorted; affected pids derived from the binding map",
     "shared-context updates visible as propagation to every aliased pid",
     "snapshot digest per D3-IF-010",
     D3C["D3-IF-008"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-008", "L2"],
    ["D3-IF-009", "visibility-obligation", "NormalizedVfsSnapshot::context_epochs generation view",
     "RealVfsAdapter",
     "visibility(current epoch per context and the pre-revocation epoch)",
     "current epoch of the context before revocation",
     "incremented epoch; stale holders determinable by comparison with the captured epoch",
     "per D3-IF-003",
     "generation visibility: current epoch per context AND the epoch observed at binding",
     "snapshot digest per D3-IF-010",
     D3C["D3-IF-009"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-009", "L2"],
    ["D3-IF-010", "framework-protocol", "VfsSnapshotProvider::{capture_pre_op, capture_post_op, snapshot_digest}",
     "RealVfsAdapter",
     "trait-method(capture_pre_op() before request construction; capture_post_op() after response and before next op; snapshot_digest() over canonical encoding)",
     "pre-operation snapshot before request construction plus lifecycle pre-delete hooks",
     "post-operation snapshot after response and before the next operation",
     "canonical encoding: fixed field order per interface row; ascending section orders",
     "terminal visibility per D3-IF-007 at the declared observation point",
     "digest requirement: identical state yields identical digest across captures",
     D3C["D3-IF-010"]["adapter_operation"], "V3C D3-REQUIRED-SNAPSHOT-INTERFACE D3-IF-010", "L2"],
]

# ---------------------------------------------------------------- self-checks
ssc_ids = [r[0] for r in SSC]
assert ssc_ids == sorted(ssc_ids) and len(set(ssc_ids)) == len(ssc_ids)
assert [r[0] for r in SNR] == sorted({r[0] for r in SNR})
assert [r[0] for r in SOP] == sorted({r[0] for r in SOP})
assert [r[0] for r in SDR] == sorted({r[0] for r in SDR})
assert [r[0] for r in IFACE] == [f"D3-IF-{i:03d}" for i in range(1, 11)]

# every L1/L2/SURFACE authority citation is sanctioned
for r in SSC:
    auth, level = r[14], r[15]
    if auth.startswith("L1-"):
        assert auth in SANCTIONED_L1, f"unsanctioned L1 citation {auth}"
    elif auth.startswith("V3D-SURVEY-"):
        assert auth in set(SURVEY.values()), f"unknown survey id {auth}"
    elif auth.startswith("SURFACE-KEY-"):
        assert auth == "SURFACE-KEY-FAULT_CONTROLLER"
        assert "fault_controller" in surface
    elif auth.startswith("L2-IGNORED_FIELDS-"):
        assert auth in IGN_L2, f"unsanctioned ignored-field id {auth}"
    else:
        raise SystemExit(f"bad authority form {auth}")

# referential integrity
ssc_set = set(ssc_ids)
snr_set = {r[0] for r in SNR}
section_set = set(SECTIONS)
for r in SSC:
    assert r[10] in section_set, f"{r[0]} bad section {r[10]}"
    assert r[12] in D3C, f"{r[0]} bad d3 interface {r[12]}"
for r in SNR:
    if r[3] != "*":
        for c in r[3].split(";"):
            assert c in ssc_set, f"{r[0]} dangles {c}"
for r in SOP:
    req = set(r[5].split(";")) if r[5] else set()
    dele_items = [x.strip() for x in r[7].split(";")] if r[7] else []
    whole = {x for x in dele_items if "(" not in x}
    scoped = {x.split(" (")[0] for x in dele_items if "(" in x}
    assert req & whole == set(), f"{r[0]} VAL-INV-035 violation: wholly deleted component still required {req & whole}"
    snr_absence = {c for row in SNR if row[0] in ("SNR-018", "SNR-019") for c in row[3].split(";")}
    for c in req & scoped:
        assert c in snr_absence, f"{r[0]} scoped-deleted {c} required but not covered by SNR-018/SNR-019"
    for c in req | {x.split(" (")[0] for x in dele_items}:
        assert c in ssc_set, f"{r[0]} dangles {c}"
# every declared deletion event has an observation point where the absence holds
deleted_anywhere = {x.split(" (")[0].strip() for s in SOP for x in (s[7].split(";") if s[7] else []) if x.strip()}
for row in SSC:
    if row[13]:
        assert row[0] in deleted_anywhere, f"{row[0]} declares deletion_event {row[13]} but no SOP deletes it"
    for i in r[10].split(";"):
        assert i in D3C, f"{r[0]} bad interface {i}"
    assert r[11] in {f"FP-VFS-{i:03d}" for i in range(1, 6)}, f"{r[0]} bad fault point {r[11]}"
for r in SDR:
    assert r[2] in section_set, f"{r[0]} bad section {r[2]}"
    for d in r[6].split(";"):
        assert d in snr_set, f"{r[0]} dangles {d}"
assert {r[2] for r in SDR} == section_set, "SDR must cover every sanctioned section"

# every sanctioned section used, every inventory file covered by >=1 SSC row
files_covered = {r[2] for r in SSC}
for r in inv:
    rel = r["file_path"][len("crates/veridian-vfs-core/"):]
    assert rel in files_covered, f"inventory file {rel} has no SSC row"
for owner in {s for r in inv for s in r["state_owner_symbols"].split(";") if s != "none"}:
    assert any(owner in row[3].split(";") for row in SSC), f"inventory owner {owner} uncovered"

# --------------------------------------------------------------------- write
def write_tsv(path: Path, header, rows) -> None:
    lines = ["\t".join(header)] + ["\t".join(str(c) for c in r) for r in rows]
    text = "\n".join(lines) + "\n"
    assert "\r" not in text and not any(l != l.rstrip() for l in lines)
    path.write_text(text, encoding="utf-8")

CONTRACTS.mkdir(parents=True, exist_ok=True)
write_tsv(CONTRACTS / "SNAPSHOT-STATE-COMPONENTS.tsv", SSC_HEADER, SSC)
write_tsv(CONTRACTS / "SNAPSHOT-NORMALIZATION-RULES.tsv", SNR_HEADER, SNR)
write_tsv(CONTRACTS / "SNAPSHOT-OBSERVATION-POINTS.tsv", SOP_HEADER, SOP)
write_tsv(CONTRACTS / "SNAPSHOT-DIFFERENTIAL-RULES.tsv", SDR_HEADER, SDR)
write_tsv(CONTRACTS / "D3-SNAPSHOT-INTERFACE-SPEC.tsv", IF_HEADER, IFACE)

# decision seed (flipped to CONTRACT-COMPLETE by build-d3-closeout.py in V3D-B)
DEC_HEADER = ["decision_id", "decision", "value", "status", "basis"]
DEC = [
    ["D3-contract-definition", "D3 snapshot contract definition", "INCOMPLETE", "PENDING",
     "positive and negative gate evidence pending in V3D-B"],
    ["D3-implementation", "D3 snapshot capture implementation", "NOT AUTHORIZED", "PASS",
     "this phase defines the contract only; no Rust snapshot code"],
    ["D4", "D4 deterministic model/live id-mapping contract", "BLOCKED", "BLOCKED",
     "D4 contract-definition phase not started"],
    ["Plane-B", "Validation Plane B", "BLOCKED", "BLOCKED",
     "VAL-INV-005: Plane B unblocks only on D1+D2+D3+D4 PASS"],
    ["V3-implementation", "Validation V3 implementation", "NOT AUTHORIZED", "PASS",
     "no implementation is authorized by contract definition"],
]
write_tsv(ROOT / "D3-DECISION.tsv", DEC_HEADER, DEC)

README = """# Validation Integration V3D — Gate D3 Snapshot Contract Definition

Phase: authoritative normalized live-VFS snapshot contract definition.
Base: c64c4f9a13fcca95a151d569c609b5b745741ff8 (V3C-RB1.R1 HEAD), branch validation-plane-b-rb1.

## Scope

Docs/tools/evidence only. Functional delta zero. Write scope `V3D/**`; V3C and
V3C-RB1 are read-only reference authority. No D3 or D4 implementation, no
RealVfsAdapter Rust code, no Plane B unblocking.

## Authority model (VAL-INV-010)

* L0 — git facts: file existence, blob shas at pinned target commit
  7d459be6b6fc12d21cf55dab697d3dff1cd805b2 (`surfaces/V3D-SOURCE-INVENTORY.tsv`).
* L1 — deterministic source-derived facts: type inventories from the survey
  tool plus the V3C SOURCE-SURFACE authority ids (L1-DIRECT-*, L1-HELPER-*,
  SURFACE-KEY-FAULT_CONTROLLER) reused verbatim.
* L2 — contract specifications: normalization rules, observation points,
  differential predicates and the D3 interface spec. L2 rows never assert live
  symbol spans.

## Mandated state owners and their live structures

The phase mandate names VfsServer, VfsClient, InProcessVfsTransport, FdTable,
PathResolver, MountTable and NamespaceTable. At the pinned commit the live
structures are: VfsServer (server.rs), VfsClient (client.rs),
InProcessVfsTransport (inprocess_transport.rs), FileDescriptorTable
(fd_table.rs — the mandate's "FdTable"), the path.rs normalization domain
(NormalizedPath/PathComponents — no type literally named PathResolver exists at
the pinned commit; the normalization domain is the honest counterpart and is
stateless), MountTable/MountRegistry (mount.rs) and NamespaceTable
(namespace.rs). All seven appear in SNAPSHOT-STATE-COMPONENTS source_owner cells.

## VAL-INV-035

DELIVERY-RECEIPT-LIFECYCLE establishes that live source DELETES terminal
receipts (Copy target acknowledgement, Move second acknowledgement, cleanup
terminal receipts). SOP-006 is the pre-delete observation anchor; SOP-007 and
SOP-009 list the deleted components; no observation point requires a record the
source deletes before that point. The verifier (V3D-C13) enforces
required_state disjoint from deleted_before_point for every point.

## Tables

| table | rows | role |
|---|---|---|
| contracts/SNAPSHOT-STATE-COMPONENTS.tsv | {n_ssc} | live state component catalogue with model counterparts |
| contracts/SNAPSHOT-NORMALIZATION-RULES.tsv | {n_snr} | volatile field scrubbing and canonicalization |
| contracts/SNAPSHOT-OBSERVATION-POINTS.tsv | {n_sop} | consistency observation boundaries |
| contracts/SNAPSHOT-DIFFERENTIAL-RULES.tsv | {n_sdr} | equivalence predicates per snapshot section |
| contracts/D3-SNAPSHOT-INTERFACE-SPEC.tsv | {n_if} | trait and DTO interface contract (D3-IF-001..010) |
| surfaces/V3D-SOURCE-INVENTORY.tsv | 17 | pinned-commit file set and type inventory |

## Decisions

D3-DECISION.tsv records D3 contract definition status (CONTRACT-COMPLETE only
after 20/20 positive checks and the full authentic negative matrix), D3
implementation NOT AUTHORIZED, D4 BLOCKED, Plane B BLOCKED (VAL-INV-005).
""".format(n_ssc=len(SSC), n_snr=len(SNR), n_sop=len(SOP), n_sdr=len(SDR), n_if=len(IFACE))
(ROOT / "README-V3D.md").write_text(README, encoding="utf-8")

print(f"CONTRACT-BUILD PASS ssc={len(SSC)} snr={len(SNR)} sop={len(SOP)} sdr={len(SDR)} iface={len(IFACE)}")
print(f"  sections={len(SECTIONS)} files_covered={len(files_covered)} sanctioned_l1={len(SANCTIONED_L1)}")
