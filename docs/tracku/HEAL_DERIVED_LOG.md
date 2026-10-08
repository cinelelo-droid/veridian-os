# HEAL_DERIVED_LOG -- w25-heal-derived lane ledger

Mass-heal over the two derivation ambient classes in
docs/tracku/AMBIENT_RED.md: `verbatim-admit-drift` (223 catalog rows)
and `ledger-count` (380 catalog rows). Sibling lane
`w25-heal-mechanical` owns `merge-base-drift` +
`armed-literal-superseded`; mixed-class modules and the four
in-flight files were skipped per the disjoint-partition rule.

| row id | file | pin | old | live | result |
| --- | --- | --- | --- | --- | --- |
| r27_3::tests::service_mint_ordering_source_pin | kernel/tests/r01a-host/src/r27_3.rs | service_mint_ordering_source_pin | 5 | 7 | HEALED |
| r40_rev_corr::tests::citation_refreshed_to_handoff_327 | kernel/tests/r01a-host/src/r40_rev_corr.rs | citation_refreshed_to_handoff_327 | the entry.window needle no longer sits at handoff.rs:362 | nth(378) | HEALED |
| r41_corr::tests::clear_method_exact_match_and_first_wins_intact_source_probe | kernel/tests/r01a-host/src/r41_corr.rs | clear_method_exact_match_and_first_wins_intact_source_probe | the entry.window get_or_insert needle drifted off :362 | nth(378) | HEALED |
| r42_2::tests::published_counts_rederive_in_pin | kernel/tests/r01a-host/src/r42_2.rs | published_counts_rederive_in_pin | 248 | 250 | HEALED |
| r_audit_merge16_w1::tests::heal_n_am16_3_doc_cells_remapped | kernel/tests/r01a-host/src/r_audit_merge16_w1.rs | heal_n_am16_3_doc_cells_remapped | 0 | 380 | HEALED |
| r_audit_merge19::tests::heal_n_am19_1_decl_templates_restored | kernel/tests/r01a-host/src/r_audit_merge19.rs | heal_n_am19_1_decl_templates_restored | 7 | 6 | HEALED |
| r_audit_merge4::tests::central_table_at_merged_truth | kernel/tests/r01a-host/src/r_audit_merge4.rs | central_table_at_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_class3_corr::tests::recount_cells_corrective_truth | kernel/tests/r01a-host/src/r_class3_corr.rs | recount_cells_corrective_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_class_audit1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_class_audit1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_class_audit2::tests::recount_cells | kernel/tests/r01a-host/src/r_class_audit2.rs | recount_cells | (248, 161421, 645, 141) | 144 | HEALED |
| r_class_audit3::tests::recount_cells_unchanged | kernel/tests/r01a-host/src/r_class_audit3.rs | recount_cells_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_class_rev1::tests::recount_cells_unchanged | kernel/tests/r01a-host/src/r_class_rev1.rs | recount_cells_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_class_rev_corr_rev1::tests::recount_cells_unchanged | kernel/tests/r01a-host/src/r_class_rev_corr_rev1.rs | recount_cells_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_class_rrc_rev1::tests::recount_cells | kernel/tests/r01a-host/src/r_class_rrc_rev1.rs | recount_cells | (248, 161421, 645, 141) | 144 | HEALED |
| r_class_rrc_rev_c_rev1::tests::recount_cells | kernel/tests/r01a-host/src/r_class_rrc_rev_c_rev1.rs | recount_cells | (248, 161421, 645, 141) | 144 | HEALED |
| r_conf_r1_corr::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_conf_r1_corr.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_conf_r1_rev1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_conf_r1_rev1.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_conf_r2_corr::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_conf_r2_corr.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_conf_r2_rev1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_conf_r2_rev1.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_conf_rev::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_conf_rev.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_corr2_echo_gate_defaults::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr2_echo_gate_defaults.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_echo_gate_defaults::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_echo_gate_defaults.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_ipc_fase1::tracker_census | kernel/tests/r01a-host/src/r_corr_ipc_fase1.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w10_ddenv_effective_scope::tests::corr_tracker_census | kernel/tests/r01a-host/src/r_corr_w10_ddenv_effective_scope.rs | corr_tracker_census | 625 | 1_117 | HEALED |
| r_corr_w13_pci_hostbridge::tests::corr_rev3_malformed_ledger_consumed | kernel/tests/r01a-host/src/r_corr_w13_pci_hostbridge.rs | corr_rev3_malformed_ledger_consumed | 2 | 3 | HEALED |
| r_corr_w14_virtio_msix::tests::corr_rev3_vec_last_seeds_none | kernel/tests/r01a-host/src/r_corr_w14_virtio_msix.rs | corr_rev3_vec_last_seeds_none | 4 | 5 | HEALED |
| r_corr_w1_reclaim_thread::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w1_reclaim_thread.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w1_vmx_exec_kvm::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w1_vmx_exec_kvm.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w1_vmx_exec_kvm::tests::f1_gate_lock_order_and_irq_safety | kernel/tests/r01a-host/src/r_corr_w1_vmx_exec_kvm.rs | f1_gate_lock_order_and_irq_safety | 1 | 2 | HEALED |
| r_corr_w20_net_traffic::tests::corr_rev3_npf1_marked_uncommitted | kernel/tests/r01a-host/src/r_corr_w20_net_traffic.rs | corr_rev3_npf1_marked_uncommitted | 0 | 47 | HEALED |
| r_corr_w20_shell_interact::tests::corr_rev1_tracer_bounds_named | kernel/tests/r01a-host/src/r_corr_w20_shell_interact.rs | corr_rev1_tracer_bounds_named | the uwr gate moved -- re-audit the tracer bounds | heal (w25-heal-derived | HEALED |
| r_corr_w22_second_boot_bound::tests::corr_bookkeeping | kernel/tests/r01a-host/src/r_corr_w22_second_boot_bound.rs | corr_bookkeeping | 233 | 222 | HEALED |
| r_corr_w23_second_pass::tests::corr_bookkeeping | kernel/tests/r01a-host/src/r_corr_w23_second_pass.rs | corr_bookkeeping | 233 | 222 | HEALED |
| r_corr_w25_acct::tests::corr_scope_records_and_declared_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_acct.rs | corr_scope_records_and_declared_surfaces_only | ["tools/linux-guest/src/w25-acct-init.c", "tools/linux-guest/src/w25-acct-uart.h | [] | HEALED |
| r_corr_w25_epoll::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_epoll.rs | corr_scope_zero_production_bytes | ["tools/linux-guest/src/w25-epoll-uart.h"] | [] | HEALED |
| r_corr_w25_inotify::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_inotify.rs | corr_scope_zero_production_bytes | ["tools/linux-guest/pack-w25-inotify-initramfs.sh"] | [] | HEALED |
| r_corr_w25_mmap_fault::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_mmap_fault.rs | corr_scope_zero_production_bytes | ["tools/linux-guest/src/w25-mmap-init.c"] | [] | HEALED |
| r_corr_w25_ptrace::tests::corr_scope_persona_and_records_only | kernel/tests/r01a-host/src/r_corr_w25_ptrace.rs | corr_scope_persona_and_records_only | ["tools/linux-guest/src/w25-pthread-init.c", "tools/linux-guest/src/w25-ptrace-i | [] | HEALED |
| r_corr_w25_syslog_kmsg::tests::corr_scope_census_machinery_only | kernel/tests/r01a-host/src/r_corr_w25_syslog_kmsg.rs | corr_scope_census_machinery_only | ["tools/linux-guest/src/w25-kmsg-init.c"] | [] | HEALED |
| r_corr_w25_unix_socket::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_unix_socket.rs | corr_scope_zero_production_bytes | ["tools/linux-guest/src/w25-unix-init.c", "tools/linux-guest/src/w25-unix-uart.h | [] | HEALED |
| r_corr_w25_unshare::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_unshare.rs | corr_scope_declared_surfaces | ["tools/linux-guest/pack-w25-unshare-initramfs.sh"] | [] | HEALED |
| r_corr_w2_choreo_pool_headroom::tests::corr_lane_bookkeeping | kernel/tests/r01a-host/src/r_corr_w2_choreo_pool_headroom.rs | corr_lane_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w2_i3b_kvm_intel::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w2_i3b_kvm_intel.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w2_sharedframe_d1::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w2_sharedframe_d1.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w3_linux_guest_r2::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w3_linux_guest_r2.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w3_sharedframe_dma_bind::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w3_sharedframe_dma_bind.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w3_sharedframe_protect::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w3_sharedframe_protect.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w4_scheduler_mutex_leak::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w4_scheduler_mutex_leak.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w4_sharedframe_1gib::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w4_sharedframe_1gib.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w4_vcpu_sregs_live_write::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w4_vcpu_sregs_live_write.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w5_sharedframe_nested::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w5_sharedframe_nested.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w5_sharedframe_protect_leaf::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w5_sharedframe_protect_leaf.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w5_sharedframe_uc_iomem::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w5_sharedframe_uc_iomem.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w6_dma_bind_perms::tests::tracker_census | kernel/tests/r01a-host/src/r_corr_w6_dma_bind_perms.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w7_iommu_multi_device::tests::tracker_census | kernel/tests/r01a-host/src/r_corr_w7_iommu_multi_device.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w7_linux_guest_init::tests::tracker_census | kernel/tests/r01a-host/src/r_corr_w7_linux_guest_init.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w7_sf_dma_unbind::tests::tracker_census | kernel/tests/r01a-host/src/r_corr_w7_sf_dma_unbind.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w8_dma_bind_widen::tests::tracker_census | kernel/tests/r01a-host/src/r_corr_w8_dma_bind_widen.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w8_sparse_init_null::tests::tracker_census | kernel/tests/r01a-host/src/r_corr_w8_sparse_init_null.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_corr_w9_iommu_nested_shadow::tests::corr_tracker_census | kernel/tests/r01a-host/src/r_corr_w9_iommu_nested_shadow.rs | corr_tracker_census | 625 | 1_117 | HEALED |
| r_corr_w9_native_halt_console::tests::tracker_census | kernel/tests/r01a-host/src/r_corr_w9_native_halt_console.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_echo_bounds::tests::lane_bookkeeping_and_evidence_limits | kernel/tests/r01a-host/src/r_echo_bounds.rs | lane_bookkeeping_and_evidence_limits | 625 | 1_117 | HEALED |
| r_echo_envp_argc0::tests::lane_bookkeeping_and_evidence_limits | kernel/tests/r01a-host/src/r_echo_envp_argc0.rs | lane_bookkeeping_and_evidence_limits | 625 | 1_117 | HEALED |
| r_echo_readback_r1::tests::lane_bookkeeping_and_evidence_limits | kernel/tests/r01a-host/src/r_echo_readback_r1.rs | lane_bookkeeping_and_evidence_limits | 625 | 1_117 | HEALED |
| r_evid_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_evid_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_evid_corr::tests::slicers_terminate_indent_aware | kernel/tests/r01a-host/src/r_evid_corr.rs | slicers_terminate_indent_aware | 0 | 2 | HEALED |
| r_exit_status1::tests::recount_cells_lane_truth | kernel/tests/r01a-host/src/r_exit_status1.rs | recount_cells_lane_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_exit_status_r1_corr::tests::recount_cells_corrective_truth | kernel/tests/r01a-host/src/r_exit_status_r1_corr.rs | recount_cells_corrective_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_fp1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_fp1.rs | kernel_src_recount_unchanged | (248, 161421) | 166_284 | HEALED |
| r_fp1_corr::tests::kernel_src_recount_merged | kernel/tests/r01a-host/src/r_fp1_corr.rs | kernel_src_recount_merged | (248, 161421) | 166_284 | HEALED |
| r_fp_rev1::tests::kernel_src_zero_drift_recount | kernel/tests/r01a-host/src/r_fp_rev1.rs | kernel_src_zero_drift_recount | (248, 161421) | 166_284 | HEALED |
| r_g17::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g17.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g18::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g18.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g18_r1_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g18_r1_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g18_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g18_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g19::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g19.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g20::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g20.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g21::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g21.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g22::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g22.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g22_r1_corr::tests::kernel_src_zero_drift | kernel/tests/r01a-host/src/r_g22_r1_corr.rs | kernel_src_zero_drift | (248, 161421, 645, 141) | 144 | HEALED |
| r_g22_r1_corr_rev1::tests::kernel_src_zero_drift | kernel/tests/r01a-host/src/r_g22_r1_corr_rev1.rs | kernel_src_zero_drift | (248, 161421, 645, 141) | 144 | HEALED |
| r_g22_r2_corr::tests::kernel_src_zero_drift | kernel/tests/r01a-host/src/r_g22_r2_corr.rs | kernel_src_zero_drift | (248, 161421, 645, 141) | 144 | HEALED |
| r_g22_r2_corr_rev1::tests::kernel_src_zero_drift | kernel/tests/r01a-host/src/r_g22_r2_corr_rev1.rs | kernel_src_zero_drift | (248, 161421, 645, 141) | 144 | HEALED |
| r_g22_r3_corr::tests::kernel_src_zero_drift | kernel/tests/r01a-host/src/r_g22_r3_corr.rs | kernel_src_zero_drift | (248, 161421, 645, 141) | 144 | HEALED |
| r_g22_rev1::tests::kernel_src_zero_drift | kernel/tests/r01a-host/src/r_g22_rev1.rs | kernel_src_zero_drift | (248, 161421, 645, 141) | 144 | HEALED |
| r_g23::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g23.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g24::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g24.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g25::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g25.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g26::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g26.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_g27::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_g27.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_iommu_r1_corr::tests::mechanical_recount_cells | kernel/tests/r01a-host/src/r_iommu_r1_corr.rs | mechanical_recount_cells | (248, 161421, 645, 141) | 144 | HEALED |
| r_iommu_rev1::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_iommu_rev1.rs | kernel_src_recount_cell | (248, 161421, 645, 141) | 144 | HEALED |
| r_ipc_fase1::tests::bookkeeping_lane_row_docs_sidecar_and_sorted_inserts | kernel/tests/r01a-host/src/r_ipc_fase1.rs | bookkeeping_lane_row_docs_sidecar_and_sorted_inserts | this decl must be the lib.rs END row | pub mod r_w25_heal_derived; | HEALED |
| r_ipc_fase2::tests::bookkeeping_lane_row_docs_sidecar_and_sorted_inserts | kernel/tests/r01a-host/src/r_ipc_fase2.rs | bookkeeping_lane_row_docs_sidecar_and_sorted_inserts | this decl must be the lib.rs END row | pub mod r_w25_heal_derived; | HEALED |
| r_ipc_fase3::tests::bookkeeping_lane_row_docs_sidecar_and_sorted_inserts | kernel/tests/r01a-host/src/r_ipc_fase3.rs | bookkeeping_lane_row_docs_sidecar_and_sorted_inserts | this decl must be the lib.rs END row | pub mod r_w25_heal_derived; | HEALED |
| r_ipc_fase4::tests::bookkeeping_lane_row_docs_sidecar_and_sorted_inserts | kernel/tests/r01a-host/src/r_ipc_fase4.rs | bookkeeping_lane_row_docs_sidecar_and_sorted_inserts | this decl must be the lib.rs END row | pub mod r_w25_heal_derived; | HEALED |
| r_ipc_fase5::tests::bookkeeping_lane_record_complete | kernel/tests/r01a-host/src/r_ipc_fase5.rs | bookkeeping_lane_record_complete | r_ipc_fase5 must be the LAST decl at lib.rs END | pub mod r_w25_heal_derived; | HEALED |
| r_ipc_fase6::tests::bookkeeping_lane_record_complete | kernel/tests/r01a-host/src/r_ipc_fase6.rs | bookkeeping_lane_record_complete | r_ipc_fase6 must be the LAST decl at lib.rs END | pub mod r_w25_heal_derived; | HEALED |
| r_kvcache_corr::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_kvcache_corr.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_kvcache_r1_corr::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_kvcache_r1_corr.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_kvcache_r1_rev::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_kvcache_r1_rev.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_kvcache_r2_corr::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_kvcache_r2_corr.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_kvcache_r2_rev1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_kvcache_r2_rev1.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_kvcache_r3_corr::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_kvcache_r3_corr.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_kvcache_rev1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_kvcache_rev1.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_llm_audit1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_llm_audit1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_llm_r2_corr::tests::merged_recount_cells_at_truth | kernel/tests/r01a-host/src/r_llm_r2_corr.rs | merged_recount_cells_at_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_lo_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_lo_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_mm_audit1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_mm_audit1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_mm_corr1::tests::recount_cells_at_this_head | kernel/tests/r01a-host/src/r_mm_corr1.rs | recount_cells_at_this_head | (248, 161421, 645, 141) | 144 | HEALED |
| r_mm_rrc_rev1::tests::closures_hold_at_head | kernel/tests/r01a-host/src/r_mm_rrc_rev1.rs | closures_hold_at_head | 8 | 6 | HEALED |
| r_mtcore_r1_corr::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_mtcore_r1_corr.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_mtcore_rev1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_mtcore_rev1.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_pci_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_pci_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_pci_rev1_corr::tests::mechanical_recount_cells | kernel/tests/r01a-host/src/r_pci_rev1_corr.rs | mechanical_recount_cells | (248, 161421, 645, 141) | 144 | HEALED |
| r_pdpt_corr::tests::recount_cells_remeasured | kernel/tests/r01a-host/src/r_pdpt_corr.rs | recount_cells_remeasured | (248, 161421, 645, 141) | 144 | HEALED |
| r_pdpt_rev1::tests::recount_cells_unchanged | kernel/tests/r01a-host/src/r_pdpt_rev1.rs | recount_cells_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_plat_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_plat_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_plat_wire1::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_plat_wire1.rs | kernel_src_recount_cell | (248, 161421, 645, 141) | 144 | HEALED |
| r_plat_wire2::tests::mechanical_recount_cells | kernel/tests/r01a-host/src/r_plat_wire2.rs | mechanical_recount_cells | (248, 161421, 645, 141) | 144 | HEALED |
| r_plat_wire2_rev::tests::mechanical_recount_cells | kernel/tests/r01a-host/src/r_plat_wire2_rev.rs | mechanical_recount_cells | (248, 161421, 645, 141) | 144 | HEALED |
| r_plat_wire_r1_corr::tests::mechanical_recount_cells | kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs | mechanical_recount_cells | (248, 161421, 645, 141) | 144 | HEALED |
| r_plat_wire_rev1::tests::recount_merged_truth | kernel/tests/r01a-host/src/r_plat_wire_rev1.rs | recount_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_rev2_corr_echo_gate_defaults::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev2_corr_echo_gate_defaults.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_echo_gate_chain::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_echo_gate_chain.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_exp_irq::tests::tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_exp_irq.rs | tracker_census_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_ipc_fase2::tests::tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_ipc_fase2.rs | tracker_census_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_ipc_fase3::tests::tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_ipc_fase3.rs | tracker_census_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_ipc_fase4::tests::rev_ipc4_bookkeeping_and_census | kernel/tests/r01a-host/src/r_rev_ipc_fase4.rs | rev_ipc4_bookkeeping_and_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_ipc_fase5::tests::rev_ipc5_bookkeeping_and_census | kernel/tests/r01a-host/src/r_rev_ipc_fase5.rs | rev_ipc5_bookkeeping_and_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_ipc_fase6::tests::rev_ipc6_bookkeeping | kernel/tests/r01a-host/src/r_rev_ipc_fase6.rs | rev_ipc6_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_registry_2_r1::tests::sound_audit_pins_sharp_census_held | kernel/tests/r01a-host/src/r_rev_registry_2_r1.rs | sound_audit_pins_sharp_census_held | 625 | heal (w25-heal-derived | HEALED |
| r_rev_tcg_echo_readback_1::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_tcg_echo_readback_1.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_user_elf_args::tests::census_cells_at_post_review_truth | kernel/tests/r01a-host/src/r_rev_user_elf_args.rs | census_cells_at_post_review_truth | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w10_ddenv::tests::rev_tracker_census | kernel/tests/r01a-host/src/r_rev_w10_ddenv.rs | rev_tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w10_guest_tick::tests::rev_bookkeeping_end_and_census | kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs | rev_bookkeeping_end_and_census | 1026 | heal (w25-heal-derived | HEALED |
| r_rev_w14_virtio_msix::tests::deliver_funnel_sole_door | kernel/tests/r01a-host/src/r_rev_w14_virtio_msix.rs | deliver_funnel_sole_door | 5 | 7 | HEALED |
| r_rev_w15_blk_mount::tests::census_wiring_rederived | kernel/tests/r01a-host/src/r_rev_w15_blk_mount.rs | census_wiring_rederived | 2 | 3 | HEALED |
| r_rev_w15_halt_wake::tests::park_service_debits_identical_quantum | kernel/tests/r01a-host/src/r_rev_w15_halt_wake.rs | park_service_debits_identical_quantum | 3 | 4 | HEALED |
| r_rev_w15_net_bind::tests::wire_and_script_machinery_rederived | kernel/tests/r01a-host/src/r_rev_w15_net_bind.rs | wire_and_script_machinery_rederived | 2 | 3 | HEALED |
| r_rev_w17_inject_starvation::tests::demote_block_on_both_commit_arms | kernel/tests/r01a-host/src/r_rev_w17_inject_starvation.rs | demote_block_on_both_commit_arms | 2 | 4 | HEALED |
| r_rev_w17_inject_starvation::tests::starvation_bound_verified | kernel/tests/r01a-host/src/r_rev_w17_inject_starvation.rs | starvation_bound_verified | 5 | 7 | HEALED |
| r_rev_w1_dma_unmap_tcg::tests::review_evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w1_dma_unmap_tcg.rs | review_evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w1_linux_guest_kvm::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w1_linux_guest_kvm.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w1_vmx_exec_kvm::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w1_vmx_exec_kvm.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w25_sched::tests::impl_bookkeeping_verbatim | kernel/tests/r01a-host/src/r_rev_w25_sched.rs | impl_bookkeeping_verbatim | TRACK-U tail does not admit a successor row | impl_bookkeeping_verbatim | HEALED |
| r_rev_w2_choreo_pool_headroom::tests::rev_lane_bookkeeping | kernel/tests/r01a-host/src/r_rev_w2_choreo_pool_headroom.rs | rev_lane_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w2_i3b_kvm_intel::tests::review_bookkeeping | kernel/tests/r01a-host/src/r_rev_w2_i3b_kvm_intel.rs | review_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w2_sharedframe_d1::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w2_sharedframe_d1.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w2_vcpu_sregs_72::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w2_vcpu_sregs_72.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w3_linux_guest_r2::tests::review_bookkeeping | kernel/tests/r01a-host/src/r_rev_w3_linux_guest_r2.rs | review_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w3_sharedframe_2mib::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w3_sharedframe_2mib.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w3_sharedframe_2mib::tests::tracker_census | kernel/tests/r01a-host/src/r_rev_w3_sharedframe_2mib.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w3_sharedframe_dma_bind::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w3_sharedframe_dma_bind.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w3_sharedframe_protect::tests::tracker_census_and_ledger_row | kernel/tests/r01a-host/src/r_rev_w3_sharedframe_protect.rs | tracker_census_and_ledger_row | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w4_bzimage_consumer::tests::tracker_census_and_ledger_row | kernel/tests/r01a-host/src/r_rev_w4_bzimage_consumer.rs | tracker_census_and_ledger_row | 714 | heal (w25-heal-derived | HEALED |
| r_rev_w4_scheduler_mutex_leak::tests::review_bookkeeping | kernel/tests/r01a-host/src/r_rev_w4_scheduler_mutex_leak.rs | review_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w4_sharedframe_1gib::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w4_sharedframe_1gib.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w4_sharedframe_1gib::tests::tracker_census | kernel/tests/r01a-host/src/r_rev_w4_sharedframe_1gib.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w4_vcpu_sregs_live_write::tests::review_bookkeeping | kernel/tests/r01a-host/src/r_rev_w4_vcpu_sregs_live_write.rs | review_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w5_sharedframe_nested::tests::tracker_census | kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w5_sharedframe_protect_leaf::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w5_sharedframe_protect_leaf.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w5_sharedframe_protect_leaf::tests::tracker_census | kernel/tests/r01a-host/src/r_rev_w5_sharedframe_protect_leaf.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w5_sharedframe_rights_narrowing::tests::tracker_census | kernel/tests/r01a-host/src/r_rev_w5_sharedframe_rights_narrowing.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w5_sharedframe_uc_iomem::tests::rev_amendment_and_wire_surface | kernel/tests/r01a-host/src/r_rev_w5_sharedframe_uc_iomem.rs | rev_amendment_and_wire_surface | 161421 | 166_284 | HEALED |
| r_rev_w5_sharedframe_uc_iomem::tests::tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w5_sharedframe_uc_iomem.rs | tracker_census_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w6_dma_bind_perms::tests::tracker_census | kernel/tests/r01a-host/src/r_rev_w6_dma_bind_perms.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w6_gmem_large_map::tests::tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w6_gmem_large_map.rs | tracker_census_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w6_sf_dma_program::tests::bookkeeping | kernel/tests/r01a-host/src/r_rev_w6_sf_dma_program.rs | bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w7_iommu_multi_device::tests::rev_dispatch_census_and_wire_shape | kernel/tests/r01a-host/src/r_rev_w7_iommu_multi_device.rs | rev_dispatch_census_and_wire_shape | 93 | 95 | HEALED |
| r_rev_w7_iommu_multi_device::tests::tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w7_iommu_multi_device.rs | tracker_census_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w7_linux_guest_init::tests::bookkeeping | kernel/tests/r01a-host/src/r_rev_w7_linux_guest_init.rs | bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w7_sf_dma_unbind::tests::bookkeeping | kernel/tests/r01a-host/src/r_rev_w7_sf_dma_unbind.rs | bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w8_dma_bind_widen::tests::tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w8_dma_bind_widen.rs | tracker_census_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w8_sparse_init_null::tests::rev_tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w8_sparse_init_null.rs | rev_tracker_census_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_rev_w9_iommu_nested_shadow::tests::rev_tracker_census | kernel/tests/r01a-host/src/r_rev_w9_iommu_nested_shadow.rs | rev_tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_shared_audit1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_shared_audit1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_shared_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_shared_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_shared_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_shared_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_shell_rev1::tests::re_aims_and_kernel_src_zero_drift | kernel/tests/r01a-host/src/r_shell_rev1.rs | re_aims_and_kernel_src_zero_drift | (248, 161421) | 166_284 | HEALED |
| r_shellverbs_rev1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_shellverbs_rev1.rs | kernel_src_recount_unchanged | (248, 161421, 645, 141) | 144 | HEALED |
| r_u23::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_u23.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_u25::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_u25.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_u26::tests::u26_lib_end_and_recount | kernel/tests/r01a-host/src/r_u26.rs | u26_lib_end_and_recount | (248, 161421, 645, 141) | 144 | HEALED |
| r_u27::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_u27.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_u28::tests::u28_lib_end_and_recount | kernel/tests/r01a-host/src/r_u28.rs | u28_lib_end_and_recount | (248, 161421, 645, 141) | 144 | HEALED |
| r_u29::tests::u29_lib_end_and_recount | kernel/tests/r01a-host/src/r_u29.rs | u29_lib_end_and_recount | (248, 161421, 645, 141) | 144 | HEALED |
| r_u2::tests::kernel_recount_measured | kernel/tests/r01a-host/src/r_u2.rs | kernel_recount_measured | (248, 161421, 645, 141) | 144 | HEALED |
| r_u31::tests::u31_lib_end_and_recount | kernel/tests/r01a-host/src/r_u31.rs | u31_lib_end_and_recount | (248, 161421, 645, 141) | 144 | HEALED |
| r_u32::tests::u32_lib_end_and_recount | kernel/tests/r01a-host/src/r_u32.rs | u32_lib_end_and_recount | (248, 161421) | 166_284 | HEALED |
| r_u38::tests::u38_kernel_recount | kernel/tests/r01a-host/src/r_u38.rs | u38_kernel_recount | (248, 161421, 645, 141) | 144 | HEALED |
| r_u39::tests::u39_kernel_recount | kernel/tests/r01a-host/src/r_u39.rs | u39_kernel_recount | (248, 161421, 645, 141) | 144 | HEALED |
| r_u40::tests::u40_kernel_recount | kernel/tests/r01a-host/src/r_u40.rs | u40_kernel_recount | (248, 161421, 645, 141) | 144 | HEALED |
| r_u4::tests::kernel_recount_measured | kernel/tests/r01a-host/src/r_u4.rs | kernel_recount_measured | (248, 161421, 645, 141) | 144 | HEALED |
| r_u5::tests::kernel_recount_measured | kernel/tests/r01a-host/src/r_u5.rs | kernel_recount_measured | (248, 161421, 645, 141) | 144 | HEALED |
| r_urt_corr::tests::kernel_src_recount_unchanged_by_lane | kernel/tests/r01a-host/src/r_urt_corr.rs | kernel_src_recount_unchanged_by_lane | (248, 161421) | 166_284 | HEALED |
| r_urt_r1_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_urt_r1_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_urt_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_urt_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfs2_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfs2_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfs2_rev1::tests::kernel_src_zero_drift_recount | kernel/tests/r01a-host/src/r_vfs2_rev1.rs | kernel_src_zero_drift_recount | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfs3_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfs3_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfs3_rev1::tests::escape_census_and_recount_merged_truth | kernel/tests/r01a-host/src/r_vfs3_rev1.rs | escape_census_and_recount_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfs_corr1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfs_corr1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfs_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfs_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfscore_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfscore_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfscore_r1_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfscore_r1_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfscore_r1_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfscore_r1_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfscore_r2_corr::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfscore_r2_corr.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vfscore_rev1::tests::recount_cells_merged_truth | kernel/tests/r01a-host/src/r_vfscore_rev1.rs | recount_cells_merged_truth | (248, 161421, 645, 141) | 144 | HEALED |
| r_vmm_corr::tests::f_vmm_1_2_field_writers_censused_latch_bound | kernel/tests/r01a-host/src/r_vmm_corr.rs | f_vmm_1_2_field_writers_censused_latch_bound | 1 | 4 | HEALED |
| r_w10_ddenv_effective_scope::tests::tracker_census | kernel/tests/r01a-host/src/r_w10_ddenv_effective_scope.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w10_guest_tick::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w10_guest_tick.rs | evidence_and_bookkeeping | 1008 | heal (w25-heal-derived | HEALED |
| r_w11_hpet_ioapic::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w11_hpet_ioapic.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w12_pit_rtc::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w12_pit_rtc.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w12_virtio_net::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w12_virtio_net.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w13_pci_hostbridge::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w13_pci_hostbridge.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w13_pic_8259::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w13_pic_8259.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w13_uart16550_rx::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w13_uart16550_rx.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w13_virtio_rng::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w13_virtio_rng.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w14_console_echo::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w14_console_echo.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w14_virtio_msix::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w14_virtio_msix.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w15_initramfs_console::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w15_initramfs_console.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w15_net_bind::tests::census_dispatch_and_done_anchors | kernel/tests/r01a-host/src/r_w15_net_bind.rs | census_dispatch_and_done_anchors | 2 | 3 | HEALED |
| r_w17_inject_starvation::tests::exception_priority_present | kernel/tests/r01a-host/src/r_w17_inject_starvation.rs | exception_priority_present | 2 | 4 | HEALED |
| r_w18_syscall_census::tests::walk_anchors_hold | kernel/tests/r01a-host/src/r_w18_syscall_census.rs | walk_anchors_hold | 0 | 2 | HEALED |
| r_w1_dma_unmap_tcg::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w1_dma_unmap_tcg.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w1_linux_guest_kvm::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w1_linux_guest_kvm.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w1_reclaim_thread::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w1_reclaim_thread.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w1_vmx_exec_kvm::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w1_vmx_exec_kvm.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w25_fileio_persist::tests::per_gen_feed_machinery | kernel/tests/r01a-host/src/r_w25_fileio_persist.rs | per_gen_feed_machinery | 2 | 4 | HEALED |
| r_w2_choreo_pool_headroom::tests::lane_bookkeeping | kernel/tests/r01a-host/src/r_w2_choreo_pool_headroom.rs | lane_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w2_i3b_kvm_intel::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w2_i3b_kvm_intel.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w2_sharedframe_d1::tests::tracker_census | kernel/tests/r01a-host/src/r_w2_sharedframe_d1.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w2_vcpu_sregs_72::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w2_vcpu_sregs_72.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w3_linux_guest_r2::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w3_linux_guest_r2.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w3_sharedframe_2mib::tests::tracker_census | kernel/tests/r01a-host/src/r_w3_sharedframe_2mib.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w3_sharedframe_dma_bind::tests::tracker_census | kernel/tests/r01a-host/src/r_w3_sharedframe_dma_bind.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w3_sharedframe_protect::tests::tracker_census | kernel/tests/r01a-host/src/r_w3_sharedframe_protect.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w4_scheduler_mutex_leak::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w4_scheduler_mutex_leak.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w4_sharedframe_1gib::tests::tracker_census | kernel/tests/r01a-host/src/r_w4_sharedframe_1gib.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w4_vcpu_sregs_live_write::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w4_vcpu_sregs_live_write.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w5_sharedframe_nested::tests::tracker_census | kernel/tests/r01a-host/src/r_w5_sharedframe_nested.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w5_sharedframe_protect_leaf::tests::tracker_census | kernel/tests/r01a-host/src/r_w5_sharedframe_protect_leaf.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w5_sharedframe_rights_narrowing::tests::tracker_census | kernel/tests/r01a-host/src/r_w5_sharedframe_rights_narrowing.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w6_dma_bind_perms::tests::tracker_census | kernel/tests/r01a-host/src/r_w6_dma_bind_perms.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w6_gmem_large_map::tests::tracker_census | kernel/tests/r01a-host/src/r_w6_gmem_large_map.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w6_sf_dma_program::tests::tracker_census | kernel/tests/r01a-host/src/r_w6_sf_dma_program.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w7_iommu_multi_device::tests::tracker_census | kernel/tests/r01a-host/src/r_w7_iommu_multi_device.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w7_linux_guest_init::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w7_linux_guest_init.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w7_sf_dma_unbind::tests::tracker_census | kernel/tests/r01a-host/src/r_w7_sf_dma_unbind.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w8_dma_bind_widen::tests::tracker_census | kernel/tests/r01a-host/src/r_w8_dma_bind_widen.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w8_sparse_init_null::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w8_sparse_init_null.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_w9_iommu_nested_shadow::tests::tracker_census | kernel/tests/r01a-host/src/r_w9_iommu_nested_shadow.rs | tracker_census | 625 | heal (w25-heal-derived | HEALED |
| r_w9_native_halt_console::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w9_native_halt_console.rs | evidence_and_bookkeeping | 625 | heal (w25-heal-derived | HEALED |
| r_wave4_corr::tests::kernel_recount_measured | kernel/tests/r01a-host/src/r_wave4_corr.rs | kernel_recount_measured | (248, 161421, 645, 141) | 144 | HEALED |
| r_wave5_corr::tests::kernel_src_recount_at_lane_truth | kernel/tests/r01a-host/src/r_wave5_corr.rs | kernel_src_recount_at_lane_truth | (248, 161421, 645, 141) | 144 | HEALED |
| g8_hugepage::tests::vmm_huge_surface | kernel/tests/r01a-host/src/g8_hugepage.rs | vmm_huge_surface | map_huge_page missing alloc_zeroed_table | - | deferred: needle-not-in-live |
| r20_c2n1::tests::c2n1_production_wiring_is_pinned_by_source | kernel/tests/r01a-host/src/r20_c2n1.rs | c2n1_production_wiring_is_pinned_by_source | destroy_vspace tombstones the root | - | deferred: misc-failure-shape |
| r29_5::tests::driver_domains_windows_in_bounds_and_disjoint | kernel/tests/r01a-host/src/r29_5.rs | driver_domains_windows_in_bounds_and_disjoint | declared slot 4096 (byte 20141) exceeds the radix-12 root | - | deferred: misc-failure-shape |
| r34_6::tests::door_conditions_the_unstamp_on_released_held | kernel/tests/r01a-host/src/r34_6.rs | door_conditions_the_unstamp_on_released_held | dma_map_and_record refuses on a cleared iommu_domain (m-35-2: stamp+bdf in one h | - | deferred: misc-failure-shape |
| r36_6::tests::stamped_unarmed_entry_is_disarmed_and_map_revalidates | kernel/tests/r01a-host/src/r36_6.rs | stamped_unarmed_entry_is_disarmed_and_map_revalidates | dma_map_and_record reads stamp+bdf in one hold | - | deferred: misc-failure-shape |
| r39_2_corr::tests::retire_paths_release_through_space_source_probe | kernel/tests/r01a-host/src/r39_2_corr.rs | retire_paths_release_through_space_source_probe | iommu/mod.rs missing: let removed = domain | - | deferred: needle-not-in-live |
| r41_1::tests::run_gate_asymmetry | kernel/tests/r01a-host/src/r41_1.rs | run_gate_asymmetry | run lost the A3 refusal | - | deferred: needle-not-in-live |
| r41_corr::tests::stale_window_defect_shape_demonstrated | kernel/tests/r01a-host/src/r41_corr.rs | stale_window_defect_shape_demonstrated | record W2: WindowConflict | - | deferred: misc-failure-shape |
| r42_2::tests::arch_subsplits_verbatim_and_rederived | kernel/tests/r01a-host/src/r42_2.rs | arch_subsplits_verbatim_and_rederived | 112 | 121 | deferred: needle-not-in-live |
| r42_2::tests::per_cluster_table_sums_and_rederives | kernel/tests/r01a-host/src/r42_2.rs | per_cluster_table_sums_and_rederives | 373 | 336 | deferred: pin-wrong |
| r42_6::tests::inventory_counts_rederive_in_pin | kernel/tests/r01a-host/src/r42_6.rs | inventory_counts_rederive_in_pin | 248 | 250 | deferred: pin-wrong |
| r_audit_door2::tests::scope_line_census_exact | kernel/tests/r01a-host/src/r_audit_door2.rs | scope_line_census_exact | 2261 | 2318 | deferred: needle-not-in-live |
| r_audit_merge10::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge10.rs | merge_unions_verified | 139 | 116 | deferred: pin-wrong |
| r_audit_merge11::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge11.rs | merge_unions_verified | 139 | 116 | deferred: pin-wrong |
| r_audit_merge12::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge12.rs | merge_unions_verified | 139 | 116 | deferred: pin-wrong |
| r_audit_merge13::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge13.rs | merge_unions_verified | 139 | 116 | deferred: pin-wrong |
| r_audit_merge14::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge14.rs | merge_unions_verified | 139 | 116 | deferred: pin-wrong |
| r_audit_merge16_w1::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge16_w1.rs | merge_unions_verified | semantic union lost the intst-clear write | - | deferred: needle-not-in-live |
| r_audit_merge17_w1::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge17_w1.rs | merge_unions_verified | semantic union lost the halt-swallow intst clear | - | deferred: needle-not-in-live |
| r_audit_merge18::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge18.rs | merge_unions_verified | 1 | 2 | deferred: pin-wrong |
| r_audit_merge19::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge19.rs | merge_unions_verified | union lost the w17r_drain counter | - | deferred: needle-not-in-live |
| r_audit_merge20::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge20.rs | merge_unions_verified | 4 | 3 | deferred: needle-not-in-live |
| r_audit_merge2::tests::disjunct_admission_census_exact | kernel/tests/r01a-host/src/r_audit_merge2.rs | disjunct_admission_census_exact | 38 | 39 | deferred: needle-not-in-live |
| r_audit_merge35::tests::defect_states_verbatim | kernel/tests/r01a-host/src/r_audit_merge35.rs | defect_states_verbatim | 726 | 1080 | deferred: needle-not-in-live |
| r_audit_merge35::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge35.rs | merge_unions_verified | 880 | 1117 | deferred: pin-wrong |
| r_audit_merge36::tests::defect_states_verbatim | kernel/tests/r01a-host/src/r_audit_merge36.rs | defect_states_verbatim | 741 | 1080 | deferred: needle-not-in-live |
| r_audit_merge36::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge36.rs | merge_unions_verified | 885 | 1117 | deferred: pin-wrong |
| r_audit_merge4::tests::marker_provenance | kernel/tests/r01a-host/src/r_audit_merge4.rs | marker_provenance | r_rev_w25_tcp_listen.rs uses the central table with no Re-aim marker | - | deferred: misc-failure-shape |
| r_audit_merge6::tests::repair_merges_verified | kernel/tests/r01a-host/src/r_audit_merge6.rs | repair_merges_verified | conflict marker residual in TRACK-U-NATIVE-USERLAND.md | - | deferred: misc-failure-shape |
| r_audit_merge8::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge8.rs | merge_unions_verified | 139 | 116 | deferred: pin-wrong |
| r_audit_merge9::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge9.rs | merge_unions_verified | 139 | 116 | deferred: pin-wrong |
| r_boot_rev1::tests::rev1_f_boot_rev_1_2_recount_prose_drift | kernel/tests/r01a-host/src/r_boot_rev1.rs | rev1_f_boot_rev_1_2_recount_prose_drift | 48 | 47 | deferred: needle-not-in-live |
| r_boot_rev1::tests::rev1_recount_mechanical | kernel/tests/r01a-host/src/r_boot_rev1.rs | rev1_recount_mechanical | 248 | 250 | deferred: pin-wrong |
| r_class_audit2::tests::class_census_counts | kernel/tests/r01a-host/src/r_class_audit2.rs | class_census_counts | 1387 | 1400 | deferred: needle-not-in-live |
| r_cnode_audit1::tests::census_counts_and_constants | kernel/tests/r01a-host/src/r_cnode_audit1.rs | census_counts_and_constants | 16663 | 17165 | deferred: pin-wrong |
| r_cnode_audit1::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_cnode_audit1.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_cnode_rev1::tests::recount_and_cluster_cells | kernel/tests/r01a-host/src/r_cnode_rev1.rs | recount_and_cluster_cells | 16663 | 17165 | deferred: pin-wrong |
| r_comp_rev1::tests::rev1_recount_mechanical | kernel/tests/r01a-host/src/r_comp_rev1.rs | rev1_recount_mechanical | 248 | 250 | deferred: pin-wrong |
| r_corr_deep_audit2::tests::corr_da4_svm_modelonly_same_partition | kernel/tests/r01a-host/src/r_corr_deep_audit2.rs | corr_da4_svm_modelonly_same_partition | ModelOnly arm touched the tail | - | deferred: misc-failure-shape |
| r_corr_deep_audit::tests::corr_da2_blocked_retry_reinserts_front | kernel/tests/r01a-host/src/r_corr_deep_audit.rs | corr_da2_blocked_retry_reinserts_front | requeue lost let lost = (*vcpu).staged_inject_tail.remove( | - | deferred: needle-not-in-live |
| r_corr_ipc_fase0::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_ipc_fase0.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: needle-not-in-live |
| r_corr_w12_pit_rtc::tests::corr_bookkeeping | kernel/tests/r01a-host/src/r_corr_w12_pit_rtc.rs | corr_bookkeeping | 625 | 1117 | deferred: needle-not-in-live |
| r_corr_w13_guest_oom::tests::corr_rev5_stage_span_comment_now_live | kernel/tests/r01a-host/src/r_corr_w13_guest_oom.rs | corr_rev5_stage_span_comment_now_live | assertion failed: tail_comment.contains("93") && tail_comment.contains("3989") | - | deferred: misc-failure-shape |
| r_corr_w14_userfault_thread7::tests::corr_rev1_depth_bound_mechanical | kernel/tests/r01a-host/src/r_corr_w14_userfault_thread7.rs | corr_rev1_depth_bound_mechanical | assertion failed: w.contains("DOMAIN_STACK_BUDGET: u64 = 8 * 4096") | - | deferred: misc-failure-shape |
| r_corr_w15_exception_delivery::tests::corr_rev1_gmap_drop_counted | kernel/tests/r01a-host/src/r_corr_w15_exception_delivery.rs | corr_rev1_gmap_drop_counted | leg missing recs: [GpaRec; 64] | - | deferred: needle-not-in-live |
| r_corr_w15_exception_delivery::tests::corr_rev3_bound_numbers_rederived | kernel/tests/r01a-host/src/r_corr_w15_exception_delivery.rs | corr_rev3_bound_numbers_rederived | TRACK-U-NATIVE-USERLAND.md still quotes 33,856 | - | deferred: misc-failure-shape |
| r_corr_w15_exception_delivery::tests::corr_rev4_unhandled_48_named | kernel/tests/r01a-host/src/r_corr_w15_exception_delivery.rs | corr_rev4_unhandled_48_named | leg missing w15_vec30_injects += 1; | - | deferred: needle-not-in-live |
| r_corr_w15_syscall_delivery::tests::corr_rev1_failed_rip_read_skips_the_census | kernel/tests/r01a-host/src/r_corr_w15_syscall_delivery.rs | corr_rev1_failed_rip_read_skips_the_census | the banned unwrap_or(0) RIP read is gone file-wide (the frozen r_rev_w15_init_ru | - | deferred: misc-failure-shape |
| r_corr_w15_syscall_delivery::tests::corr_rev4_reflect_debit_gated_on_commit | kernel/tests/r01a-host/src/r_corr_w15_syscall_delivery.rs | corr_rev4_reflect_debit_gated_on_commit | 6 | 8 | deferred: pin-wrong |
| r_corr_w16_intx_isr::tests::corr_rev1_every_commit_names_the_door_state | kernel/tests/r01a-host/src/r_corr_w16_intx_isr.rs | corr_rev1_every_commit_names_the_door_state | commit site at byte 1231673 carries no door-state token | - | deferred: misc-failure-shape |
| r_corr_w17_clean_reboot::tests::corr_rev1_commit_drains_kernel_parks | kernel/tests/r01a-host/src/r_corr_w17_clean_reboot.rs | corr_rev1_commit_drains_kernel_parks | commit window lost drain token staged_inject | - | deferred: needle-not-in-live |
| r_corr_w17_clean_reboot::tests::corr_rev1_drain_bound_covers_queue_depth | kernel/tests/r01a-host/src/r_corr_w17_clean_reboot.rs | corr_rev1_drain_bound_covers_queue_depth | census lost the drain field | - | deferred: needle-not-in-live |
| r_corr_w20_net_traffic::tests::corr_rev2_arp_cause_is_ordering | kernel/tests/r01a-host/src/r_corr_w20_net_traffic.rs | corr_rev2_arp_cause_is_ordering | the one-shot drain bound moved | - | deferred: needle-not-in-live |
| r_corr_w21_cf9_reset::tests::corr_scope_is_test_domain | kernel/tests/r01a-host/src/r_corr_w21_cf9_reset.rs | corr_scope_is_test_domain | "vmm_smoke/src/linux_leg.rs" | "" | deferred: frozen-diffset-window |
| r_corr_w21_console_open::tests::corr_rev3_transient_rdai_window_closed | kernel/tests/r01a-host/src/r_corr_w21_console_open.rs | corr_rev3_transient_rdai_window_closed | 10 | 18 | deferred: needle-not-in-live |
| r_corr_w22_blk_persist::tests::corr_rev1_census_verbs_named_as_bound | kernel/tests/r01a-host/src/r_corr_w22_blk_persist.rs | corr_rev1_census_verbs_named_as_bound | F-W22BP-REV-1: row still carries "w22 b2 in=3 rsec=17" | - | deferred: misc-failure-shape |
| r_corr_w22_second_boot_bound::tests::corr_rev3_exit_census_is_exits | kernel/tests/r01a-host/src/r_corr_w22_second_boot_bound.rs | corr_rev3_exit_census_is_exits | TRACK-U row still claims the string-count figure | - | deferred: misc-failure-shape |
| r_corr_w22_second_boot_bound::tests::corr_rev4_row_census_matches_pins | kernel/tests/r01a-host/src/r_corr_w22_second_boot_bound.rs | corr_rev4_row_census_matches_pins | TRACK-U row still asserts '6 tests' | - | deferred: misc-failure-shape |
| r_corr_w22_virtio_console::tests::corr_rev2_tracku_count_rederived | kernel/tests/r01a-host/src/r_corr_w22_virtio_console.rs | corr_rev2_tracku_count_rederived | TRACK-U w22 row must name 10 tests | - | deferred: misc-failure-shape |
| r_corr_w22_virtio_console::tests::corr_rev3_transitional_mislabel_gone | kernel/tests/r01a-host/src/r_corr_w22_virtio_console.rs | corr_rev3_transitional_mislabel_gone | 0 | 1 | deferred: pin-wrong |
| r_corr_w23_tcp_handshake::tests::corr_rev3_endpoint_blind_arms_named | kernel/tests/r01a-host/src/r_corr_w23_tcp_handshake.rs | corr_rev3_endpoint_blind_arms_named | the SYN arm no longer re-learns the endpoint blindly | - | deferred: needle-not-in-live |
| r_corr_w24_ap_bringup_bound::tests::corr_scope_is_test_domain | kernel/tests/r01a-host/src/r_corr_w24_ap_bringup_bound.rs | corr_scope_is_test_domain | ["vmm_smoke/src/linux_leg/smp_entry.rs"] | [] | deferred: frozen-diffset-window |
| r_corr_w24_http_fetch::tests::corr_scope_is_test_domain | kernel/tests/r01a-host/src/r_corr_w24_http_fetch.rs | corr_scope_is_test_domain | "vmm_smoke/src/linux_leg.rs" | "" | deferred: frozen-diffset-window |
| r_corr_w24_multi_conn::tests::corr_scope_is_test_domain | kernel/tests/r01a-host/src/r_corr_w24_multi_conn.rs | corr_scope_is_test_domain | ["vmm_smoke/src/linux_leg.rs"] | [] | deferred: frozen-diffset-window |
| r_corr_w25_chroot_pivot::tests::corr_scope_comment_only_surfaces | kernel/tests/r01a-host/src/r_corr_w25_chroot_pivot.rs | corr_scope_comment_only_surfaces | ["tools/linux-guest/src/w25-chroot-init.c", "tools/linux-guest/src/w25-chroot-ua | [] | deferred: pin-wrong |
| r_corr_w25_file_mmap::tests::corr_scope_records_and_test_domain | kernel/tests/r01a-host/src/r_corr_w25_file_mmap.rs | corr_scope_records_and_test_domain | ["vmm_smoke/src/linux_leg.rs"] | [] | deferred: frozen-diffset-window |
| r_corr_w25_fork_exec::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_fork_exec.rs | corr_scope_zero_production_bytes | ["vmm_smoke/src/linux_leg.rs"] | [] | deferred: frozen-diffset-window |
| r_corr_w25_mount_fs::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_mount_fs.rs | corr_scope_zero_production_bytes | ["tools/linux-guest/pack-w25-mount-initramfs.sh", "tools/linux-guest/src/w25-mou | [] | deferred: pin-wrong |
| r_corr_w25_posix_mq::tests::corr_rev2_stale_needle_not_live | kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs | corr_rev2_stale_needle_not_live | the am32 census no longer tracks the live literal | - | deferred: needle-not-in-live |
| r_corr_w25_posix_mq::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs | corr_scope_record_surfaces_only | ["tools/linux-guest/src/w25-mq-init.c"] | [] | deferred: pin-wrong |
| r_corr_w25_sched::tests::corr_rev2_mods_rows_sorted_admit | kernel/tests/r01a-host/src/r_corr_w25_sched.rs | corr_rev2_mods_rows_sorted_admit | MODS successor of the sched seat is "r_w25_sched_affinity", /* Re-aim (w25-sched | - | deferred: misc-failure-shape |
| r_corr_w25_signal_delivery::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_signal_delivery.rs | corr_scope_zero_production_bytes | ["vmm_smoke/src/linux_leg.rs"] | [] | deferred: frozen-diffset-window |
| r_corr_w25_tcp_listen::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_tcp_listen.rs | corr_scope_zero_production_bytes | ["vmm_smoke/src/linux_leg.rs"] | [] | deferred: frozen-diffset-window |
| r_corr_w25_timerfd::tests::corr_scope_records_and_mode_only | kernel/tests/r01a-host/src/r_corr_w25_timerfd.rs | corr_scope_records_and_mode_only | ["tools/linux-guest/pack-w25-timerfd-initramfs.sh"] | [] | deferred: pin-wrong |
| r_corr_w25_udp_datagram::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_udp_datagram.rs | corr_scope_zero_production_bytes | ["vmm_smoke/src/linux_leg.rs"] | [] | deferred: frozen-diffset-window |
| r_corr_w3_sharedframe_2mib::tests::census_cells_recounted | kernel/tests/r01a-host/src/r_corr_w3_sharedframe_2mib.rs | census_cells_recounted | 161421 | 166284 | deferred: pin-wrong |
| r_corr_w3_sharedframe_2mib::tests::f_rev1_split_arm_refuses_user_half | kernel/tests/r01a-host/src/r_corr_w3_sharedframe_2mib.rs | f_rev1_split_arm_refuses_user_half | pte_huge arm missing | - | deferred: needle-not-in-live |
| r_corr_w4_bzimage_consumer::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w4_bzimage_consumer.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w5_sharedframe_nested::tests::f1_r014_cluster_cells_reaimed | kernel/tests/r01a-host/src/r_corr_w5_sharedframe_nested.rs | f1_r014_cluster_cells_reaimed | 19095 | 18593 | deferred: pin-wrong |
| r_corr_w5_sharedframe_protect_leaf::tests::f1_r014_total_reaimed_at_live_recount | kernel/tests/r01a-host/src/r_corr_w5_sharedframe_protect_leaf.rs | f1_r014_total_reaimed_at_live_recount | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w5_sharedframe_rights_narrowing::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w5_sharedframe_rights_narrowing.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w6_dma_bind_perms::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w6_dma_bind_perms.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w6_gmem_large_map::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w6_gmem_large_map.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w6_sf_dma_program::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w6_sf_dma_program.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w7_linux_guest_init::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w7_linux_guest_init.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w7_sf_dma_unbind::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w7_sf_dma_unbind.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w8_dma_bind_widen::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w8_dma_bind_widen.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w8_sparse_init_null::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w8_sparse_init_null.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_corr_w9_native_halt_console::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_corr_w9_native_halt_console.rs | evidence_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_evid1::tests::fn_body_over_slice_terminator_census | kernel/tests/r01a-host/src/r_evid1.rs | fn_body_over_slice_terminator_census | 59 | 62 | deferred: needle-not-in-live |
| r_exit_status_r1_rev1::tests::recount_cells_base_truth | kernel/tests/r01a-host/src/r_exit_status_r1_rev1.rs | recount_cells_base_truth | (248, 161421, 645, 141) | (250, 166284, 732, 144) | deferred: pin-wrong |
| r_exit_status_r2_corr::tests::recount_cells_unchanged | kernel/tests/r01a-host/src/r_exit_status_r2_corr.rs | recount_cells_unchanged | (248, 161421, 645, 141) | (250, 166284, 732, 144) | deferred: pin-wrong |
| r_exit_status_rev1::tests::recount_cells_base_truth | kernel/tests/r01a-host/src/r_exit_status_rev1.rs | recount_cells_base_truth | (248, 161421, 645, 141) | (250, 166284, 732, 144) | deferred: pin-wrong |
| r_exp_irq::tests::census_cells_and_bookkeeping | kernel/tests/r01a-host/src/r_exp_irq.rs | census_cells_and_bookkeeping | 102 | 104 | deferred: pin-wrong |
| r_exp_revoke::tests::census_cells_match_live_recount | kernel/tests/r01a-host/src/r_exp_revoke.rs | census_cells_match_live_recount | 161421 | 166284 | deferred: pin-wrong |
| r_ext_cpuid_msr_policy::tests::source_scope_excludes_sibling_mechanisms_and_kernel_abi | kernel/tests/r01a-host/src/r_ext_cpuid_msr_policy.rs | source_scope_excludes_sibling_mechanisms_and_kernel_abi | assertion failed: git(&["diff", BASE, "--", "kernel/src", "shared", "libveridian | - | deferred: misc-failure-shape |
| r_ext_reset_correctness::tests::current_reset_commit_has_no_kernel_reset_operation | kernel/tests/r01a-host/src/r_ext_reset_correctness.rs | current_reset_commit_has_no_kernel_reset_operation | assertion failed: !abi.contains("SYS_VM_RESET") | - | deferred: misc-failure-shape |
| r_ext_smp_ipi::tests::lane_admissions_are_at_end_and_evidence_is_ascii | kernel/tests/r01a-host/src/r_ext_smp_ipi.rs | lane_admissions_are_at_end_and_evidence_is_ascii | assertion failed: ledger.lines().last().unwrap().starts_with("/ ext-smp-ipi /") | - | deferred: misc-failure-shape |
| r_ext_virtq_correctness::tests::census_module_rows_stage_and_scope | kernel/tests/r01a-host/src/r_ext_virtq_correctness.rs | census_module_rows_stage_and_scope | 901 | 1060 | deferred: pin-wrong |
| r_ext_vmcs_state::tests::bookkeeping_and_evidence_are_ascii | kernel/tests/r01a-host/src/r_ext_vmcs_state.rs | bookkeeping_and_evidence_are_ascii | assertion failed: lib.trim_end().ends_with("pub mod r_ext_vmcs_state;") | - | deferred: misc-failure-shape |
| r_i_audit1::tests::a_i1_2_elf_file_bounds_anchors | kernel/tests/r01a-host/src/r_i_audit1.rs | a_i1_2_elf_file_bounds_anchors | tar member bound changed | - | deferred: misc-failure-shape |
| r_init_audit1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_init_audit1.rs | kernel_src_recount_unchanged | 248 | 250 | deferred: pin-wrong |
| r_init_corr1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_init_corr1.rs | kernel_src_recount_unchanged | 248 | 250 | deferred: pin-wrong |
| r_init_corr1::tests::zero_wire_op_census | kernel/tests/r01a-host/src/r_init_corr1.rs | zero_wire_op_census | 129 | 131 | deferred: pin-wrong |
| r_init_r1_corr::tests::kernel_src_recount_at_lane_truth | kernel/tests/r01a-host/src/r_init_r1_corr.rs | kernel_src_recount_at_lane_truth | 248 | 250 | deferred: pin-wrong |
| r_init_r1_corr::tests::zero_wire_census | kernel/tests/r01a-host/src/r_init_r1_corr.rs | zero_wire_census | 129 | 131 | deferred: needle-not-in-live |
| r_init_rev1::tests::kernel_src_recount_unchanged | kernel/tests/r01a-host/src/r_init_rev1.rs | kernel_src_recount_unchanged | 248 | 250 | deferred: pin-wrong |
| r_init_rev1::tests::zero_wire_census | kernel/tests/r01a-host/src/r_init_rev1.rs | zero_wire_census | 129 | 131 | deferred: pin-wrong |
| r_iommu_audit1::tests::census_counts_and_constants | kernel/tests/r01a-host/src/r_iommu_audit1.rs | census_counts_and_constants | 597 | 616 | deferred: pin-wrong |
| r_iommu_audit1::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_iommu_audit1.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_iommu_corr::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_iommu_corr.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_lo_audit1::tests::census_counts_and_constants | kernel/tests/r01a-host/src/r_lo_audit1.rs | census_counts_and_constants | 422 | 427 | deferred: pin-wrong |
| r_lo_audit1::tests::f_lo_1_1_user_space_limit_aliases_kernel_half | kernel/tests/r01a-host/src/r_lo_audit1.rs | f_lo_1_1_user_space_limit_aliases_kernel_half | assertion failed: body.contains("Split 2 MiB huge page into 512") | - | deferred: misc-failure-shape |
| r_lo_audit1::tests::f_lo_1_3_reserved_va_collision_clobber | kernel/tests/r01a-host/src/r_lo_audit1.rs | f_lo_1_3_reserved_va_collision_clobber | assertion failed: huge.contains("already mapped") | - | deferred: misc-failure-shape |
| r_lo_audit1::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_lo_audit1.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_lo_corr::tests::f_lo_1_1_one_bound_extent_checked_belt | kernel/tests/r01a-host/src/r_lo_corr.rs | f_lo_1_1_one_bound_extent_checked_belt | pub fn map_page_no_flush( missing the kernel-half belt | - | deferred: needle-not-in-live |
| r_lo_corr::tests::f_lo_1_2_wx_refused_at_mint | kernel/tests/r01a-host/src/r_lo_corr.rs | f_lo_1_2_wx_refused_at_mint | assertion failed: mp.contains("panic!") && mp.contains("W^X violation") | - | deferred: misc-failure-shape |
| r_lo_corr::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_lo_corr.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_lo_rev1::tests::axis3_belt_at_leaf_both_map_paths | kernel/tests/r01a-host/src/r_lo_rev1.rs | axis3_belt_at_leaf_both_map_paths | pub fn map_page_no_flush( missing the kernel-half belt | - | deferred: needle-not-in-live |
| r_mem_audit1::tests::f_mem_1_1_destroy_never_scrubs_mapping_records | kernel/tests/r01a-host/src/r_mem_audit1.rs | f_mem_1_1_destroy_never_scrubs_mapping_records | assertion failed: body.contains("note_vspace_destroyed(root, tombstone_generatio | - | deferred: misc-failure-shape |
| r_mem_audit1::tests::vspace_ops_conformant_anchors | kernel/tests/r01a-host/src/r_mem_audit1.rs | vspace_ops_conformant_anchors | assertion failed: map.contains("self.map_page_no_flush(virt,phys,flags)?") | - | deferred: misc-failure-shape |
| r_mem_r1_corr::tests::rev1_1_incarnation_plumbing_end_to_end | kernel/tests/r01a-host/src/r_mem_r1_corr.rs | rev1_1_incarnation_plumbing_end_to_end | incarnation plumbing missing `pubfnvspace_registration_state_at(root:PhysAddr,ge | - | deferred: needle-not-in-live |
| r_mem_r1_corr::tests::rev1_2_consult_and_op_share_the_hold | kernel/tests/r01a-host/src/r_mem_r1_corr.rs | rev1_2_consult_and_op_share_the_hold | called `Option::unwrap()` on a `None` value | - | deferred: misc-failure-shape |
| r_mem_rev1::tests::rev1_2_consult_walk_toctou_anchors | kernel/tests/r01a-host/src/r_mem_rev1.rs | rev1_2_consult_walk_toctou_anchors | called `Option::unwrap()` on a `None` value | - | deferred: misc-failure-shape |
| r_mem_rev1::tests::rev1_5_midwalk_err_leak_anchors | kernel/tests/r01a-host/src/r_mem_rev1.rs | rev1_5_midwalk_err_leak_anchors | called `Option::unwrap()` on a `None` value | - | deferred: misc-failure-shape |
| r_mem_rev1::tests::verified_recount_cells_rederive | kernel/tests/r01a-host/src/r_mem_rev1.rs | verified_recount_cells_rederive | (248, 161421, 645, 141) | (250, 166284, 732, 144) | deferred: needle-not-in-live |
| r_mm_audit1::tests::cluster_census_measured | kernel/tests/r01a-host/src/r_mm_audit1.rs | cluster_census_measured | (2232, 26, 11) | (2635, 27, 11) | deferred: needle-not-in-live |
| r_mm_audit1::tests::f_mm_1_2_mmio_install_no_invalidation | kernel/tests/r01a-host/src/r_mm_audit1.rs | f_mm_1_2_mmio_install_no_invalidation | map_mmio_region's no-flush install moved | - | deferred: needle-not-in-live |
| r_mm_corr1::tests::f_mm_1_2_mmio_install_shootdown_covered | kernel/tests/r01a-host/src/r_mm_corr1.rs | f_mm_1_2_mmio_install_shootdown_covered | map_mmio_region's no-flush install moved | - | deferred: needle-not-in-live |
| r_mm_rev1::tests::census_map_page_no_flush_sites | kernel/tests/r01a-host/src/r_mm_rev1.rs | census_map_page_no_flush_sites | 8 | 6 | deferred: needle-not-in-live |
| r_mm_rev1::tests::closure_1_2_kernel_shootdown | kernel/tests/r01a-host/src/r_mm_rev1.rs | closure_1_2_kernel_shootdown | assertion failed: mm.contains("MMIO_SHOOTDOWN_CHUNK: usize = 32") | - | deferred: misc-failure-shape |
| r_mm_rev1::tests::closure_1_3_pdpt_ps_refuse | kernel/tests/r01a-host/src/r_mm_rev1.rs | closure_1_3_pdpt_ps_refuse | PS refuse arm present | - | deferred: misc-failure-shape |
| r_mm_rev1::tests::finding_1_2_expect_parity | kernel/tests/r01a-host/src/r_mm_rev1.rs | finding_1_2_expect_parity | a rollback arm (install / shootdown) lost its whole-install rollback | - | deferred: needle-not-in-live |
| r_mm_rrc_rev1::tests::finding_4_chunk_granular_rollback | kernel/tests/r01a-host/src/r_mm_rrc_rev1.rs | finding_4_chunk_granular_rollback | 2 | 0 | deferred: needle-not-in-live |
| r_pci_audit1::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_pci_audit1.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_pci_corr::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_pci_corr.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_pdpt_corr::tests::carry1_map_huge_page_arm_verbatim | kernel/tests/r01a-host/src/r_pdpt_corr.rs | carry1_map_huge_page_arm_verbatim | map_huge_page lost the verbatim F-MM-1-3 PDPT-PS arm | - | deferred: needle-not-in-live |
| r_pdpt_corr::tests::carry1_walker_census_all_armed | kernel/tests/r01a-host/src/r_pdpt_corr.rs | carry1_walker_census_all_armed | the F-MM-1-3 Err arm missing between `pub fn map_page_no_flush(` .. `/// Map a s | - | deferred: needle-not-in-live |
| r_pdpt_rev1::tests::carry1_arms_verbatim_ordered_and_counted | kernel/tests/r01a-host/src/r_pdpt_rev1.rs | carry1_arms_verbatim_ordered_and_counted | if!PageTable::pte_present(pdpt.entries[pdpt_idx]) not found | - | deferred: needle-not-in-live |
| r_pdpt_rev1::tests::checked_arithmetic_on_leaf_paths | kernel/tests/r01a-host/src/r_pdpt_rev1.rs | checked_arithmetic_on_leaf_paths | the huge-leaf split lost checked arithmetic | - | deferred: needle-not-in-live |
| r_pdpt_rev1::tests::every_descend_armed_in_order | kernel/tests/r01a-host/src/r_pdpt_rev1.rs | every_descend_armed_in_order | pte_huge(pdpt.entries[pdpt_idx]) missing in `pub fn map_page_no_flush(` slice | - | deferred: needle-not-in-live |
| r_pdpt_rev1::tests::kernel_src_pdpt_surface_census | kernel/tests/r01a-host/src/r_pdpt_rev1.rs | kernel_src_pdpt_surface_census | 10 | 11 | deferred: needle-not-in-live |
| r_pdpt_rev1::tests::wx_and_noexec_on_huge_mints | kernel/tests/r01a-host/src/r_pdpt_rev1.rs | wx_and_noexec_on_huge_mints | pd.entries[pd_idx]= not found | - | deferred: needle-not-in-live |
| r_plat_audit1::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_plat_audit1.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_plat_corr::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_plat_corr.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_plat_wire_rev1::tests::walk_bounded_validate_first_seen | kernel/tests/r01a-host/src/r_plat_wire_rev1.rs | walk_bounded_validate_first_seen | next-pointer advance | - | deferred: misc-failure-shape |
| r_rev_probe_death_siblings::tests::reaim_census | kernel/tests/r01a-host/src/r_rev_probe_death_siblings.rs | reaim_census | 116 | 139 | deferred: pin-wrong |
| r_rev_slot_498::tests::slot_499_census_independent | kernel/tests/r01a-host/src/r_rev_slot_498.rs | slot_499_census_independent | init-root slot-499 surface grew (5 token hits) ? re-run the census | - | deferred: misc-failure-shape |
| r_rev_ts2_r3::tests::sound_census_cells_and_reaim_marks | kernel/tests/r01a-host/src/r_rev_ts2_r3.rs | sound_census_cells_and_reaim_marks | 625 | 1117 | deferred: needle-not-in-live |
| r_rev_w10_guest_tick::tests::rev_kernel_census_rederived | kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs | rev_kernel_census_rederived | (250, 165086, 733, 144) | (250, 166284, 732, 144) | deferred: needle-not-in-live |
| r_rev_w11_hpet_ioapic::tests::rev_leg_wiring_if_gate_door_anchors | kernel/tests/r01a-host/src/r_rev_w11_hpet_ioapic.rs | rev_leg_wiring_if_gate_door_anchors | linux_leg.rs missing vm_inject_interrupt(vm_cptr, W9_IRQ_VECTOR as u8) | - | deferred: needle-not-in-live |
| r_rev_w11_hpet_ioapic::tests::rev_tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w11_hpet_ioapic.rs | rev_tracker_census_and_bookkeeping | 625 | 1117 | deferred: needle-not-in-live |
| r_rev_w13_pci_hostbridge::tests::census_literals_rederived | kernel/tests/r01a-host/src/r_rev_w13_pci_hostbridge.rs | census_literals_rederived | 625 | 1117 | deferred: pin-wrong |
| r_rev_w13_uart16550_rx::tests::census_literals_rederived | kernel/tests/r01a-host/src/r_rev_w13_uart16550_rx.rs | census_literals_rederived | 625 | 1117 | deferred: pin-wrong |
| r_rev_w13_uart16550_rx::tests::leg_wiring_single_door_rederived | kernel/tests/r01a-host/src/r_rev_w13_uart16550_rx.rs | leg_wiring_single_door_rederived | drain rides the door | - | deferred: misc-failure-shape |
| r_rev_w13_virtio_rng::tests::census_literals_rederived | kernel/tests/r01a-host/src/r_rev_w13_virtio_rng.rs | census_literals_rederived | 625 | 1117 | deferred: pin-wrong |
| r_rev_w14_virtio_msix::tests::census_literals_rederived | kernel/tests/r01a-host/src/r_rev_w14_virtio_msix.rs | census_literals_rederived | 625 | 1117 | deferred: pin-wrong |
| r_rev_w15_blk_mount::tests::dsdt_empty_scope_stub | kernel/tests/r01a-host/src/r_rev_w15_blk_mount.rs | dsdt_empty_scope_stub | DSDT stub shape | - | deferred: misc-failure-shape |
| r_rev_w15_halt_wake::tests::lib_rs_marker_repair_and_union_admits | kernel/tests/r01a-host/src/r_rev_w15_halt_wake.rs | lib_rs_marker_repair_and_union_admits | conflict markers remain in lib.rs | - | deferred: misc-failure-shape |
| r_rev_w15_halt_wake::tests::wake_pick_order_if_gate_and_commit | kernel/tests/r01a-host/src/r_rev_w15_halt_wake.rs | wake_pick_order_if_gate_and_commit | pick order: park.lapic.pending_ipi() after gate/prior | - | deferred: misc-failure-shape |
| r_rev_w15_halt_wake::tests::zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w15_halt_wake.rs | zero_production_bytes | kernel/src or shared/src carries w15 bytes: kernel/src/arch/x86_64/vmx.rs | - | deferred: misc-failure-shape |
| r_rev_w15_net_bind::tests::bookkeeping_rederived | kernel/tests/r01a-host/src/r_rev_w15_net_bind.rs | bookkeeping_rederived | 625 | 1117 | deferred: pin-wrong |
| r_rev_w16_intx_isr::tests::mechanisms_verbatim | kernel/tests/r01a-host/src/r_rev_w16_intx_isr.rs | mechanisms_verbatim | missing | - | deferred: needle-not-in-live |
| r_rev_w16_intx_isr::tests::starvation_free_by_shape | kernel/tests/r01a-host/src/r_rev_w16_intx_isr.rs | starvation_free_by_shape | assertion failed: drain.contains("w15_inj_in_flight = true;\n break;") | - | deferred: misc-failure-shape |
| r_rev_w16_nohz_broadcast::tests::inject_mechanism_rederived | kernel/tests/r01a-host/src/r_rev_w16_nohz_broadcast.rs | inject_mechanism_rederived | vmxrun missing let pending = (*vm).irq_injection.pending_vector.take(); | - | deferred: needle-not-in-live |
| r_rev_w16_unsafe_docs::tests::census_recount_independent | kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs | census_recount_independent | 248 | 250 | deferred: needle-not-in-live |
| r_rev_w16_unsafe_docs::tests::deferred_rows_markerless | kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs | deferred_rows_markerless | DEFERRED row kernel/src/vm.rs:2711 does not resolve to an unsafe site | - | deferred: misc-failure-shape |
| r_rev_w16_unsafe_docs::tests::lane_coverage_480 | kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs | lane_coverage_480 | 480 | 261 | deferred: needle-not-in-live |
| r_rev_w16_unsafe_docs::tests::marker_census_recount | kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs | marker_census_recount | 585 | 599 | deferred: needle-not-in-live |
| r_rev_w16_unsafe_docs::tests::sweep_reconcile_numbers | kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs | sweep_reconcile_numbers | (72, 588, 1) | (73, 658, 1) | deferred: pin-wrong |
| r_rev_w17_cfg_decode_garbage::tests::bar_high_dword_slot_verified | kernel/tests/r01a-host/src/r_rev_w17_cfg_decode_garbage.rs | bar_high_dword_slot_verified | pci.rs lost if self.bar_probe[owner] { | - | deferred: needle-not-in-live |
| r_rev_w17_cfg_decode_garbage::tests::bar_slot_census_verified | kernel/tests/r01a-host/src/r_rev_w17_cfg_decode_garbage.rs | bar_slot_census_verified | pci.rs lost return Ok(false); // unimplemented BAR | - | deferred: needle-not-in-live |
| r_rev_w17_cfg_decode_garbage::tests::n_w17cg_rev4_partial_bar_write_raw_merge | kernel/tests/r01a-host/src/r_rev_w17_cfg_decode_garbage.rs | n_w17cg_rev4_partial_bar_write_raw_merge | arm gate changed -- re-review the note | - | deferred: misc-failure-shape |
| r_rev_w17_cfg_decode_garbage::tests::probe_arm_window_verified | kernel/tests/r01a-host/src/r_rev_w17_cfg_decode_garbage.rs | probe_arm_window_verified | cfg_write lost if size == 4 { | - | deferred: needle-not-in-live |
| r_rev_w17_clean_reboot::tests::mechanism_verbatim_at_merge_tip | kernel/tests/r01a-host/src/r_rev_w17_clean_reboot.rs | mechanism_verbatim_at_merge_tip | linux_leg.rs lost const W17R_MAX_RESETS: u64 = 2; | - | deferred: needle-not-in-live |
| r_rev_w17_inject_starvation::tests::n_w17is_rev1_modelonly_tail_is_dead_letter | kernel/tests/r01a-host/src/r_rev_w17_inject_starvation.rs | n_w17is_rev1_modelonly_tail_is_dead_letter | ModelOnly arm touched the tail -- N-1 stale, re-review | - | deferred: misc-failure-shape |
| r_rev_w17_inject_starvation::tests::pending_preserve_verified | kernel/tests/r01a-host/src/r_rev_w17_inject_starvation.rs | pending_preserve_verified | vmxrun.rs lost let pending = (*vm).irq_injection.pending_vector.take(); | - | deferred: needle-not-in-live |
| r_rev_w17_inject_starvation::tests::review_bookkeeping | kernel/tests/r01a-host/src/r_rev_w17_inject_starvation.rs | review_bookkeeping | production byte touched: kernel/src/arch/x86_64/interrupts.rs | - | deferred: misc-failure-shape |
| r_rev_w17_inject_starvation::tests::union_semantics_intact | kernel/tests/r01a-host/src/r_rev_w17_inject_starvation.rs | union_semantics_intact | vmxrun.rs lost guest_intst & !0xf | - | deferred: needle-not-in-live |
| r_rev_w17_userspace_bind::tests::arbitration_pick_consume_verified | kernel/tests/r01a-host/src/r_rev_w17_userspace_bind.rs | arbitration_pick_consume_verified | park due | - | deferred: misc-failure-shape |
| r_rev_w17_userspace_bind::tests::dsdt_pci0_hand_decoded | kernel/tests/r01a-host/src/r_rev_w17_userspace_bind.rs | dsdt_pci0_hand_decoded | 155 | 168 | deferred: needle-not-in-live |
| r_rev_w17_userspace_bind::tests::named_bounds_verified | kernel/tests/r01a-host/src/r_rev_w17_userspace_bind.rs | named_bounds_verified | fragment must not enable virtio-rng | - | deferred: misc-failure-shape |
| r_rev_w17_userspace_bind::tests::scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w17_userspace_bind.rs | scope_zero_production_bytes | acpi.rs must carry the grown DSDT | - | deferred: misc-failure-shape |
| r_rev_w18_syscall_census::tests::tsc_deadline_boundary_rederived | kernel/tests/r01a-host/src/r_rev_w18_syscall_census.rs | tsc_deadline_boundary_rederived | lapic model missing && guest_tsc() >= self.tsc_deadline | - | deferred: needle-not-in-live |
| r_rev_w19_reset_trampoline::tests::cascade_structure_rederived | kernel/tests/r01a-host/src/r_rev_w19_reset_trampoline.rs | cascade_structure_rederived | arm missing w19_deliver_verdict(&gmap, vcpu_cptr, vec8) | - | deferred: needle-not-in-live |
| r_rev_w21_arp_resolve::tests::wire_stages_only_on_observed_solicitation | kernel/tests/r01a-host/src/r_rev_w21_arp_resolve.rs | wire_stages_only_on_observed_solicitation | linux_leg.rs missing pend: [[u8; 256]; 4] | - | deferred: needle-not-in-live |
| r_rev_w21_cf9_reset::tests::commit_arm_hygiene_rederived | kernel/tests/r01a-host/src/r_rev_w21_cf9_reset.rs | commit_arm_hygiene_rederived | linux_leg lost let armed = *pin_slot != 0; | - | deferred: needle-not-in-live |
| r_rev_w21_cf9_reset::tests::door_semantics_rederived | kernel/tests/r01a-host/src/r_rev_w21_cf9_reset.rs | door_semantics_rederived | linux_leg lost const W17R_MAX_RESETS: u64 = 2; | - | deferred: needle-not-in-live |
| r_rev_w21_console_open::tests::staged_door_gate_and_fifo_rederived | kernel/tests/r01a-host/src/r_rev_w21_console_open.rs | staged_door_gate_and_fifo_rederived | 9 | 17 | deferred: needle-not-in-live |
| r_rev_w22_blk_persist::tests::defect_m_w22bp_rev1_tracku_b2_census | kernel/tests/r01a-host/src/r_rev_w22_blk_persist.rs | defect_m_w22bp_rev1_tracku_b2_census | F-W22BP-REV-1: TRACK-U row still carries "w22 b2 in=3 rsec=17" -- the committed  | - | deferred: pin-wrong |
| r_rev_w22_second_boot_bound::tests::defect_n_w22sbb_rev3_exit_census_is_exits | kernel/tests/r01a-host/src/r_rev_w22_second_boot_bound.rs | defect_n_w22sbb_rev3_exit_census_is_exits | TRACK-U row still claims 4,106 same-rip exits | - | deferred: misc-failure-shape |
| r_rev_w22_second_boot_bound::tests::defect_n_w22sbb_rev4_row_census_matches_pins | kernel/tests/r01a-host/src/r_rev_w22_second_boot_bound.rs | defect_n_w22sbb_rev4_row_census_matches_pins | TRACK-U row still asserts '6 tests' while the pin file carries 7 green tests (ti | - | deferred: misc-failure-shape |
| r_rev_w23_irq_storm::tests::fix_gating_all_outcome_classes | kernel/tests/r01a-host/src/r_rev_w23_irq_storm.rs | fix_gating_all_outcome_classes | ioapic_guest.rs lost pub fn peek_pending(&self) -> Option<(u8, u8)> | - | deferred: needle-not-in-live |
| r_rev_w23_irq_storm::tests::zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w23_irq_storm.rs | zero_production_bytes | rev lane authored production bytes: init/src/loader.rs | - | deferred: frozen-diffset-window |
| r_rev_w23_post_userspace::tests::zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs | zero_production_bytes | rev lane authored production bytes: tools/linux-guest/src/w25-faccessat2-init.c | - | deferred: frozen-diffset-window |
| r_rev_w23_tcp_handshake::tests::zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w23_tcp_handshake.rs | zero_production_bytes | rev lane authored production bytes: init/src/loader.rs | - | deferred: frozen-diffset-window |
| r_rev_w24_ap_bringup_bound::tests::impl_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_ap_bringup_bound.rs | impl_scope_zero_production_bytes | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pa | - | deferred: frozen-diffset-window |
| r_rev_w24_cpuhp_online::tests::scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_cpuhp_online.rs | scope_zero_production_bytes | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pa | - | deferred: frozen-diffset-window |
| r_rev_w24_dns_udp::tests::scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_dns_udp.rs | scope_zero_production_bytes | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pa | - | deferred: frozen-diffset-window |
| r_rev_w24_http_complete::tests::impl_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_http_complete.rs | impl_scope_zero_production_bytes | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pa | - | deferred: frozen-diffset-window |
| r_rev_w24_http_fetch::tests::guest_client_block_rederives | kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs | guest_client_block_rederives | guest w24 missing w19 netinit park | - | deferred: needle-not-in-live |
| r_rev_w24_http_fetch::tests::zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_http_fetch.rs | zero_production_bytes | rev lane authored production bytes: tools/linux-guest/src/w25-faccessat2-init.c | - | deferred: frozen-diffset-window |
| r_rev_w24_multi_conn::tests::scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_multi_conn.rs | scope_zero_production_bytes | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pa | - | deferred: frozen-diffset-window |
| r_rev_w24_third_reset_bound::tests::impl_scope_and_rev_purity | kernel/tests/r01a-host/src/r_rev_w24_third_reset_bound.rs | impl_scope_and_rev_purity | 0 | 23 | deferred: frozen-diffset-window |
| r_rev_w25_blk_write_path::tests::scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w25_blk_write_path.rs | scope_zero_production_bytes | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pa | - | deferred: frozen-diffset-window |
| r_rev_w25_fileio_persist::tests::feed_pacing_and_door_gate | kernel/tests/r01a-host/src/r_rev_w25_fileio_persist.rs | feed_pacing_and_door_gate | 3 | 5 | deferred: needle-not-in-live |
| r_rev_w25_fileio_persist::tests::impl_scope_verified | kernel/tests/r01a-host/src/r_rev_w25_fileio_persist.rs | impl_scope_verified | assertion failed: lib.contains("\"init/src/loader.rs\" => 5_194") | - | deferred: misc-failure-shape |
| r_rev_w3_sharedframe_2mib::tests::census_cells_recounted | kernel/tests/r01a-host/src/r_rev_w3_sharedframe_2mib.rs | census_cells_recounted | 161421 | 166284 | deferred: pin-wrong |
| r_rev_w3_sharedframe_2mib::tests::map_huge_page_contract_and_unwind_shape | kernel/tests/r01a-host/src/r_rev_w3_sharedframe_2mib.rs | map_huge_page_contract_and_unwind_shape | map_huge_page lost PageTable::pte_huge(pdpt.entries[pdpt_idx]) | - | deferred: needle-not-in-live |
| r_rev_w4_bzimage_consumer::tests::exit_evidence_honesty | kernel/tests/r01a-host/src/r_rev_w4_bzimage_consumer.rs | exit_evidence_honesty | vmxrun.rs lost `if!entry_failed&&exit_advances_rip(ctx.basic_reason){` | - | deferred: needle-not-in-live |
| r_rev_w4_sharedframe_1gib::tests::census_cells_recounted | kernel/tests/r01a-host/src/r_rev_w4_sharedframe_1gib.rs | census_cells_recounted | 161421 | 166284 | deferred: pin-wrong |
| r_rev_w4_sharedframe_1gib::tests::map_gigantic_page_contract_and_unwind_shape | kernel/tests/r01a-host/src/r_rev_w4_sharedframe_1gib.rs | map_gigantic_page_contract_and_unwind_shape | map_gigantic_page lost PageTable::pte_present(pdpt.entries[pdpt_idx]) | - | deferred: needle-not-in-live |
| r_rev_w4_sharedframe_1gib::tests::pdpt_ps_split_wedge_closed | kernel/tests/r01a-host/src/r_rev_w4_sharedframe_1gib.rs | pdpt_ps_split_wedge_closed | pub fn map_page_no_flush( lost the PDPT-PS refusal | - | deferred: needle-not-in-live |
| r_rev_w4_vcpu_sregs_live_write::tests::kick_consume_dispatches_no_backend_and_dirty_survives | kernel/tests/r01a-host/src/r_rev_w4_vcpu_sregs_live_write.rs | kick_consume_dispatches_no_backend_and_dirty_survives | generic kick consume missing | - | deferred: needle-not-in-live |
| r_rev_w4_vcpu_sregs_live_write::tests::resume_apply_is_dirty_only_and_sync_preserves_dirty | kernel/tests/r01a-host/src/r_rev_w4_vcpu_sregs_live_write.rs | resume_apply_is_dirty_only_and_sync_preserves_dirty | post-exit ordering changed (launched?sync?rip?kick) | - | deferred: misc-failure-shape |
| r_rev_w5_sharedframe_nested::tests::defect_n_w5sn_rev1_r014_cluster_census | kernel/tests/r01a-host/src/r_rev_w5_sharedframe_nested.rs | defect_n_w5sn_rev1_r014_cluster_census | 19095 | 18593 | deferred: pin-wrong |
| r_rev_w6_dma_bind_perms::tests::census_and_conventions_verified | kernel/tests/r01a-host/src/r_rev_w6_dma_bind_perms.rs | census_and_conventions_verified | 16663 | 17165 | deferred: pin-wrong |
| r_rev_w7_linux_guest_init::tests::census_cells | kernel/tests/r01a-host/src/r_rev_w7_linux_guest_init.rs | census_cells | 248 | 250 | deferred: pin-wrong |
| r_rev_w8_dma_bind_widen::tests::rev_dispatch_census_and_wire_shape | kernel/tests/r01a-host/src/r_rev_w8_dma_bind_widen.rs | rev_dispatch_census_and_wire_shape | 102 | 104 | deferred: needle-not-in-live |
| r_shared_audit1::tests::twin_const_parity | kernel/tests/r01a-host/src/r_shared_audit1.rs | twin_const_parity | 240 | 242 | deferred: needle-not-in-live |
| r_succ_table_corr::tests::kernel_loc_cell_live | kernel/tests/r01a-host/src/r_succ_table_corr.rs | kernel_loc_cell_live | "166_284" | "161_421" | deferred: needle-not-in-live |
| r_sweep_w16_census::tests::t::census_at_sweep_truth | kernel/tests/r01a-host/src/r_sweep_w16_census.rs | census_at_sweep_truth | (248, 161421, 645, 141) | (250, 166284, 732, 144) | deferred: needle-not-in-live |
| r_sys_r1_corr::tests::f_sys_rev_1_2_caprights_anchor_at_2174 | kernel/tests/r01a-host/src/r_sys_r1_corr.rs | f_sys_rev_1_2_caprights_anchor_at_2174 | mod.rs:2275 no longer anchors the a-fp-corr decode: " // R8 = badge value" | - | deferred: needle-not-in-live |
| r_urt_audit1::tests::kernel_src_recount_cell | kernel/tests/r01a-host/src/r_urt_audit1.rs | kernel_src_recount_cell | (248, 161421) | (250, 166284) | deferred: pin-wrong |
| r_vfscore_r1_corr::tests::r4_every_pin_file_declared_once | kernel/tests/r01a-host/src/r_vfscore_r1_corr.rs | r4_every_pin_file_declared_once | 1 | 0 | deferred: pin-wrong |
| r_vmm_audit1::tests::f_vmm_1_2_inject_writes_fields_unlatched | kernel/tests/r01a-host/src/r_vmm_audit1.rs | f_vmm_1_2_inject_writes_fields_unlatched | assertion failed: vm.contains("pubfninject_interrupt(&mutself,vector:u8)->Result | - | deferred: misc-failure-shape |
| r_w13_self_ipi::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w13_self_ipi.rs | evidence_and_bookkeeping | w13 row is not the END row | - | deferred: misc-failure-shape |
| r_w15_halt_wake::tests::new_peeks_are_non_consuming | kernel/tests/r01a-host/src/r_w15_halt_wake.rs | new_peeks_are_non_consuming | ioapic peek exists | - | deferred: misc-failure-shape |
| r_w15_halt_wake::tests::same_door_consume_after_commit | kernel/tests/r01a-host/src/r_w15_halt_wake.rs | same_door_consume_after_commit | park commit not gated on is_ok() | - | deferred: misc-failure-shape |
| r_w15_halt_wake::tests::wake_gate_verbatim_and_pick_order | kernel/tests/r01a-host/src/r_w15_halt_wake.rs | wake_gate_verbatim_and_pick_order | linux_leg.rs lost W9_IRQ_VECTOR as u8 | - | deferred: needle-not-in-live |
| r_w16_harness_m2::tests::m2_bookkeeping | kernel/tests/r01a-host/src/r_w16_harness_m2.rs | m2_bookkeeping | the w16-harness-m2 row is not at END | - | deferred: misc-failure-shape |
| r_w16_hostbridge_regression::tests::arm_still_fires_merged_truth | kernel/tests/r01a-host/src/r_w16_hostbridge_regression.rs | arm_still_fires_merged_truth | 2 | 3 | deferred: pin-wrong |
| r_w16_intx_isr::tests::single_door_drain_verbatim | kernel/tests/r01a-host/src/r_w16_intx_isr.rs | single_door_drain_verbatim | linux_leg.rs lost vm_inject_interrupt(vm_cptr, W9_IRQ_VECTOR as u8) | - | deferred: needle-not-in-live |
| r_w16_nohz_broadcast::tests::defer_and_arm_mechanism_verbatim | kernel/tests/r01a-host/src/r_w16_nohz_broadcast.rs | defer_and_arm_mechanism_verbatim | vmxrun.rs lost ty != 2 // intst & 0b1000 == 0 | - | deferred: needle-not-in-live |
| r_w16_nohz_broadcast::tests::deferred_entry_carries_no_event | kernel/tests/r01a-host/src/r_w16_nohz_broadcast.rs | deferred_entry_carries_no_event | assertion failed: body.contains("vmx::vmwrite_field(0x4002, want)") | - | deferred: misc-failure-shape |
| r_w16_pf_delivery::tests::consume_path_exception_priority | kernel/tests/r01a-host/src/r_w16_pf_delivery.rs | consume_path_exception_priority | consume lost let pending = (*vm).irq_injection.pending_vector.take(); | - | deferred: needle-not-in-live |
| r_w16_pf_delivery::tests::interruptibility_gate_present | kernel/tests/r01a-host/src/r_w16_pf_delivery.rs | interruptibility_gate_present | gate lost vmx::vmwrite_field(0x4824, guest_intst & !0xf) | - | deferred: needle-not-in-live |
| r_w16_unsafe_docs::tests::safety_markers_cite_adjacent_unsafe | kernel/tests/r01a-host/src/r_w16_unsafe_docs.rs | safety_markers_cite_adjacent_unsafe | 585 | 599 | deferred: needle-not-in-live |
| r_w16_unsafe_docs::tests::unsafe_site_census_at_lane_truth | kernel/tests/r01a-host/src/r_w16_unsafe_docs.rs | unsafe_site_census_at_lane_truth | (248, 72, 8, 3, 588, 1, 19) | (250, 73, 8, 3, 658, 1, 19) | deferred: needle-not-in-live |
| r_w17_cfg_decode_garbage::tests::rdmsr_rdx_zero_verbatim | kernel/tests/r01a-host/src/r_w17_cfg_decode_garbage.rs | rdmsr_rdx_zero_verbatim | linux_leg.rs lost if vcpu_reg_write(vcpu_cptr, VCPU_REG_RDX, 0).is_err() { | - | deferred: needle-not-in-live |
| r_w17_clean_reboot::tests::commit_machinery_verbatim | kernel/tests/r01a-host/src/r_w17_clean_reboot.rs | commit_machinery_verbatim | linux_leg.rs lost const W17R_MAX_RESETS: u64 = 2; | - | deferred: needle-not-in-live |
| r_w17_inject_starvation::tests::frozen_consume_shapes_hold | kernel/tests/r01a-host/src/r_w17_inject_starvation.rs | frozen_consume_shapes_hold | frozen shape lost let pending = (*vm).irq_injection.pending_vector.take(); | - | deferred: needle-not-in-live |
| r_w17_producer_absence::tests::slot_drain_mechanism_verbatim | kernel/tests/r01a-host/src/r_w17_producer_absence.rs | slot_drain_mechanism_verbatim | drain check in park loop | - | deferred: misc-failure-shape |
| r_w17_userspace_bind::tests::consume_mirrors_pick_order | kernel/tests/r01a-host/src/r_w17_userspace_bind.rs | consume_mirrors_pick_order | take_due in the consume chain | - | deferred: misc-failure-shape |
| r_w18_starve_bound::tests::refuse_class_is_bounded_low_vector_only | kernel/tests/r01a-host/src/r_w18_starve_bound.rs | refuse_class_is_bounded_low_vector_only | vmxrun lost let pending = (*vm).irq_injection.pending_vector.take(); | - | deferred: needle-not-in-live |
| r_w18_syscall_census::tests::lapic_tsc_deadline_model_holds | kernel/tests/r01a-host/src/r_w18_syscall_census.rs | lapic_tsc_deadline_model_holds | consumer lost && guest_tsc() >= self.tsc_deadline | - | deferred: needle-not-in-live |
| r_w19_rng_bind::tests::cmdline_arms_rngprobe_gate | kernel/tests/r01a-host/src/r_w19_rng_bind.rs | cmdline_arms_rngprobe_gate | CMDLINE missing pfprobeloglevel=3nohz=offrngprobe | - | deferred: needle-not-in-live |
| r_w19_vm_reset_op::tests::leg_commit_is_op_gated | kernel/tests/r01a-host/src/r_w19_vm_reset_op.rs | leg_commit_is_op_gated | missing `if w15_inj_in_flight` after offset 0 | - | deferred: needle-not-in-live |
| r_w20_net_traffic::tests::carrier_up_and_marks_hardened | kernel/tests/r01a-host/src/r_w20_net_traffic.rs | carrier_up_and_marks_hardened | net-init missing com1_raw(msg); | - | deferred: needle-not-in-live |
| r_w21_arp_resolve::tests::wire_answers_on_demand | kernel/tests/r01a-host/src/r_w21_arp_resolve.rs | wire_answers_on_demand | linux_leg.rs lost pend: [[u8; 256]; 4] | - | deferred: needle-not-in-live |
| r_w21_cf9_reset::tests::door_arm_semantics | kernel/tests/r01a-host/src/r_w21_cf9_reset.rs | door_arm_semantics | linux_leg lost const W17R_MAX_RESETS: u64 = 2; | - | deferred: needle-not-in-live |
| r_w21_cf9_reset::tests::reset_map_hygiene | kernel/tests/r01a-host/src/r_w21_cf9_reset.rs | reset_map_hygiene | linux_leg lost let _ = gmem_unmap(gmem, *bar3_gpa); | - | deferred: needle-not-in-live |
| r_w21_console_open::tests::staged_door_contract | kernel/tests/r01a-host/src/r_w21_console_open.rs | staged_door_contract | linux_leg lost w14_script_off == W14_SCRIPT.len() | - | deferred: needle-not-in-live |
| r_w23_tcp_handshake::tests::wire_stages_synack | kernel/tests/r01a-host/src/r_w23_tcp_handshake.rs | wire_stages_synack | linux_leg.rs lost self.tcp_wnxt = W23_ISN.wrapping_add(1); | - | deferred: needle-not-in-live |
| r_w24_http_complete::tests::sorted_admit_positions | kernel/tests/r01a-host/src/r_w24_http_complete.rs | sorted_admit_positions | END decl is not the last decl | - | deferred: misc-failure-shape |
| r_w24_http_complete::tests::w23_peer_is_unchanged | kernel/tests/r01a-host/src/r_w24_http_complete.rs | w23_peer_is_unchanged | linux_leg.rs lost self.tcp_wnxt = W23_ISN.wrapping_add(1); | - | deferred: needle-not-in-live |
| r_w24_http_fetch::tests::log_body_is_verbatim | kernel/tests/r01a-host/src/r_w24_http_fetch.rs | log_body_is_verbatim | rxd line missing | - | deferred: needle-not-in-live |
| r_w24_http_fetch::tests::log_records_full_fetch | kernel/tests/r01a-host/src/r_w24_http_fetch.rs | log_records_full_fetch | canonical log missing veridian-ldd guest: w24 connect pr=1 err=0 | - | deferred: needle-not-in-live |
| r_w24_http_fetch::tests::w23_peer_is_unchanged | kernel/tests/r01a-host/src/r_w24_http_fetch.rs | w23_peer_is_unchanged | linux_leg.rs lost self.tcp_wnxt = W23_ISN.wrapping_add(1); | - | deferred: needle-not-in-live |
| r_w24_multi_conn::tests::lane_scope_is_test_domain | kernel/tests/r01a-host/src/r_w24_multi_conn.rs | lane_scope_is_test_domain | "tools/linux-guest/src/net-init.c\nvmm_smoke/src/linux_leg.rs" | "" | deferred: needle-not-in-live |
| r_w4_bzimage_consumer::tests::w4_lane_grammar | kernel/tests/r01a-host/src/r_w4_bzimage_consumer.rs | w4_lane_grammar | 714 | 1117 | deferred: pin-wrong |
| r_w5_sharedframe_rights_narrowing::tests::r0_14_cap_cluster_cell_tracks_space_rs | kernel/tests/r01a-host/src/r_w5_sharedframe_rights_narrowing.rs | r0_14_cap_cluster_cell_tracks_space_rs | 19095 | 18593 | deferred: pin-wrong |
| r_w5_sharedframe_uc_iomem::tests::tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_w5_sharedframe_uc_iomem.rs | tracker_census_and_bookkeeping | 625 | 1117 | deferred: pin-wrong |
| r_w6_dma_bind_perms::tests::census_cells_and_bookkeeping | kernel/tests/r01a-host/src/r_w6_dma_bind_perms.rs | census_cells_and_bookkeeping | 166284 | 161421 | deferred: pin-wrong |
| r_w8_dma_bind_widen::tests::census_cells_and_bookkeeping | kernel/tests/r01a-host/src/r_w8_dma_bind_widen.rs | census_cells_and_bookkeeping | 102 | 104 | deferred: pin-wrong |
| r_wave_a_c6::tests::init_src_file_set_and_loc_final | kernel/tests/r01a-host/src/r_wave_a_c6.rs | init_src_file_set_and_loc_final | 5402 | 5486 | deferred: pin-wrong |
| r40_1::tests::dispatch_arm_set_is_the_frozen_77 | kernel/tests/r01a-host/src/r40_1.rs:83 | assertion `left == right` failed: arm members: ["SYS_SEND", "SYS_RECV", "SYS_NBSEND", "... | - | - | deferred: mixed-class-module |
| r_audit_merge21::tests::lane_bookkeeping | kernel/tests/r01a-host/src/r_audit_merge21.rs:713 | assertion `left == right` failed: Re-aim (audit-merge-21) marker census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge22::tests::lane_bookkeeping | kernel/tests/r01a-host/src/r_audit_merge22.rs:648 | assertion `left == right` failed: Re-aim (audit-merge-22) marker census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge22::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge22.rs:267 | rngprobe re-aim needle missing: const CMDLINE: &[u8] = b"console=ttyS0,115200 earlycon=... | - | - | deferred: mixed-class-module |
| r_audit_merge24::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge24.rs:277 | assertion `left == right` failed: decl census drifted from audited 939 + own decl | - | - | deferred: mixed-class-module |
| r_audit_merge25::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge25.rs:230 | assertion `left == right` failed: decl census drifted from audited 948 + own decl | - | - | deferred: mixed-class-module |
| r_audit_merge26::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge26.rs:250 | assertion `left == right` failed: decl census drifted from audited 958 + landing decl +... | - | - | deferred: mixed-class-module |
| r_audit_merge29::tests::heals_and_dedup_honest | kernel/tests/r01a-host/src/r_audit_merge29.rs:403 | assertion `left == right` failed: heal (audit-merge-27) mark census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge29::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge29.rs:201 | assertion `left == right` failed: TRACK-U row census drifted from audited 776 + rev-mc... | - | - | deferred: mixed-class-module |
| r_audit_merge30::tests::heals_and_dedup_honest | kernel/tests/r01a-host/src/r_audit_merge30.rs:480 | assertion `left == right` failed: heal (audit-merge-27) mark census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge30::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge30.rs:233 | assertion `left == right` failed: TRACK-U row census drifted from audited 786 + own row | - | - | deferred: mixed-class-module |
| r_audit_merge31::tests::heals_and_dedup_honest | kernel/tests/r01a-host/src/r_audit_merge31.rs:448 | assertion `left == right` failed: heal (audit-merge-27) mark census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge31::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge31.rs:220 | assertion `left == right` failed: TRACK-U row census drifted from audited 796 + own row | - | - | deferred: mixed-class-module |
| r_audit_merge32::tests::heals_and_dedup_honest | kernel/tests/r01a-host/src/r_audit_merge32.rs:533 | assertion `left == right` failed: heal (audit-merge-27) mark census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge32::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge32.rs:244 | assertion `left == right` failed: TRACK-U row census drifted from audited 807 + own row | - | - | deferred: mixed-class-module |
| r_audit_merge33::tests::heals_and_dedup_honest | kernel/tests/r01a-host/src/r_audit_merge33.rs:830 | assertion `left == right` failed: heal (audit-merge-27) mark census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge33::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge33.rs:409 | assertion `left == right` failed: TRACK-U row census drifted from audited 1082 + own row | - | - | deferred: mixed-class-module |
| r_audit_merge34::tests::defect_states_verbatim | kernel/tests/r01a-host/src/r_audit_merge34.rs:573 | assertion `left == right` failed: defect fn-site census drifted (audited 696 + 7 own-fi... | - | - | deferred: mixed-class-module |
| r_audit_merge34::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge34.rs:296 | assertion `left == right` failed: TRACK-U row census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge37::tests::decl_census | kernel/tests/r01a-host/src/r_audit_merge37.rs:377 | assertion `left == right` failed: decl census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge37::tests::defect_states_verbatim | kernel/tests/r01a-host/src/r_audit_merge37.rs:616 | assertion `left == right` failed: defect fn-site census drifted (audited 759 + own-file... | - | - | deferred: mixed-class-module |
| r_audit_merge37::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge37.rs:261 | assertion `left == right` failed: TRACK-U row census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge38::tests::decl_census | kernel/tests/r01a-host/src/r_audit_merge38.rs:347 | assertion `left == right` failed: pub mod decl census | - | - | deferred: mixed-class-module |
| r_audit_merge38::tests::defect_states_verbatim | kernel/tests/r01a-host/src/r_audit_merge38.rs:508 | assertion `left == right` failed: whole-tree defect-site census | - | - | deferred: mixed-class-module |
| r_audit_merge38::tests::mods_rows_sortedness_documented | kernel/tests/r01a-host/src/r_audit_merge38.rs:471 | assertion `left == right` failed | - | - | deferred: mixed-class-module |
| r_audit_merge39::tests::decl_census | kernel/tests/r01a-host/src/r_audit_merge39.rs:391 | assertion `left == right` failed: pub mod decl census | - | - | deferred: mixed-class-module |
| r_audit_merge39::tests::defect_states_verbatim | kernel/tests/r01a-host/src/r_audit_merge39.rs:575 | assertion `left == right` failed: whole-tree defect-site census | - | - | deferred: mixed-class-module |
| r_audit_merge40::tests::decl_census | kernel/tests/r01a-host/src/r_audit_merge40.rs:311 | assertion `left == right` failed: pub mod decl census | - | - | deferred: mixed-class-module |
| r_audit_merge40::tests::defect_states_verbatim | kernel/tests/r01a-host/src/r_audit_merge40.rs:530 | assertion `left == right` failed: whole-tree defect-site census | - | - | deferred: mixed-class-module |
| r_audit_merge40::tests::mods_rows_sortedness_documented | kernel/tests/r01a-host/src/r_audit_merge40.rs:490 | END decl `pub mod r_audit_merge40;` at the tail | - | - | deferred: mixed-class-module |
| r_audit_merge40::tests::window_lanes_admitted | kernel/tests/r01a-host/src/r_audit_merge40.rs:188 | assertion `left == right` failed: TRACK-U must carry / w25-landlock / exactly once | - | - | deferred: mixed-class-module |
| r_audit_merge_27::tests::heals_and_dedup_honest | kernel/tests/r01a-host/src/r_audit_merge_27.rs:638 | audit-merge-27 heal missing: "init/src/loader.rs" => 5_032 /* heal (audit-merge-27): 5_... | - | - | deferred: mixed-class-module |
| r_audit_merge_27::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge_27.rs:273 | assertion `left == right` failed: decl census drifted from audited 971 + own decl | - | - | deferred: mixed-class-module |
| r_audit_merge_28::tests::heals_and_dedup_honest | kernel/tests/r01a-host/src/r_audit_merge_28.rs:482 | assertion `left == right` failed: heal (audit-merge-27) mark census drifted | - | - | deferred: mixed-class-module |
| r_audit_merge_28::tests::merge_unions_verified | kernel/tests/r01a-host/src/r_audit_merge_28.rs:267 | assertion `left == right` failed: decl census drifted from audited 986 + own decl | - | - | deferred: mixed-class-module |
| r_corr_ext_smp_pins::tests::corr_reaim_provenance_tags | kernel/tests/r01a-host/src/r_corr_ext_smp_pins.rs:356 | kernel/tests/r01a-host/src/r_corr_w17_producer_absence.rs carries no corr-ext-smp-pins... | - | - | deferred: mixed-class-module |
| r_corr_w24_init_progress::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w24_init_progress.rs:471 | the corrective addendum is missing | - | - | deferred: mixed-class-module |
| r_corr_w25_bpf::tests::corr_rev1_statics_port_and_userfault_attribution | kernel/tests/r01a-host/src/r_corr_w25_bpf.rs:202 | atomic import absent | - | - | deferred: mixed-class-module |
| r_corr_w25_fd_notify::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_fd_notify.rs:360 | assertion `left == right` failed: tools delta must be exactly the w25-fd-uart.h fix: [] | - | - | deferred: mixed-class-module |
| r_corr_w25_landlock::tests::corr_scope_records_domain_only | kernel/tests/r01a-host/src/r_corr_w25_landlock.rs:396 | assertion `left == right` failed: lane doc delta spans 0 regions | - | - | deferred: mixed-class-module |
| r_corr_w25_memfd_seal::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_memfd_seal.rs:411 | assertion `left == right` failed: tools delta must be exactly the F-1/F-2 sites | - | - | deferred: mixed-class-module |
| r_corr_w25_posix_timer::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_posix_timer.rs:508 | assertion `left == right` failed: init delta must be exactly the loader.rs provenance | - | - | deferred: mixed-class-module |
| r_corr_w25_pthread::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_pthread.rs:503 | assertion `left == right` failed: tools delta must be exactly the uart.h comment fix: [] | - | - | deferred: mixed-class-module |
| r_corr_w25_rlimit_rusage::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_rlimit_rusage.rs:427 | assertion `left == right` failed: tools delta must be exactly the F-2 site: [] | - | - | deferred: mixed-class-module |
| r_corr_w25_seccomp::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_seccomp.rs:346 | assertion `left == right` failed: tools delta must be exactly the F-3 site: [] | - | - | deferred: mixed-class-module |
| r_corr_w25_syncfs::tests::corr_rev5_integrator_healed_at_base | kernel/tests/r01a-host/src/r_corr_w25_syncfs.rs:537 | assertion failed: pin.contains(&format!("({thr_ini}usize")) | - | - | deferred: mixed-class-module |
| r_corr_w25_sysv_sem::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_sysv_sem.rs:527 | assertion `left == right` failed: tools delta must be exactly the F-2 site: [] | - | - | deferred: mixed-class-module |
| r_rev_w13_pic_8259::tests::review_evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w13_pic_8259.rs:360 | assertion `left == right` failed: TRACK-U row census drifted | - | - | deferred: mixed-class-module |
| r_rev_w14_userfault_thread7::tests::census_literals_rederived | kernel/tests/r01a-host/src/r_rev_w14_userfault_thread7.rs:360 | assertion `left == right` failed: TRACK-U row census at this head | - | - | deferred: mixed-class-module |
| r_rev_w14_virtio_blk_e2e::tests::script_and_model_surface_rederived | kernel/tests/r01a-host/src/r_rev_w14_virtio_blk_e2e.rs:688 | assertion `left == right` failed: vmm_smoke/src/virtio/pci.rs carries W14 bytes | - | - | deferred: mixed-class-module |
| r_rev_w15_exception_delivery::tests::defect_n_w15ed_rev3_bound_numbers_rederived | kernel/tests/r01a-host/src/r_rev_w15_exception_delivery.rs:515 | F-W15ED-REV-3: TRACK-U-NATIVE-USERLAND.md still quotes 33,856 -- re-derive from the com... | - | - | deferred: mixed-class-module |
| r_rev_w15_exception_delivery::tests::gmap_overflow_rederived | kernel/tests/r01a-host/src/r_rev_w15_exception_delivery.rs:110 | leg missing recs: [GpaRec; 64] | - | - | deferred: mixed-class-module |
| r_rev_w15_syscall_delivery::tests::inject_debit_sites_gated_and_cleared | kernel/tests/r01a-host/src/r_rev_w15_syscall_delivery.rs:534 | assertion `left == right` failed: debit sets under-covered: 8 | - | - | deferred: mixed-class-module |
| r_rev_w22_virtio_console::tests::defect_n_w22vc_rev2_tracku_test_count | kernel/tests/r01a-host/src/r_rev_w22_virtio_console.rs:447 | TRACK-U w22 row must name 10 tests | - | - | deferred: mixed-class-module |
| r_rev_w22_virtio_console::tests::defect_n_w22vc_rev3_transitional_id_mislabel | kernel/tests/r01a-host/src/r_rev_w22_virtio_console.rs:468 | assertion `left == right` failed: TRACK-U-NATIVE-USERLAND.md pairs "transitional" with... | - | - | deferred: mixed-class-module |
| r_rev_w24_blk_persist_verify::tests::impl_and_rev_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_blk_persist_verify.rs:558 | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pack-w24-... | - | - | deferred: mixed-class-module |
| r_rev_w24_hvc0_input::tests::scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_hvc0_input.rs:538 | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pack-w25-... | - | - | deferred: mixed-class-module |
| r_rev_w24_init_progress::tests::scope_zero_production_bytes | kernel/tests/r01a-host/src/r_rev_w24_init_progress.rs:587 | rev lane authored production bytes: ["init/src/loader.rs", "tools/linux-guest/pack-w24-... | - | - | deferred: mixed-class-module |
| r_rev_w25_acct::tests::defect_n_w25ac_rev2_sidecar_census_mislabel | kernel/tests/r01a-host/src/r_rev_w25_acct.rs:1269 | w25sh exists in the census machinery after all | - | - | deferred: mixed-class-module |
| r_rev_w25_epoll::tests::negative_check_cannot_pass_stubbed | kernel/tests/r01a-host/src/r_rev_w25_epoll.rs:574 | assertion `left == right` failed: "tfd fail" excluded at both scan sites | - | - | deferred: mixed-class-module |
| r_rev_w25_fork_exec::tests::persona_wired | kernel/tests/r01a-host/src/r_rev_w25_fork_exec.rs:434 | init.c missing w25_dup2(go1[0], W25_FD_GO); | - | - | deferred: mixed-class-module |
| r_rev_w25_mremap::tests::census_machinery_verbatim | kernel/tests/r01a-host/src/r_rev_w25_mremap.rs:440 | 19346 not the w25mr ini arm | - | - | deferred: mixed-class-module |
| r_rev_w25_posix_mq::tests::tracku_row_totals_match | kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs:792 | assertion failed: lib.contains("\"init/src/loader.rs\" => 5_260") | - | - | deferred: mixed-class-module |
| r_rev_w25_ppoll::tests::census_machinery_verbatim | kernel/tests/r01a-host/src/r_rev_w25_ppoll.rs:476 | 19488 not the w25pp ini arm | - | - | deferred: mixed-class-module |
| r_rev_w25_seccomp::tests::lane_bookkeeping_intact | kernel/tests/r01a-host/src/r_rev_w25_seccomp.rs:859 | TRACK-U impl row must be the ledger's last row (or followed only by this review's own row) | - | - | deferred: mixed-class-module |
| r_rev_w25_signalfd::tests::review_bookkeeping | kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs:728 | assertion `left == right` failed | - | - | deferred: mixed-class-module |
| r_rev_w25_statx::tests::merge_cascade_healed | kernel/tests/r01a-host/src/r_rev_w25_statx.rs:914 | assertion `left == right` failed: TRACK-U live row count | - | - | deferred: mixed-class-module |
| r_rev_w25_sysv_sem::tests::stage_emit_ordering_rederived | kernel/tests/r01a-host/src/r_rev_w25_sysv_sem.rs:564 | get emit ordering drifted (defect shape changed) | - | - | deferred: mixed-class-module |
| r_rev_w25_unix_socket::tests::negative_check_cannot_pass_stubbed | kernel/tests/r01a-host/src/r_rev_w25_unix_socket.rs:469 | assertion `left == right` failed: "sp fail" excluded at both scan sites | - | - | deferred: mixed-class-module |
| r_rev_w25_unix_socket::tests::persona_reproduces_from_committed_source | kernel/tests/r01a-host/src/r_rev_w25_unix_socket.rs:611 | assertion failed: sha256_of(INIT_C).starts_with("bec2b08d11a9f4eea0d2902b5164dbde7dcc8d... | - | - | deferred: mixed-class-module |
| r_rev_w25_unshare::tests::lane_bookkeeping_intact | kernel/tests/r01a-host/src/r_rev_w25_unshare.rs:657 | TRACK-U impl row must be the ledger's last row (or followed only by this review's own row) | - | - | deferred: mixed-class-module |
| r_rev_w25_vfs_links::tests::defect_n_w25vl_rev6_merge_cascade_misses | kernel/tests/r01a-host/src/r_rev_w25_vfs_links.rs:1292 | assertion `left == right` failed: F-W25VL-REV-6 unhealed: w10 census 1026 != live 1115 | - | - | deferred: mixed-class-module |
| r_rev_w9_native_halt_console::tests::rev_inject_plumbing_consumed | kernel/tests/r01a-host/src/r_rev_w9_native_halt_console.rs:107 | vmxrun.rs missing let ty = if vector == 2 { 2u64 } else if vector < 32 { 3 } else { 0 }; | - | - | deferred: mixed-class-module |
| r_rev_w9_native_halt_console::tests::rev_tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_rev_w9_native_halt_console.rs:203 | assertion `left == right` failed: TRACK-U `/ ` rows drifted | - | - | deferred: mixed-class-module |
| r_w12_pit_rtc_rev1::tests::rev_tracker_census_and_bookkeeping | kernel/tests/r01a-host/src/r_w12_pit_rtc_rev1.rs:385 | assertion `left == right` failed: TRACK-U `/ ` rows drifted | - | - | deferred: mixed-class-module |
| r_w14_userfault_thread7::tests::stack_provision_scoped_to_vmm | kernel/tests/r01a-host/src/r_w14_userfault_thread7.rs:235 | vmm arm not 16 pages | - | - | deferred: mixed-class-module |
| r_w15_blk_mount::tests::dsdt_empty_scope_pinned | kernel/tests/r01a-host/src/r_w15_blk_mount.rs:167 | DSDT grew a root bridge -- Bound A needs re-aiming | - | - | deferred: mixed-class-module |
| r_w15_blk_mount::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w15_blk_mount.rs:333 | assertion `left == right` failed: TRACK-U row census drifted | - | - | deferred: mixed-class-module |
| r_w15_blk_mount::tests::w15_bind_census_wired | kernel/tests/r01a-host/src/r_w15_blk_mount.rs:147 | assertion `left == right` failed: w15 blk census must print at both census sites | - | - | deferred: mixed-class-module |
| r_w15_exception_delivery::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w15_exception_delivery.rs:337 | assertion `left == right` failed: TRACK-U row census drifted | - | - | deferred: mixed-class-module |
| r_w15_init_runs::tests::evidence_and_bookkeeping | kernel/tests/r01a-host/src/r_w15_init_runs.rs:308 | assertion `left == right` failed: TRACK-U row census drifted | - | - | deferred: mixed-class-module |
