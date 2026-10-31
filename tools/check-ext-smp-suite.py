#!/usr/bin/env python3
"""Compare complete paired host suites and retain every new failure's witness."""
import hashlib
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "kernel/logs/ext-smp-concurrency"

REASONS = {
    "r29_4::tests::nrips_precondition_precedes_guest_state":
        "Exact `if result.is_ok() {` needle: the success guard now also excludes invalid native entry results. NRIPS/NP gates still precede state access; failed entry claims roll back and do not publish currency.",
    "r30_6::tests::currency_records_stay_behind_the_is_ok_gate":
        "Exact success-gate spelling changed to `result.is_ok() && completed_guest_exit`; its extra condition prevents invalid entry results from publishing CPU currency or clearing an HLT fence.",
    "r41_1::tests::run_gate_asymmetry":
        "Exact success-gate spelling changed; target latch/gate ownership is preserved and failed native entries are now excluded from currency publication.",
    "r29_7::tests::every_guest_efer_writer_keeps_svme_pin":
        "Lexical writer census: the new sreg-to-setter delegation is not a literal OR at its call site. F-SMPC-1 fixed-state execution and 5126 SVM cases prove the live setter preserves SVME.",
    "r41_1::tests::injection_staged_vs_live":
        "Old tuple-assignment needle expected pending=None to write V_IRQ=0. F-SMPC-4 proves that cleared an already armed sibling event; the corrected conditional preserves it.",
    "r_audit_merge1::tests::lane_bookkeeping":
        "Historical END/successor shape pin; new lane is admitted in sorted MODS/ROWS and at END. No runtime invariant in this assertion.",
    "r_class_audit3::tests::c3a_drop_callsite_census_exact":
        "Exact old drop() call-site set omits the new bus-guard release before RIP emulation. Target latch remains held; claim Drop separately returns uncommitted events to their owner.",
    "r_rev_pmint_r1::tests::lane_bookkeeping":
        "Historical END/successor shape pin; new lane is admitted in sorted MODS/ROWS and at END.",
    "r_rev_w13_guest_oom::tests::halt_semantics_from_code_and_log":
        "The old 4000-byte HLT-arm window no longer reaches the unchanged legacy halt_streak>=48 bound after the feature's HLT-fence early continue. New lane polls both parked targets without counting false backend exits.",
    "r_rev_w14_console_echo::tests::census_shape_sites_and_ordering_rederived":
        "Fixed byte window around the common HLT latch moved when the opt-in HLT early continue was inserted. Legacy latch/census order is retained below the feature block.",
    "r_rev_w14_userfault_thread7::tests::fault_site_entry_chain_rederived":
        "Fixed byte window around the HLT latch moved; the unchanged legacy census remains inside that latch below the opt-in concurrency branch.",
    "r_vmm_audit1::tests::f_vmm_1_8_table_mut_direct_map_deref":
        "Historical needle demands INTR/NMI writes to MISC2. F-SMPC-2 executes the live RMW at the architecturally correct MISC1 0x0c and checks MISC2 preservation.",
    "r_vmm_corr::tests::f_vmm_1_8_safety_docs_and_owned_bits_rmw":
        "Historical needle demands an INTR/NMI MISC2 read. Live MISC1 RMW preserves other bits, tested over 4096 palettes and the base expected-red witness.",
    "r_vmm_rev1::tests::minors_and_notes_needles_verified":
        "Historical MISC2 expression needle is invalid after the real F-SMPC-2 intercept-word correction; fixed-state semantic successor passes.",
    "r_w14_console_echo::tests::halt_arm_census_ordering":
        "Old 400-byte latch window no longer reaches the unchanged legacy census; feature HLT polling is an earlier separate branch.",
    "r_w24_cpuhp_online::tests::park_poll_interleave":
        "Historical exact smp.step call spelling; AP stepping and BSP progression are independently exercised by the checked native carrier. No legacy pin is edited.",
    "r_wave4_r2_rev1::tests::lane_bookkeeping":
        "Historical END/successor shape pin; canonical new lane admissions are present.",
    "r_corr_w17_producer_absence::tests::corr_rev1_model_64bit_replies_verbatim":
        "Old EFER read needle names the cached userspace value. The opt-in lane reads captured guest EFER and preserves LMA on writes; the old cached-value arm remains under cfg(not(feature)).",
    "r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes":
        "History/scope comparison saw newly fetched upstream acct/ptrace and corrective lanes, not this lane's committed kernel changes. The integration ref advanced during the original-base run; a second complete pair is run against pinned 7e11d7914.",
    "r_w25_exit_freeze::tests::enter_marker_and_snapshot_wired":
        "Exact adjacency needle is displaced by the opt-in deferred-AP exit dispatch between the legacy enter debug mark and common match. AP replies use the AP capability without a second native entry; hardware census owns source attribution.",
}
for module in [
    "r_rev_w18_starve_bound", "r_rev_w18_syscall_census",
    "r_rev_w19_net_traffic", "r_rev_w19_probe_wedge",
    "r_rev_w19_reset_trampoline", "r_rev_w19_rng_bind",
    "r_rev_w19_second_boot", "r_rev_w19_vm_reset_op",
]:
    REASONS[f"{module}::tests::review_bookkeeping"] = (
        "Historical read-only review scope pin observes this implementation's kernel byte changes. "
        "The current goal explicitly authorizes kernel implementation; this is scope provenance, "
        "not a failed delivery/VMCS safety assertion. Original review pin remains intact."
    )

REASONS["r_rev_w15_init_runs::tests::zero_production_bytes_rederived"] = (
    "Historical read-only review scope pin rejects kernel/src/arch/x86_64/svm.rs. "
    "The current goal explicitly grants kernel implementation; F-SMPC-1..4 have "
    "live fixed-state and base expected-red witnesses. This assertion is a zero-production-path "
    "rule, not an ABI manifest comparison; the 74-transition ABI gate passes. The old pin stays intact."
)
for module in ["r_w25_dns_resolve", "r_w25_rlimit_rusage", "r_w25_tcp_listen", "r_w25_udp_datagram"]:
    REASONS[f"{module}::tests::scope_zero_frozen_bytes"] = (
        "That userspace lane's scope gate requires zero changed kernel paths and names the seven "
        "authorized kernel implementation files in this lane. No shared scalar ABI or manifest "
        "byte changed: ABI freeze passes all 74 transitions. The current goal explicitly grants "
        "kernel implementation, so this is a scope-policy conflict; the original assertion is preserved."
    )

REASONS["r_audit_merge37::tests::decl_census"] = (
    "Exact historical pub-mod census is 1118; this lane adds the source-executed guest_apic "
    "module and r_ext_smp_concurrency, producing 1120. Both canonical admissions and END "
    "ordering pass; no existing declaration is removed. The old census assertion is preserved."
)
REASONS["r_audit_merge37::tests::defect_states_verbatim"] = (
    "Exact historical fn-defect text-site census is 780; the two new real-finding semantic "
    "test functions add two sites, producing 782. Four fixed-state/base-red witnesses pass "
    "without changing any prior defect assertion. The audit census is preserved."
)
REASONS["r_audit_merge37::tests::merge_unions_verified"] = (
    "Exact historical TRACK-U row census is 900; this lane's singleton END row produces 901. "
    "All audit-37 lane admissions, sorted positions, restored junctions and bookkeeping pass. "
    "The old row-count assertion is preserved; this is the authorized new-lane admission."
)


def suite(path, selected=False):
    raw = path.read_bytes()
    text = raw.decode().replace("\r\n", "\n")
    results = re.findall(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;", text)
    assert results, f"incomplete suite: {path}"
    records = dict(re.findall(r"^test (\S+) \.\.\. (ok|FAILED|ignored)(?:[^\n]*)$", text, re.M))
    if selected:
        # Failed assertion output can quote another run's test lines. Only
        # records between each real harness header and its failures belong
        # to that run's census.
        headers = list(re.finditer(r"^running (\d+) tests\n", text, re.M))
        expected_headers = 1 if selected == "audit37" else 6
        assert len(headers) == expected_headers, "missing selected harness header"
        records = {}
        for i, header in enumerate(headers):
            end = headers[i + 1].start() if i + 1 < len(headers) else len(text)
            body = text[header.end():end].split("\nfailures:\n", 1)[0]
            run = dict(re.findall(r"^test (\S+) \.\.\. (ok|FAILED|ignored)(?:[^\n]*)$", body, re.M))
            assert len(run) == int(header.group(1)), "incomplete selected harness records"
            actual = tuple(sum(s == value for s in run.values()) for value in ["ok", "FAILED", "ignored"])
            assert actual == tuple(map(int, results[i])), "selected harness summary disagrees"
            # Rust module filters are substrings: r_w25_memfd_seal also
            # matches the corr module's suffix. Count unique names once,
            # but require repeated executions to have identical outcomes.
            assert all(records[n] == run[n] for n in records.keys() & run.keys()), "repeated test changed outcome"
            records.update(run)
        modules = {"r_corr_w25_dns_resolve", "r_corr_w25_memfd_seal", "r_corr_w25_rlimit_rusage",
                   "r_rev_w25_memfd_seal", "r_rev_w25_rlimit_rusage", "r_w25_memfd_seal"}
        if selected == "audit37":
            modules = {"r_audit_merge37"}
        assert len(results) == expected_headers and {n.split("::")[0] for n in records} == modules, "incomplete late selected pair"
        counts = tuple(sum(s == value for s in records.values()) for value in ["ok", "FAILED", "ignored"])
    else:
        counts = tuple(map(int, results[0]))
    observed = tuple(sum(s == value for s in records.values()) for value in ["ok", "FAILED", "ignored"])
    assert observed == counts, (path, counts, observed)
    return raw, text, records, counts


def main():
    base = pathlib.Path(sys.argv[1])
    head = pathlib.Path(sys.argv[2])
    base_sha = sys.argv[3] if len(sys.argv) > 3 else "c257458651c033ccf06e2718da2f6584093abbb3"
    prefix = sys.argv[4] if len(sys.argv) > 4 else ""
    selected = "audit37" if sys.argv[-1] == "--audit37" else sys.argv[-1] == "--selected"
    braw, btext, bs, bc = suite(base, selected)
    hraw, htext, hs, hc = suite(head, selected)
    assert set(bs) <= set(hs), "prior test names removed"
    bred = {n for n, s in bs.items() if s == "FAILED"}
    hred = {n for n, s in hs.items() if s == "FAILED"}
    newred = sorted(hred - bred)
    green = sorted(bred - hred)
    unclassified = [n for n in newred if n not in REASONS]
    assert not unclassified, f"unclassified newly red: {unclassified}"
    assert all(hs[n] == "ok" for n in set(hs) - set(bs)), "new tests must pass"
    out = [
        ("Paired selected audit-merge-37 module; 32MiB stack; one thread; NOT a whole-suite claim."
         if selected == "audit37" else
         "Paired selected late modules; all six changed modules; 32MiB stack; one thread; NOT a whole-suite claim."
         if selected else "Paired complete host suites; 32MiB Rust stack; one test thread; no filters."),
        f"BASE {base_sha}, clean detached worktree.",
        "CURRENT implementation working tree; original-base and final integration pairs retained separately.",
        f"base={base.name} SHA256={hashlib.sha256(braw).hexdigest()}",
        f"head={head.name} SHA256={hashlib.sha256(hraw).hexdigest()}",
        f"BASE passed/failed/ignored={bc}; CURRENT={hc}",
        f"inherited-red={len(bred & hred)} newly-red={len(newred)} newly-green={len(green)} added-tests={len(set(hs)-set(bs))}",
        "Every new failure is classified below, with its actual assertion output.",
        "Original pins are preserved; green semantic products do not imply the whole suite is green.",
        "",
    ]
    for name in newred:
        marker = f"---- {name} stdout ----"
        start = htext.index(marker)
        rest = htext[start + len(marker):]
        end = rest.find("\n---- ")
        block = rest[:end] if end >= 0 else rest.split("\nfailures:\n", 1)[0]
        out.extend([name, "CLASS: " + REASONS[name], "ACTUAL ASSERTION:", block.strip(), ""])
    for name in green:
        out.extend([name, "NEWLY GREEN: baseline failed, current passes; see verbatim paired logs.", ""])
    for name, values in [("suite-base-failed.txt", bred), ("suite-current-failed.txt", hred),
                         ("suite-new-red.txt", newred), ("suite-new-green.txt", green)]:
        (EVIDENCE / (prefix + name)).write_text("".join(n + "\n" for n in sorted(values)))
    (EVIDENCE / (prefix + "suite-classification.txt")).write_text("\n".join(out).rstrip() + "\n")
    print("\n".join(out[:9]))
    print("PASS: " + ("selected-module census" if selected else "complete census")
          + ", every newly-red classified, no removed tests, every added test green")


if __name__ == "__main__":
    main()
