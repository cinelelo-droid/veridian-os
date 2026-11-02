pub fn successor_admits(label: &str) -> bool {
    const MODS: &[&str] = &[
        "abi",
        "abi_gates",
        "acpi {",
        "address",
        "address {",
        "amd_encoding",
        "arch {",
        "assist_contract",
        "assist_toolcall",
        "boot_info {",
        "cap {",
        "capability",
        "capchain",
        "cdt",
        "claim_span",
        "cnode",
        "console_contract",
        "d3_contract",
        "d3_len",
        "d3_session",
        "ddenv",
        "dma_domain",
        "dmar",
        "door_contract", /* Re-aim (door-contract): the contract mount admitted sorted */
        "ecam",
        "endpoint",
        "fadt",
        "fx_provision",
        "g10_cdt",
        "g11_tooluse",
        "g3_contract",
        "g4_staging",
        "g5_realmodel",
        "g6_migrator",
        "g8_hugepage",
        "g9_multiturn",
        "g_corr",
        "g_corr2",
        "hpet",
        "intel_caps",
        "intel_encoding",
        "intel_invscope",
        "intel_ir",
        "interrupts {",
        "inventory",
        "inventory_fill",
        "iommu",
        "iommu {",
        "iommu_bounds",
        "iommu_domain",
        "iommu_fault",
        "iommu_scope",
        "iommu_tables",
        "ipc {",
        "ivrs",
        "lv_ipc",
        "lv_syscalls",
        "madt",
        "mcfg",
        "message",
        "mm {",
        "mm_s7a",
        "notification",
        "order_monitor {",
        "p37_rev",
        "pci {",
        "pci_device",
        "phase2_tests",
        "phase3_tests",
        "pi",
        "placement",
        "platform",
        "pm_tests",
        "pmm {",
        "proc_table",
        "r02b_model",
        "r02bi2_slot",
        "r02bi3a_deadline",
        "r02bi3af0_hpet",
        "r02bi3af0e_enable",
        "r02bi3af0w_pm_timer",
        "r02bi3af_calib",
        "r05_vm_a1",
        "r05_vm_a2",
        "r05_vm_a3",
        "r05_vm_a4",
        "r06_iommu_a1",
        "r06_iommu_a2",
        "r06_iommu_a3",
        "r06_iommu_a4",
        "r06_iommu_b1",
        "r19_b4",
        "r19_identity_a1",
        "r19_identity_a2",
        "r19_identity_a3",
        "r19_identity_a4",
        "r19_reclaim_a1",
        "r19_reclaim_a2",
        "r19_reclaim_a3",
        "r19_reclaim_b1",
        "r19_rights_a1",
        "r19_untyped_a1",
        "r19_untyped_a2",
        "r19_untyped_a3",
        "r19_untyped_a4",
        "r19_vspace_b2",
        "r20_c2n1",
        "r20_f20_2",
        "r20_f20_4",
        "r20_f20_5",
        "r20_f20_6",
        "r20_f20_7",
        "r20_nf_c1_1",
        "r21_2",
        "r21_4",
        "r22_4",
        "r24_2",
        "r24_3",
        "r24_4",
        "r24_5b",
        "r24_5c",
        "r24_6a",
        "r24_8a",
        "r24_8b",
        "r24_8c",
        "r24_8d",
        "r25_10",
        "r25_13a",
        "r25_13b",
        "r25_13c",
        "r25_3",
        "r25_4",
        "r25_5",
        "r25_6",
        "r25_7",
        "r25_8",
        "r25_9",
        "r26_1",
        "r26_10",
        "r26_2",
        "r26_3",
        "r26_5",
        "r26_8",
        "r26_9",
        "r26_j",
        "r26_m",
        "r27_3",
        "r27_4",
        "r27_5",
        "r27_6",
        "r27_7",
        "r27_8",
        "r28_1",
        "r28_2",
        "r28_3",
        "r28_4",
        "r28_5",
        "r28_7",
        "r28_8",
        "r29_1",
        "r29_2",
        "r29_3",
        "r29_4",
        "r29_5",
        "r29_6",
        "r29_7",
        "r30_1",
        "r30_2",
        "r30_3",
        "r30_4",
        "r30_6",
        "r31_1",
        "r31_10",
        "r31_2",
        "r31_3",
        "r31_4",
        "r31_5",
        "r31_6",
        "r31_7",
        "r31_8",
        "r31_9",
        "r32_1",
        "r32_2",
        "r32_3",
        "r32_5",
        "r32_6",
        "r32_7",
        "r33_1",
        "r33_2",
        "r33_3",
        "r33_4",
        "r33_4b",
        "r33_5",
        "r33_6",
        "r34_1",
        "r34_2",
        "r34_4",
        "r34_5",
        "r34_6",
        "r35_1",
        "r35_2",
        "r35_4",
        "r35_5",
        "r36_1",
        "r36_2",
        "r36_3",
        "r36_4",
        "r36_5",
        "r36_6",
        "r36_7",
        "r36_8",
        "r37_1",
        "r37_2",
        "r37_3",
        "r37_5",
        "r37_6",
        "r38_1",
        "r38_2",
        "r38_3",
        "r38_6",
        "r38_7",
        "r38_8",
        "r38_rev",
        "r39_2_audit",
        "r39_2_corr",
        "r39_3",
        "r39_5",
        "r39_6",
        "r39_6c",
        "r39_7",
        "r39_8",
        "r39_rev",
        "r39_rev_corr",
        "r40_1",
        "r40_2",
        "r40_3",
        "r40_4",
        "r40_67",
        "r40_rev",
        "r40_rev_corr",
        "r40_wfix",
        "r41_1",
        "r41_2",
        "r41_3",
        "r41_4",
        "r41_5",
        "r41_6",
        "r41_corr",
        "r41_ev",
        "r41_rev",
        "r42_1",
        "r42_2",
        "r42_3",
        "r42_4",
        "r42_5",
        "r42_6",
        "r42_rev",
        "r_arch_audit1",
        "r_audit_acpi_firmware", /* Re-aim (w25-audit-acpi-firmware): this lane's pin mod admitted sorted */
        "r_audit_arch", /* Re-aim (w25-audit-arch): this lane's pin mod admitted sorted */
        "r_audit_cap_lifecycle", /* Re-aim (w25-audit-cap-lifecycle): this lane's pin mod admitted sorted */
        "r_audit_cap2", /* Re-aim (w25-audit-cap2): this lane's pin mod admitted sorted */
        "r_audit_capspace", /* Re-aim (w25-audit-capspace): this lane's pin mod admitted sorted */
        "r_audit_component", /* Re-aim (w25-audit-component): this lane's pin mod admitted sorted */
        "r_audit_component_parser", /* Re-aim (w25-audit-component-parser): this lane's pin mod admitted sorted */
        "r_audit_door1", /* Re-aim (audit-door-1): this lane's pin mod admitted sorted */
        "r_audit_door2", /* Re-aim (audit-door-2): this lane's pin mod admitted sorted */
        "r_audit_fault_entry", /* Re-aim (w25-audit-fault-entry): this lane's pin mod admitted sorted */
        "r_audit_iommu", /* Re-aim (w25-audit-iommu): this lane's pin mod admitted sorted */
        "r_audit_iommu2", /* Re-aim (w25-audit-iommu2): this lane's pin mod admitted sorted */
        "r_audit_ipc_endpoint", /* Re-aim (audit-ipc-endpoint): this lane's pin mod admitted sorted */
        "r_audit_ipc_threads", /* Re-aim (w25-audit-ipc-threads): this lane's pin mod admitted sorted */
        "r_audit_irq_ipi", /* Re-aim (w25-audit-irq-ipi): this lane's pin mod admitted sorted */
        "r_audit_loader", /* Re-aim (w25-audit-loader): this lane's pin mod admitted sorted */
        "r_audit_loader2", /* Re-aim (audit-w25-loader): this lane's pin mod admitted sorted */
        "r_audit_loader_spawn", /* Re-aim (w25-audit-loader-spawn): this lane's pin mod admitted sorted */
        "r_audit_mega2", /* Re-aim (w25-audit-mega2): this lane's pin mod admitted sorted */
        "r_audit_merge1", /* Re-aim (audit-merge-1): merge-audit mod admitted sorted */
        "r_audit_merge2", /* Re-aim (audit-merge-2): chain-merge audit mod admitted sorted */
        "r_audit_merge3", /* Re-aim (audit-merge-3): tip-window merge-audit mod admitted sorted */
        "r_audit_merge4", /* Re-aim (audit-merge-4): this lane's mod admitted sorted */
        "r_audit_merge5", /* Re-aim (audit-merge-5): this lane's mod admitted sorted */
        "r_audit_merge6", /* Re-aim (audit-merge-6): this lane's mod admitted sorted */
        "r_audit_merge7", /* Re-aim (audit-merge-7): this lane's mod admitted sorted */
        "r_audit_merge8", /* Re-aim (audit-merge-8): this lane's mod admitted sorted */
        "r_audit_merge9", /* Re-aim (audit-merge-9): this lane's mod admitted sorted */
        "r_audit_merge10", /* Re-aim (audit-merge-10): this lane's mod admitted sorted */
        "r_audit_merge11", /* Re-aim (audit-merge-11): this lane's mod admitted sorted */
        "r_audit_merge11_w1", /* Re-aim (audit-merge-11-w1): this lane's mod admitted sorted */
        "r_audit_merge12", /* Re-aim (audit-merge-12): this lane's mod admitted sorted */
        "r_audit_merge12_w1", /* Re-aim (audit-merge-12-w1): this lane's mod admitted sorted */
        "r_audit_merge13", /* Re-aim (audit-merge-13): this lane's mod admitted sorted */
        "r_audit_merge13_w1", /* Re-aim (audit-merge-13-w1): this lane's mod admitted sorted */
        "r_audit_merge14", /* Re-aim (audit-merge-14): this lane's mod admitted sorted */
        "r_audit_merge14_w1", /* Re-aim (audit-merge-14-w1): this lane's mod admitted sorted */
        "r_audit_merge15_w1", /* Re-aim (audit-merge-15-w1): this lane's mod admitted sorted */
        "r_audit_merge16_w1", /* Re-aim (audit-merge-16-w1): this lane's mod admitted sorted */
        "r_audit_merge17_w1", /* Re-aim (audit-merge-17-w1): this lane's mod admitted sorted */
        "r_audit_merge18", /* Re-aim (audit-merge-18): this lane's pin mod admitted sorted */
        "r_audit_merge19", /* Re-aim (audit-merge-19): this lane's pin mod admitted sorted */
        "r_audit_merge20", /* Re-aim (audit-merge-20): this lane's pin mod admitted sorted */
        "r_audit_merge21", /* Re-aim (audit-merge-21): this lane's pin mod admitted sorted */
        "r_audit_merge22", /* Re-aim (audit-merge-22): this lane's pin mod admitted sorted */
        "r_audit_merge23", /* Re-aim (audit-merge-23): this lane's pin mod admitted sorted */
        "r_audit_merge24", /* Re-aim (audit-merge-24): this lane's pin mod admitted sorted */ /* heal (audit-25): admit restored -- heal commit 305b65309's reconstruction kept the END decl but dropped this MODS member */
        "r_audit_merge25", /* Re-aim (audit-merge-25): this lane's pin mod admitted sorted */
        "r_audit_merge25_w1", /* Re-aim (audit-merge-25-w1): this lane's pin mod admitted sorted */
        "r_audit_merge26", /* Re-aim (audit-merge-26): this lane's pin mod admitted sorted */
        "r_audit_merge26_w1", /* Re-aim (audit-merge-26-w1): this lane's pin mod admitted sorted */
        "r_audit_merge27_w1", /* Re-aim (audit-merge-27-w1): this lane's pin mod admitted sorted */
        "r_audit_merge28_w1", /* Re-aim (audit-merge-28-w1): this lane's pin mod admitted sorted */
        "r_audit_merge29_w1", /* Re-aim (audit-merge-29-w1): this lane's pin mod admitted sorted */
        "r_audit_merge_27", /* Re-aim (audit-merge-27): this lane's pin mod admitted sorted */
        "r_audit_merge_28", /* Re-aim (audit-merge-28): this lane's pin mod admitted sorted */
        "r_audit_merge29", /* Re-aim (audit-merge-29): this lane's pin mod admitted sorted */
        "r_audit_merge30", /* Re-aim (audit-merge-30): this lane's pin mod admitted sorted */
        "r_audit_merge31", /* Re-aim (audit-merge-31): this lane's pin mod admitted sorted */
        "r_audit_merge32", /* Re-aim (audit-merge-32): this lane's pin mod admitted sorted */
        "r_audit_merge33", /* Re-aim (audit-merge-33): this lane's pin mod admitted sorted */
        "r_audit_merge34", /* Re-aim (audit-merge-34): this lane's pin mod admitted sorted */
        "r_audit_merge35", /* Re-aim (audit-merge-35): this lane's pin mod admitted sorted */
        "r_audit_merge36", /* Re-aim (audit-merge-36): this lane's pin mod admitted sorted */
        "r_audit_merge37", /* Re-aim (audit-merge-37): this lane's pin mod admitted sorted */
        "r_audit_merge38", /* Re-aim (audit-merge-38): this lane's pin mod admitted sorted */
        "r_audit_merge39", /* Re-aim (audit-merge-39): this lane's pin mod admitted sorted */
        "r_audit_merge40", /* Re-aim (audit-merge-40): this lane's pin mod admitted sorted */
        "r_audit_mm", /* Re-aim (w25-audit-mm): this lane's pin mod admitted sorted */
        "r_audit_pci_config", /* Re-aim (w25-audit-pci-config): this lane's pin mod admitted sorted */
        "r_audit_pio_effects", /* Re-aim (w25-audit-pio-effects): this lane's pin mod admitted sorted */
        "r_audit_platform", /* Re-aim (w25-audit-platform): this lane's pin mod admitted sorted */
        "r_audit_pmint", /* Re-aim (audit-pm-internals): this lane's mod admitted sorted */
        "r_audit_pmm_cdt", /* Re-aim (w25-audit-pmm-cdt): this lane's pin mod admitted sorted */
        "r_audit_registry2", /* Re-aim (audit-registry-2): this lane's mod admitted sorted */
        "r_audit_sched", /* Re-aim (w25-audit-sched): this lane's pin mod admitted sorted */
        "r_audit_sched_smp_timer", /* Re-aim (w25-audit-sched-smp-timer): this lane's pin mod admitted sorted */
        "r_audit_shared", /* Re-aim (w25-audit-shared): this lane's pin mod admitted sorted */
        "r_audit_shellsurf", /* Re-aim (audit-shell-surface): this lane's mod admitted sorted */
        "r_audit_space_doors", /* Re-aim (w25-audit-space-doors): this lane's pin mod admitted sorted */
        "r_audit_tlb_liveness", /* Re-aim (w25-audit-tlb-liveness): this lane's pin mod admitted sorted */
        "r_audit_untyped_retype", /* Re-aim (w25-audit-untyped-retype): this lane's pin mod admitted sorted */
        "r_audit_userlandrt", /* Re-aim (audit-userland-rt): this lane's mod admitted sorted */
        "r_audit_vfssrv", /* Re-aim (audit-vfs-server): this lane's mod admitted sorted */
        "r_audit_virtio", /* Re-aim (w25-audit-virtio): this lane's pin mod admitted sorted */
        "r_audit_virtio_dev", /* Re-aim (audit-virtio-dev): this lane's mod admitted sorted */
        "r_audit_vm_runloop", /* Re-aim (w25-audit-vm-runloop): this lane's pin mod admitted sorted */
        "r_audit_vmexit_dispatch", /* Re-aim (w25-audit-vmexit-dispatch): this lane's pin mod admitted sorted */
        "r_audit_vmx_worldswitch", /* Re-aim (w25-audit-vmx-worldswitch): this lane's pin mod admitted sorted */
        "r_audit_vspace_memory", /* Re-aim (w25-audit-vspace-memory): this lane's pin mod admitted sorted */
        "r_arch_corr",
        "r_arch_r1_corr",
        "r_arch_rev1",
        "r_boot_audit1",
        "r_boot_corr",
        "r_boot_r1_corr",
        "r_boot_rev1",
        "r_cap_audit1",
        "r_cap_corr",
        "r_cap_r1_corr",
        "r_cap_rev1",
        "r_class2_corr",
        "r_class2_corr_rev1", /* Re-aim (class2-corr-rev-1): this lane's mod admitted at END */
        "r_class2_r2_corr",   /* Re-aim (class2-r2-corr): this lane's mod admitted at END */
        "r_class2_r2_rev1",   /* Re-aim (class2-r2-rev-1): this lane's mod admitted at END */
        "r_class2_r3_corr",   /* Re-aim (class2-r3-corr): this lane's mod admitted at END */
        "r_class3_corr",      /* Re-aim (class3-corr): this lane's mod admitted at END */
        /* Re-aim (merge class-2-r3): union — class2-r2-rev-1/r3 + class3 admits */
        "r_class3_r1_corr", /* Re-aim (class3-r1-corr): this lane's mod admitted sorted */
        "r_class3_r1_rev1", /* Re-aim (class3-r1-rev-1): this lane's mod admitted sorted */
        "r_class3_r2_corr", /* Re-aim (class3-r2-corr): this lane's mod admitted sorted */
        "r_class3_r2_rev1", /* Re-aim (class3-r2-rev-1): this lane's mod admitted sorted */
        "r_class3_r3_corr", /* Re-aim (class3-r3-corr): this lane's mod admitted sorted */
        "r_class3_r3_rev1", /* Re-aim (class3-r3-rev-1): this lane's mod admitted sorted */
        "r_class3_rev1",    /* Re-aim (class3-rev-1): this lane's mod admitted at END */
        "r_class_audit1",
        "r_class_audit2",
        "r_class_audit3", /* Re-aim (audit-class-3): class audit mod admitted sorted */
        "r_class_rev1",
        "r_class_rev_corr_rev1",
        "r_class_rrc_rev1", /* Re-aim (class-rrc-rev-1) */
        "r_class_rrc_rev_c_rev1",
        "r_w25_intx_latemask_records", /* Re-aim (w25-intx-latemask-records): this lane's pin mod admitted sorted */
        "r_wave5_corr", /* Re-aim (merge class-rrc): wave5-corr mod admitted at END */
        "r_mtcore_audit1", /* Re-aim (merge class-rrc): mtcore audit mod label unioned */
        "r_mtcore_corr", /* Re-aim (a-mtcore-corr): the corrective's pin file admitted at END */
        "r_mtcore_r1_corr", /* Re-aim (mtcore-r1-corr): the review corrective's pin file admitted at END */
        "r_mtcore_r1_rev1", /* Re-aim (mtcore-r1-rev-1): the review pin file admitted at END */
        "r_mtcore_r2_corr", /* Re-aim (mtcore-r2-corr): the review-corrective pin file admitted at END */
        "r_mtcore_rev1",    /* Re-aim (mtcore-rev-1): the review pin file admitted at END */
        "r_cnode_audit1",
        "r_cnode_corr",
        "r_cnode_gates",
        "r_cnode_gates_d1",
        "r_cnode_rev1",
        "r_comp_audit1",
        "r_comp_corr",
        "r_comp_r1_corr",
        "r_comp_rev1",
        "r_conf_corr", /* Re-aim (a-conf-corr): the conformance corrective's mod admitted at END */
        "r_conf_r1_corr",
        "r_conf_r1_rev1",
        "r_conf_r2_corr",
        "r_conf_r2_rev1",
        "r_conf_rev",
        "r_conformance_audit1", /* Re-aim (audit-conformance-1): the conformance-audit mod admitted at END */
        "r_contrib",
        "r_contrib2",
        "r_contrib3",
        "r_contrib4",
        // Re-aim (corr2-echo-gate-defaults): this lane's mod admitted sorted.
        "r_corr2_echo_gate_defaults",
        "r_corr_cvrev", /* Re-aim (corr-cvrev): corr pin mod admitted sorted */
        "r_corr_deep_audit", /* Re-aim (corr-deep-audit): corr pin mod admitted sorted */
        "r_corr_deep_audit2", /* Re-aim (corr-deep-audit-2): corr pin mod admitted sorted */
        "r_corr_e2e_svc3",   /* Re-aim (corr-e2e-svc3): corr pin mod admitted sorted */
        "r_corr_e2e_plt6", /* Re-aim (corr-e2e-plt6): corr pin mod admitted sorted */
        "r_corr_echo_gate_defaults", /* Re-aim (corr-echo-gate-defaults): this lane's pin mod admitted sorted */
        "r_corr_exp_irq",            /* Re-aim (corr-exp-irq): corr pin mod admitted sorted */
        "r_corr_ext_smp_pins", /* Re-aim (corr-ext-smp-pins): corr pin mod admitted sorted */
        "r_corr_ipc_fase0", /* Re-aim (corr-ipc-fase0): this lane's pin mod admitted sorted */
        "r_corr_ipc_fase1", /* Re-aim (corr-ipc-fase1): this lane's pin mod admitted sorted */
        "r_corr_ipc_fase2", /* Re-aim (corr-ipc-fase2): corr pin mod admitted sorted */
        "r_corr_ipc_fase3", /* Re-aim (ipc-fase3-corr): corr pin mod admitted sorted */
        "r_corr_ipc_fase4", /* Re-aim (corr-ipc-fase4): corr pin mod admitted sorted */
        "r_corr_ipc_fase5", /* Re-aim (corr-ipc-fase5): corr pin mod admitted sorted */
        "r_corr_ipc_fase6", /* Re-aim (corr-ipc-fase6): corr pin mod admitted sorted */
        "r_corr_w10_ddenv_effective_scope", /* Re-aim (corr-w10-ddenv-effective-scope): corr pin mod admitted sorted */
        "r_corr_w10_guest_tick", /* Re-aim (corr-w10-guest-tick): corr pin mod admitted sorted */
        "r_corr_w11_hpet_ioapic", /* Re-aim (corr-w11-hpet-ioapic): corr pin mod admitted sorted */
        "r_corr_w11_virtio_blk", /* Re-aim (corr-w11-virtio-blk): corr pin mod admitted sorted */
        "r_corr_w12_pit_rtc",    /* Re-aim (corr-w12-pit-rtc): corr pin mod admitted sorted */
        "r_corr_w12_virtio_net", /* Re-aim (corr-w12-virtio-net): corr pin mod admitted sorted */
        "r_corr_w13_guest_oom",  /* Re-aim (corr-w13-guest-oom): corr pin mod admitted sorted */
        "r_corr_w13_pci_hostbridge", /* Re-aim (corr-w13-pci-hostbridge): corr pin mod admitted sorted */
        "r_corr_w13_pic_8259",       /* Re-aim (corr-w13-pic-8259): corr pin mod admitted sorted */
        "r_corr_w13_self_ipi",       /* Re-aim (corr-w13-self-ipi): corr pin mod admitted sorted */
        "r_corr_w13_uart16550_rx", /* Re-aim (corr-w13-uart16550-rx): corr pin mod admitted sorted */
        "r_corr_w13_virtio_rng",   /* Re-aim (corr-w13-virtio-rng): corr pin mod admitted sorted */
        "r_corr_w14_console_echo", /* Re-aim (corr-w14-console-echo): corr pin mod admitted sorted */
        "r_corr_w14_userfault_thread7", /* Re-aim (corr-w14-userfault-thread7): corr pin mod admitted sorted */
        "r_corr_w14_virtio_blk_e2e", /* Re-aim (corr-w14-virtio-blk-e2e): corr pin mod admitted sorted */
        "r_corr_w14_virtio_msix", /* Re-aim (corr-w14-virtio-msix): corr pin mod admitted sorted */
        "r_corr_w15_blk_mount",   /* Re-aim (corr-w15-blk-mount): corr pin mod admitted sorted */
        "r_corr_w15_exception_delivery", /* Re-aim (corr-w15-exception-delivery): corr pin mod admitted sorted */
        "r_corr_w15_halt_wake", /* Re-aim (corr-w15-halt-wake): corr pin mod admitted sorted */
        "r_corr_w15_init_runs", /* Re-aim (corr-w15-init-runs): corr pin mod admitted sorted */
        "r_corr_w15_net_bind",  /* Re-aim (corr-w15-net-bind): corr pin mod admitted sorted */
        "r_corr_w15_syscall_delivery", /* Re-aim (corr-w15-syscall-delivery): corr pin mod admitted sorted */
        "r_corr_w16_intx_isr", /* Re-aim (corr-w16-intx-isr): corr pin mod admitted sorted */
        "r_corr_w16_nohz_broadcast", /* Re-aim (corr-w16-nohz-broadcast): corr pin mod admitted sorted */
        "r_corr_w16_unsafe_docs", /* Re-aim (corr-w16-unsafe-docs): corr pin mod admitted sorted */
        "r_corr_w16_pf_delivery", /* Re-aim (corr-w16-pf-delivery): corr pin mod admitted sorted */
        "r_corr_w17_clean_reboot", /* Re-aim (corr-w17-clean-reboot): corr pin mod admitted sorted */
        "r_corr_w17_producer_absence", /* Re-aim (corr-w17-producer-absence): corr pin mod admitted sorted */
        "r_corr_w18_starve_bound", /* Re-aim (corr-w18-starve-bound): corr pin mod admitted sorted */
        "r_corr_w18_syscall_census", /* Re-aim (corr-w18-syscall-census): corr pin mod admitted sorted */
        "r_corr_w19_vm_reset_op", /* Re-aim (corr-w19-vm-reset-op): corr pin mod admitted sorted */
        "r_corr_w19_reset_trampoline", /* Re-aim (corr-w19-reset-trampoline): corr pin mod admitted sorted */
        "r_corr_w19_net_traffic", /* Re-aim (corr-w19-net-traffic): corr pin mod admitted sorted */
        "r_corr_w19_probe_wedge", /* Re-aim (corr-w19-probe-wedge): corr pin mod admitted sorted */
        "r_corr_w19_rng_bind", /* Re-aim (corr-w19-rng-bind): corr pin mod admitted sorted */
        "r_corr_w19_second_boot", /* Re-aim (corr-w19-second-boot): corr pin mod admitted sorted */
        "r_corr_w20_net_traffic", /* Re-aim (corr-w20-net-traffic): corr pin mod admitted sorted */
        "r_corr_w20_pdptr_shadow", /* Re-aim (corr-w20-pdptr-shadow): corr pin mod admitted sorted */
        "r_corr_w20_shell_interact", /* Re-aim (corr-w20-shell-interact): corr pin mod admitted sorted */
        "r_corr_w21_arp_resolve", /* Re-aim (corr-w21-arp-resolve): corr pin mod admitted sorted */
        "r_corr_w21_efer_door", /* Re-aim (corr-w21-efer-door): corr pin mod admitted sorted */
        "r_corr_w21_blk_write", /* Re-aim (corr-w21-blk-write): corr pin mod admitted sorted */
        "r_corr_w21_cf9_reset", /* Re-aim (corr-w21-cf9-reset): corr pin mod admitted sorted */
        "r_corr_w22_second_boot_bound", /* Re-aim (corr-w22-second-boot-bound): corr pin mod admitted sorted */
        // Re-aim (corr-w1-reclaim-thread): this lane's pin mod admitted sorted.
        "r_corr_w1_reclaim_thread",
        "r_corr_w1_vmx_exec_kvm", /* Re-aim (merge-w1-vmx-exec-kvm): corr pin mod admitted sorted */
        "r_corr_w2_choreo_pool_headroom", /* Re-aim (corr-w2-choreo-pool-headroom): corr pin mod admitted sorted */
        "r_corr_w2_i3b_kvm_intel", /* Re-aim (corr-w2-i3b-kvm-intel): corr pin mod admitted sorted */
        // Re-aim (corr-w2-sharedframe-d1): this lane's pin mod admitted sorted.
        "r_corr_w2_sharedframe_d1",
        "r_corr_w3_linux_guest_r2", /* Re-aim (corr-w3-linux-guest-r2): this lane's pin mod admitted sorted */
        "r_corr_w3_sharedframe_2mib", /* Re-aim (corr-w3-sharedframe-2mib): corr pin mod admitted sorted */
        "r_corr_w3_sharedframe_dma_bind", /* Re-aim (corr-w3-sharedframe-dma-bind): corr pin mod admitted sorted */
        "r_corr_w3_sharedframe_protect", /* Re-aim (corr-w3-sharedframe-protect): this lane's pin mod admitted sorted */
        "r_corr_w4_bzimage_consumer", /* Re-aim (corr-w4-bzimage-consumer): corr pin mod admitted sorted */
        "r_corr_w4_scheduler_mutex_leak", /* Re-aim (corr-w4-scheduler-mutex-leak): this lane's pin mod admitted sorted */
        "r_corr_w4_sharedframe_1gib", /* Re-aim (corr-w4-sharedframe-1gib): this lane's pin mod admitted sorted */
        "r_corr_w4_vcpu_sregs_live_write", /* this lane's pin mod admitted sorted */
        "r_corr_w5_sharedframe_nested", /* Re-aim (corr-w5-sharedframe-nested): this lane's pin mod admitted sorted */
        "r_corr_w5_sharedframe_uc_iomem", /* Re-aim (corr-w5-sharedframe-uc-iomem): this lane's pin mod admitted sorted */
        "r_corr_w5_sharedframe_protect_leaf", /* Re-aim (corr-w5-sharedframe-protect-leaf): this lane's pin mod admitted sorted */
        "r_corr_w5_sharedframe_rights_narrowing", /* Re-aim (corr-w5-rights-narrowing): this lane's pin mod admitted sorted */
        "r_corr_w6_dma_bind_perms", /* Re-aim (corr-w6-dma-bind-perms): this lane's pin mod admitted sorted */
        "r_corr_w6_gmem_large_map", /* Re-aim (corr-w6-gmem-large-map): corr pin mod admitted sorted */
        "r_corr_w6_sf_dma_program", /* Re-aim (corr-w6-sf-dma-program): this lane's pin mod admitted sorted */
        "r_corr_w7_iommu_multi_device", /* Re-aim (corr-w7-iommu-multi-device): this lane's pin mod admitted sorted */
        "r_corr_w7_linux_guest_init", /* Re-aim (corr-w7-linux-guest-init): this lane's pin mod admitted sorted */
        "r_corr_w7_sf_dma_unbind", /* Re-aim (corr-w7-sf-dma-unbind): this lane's pin mod admitted sorted */
        "r_corr_w8_dma_bind_widen", /* Re-aim (corr-w8-dma-bind-widen): this lane's pin mod admitted sorted */
        "r_corr_w8_sparse_init_null", /* Re-aim (corr-w8-sparse-init-null): this lane's pin mod admitted sorted */
        "r_corr_w9_iommu_nested_shadow", /* Re-aim (corr-w9-iommu-nested-shadow): this lane's pin mod admitted sorted */
        "r_corr_w9_native_halt_console", /* Re-aim (corr-w9-native-halt-console): this lane's pin mod admitted sorted */
        "r_corr_w21_console_open", /* Re-aim (corr-w21-console-open): this lane's pin mod admitted sorted */
        "r_corr_w22_blk_persist", /* Re-aim (corr-w22-blk-persist): this lane's pin mod admitted sorted */
        "r_corr_w22_virtio_console", /* Re-aim (corr-w22-virtio-console): corr pin mod admitted sorted */
        "r_corr_w23_irq_storm", /* Re-aim (corr-w23-irq-storm): corr pin mod admitted sorted */
        "r_corr_w23_post_userspace", /* Re-aim (corr-w23-post-userspace): corr pin mod admitted sorted */
        "r_corr_w23_second_pass", /* Re-aim (corr-w23-second-pass): corr pin mod admitted sorted */
        "r_corr_w23_tcp_handshake", /* Re-aim (corr-w23-tcp-handshake): corr pin mod admitted sorted */
        "r_corr_w24_ap_bringup_bound", /* Re-aim (corr-w24-ap-bringup-bound): corr pin mod admitted sorted */
        "r_corr_w24_blk_persist_verify", /* Re-aim (corr-w24-blk-persist-verify): corr pin mod admitted sorted */
        "r_corr_w24_boot_gen3", /* Re-aim (corr-w24-boot-gen3): corr pin mod admitted sorted */
        "r_corr_w24_cpuhp_online", /* Re-aim (corr-w24-cpuhp-online): corr pin mod admitted sorted */
        "r_corr_w24_dns_udp", /* Re-aim (corr-w24-dns-udp): corr pin mod admitted sorted */
        "r_corr_w24_guest_tick", /* Re-aim (corr-w24-guest-tick): corr pin mod admitted sorted */
        "r_corr_w24_http_complete", /* Re-aim (corr-w24-http-complete): corr pin mod admitted sorted */
        "r_corr_w24_http_fetch", /* Re-aim (corr-w24-http-fetch): corr pin mod admitted sorted */
        "r_corr_w24_hvc0_input", /* Re-aim (corr-w24-hvc0-input): corr pin mod admitted sorted */
        "r_corr_w24_init_progress", /* Re-aim (corr-w24-init-progress): corr pin mod admitted sorted */ /* heal (audit-merge-28): admit moved to sorted position -- the lane's sorted admit unioned past the later-landing corr-w24-third-reset-bound member at merge b297aeee9 (position artifact, no semantic effect) */
        "r_corr_w24_multi_conn", /* Re-aim (corr-w24-multi-conn): corr pin mod admitted sorted */
        "r_corr_w24_post_exec_io", /* Re-aim (corr-w24-post-exec-io): corr pin mod admitted sorted */
        "r_corr_w24_third_reset_bound", /* Re-aim (corr-w24-third-reset-bound): corr pin mod admitted sorted */
        "r_corr_w24_virtio_rng", /* Re-aim (corr-w24-virtio-rng): corr pin mod admitted sorted */
        "r_corr_w25_acct", /* Re-aim (corr-w25-acct): corr pin mod admitted sorted */
        "r_corr_w25_acfix_rev", /* Re-aim (corr-w25-acfix-rev): corr pin mod admitted sorted */
        "r_corr_w25_acrev", /* Re-aim (corr-w25-acrev): corr pin mod admitted sorted */
        "r_corr_w25_arch", /* Re-aim (corr-w25-arch): corr pin mod admitted sorted */
        "r_corr_w25_audit_mega2", /* Re-aim (corr-w25-audit-mega2): corr pin mod admitted sorted */
        "r_corr_w25_blk_write_path", /* Re-aim (corr-w25-blk-write-path): corr pin mod admitted sorted */
        "r_corr_w25_bpf", /* Re-aim (corr-w25-bpf): corr pin mod admitted sorted */
        "r_corr_w25_broker_dropbomb", /* Re-aim (corr-w25-broker-dropbomb): corr pin mod admitted sorted */
        "r_corr_w25_cachestat", /* Re-aim (corr-w25-cachestat): corr pin mod admitted sorted */
        "r_corr_w25_cap2", /* Re-aim (corr-w25-cap2): corr pin mod admitted sorted */
        "r_corr_w25_cap_prctl", /* Re-aim (corr-w25-cap-prctl): corr pin mod admitted sorted */
        "r_corr_w25_chroot_pivot", /* Re-aim (corr-w25-chroot-pivot): corr pin mod admitted sorted */
        "r_corr_w25_close_range", /* Re-aim (corr-w25-close-range): corr pin mod admitted sorted */
        "r_corr_w25_component", /* Re-aim (corr-w25-component): corr pin mod admitted sorted */
        "r_corr_w25_copy_file_range", /* Re-aim (corr-w25-copy-file-range): corr pin mod admitted sorted */
        "r_corr_w25_corr_vu", /* Re-aim (corr-w25-corr-vu): corr pin mod admitted sorted */
        "r_corr_w25_cur_rev", /* Re-aim (corr-w25-cur-rev): corr pin mod admitted sorted */
        "r_corr_w25_dns_resolve", /* Re-aim (corr-w25-dns-resolve): corr pin mod admitted sorted */
        "r_corr_w25_epoll", /* Re-aim (corr-w25-epoll): corr pin mod admitted sorted */
        "r_corr_w25_epoll_pwait2", /* Re-aim (corr-w25-epoll-pwait2): corr pin mod admitted sorted */
        "r_corr_w25_ept_fixes", /* Re-aim (corr-w25-ept-fixes): corr pin mod admitted sorted */
        "r_corr_w25_eventfd", /* Re-aim (corr-w25-eventfd): corr pin mod admitted sorted */
        "r_corr_w25_exit_freeze", /* Re-aim (corr-w25-exit-freeze): corr pin mod admitted sorted */
        "r_corr_w25_faccessat2", /* Re-aim (corr-w25-faccessat2): corr pin mod admitted sorted */
        "r_corr_w25_fadvise", /* Re-aim (corr-w25-fadvise): corr pin mod admitted sorted */
        "r_corr_w25_fchmodat2", /* Re-aim (corr-w25-fchmodat2): corr pin mod admitted sorted */
        "r_corr_w25_fd_notify", /* Re-aim (corr-w25-fd-notify): corr pin mod admitted sorted */
        "r_corr_w25_file_mmap", /* Re-aim (corr-w25-file-mmap): corr pin mod admitted sorted */
        "r_corr_w25_fileio_persist", /* Re-aim (corr-w25-fileio-persist): corr pin mod admitted sorted */
        "r_corr_w25_fifo_pipe", /* Re-aim (corr-w25-fifo-pipe): corr pin mod admitted sorted */
        "r_corr_w25_fix_cap_lifecycle_rev", /* Re-aim (corr-w25-fix-cap-lifecycle-rev): corr pin mod admitted sorted */
        "r_corr_w25_fix_capspace_rev", /* Re-aim (corr-w25-fix-capspace-rev): corr pin mod admitted sorted */
        "r_corr_w25_fix_fault_entry_rev", /* Re-aim (corr-w25-fix-fault-entry-rev): corr pin mod admitted sorted */
        "r_corr_w25_fix_irq_ipi_rev", /* Re-aim (corr-w25-fix-irq-ipi-rev): corr pin mod admitted sorted */
        "r_corr_w25_fix_pmm_cdt_rev", /* Re-aim (corr-w25-fix-pmm-cdt-rev): corr pin mod admitted sorted */
        "r_corr_w25_fix_tlb_rev", /* Re-aim (corr-w25-fix-tlb-rev): corr pin mod admitted sorted */
        "r_corr_w25_fix_vmx_worldswitch_rev", /* Re-aim (corr-w25-fix-vmx-worldswitch-rev): corr pin mod admitted sorted */
        "r_corr_w25_fix_vspace_memory_rev", /* Re-aim (corr-w25-fix-vspace-memory-rev): corr pin mod admitted sorted */
        "r_corr_w25_fix_vspace_ucv", /* Re-aim (corr-w25-fix-vspace-ucv): corr pin mod admitted sorted */
        "r_corr_w25_fork_exec", /* Re-aim (corr-w25-fork-exec): corr pin mod admitted sorted */
        "r_corr_w25_fspick", /* Re-aim (corr-w25-fspick): corr pin mod admitted sorted */
        "r_corr_w25_fsync_dir", /* Re-aim (corr-w25-fsync-dir): corr pin mod admitted sorted */
        "r_corr_w25_futex", /* Re-aim (corr-w25-futex): corr pin mod admitted sorted */
        "r_corr_w25_futex_waitv", /* Re-aim (corr-w25-futex-waitv): corr pin mod admitted sorted */
        "r_corr_w25_getrandom", /* Re-aim (corr-w25-getrandom): corr pin mod admitted sorted */
        "r_corr_w25_handle_at", /* Re-aim (corr-w25-handle-at): corr pin mod admitted sorted */
        "r_corr_w25_heal_ambient20_rev", /* Re-aim (corr-w25-heal-ambient20-rev): corr pin mod admitted sorted */
        "r_corr_w25_inotify", /* Re-aim (corr-w25-inotify): corr pin mod admitted sorted */
        "r_corr_w25_io_irte", /* Re-aim (corr-w25-io-irte): corr pin mod admitted sorted */

        "r_corr_w25_io_amd", /* Re-aim (corr-w25-io-amd): corr pin mod admitted sorted */
        "r_corr_w25_io_uring", /* Re-aim (corr-w25-io-uring): corr pin mod admitted sorted */
        "r_corr_w25_iommu2", /* Re-aim (corr-w25-iommu2): corr pin mod admitted sorted */
        "r_corr_w25_ipc_doors", /* Re-aim (corr-w25-ipc-doors): corr pin mod admitted sorted */
        "r_corr_w25_ipc_pairing", /* Re-aim (corr-w25-ipc-pairing): corr pin mod admitted sorted */
        "r_corr_w25_ipv6", /* Re-aim (corr-w25-ipv6): corr pin mod admitted sorted */
        "r_corr_w25_itimer", /* Re-aim (corr-w25-itimer): corr pin mod admitted sorted */
        "r_corr_w25_kcmp", /* Re-aim (corr-w25-kcmp): corr pin mod admitted sorted */
        "r_corr_w25_keyctl", /* Re-aim (corr-w25-keyctl): corr pin mod admitted sorted */
        "r_corr_w25_landlock", /* Re-aim (corr-w25-landlock): corr pin mod admitted sorted */
        "r_corr_w25_ld2_bootinfo", /* Re-aim (corr-w25-ld2-bootinfo): this lane's pin mod admitted sorted */
        "r_corr_w25_ld2_residues", /* Re-aim (corr-w25-ld2-residues): this lane's pin mod admitted sorted */
        "r_corr_w25_lsr_doccell", /* Re-aim (corr-w25-lsr-doccell): corr pin mod admitted sorted */
        "r_corr_w25_lsr_rev1", /* Re-aim (corr-w25-lsr-rev1): corr pin mod admitted sorted */
        "r_corr_w25_madvise", /* Re-aim (corr-w25-madvise): corr pin mod admitted sorted */
        "r_corr_w25_map_shadow_stack", /* Re-aim (corr-w25-map-shadow-stack): corr pin mod admitted sorted */
        "r_corr_w25_mega2_rev", /* Re-aim (corr-w25-mega2-rev): corr pin mod admitted sorted */
        "r_corr_w25_membarrier", /* Re-aim (corr-w25-membarrier): corr pin mod admitted sorted */
        "r_corr_w25_memfd_seal", /* Re-aim (corr-w25-memfd-seal): corr pin mod admitted sorted */
        "r_corr_w25_memfd_secret", /* Re-aim (corr-w25-memfd-secret): corr pin mod admitted sorted */
        "r_corr_w25_mempolicy", /* Re-aim (corr-w25-mempolicy): corr pin mod admitted sorted */
        "r_corr_w25_mempolicy_home", /* Re-aim (corr-w25-mempolicy-home): corr pin mod admitted sorted */
        "r_corr_w25_mm", /* Re-aim (corr-w25-mm): corr pin mod admitted sorted */
        "r_corr_w25_mmap_fault", /* Re-aim (corr-w25-mmap-fault): corr pin mod admitted sorted */
        "r_corr_w25_mremap", /* Re-aim (corr-w25-mremap): corr pin mod admitted sorted */
        "r_corr_w25_mount_api", /* Re-aim (corr-w25-mount-api): corr pin mod admitted sorted */
        "r_corr_w25_mount_fs", /* Re-aim (corr-w25-mount-fs): corr pin mod admitted sorted */
        "r_corr_w25_mount_setattr", /* Re-aim (corr-w25-mount-setattr): corr pin mod admitted sorted */
        "r_corr_w25_netlink_route", /* Re-aim (corr-w25-netlink-route): corr pin mod admitted sorted */
        "r_corr_w25_perf_event", /* Re-aim (corr-w25-perf-event): corr pin mod admitted sorted */
        "r_corr_w25_physdeny_swallow", /* Re-aim (corr-w25-physdeny-swallow): corr pin mod admitted sorted */
        "r_corr_w25_pidfd", /* Re-aim (corr-w25-pidfd): corr pin mod admitted sorted */
        "r_corr_w25_pkeys", /* Re-aim (corr-w25-pkeys): corr pin mod admitted sorted */
        "r_corr_w25_platform", /* Re-aim (corr-w25-platform): corr pin mod admitted sorted */
        "r_corr_w25_pmm_freedoc", /* Re-aim (corr-w25-pmm-freedoc): corr pin mod admitted sorted */
        "r_corr_w25_posix_mq", /* Re-aim (corr-w25-posix-mq): corr pin mod admitted sorted */
        "r_corr_w25_posix_timer", /* Re-aim (corr-w25-posix-timer): corr pin mod admitted sorted */
        "r_corr_w25_ppoll", /* Re-aim (corr-w25-ppoll): corr pin mod admitted sorted */
        "r_corr_w25_process_madvise", /* Re-aim (corr-w25-process-madvise): corr pin mod admitted sorted */
        "r_corr_w25_process_mrelease", /* Re-aim (corr-w25-process-mrelease): corr pin mod admitted sorted */
        "r_corr_w25_process_vm", /* Re-aim (corr-w25-process-vm): corr pin mod admitted sorted */
        "r_corr_w25_pthread", /* Re-aim (corr-w25-pthread): corr pin mod admitted sorted */
        "r_corr_w25_ptrace", /* Re-aim (corr-w25-ptrace): corr pin mod admitted sorted */
        "r_corr_w25_quotactl", /* Re-aim (corr-w25-quotactl): corr pin mod admitted sorted */
        "r_corr_w25_restart_syscall", /* Re-aim (corr-w25-restart-syscall): corr pin mod admitted sorted */
        "r_corr_w25_rlimit_rusage", /* Re-aim (corr-w25-rlimit-rusage): corr pin mod admitted sorted */
        "r_corr_w25_rseq", /* Re-aim (corr-w25-rseq): corr pin mod admitted sorted */
        "r_corr_w25_rtc_wallclock", /* Re-aim (corr-w25-rtc-wallclock): corr pin mod admitted sorted */
        "r_corr_w25_sched", /* Re-aim (corr-w25-sched): corr pin mod admitted sorted */
        "r_corr_w25_sched_affinity_wake", /* Re-aim (corr-w25-sched-affinity-wake): corr pin mod admitted sorted */
        "r_corr_w25_sched_attr", /* Re-aim (corr-w25-sched-attr): corr pin mod admitted sorted */
        "r_corr_w25_sched_nits", /* Re-aim (corr-w25-sched-nits): corr pin mod admitted sorted */
        "r_corr_w25_sched_switch_reap", /* Re-aim (corr-w25-sched-switch-reap): this lane's pin mod admitted sorted */
        "r_corr_w25_scm_rights", /* Re-aim (corr-w25-scm-rights): corr pin mod admitted sorted */
        "r_corr_w25_seccomp", /* Re-aim (corr-w25-seccomp): corr pin mod admitted sorted */
        "r_corr_w25_sendfile", /* Re-aim (corr-w25-sendfile): corr pin mod admitted sorted */
        "r_corr_w25_shared", /* Re-aim (corr-w25-shared): corr pin mod admitted sorted */
        "r_corr_w25_signal_delivery", /* Re-aim (corr-w25-signal-delivery): corr pin mod admitted sorted */
        "r_corr_w25_signalfd", /* Re-aim (corr-w25-signalfd): corr pin mod admitted sorted */
        "r_corr_w25_space_doors", /* Re-aim (corr-w25-space-doors): corr pin mod admitted sorted */
        "r_corr_w25_splice", /* Re-aim (corr-w25-splice): corr pin mod admitted sorted */
        "r_corr_w25_statfs", /* Re-aim (corr-w25-statfs): corr pin mod admitted sorted */
        "r_corr_w25_statx", /* Re-aim (corr-w25-statx): corr pin mod admitted sorted */
        "r_corr_w25_syncfs", /* Re-aim (corr-w25-syncfs): corr pin mod admitted sorted */
        "r_corr_w25_syslog_kmsg", /* Re-aim (corr-w25-syslog-kmsg): corr pin mod admitted sorted */
        "r_corr_w25_sysv_sem", /* Re-aim (corr-w25-sysv-sem): corr pin mod admitted sorted */
        "r_corr_w25_sysv_msq", /* Re-aim (corr-w25-sysv-msq): corr pin mod admitted sorted */
        "r_corr_w25_sysv_shm", /* Re-aim (corr-w25-sysv-shm): corr pin mod admitted sorted */
        "r_corr_w25_tcp_listen", /* Re-aim (corr-w25-tcp-listen): corr pin mod admitted sorted */
        "r_corr_w25_timer_genkey", /* Re-aim (corr-w25-timer-genkey): corr pin mod admitted sorted */
        "r_corr_w25_timerfd", /* Re-aim (corr-w25-timerfd): corr pin mod admitted sorted */
        "r_corr_w25_u31_rev1", /* Re-aim (corr-w25-u31-rev1): corr pin mod admitted sorted */
        "r_corr_w25_u31r1_records", /* Re-aim (corr-w25-u31r1-records): corr pin mod admitted sorted */
        "r_corr_w25_udp_datagram", /* Re-aim (corr-w25-udp-datagram): corr pin mod admitted sorted */
        "r_corr_w25_unix_socket", /* Re-aim (corr-w25-unix-socket): corr pin mod admitted sorted */
        "r_corr_w25_unshare", /* Re-aim (corr-w25-unshare): corr pin mod admitted sorted */
        "r_corr_w25_untyped_rev", /* Re-aim (integrator post-#764): seat restored -- union-eaten in the merge window */
        "r_corr_w25_userfaultfd", /* Re-aim (corr-w25-userfaultfd): corr pin mod admitted sorted */
        "r_corr_w25_vcpu_inject", /* Re-aim (corr-w25-vcpu-inject): corr pin mod admitted sorted */
        "r_corr_w25_vcpu_lifecycle_order", /* Re-aim (corr-w25-vcpu-lifecycle-order): corr pin mod admitted sorted */
        "r_corr_w25_vcpu_pending_relatch", /* Re-aim (corr-w25-vcpu-pending-relatch): corr pin mod admitted sorted */
        "r_corr_w25_vfs_links", /* Re-aim (corr-w25-vfs-links): corr pin mod admitted sorted */
        "r_corr_w25_virtio", /* Re-aim (corr-w25-virtio): corr pin mod admitted sorted */
        "r_corr_w25_virtio_dev_rev", /* Re-aim (corr-w25-virtio-dev-rev): corr pin mod admitted sorted */
        "r_corr_w25_vmx_rip_order", /* Re-aim (corr-w25-vmx-rip-order): corr pin mod admitted sorted */
        "r_corr_w25_xattr", /* Re-aim (corr-w25-xattr): corr pin mod admitted sorted */
        "r_d3_audit1",
        "r_d3_corr",
        "r_deep_interrupt_audit", /* Re-aim (deep-interrupt-audit): audit mod admitted sorted */
        "r_door1_corr", /* Re-aim (door1-corr): this lane's pin mod admitted sorted */
        "r_door2_corr", /* Re-aim (door2-corr): this lane's pin mod admitted sorted */
        "r_door2_r1_corr", /* Re-aim (door2-r1-corr): this lane's pin mod admitted sorted */
        "r_door2_r1_rev1", /* Re-aim (door2-r1-rev-1): this lane's pin mod admitted sorted */
        "r_door2_rev1", /* Re-aim (door2-rev-1): this lane's pin mod admitted sorted */
        "r_door9_corr", /* Re-aim (door9-corr): this lane's pin mod admitted sorted */
        "r_door_3",     /* Re-aim (door-3): this lane's pin mod admitted sorted */
        "r_door_3_l1",  /* Re-aim (door-3-l1): this lane's pin mod admitted sorted */
        "r_door_3_l2",  /* Re-aim (door-3-l2): this lane's pin mod admitted sorted */
        "r_door_8",     /* Re-aim (door-8): this lane's pin mod admitted sorted */
        "r_door_8_r1",  /* Re-aim (door-8-r1): this lane's pin mod admitted sorted */
        "r_door_contract", /* Re-aim (door-contract): this lane's pin mod admitted sorted */
        "r_e2e_lifecycle_soak", /* Re-aim (e2e-lifecycle-soak): this lane's pin mod admitted sorted */
        "r_e2e_platform", /* Re-aim (e2e-platform): this lane's pin mod admitted sorted */
        "r_e2e_shell_lifecycle", /* Re-aim (e2e-shell-lifecycle): this lane's mod admitted sorted */
        "r_e2e_userland_services", /* Re-aim (e2e-userland-services): this lane's mod admitted sorted */
        "r_e2e_vfs_storage", /* Re-aim (e2e-vfs-storage): this lane's pin mod admitted sorted */

        "r_echo_bounds", /* Re-aim (echo-bounds): this lane's mod admitted sorted */
        "r_echo_envp_argc0", /* Re-aim (echo-envp-argc0): this lane's mod admitted sorted */
        "r_echo_readback_r1",
        "r_evid1",
        "r_evid_corr",
        "r_evid_r1_corr",
        "r_evid_rev1",
        "r_exit_status_r1_rev1", /* Re-aim (exit-status-r1-rev-1): this lane's mod admitted sorted */
        "r_exit_status_r2_corr", /* Re-aim (exit-status-r2-corr): this lane's mod admitted sorted */
        "r_exit_status_r2_rev1", /* Re-aim (exit-status-r2-rev-1): this lane's mod admitted sorted */
        "r_exit_status_rev1",    /* Re-aim (exit-status-rev-1): this lane's mod admitted sorted */
        // Re-aim (merge exit-status-1): END-append union.
        "r_exit_status1", /* Re-aim (exit-status-1): this lane's mod admitted at END */
        "r_exit_status_r1_corr", /* Re-aim (exit-status-r1-corr): this lane's mod admitted at END */
        "r_exp_revoke",   /* Re-aim (exp-revoke): this lane's pin mod admitted sorted */
        "r_exp_irq",      /* Re-aim (exp-irq): this lane's mod admitted sorted */
        "r_ext_cap_rights",
        "r_ext_cfgspace", /* EXT-CFGSPACE: sorted module admit */
        "r_ext_cpuid_msr_policy", /* EXT-ENUM: sorted module admit */
        "r_ext_ept_correctness", /* EXT-EPT: bounded production evidence */
        "r_ext_event_injection", /* EXT-INJECTION: sorted production-proof admit */
        "r_ext_interrupt_correctness",
        "r_ext_iommu_dma", /* EXT-IOMMU-DMA: sorted module admit */
        "r_ext_reset_correctness", /* Re-aim (ext-reset-correctness): sorted module admit */
        "r_ext_smp_concurrency", /* Re-aim (ext-smp-concurrency): sorted module admit */
        "r_ext_smp_ipi",  /* Re-aim (ext-smp-ipi): module admit */
        "r_ext_timer",
        "r_ext_vcpu_init", /* Re-aim (ext-vcpu-init): sorted module admit */
        "r_ext_virtq_correctness",
        "r_ext_vmcs_state", /* Re-aim (ext-vmcs-state): sorted module admit */
        "r_fabric_hygiene", /* Re-aim (fabric-hygiene): this lane's mod admitted sorted */
        "r_fix_sched_idle", /* Re-aim (w25-sched-idle): sorted module admit */
        "r_fix_ipc_signal_gen", /* Re-aim (w25-ipc-signal-gen): sorted module admit */
        "r_fix_arch_diag", /* Re-aim (w25-arch-diag): this lane's mod admitted sorted */
        "r_fix_boot_deposit", /* Re-aim (w25-boot-deposit): this lane's mod admitted sorted */
        "r_fix_v03_virtio_enable", /* Re-aim (w25-v03-virtio-enable): sorted module admit */
        "r_fix_vmx_ept",        /* Re-aim (w25-vmx-ept): sorted module admit */
        "r_fix_w25_dma_record", /* Re-aim (dma-record-fix): sorted module admit */
        "r_fix_cap_destroy", /* Re-aim (w25-cap-destroy): this lane's mod admitted sorted */
        "r_fix_loader_harden", /* Re-aim (w25-loader-harden): this lane's mod admitted sorted */
        "r_fix_w25_ipc_signal_wake", /* Re-aim (w25-fix-ipc-signal-wake): sorted module admit */
        "r_fix_w25_ipc_threads", /* Re-aim (fix-w25-ipc-threads): sorted module admit */
        "r_fix_w25_irq_ipi", /* Re-aim (fix-irq-ipi): this lane's pin mod admitted sorted */
        "r_fix_w25_irq_kick_wedge", /* Re-aim (irq-kick-wedge-fix): sorted module admit */
        "r_fix_w25_sys2_atomicity", /* Re-aim (w25-sys2-atomicity): this lane's mod admitted sorted */
        "r_fix_w25_sys2_vspace", /* Re-aim (w25-sys2-vspace): sorted module admit */
        "r_fix_vmm_destroy", /* Re-aim (w25-vmm-destroy): sorted module admit */
        "r_fix_vfs_mock", /* Re-aim (w25-vfs-mock): sorted module admit */
        "r_fix_w25_acpi_firmware", /* Re-aim (w25-fix-acpi-firmware): sorted module admit */
        "r_fix_w25_ucv_aliasing", /* Re-aim (w25-ucv-aliasing): sorted module admit */
        "r_fix_w25_broker_dropbomb", /* Re-aim (w25-broker-dropbomb): sorted module admit */
        "r_fix_w25_cap_lifecycle", /* Re-aim (fix-w25-cap-lifecycle): sorted module admit */
        "r_fix_w25_capspace", /* Re-aim (w25-capspace): sorted module admit */
        "r_fix_w25_component_parser", /* Re-aim (w25-fix-component-parser): sorted module admit */
        "r_fix_w25_loader", /* Re-aim (fix-w25-loader): sorted module admit */
        "r_fix_w25_loader_spawn", /* Re-aim (fix-w25-loader-spawn): sorted module admit */
        "r_fix_w25_tlb_liveness", /* Re-aim (w25-fix-tlb-liveness): sorted module admit */
        "r_fix_w25_untyped_retype", /* Re-aim (w25-fix-untyped-retype): sorted module admit */
        "r_fix_w25_fault_entry", /* Re-aim (fix-w25-fault-entry): sorted module admit */
        "r_fix_w25_pci_config", /* Re-aim (w25-fix-pci-config): sorted module admit */
        "r_fix_w25_pmm_cdt", /* Re-aim (fix-w25-pmm-cdt): sorted module admit */
        "r_fix_w25_sched_smp", /* Re-aim (fix-w25-sched-smp): sorted module admit */
        "r_fix_w25_vmexit_dispatch", /* Re-aim (w25-fix-vmexit-dispatch): sorted module admit */
        "r_fix_w25_virtio_dev", /* Re-aim (w25-virtio-dev): sorted module admit */
        "r_fix_w25_vmx_worldswitch", /* Re-aim (fix-w25-vmx-worldswitch): sorted module admit */
        "r_fix_w25_vspace_memory", /* Re-aim (fix-w25-vspace-memory): sorted module admit */
        "r_fp1",
        "r_fp1_corr",
        "r_fp_rev1",
        "r_g12",
        "r_g13",
        "r_g14",
        "r_g15",
        "r_g16",
        "r_g17",
        "r_g18",
        "r_g18_r1_corr",
        "r_g18_rev1",
        "r_g19",
        "r_g1_corr",
        "r_g20",
        "r_g21",
        "r_g22",
        "r_g22_r1_corr",
        "r_g22_r1_corr_rev1",
        "r_g22_r2_corr",
        "r_g22_r2_corr_rev1",
        "r_g22_r3_corr",
        "r_g22_rev1",
        "r_g23",
        "r_g24",
        "r_g25",
        "r_g26",
        "r_g27",
        "r_g4_corr",
        "r_g_audit1",
        "r_g_corr3",
        "r_g_rev3",
        "r_g_rev4",
        "r_i1_corr",
        "r_i1_corr2",
        "r_i2_corr",
        "r_i_audit1",
        "r_i_rev1",
        "r_i_rev2",
        "r_i_rev3",
        "r_init_audit1",
        "r_init_corr1",
        "r_init_r1_corr",
        "r_init_rev1",
        "r_iommu_audit1",
        "r_iommu_corr",
        "r_iommu_r1_corr",
        "r_iommu_rev1",
        "r_ipc_audit1",
        "r_ipc_corr",
        "r_ipc_fase0", /* Re-aim (ipc-fase0): the model+harness mod admitted sorted */
        "r_ipc_fase1", /* Re-aim (ipc-fase1): the buffer+window mod admitted sorted */
        "r_ipc_fase2", /* Re-aim (ipc-fase2): the NB doors mod admitted sorted */
        "r_ipc_fase3", /* Re-aim (ipc-fase3): the symmetric-reply mod admitted sorted */
        "r_ipc_fase4", /* Re-aim (ipc-fase4): the bound-notifications mod admitted sorted */
        "r_ipc_fase5", /* Re-aim (ipc-fase5): the absolute-deadline mod admitted sorted */
        "r_ipc_fase6", /* Re-aim (ipc-fase6): the pi-honesty mod admitted sorted */
        "r_ipc_r1_corr",
        "r_ipc_rev1",
        "r_kvcache_audit1",
        "r_kvcache_corr",
        "r_kvcache_r1_corr",
        "r_kvcache_r1_rev",
        "r_kvcache_r2_corr",
        // Re-aim (kvcache-r2-rev-1): review pin file admitted at END.
        "r_kvcache_r2_rev1",
        // Re-aim (kvcache-r3-corr): corrective pin file admitted at END.
        "r_kvcache_r3_corr",
        "r_kvcache_rev1",
        "r_least_privilege", /* Re-aim (least-privilege): this lane's pin mod admitted sorted */
        // Re-aim (least-privilege-r1): corrective pin file admitted sorted.
        "r_least_privilege_r1",
        "r_llm_audit1",
        "r_llm_corr",
        "r_llm_corr1",
        "r_llm_r1_corr",
        "r_llm_r1_rev",
        "r_llm_r2_corr",
        "r_llm_rev1",
        "r_lo_audit1",
        "r_lo_corr",
        "r_lo_rev1",
        "r_m38_2",
        "r_mem_audit1",
        "r_mem_corr",
        "r_mem_r1_corr",
        "r_mem_rev1",
        "r_mm_audit1",
        "r_mm_corr1",
        "r_mm_rev1",     /* Re-aim (merge mm-rrc) */
        "r_mm_rrc_rev1", /* Re-aim (merge mm-rrc) */
        "r_pci_audit1",
        "r_pci_corr",
        "r_pci_rev1",
        "r_pci_rev1_corr",
        "r_pdpt_corr",
        "r_pdpt_rev1",
        "r_plat_audit1",
        "r_plat_corr",
        "r_plat_rev1",
        "r_plat_wire1",
        "r_plat_wire2",
        "r_plat_wire2_rev",
        "r_plat_wire_r1_corr",
        "r_plat_wire_rev1",
        "r_post_wavec_corr2_runner",
        "r_pm_domain",         /* Re-aim (pm-domain): this lane's mod admitted sorted */
        "r_pm_domain_r1",      /* Re-aim (pm-domain-r1-corr): this lane's mod admitted sorted */
        "r_pm_failure_domain", /* Re-aim (pm-failure-domain): this lane's mod admitted sorted */
        // Re-aim (pm-failure-domain-r1): r1 corrective pin file admitted sorted.
        "r_pm_failure_domain_r1",
        // Re-aim (pm-failure-domain-r2): r2 corrective pin file admitted sorted.
        "r_pm_failure_domain_r2",
        // Re-aim (pm-failure-domain-r3): r3 corrective pin file admitted sorted.
        "r_pm_failure_domain_r3",
        // Re-aim (pm-register): this lane's pin file admitted sorted.
        "r_pm_register",
        // Re-aim (pm-register-r1): corrective pin file admitted sorted.
        "r_pm_register_r1",
        "r_pm_wait",              /* Re-aim (pm-wait): this lane's mod admitted sorted */
        "r_pmint_r1_corr", /* Re-aim (pm-internals-r1-corr): this lane's mod admitted sorted */
        "r_probe_death_siblings", /* Re-aim (corr-probe-death-siblings): this lane's mod admitted sorted */
        "r_registry_lease",       /* Re-aim (registry-lease): this lane's mod admitted sorted */
        /* Re-aim (merge registry-lease): MODS union */
        // Re-aim (registry-lease-r1-corr): corrective pin file admitted sorted.
        "r_registry_lease_r1_corr",
        // Re-aim (registry-lease-r2-corr): r2 corrective pin file admitted sorted.
        "r_registry_lease_r2_corr",
        // Re-aim (registry-tidpin): this lane's pin file admitted sorted.
        "r_registry_tidpin",
        // Re-aim (rev2-corr-echo-gate-defaults): re-review pin file admitted sorted.
        "r_rev2_corr_echo_gate_defaults",
        "r_rev_audit_arch", /* Re-aim (rev-audit-arch): rev-of-audit pin mod admitted sorted */
        "r_rev_audit_cap2", /* Re-aim (rev-audit-cap2): rev-of-audit pin mod admitted sorted */
        "r_rev_audit_component", /* Re-aim (rev-audit-component): rev-of-audit pin mod admitted sorted */
        "r_rev_audit_ipc_threads", /* Re-aim (rev-audit-ipc-threads): rev-of-audit pin mod admitted sorted */
        "r_rev_audit_mm", /* Re-aim (rev-audit-mm): rev-of-audit pin mod admitted sorted */
        "r_rev_audit_platform", /* Re-aim (rev-audit-platform): rev-of-audit pin mod admitted sorted */
        "r_rev_audit_sched", /* Re-aim (rev-audit-sched): rev-of-audit pin mod admitted sorted */
        "r_rev_audit_virtio", /* Re-aim (rev-audit-virtio): rev-of-audit pin mod admitted sorted */
        // Re-aim (cnode-gates-d1-rev-1): review pin file admitted sorted.
        "r_rev_cnode_gates_d1",
        "r_rev_corr_acrev", /* Re-aim (rev-corr-acrev): corr-review pin mod admitted sorted */
        "r_rev_corr_affinity_wake", /* Re-aim (rev-corr-affinity-wake): corr-review pin mod admitted sorted */
        "r_rev_corr_arch", /* Re-aim (rev-corr-arch): corr-review pin mod admitted sorted */
        "r_rev_corr_cap2", /* Re-aim (rev-corr-cap2): corr-review pin mod admitted sorted */
        "r_rev_corr_cap_lifecycle_rev", /* Re-aim (rev-corr-cap-lifecycle-rev): corr-review pin mod admitted sorted */
        "r_rev_corr_component", /* Re-aim (rev-corr-component): corr-review pin mod admitted sorted */
        "r_rev_corr_cvrev", /* Re-aim (rev-corr-cvrev): corr-review pin mod admitted sorted */
        "r_rev_corr_io_irte", /* Re-aim (rev-corr-io-irte): corr-review pin mod admitted sorted */
        "r_rev_corr_ipc_doors", /* Re-aim (rev-corr-ipc-doors): corr-review pin mod admitted sorted */
        "r_rev_corr_ipc_pairing", /* Re-aim (rev-corr-ipc-pairing): corr-review pin mod admitted sorted */
        "r_rev_corr_io_amd", /* Re-aim (rev-corr-io-amd): corr-review pin mod admitted sorted */
        "r_rev_corr_ld2_bootinfo", /* Re-aim (rev-corr-ld2-bootinfo): corr-review pin mod admitted sorted */
        "r_rev_corr_ld2_residues", /* Re-aim (rev-corr-ld2-residues): corr-review pin mod admitted sorted */
        "r_rev_corr_lsr_doccell", /* Re-aim (rev-corr-lsr-doccell): corr-review pin mod admitted sorted */
        "r_rev_corr_lsr_rev1", /* Re-aim (rev-corr-lsr-rev1): corr-review pin mod admitted sorted */
        "r_rev_corr_mm", /* Re-aim (rev-corr-mm): corr-review pin mod admitted sorted */
        "r_rev_corr_platform", /* Re-aim (rev-corr-platform): corr-review pin mod admitted sorted */
        "r_rev_corr_pmm_cdt", /* Re-aim (rev-corr-pmm-cdt): corr-review pin mod admitted sorted */
        "r_rev_corr_pmm_freedoc", /* Re-aim (rev-corr-pmm-freedoc): corr-review pin mod admitted sorted */
        "r_rev_corr_sched_nits", /* Re-aim (rev-corr-sched-nits): corr-review pin mod admitted sorted */
        "r_rev_corr_sched_switch_reap", /* Re-aim (rev-corr-sched-switch-reap): corr-review pin mod admitted sorted */
        "r_rev_corr_space_doors", /* Re-aim (rev-corr-space-doors): corr-review pin mod admitted sorted */
        "r_rev_corr_u31_rev1", /* Re-aim (rev-corr-u31-rev1): corr-review pin mod admitted sorted */
        "r_rev_corr_u31r1_records", /* Re-aim (rev-corr-u31r1-records): corr-review pin mod admitted sorted */
        "r_rev_corr_vcpu_lifecycle_order", /* Re-aim (rev-corr-vcpu-lifecycle-order): corr-review pin mod admitted sorted */
        "r_rev_corr_vcpu_pending_relatch", /* Re-aim (rev-corr-vcpu-pending-relatch): corr-review pin mod admitted sorted */
        "r_rev_corr_virtio", /* Re-aim (rev-corr-virtio): corr-review pin mod admitted sorted */
        "r_rev_corr_vmx_rip_order", /* Re-aim (rev-corr-vmx-rip-order): corr-review pin mod admitted sorted */
        "r_rev_corr_vmx_ws", /* Re-aim (rev-corr-vmx-ws): rev-of-corr pin mod admitted sorted */
        "r_rev_door3_1", /* Re-aim (rev-door-3-1): review pin file admitted sorted */
        "r_rev_door_3_l1_1", /* Re-aim (rev-door-3-l1-1): re-review pin file admitted sorted */
        "r_rev_door_3_l2_1", /* Re-aim (rev-door-3-l2-1): re-review pin file admitted sorted */
        // Re-aim (door-8-rev-1): review pin file admitted sorted.
        "r_rev_door_8",
        // Re-aim (door-8-r1-rev-1): re-review pin file admitted sorted.
        "r_rev_door_8_r1",
        // Re-aim (rev-echo-gate-chain): review pin file admitted sorted.
        "r_rev_echo_gate_chain",
        "r_rev_exp_irq",   /* Re-aim (rev-exp-irq): review pin file admitted sorted */
        "r_rev_fix_cap_lifecycle", /* Re-aim (rev-w25-fix-cap-lifecycle): review pin mod admitted sorted */
        "r_rev_fix_ipc_threads", /* Re-aim (rev-fix-ipc-threads): review pin mod admitted sorted */
        "r_rev_fix_pmm_cdt", /* Re-aim (rev-fix-pmm-cdt): review pin mod admitted sorted */
        "r_rev_fix_vmx_worldswitch", /* Re-aim (rev-w25-fix-vmx-worldswitch): review pin mod admitted sorted */
        "r_rev_integrator_union", /* Re-aim (rev-integrator-union): review pin mod admitted sorted */
        "r_rev_ipc_fase0", /* Re-aim (rev-ipc-fase0): review pin mod admitted sorted */
        "r_rev_ipc_fase1", /* Re-aim (rev-ipc-fase1): review pin mod admitted sorted */
        "r_rev_ipc_fase2", /* Re-aim (rev-ipc-fase2): review pin mod admitted sorted */
        "r_rev_ipc_fase3", /* Re-aim (rev-ipc-fase3): review pin mod admitted sorted */
        "r_rev_ipc_fase4", /* Re-aim (rev-ipc-fase4): review pin mod admitted sorted */
        "r_rev_ipc_fase5", /* Re-aim (rev-ipc-fase5): review pin mod admitted sorted */
        "r_rev_ipc_fase6", /* Re-aim (rev-ipc-fase6): review pin mod admitted sorted */
        // Re-aim (least-privilege-rev-1): review pin file admitted sorted.
        "r_rev_least_privilege",
        // Re-aim (registry-tidpin-r2): r2 corrective pin file admitted sorted.
        "r_registry_tidpin_r2",
        // Re-aim (pm-domain-rev-1): review pin file admitted sorted.
        "r_rev_pm_domain",
        // Re-aim (pm-domain-r1-rev-1): re-review pin file admitted sorted.
        "r_rev_pm_domain_r1",
        // Re-aim (pm-failure-domain-rev-1): review pin file admitted sorted.
        "r_rev_pm_failure_domain",
        // Re-aim (pm-failure-domain-r1-rev-1): re-review pin file admitted sorted.
        "r_rev_pm_failure_domain_r1",
        // Re-aim (pm-failure-domain-r2-rev-1): re-review pin file admitted sorted.
        "r_rev_pm_failure_domain_r2",
        "r_rev_pm_failure_domain_r3",
        // Re-aim (rev-pm-register-1): review pin file admitted sorted.
        "r_rev_pm_register_1",
        // Re-aim (rev-pm-register-r1-1): review pin file admitted sorted.
        "r_rev_pm_register_r1_1",
        // Re-aim (rev-pm-internals-r1): review pin file admitted sorted.
        "r_rev_pmint_r1",
        // Re-aim (rev-probe-death-siblings): review pin file admitted sorted.
        "r_rev_probe_death_siblings",
        // Re-aim (rev-registry-2-r1): review pin file admitted sorted.
        "r_rev_registry_2_r1",
        // Re-aim (registry-lease-rev-1): review pin file admitted sorted.
        "r_rev_registry_lease",
        // Re-aim (registry-lease-r1-rev): re-review pin file admitted sorted.
        "r_rev_registry_lease_r1",
        // Re-aim (registry-tidpin-rev-1): review pin file admitted sorted.
        "r_rev_registry_tidpin",
        // Re-aim (rev-shell-envp-1): review pin file admitted sorted.
        "r_rev_shell_envp_1",
        // Re-aim (rev-shell-envp-r1-1): re-review pin file admitted sorted.
        "r_rev_shell_envp_r1_1",
        "r_rev_shell_envp_r2_1", /* Re-aim (rev-shell-envp-r2-1): re-review pin file admitted sorted */
        // Re-aim (slot-498-rev-1): re-review pin file admitted sorted.
        "r_rev_slot_498",
        // Re-aim (spawn-runv-rev-1): review pin file admitted sorted.
        "r_rev_spawn_runv",
        // Re-aim (spawn-runv-r1-rev): re-review pin file admitted sorted.
        "r_rev_spawn_runv_r1",
        // Re-aim (rev-shell-surface-r1): review pin file admitted sorted.
        "r_rev_ss_r1",
        // Re-aim (rev-tcg-ci-1): review pin file admitted sorted.
        "r_rev_tcg_ci_1",
        // Re-aim (rev-tcg-ci-r1): re-review pin file admitted sorted.
        "r_rev_tcg_ci_r1",
        // Re-aim (tcg-gate-rev-1): review pin file admitted sorted.
        "r_rev_tcg_gate",
        // Re-aim (tcg-gate-r1-rev-1): re-review pin file admitted sorted.
        "r_rev_tcg_gate_r1",
        // Re-aim (rev-tcg-smoke-2): review pin file admitted sorted.
        "r_rev_tcg_smoke2_1",
        // Re-aim (rev-tcg-smoke-2-r1): re-review pin file admitted sorted.
        "r_rev_ts2_r1",
        // Re-aim (rev-tcg-smoke-2-r2): re-review pin file admitted sorted.
        "r_rev_ts2_r2",
        // Re-aim (rev-ts2-r3): re-review pin file admitted sorted.
        "r_rev_ts2_r3",
        // Re-aim (rev-tcg-echo-readback-1): review module admitted.
        "r_rev_tcg_echo_readback_1",
        // Re-aim (rev-uart-rx-1): review pin file admitted sorted.
        "r_rev_uart_rx_1",
        // Re-aim (rev-uart-rx-r1-1): review pin file admitted sorted.
        "r_rev_uart_rx_r1_1",
        // Re-aim (rev-userland-rt-r1): re-review pin file admitted sorted.
        "r_rev_urt_r1",
        // Re-aim (rev-user-elf-args): review pin file admitted sorted.
        "r_rev_user_elf_args",
        // Re-aim (rev-vfs-reap): re-review pin file admitted sorted.
        "r_rev_vfs_reap",
        "r_rev_w1_dma_unmap_tcg", /* Re-aim (merge-w1-dma-unmap-tcg): this lane's pin mod admitted sorted */
        "r_rev_w1_linux_guest_kvm", /* Re-aim (merge-w1-linux-guest-kvm): review pin mod admitted sorted */
        // Re-aim (rev-w1-reclaim-thread): re-review pin file admitted sorted.
        "r_rev_w1_reclaim_thread",
        "r_rev_w1_vmx_exec_kvm", /* Re-aim (merge-w1-vmx-exec-kvm): review pin mod admitted sorted */
        "r_rev_w2_choreo_pool_headroom", /* Re-aim (rev-w2-choreo-pool-headroom): review pin mod admitted sorted */
        "r_rev_w2_i3b_kvm_intel", /* Re-aim (rev-w2-i3b-kvm-intel): review pin mod admitted sorted */
        // Re-aim (rev-w2-sharedframe-d1): review pin file admitted sorted.
        "r_rev_w2_sharedframe_d1",
        "r_rev_w2_vcpu_sregs_72", /* Re-aim (rev-w2-vcpu-sregs-72): review pin mod admitted sorted */
        "r_rev_w3_sharedframe_2mib", /* Re-aim (rev-w3-sharedframe-2mib): review pin mod admitted sorted */
        "r_rev_w3_sharedframe_dma_bind", /* Re-aim (rev-w3-sharedframe-dma-bind): review pin mod admitted sorted */
        "r_rev_w3_sharedframe_protect", /* Re-aim (rev-w3-sharedframe-protect): review pin mod admitted sorted */
        "r_rev_w3_linux_guest_r2",      /* this lane's review pin mod admitted sorted */
        "r_rev_w4_bzimage_consumer", /* Re-aim (rev-w4-bzimage-consumer): review pin mod admitted sorted */
        "r_rev_w4_scheduler_mutex_leak", /* Re-aim (rev-w4-scheduler-mutex-leak): review pin mod admitted sorted */
        "r_rev_w4_sharedframe_1gib", /* Re-aim (rev-w4-sharedframe-1gib): review pin mod admitted sorted */
        "r_rev_w4_vcpu_sregs_live_write", /* this lane's review pin mod admitted sorted */
        "r_rev_w5_sharedframe_nested", /* Re-aim (rev-w5-sharedframe-nested): review pin mod admitted sorted */
        "r_rev_w5_sharedframe_protect_leaf", /* Re-aim (rev-w5-sharedframe-protect-leaf): review pin mod admitted sorted */
        // Re-aim (rev-w5-sharedframe-rights-narrowing): review pin file admitted sorted.
        "r_rev_w5_sharedframe_rights_narrowing",
        "r_rev_w5_sharedframe_uc_iomem", /* Re-aim (rev-w5-sharedframe-uc-iomem): review pin mod admitted sorted */
        "r_rev_w6_dma_bind_perms", /* Re-aim (rev-w6-dma-bind-perms): review pin mod admitted sorted */
        "r_rev_w6_gmem_large_map", /* Re-aim (rev-w6-gmem-large-map): review pin mod admitted sorted */
        "r_rev_w6_sf_dma_program", /* Re-aim (rev-w6-sf-dma-program): review pin mod admitted sorted */
        "r_rev_w7_iommu_multi_device", /* Re-aim (rev-w7-iommu-multi-device): review pin mod admitted sorted */
        "r_rev_w7_sf_dma_unbind", /* Re-aim (rev-w7-sf-dma-unbind): review pin mod admitted sorted */
        "r_rev_w7_linux_guest_init", /* Re-aim (rev-w7-linux-guest-init): review pin mod admitted sorted */
        "r_rev_w8_dma_bind_widen", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_rev_w8_sparse_init_null", /* Re-aim (rev-w8-sparse-init-null): review pin mod admitted sorted */
        "r_rev_w9_iommu_nested_shadow", /* Re-aim (rev-w9-iommu-nested-shadow): review pin mod admitted sorted */
        "r_rev_w10_ddenv", /* Re-aim (rev-w10-ddenv-effective-scope): review pin mod admitted sorted */
        "r_rev_w10_guest_tick", /* Re-aim (rev-w10-guest-tick): review pin mod admitted sorted */
        "r_rev_w11_hpet_ioapic", /* Re-aim (rev-w11-hpet-ioapic): review pin mod admitted sorted */
        "r_rev_w11_virtio_blk", /* Re-aim (rev-w11-virtio-blk): review pin mod admitted sorted */
        "r_rev_w12_virtio_net", /* Re-aim (rev-w12-virtio-net): review pin mod admitted sorted */
        "r_rev_w13_guest_oom", /* Re-aim (rev-w13-guest-oom): review pin mod admitted sorted */
        "r_rev_w13_pci_hostbridge", /* Re-aim (rev-w13-pci-hostbridge): review pin mod admitted sorted */
        "r_rev_w13_pic_8259",       /* Re-aim (rev-w13-pic-8259): review pin mod admitted sorted */
        "r_rev_w13_self_ipi",       /* Re-aim (rev-w13-self-ipi): review pin mod admitted sorted */
        "r_rev_w13_uart16550_rx", /* Re-aim (rev-w13-uart16550-rx): review pin mod admitted sorted */
        "r_rev_w13_virtio_rng",   /* Re-aim (rev-w13-virtio-rng): review pin mod admitted sorted */
        "r_rev_w14_console_echo", /* Re-aim (rev-w14-console-echo): review pin mod admitted sorted */
        "r_rev_w14_userfault_thread7", /* Re-aim (rev-w14-userfault-thread7): review pin mod admitted sorted */
        "r_rev_w14_virtio_blk_e2e", /* Re-aim (rev-w14-virtio-blk-e2e): review pin mod admitted sorted */
        "r_rev_w14_virtio_msix", /* Re-aim (rev-w14-virtio-msix): review pin mod admitted sorted */
        "r_rev_w15_blk_mount",   /* Re-aim (rev-w15-blk-mount): review pin mod admitted sorted */
        "r_rev_w15_exception_delivery", /* Re-aim (rev-w15-exception-delivery): review pin mod admitted sorted */
        "r_rev_w15_halt_wake", /* Re-aim (rev-w15-halt-wake): review pin mod admitted sorted */
        "r_rev_w15_init_runs", /* Re-aim (rev-w15-init-runs): review pin mod admitted sorted */
        "r_rev_w15_net_bind",  /* Re-aim (rev-w15-net-bind): review pin mod admitted sorted */
        "r_rev_w15_syscall_delivery", /* Re-aim (rev-w15-syscall-delivery): review pin mod admitted sorted */
        "r_rev_w16_intx_isr", /* Re-aim (rev-w16-intx-isr): review pin mod admitted sorted */
        "r_rev_w16_nohz_broadcast", /* Re-aim (rev-w16-nohz-broadcast): review pin mod admitted sorted */
        "r_rev_w16_unsafe_docs", /* Re-aim (rev-w16-unsafe-docs): review pin mod admitted sorted */
        "r_rev_w16_pf_delivery", /* Re-aim (rev-w16-pf-delivery): review pin mod admitted sorted */
        "r_rev_w17_cfg_decode_garbage", /* Re-aim (rev-w17-cfg-decode-garbage): review pin mod admitted sorted */
        "r_rev_w17_clean_reboot", /* Re-aim (rev-w17-clean-reboot): review pin mod admitted sorted */
        "r_rev_w17_inject_starvation", /* Re-aim (rev-w17-inject-starvation): review pin mod admitted sorted */
        "r_rev_w17_producer_absence", /* Re-aim (rev-w17-producer-absence): review pin mod admitted sorted */
        "r_rev_w18_starve_bound", /* Re-aim (rev-w18-starve-bound): review pin mod admitted sorted */
        "r_rev_w17_userspace_bind", /* Re-aim (rev-w17-userspace-bind): review pin mod admitted sorted */
        "r_rev_w18_syscall_census", /* Re-aim (rev-w18-syscall-census): review pin mod admitted sorted */
        "r_rev_w19_rng_bind", /* Re-aim (rev-w19-rng-bind): review pin mod admitted sorted */
        "r_rev_w19_probe_wedge", /* Re-aim (rev-w19-probe-wedge): review pin mod admitted sorted */
        "r_rev_w19_second_boot", /* Re-aim (rev-w19-second-boot): review pin mod admitted sorted */
        "r_rev_w19_vm_reset_op", /* Re-aim (rev-w19-vm-reset-op): review pin mod admitted sorted */
        "r_rev_w19_reset_trampoline", /* Re-aim (rev-w19-reset-trampoline): review pin mod admitted sorted */
        "r_rev_w19_net_traffic", /* Re-aim (rev-w19-net-traffic): review pin mod admitted sorted */
        "r_rev_w20_net_traffic", /* Re-aim (rev-w20-net-traffic): review pin mod admitted sorted */
        "r_rev_w20_pdptr_shadow", /* Re-aim (rev-w20-pdptr-shadow): review pin mod admitted sorted */
        "r_rev_w20_shell_interact", /* Re-aim (rev-w20-shell-interact): review pin mod admitted sorted */
        "r_rev_w21_arp_resolve", /* Re-aim (rev-w21-arp-resolve): review pin mod admitted sorted */
        "r_rev_w21_blk_write", /* Re-aim (rev-w21-blk-write): review pin mod admitted sorted */
        "r_rev_w21_cf9_reset", /* Re-aim (rev-w21-cf9-reset): review pin mod admitted sorted */
        "r_rev_w21_console_open", /* Re-aim (rev-w21-console-open): review pin mod admitted sorted */
        "r_rev_w21_efer_door", /* Re-aim (rev-w21-efer-door): review pin mod admitted sorted */
        "r_rev_w22_blk_persist", /* Re-aim (rev-w22-blk-persist): review pin mod admitted sorted */
        "r_rev_w22_second_boot_bound", /* Re-aim (rev-w22-second-boot-bound): review pin mod admitted sorted */
        "r_rev_w22_virtio_console", /* Re-aim (rev-w22-virtio-console): review pin mod admitted sorted */
        "r_rev_w23_irq_storm", /* Re-aim (rev-w23-irq-storm): review pin mod admitted sorted */
        "r_rev_w23_post_userspace", /* Re-aim (rev-w23-post-userspace): review pin mod admitted sorted */
        "r_rev_w23_second_pass", /* Re-aim (rev-w23-second-pass): review pin mod admitted sorted */
        "r_rev_w23_tcp_handshake", /* Re-aim (rev-w23-tcp-handshake): review pin mod admitted sorted */
        "r_rev_w24_ap_bringup_bound", /* Re-aim (rev-w24-ap-bringup-bound): review pin mod admitted sorted */
        "r_rev_w24_blk_persist_verify", /* Re-aim (rev-w24-blk-persist-verify): review pin mod admitted sorted */
        "r_rev_w24_boot_gen3", /* Re-aim (rev-w24-boot-gen3): review pin mod admitted sorted */
        "r_rev_w24_cpuhp_online", /* Re-aim (rev-w24-cpuhp-online): review pin mod admitted sorted */
        "r_rev_w24_dns_udp", /* Re-aim (rev-w24-dns-udp): review pin mod admitted sorted */
        "r_rev_w24_guest_tick", /* Re-aim (rev-w24-guest-tick): review pin mod admitted sorted */
        "r_rev_w24_http_complete", /* Re-aim (rev-w24-http-complete): review pin mod admitted sorted */
        "r_rev_w24_http_fetch", /* Re-aim (rev-w24-http-fetch): review pin mod admitted sorted */
        "r_rev_w24_hvc0_input", /* Re-aim (rev-w24-hvc0-input): review pin mod admitted sorted */
        "r_rev_w24_multi_conn", /* Re-aim (rev-w24-multi-conn): review pin mod admitted sorted */
        "r_rev_w24_post_exec_io", /* Re-aim (rev-w24-post-exec-io): review pin mod admitted sorted */
        "r_rev_w24_third_reset_bound", /* Re-aim (rev-w24-third-reset-bound): review pin mod admitted sorted */
        "r_rev_w24_init_progress", /* Re-aim (rev-w24-init-progress): review pin mod admitted sorted */
        "r_rev_w24_virtio_rng", /* Re-aim (rev-w24-virtio-rng): review pin mod admitted sorted */
        "r_rev_w25_acct", /* Re-aim (rev-w25-acct): review pin mod admitted sorted */
        "r_rev_w25_acpi_poweroff", /* Re-aim (rev-w25-acpi-poweroff): review pin mod admitted sorted */
        "r_rev_w25_aio", /* Re-aim (rev-w25-aio): review pin mod admitted sorted */
        "r_rev_w25_audit_ipc_endpoint", /* Re-aim (rev-w25-audit-ipc-endpoint): review pin mod admitted sorted */
        "r_rev_w25_audit_mega2", /* Re-aim (rev-w25-audit-mega2): review pin mod admitted sorted */
        "r_rev_w25_audit_pmm_cdt", /* Re-aim (rev-w25-audit-pmm-cdt): review pin mod admitted sorted */
        "r_rev_w25_blk_write_path", /* Re-aim (rev-w25-blk-write-path): review pin mod admitted sorted */
        "r_rev_w25_bpf", /* Re-aim (rev-w25-bpf): review pin mod admitted sorted */
        "r_rev_w25_broker_dropbomb", /* Re-aim (rev-w25-broker-dropbomb): review pin mod admitted sorted */
        "r_rev_w25_cachestat", /* Re-aim (rev-w25-cachestat): review pin mod admitted sorted */
        "r_rev_w25_cap_prctl", /* Re-aim (rev-w25-cap-prctl): review pin mod admitted sorted */
        "r_rev_w25_chroot_pivot", /* Re-aim (rev-w25-chroot-pivot): review pin mod admitted sorted */
        "r_rev_w25_close_range", /* Re-aim (rev-w25-close-range): review pin mod admitted sorted */
        "r_rev_w25_corr_untyped_rev", /* Re-aim (rev-w25-corr-untyped-rev): corr-review pin mod admitted sorted */
        "r_rev_w25_corr_vu", /* Re-aim (rev-w25-corr-vu): corr-review pin mod admitted sorted */
        "r_rev_w25_copy_file_range", /* Re-aim (rev-w25-copy-file-range): review pin mod admitted sorted */
        "r_rev_w25_dns_resolve", /* Re-aim (rev-w25-dns-resolve): review pin mod admitted sorted */
        "r_rev_w25_enosys_frontier", /* Re-aim (rev-w25-enosys-frontier): review pin mod admitted sorted */
        "r_rev_w25_epoll", /* Re-aim (rev-w25-epoll): review pin mod admitted sorted */
        "r_rev_w25_epoll_pwait2", /* Re-aim (rev-w25-epoll-pwait2): review pin mod admitted sorted */
        "r_rev_w25_ept_fixes", /* Re-aim (rev-w25-ept-fixes): review pin mod admitted sorted */
        "r_rev_w25_eventfd", /* Re-aim (rev-w25-eventfd): review pin mod admitted sorted */
        "r_rev_w25_exit_freeze", /* Re-aim (rev-w25-exit-freeze): review pin mod admitted sorted */
        "r_rev_w25_faccessat2", /* Re-aim (rev-w25-faccessat2): review pin mod admitted sorted */
        "r_rev_w25_fadvise", /* Re-aim (rev-w25-fadvise): review pin mod admitted sorted */
        "r_rev_w25_fanotify", /* Re-aim (rev-w25-fanotify): review pin mod admitted sorted */
        "r_rev_w25_fchmodat2", /* Re-aim (rev-w25-fchmodat2): review pin mod admitted sorted */
        "r_rev_w25_fcntl_lock", /* Re-aim (rev-w25-fcntl-lock): review pin mod admitted sorted */
        "r_rev_w25_fd_notify", /* Re-aim (rev-w25-fd-notify): review pin mod admitted sorted */
        "r_rev_w25_file_mmap", /* Re-aim (rev-w25-file-mmap): review pin mod admitted sorted */
        "r_rev_w25_fifo_pipe", /* Re-aim (rev-w25-fifo-pipe): review pin mod admitted sorted */
        "r_rev_w25_fileio_persist", /* Re-aim (rev-w25-fileio-persist): review pin mod admitted sorted */
        "r_rev_w25_fix_acpi_firmware", /* Re-aim (rev-w25-fix-acpi-firmware): review pin mod admitted sorted */
        "r_rev_w25_fix_capspace", /* Re-aim (rev-w25-fix-capspace): review pin mod admitted sorted */
        "r_rev_w25_fix_component_parser", /* Re-aim (rev-w25-fix-component-parser): review pin mod admitted sorted */
        "r_rev_w25_fix_fault_entry", /* Re-aim (rev-w25-fix-fault-entry): review pin mod admitted sorted */
        "r_rev_w25_fix_ipc_signal_wake", /* Re-aim (rev-w25-fix-ipc-signal-wake): review pin mod admitted sorted */
        "r_rev_w25_fix_irq_ipi", /* Re-aim (rev-w25-fix-irq-ipi): review pin mod admitted sorted */
        "r_rev_w25_fix_loader", /* Re-aim (rev-w25-fix-loader): review pin mod admitted sorted */
        "r_rev_w25_fix_loader_spawn", /* Re-aim (rev-w25-fix-loader-spawn): review pin mod admitted sorted */
        "r_rev_w25_fix_pci_config", /* Re-aim (rev-w25-fix-pci-config): review pin mod admitted sorted */
        "r_rev_w25_fix_tlb_liveness", /* Re-aim (rev-w25-fix-tlb-liveness): review pin mod admitted sorted */
        "r_rev_w25_fix_untyped_retype", /* Re-aim (rev-w25-fix-untyped-retype): review pin mod admitted sorted */
        "r_rev_w25_fix_vspace_memory", /* Re-aim (rev-w25-fix-vspace-memory): review pin mod admitted sorted */
        "r_rev_w25_fix_vspace_ucv", /* Re-aim (rev-w25-fix-vspace-ucv): review pin mod admitted sorted */
        "r_rev_w25_fork_exec", /* Re-aim (rev-w25-fork-exec): review pin mod admitted sorted */
        "r_rev_w25_fspick", /* Re-aim (rev-w25-fspick): review pin mod admitted sorted */
        "r_rev_w25_fsync_dir", /* Re-aim (rev-w25-fsync-dir): review pin mod admitted sorted */
        "r_rev_w25_futex", /* Re-aim (rev-w25-futex): review pin mod admitted sorted */
        "r_rev_w25_futex_waitv", /* Re-aim (rev-w25-futex-waitv): review pin mod admitted sorted */
        "r_rev_w25_getrandom", /* Re-aim (rev-w25-getrandom): review pin mod admitted sorted */
        "r_rev_w25_guest_shell", /* Re-aim (rev-w25-guest-shell): review pin mod admitted sorted */
        "r_rev_w25_handle_at", /* Re-aim (rev-w25-handle-at): review pin mod admitted sorted */
        "r_rev_w25_heal_ambient20", /* Re-aim (rev-w25-heal-ambient20): review pin mod admitted sorted */
        "r_rev_w25_inotify", /* Re-aim (rev-w25-inotify): review pin mod admitted sorted */
        "r_rev_w25_io_uring", /* Re-aim (rev-w25-io-uring): review pin mod admitted sorted */
        "r_rev_w25_ipv6", /* Re-aim (rev-w25-ipv6): review pin mod admitted sorted */
        "r_rev_w25_itimer", /* Re-aim (rev-w25-itimer): review pin mod admitted sorted */
        "r_rev_w25_kcmp", /* Re-aim (rev-w25-kcmp): review pin mod admitted sorted */
        "r_rev_w25_keyctl", /* Re-aim (rev-w25-keyctl): review pin mod admitted sorted */
        "r_rev_w25_landlock", /* Re-aim (rev-w25-landlock): review pin mod admitted sorted */
        "r_rev_w25_madvise", /* Re-aim (rev-w25-madvise): review pin mod admitted sorted */
        "r_rev_w25_map_shadow_stack", /* Re-aim (rev-w25-map-shadow-stack): review pin mod admitted sorted */
        "r_rev_w25_membarrier", /* Re-aim (rev-w25-membarrier): review pin mod admitted sorted */
        "r_rev_w25_memfd_seal", /* Re-aim (rev-w25-memfd-seal): review pin mod admitted sorted */
        "r_rev_w25_memfd_secret", /* Re-aim (rev-w25-memfd-secret): review pin mod admitted sorted */
        "r_rev_w25_mempolicy", /* Re-aim (rev-w25-mempolicy): review pin mod admitted sorted */
        "r_rev_w25_mempolicy_home", /* Re-aim (rev-w25-mempolicy-home): review pin mod admitted sorted */
        "r_rev_w25_mincore", /* Re-aim (rev-w25-mincore): review pin mod admitted sorted */
        "r_rev_w25_mmap_fault", /* Re-aim (rev-w25-mmap-fault): review pin mod admitted sorted */
        "r_rev_w25_mount_api", /* Re-aim (rev-w25-mount-api): review pin mod admitted sorted */
        "r_rev_w25_mount_fs", /* Re-aim (rev-w25-mount-fs): review pin mod admitted sorted */
        "r_rev_w25_mount_setattr", /* Re-aim (rev-w25-mount-setattr): review pin mod admitted sorted */
        "r_rev_w25_mremap", /* Re-aim (rev-w25-mremap): review pin mod admitted sorted */
        "r_rev_w25_netlink_route", /* Re-aim (rev-w25-netlink-route): review pin mod admitted sorted */
        "r_rev_w25_openat2", /* Re-aim (rev-w25-openat2): review pin mod admitted sorted */
        "r_rev_w25_perf_event", /* Re-aim (rev-w25-perf-event): review pin mod admitted sorted */
        "r_rev_w25_pkeys", /* Re-aim (rev-w25-pkeys): review pin mod admitted sorted */
        "r_rev_w25_posix_mq", /* Re-aim (rev-w25-posix-mq): review pin mod admitted sorted */
        "r_rev_w25_posix_timer", /* Re-aim (rev-w25-posix-timer): review pin mod admitted sorted */
        "r_rev_w25_ppoll", /* Re-aim (rev-w25-ppoll): review pin mod admitted sorted */
        "r_rev_w25_process_lifecycle", /* Re-aim (rev-w25-process-lifecycle): review pin mod admitted sorted */
        "r_rev_w25_process_madvise", /* Re-aim (rev-w25-process-madvise): review pin mod admitted sorted */
        "r_rev_w25_process_mrelease", /* Re-aim (rev-w25-process-mrelease): review pin mod admitted sorted */
        "r_rev_w25_process_vm", /* Re-aim (rev-w25-process-vm): review pin mod admitted sorted */
        "r_rev_w25_pthread", /* Re-aim (rev-w25-pthread): review pin mod admitted sorted */
        "r_rev_w25_ptrace", /* Re-aim (rev-w25-ptrace): review pin mod admitted sorted */
        "r_rev_w25_quotactl", /* Re-aim (rev-w25-quotactl): review pin mod admitted sorted */
        "r_rev_w25_restart_syscall", /* Re-aim (rev-w25-restart-syscall): review pin mod admitted sorted */
        "r_rev_w25_rlimit_rusage", /* Re-aim (rev-w25-rlimit-rusage): review pin mod admitted sorted */
        "r_rev_w25_rseq", /* Re-aim (rev-w25-rseq): review pin mod admitted sorted */
        "r_rev_w25_rtc_wallclock", /* Re-aim (rev-w25-rtc-wallclock): review pin mod admitted sorted */
        "r_rev_w25_seccomp", /* Re-aim (rev-w25-seccomp): review pin mod admitted sorted */
        "r_rev_w25_sched", /* Re-aim (rev-w25-sched): review pin mod admitted sorted */
        "r_rev_w25_sched_attr", /* Re-aim (rev-w25-sched-attr): review pin mod admitted sorted */
        "r_rev_w25_scm_rights", /* Re-aim (rev-w25-scm-rights): review pin mod admitted sorted */
        "r_rev_w25_sendfile", /* Re-aim (rev-w25-sendfile): review pin mod admitted sorted */
        "r_rev_w25_signal_delivery", /* Re-aim (rev-w25-signal-delivery): review pin mod admitted sorted */
        "r_rev_w25_signalfd", /* Re-aim (rev-w25-signalfd): review pin mod admitted sorted */
        "r_rev_w25_splice", /* Re-aim (rev-w25-splice): review pin mod admitted sorted */
        "r_rev_w25_statfs", /* Re-aim (rev-w25-statfs): review pin mod admitted sorted */
        "r_rev_w25_statx", /* Re-aim (rev-w25-statx): review pin mod admitted sorted */
        "r_rev_w25_syncfs", /* Re-aim (rev-w25-syncfs): review pin mod admitted sorted */
        "r_rev_w25_syslog_kmsg", /* Re-aim (rev-w25-syslog-kmsg): review pin mod admitted sorted */
        "r_rev_w25_sysv_msq", /* Re-aim (rev-w25-sysv-msq): review pin mod admitted sorted */
        "r_rev_w25_sysv_sem", /* Re-aim (rev-w25-sysv-sem): review pin mod admitted sorted */
        "r_rev_w25_sysv_shm", /* Re-aim (rev-w25-sysv-shm): review pin mod admitted sorted */
        "r_rev_w25_tcp_bulk", /* Re-aim (rev-w25-tcp-bulk): review pin mod admitted sorted */
        "r_rev_w25_tcp_listen", /* Re-aim (rev-w25-tcp-listen): review pin mod admitted sorted */
        "r_rev_w25_udp_datagram", /* Re-aim (rev-w25-udp-datagram): review pin mod admitted sorted */
        "r_rev_w25_unix_socket", /* Re-aim (rev-w25-unix-socket): review pin mod admitted sorted */
        "r_rev_w25_unshare", /* Re-aim (rev-w25-unshare): review pin mod admitted sorted */
        "r_rev_w25_userfaultfd", /* Re-aim (rev-w25-userfaultfd): review pin mod admitted sorted */
        "r_rev_w25_vcpu_inject", /* Re-aim (rev-w25-vcpu-inject): review pin mod admitted sorted */
        "r_rev_w25_vfs_links", /* Re-aim (rev-w25-vfs-links): review pin mod admitted sorted */
        "r_rev_w25_virtio_dev", /* Re-aim (rev-w25-virtio-dev): review pin mod admitted sorted */
        "r_rev_w25_xattr", /* Re-aim (rev-w25-xattr): review pin mod admitted sorted */

        "r_rev_w9_native_halt_console", /* Re-aim (rev-w9-native-halt-console): review pin mod admitted sorted */
        "r_s1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_s_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_s_audit2", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_sch_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_sch_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_sch_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_sched_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_shared_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_shared_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_shared_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_shell_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_shell_envp", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (shell-envp): this lane's mod admitted sorted */
        "r_shell_envp_r1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (shell-envp-r1): this lane's mod admitted sorted */
        "r_shell_envp_r2", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (shell-envp-r2): this lane's mod admitted sorted */
        "r_shell_ps", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (shell-ps): this lane's mod admitted sorted */
        "r_shell_r3_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (merge shell-r3) */
        "r_shell_r3c_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (merge shell-r3) */
        "r_shell_r3cc_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (merge shell-r3) */
        "r_shell_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_shell_ro_gate_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (merge shell-r3) */
        // Re-aim (shell-surface-r1-corr): corrective pin file admitted sorted.
        "r_shellsurf_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (shellverbs-r1-corr): corrective pin file admitted at END.
        "r_shellverbs_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (shellverbs-rev-1): review pin file admitted at END.
        "r_shellverbs_rev1", /* Re-aim (shellverbs-rev-1): MODS admit */
        /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (slot-498): M-498-1 fix pin file, sorted slot.
        "r_slot_498", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (spawn-runv): the RUNV/ARG pin file, sorted slot.
        "r_spawn_runv", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (spawn-runv-r1-corr): corrective pin file admitted sorted.
        "r_spawn_runv_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_succ_table_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_sweep_ext_virtq", /* Re-aim (sweep-ext-virtq): this lane's MODS admit */
        "r_sweep_w16_census", /* Re-aim (sweep-w16-census): this lane's MODS admit */
        "r_sys_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_sys_corr1",  /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_sys_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_sys_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_tcb_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_tcb_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_tcb_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_tcb_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (tcg-ci): this lane's pin file admitted sorted.
        "r_tcg_ci", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (tcg-ci-r1): corrective pin file admitted sorted.
        "r_tcg_ci_r1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_tcg_echo_readback", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_tcg_gate", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (tcg-gate-r1): corrective pin file admitted sorted.
        "r_tcg_gate_r1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (tcg-gate-r2): corrective pin file admitted sorted.
        "r_tcg_gate_r2", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (tcg-smoke-2): this lane's pin file admitted sorted.
        "r_tcg_smoke2", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (tcg-smoke-2-r1): corrective pin file admitted sorted.
        "r_tcg_smoke2_r1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_tmpfs_exec", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (tmpfs-exec): this lane's mod admitted sorted */
        "r_ts2_r2_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (tcg-smoke-2-r2): corrective mod admitted sorted */
        "r_u13", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u14", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u15", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u16", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u17", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u18", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u19", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u2",  /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u20", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u21", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u22", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u23", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u24", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u25", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u26", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u27", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u28", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u29", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u30", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u31", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u32", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u33", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u34", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u35", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u36", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (a-vfscore-r1-corr): second undeclared lane file unioned */
        "r_u37", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u38", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u39", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u40", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (u40) */
        "r_u4", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_u5", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_uart_rx", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (uart-rx-r1): corrective pin file admitted sorted.
        "r_uart_rx_r1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_ulib_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_ulib_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_ulib_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_ulib_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_urt_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_urt_corr",  /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_urt_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_urt_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (user-elf-args): pin file admitted sorted.
        "r_user_elf_args", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        // Re-aim (userland-rt-r1): corrective pin file admitted sorted.
        "r_userlandrt_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_v1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_v_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfs2_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfs2_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfs3_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfs3_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfs_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfs_corr1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfs_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfscore_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfscore_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vfscore_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (a-vfscore-r1-corr): corrective mod admitted at END */
        "r_vfscore_r1_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (vfscore-r1-rev-1): review mod admitted at END */
        "r_vfscore_r2_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (vfscore-r2-corr): corrective mod admitted at END */
        "r_vfscore_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (merge vfscore-rev) */
        "r_virt_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_virt_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_virt_r1_corr", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_virt_rev1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vmm_audit1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vmm_corr",  /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_vmm_rev1",  /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_w10_ddenv_effective_scope", /* Re-aim (w10-ddenv-effective-scope): lane pin mod admitted sorted */
        "r_w10_guest_tick", /* Re-aim (corr-w10-guest-tick): F-W10GT-REV-7 resort — lane pin mod sits between ddenv and hpet */
        "r_w11_hpet_ioapic", /* Re-aim (w11-hpet-ioapic): lane pin mod admitted sorted */
        "r_w11_virtio_blk", /* Re-aim (corr-w11-virtio-blk): lane pin mod admitted — F-W11VB-REV-4 closure */
        "r_w12_pit_rtc",    /* Re-aim (w12-pit-rtc): lane pin mod admitted sorted */
        "r_w12_pit_rtc_rev1", /* Re-aim (rev-w12-pit-rtc): this lane's pin mod admitted sorted */
        "r_w12_virtio_net", /* Re-aim (w12-virtio-net): lane pin mod admitted sorted */
        "r_w13_guest_oom",  /* Re-aim (w13-guest-oom): lane pin mod admitted sorted */
        "r_w13_pci_hostbridge", /* Re-aim (w13-pci-hostbridge): lane pin mod admitted sorted */
        "r_w13_pic_8259",   /* Re-aim (w13-pic-8259): lane pin mod admitted sorted */
        "r_w13_self_ipi",   /* Re-aim (w13-self-ipi): this lane's pin mod admitted sorted */
        "r_w13_uart16550_rx", /* Re-aim (w13-uart16550-rx): lane pin mod admitted sorted */
        "r_w13_virtio_rng", /* Re-aim (w13-virtio-rng): lane pin mod admitted sorted */
        "r_w14_console_echo", /* Re-aim (w14-console-echo): this lane's pin mod admitted sorted */
        "r_w14_userfault_thread7", /* Re-aim (w14-userfault-thread7): lane pin mod admitted sorted */
        "r_w15_blk_mount",         /* Re-aim (w15-blk-mount): this lane's pin mod admitted sorted */
        "r_w15_exception_delivery", /* Re-aim (w15-exception-delivery): this lane's pin mod admitted sorted */
        "r_w15_halt_wake", /* Re-aim (w15-halt-wake): this lane's pin mod admitted sorted */
        "r_w15_init_runs", /* Re-aim (w15-init-runs): this lane's pin mod admitted sorted */
        "r_w15_initramfs_console", /* Re-aim (w15-initramfs-console): this lane's pin mod admitted sorted */
        "r_w15_net_bind",          /* Re-aim (w15-net-bind): this lane's pin mod admitted sorted */
        "r_w15_syscall_delivery", /* Re-aim (w15-syscall-delivery): this lane's pin mod admitted sorted */
        "r_w17_clean_reboot", /* Re-aim (w17-clean-reboot): this lane's pin mod admitted sorted */
        "r_w17_producer_absence", /* Re-aim (w17-producer-absence): this lane's pin mod admitted sorted */
        "r_w16_doc_drift", /* Re-aim (w16-doc-drift): this lane's pin mod admitted sorted */
        "r_w16_harness_m2", /* Re-aim (w16-harness-m2): this lane's pin mod admitted sorted */
        "r_w16_hostbridge_regression", /* Re-aim (w16-hostbridge-regression): this lane's pin mod admitted sorted */
        "r_w16_intx_isr", /* Re-aim (w16-intx-isr): this lane's pin mod admitted sorted */
        "r_w16_nohz_broadcast", /* Re-aim (w16-nohz-broadcast): this lane's pin mod admitted sorted */
        "r_w16_unsafe_docs", /* Re-aim (w16-unsafe-docs): this lane's pin mod admitted sorted */
        "r_w16_pf_delivery", /* Re-aim (w16-pf-delivery): this lane's pin mod admitted sorted */
        "r_w17_cfg_decode_garbage", /* Re-aim (w17-cfg-decode-garbage): this lane's pin mod admitted sorted */
        "r_w17_inject_starvation", /* Re-aim (w17-inject-starvation): this lane's pin mod admitted sorted */
        "r_w18_starve_bound", /* Re-aim (w18-starve-bound): this lane's pin mod admitted sorted */
        "r_w19_vm_reset_op",  /* Re-aim (w19-vm-reset-op): this lane's pin mod admitted sorted */
        "r_w19_rng_bind",     /* Re-aim (w19-rng-bind): this lane's pin mod admitted sorted */
        "r_w19_reset_trampoline", /* Re-aim (w19-reset-trampoline): this lane's pin mod admitted sorted */
        "r_w19_reset_stack_underrun", /* Re-aim (w19-reset-stack-underrun): this lane's pin mod admitted sorted */
        "r_w19_net_traffic",  /* Re-aim (w19-net-traffic): this lane's pin mod admitted sorted */
        "r_w19_probe_wedge", /* Re-aim (w19-probe-wedge): this lane's pin mod admitted sorted */
        "r_w19_second_boot", /* Re-aim (w19-second-boot): this lane's pin mod admitted sorted */
        "r_w20_net_traffic", /* Re-aim (w20-net-traffic): this lane's pin mod admitted sorted */
        "r_w20_pdptr_shadow", /* Re-aim (w20-pdptr-shadow): this lane's pin mod admitted sorted */
        "r_w21_arp_resolve", /* Re-aim (w21-arp-resolve): this lane's pin mod admitted sorted */
        "r_w22_virtio_console", /* Re-aim (w22-virtio-console): this lane's pin mod admitted sorted */
        "r_w21_efer_door", /* Re-aim (w21-efer-door): this lane's pin mod admitted sorted */
        "r_w17_userspace_bind", /* Re-aim (w17-userspace-bind): this lane's pin mod admitted sorted */
        "r_w18_syscall_census", /* Re-aim (w18-syscall-census): this lane's pin mod admitted sorted */
        "r_w14_virtio_msix", /* Re-aim (w14-virtio-msix): lane pin mod admitted sorted */
        "r_w14_virtio_blk_e2e", /* Re-aim (w14-virtio-blk-e2e): lane pin mod admitted sorted */
        "r_w1_dma_unmap_tcg", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */ /* Re-aim (merge-w1-dma-unmap-tcg): this lane's pin mod admitted sorted */
        "r_w1_linux_guest_kvm", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */ /* Re-aim (merge-w1-linux-guest-kvm): lane pin mod admitted sorted */
        // Re-aim (w1-reclaim-thread): this lane's mod admitted sorted.
        "r_w1_reclaim_thread", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        "r_w1_vmx_exec_kvm", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (merge-w1-vmx-exec-kvm): lane pin mod admitted sorted */
        "r_w20_shell_interact", /* Re-aim (w20-shell-interact): this lane's pin mod admitted sorted */
        "r_w21_blk_write", /* Re-aim (w21-blk-write): this lane's pin mod admitted sorted */
        "r_w21_cf9_reset", /* Re-aim (w21-cf9-reset): this lane's pin mod admitted sorted */
        "r_w21_console_open",   /* Re-aim (w21-console-open): this lane's pin mod admitted sorted */
        "r_w22_blk_persist", /* Re-aim (w22-blk-persist): this lane's pin mod admitted sorted */
        "r_w22_second_boot_bound", /* Re-aim (w22-second-boot-bound): this lane's pin mod admitted sorted */
        "r_w23_irq_storm", /* Re-aim (w23-irq-storm): this lane's pin mod admitted sorted */
        "r_w23_post_userspace", /* Re-aim (w23-post-userspace): this lane's pin mod admitted sorted */
        "r_w23_second_pass", /* Re-aim (w23-second-pass): this lane's pin mod admitted sorted */
        "r_w23_tcp_handshake", /* Re-aim (w23-tcp-handshake): this lane's pin mod admitted sorted */
        "r_w24_ap_bringup_bound", /* Re-aim (w24-ap-bringup-bound): this lane's pin mod admitted sorted */
        "r_w24_blk_persist_verify", /* Re-aim (w24-blk-persist-verify): this lane's pin mod admitted sorted */
        "r_w24_boot_gen3", /* Re-aim (w24-boot-gen3): this lane's pin mod admitted sorted */
        "r_w24_cpuhp_online", /* Re-aim (w24-cpuhp-online): this lane's pin mod admitted sorted */
        "r_w24_dns_udp", /* Re-aim (w24-dns-udp): this lane's pin mod admitted sorted */
        "r_w24_guest_tick", /* Re-aim (w24-guest-tick): this lane's pin mod admitted sorted */ /* heal (audit-merge-27): admit moved to sorted position -- the f0dd1563e stale-base union appended it after r_w24_http_fetch (two-sided insert before the shared r_w24_virtio_rng anchor) */
        "r_w24_hvc0_input", /* Re-aim (w24-hvc0-input): this lane's pin mod admitted sorted */
        "r_w24_http_complete", /* Re-aim (w24-http-complete): this lane's pin mod admitted sorted */
        "r_w24_http_fetch", /* Re-aim (w24-http-fetch): this lane's pin mod admitted sorted */
        "r_w24_init_progress", /* Re-aim (w24-init-progress): this lane's pin mod admitted sorted */
        "r_w24_multi_conn", /* Re-aim (w24-multi-conn): this lane's pin mod admitted sorted */
        "r_w24_post_exec_io", /* Re-aim (w24-post-exec-io): this lane's pin mod admitted sorted */
        "r_w24_third_reset_bound", /* Re-aim (w24-third-reset-bound): this lane's pin mod admitted sorted */
        "r_w24_virtio_rng", /* Re-aim (w24-virtio-rng): this lane's pin mod admitted sorted */
        "r_w25_acct", /* Re-aim (w25-acct): this lane's pin mod admitted sorted */
        "r_w25_acpi_poweroff", /* Re-aim (w25-acpi-poweroff): this lane's pin mod admitted sorted */
        "r_w25_ambient_inventory", /* Re-aim (w25-ambient-inventory): this lane's pin mod admitted sorted */

        "r_w25_aio", /* Re-aim (w25-aio): this lane's pin mod admitted sorted */
        "r_w25_audit_boot_handoff2", /* Re-aim (w25-audit-boot-handoff2): this lane's pin mod admitted sorted */
        "r_w25_audit_guestctl", /* Re-aim (w25-audit-guestctl): this lane's pin mod admitted sorted */
        "r_w25_audit_vm_lifecycle2", /* Re-aim (w25-audit-vm-lifecycle2): this lane's pin mod admitted sorted */
        "r_w25_blk_write_path", /* Re-aim (w25-blk-write-path): this lane's pin mod admitted sorted */
        "r_w25_bpf", /* Re-aim (w25-bpf): this lane's pin mod admitted sorted */
        "r_w25_cachestat", /* Re-aim (w25-cachestat): this lane's pin mod admitted sorted */
        "r_w25_cap_prctl", /* Re-aim (w25-cap-prctl): this lane's pin mod admitted sorted */
        "r_w25_cfg8_fixes", /* Re-aim (w25-cfg8-fixes): this lane's pin mod admitted sorted */
        "r_w25_chroot_pivot", /* Re-aim (w25-chroot-pivot): this lane's pin mod admitted sorted */
        "r_w25_clone3", /* Re-aim (w25-clone3): this lane's pin mod admitted sorted */
        "r_w25_close_range", /* Re-aim (w25-close-range): this lane's pin mod admitted sorted */
        "r_w25_copy_file_range", /* Re-aim (w25-copy-file-range): this lane's pin mod admitted sorted */
        "r_w25_dma_atomicity", /* Re-aim (w25-dma-atomicity): this lane's pin mod admitted sorted */
        "r_w25_dns_resolve", /* Re-aim (w25-dns-resolve): this lane's pin mod admitted sorted */
        "r_w25_enum6_fixes", /* Re-aim (w25-enum6-fixes): this lane's pin mod admitted sorted */
        "r_w25_epoll", /* Re-aim (w25-epoll): this lane's pin mod admitted sorted */
        "r_w25_epoll_pwait2", /* Re-aim (w25-epoll-pwait2): this lane's pin mod admitted sorted */
        "r_w25_enosys_frontier", /* Re-aim (w25-enosys-frontier): this lane's pin mod admitted sorted */
        "r_w25_ept_fixes", /* Re-aim (w25-ept-fixes): this lane's pin mod admitted sorted */
        "r_w25_eventfd", /* Re-aim (w25-eventfd): this lane's pin mod admitted sorted */
        "r_w25_exit4713_wedge", /* Re-aim (w25-exit4713-wedge): this lane's pin mod admitted sorted */
        "r_w25_exit_freeze", /* Re-aim (w25-exit-freeze): this lane's pin mod admitted sorted */
        "r_w25_faccessat2", /* Re-aim (w25-faccessat2): this lane's pin mod admitted sorted */
        "r_w25_fadvise", /* Re-aim (w25-fadvise): this lane's pin mod admitted sorted */
        "r_w25_fanotify", /* Re-aim (w25-fanotify): this lane's pin mod admitted sorted */
        "r_w25_fchmodat2", /* Re-aim (w25-fchmodat2): this lane's pin mod admitted sorted */
        "r_w25_fcntl_lock", /* Re-aim (w25-fcntl-lock): this lane's pin mod admitted sorted */
        "r_w25_fd_notify", /* Re-aim (w25-fd-notify): this lane's pin mod admitted sorted */
        "r_w25_fifo_pipe", /* Re-aim (w25-fifo-pipe): this lane's pin mod admitted sorted */
        "r_w25_file_mmap", /* Re-aim (w25-file-mmap): this lane's pin mod admitted sorted */
        "r_w25_fileio_persist", /* Re-aim (w25-fileio-persist): this lane's pin mod admitted sorted */
        "r_w25_fork_exec", /* Re-aim (w25-fork-exec): this lane's pin mod admitted sorted */
        "r_w25_fspick", /* Re-aim (w25-fspick): this lane's pin mod admitted sorted */
        "r_w25_fsync_dir", /* Re-aim (w25-fsync-dir): this lane's pin mod admitted sorted */
        "r_w25_futex", /* Re-aim (w25-futex): this lane's pin mod admitted sorted */
        "r_w25_futex_waitv", /* Re-aim (w25-futex-waitv): this lane's pin mod admitted sorted */
        "r_w25_getrandom", /* Re-aim (w25-getrandom): this lane's pin mod admitted sorted */
        "r_w25_guest_shell", /* Re-aim (w25-guest-shell): this lane's pin mod admitted sorted */
        "r_w25_handle_at", /* Re-aim (w25-handle-at): this lane's pin mod admitted sorted */
        "r_w25_heal_ambient20", /* Re-aim (w25-heal-ambient20): this lane's pin mod admitted sorted */ /* Re-aim (corr-w25-heal-ambient20-rev): F-HA20-2 -- seat re-sorted from admission order (was after r_w25_heal_mechanical) */
        "r_w25_heal_mechanical", /* Re-aim (w25-heal-mechanical): this lane's pin mod admitted sorted */
        "r_w25_heal_derived", /* Re-aim (w25-heal-derived): this lane's pin mod admitted sorted */
        "r_w25_inj_fixes", /* Re-aim (w25-inj-fixes): this lane's pin mod admitted sorted */
        "r_w25_inotify", /* Re-aim (w25-inotify): this lane's pin mod admitted sorted */
        "r_w25_io_uring", /* Re-aim (w25-io-uring): this lane's pin mod admitted sorted */
        "r_w25_iommu2_fixes", /* Re-aim (w25-iommu2-fixes): this lane's pin mod admitted sorted */
        "r_w25_ipv6", /* Re-aim (w25-ipv6): this lane's pin mod admitted sorted */
        "r_w25_irq_delivery_fixes", /* Re-aim (w25-irq-delivery-fixes): this lane's pin mod admitted sorted */
        "r_w25_itimer", /* Re-aim (w25-itimer): this lane's pin mod admitted sorted */
        "r_w25_kcmp", /* Re-aim (w25-kcmp): this lane's pin mod admitted sorted */
        "r_w25_keyctl", /* Re-aim (w25-keyctl): this lane's pin mod admitted sorted */
        "r_w25_landlock", /* Re-aim (w25-landlock): this lane's pin mod admitted sorted */
        "r_w25_madvise", /* Re-aim (w25-madvise): this lane's pin mod admitted sorted */
        "r_w25_map_shadow_stack", /* Re-aim (w25-map-shadow-stack): this lane's pin mod admitted sorted */
        "r_w25_membarrier", /* Re-aim (w25-membarrier): this lane's pin mod admitted sorted */
        "r_w25_memfd_seal", /* Re-aim (w25-memfd-seal): this lane's pin mod admitted sorted */
        "r_w25_memfd_secret", /* Re-aim (w25-memfd-secret): this lane's pin mod admitted sorted */
        "r_w25_mempolicy", /* Re-aim (w25-mempolicy): this lane's pin mod admitted sorted */
        "r_w25_mempolicy_home", /* Re-aim (w25-mempolicy-home): this lane's pin mod admitted sorted */
        "r_w25_mincore", /* Re-aim (w25-mincore): this lane's pin mod admitted sorted */
        "r_w25_mmap_fault", /* Re-aim (w25-mmap-fault): this lane's pin mod admitted sorted */
        "r_w25_mount_api", /* Re-aim (w25-mount-api): this lane's pin mod admitted sorted */
        "r_w25_mount_fs", /* Re-aim (w25-mount-fs): this lane's pin mod admitted sorted */
        "r_w25_mount_setattr", /* Re-aim (w25-mount-setattr): this lane's pin mod admitted sorted */
        "r_w25_mremap", /* Re-aim (w25-mremap): this lane's pin mod admitted sorted */
        "r_w25_netlink_route", /* Re-aim (w25-netlink-route): this lane's pin mod admitted sorted */
        "r_w25_openat2", /* Re-aim (w25-openat2): this lane's pin mod admitted sorted */
        "r_w25_perf_event", /* Re-aim (w25-perf-event): this lane's pin mod admitted sorted */
        "r_w25_pidfd", /* Re-aim (w25-pidfd): this lane's pin mod admitted sorted */
        "r_w25_pkeys", /* Re-aim (w25-pkeys): this lane's pin mod admitted sorted */
        "r_w25_posix_mq", /* Re-aim (w25-posix-mq): this lane's pin mod admitted sorted */
        "r_w25_posix_timer", /* Re-aim (w25-posix-timer): this lane's pin mod admitted sorted */
        "r_w25_ppoll", /* Re-aim (w25-ppoll): this lane's pin mod admitted sorted */
        "r_w25_process_lifecycle", /* Re-aim (w25-process-lifecycle): this lane's pin mod admitted sorted */
        "r_w25_process_madvise", /* Re-aim (w25-process-madvise): this lane's pin mod admitted sorted */
        "r_w25_process_mrelease", /* Re-aim (w25-process-mrelease): this lane's pin mod admitted sorted */
        "r_w25_process_vm", /* Re-aim (w25-process-vm): this lane's pin mod admitted sorted */
        "r_w25_pthread", /* Re-aim (w25-pthread): this lane's pin mod admitted sorted */
        "r_w25_ptrace", /* Re-aim (w25-ptrace): this lane's pin mod admitted sorted */
        "r_w25_quotactl", /* Re-aim (w25-quotactl): this lane's pin mod admitted sorted */
        "r_w25_rlimit_rusage", /* Re-aim (w25-rlimit-rusage): this lane's pin mod admitted sorted */
        "r_w25_rseq", /* Re-aim (w25-rseq): this lane's pin mod admitted sorted */
        "r_w25_restart_syscall", /* Re-aim (w25-restart-syscall): this lane's pin mod admitted sorted */

        "r_w25_rtc_wallclock", /* Re-aim (w25-rtc-wallclock): this lane's pin mod admitted sorted */
        "r_w25_sched", /* Re-aim (w25-sched): this lane's pin mod admitted sorted */ /* Re-aim (corr-w25-sched): F-W25SD-REV-2 -- seat re-sorted from admission order (was after seccomp) */
        "r_w25_sched_affinity", /* Re-aim (w25-sched-affinity): this lane's pin mod admitted sorted (family-adjacent to the w25-sched seat) */
        "r_w25_sched_attr", /* Re-aim (w25-sched-attr): this lane's pin mod admitted sorted (family-adjacent to the w25-sched seat, after sched-affinity) */
        "r_w25_scm_rights", /* Re-aim (w25-scm-rights): this lane's pin mod admitted sorted */
        "r_w25_seccomp", /* Re-aim (w25-seccomp): this lane's pin mod admitted sorted */
        "r_w25_sendfile", /* Re-aim (w25-sendfile): this lane's pin mod admitted sorted */
        "r_w25_signal_delivery", /* Re-aim (w25-signal-delivery): this lane's pin mod admitted sorted */
        "r_w25_signalfd", /* Re-aim (w25-signalfd): this lane's pin mod admitted sorted */
        "r_w25_splice", /* Re-aim (w25-splice): this lane's pin mod admitted sorted */
        "r_w25_statfs", /* Re-aim (w25-statfs): this lane's pin mod admitted sorted */
        "r_w25_statx", /* Re-aim (w25-statx): this lane's pin mod admitted sorted */
        "r_w25_syncfs", /* Re-aim (w25-syncfs): this lane's pin mod admitted sorted */
        "r_w25_syslog_kmsg", /* Re-aim (w25-syslog-kmsg): this lane's pin mod admitted sorted */
        "r_w25_sysv_msq", /* Re-aim (w25-sysv-msq): this lane's pin mod admitted sorted */
        "r_w25_sysv_sem", /* Re-aim (w25-sysv-sem): this lane's pin mod admitted sorted */
        "r_w25_sysv_shm", /* Re-aim (w25-sysv-shm): this lane's pin mod admitted sorted */
        "r_w25_tcp_bulk", /* Re-aim (w25-tcp-bulk): this lane's pin mod admitted sorted */
        "r_w25_tcp_listen", /* Re-aim (w25-tcp-listen): this lane's pin mod admitted sorted */
        "r_w25_timerfd", /* Re-aim (w25-timerfd): this lane's pin mod admitted sorted */
        "r_w25_tmr6_fixes", /* Re-aim (w25-tmr6-fixes): this lane's pin mod admitted sorted */
        "r_w25_udp_datagram", /* Re-aim (w25-udp-datagram): this lane's pin mod admitted sorted */
        "r_w25_unix_socket", /* Re-aim (w25-unix-socket): this lane's pin mod admitted sorted */
        "r_w25_unshare", /* Re-aim (w25-unshare): this lane's pin mod admitted sorted */
        "r_w25_userfaultfd", /* Re-aim (w25-userfaultfd): this lane's pin mod admitted sorted */
        "r_w25_vcpu_inject", /* Re-aim (w25-vcpu-inject): this lane's pin mod admitted sorted */
        "r_w25_vfs_links", /* Re-aim (w25-vfs-links): this lane's pin mod admitted sorted */
        "r_w25_vmm_atomicity", /* Re-aim (w25-vmm-atomicity): this lane's pin mod admitted sorted */
        "r_w25_xattr", /* Re-aim (w25-xattr): this lane's pin mod admitted sorted */

        "r_w2_choreo_pool_headroom", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w2-choreo-pool-headroom): lane pin mod admitted sorted */
        "r_w2_i3b_kvm_intel", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w2-i3b-kvm-intel): lane pin mod admitted sorted */
        "r_w2_sharedframe_d1", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w2-sharedframe-d1): lane pin mod admitted sorted */
        "r_w2_vcpu_sregs_72", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* this lane's pin mod admitted sorted */
        "r_w3_sharedframe_2mib", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w3-sharedframe-2mib): lane pin mod admitted sorted */
        "r_w3_sharedframe_dma_bind", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w3-sharedframe-dma-bind): lane pin mod admitted sorted */
        "r_w3_sharedframe_protect", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w3-sharedframe-protect): this lane's pin mod admitted sorted */
        "r_w3_linux_guest_r2", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* this lane's pin mod admitted sorted */
        "r_w4_bzimage_consumer", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w4-bzimage-consumer): lane pin mod admitted sorted */
        "r_w4_scheduler_mutex_leak", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* this lane's pin mod admitted sorted */
        "r_w4_sharedframe_1gib", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w4-sharedframe-1gib): lane pin mod admitted sorted */
        "r_w4_vcpu_sregs_live_write", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* this lane's pin mod admitted sorted */
        "r_w5_sharedframe_nested", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w5-sharedframe-nested): lane pin mod admitted sorted */
        "r_w5_sharedframe_protect_leaf", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w5-sharedframe-protect-leaf): this lane's pin mod admitted sorted */
        "r_w5_sharedframe_rights_narrowing", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w5-sharedframe-rights-narrowing): lane pin mod admitted sorted */
        "r_w5_sharedframe_uc_iomem", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w5-sharedframe-uc-iomem): this lane's pin mod admitted sorted */
        /* Re-aim (w5-sharedframe-nested): lane pin mod admitted sorted */
        "r_w6_dma_bind_perms", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w6-dma-bind-perms): lane pin mod admitted sorted */
        "r_w6_gmem_large_map", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w6-gmem-large-map): lane pin mod admitted sorted */
        "r_w6_sf_dma_program", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w6-sf-dma-program): this lane's pin mod admitted sorted */
        "r_w7_iommu_multi_device", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w7-iommu-multi-device): lane pin mod admitted sorted */
        "r_w7_linux_guest_init", /* Re-aim (merge-corr-w8-dma-bind-widen): w7-linux-guest-init impl admit restored */
        "r_w7_sf_dma_unbind", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only MODS admit restored */
        /* Re-aim (w7-sf-dma-unbind): this lane's pin mod admitted sorted */
        "r_w8_dma_bind_widen", /* Re-aim (w8-dma-bind-widen): lane pin mod admitted sorted */
        "r_w8_sparse_init_null", /* Re-aim (w8-sparse-init-null): this lane's pin mod admitted sorted */
        "r_w9_iommu_nested_shadow", /* Re-aim (w9-iommu-nested-shadow): lane pin mod admitted sorted */
        "r_w9_native_halt_console", /* Re-aim (w9-native-halt-console): this lane's pin mod admitted sorted */
        "r_wave4_corr",
        "r_wave4_corr_rev1", /* Re-aim (wave4-corr-rev1): successor admits */
        "r_wave4_r2_corr",   /* Re-aim (wave4-r2-corr): successor admits */
        "r_wave4_r2_rev1",   /* Re-aim (wave4-r2-rev-1): successor admits */
        "r_wave4_rev",
        "r_wave5_rev",
        "r_wave_a_c1", /* Re-aim (wave-a-c1): this lane's mod admitted sorted */
        "r_wave_a_c2", /* Re-aim (wave-a-c2): this lane's mod admitted sorted */
        "r_wave_a_c3", /* Re-aim (wave-a-c3): this lane's mod admitted sorted */
        "r_wave_a_c4", /* Re-aim (wave-a-c4): this lane's mod admitted sorted */
        "r_wave_a_c5", /* Re-aim (wave-a-c5): this lane's mod admitted sorted */
        "r_wave_a_c6", /* Re-aim (wave-a-c6): this lane's mod admitted sorted */
        "rsdp {",
        "sched {",
        "sched_gate",
        "scheduler {",
        "sdt",
        "slot_layout",
        "smp_bootstrap_model {",
        "source_pins",
        "space",
        "spawn_contract",
        "spawn_pool",
        "syscall {",
        "syscall_abi",
        "tcb {",
        "timer_rearm",
        "tlb {",
        "tlb_protocol",
        "tlb_targets",
        "topology",
        "track_u10",
        "track_u8",
        "transfer_policy",
        "types",
        "u12_bulkread",
        "u5_spawn",
        "u6_vfs2",
        "u7_demos",
        "u_corr2",
        "u_rev",
        "untyped",
        "user_range",
        "vbridge_contract",
        "virtio",
        "virtio_test_support",
        "virtio_tests",
        "vm",
        "vmm {",
        "vmm_boot",
        "vmm_pt",
        "vmm_vb1",
        "vmm_virtio",
        "x86_64 {",
    ];
    // a-conf-corr/F-CONF-1-7: ROWS admits real lane-row prefixes only —
    // the `| --- |`/`| Item |`/`| Need |`/`| Option |`/`| Step |`/
    // `| README |`/`| CI |`/… table-shape admits that let any generic
    // markdown table row satisfy a successor check are gone.
    const ROWS: &[&str] = &[
        "| G23 |",
        "| G24 |",
        "| G25 |",
        "| G26 |",
        "| G27 |",
        "| R-U-1 |",
        "| R-U-2 |",
        "| R-U-3 |",
        "| R-U-4 |",
        "| R-U-5 |",
        "| R-U-6 |",
        "| R-U-7 |",
        "| U1 |",
        "| U10 |",
        "| U15 |",
        "| U16 |",
        "| U17 |",
        "| U18 |",
        "| U19 |",
        "| U2 |",
        "| U20 |",
        "| U21 |",
        "| U22 |",
        "| U23 |",
        "| U24 |",
        "| U25 |",
        "| U26 |",
        "| U27 |",
        "| U28 |",
        "| U29 |",
        "| U3 |",
        "| U30 |",
        "| U31 |",
        "| U32 |",
        "| U33 |",
        "| U34 |",
        "| U35 |",
        "| U36 |",
        "| U37 |",
        "| U38 |",
        "| U39 |",
        "| U40 |", /* Re-aim (u40) */
        "| U4 |",
        "| U5 |",
        "| U6 |",
        "| U7 |",
        "| U8 |",
        "| a-arch-corr |",
        "| a-boot-corr |",
        "| a-cap-corr |",
        "| a-class-rev-corr |",
        "| a-class-rrc-corr |",
        "| a-class-rrc-rev-c-corr |",
        "| a-wave5-corr |", /* Re-aim (merge class-rrc): wave5-corr row admitted at END */
        "| audit-mtcore-1 |", /* Re-aim (merge class-rrc): mtcore audit row unioned */
        "| a-mtcore-corr |", /* Re-aim (a-mtcore-corr): the corrective's ledger row admitted at END */
        "| a-class-rrc-rev-corr |",
        "| a-class2-corr |",
        "| a-cnode-corr |",
        "| a-comp-corr |",
        "| a-conf-corr |", /* Re-aim (a-conf-corr): the conformance corrective's row admitted at END */
        "| a-d3-corr |",
        "| a-evid-corr |",
        "| a-fp-corr |",
        "| a-i1-corr |",
        "| a-init-corr |",
        "| a-iommu-corr |",
        "| a-ipc-corr |",
        "| a-kvcache-corr |",
        "| a-llm-corr |",
        "| a-lo-corr |",
        "| a-mem-corr |",
        "| a-mm-corr |",
        "| a-pci-corr |",
        "| a-pdpt-corr |",
        "| a-plat-corr |",
        "| a-s1-corr |",
        "| a-sch-corr |",
        "| a-shared-corr |",
        "| a-shell-corr |",
        "| a-shell-r3-corr |",      /* Re-aim (merge shell-r3) */
        "| a-shell-r3c-corr |",     /* Re-aim (merge shell-r3) */
        "| a-shell-r3cc-corr |",    /* Re-aim (merge shell-r3) */
        "| a-shell-ro-gate-corr |", /* Re-aim (merge shell-r3) */
        "| a-sys-corr |",
        "| a-tcb-corr |",
        "| a-ulib-corr |",
        "| a-urt-corr |",
        "| a-v1-corr |",
        "| a-vfs-corr |",
        "| a-vfs2-corr |",
        "| a-vfs3-corr |",
        "| a-vfscore-corr |",
        "| a-vfscore-r1-corr |", /* Re-aim (a-vfscore-r1-corr): corrective row admitted at END */
        "| a-virt-corr |",
        "| a-vmm-corr |",
        "| a-wave4-corr |",
        "| arch-r1-corr |",
        "| arch-rev-1 |",
        "| audit-arch-1 |",
        "| audit-boot-1 |",
        "| audit-cap-1 |",
        "| audit-cap-lifecycle |", /* Re-aim (w25-audit-cap-lifecycle): this lane's ledger row admitted sorted */
        "| audit-class-1 |",
        "| audit-class-2 |",
        "| audit-class-3 |", /* Re-aim (audit-class-3): class audit row admitted sorted */
        "| audit-cnode-1 |",
        "| audit-comp-1 |",
        "| audit-conformance-1 |", /* Re-aim (audit-conformance-1): the conformance audit row admitted at END */
        "| audit-component-parser |", /* Re-aim (w25-audit-component-parser): this lane's ledger row admitted sorted */
        "| w25-audit-component |", /* Re-aim (w25-audit-component): this lane's ledger row admitted pair-adjacent to the audit-component-parser row */
        "| corr-w25-component |", /* Re-aim (corr-w25-component): this lane's ledger row admitted pair-adjacent to the w25-audit-component row */
        "| rev-corr-component |", /* Re-aim (rev-corr-component): corr-review ledger row admitted pair-adjacent to the corr row */
        "| rev-audit-component |", /* Re-aim (rev-audit-component): this lane's ledger row admitted pair-adjacent to the w25-audit-component row */
        "| corr-w25-acrev |", /* Re-aim (corr-w25-acrev): this lane's ledger row admitted pair-adjacent to the rev-audit-component row */
        "| rev-corr-acrev |", /* Re-aim (rev-corr-acrev): corr-review ledger row admitted pair-adjacent to the corr row */
        "| audit-d3-1 |",
        "| audit-door-1 |", /* Re-aim (audit-door-1): this lane's ledger row admitted sorted */
        "| audit-door-2 |", /* Re-aim (audit-door-2): this lane's ledger row admitted sorted */
        "| audit-evid-1 |",
        "| audit-fault-entry |", /* Re-aim (w25-audit-fault-entry): this lane's ledger row admitted sorted */
        "| audit-fp-1 |",
        "| audit-init-1 |",
        "| audit-iommu |", /* Re-aim (w25-audit-iommu): this lane's ledger row admitted sorted */
        "| corr-w25-io-irte |", /* Re-aim (corr-w25-io-irte): corr ledger row admitted pair-adjacent to the audit-iommu row */
        "| rev-corr-io-irte |", /* Re-aim (rev-corr-io-irte): corr-review ledger row admitted pair-adjacent to the corr row */

        "| corr-w25-io-amd |", /* Re-aim (corr-w25-io-amd): corr ledger row admitted pair-adjacent */
        "| rev-corr-io-amd |", /* Re-aim (rev-corr-io-amd): corr-review ledger row admitted pair-adjacent to the corr row */
        "| audit-iommu-1 |",
        "| audit-ipc-1 |",
        "| audit-ipc-endpoint |", /* Re-aim (audit-ipc-endpoint): this lane's ledger row admitted sorted */
        "| audit-ipc-endpoint-rev |", /* Re-aim (rev-w25-audit-ipc-endpoint): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| audit-ipc-threads |", /* Re-aim (w25-audit-ipc-threads): this lane's ledger row admitted sorted */
        "| rev-audit-ipc-threads |", /* Re-aim (rev-audit-ipc-threads): review ledger row admitted pair-adjacent */
        "| audit-irq-ipi |", /* Re-aim (w25-audit-irq-ipi): this lane's ledger row admitted sorted */
        "| audit-kvcache-1 |",
        "| audit-leftover-1 |",
        "| audit-llm-1 |",
        "| audit-loader-spawn |", /* Re-aim (w25-audit-loader-spawn): this lane's ledger row admitted sorted */
        "| audit-mem-1 |",
        "| audit-merge-1 |", /* Re-aim (audit-merge-1): merge-audit row admitted sorted */
        "| audit-merge-2 |", /* Re-aim (audit-merge-2): chain-merge audit row admitted sorted */
        "| audit-merge-3 |", /* Re-aim (audit-merge-3): tip-window merge-audit row admitted sorted */
        "| audit-merge-4 |", /* Re-aim (audit-merge-4): this lane's row admitted sorted */
        "| audit-merge-5 |", /* Re-aim (audit-merge-5): this lane's row admitted sorted */
        "| audit-merge-6 |", /* Re-aim (audit-merge-6): this lane's row admitted sorted */
        "| audit-merge-7 |", /* Re-aim (audit-merge-7): this lane's row admitted sorted */
        "| audit-merge-8 |", /* Re-aim (audit-merge-8): this lane's row admitted sorted */
        "| audit-merge-9 |", /* Re-aim (audit-merge-9): this lane's row admitted sorted */
        "| audit-merge-10 |", /* Re-aim (audit-merge-10): this lane's row admitted sorted */
        "| audit-merge-11 |", /* Re-aim (audit-merge-11): this lane's row admitted sorted */
        "| audit-merge-11-w1 |", /* Re-aim (audit-merge-11-w1): this lane's row admitted sorted */
        "| audit-merge-12 |", /* Re-aim (audit-merge-12): this lane's row admitted sorted */
        "| audit-merge-12-w1 |", /* Re-aim (audit-merge-12-w1): this lane's row admitted sorted */
        "| audit-merge-13 |", /* Re-aim (audit-merge-13): this lane's row admitted sorted */
        "| audit-merge-13-w1 |", /* Re-aim (audit-merge-13-w1): this lane's row admitted sorted */
        "| audit-merge-14 |", /* Re-aim (audit-merge-14): this lane's row admitted sorted */
        "| audit-merge-14-w1 |", /* Re-aim (audit-merge-14-w1): this lane's row admitted sorted */
        "| audit-merge-15-w1 |", /* Re-aim (audit-merge-15-w1): this lane's row admitted sorted */
        "| audit-merge-16-w1 |", /* Re-aim (audit-merge-16-w1): this lane's row admitted sorted */
        "| audit-merge-17-w1 |", /* Re-aim (audit-merge-17-w1): this lane's row admitted sorted */
        "| audit-merge-18 |", /* Re-aim (audit-merge-18): this lane's ledger row admitted sorted */
        "| audit-merge-19 |", /* Re-aim (audit-merge-19): this lane's ledger row admitted sorted */
        "| audit-merge-20 |", /* Re-aim (audit-merge-20): this lane's ledger row admitted sorted */
        "| audit-merge-21 |", /* Re-aim (audit-merge-21): this lane's ledger row admitted sorted */
        "| audit-merge-22 |", /* Re-aim (audit-merge-22): this lane's ledger row admitted sorted */
        "| audit-merge-23 |", /* Re-aim (audit-merge-23): this lane's ledger row admitted sorted */
        "| audit-merge-24 |", /* Re-aim (audit-merge-24): this lane's ledger row admitted sorted */ /* heal (audit-25): admit restored -- 305b65309 dropped this ROWS member */
        "| audit-merge-25 |", /* Re-aim (audit-merge-25): this lane's ledger row admitted sorted */
        "| audit-merge-25-w1 |", /* Re-aim (audit-merge-25-w1): this lane's ledger row admitted sorted */
        "| audit-merge-26 |", /* Re-aim (audit-merge-26): this lane's ledger row admitted sorted */
        "| audit-merge-26-w1 |", /* Re-aim (audit-merge-26-w1): this lane's ledger row admitted sorted */
        "| audit-merge-27 |", /* Re-aim (audit-merge-27): this lane's ledger row admitted sorted */
        "| audit-merge-27-w1 |", /* Re-aim (audit-merge-27-w1): this lane's ledger row admitted sorted */
        "| audit-merge-28 |", /* Re-aim (audit-merge-28): this lane's ledger row admitted sorted */
        "| audit-merge-28-w1 |", /* Re-aim (audit-merge-28-w1): this lane's ledger row admitted sorted */
        "| audit-merge-29 |", /* Re-aim (audit-merge-29): this lane's ledger row admitted sorted */
        "| audit-merge-29-w1 |", /* Re-aim (audit-merge-29-w1): this lane's ledger row admitted sorted */
        "| audit-merge-30 |", /* Re-aim (audit-merge-30): this lane's ledger row admitted sorted */
        "| audit-merge-31 |", /* Re-aim (audit-merge-31): this lane's ledger row admitted sorted */
        "| audit-merge-32 |", /* Re-aim (audit-merge-32): this lane's ledger row admitted sorted */
        "| audit-merge-33 |", /* Re-aim (audit-merge-33): this lane's ledger row admitted sorted */
        "| audit-merge-34 |", /* Re-aim (audit-merge-34): this lane's ledger row admitted sorted */
        "| audit-merge-35 |", /* Re-aim (audit-merge-35): this lane's ledger row admitted sorted */
        "| audit-merge-36 |", /* Re-aim (audit-merge-36): this lane's ledger row admitted sorted */
        "| audit-merge-37 |", /* Re-aim (audit-merge-37): this lane's ledger row admitted sorted */
        "| audit-merge-38 |", /* Re-aim (audit-merge-38): this lane's ledger row admitted sorted */
        "| audit-merge-39 |", /* Re-aim (audit-merge-39): this lane's ledger row admitted sorted */
        "| audit-merge-40 |", /* Re-aim (audit-merge-40): this lane's ledger row admitted sorted */
        "| audit-mm-1 |",
        "| audit-pci-1 |",
        "| audit-pio-effects |", /* Re-aim (w25-audit-pio-effects): this lane's ledger row admitted sorted */
        "| audit-pm-internals |", /* Re-aim (audit-pm-internals): this lane's ledger row admitted sorted */
        "| audit-plat-1 |",
        "| audit-pmm-cdt |", /* Re-aim (w25-audit-pmm-cdt): this lane's ledger row admitted sorted */
        "| rev-w25-audit-pmm-cdt |", /* Re-aim (rev-w25-audit-pmm-cdt): review ledger row admitted pair-adjacent */
        "| audit-registry-2 |", /* Re-aim (audit-registry-2): this lane's ledger row admitted sorted */
        "| audit-sched-1 |",
        "| audit-sched-smp-timer |", /* Re-aim (w25-audit-sched-smp-timer): this lane's ledger row admitted sorted */
        "| audit-shared-1 |",
        "| audit-shell-1 |",
        "| audit-shell-surface |", /* Re-aim (audit-shell-surface): this lane's row admitted sorted */
        "| audit-space-doors |", /* Re-aim (w25-audit-space-doors): this lane's ledger row admitted sorted */
        "| corr-w25-space-doors |", /* Re-aim (corr-w25-space-doors): corr ledger row admitted pair-adjacent */
        "| rev-corr-space-doors |", /* Re-aim (rev-corr-space-doors): rev-corr ledger row admitted pair-adjacent to the corr row */
        "| audit-syscall-1 |",
        "| audit-tcb-1 |",
        "| audit-tlb-liveness |", /* Re-aim (w25-audit-tlb-liveness): this lane's row admitted sorted */
        "| audit-ulib-1 |",
        "| audit-urt-1 |",
        "| audit-userland-rt |", /* Re-aim (audit-userland-rt): this lane's ledger row admitted sorted */
        "| audit-vfs-1 |",
        "| audit-vfs-server |", /* Re-aim (audit-vfs-server): this lane's ledger row admitted sorted */
        "| audit-vfscore-1 |",
        "| audit-virt-1 |",
        "| audit-vm-runloop |",
        "| corr-w25-vmx-rip-order |", /* Re-aim (corr-w25-vmx-rip-order): corr ledger row admitted pair-adjacent to the audit row */ /* Re-aim (w25-audit-vm-runloop): this lane's ledger row admitted sorted */
        "| rev-corr-vmx-rip-order |", /* Re-aim (rev-corr-vmx-rip-order): corr-review ledger row admitted pair-adjacent to the corr row */
        "| corr-w25-u31-rev1 |", /* Re-aim (corr-w25-u31-rev1): corr ledger row admitted pair-adjacent to the vmx-rip-order review row */
        "| rev-corr-u31-rev1 |", /* Re-aim (rev-corr-u31-rev1): rev-corr ledger row admitted pair-adjacent */
        "| corr-w25-u31r1-records |", /* Re-aim (corr-w25-u31r1-records): corr ledger row admitted pair-adjacent to the u31-rev1 review row */
        "| rev-corr-u31r1-records |", /* Re-aim (rev-corr-u31r1-records): corr-review ledger row admitted pair-adjacent to the corr row */
        "| audit-vm-runloop |", /* Re-aim (w25-audit-vm-runloop): this lane's ledger row admitted sorted */
        "| corr-w25-vcpu-lifecycle-order |", /* Re-aim (corr-w25-vcpu-lifecycle-order): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-vcpu-lifecycle-order |", /* Re-aim (rev-corr-vcpu-lifecycle-order): rev-corr ledger row admitted pair-adjacent */
        "| audit-vmexit-dispatch |", /* Re-aim (w25-audit-vmexit-dispatch): this lane's ledger row admitted sorted */
        "| audit-vmm-1 |",
        "| audit-vmx-worldswitch |", /* Re-aim (w25-audit-vmx-worldswitch): this lane's ledger row admitted sorted */
        "| audit-vspace-memory |", /* Re-aim (w25-audit-vspace-memory): this lane's ledger row admitted sorted */
        "| audit-w25-boot-handoff2 |", /* Re-aim (w25-audit-boot-handoff2): this lane's ledger row admitted sorted */
        "| audit-w25-loader |", /* Re-aim (audit-w25-loader): this lane's ledger row admitted sorted */
        "| corr-w25-ld2-bootinfo |", /* Re-aim (corr-w25-ld2-bootinfo): corr ledger row admitted pair-adjacent to the audit row */
        "| corr-w25-ld2-residues |", /* Re-aim (corr-w25-ld2-residues): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-ld2-residues |", /* Re-aim (rev-corr-ld2-residues): corr-review ledger row admitted pair-adjacent to the corr row */
        "| rev-corr-ld2-bootinfo |", /* Re-aim (rev-corr-ld2-bootinfo): corr-review ledger row admitted pair-adjacent to the corr row */
        "| audit-w25-sched |", /* Re-aim (audit-w25-sched): this lane's ledger row admitted sorted */
        "| audit-w25-vm-lifecycle2 |", /* Re-aim (w25-audit-vm-lifecycle2): this lane's ledger row admitted sorted */
        "| rev-audit-sched |", /* Re-aim (rev-audit-sched): rev-of-audit ledger row admitted pair-adjacent to the audit row */
        "| corr-w25-sched-switch-reap |", /* Re-aim (corr-w25-sched-switch-reap): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-sched-switch-reap |", /* Re-aim (rev-corr-sched-switch-reap): corr-review ledger row admitted pair-adjacent to the corr row */

        "| corr-w25-sched-affinity-wake |", /* Re-aim (corr-w25-sched-affinity-wake): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-affinity-wake |", /* Re-aim (rev-corr-affinity-wake): corr-review ledger row admitted pair-adjacent to the corr row */
        "| corr-w25-sched-nits |", /* Re-aim (corr-w25-sched-nits): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-sched-nits |", /* Re-aim (rev-corr-sched-nits): corr-review ledger row admitted pair-adjacent to the corr row */
        "| boot-r1-corr |",
        "| boot-rev-1 |",
        "| cap-r1-corr |",
        "| cap-rev-1 |",
        "| class-rev-corr-rev-1 |",
        "| class-rrc-rev-1 |",   /* Re-aim (class-rrc-rev-1) */
        "| class2-corr-rev-1 |", /* Re-aim (class2-corr-rev-1): this lane's ledger row admitted at END */
        "| class2-r2-corr |", /* Re-aim (class2-r2-corr): this lane's ledger row admitted at END */
        "| class2-r2-rev-1 |", /* Re-aim (class2-r2-rev-1): this lane's ledger row admitted at END */
        "| class2-r3-corr |",  /* Re-aim (class2-r3-corr): this lane's ledger row admitted at END */
        "| class3-corr |",     /* Re-aim (class3-corr): this lane's ledger row admitted at END */
        /* Re-aim (merge class-2-r3): union — class2-r3 + class3 admits */
        "| class3-r1-corr |", /* Re-aim (class3-r1-corr): this lane's ledger row admitted sorted */
        "| class3-r1-rev-1 |", /* Re-aim (class3-r1-rev-1): this lane's ledger row admitted sorted */
        "| class3-r2-corr |",  /* Re-aim (class3-r2-corr): this lane's ledger row admitted sorted */
        "| class3-r2-rev-1 |", /* Re-aim (class3-r2-rev-1): this lane's ledger row admitted sorted */
        "| class3-r3-corr |",  /* Re-aim (class3-r3-corr): this lane's ledger row admitted sorted */
        "| class3-r3-rev-1 |", /* Re-aim (class3-r3-rev-1): this lane's ledger row admitted sorted */
        "| class3-rev-1 |",    /* Re-aim (class3-rev-1): this lane's ledger row admitted at END */
        "| cnode-gates |",
        "| cnode-gates-d1 |",
        "| cnode-gates-d1-rev-1 |", // Re-aim (cnode-gates-d1-rev-1): this lane's ledger row admitted sorted
        "| cnode-r1-corr |",
        "| cnode-rev-1 |",
        "| comp-r1-corr |",
        "| comp-rev-1 |",
        "| conf-corr-rev-1 |",
        "| conf-r1-corr |",
        "| conf-r1-rev-1 |",
        "| conf-r2-corr |",
        "| conf-r2-rev-1 |",
        // Re-aim (corr2-echo-gate-defaults): this lane's ledger row admitted sorted.
        "| corr2-echo-gate-defaults |",
        "| corr-deep-audit |", /* Re-aim (corr-deep-audit): corr ledger row admitted sorted */
        "| corr-deep-audit-2 |", /* Re-aim (corr-deep-audit-2): corr ledger row admitted sorted */
        "| corr-e2e-svc3 |",   /* Re-aim (corr-e2e-svc3): corr ledger row admitted sorted */
        "| corr-e2e-plt6 |", /* Re-aim (corr-e2e-plt6): corr ledger row admitted sorted */
        "| corr-echo-gate-defaults |", /* Re-aim (corr-echo-gate-defaults): this lane's ledger row admitted sorted */
        "| corr-exp-irq |", /* Re-aim (corr-exp-irq): this lane's ledger row admitted sorted */
        "| corr-ext-smp-pins |", /* Re-aim (corr-ext-smp-pins): this lane's ledger row admitted sorted */
        "| corr-ipc-fase0 |", /* Re-aim (corr-ipc-fase0): this lane's ledger row admitted sorted */
        "| corr-ipc-fase1 |", /* Re-aim (corr-ipc-fase1): this lane's ledger row admitted sorted */
        "| corr-ipc-fase2 |", /* Re-aim (corr-ipc-fase2): this lane's ledger row admitted sorted */
        "| dma-record-fix |", /* Re-aim (dma-record-fix): this lane's ledger row admitted sorted */
        "| dma-unmap-tcg |", /* Re-aim (merge-w1-dma-unmap-tcg): this lane's ledger row admitted sorted */
        // Re-aim (corr-w1-reclaim-thread): this lane's ledger row admitted sorted.
        "| corr-w1-reclaim-thread |",
        "| corr-w1-vmx-exec-kvm |", /* Re-aim (merge-w1-vmx-exec-kvm): corr ledger row admitted sorted */
        "| corr-w10-ddenv-effective-scope |", /* Re-aim (corr-w10-ddenv-effective-scope): corr ledger row admitted sorted */
        "| corr-w13-guest-oom |", /* Re-aim (corr-w13-guest-oom): corr ledger row admitted sorted */
        "| corr-w13-pci-hostbridge |", /* Re-aim (corr-w13-pci-hostbridge): corr ledger row admitted sorted */
        "| corr-w13-self-ipi |", /* Re-aim (corr-w13-self-ipi): corr ledger row admitted sorted */
        "| corr-w13-uart16550-rx |", /* Re-aim (corr-w13-uart16550-rx): corr ledger row admitted sorted */
        "| corr-w13-virtio-rng |", /* Re-aim (corr-w13-virtio-rng): corr ledger row admitted sorted */
        "| corr-w14-console-echo |", /* Re-aim (corr-w14-console-echo): corr ledger row admitted sorted */
        "| corr-w14-userfault-thread7 |", /* Re-aim (corr-w14-userfault-thread7): corr ledger row admitted sorted */
        "| corr-w14-virtio-blk-e2e |", /* Re-aim (corr-w14-virtio-blk-e2e): corr ledger row admitted sorted */
        "| corr-w14-virtio-msix |", /* Re-aim (corr-w14-virtio-msix): corr ledger row admitted sorted */
        "| corr-w15-blk-mount |", /* Re-aim (corr-w15-blk-mount): corr ledger row admitted sorted */
        "| corr-w15-exception-delivery |", /* Re-aim (corr-w15-exception-delivery): corr ledger row admitted sorted */
        "| corr-w15-halt-wake |", /* Re-aim (corr-w15-halt-wake): corr ledger row admitted sorted */
        "| corr-w15-init-runs |", /* Re-aim (corr-w15-init-runs): corr ledger row admitted sorted */
        "| corr-w15-net-bind |",  /* Re-aim (corr-w15-net-bind): corr ledger row admitted sorted */
        "| corr-w15-syscall-delivery |", /* Re-aim (corr-w15-syscall-delivery): corr ledger row admitted sorted */
        "| corr-w16-intx-isr |", /* Re-aim (corr-w16-intx-isr): corr ledger row admitted sorted */
        "| corr-w16-nohz-broadcast |", /* Re-aim (corr-w16-nohz-broadcast): corr ledger row admitted sorted */
        "| corr-w16-unsafe-docs |", /* Re-aim (corr-w16-unsafe-docs): corr ledger row admitted sorted */
        "| corr-w2-choreo-pool-headroom |", /* Re-aim (corr-w2-choreo-pool-headroom): corr ledger row admitted sorted */
        "| corr-w16-pf-delivery |", /* Re-aim (corr-w16-pf-delivery): corr ledger row admitted sorted */
        "| corr-w17-clean-reboot |", /* Re-aim (corr-w17-clean-reboot): corr ledger row admitted sorted */
        "| corr-w17-producer-absence |", /* Re-aim (corr-w17-producer-absence): corr ledger row admitted sorted */
        "| corr-w18-starve-bound |", /* Re-aim (corr-w18-starve-bound): corr ledger row admitted sorted */
        "| corr-w18-syscall-census |", /* Re-aim (corr-w18-syscall-census): corr ledger row admitted sorted */
        "| corr-w19-vm-reset-op |", /* Re-aim (corr-w19-vm-reset-op): corr ledger row admitted sorted */
        "| corr-w19-reset-trampoline |", /* Re-aim (corr-w19-reset-trampoline): corr ledger row admitted sorted */
        "| corr-w19-net-traffic |", /* Re-aim (corr-w19-net-traffic): corr ledger row admitted sorted */
        "| corr-w19-probe-wedge |", /* Re-aim (corr-w19-probe-wedge): corr ledger row admitted sorted */
        "| corr-w19-rng-bind |", /* Re-aim (corr-w19-rng-bind): corr ledger row admitted sorted */
        "| corr-w19-second-boot |", /* Re-aim (corr-w19-second-boot): corr ledger row admitted sorted */
        "| corr-w20-net-traffic |", /* Re-aim (corr-w20-net-traffic): corr ledger row admitted sorted */
        "| corr-w20-pdptr-shadow |", /* Re-aim (corr-w20-pdptr-shadow): corr ledger row admitted sorted */
        "| corr-w20-shell-interact |", /* Re-aim (corr-w20-shell-interact): corr ledger row admitted sorted */
        "| corr-w21-arp-resolve |", /* Re-aim (corr-w21-arp-resolve): corr ledger row admitted sorted */
        "| corr-w21-efer-door |", /* Re-aim (corr-w21-efer-door): corr ledger row admitted sorted */
        "| corr-w21-blk-write |", /* Re-aim (corr-w21-blk-write): corr ledger row admitted sorted */
        "| corr-w21-cf9-reset |", /* Re-aim (corr-w21-cf9-reset): corr ledger row admitted sorted */
        "| corr-w22-second-boot-bound |", /* Re-aim (corr-w22-second-boot-bound): corr ledger row admitted sorted */
        "| corr-w2-choreo-pool-headroom |", /* Re-aim (corr-w2-choreo-pool-headroom): corr ledger row admitted sorted */ /* Re-aim (corr-w2-choreo-pool-headroom): corr ledger row admitted sorted */
        "| corr-w2-i3b-kvm-intel |", /* Re-aim (corr-w2-i3b-kvm-intel): corr ledger row admitted sorted */
        // Re-aim (corr-w2-sharedframe-d1): this lane's ledger row admitted sorted.
        "| corr-w2-sharedframe-d1 |",
        "| corr-w3-linux-guest-r2 |", /* Re-aim (corr-w3-linux-guest-r2): this lane's ledger row admitted sorted */
        "| corr-w3-sharedframe-2mib |", /* Re-aim (corr-w3-sharedframe-2mib): corr ledger row admitted sorted */
        "| corr-w3-sharedframe-dma-bind |", /* Re-aim (corr-w3-sharedframe-dma-bind): corr ledger row admitted sorted */
        "| corr-w3-sharedframe-protect |", /* Re-aim (corr-w3-sharedframe-protect): this lane's ledger row admitted sorted */
        "| corr-w4-bzimage-consumer |", /* Re-aim (corr-w4-bzimage-consumer): corr ledger row admitted sorted */
        "| corr-w4-scheduler-mutex-leak |", /* Re-aim (corr-w4-scheduler-mutex-leak): this lane's ledger row admitted sorted */
        "| corr-w4-sharedframe-1gib |", /* Re-aim (corr-w4-sharedframe-1gib): this lane's ledger row admitted sorted */
        "| corr-w4-vcpu-sregs-live-write |", /* this lane's ledger row admitted sorted */
        "| corr-w5-sharedframe-nested |", /* Re-aim (corr-w5-sharedframe-nested): this lane's ledger row admitted sorted */
        "| corr-w5-sharedframe-uc-iomem |", /* Re-aim (corr-w5-sharedframe-uc-iomem): this lane's ledger row admitted sorted */
        "| corr-w5-sharedframe-protect-leaf |", /* Re-aim (corr-w5-sharedframe-protect-leaf): this lane's ledger row admitted sorted */
        "| corr-w5-sharedframe-rights-narrowing |", /* Re-aim (corr-w5-rights-narrowing): this lane's ledger row admitted sorted */
        "| corr-w6-dma-bind-perms |", /* Re-aim (corr-w6-dma-bind-perms): this lane's ledger row admitted sorted */
        "| corr-w6-gmem-large-map |", /* Re-aim (corr-w6-gmem-large-map): corr ledger row admitted sorted */
        "| corr-w6-sf-dma-program |", /* Re-aim (corr-w6-sf-dma-program): this lane's ledger row admitted sorted */
        "| corr-w7-iommu-multi-device |", /* Re-aim (corr-w7-iommu-multi-device): this lane's ledger row admitted sorted */
        "| corr-w7-linux-guest-init |", /* Re-aim (corr-w7-linux-guest-init): this lane's ledger row admitted sorted */
        "| corr-w7-sf-dma-unbind |", /* Re-aim (corr-w7-sf-dma-unbind): this lane's ledger row admitted sorted */
        "| corr-w8-dma-bind-widen |", /* Re-aim (corr-w8-dma-bind-widen): this lane's ledger row admitted sorted */
        "| corr-w8-sparse-init-null |", /* Re-aim (corr-w8-sparse-init-null): this lane's ledger row admitted sorted */
        "| corr-w9-iommu-nested-shadow |", /* Re-aim (corr-w9-iommu-nested-shadow): this lane's ledger row admitted sorted */
        "| corr-w9-native-halt-console |", /* Re-aim (corr-w9-native-halt-console): this lane's ledger row admitted sorted */
        "| corr-w21-console-open |", /* Re-aim (corr-w21-console-open): this lane's ledger row admitted sorted */
        "| corr-w22-blk-persist |", /* Re-aim (corr-w22-blk-persist): this lane's ledger row admitted sorted */
        "| corr-w22-virtio-console |", /* Re-aim (corr-w22-virtio-console): corr ledger row admitted sorted */
        "| corr-w23-irq-storm |", /* Re-aim (corr-w23-irq-storm): corr ledger row admitted sorted */
        "| corr-w23-post-userspace |", /* Re-aim (corr-w23-post-userspace): corr ledger row admitted sorted */
        "| corr-w23-second-pass |", /* Re-aim (corr-w23-second-pass): corr ledger row admitted sorted */
        "| corr-w23-tcp-handshake |", /* Re-aim (corr-w23-tcp-handshake): corr ledger row admitted sorted */
        "| corr-w24-ap-bringup-bound |", /* Re-aim (corr-w24-ap-bringup-bound): corr ledger row admitted sorted */
        "| corr-w24-blk-persist-verify |", /* Re-aim (corr-w24-blk-persist-verify): corr ledger row admitted sorted */
        "| corr-w24-boot-gen3 |", /* Re-aim (corr-w24-boot-gen3): corr ledger row admitted sorted */
        "| corr-w24-cpuhp-online |", /* Re-aim (corr-w24-cpuhp-online): corr ledger row admitted sorted */
        "| corr-w24-dns-udp |", /* Re-aim (corr-w24-dns-udp): corr ledger row admitted sorted */
        "| corr-w24-guest-tick |", /* Re-aim (corr-w24-guest-tick): corr ledger row admitted sorted */
        "| corr-w24-http-complete |", /* Re-aim (corr-w24-http-complete): corr ledger row admitted sorted */
        "| corr-w24-http-fetch |", /* Re-aim (corr-w24-http-fetch): corr ledger row admitted sorted */
        "| corr-w24-hvc0-input |", /* Re-aim (corr-w24-hvc0-input): corr ledger row admitted sorted */
        "| corr-w24-init-progress |", /* Re-aim (corr-w24-init-progress): corr ledger row admitted sorted */ /* heal (audit-merge-28): row moved to sorted position -- same union artifact as the MODS admit at merge b297aeee9 */
        "| corr-w24-multi-conn |", /* Re-aim (corr-w24-multi-conn): corr ledger row admitted sorted */
        "| corr-w24-post-exec-io |", /* Re-aim (corr-w24-post-exec-io): corr ledger row admitted sorted */
        "| corr-w24-third-reset-bound |", /* Re-aim (corr-w24-third-reset-bound): corr ledger row admitted sorted */
        "| corr-w24-virtio-rng |", /* Re-aim (corr-w24-virtio-rng): corr ledger row admitted sorted */
        "| corr-w25-blk-write-path |", /* Re-aim (corr-w25-blk-write-path): corr ledger row admitted sorted */
        "| corr-w25-epoll |", /* Re-aim (corr-w25-epoll): corr ledger row admitted sorted */
        "| corr-w25-eventfd |", /* Re-aim (corr-w25-eventfd): corr ledger row admitted sorted */
        "| corr-w25-exit-freeze |", /* Re-aim (corr-w25-exit-freeze): corr ledger row admitted sorted */
        "| corr-w25-fd-notify |", /* Re-aim (corr-w25-fd-notify): corr ledger row admitted sorted */
        "| corr-w25-file-mmap |", /* Re-aim (corr-w25-file-mmap): corr ledger row admitted sorted */
        "| corr-w25-fifo-pipe |", /* Re-aim (corr-w25-fifo-pipe): corr ledger row admitted sorted */
        "| corr-w25-fileio-persist |", /* Re-aim (corr-w25-fileio-persist): corr ledger row admitted sorted */
        "| corr-w25-fork-exec |", /* Re-aim (corr-w25-fork-exec): corr ledger row admitted sorted */
        "| corr-w25-inotify |", /* Re-aim (corr-w25-inotify): corr ledger row admitted sorted */
        "| corr-w25-mmap-fault |", /* Re-aim (corr-w25-mmap-fault): corr ledger row admitted sorted */
        "| corr-w25-mount-fs |", /* Re-aim (corr-w25-mount-fs): corr ledger row admitted sorted */
        "| corr-w25-posix-mq |", /* Re-aim (corr-w25-posix-mq): corr ledger row admitted sorted */
        "| corr-w25-pthread |", /* Re-aim (corr-w25-pthread): corr ledger row admitted sorted */
        "| corr-w25-rtc-wallclock |", /* Re-aim (corr-w25-rtc-wallclock): corr ledger row admitted sorted */
        "| corr-w25-signal-delivery |", /* Re-aim (corr-w25-signal-delivery): corr ledger row admitted sorted */
        "| corr-w25-splice |", /* Re-aim (corr-w25-splice): corr ledger row admitted sorted */
        "| corr-w25-syslog-kmsg |", /* Re-aim (corr-w25-syslog-kmsg): corr ledger row admitted sorted */
        "| corr-w25-sysv-sem |", /* Re-aim (corr-w25-sysv-sem): corr ledger row admitted sorted */
        "| corr-w25-sysv-shm |", /* Re-aim (corr-w25-sysv-shm): corr ledger row admitted sorted */
        "| corr-w25-tcp-listen |", /* Re-aim (corr-w25-tcp-listen): corr ledger row admitted sorted */
        "| corr-w25-timer-genkey |", /* Re-aim (corr-w25-timer-genkey): corr ledger row admitted sorted */
        "| corr-w25-udp-datagram |", /* Re-aim (corr-w25-udp-datagram): corr ledger row admitted sorted */
        "| corr-w25-unix-socket |", /* Re-aim (corr-w25-unix-socket): corr ledger row admitted sorted */
        "| corr-w25-vcpu-inject |", /* Re-aim (corr-w25-vcpu-inject): corr ledger row admitted sorted */
        "| corr-w25-vcpu-pending-relatch |", /* Re-aim (corr-w25-vcpu-pending-relatch): corr ledger row admitted sorted */
        "| rev-corr-vcpu-pending-relatch |", /* Re-aim (rev-corr-vcpu-pending-relatch): rev-corr ledger row admitted pair-adjacent */
        "| deep-interrupt-audit |", /* Re-aim (deep-interrupt-audit): audit row admitted sorted */
        "| door-3 |",    /* Re-aim (door-3): this lane's ledger row admitted sorted */
        "| door-3-l1 |", /* Re-aim (door-3-l1): this lane's ledger row admitted sorted */
        "| door-3-l2 |", /* Re-aim (door-3-l2): this lane's ledger row admitted sorted */
        "| door-3-l2-rev |", /* Re-aim (rev-door-3-l2-1): this lane's ledger row admitted sorted */
        "| door-8 |",    /* Re-aim (door-8): this lane's ledger row admitted sorted */
        "| door-8-r1 |", /* Re-aim (door-8-r1): this lane's ledger row admitted sorted */
        "| door-8-r1-rev-1 |", /* Re-aim (door-8-r1-rev-1): this lane's ledger row admitted sorted */
        "| door-8-rev-1 |",    /* Re-aim (door-8-rev-1): this lane's ledger row admitted sorted */
        "| door-9-corr |",     /* Re-aim (door9-corr): this lane's ledger row admitted sorted */
        "| door1-corr |",      /* Re-aim (door1-corr): this lane's ledger row admitted sorted */
        "| door2-corr |",      /* Re-aim (door2-corr): this lane's ledger row admitted sorted */
        "| door2-r1-corr |",   /* Re-aim (door2-r1-corr): this lane's ledger row admitted sorted */
        "| door2-r1-rev-1 |",  /* Re-aim (door2-r1-rev-1): this lane's ledger row admitted sorted */
        "| door2-rev-1 |",     /* Re-aim (door2-rev-1): this lane's ledger row admitted sorted */
        "| door-contract |",   /* Re-aim (door-contract): this lane's ledger row admitted sorted */
        "| e2e-lifecycle-soak |", /* Re-aim (e2e-lifecycle-soak): this lane's ledger row admitted sorted */
        "| e2e-platform |",   /* Re-aim (e2e-platform): this lane's ledger row admitted sorted */
        "| e2e-shell-lifecycle |", /* Re-aim (e2e-shell-lifecycle): this lane's ledger row admitted sorted */
        "| e2e-userland-services |", /* Re-aim (e2e-userland-services): this lane's ledger row admitted sorted */
        "| e2e-vfs-storage |", /* Re-aim (e2e-vfs-storage): this lane's ledger row admitted sorted */

        "| evid-r1-corr |",
        "| evid-rev-1 |",
        "| exit-status-r1-rev-1 |", /* Re-aim (exit-status-r1-rev-1): this lane's ledger row admitted sorted */
        "| exit-status-r2-corr |", /* Re-aim (exit-status-r2-corr): this lane's ledger row admitted sorted */
        "| exit-status-r2-rev-1 |", /* Re-aim (exit-status-r2-rev-1): this lane's ledger row admitted sorted */
        "| exit-status-rev-1 |", /* Re-aim (exit-status-rev-1): this lane's ledger row admitted sorted */
        // Re-aim (merge exit-status-1): END-append union.
        "| exit-status-1 |", /* Re-aim (exit-status-1): this lane's ledger row admitted at END */
        "| exit-status-r1-corr |", /* Re-aim (exit-status-r1-corr): this lane's ledger row admitted at END */
        "| exp-revoke |",          /* Re-aim (exp-revoke): this lane's ledger row admitted sorted */
        "| exp-irq |",             /* Re-aim (exp-irq): this lane's ledger row admitted sorted */
        "| ext-cap-rights |",
        "| ext-cfgspace |", /* EXT-CFGSPACE: sorted row admit */
        "| ext-cpuid-msr |", /* EXT-ENUM: sorted row admit */
        "| ext-ept-correctness |", /* EXT-EPT: pair-adjacent sorted row */
        "| ext-event-injection |", /* EXT-INJECTION: paired row admit */
        "| ext-interrupt-correctness |",
        "| ext-iommu-dma |", /* EXT-IOMMU-DMA: pair-adjacent sorted row */
        "| ext-reset-correctness |", /* Re-aim (ext-reset-correctness): sorted row admit */
        "| ext-smp-concurrency |", /* Re-aim (ext-smp-concurrency): sorted row admit */
        "| ext-smp-ipi |",         /* Re-aim (ext-smp-ipi): row admit */
        "| ext-timer-correctness |",
        "| ext-vcpu-init |",       /* Re-aim (ext-vcpu-init): sorted row admit */
        "| ext-virtq-correctness |",
        "| sweep-ext-virtq |", /* Re-aim (sweep-ext-virtq): pair-adjacent ROWS admit after the swept union */
        "| ext-vmcs-state |",      /* Re-aim (ext-vmcs-state): sorted row admit */
        "| fabric-hygiene |", /* Re-aim (fabric-hygiene): this lane's ledger row admitted sorted */
        "| fix-cap-lifecycle |", /* Re-aim (fix-w25-cap-lifecycle): this lane's ledger row admitted sorted */
        "| rev-w25-fix-cap-lifecycle |", /* Re-aim (rev-w25-fix-cap-lifecycle): review ledger row admitted (pair-adjacent to the impl row) */
        "| corr-w25-fix-cap-lifecycle-rev |", /* Re-aim (corr-w25-fix-cap-lifecycle-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| rev-corr-cap-lifecycle-rev |", /* Re-aim (rev-corr-cap-lifecycle-rev): corr-review ledger row admitted (pair-adjacent to the corr row) */
        "| fix-ipc-threads |", /* Re-aim (fix-w25-ipc-threads): this lane's ledger row admitted sorted */
        "| rev-fix-ipc-threads |", /* Re-aim (rev-fix-ipc-threads): review ledger row admitted (pair-adjacent to the impl row) */
        "| corr-w25-ipc-doors |", /* Re-aim (corr-w25-ipc-doors): corr ledger row admitted (pair-adjacent to the rev row) */
        "| rev-corr-ipc-doors |", /* Re-aim (rev-corr-ipc-doors): corr-review ledger row admitted (pair-adjacent to the corr row) */
        "| corr-w25-ipc-pairing |", /* Re-aim (corr-w25-ipc-pairing): corr ledger row admitted (pair-adjacent to the rev row) */
        "| rev-corr-ipc-pairing |", /* Re-aim (rev-corr-ipc-pairing): corr-review ledger row admitted (pair-adjacent to the corr row) */
        "| fix-irq-ipi |", /* Re-aim (fix-irq-ipi): this lane's ledger row admitted sorted */
        "| rev-w25-fix-irq-ipi |", /* Re-aim (rev-w25-fix-irq-ipi): review ledger row admitted (pair-adjacent to the impl row) */
        "| corr-w25-fix-irq-ipi-rev |", /* Re-aim (corr-w25-fix-irq-ipi-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| fix-w25-fault-entry |", /* Re-aim (fix-w25-fault-entry): this lane's ledger row admitted sorted */
        "| rev-w25-fix-fault-entry |", /* Re-aim (rev-w25-fix-fault-entry): review ledger row admitted (pair-adjacent to the impl row) */
        "| corr-w25-fix-fault-entry-rev |", /* Re-aim (corr-w25-fix-fault-entry-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| fp-rev-1 |",
        "| g17-assistant-mutate |",
        "| g18-multitool |",
        "| g18-r1-corr |",
        "| g18-rev-1 |",
        "| g19 |",
        "| g20 |",
        "| g21 |",
        "| g22 |",
        "| g22-r1-corr |",
        "| g22-r1-corr-rev-1 |",
        "| g22-r2-corr |",
        "| g22-r2-corr-rev-1 |",
        "| g22-r3-corr |",
        "| g22-rev-1 |",
        "| i-rev-1 |",
        "| i-rev-2 |",
        "| i-rev-3 |",
        "| i1-corr2 |",
        "| i2-corr |",
        "| init-r1-corr |",
        "| init-rev-1 |",
        "| iommu-r1-corr |",
        "| iommu-rev-1 |",
        "| ipc-fase0 |", /* Re-aim (ipc-fase0): the model+harness lane row admitted sorted */
        "| ipc-fase1 |", /* Re-aim (ipc-fase1): the buffer+window lane row admitted sorted */
        "| ipc-fase2 |", /* Re-aim (ipc-fase2): the NB-doors lane row admitted sorted */
        "| ipc-fase3-corr |", /* Re-aim (ipc-fase3-corr): corr ledger row admitted sorted */
        "| ipc-fase3-reply-symmetric |", /* Re-aim (ipc-fase3): the symmetric-reply lane row admitted sorted */
        "| ipc-fase3-rev |", /* Re-aim (rev-ipc-fase3): review ledger row admitted sorted */
        "| ipc-fase4-bound-notifications |", /* Re-aim (ipc-fase4): the bound-notifications lane row admitted sorted */
        "| ipc-fase4-corr |", /* Re-aim (corr-ipc-fase4): corr ledger row admitted sorted */
        "| ipc-fase4-rev |",  /* Re-aim (rev-ipc-fase4): review ledger row admitted sorted */
        "| ipc-fase5-absolute-deadline |", /* Re-aim (ipc-fase5): the absolute-deadline lane row admitted sorted */
        "| ipc-fase5-corr |", /* Re-aim (corr-ipc-fase5): corr ledger row admitted sorted */
        "| ipc-fase5-rev |",  /* Re-aim (rev-ipc-fase5): review ledger row admitted sorted */
        "| ipc-fase6-corr |", /* Re-aim (corr-ipc-fase6): corr ledger row admitted sorted */
        "| ipc-fase6-pi-honesty |", /* Re-aim (ipc-fase6): the pi-honesty lane row admitted sorted */
        "| ipc-fase6-rev |",        /* Re-aim (rev-ipc-fase6): review ledger row admitted sorted */
        "| ipc-r1-corr |",
        "| ipc-rev-1 |",
        "| irq-kick-wedge-fix |", /* Re-aim (irq-kick-wedge-fix): ledger row admitted sorted */
        "| kvcache-r1-corr |",
        "| kvcache-r1-rev1 |",
        "| kvcache-r2-corr |",
        // Re-aim (kvcache-r2-rev-1): review ledger row admitted at END.
        "| kvcache-r2-rev-1 |",
        // Re-aim (kvcache-r3-corr): corrective ledger row admitted at END.
        "| kvcache-r3-corr |",
        "| kvcache-rev-1 |",
        "| least-privilege |", /* Re-aim (least-privilege): this lane's ledger row admitted sorted */
        // Re-aim (least-privilege-r1): corrective ledger row admitted sorted.
        "| least-privilege-r1 |",
        "| least-privilege-rev-1 |", /* Re-aim (least-privilege-rev-1): this lane's ledger row admitted sorted */
        "| linux-guest-kvm |", /* Re-aim (linux-guest-kvm): this lane's ledger row admitted sorted */
        "| llm-r1-corr |",
        "| llm-r1-rev |",
        "| llm-r2-corr |",
        "| llm-rev-1 |",
        "| lo-rev-1 |",
        "| m-38-2 |",
        "| mem-r1-corr |",
        "| mem-rev-1 |",
        "| mtcore-r1-corr |",  /* Re-aim (mtcore-r1-corr) */
        "| mtcore-r1-rev-1 |", /* Re-aim (mtcore-r1-rev-1) */
        "| mtcore-r2-corr |",  /* Re-aim (mtcore-r2-corr) */
        "| mtcore-rev-1 |",
        "| pci-r1-corr |",
        "| pci-rev-1 |",
        "| pdpt-rev-1 |",
        "| a-mm-rev-corr |", /* Re-aim (merge mm-rrc) */
        "| a-mm-rrc-corr |", /* Re-aim (merge mm-rrc) */
        "| mm-rev-1 |",      /* Re-aim (merge mm-rrc) */
        "| mm-rrc-rev-1 |",  /* Re-aim (merge mm-rrc) */
        "| plat-rev-1 |",
        "| plat-wire-1 |",
        "| plat-wire-2 |",
        "| plat-wire-2-rev |",
        "| plat-wire-r1-corr |",
        "| plat-wire-rev-1 |",
        "| pm-domain |", /* Re-aim (pm-domain): this lane's ledger row admitted sorted */
        "| pm-domain-r1-corr |", /* Re-aim (pm-domain-r1-corr): this lane's ledger row admitted sorted */
        // Re-aim (pm-domain-r1-rev-1): re-review ledger row admitted sorted.
        "| pm-domain-r1-rev-1 |",
        // Re-aim (pm-domain-rev-1): review ledger row admitted sorted.
        "| pm-domain-rev-1 |",
        "| pm-failure-domain |", /* Re-aim (pm-failure-domain): this lane's ledger row admitted sorted */
        // Re-aim (pm-failure-domain-r1): r1 corrective ledger row admitted sorted.
        "| pm-failure-domain-r1 |",
        // Re-aim (pm-failure-domain-r1-rev-1): re-review ledger row admitted sorted.
        "| pm-failure-domain-r1-rev-1 |",
        // Re-aim (pm-failure-domain-r2): r2 corrective ledger row admitted sorted.
        "| pm-failure-domain-r2 |",
        // Re-aim (pm-failure-domain-r2-rev-1): re-review ledger row admitted sorted.
        "| pm-failure-domain-r2-rev-1 |",
        // Re-aim (pm-failure-domain-r3): r3 corrective ledger row admitted sorted.
        "| pm-failure-domain-r3 |",
        "| pm-failure-domain-r3-rev-1 |",
        // Re-aim (pm-failure-domain-rev-1): review ledger row admitted sorted.
        "| pm-failure-domain-rev-1 |",
        "| pm-internals-r1-corr |", /* Re-aim (pm-internals-r1-corr): this lane's ledger row admitted sorted */
        // Re-aim (pm-register): this lane's ledger row admitted sorted.
        "| pm-register |",
        // Re-aim (pm-register-r1): corrective ledger row admitted sorted.
        "| pm-register-r1 |",
        "| pm-wait |", /* Re-aim (pm-wait): this lane's ledger row admitted sorted */
        "| post-wavec-corr2-runner |",
        "| echo-bounds |", /* Re-aim (echo-bounds): this lane's ledger row admitted sorted */
        "| echo-envp-argc0 |", /* Re-aim (echo-envp-argc0): this lane's ledger row admitted sorted */
        "| echo-readback-r1 |",
        "| probe-death-siblings |", /* Re-aim (corr-probe-death-siblings): this lane's ledger row admitted sorted */
        "| registry-lease |", /* Re-aim (registry-lease): this lane's ledger row admitted sorted */
        // Re-aim (registry-lease-r1-corr): corrective ledger row admitted sorted.
        "| registry-lease-r1-corr |",
        // Re-aim (registry-lease-r1-rev): re-review ledger row admitted sorted.
        "| registry-lease-r1-rev |",
        // Re-aim (registry-lease-r2-corr): r2 corrective ledger row admitted sorted.
        "| registry-lease-r2-corr |",
        // Re-aim (registry-lease-rev-1): review ledger row admitted sorted.
        "| registry-lease-rev-1 |",
        // Re-aim (registry-tidpin): this lane's ledger row admitted sorted.
        "| registry-tidpin |",
        // Re-aim (registry-tidpin-r2): corrective ledger row admitted sorted.
        "| registry-tidpin-r2 |",
        // Re-aim (registry-tidpin-rev-1): this lane's ledger row admitted sorted.
        "| registry-tidpin-rev-1 |",
        "| rev-class-1 |",
        "| rev-class-rrc-rev-c |",
        "| rev-door-3-1 |", /* Re-aim (rev-door-3-1): review ledger row admitted sorted */
        "| rev-door-3-l1-1 |", /* Re-aim (rev-door-3-l1-1): re-review ledger row admitted sorted */
        // Re-aim (rev-pm-internals-r1): review ledger row admitted sorted.
        // Re-aim (rev-echo-gate-chain): review ledger row admitted sorted.
        "| rev-echo-gate-chain |",
        "| rev-exp-irq |", /* Re-aim (rev-exp-irq): review ledger row admitted sorted */
        "| rev-ipc-fase0 |", /* Re-aim (rev-ipc-fase0): review ledger row admitted sorted */
        "| rev-ipc-fase1 |", /* Re-aim (rev-ipc-fase1): review ledger row admitted sorted */
        "| rev-ipc-fase2 |", /* Re-aim (rev-ipc-fase2): review ledger row admitted sorted */
        "| rev-pm-internals-r1 |",
        // Re-aim (rev-pm-register-1): review ledger row admitted sorted.
        "| rev-pm-register-1 |",
        // Re-aim (rev-pm-register-r1-1): review ledger row admitted sorted.
        "| rev-pm-register-r1-1 |",
        // Re-aim (rev-probe-death-siblings): review ledger row admitted sorted.
        "| rev-probe-death-siblings |",
        // Re-aim (rev-registry-2-r1): review ledger row admitted sorted.
        "| rev-registry-2-r1 |",
        // Re-aim (rev-shell-envp-1): review ledger row admitted sorted.
        "| rev-shell-envp-1 |",
        // Re-aim (rev-shell-envp-r1-1): re-review ledger row admitted sorted.
        "| rev-shell-envp-r1-1 |",
        // Re-aim (rev-shell-surface-r1): review ledger row admitted sorted.
        "| rev-shell-surface-r1 |",
        // Re-aim (rev-tcg-ci-1): review ledger row admitted sorted.
        "| rev-tcg-ci-1 |",
        // Re-aim (rev-tcg-ci-r1): re-review ledger row admitted sorted.
        "| rev-tcg-ci-r1 |",
        // Re-aim (rev-tcg-echo-readback-1): review row admitted.
        "| rev-tcg-echo-readback-1 |",
        // Re-aim (rev-tcg-smoke-2): review ledger row admitted sorted.
        "| rev-tcg-smoke-2 |",
        // Re-aim (rev-tcg-smoke-2-r1): re-review ledger row admitted sorted.
        "| rev-tcg-smoke-2-r1 |",
        // Re-aim (rev-tcg-smoke-2-r2): re-review ledger row admitted sorted.
        "| rev-tcg-smoke-2-r2 |",
        // Re-aim (rev-ts2-r3): re-review ledger row admitted sorted.
        "| rev-ts2-r3 |",
        // Re-aim (rev-uart-rx-1): review ledger row admitted sorted.
        "| rev-uart-rx-1 |",
        // Re-aim (rev-user-elf-args): review ledger row admitted sorted.
        "| rev-user-elf-args |",
        "| rev-userland-rt-r1 |", /* Re-aim (rev-userland-rt-r1): re-review ledger row admitted sorted */
        // Re-aim (rev-vfs-reap): re-review ledger row admitted sorted.
        "| rev-vfs-reap |",
        "| rev-w1-dma-unmap-tcg |", /* Re-aim (merge-w1-vmx-exec-kvm): resorted — rev-w1-* before rev-wave5 */
        // Re-aim (rev-w1-linux-guest-kvm): review ledger row admitted sorted.
        "| rev-w1-linux-guest-kvm |",
        // Re-aim (rev-w1-reclaim-thread): re-review ledger row admitted sorted.
        "| rev-w1-reclaim-thread |",
        "| rev-w1-vmx-exec-kvm |", /* Re-aim (merge-w1-vmx-exec-kvm): review ledger row admitted sorted */
        "| rev-w2-choreo-pool-headroom |", /* Re-aim (rev-w2-choreo-pool-headroom): review ledger row admitted sorted */
        "| rev-w2-i3b-kvm-intel |", /* Re-aim (rev-w2-i3b-kvm-intel): review ledger row admitted sorted */
        // Re-aim (rev-w2-sharedframe-d1): review ledger row admitted sorted.
        "| rev-w2-sharedframe-d1 |",
        "| rev-w2-vcpu-sregs-72 |", /* Re-aim (rev-w2-vcpu-sregs-72): review ledger row admitted sorted */
        "| rev-w3-sharedframe-2mib |", /* Re-aim (rev-w3-sharedframe-2mib): review ledger row admitted sorted */
        "| rev-w3-sharedframe-dma-bind |", /* Re-aim (rev-w3-sharedframe-dma-bind): review ledger row admitted sorted */
        "| rev-w3-sharedframe-protect |", /* Re-aim (rev-w3-sharedframe-protect): review ledger row admitted sorted */
        "| rev-w3-linux-guest-r2 |",      /* this lane's review ledger row admitted sorted */
        "| rev-w4-bzimage-consumer |", /* Re-aim (rev-w4-bzimage-consumer): review ledger row admitted sorted */
        "| rev-w4-scheduler-mutex-leak |", /* Re-aim (rev-w4-scheduler-mutex-leak): review ledger row admitted sorted */
        "| rev-w4-sharedframe-1gib |", /* Re-aim (rev-w4-sharedframe-1gib): review ledger row admitted sorted */
        "| rev-w4-vcpu-sregs-live-write |", /* this lane's review ledger row admitted sorted */
        "| rev-w5-sharedframe-nested |", /* Re-aim (rev-w5-sharedframe-nested): review ledger row admitted sorted */
        "| rev-w5-sharedframe-protect-leaf |", /* Re-aim (rev-w5-sharedframe-protect-leaf): review ledger row admitted sorted */
        // Re-aim (rev-w5-sharedframe-rights-narrowing): review ledger row admitted sorted.
        "| rev-w5-sharedframe-rights-narrowing |",
        "| rev-w5-sharedframe-uc-iomem |", /* Re-aim (rev-w5-sharedframe-uc-iomem): review ledger row admitted sorted */
        "| rev-w6-dma-bind-perms |", /* Re-aim (rev-w6-dma-bind-perms): review ledger row admitted sorted */
        "| rev-w6-gmem-large-map |", /* Re-aim (rev-w6-gmem-large-map): review ledger row admitted sorted */
        "| rev-w5-sharedframe-nested |", /* Re-aim (rev-w5-sharedframe-nested): review ledger row admitted sorted */
        "| rev-w6-sf-dma-program |", /* Re-aim (rev-w6-sf-dma-program): review ledger row admitted sorted */
        "| rev-w7-iommu-multi-device |", /* Re-aim (rev-w7-iommu-multi-device): review ledger row admitted sorted */
        "| rev-w7-sf-dma-unbind |", /* Re-aim (rev-w7-sf-dma-unbind): review ledger row admitted sorted */
        /* Re-aim (rev-w7-sf-dma-unbind): review ledger row admitted sorted */
        "| rev-w7-linux-guest-init |", /* Re-aim (rev-w7-linux-guest-init): review ledger row admitted sorted */
        "| rev-w8-dma-bind-widen |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| rev-w8-sparse-init-null |", /* Re-aim (rev-w8-sparse-init-null): review ledger row admitted sorted */
        "| rev-w9-iommu-nested-shadow |", /* Re-aim (rev-w9-iommu-nested-shadow): review ledger row admitted sorted */
        "| rev-w10-ddenv-effective-scope |", /* Re-aim (rev-w10-ddenv-effective-scope): review ledger row admitted sorted */
        "| rev-w25-corr-untyped-rev |", /* Re-aim (rev-w25-corr-untyped-rev): review ledger row admitted sorted */
        "| corr-w25-cur-rev |", /* Re-aim (corr-w25-cur-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| rev-w25-fix-ipc-signal-wake |", /* Re-aim (rev-w25-fix-ipc-signal-wake): review ledger row admitted sorted */
        "| rev-w25-fix-untyped-retype |", /* Re-aim (rev-w25-fix-untyped-retype): review ledger row admitted sorted */
        "| corr-w25-untyped-rev |", /* Re-aim (integrator post-#764): seat restored -- union-eaten in the merge window */
        "| rev-w9-native-halt-console |", /* Re-aim (rev-w9-native-halt-console): review ledger row admitted sorted */
        "| rev-wave5 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (rev2-corr-echo-gate-defaults): re-review ledger row admitted sorted.
        "| rev2-corr-echo-gate-defaults |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| sch-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| sch-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| shared-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| shell-envp |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (shell-envp): this lane's ledger row admitted sorted */
        "| shell-envp-r1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (shell-envp-r1): this lane's ledger row admitted sorted */
        "| shell-envp-r2 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (shell-envp-r2): this lane's ledger row admitted sorted */
        "| shell-envp-r2-rev |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (rev-shell-envp-r2-1): this lane's ledger row admitted sorted */
        "| shell-ps |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (shell-ps): this lane's ledger row admitted sorted */
        "| shell-r3-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (merge shell-r3) */
        "| shell-r3c-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (merge shell-r3) */
        "| shell-r3cc-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (merge shell-r3) */
        "| shell-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| shell-ro-gate-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (merge shell-r3) */
        // Re-aim (shell-surface-r1-corr): corrective ledger row admitted sorted.
        "| shell-surface-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (shellverbs-rev-1): review ledger row admitted at END.
        "| shellverbs-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (shellverbs-r1-corr): lane row admitted */
        "| shellverbs-rev-1 |", /* Re-aim (shellverbs-rev-1): ROWS admit */
        /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| slot-498 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (slot-498): M-498-1 fix lane row admitted
        // Re-aim (slot-498-rev-1): re-review ledger row admitted sorted.
        "| slot-498-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| spawn-runv |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (spawn-runv): lane ledger row admitted
        // Re-aim (spawn-runv-r1-corr): this lane's ledger row admitted sorted.
        "| spawn-runv-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (spawn-runv-r1-rev): this lane's ledger row admitted sorted.
        "| spawn-runv-r1-rev |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (spawn-runv-rev-1): this lane's ledger row admitted sorted.
        "| spawn-runv-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| succ-table-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| sweep-w16-census |", /* Re-aim (sweep-w16-census): this lane's ROWS admit */
        "| sys-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| sys-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| tcb-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| tcb-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (tcg-ci): this lane's ledger row admitted sorted.
        "| tcg-ci |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (tcg-ci-r1): corrective ledger row admitted sorted.
        "| tcg-ci-r1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| tcg-echo-readback |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| tcg-gate |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (tcg-gate-r1): corrective ledger row admitted sorted.
        "| tcg-gate-r1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (tcg-gate-r1-rev-1): re-review ledger row admitted sorted.
        "| tcg-gate-r1-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (tcg-gate-r2): corrective ledger row admitted sorted.
        "| tcg-gate-r2 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| tcg-gate-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (tcg-gate-rev-1): review ledger row admitted sorted */
        // Re-aim (tcg-smoke-2): this lane's ledger row admitted sorted.
        "| tcg-smoke-2 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (tcg-smoke-2-r1): corrective ledger row admitted sorted.
        "| tcg-smoke-2-r1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (tcg-smoke-2-r2): corrective ledger row admitted sorted.
        "| tcg-smoke-2-r2 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| tmpfs-exec |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (tmpfs-exec): this lane's ledger row admitted sorted */
        "| uart-rx |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (uart-rx-r1): corrective ledger row admitted sorted.
        "| uart-rx-r1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (rev-uart-rx-r1-1): review ledger row admitted sorted.
        "| uart-rx-r1-rev |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| ulib-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| ulib-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| urt-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| urt-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (user-elf-args): ledger row admitted sorted.
        "| user-elf-args |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        // Re-aim (userland-rt-r1): corrective ledger row admitted sorted.
        "| userland-rt-r1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| vfs-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| vfs2-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| vfs3-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| virt-r1-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| virt-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| vmm-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| vfscore-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (merge vfscore-rev) */
        "| vfscore-r1-rev-1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (vfscore-r1-rev-1): review row admitted at END */
        "| vfscore-r2-corr |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (vfscore-r2-corr): corrective row admitted at END */
        // Re-aim (w1-reclaim-thread): this lane's ledger row admitted sorted.
        "| w1-reclaim-thread |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        "| w1-vmx-exec-kvm |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (merge-w1-vmx-exec-kvm): lane ledger row admitted sorted */
        "| w10-ddenv-effective-scope |", /* Re-aim (w10-ddenv-effective-scope): lane ledger row admitted sorted */
        "| w10-guest-tick |", /* Re-aim (corr-w10-guest-tick): F-W10GT-REV-7 resort — lane row sits between ddenv and hpet */
        "| w10-guest-tick-corr |", /* Re-aim (corr-w10-guest-tick): corr ledger row admitted sorted */
        "| w10-guest-tick-rev |", /* Re-aim (rev-w10-guest-tick): review ledger row admitted sorted */
        "| w11-hpet-ioapic |",    /* Re-aim (w11-hpet-ioapic): lane ledger row admitted sorted */
        "| w11-hpet-ioapic-corr |", /* Re-aim (corr-w11-hpet-ioapic): corr ledger row admitted sorted */
        "| w11-hpet-ioapic-rev |", /* Re-aim (rev-w11-hpet-ioapic): review ledger row admitted sorted */
        "| w11-virtio-blk |", /* Re-aim (corr-w11-virtio-blk): lane ledger row admitted — F-W11VB-REV-4 closure */
        "| w11-virtio-blk-corr |", /* Re-aim (corr-w11-virtio-blk): corr ledger row admitted sorted */
        "| w11-virtio-blk-rev |", /* Re-aim (rev-w11-virtio-blk): this lane's ledger row admitted sorted */
        "| w12-pit-rtc |",        /* Re-aim (w12-pit-rtc): lane ledger row admitted sorted */
        "| w12-pit-rtc-corr |",   /* Re-aim (corr-w12-pit-rtc): corr ledger row admitted sorted */
        "| w12-pit-rtc-rev |", /* Re-aim (rev-w12-pit-rtc): this lane's ledger row admitted sorted */
        "| w12-virtio-net |",  /* Re-aim (w12-virtio-net): lane ledger row admitted sorted */
        "| w12-virtio-net-corr |", /* Re-aim (corr-w12-virtio-net): corr ledger row admitted sorted */
        "| w12-virtio-net-rev |", /* Re-aim (rev-w12-virtio-net): review ledger row admitted sorted */
        "| w13-guest-oom |",      /* Re-aim (w13-guest-oom): lane ledger row admitted sorted */
        "| w13-guest-oom-rev |", /* Re-aim (rev-w13-guest-oom): review ledger row admitted sorted */
        "| w13-pci-hostbridge |", /* Re-aim (w13-pci-hostbridge): lane ledger row admitted sorted */
        "| w13-pci-hostbridge-rev |", /* Re-aim (rev-w13-pci-hostbridge): review ledger row admitted sorted */
        "| w13-pic-8259 |",           /* Re-aim (w13-pic-8259): lane ledger row admitted sorted */
        "| w13-pic-8259-corr |", /* Re-aim (corr-w13-pic-8259): corr ledger row admitted sorted */
        "| w13-pic-8259-rev |",  /* Re-aim (rev-w13-pic-8259): review ledger row admitted sorted */
        "| w13-self-ipi |",      /* Re-aim (w13-self-ipi): this lane's ledger row admitted sorted */
        "| w13-self-ipi-rev |",  /* Re-aim (rev-w13-self-ipi): review ledger row admitted sorted */
        "| w13-uart16550-rx |",  /* Re-aim (w13-uart16550-rx): lane ledger row admitted sorted */
        "| w13-uart16550-rx-rev |", /* Re-aim (rev-w13-uart16550-rx): review ledger row admitted sorted */
        "| w13-virtio-rng |",       /* Re-aim (w13-virtio-rng): lane ledger row admitted sorted */
        "| w13-virtio-rng-rev |", /* Re-aim (rev-w13-virtio-rng): review ledger row admitted sorted */
        "| w14-console-echo |", /* Re-aim (w14-console-echo): this lane's ledger row admitted sorted */
        "| w14-console-echo-rev |", /* Re-aim (rev-w14-console-echo): review ledger row admitted sorted */
        "| w14-userfault-thread7 |", /* Re-aim (w14-userfault-thread7): lane ledger row admitted sorted */
        "| w14-userfault-thread7-rev |", /* Re-aim (rev-w14-userfault-thread7): review ledger row admitted sorted */
        "| w15-exception-delivery |", /* Re-aim (w15-exception-delivery): this lane's ledger row admitted sorted */
        /* Re-aim (corr-w15-exception-delivery): pair moved to sorted position (F-W15ED-REV-6) */
        "| w15-exception-delivery-rev |", /* Re-aim (rev-w15-exception-delivery): review ledger row admitted after the impl row (pair adjacency) */
        /* Re-aim (corr-w15-exception-delivery): pair moved to sorted position (F-W15ED-REV-6) */
        "| w15-blk-mount |", /* Re-aim (w15-blk-mount): this lane's ledger row admitted sorted */
        "| w15-blk-mount-rev |", /* Re-aim (rev-w15-blk-mount): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w15-halt-wake |", /* Re-aim (w15-halt-wake): this lane's ledger row admitted sorted */
        "| w15-halt-wake-rev |", /* Re-aim (rev-w15-halt-wake): review ledger row admitted sorted */
        "| w15-init-runs |", /* Re-aim (w15-init-runs): this lane's ledger row admitted sorted */
        "| w15-init-runs-rev |", /* Re-aim (rev-w15-init-runs): review ledger row admitted sorted */
        "| w15-initramfs-console |", /* Re-aim (w15-initramfs-console): this lane's ledger row admitted sorted */
        "| w15-net-bind |", /* Re-aim (w15-net-bind): this lane's ledger row admitted sorted */
        "| w15-net-bind-rev |", /* Re-aim (rev-w15-net-bind): review ledger row admitted sorted */
        "| w15-syscall-delivery |", /* Re-aim (w15-syscall-delivery): this lane's ledger row admitted sorted */
        "| w15-syscall-delivery-rev |", /* Re-aim (rev-w15-syscall-delivery): review ledger row admitted sorted */
        "| w17-clean-reboot |", /* Re-aim (w17-clean-reboot): this lane's ledger row admitted sorted */
        "| w17-clean-reboot-rev |", /* Re-aim (rev-w17-clean-reboot): review ledger row admitted sorted */
        "| w17-producer-absence |", /* Re-aim (w17-producer-absence): this lane's ledger row admitted sorted */
        "| w17-producer-absence-rev |", /* Re-aim (rev-w17-producer-absence): review ledger row admitted sorted */
        "| w16-doc-drift |", /* Re-aim (w16-doc-drift): this lane's ledger row admitted sorted */
        "| w16-harness-m2 |", /* Re-aim (w16-harness-m2): this lane's ledger row admitted sorted */
        "| w16-hostbridge-regression |", /* Re-aim (w16-hostbridge-regression): this lane's ledger row admitted sorted */
        "| w16-intx-isr |", /* Re-aim (w16-intx-isr): this lane's ledger row admitted sorted */
        "| w16-intx-isr-rev |", /* Re-aim (rev-w16-intx-isr): review ledger row admitted sorted */
        "| w16-nohz-broadcast |", /* Re-aim (w16-nohz-broadcast): this lane's ledger row admitted sorted */
        "| w16-nohz-broadcast-rev |", /* Re-aim (rev-w16-nohz-broadcast): review ledger row admitted sorted */
        "| w16-unsafe-docs |", /* Re-aim (w16-unsafe-docs): this lane's ledger row admitted sorted */
        "| w16-pf-delivery |", /* Re-aim (w16-pf-delivery): this lane's ledger row admitted sorted */
        "| w16-unsafe-docs-rev |", /* Re-aim (rev-w16-unsafe-docs): review ledger row admitted sorted */
        "| w16-pf-delivery-rev |", /* Re-aim (rev-w16-pf-delivery): review ledger row admitted sorted */
        "| w17-cfg-decode-garbage |", /* Re-aim (w17-cfg-decode-garbage): this lane's ledger row admitted sorted */
        "| w17-cfg-decode-garbage-rev |", /* Re-aim (rev-w17-cfg-decode-garbage): review ledger row admitted sorted */
        "| w17-inject-starvation |", /* Re-aim (w17-inject-starvation): this lane's ledger row admitted sorted */
        "| w17-inject-starvation-rev |", /* Re-aim (rev-w17-inject-starvation): review ledger row admitted sorted */
        "| w18-starve-bound |", /* Re-aim (w18-starve-bound): this lane's ledger row admitted sorted */
        "| w19-reset-trampoline |", /* Re-aim (w19-reset-trampoline): this lane's ledger row admitted sorted */
        "| w19-reset-trampoline-rev |", /* Re-aim (rev-w19-reset-trampoline): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w19-reset-stack-underrun |", /* Re-aim (w19-reset-stack-underrun): this lane's ledger row admitted sorted */
        "| w19-second-boot |", /* Re-aim (w19-second-boot): this lane's ledger row admitted sorted */
        "| w19-second-boot-rev |", /* Re-aim (rev-w19-second-boot): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w17-userspace-bind |", /* Re-aim (w17-userspace-bind): this lane's ledger row admitted sorted */
        "| w19-rng-bind |", /* Re-aim (w19-rng-bind): this lane's ledger row admitted sorted */
        "| w19-rng-bind-rev |", /* Re-aim (rev-w19-rng-bind): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w19-vm-reset-op |", /* Re-aim (w19-vm-reset-op): this lane's ledger row admitted sorted */
        "| w19-vm-reset-op-rev |", /* Re-aim (rev-w19-vm-reset-op): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w19-net-traffic |", /* Re-aim (w19-net-traffic): this lane's ledger row admitted sorted */
        "| w19-probe-wedge |", /* Re-aim (w19-probe-wedge): this lane's ledger row admitted sorted */
        "| w19-net-traffic-rev |", /* Re-aim (rev-w19-net-traffic): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w19-probe-wedge-rev |", /* Re-aim (rev-w19-probe-wedge): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w20-net-traffic |", /* Re-aim (w20-net-traffic): this lane's ledger row admitted sorted */
        "| w20-net-traffic-rev |", /* Re-aim (rev-w20-net-traffic): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w20-pdptr-shadow |", /* Re-aim (w20-pdptr-shadow): this lane's ledger row admitted sorted */
        "| w20-pdptr-shadow-rev |", /* Re-aim (rev-w20-pdptr-shadow): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w21-efer-door |", /* Re-aim (w21-efer-door): this lane's ledger row admitted sorted */
        "| w21-efer-door-rev |", /* Re-aim (rev-w21-efer-door): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w21-arp-resolve |", /* Re-aim (w21-arp-resolve): this lane's ledger row admitted sorted */
        "| w21-arp-resolve-rev |", /* Re-aim (rev-w21-arp-resolve): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w22-virtio-console |", /* Re-aim (w22-virtio-console): this lane's ledger row admitted sorted */
        "| w22-virtio-console-rev |", /* Re-aim (rev-w22-virtio-console): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w18-starve-bound-rev |", /* Re-aim (rev-w18-starve-bound): review ledger row admitted sorted */
        "| w17-userspace-bind-rev |", /* Re-aim (rev-w17-userspace-bind): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w18-syscall-census |", /* Re-aim (w18-syscall-census): this lane's ledger row admitted sorted */
        "| w18-syscall-census-rev |", /* Re-aim (rev-w18-syscall-census): this lane's ledger row admitted sorted */
        "| w14-virtio-msix |", /* Re-aim (w14-virtio-msix): lane ledger row admitted sorted */
        "| w14-virtio-msix-rev |", /* Re-aim (rev-w14-virtio-msix): review ledger row admitted sorted */
        "| w14-virtio-blk-e2e |", /* Re-aim (w14-virtio-blk-e2e): lane ledger row admitted sorted */
        "| w14-virtio-blk-e2e-rev |", /* Re-aim (rev-w14-virtio-blk-e2e): review ledger row admitted sorted */
        "| w2-choreo-pool-headroom |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w2-choreo-pool-headroom): lane ledger row admitted sorted */
        "| w2-i3b-kvm-intel |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w2-i3b-kvm-intel): lane ledger row admitted sorted */
        "| w2-sharedframe-d1 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w2-sharedframe-d1): lane ledger row admitted sorted */
        "| w2-vcpu-sregs-72 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* this lane's ledger row admitted sorted */
        "| w20-shell-interact |", /* Re-aim (w20-shell-interact): this lane's ledger row admitted sorted */
        "| w20-shell-interact-rev |", /* Re-aim (rev-w20-shell-interact): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w21-blk-write |", /* Re-aim (w21-blk-write): this lane's ledger row admitted sorted */
        "| w21-blk-write-rev |", /* Re-aim (rev-w21-blk-write): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w21-cf9-reset |", /* Re-aim (w21-cf9-reset): this lane's ledger row admitted sorted */
        "| w21-cf9-reset-rev |", /* Re-aim (rev-w21-cf9-reset): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w21-console-open |",    /* Re-aim (w21-console-open): this lane's ledger row admitted sorted */
        "| w21-console-open-rev |", /* Re-aim (rev-w21-console-open): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w22-blk-persist |", /* Re-aim (w22-blk-persist): this lane's ledger row admitted sorted */
        "| w22-blk-persist-rev |", /* Re-aim (rev-w22-blk-persist): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w22-second-boot-bound |", /* Re-aim (w22-second-boot-bound): this lane's ledger row admitted sorted */

        "| w22-second-boot-bound-rev |", /* Re-aim (rev-w22-second-boot-bound): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w23-irq-storm |", /* Re-aim (w23-irq-storm): this lane's ledger row admitted sorted */
        "| w23-irq-storm-rev |", /* Re-aim (rev-w23-irq-storm): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w23-post-userspace |", /* Re-aim (w23-post-userspace): this lane's ledger row admitted sorted */
        "| w23-post-userspace-rev |", /* Re-aim (rev-w23-post-userspace): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w23-second-pass |", /* Re-aim (w23-second-pass): this lane's ledger row admitted sorted */
        "| w23-second-pass-rev |", /* Re-aim (rev-w23-second-pass): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w23-tcp-handshake |", /* Re-aim (w23-tcp-handshake): this lane's ledger row admitted sorted */
        "| w23-tcp-handshake-rev |", /* Re-aim (rev-w23-tcp-handshake): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-ap-bringup-bound |", /* Re-aim (w24-ap-bringup-bound): this lane's ledger row admitted sorted */
        "| w24-ap-bringup-bound-rev |", /* Re-aim (rev-w24-ap-bringup-bound): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-blk-persist-verify |", /* Re-aim (w24-blk-persist-verify): this lane's ledger row admitted sorted */
        "| w24-boot-gen3 |", /* Re-aim (w24-boot-gen3): this lane's ledger row admitted sorted */
        "| w24-boot-gen3-rev |", /* Re-aim (rev-w24-boot-gen3): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-cpuhp-online |", /* Re-aim (w24-cpuhp-online): this lane's ledger row admitted sorted */
        "| w24-blk-persist-verify-rev |", /* Re-aim (rev-w24-blk-persist-verify): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-cpuhp-online-rev |", /* Re-aim (rev-w24-cpuhp-online): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-dns-udp |", /* Re-aim (w24-dns-udp): this lane's ledger row admitted sorted */
        "| w24-dns-udp-rev |", /* Re-aim (rev-w24-dns-udp): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-guest-tick |", /* Re-aim (w24-guest-tick): this lane's ledger row admitted sorted */ /* heal (audit-merge-27): row moved to sorted position -- the f0dd1563e stale-base union appended it after | w24-http-fetch-rev | */
        "| w24-guest-tick-rev |", /* Re-aim (rev-w24-guest-tick): review ledger row admitted sorted (pair-adjacent to the impl row) */ /* heal (audit-merge-27): row moved pair-adjacent to the impl row at sorted position */
        "| w24-hvc0-input |", /* Re-aim (w24-hvc0-input): this lane's ledger row admitted sorted */
        "| w24-hvc0-input-rev |", /* Re-aim (rev-w24-hvc0-input): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-http-complete |", /* Re-aim (w24-http-complete): this lane's ledger row admitted sorted */
        "| w24-http-complete-rev |", /* Re-aim (rev-w24-http-complete): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-http-fetch |", /* Re-aim (w24-http-fetch): this lane's ledger row admitted sorted */
        "| w24-http-fetch-rev |", /* Re-aim (rev-w24-http-fetch): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-init-progress |", /* Re-aim (w24-init-progress): this lane's ledger row admitted sorted */
        "| w24-init-progress-rev |", /* Re-aim (rev-w24-init-progress): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-multi-conn |", /* Re-aim (w24-multi-conn): this lane's ledger row admitted sorted */
        "| w24-multi-conn-rev |", /* Re-aim (rev-w24-multi-conn): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-post-exec-io |", /* Re-aim (w24-post-exec-io): this lane's ledger row admitted sorted */
        "| w24-post-exec-io-rev |", /* Re-aim (rev-w24-post-exec-io): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-third-reset-bound |", /* Re-aim (w24-third-reset-bound): this lane's ledger row admitted sorted */
        "| w24-third-reset-bound-rev |", /* Re-aim (rev-w24-third-reset-bound): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w24-virtio-rng |", /* Re-aim (w24-virtio-rng): this lane's ledger row admitted sorted */
        "| w24-virtio-rng-rev |", /* Re-aim (rev-w24-virtio-rng): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-acct |", /* Re-aim (w25-acct): this lane's ledger row admitted sorted */
        "| w25-acct-rev |", /* Re-aim (rev-w25-acct): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-acct |", /* Re-aim (corr-w25-acct): corr ledger row admitted pair-adjacent to the impl/rev rows */
        "| w25-acpi-poweroff |", /* Re-aim (w25-acpi-poweroff): this lane's ledger row admitted sorted */
        "| w25-acpi-poweroff-rev |", /* Re-aim (rev-w25-acpi-poweroff): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-ambient-inventory |", /* Re-aim (w25-ambient-inventory): this lane's ledger row admitted sorted */
        "| w25-arch-diag |", /* Re-aim (w25-arch-diag): this lane's ledger row admitted sorted */
        "| w25-aio |", /* Re-aim (w25-aio): this lane's ledger row admitted sorted */
        "| w25-aio-rev |", /* Re-aim (rev-w25-aio): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-audit-arch |", /* Re-aim (w25-audit-arch): this lane's ledger row admitted sorted */
        "| w25-audit-cap2 |", /* Re-aim (w25-audit-cap2): this lane's ledger row admitted sorted */
        "| corr-w25-arch |", /* Re-aim (corr-w25-arch): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-audit-arch |", /* Re-aim (rev-audit-arch): review ledger row admitted post-chain after the corr row */
        "| corr-w25-cap2 |", /* Re-aim (corr-w25-cap2): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-arch |", /* Re-aim (rev-corr-arch): corr-review ledger row admitted post-chain at the arch-chain segment end */
        "| rev-audit-cap2 |", /* Re-aim (rev-audit-cap2): review ledger row admitted post-chain at the chain segment end (rev-corr-cap2 not yet landed -- END seat) */
        "| rev-corr-cap2 |", /* Re-aim (rev-corr-cap2): corr-review ledger row admitted post-chain at the cap2-chain segment end */
        "| w25-audit-capspace |", /* Re-aim (w25-audit-capspace): this lane's ledger row admitted sorted */
        "| w25-audit-guestctl |", /* Re-aim (w25-audit-guestctl): this lane's ledger row admitted sorted */
        "| w25-audit-iommu2 |", /* Re-aim (w25-audit-iommu2): this lane's ledger row admitted sorted */
        "| corr-w25-iommu2 |", /* Re-aim (corr-w25-iommu2): pair-adjacent corr ledger row admitted */
        "| w25-audit-loader |", /* Re-aim (w25-audit-loader): this lane's ledger row admitted sorted */
        "| w25-audit-mega2 |", /* Re-aim (w25-audit-mega2): this lane's ledger row admitted sorted */
        "| corr-w25-audit-mega2 |", /* Re-aim (corr-w25-audit-mega2): corr ledger row admitted pair-adjacent to the audit row */
        "| w25-audit-mega2-rev |", /* Re-aim (rev-w25-audit-mega2): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-audit-mm |", /* Re-aim (w25-audit-mm): this lane's ledger row admitted sorted */
        "| rev-audit-mm |", /* Re-aim (rev-audit-mm): review ledger row admitted pair-adjacent to the audit row (post-chain; corr-w25-mm landed post-fork) */
        "| corr-w25-mm |", /* Re-aim (corr-w25-mm): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-mm |", /* Re-aim (rev-corr-mm): review ledger row admitted pair-adjacent to the corr row */
        "| w25-audit-platform |", /* Re-aim (w25-audit-platform): this lane's ledger row admitted sorted */
        "| corr-w25-platform |", /* Re-aim (corr-w25-platform): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-audit-platform |", /* Re-aim (rev-audit-platform): rev-of-audit ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-platform |", /* Re-aim (rev-corr-platform): review ledger row admitted pair-adjacent to the corr row */
        "| w25-audit-shared |", /* Re-aim (w25-audit-shared): this lane's ledger row admitted sorted */
        "| corr-w25-shared |", /* Re-aim (corr-w25-shared): corr ledger row admitted pair-adjacent to the audit row */
        "| w25-audit-virtio |", /* Re-aim (w25-audit-virtio): this lane's ledger row admitted sorted */
        "| corr-w25-virtio |", /* Re-aim (corr-w25-virtio): corr ledger row admitted pair-adjacent to the audit row */
        "| rev-corr-virtio |", /* Re-aim (rev-corr-virtio): review ledger row admitted pair-adjacent to the corr row */
        "| corr-cvrev |", /* Re-aim (corr-cvrev): corr ledger row admitted pair-adjacent to the review row */
        "| rev-corr-cvrev |", /* Re-aim (rev-corr-cvrev): review ledger row admitted pair-adjacent to the corr row */
        "| rev-audit-virtio |", /* Re-aim (rev-audit-virtio): this lane's ledger row admitted after the complete audit-virtio heal chain; Re-aim (integrator, PR #871 merge): seated post-chain to keep every pair adjacency */
        "| w25-audit-virtio-dev |", /* Re-aim (w25-audit-virtio-dev): this lane's ledger row admitted sorted */
        "| corr-w25-mega2-rev |", /* Re-aim (corr-w25-mega2-rev): corr ledger row admitted pair-adjacent to the rev row */
        "| w25-blk-write-path |", /* Re-aim (w25-blk-write-path): this lane's ledger row admitted sorted */
        "| w25-blk-write-path-rev |", /* Re-aim (rev-w25-blk-write-path): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-boot-deposit |", /* Re-aim (w25-boot-deposit): this lane's ledger row admitted sorted */
        "| w25-bpf |", /* Re-aim (w25-bpf): this lane's ledger row admitted sorted */
        "| w25-bpf-rev |", /* Re-aim (rev-w25-bpf): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-bpf-corr |", /* Re-aim (corr-w25-bpf): corr ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-broker-dropbomb |", /* Re-aim (fix-w25-broker-dropbomb): this lane's ledger row admitted sorted */
        "| w25-broker-dropbomb-rev |", /* Re-aim (rev-w25-broker-dropbomb): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-broker-dropbomb |", /* Re-aim (corr-w25-broker-dropbomb): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-cachestat |", /* Re-aim (w25-cachestat): this lane's ledger row admitted sorted */
        "| w25-cachestat-rev |", /* Re-aim (rev-w25-cachestat): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-cachestat |", /* Re-aim (corr-w25-cachestat): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-cap-destroy |", /* Re-aim (w25-cap-destroy): this lane's ledger row admitted sorted */
        "| w25-cap-prctl |", /* Re-aim (w25-cap-prctl): this lane's ledger row admitted sorted */
        "| w25-cap-prctl-rev |", /* Re-aim (rev-w25-cap-prctl): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-cap-prctl |", /* Re-aim (corr-w25-cap-prctl): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-capspace |", /* Re-aim (w25-capspace): this lane's ledger row admitted sorted */
        "| w25-cfg8-fixes |", /* Re-aim (w25-cfg8-fixes): this lane's ledger row admitted sorted */
        "| w25-chroot-pivot |", /* Re-aim (w25-chroot-pivot): this lane's ledger row admitted sorted */
        "| w25-chroot-pivot-rev |", /* Re-aim (rev-w25-chroot-pivot): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-chroot-pivot |", /* Re-aim (corr-w25-chroot-pivot): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-clone3 |", /* Re-aim (w25-clone3): this lane's ledger row admitted sorted */
        "| w25-close-range |", /* Re-aim (w25-close-range): this lane's ledger row admitted sorted */
        "| w25-close-range-rev |", /* Re-aim (rev-w25-close-range): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-close-range |", /* Re-aim (corr-w25-close-range): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-copy-file-range |", /* Re-aim (w25-copy-file-range): this lane's ledger row admitted sorted */
        "| w25-copy-file-range-rev |", /* Re-aim (rev-w25-copy-file-range): review ledger row admitted pair-adjacent */
        "| corr-w25-copy-file-range |", /* Re-aim (corr-w25-copy-file-range): corr ledger row admitted pair-adjacent */
        "| w25-dma-atomicity |", /* Re-aim (w25-dma-atomicity): this lane's ledger row admitted sorted */
        "| w25-dns-resolve |", /* Re-aim (w25-dns-resolve): this lane's ledger row admitted sorted */
        "| w25-dns-resolve-rev |", /* Re-aim (rev-w25-dns-resolve): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-dns-resolve |", /* Re-aim (corr-w25-dns-resolve): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-enum6-fixes |", /* Re-aim (w25-enum6-fixes): this lane's ledger row admitted sorted */
        "| w25-epoll |", /* Re-aim (w25-epoll): this lane's ledger row admitted sorted */
        "| w25-epoll-rev |", /* Re-aim (rev-w25-epoll): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-epoll-pwait2 |", /* Re-aim (w25-epoll-pwait2): this lane's ledger row admitted sorted */
        "| w25-epoll-pwait2-rev |", /* Re-aim (rev-w25-epoll-pwait2): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-epoll-pwait2-corr |", /* Re-aim (corr-w25-epoll-pwait2): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-enosys-frontier |", /* Re-aim (w25-enosys-frontier): this lane's ledger row admitted sorted */
        "| w25-enosys-frontier-rev |", /* Re-aim (rev-w25-enosys-frontier): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-enosys-frontier-corr |", /* Re-aim (corr-w25-enosys-frontier): corr ledger row admitted pair-adjacent to the review row (records-only lane -- no new mod, the rev defect pins are the assertions) */
        "| w25-ept-fixes |", /* Re-aim (w25-ept-fixes): this lane's ledger row admitted sorted */
        "| w25-ept-fixes-rev |", /* Re-aim (rev-w25-ept-fixes): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-ept-fixes |", /* Re-aim (corr-w25-ept-fixes): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-eventfd |", /* Re-aim (w25-eventfd): this lane's ledger row admitted sorted */
        "| w25-eventfd-rev |", /* Re-aim (rev-w25-eventfd): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-exit-freeze |", /* Re-aim (w25-exit-freeze): this lane's ledger row admitted sorted */
        "| w25-exit-freeze-rev |", /* Re-aim (rev-w25-exit-freeze): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-exit4713-wedge |", /* Re-aim (w25-exit4713-wedge): this lane's ledger row admitted sorted */
        "| w25-faccessat2 |", /* Re-aim (w25-faccessat2): this lane's ledger row admitted sorted */
        "| w25-faccessat2-rev |", /* Re-aim (rev-w25-faccessat2): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-faccessat2 |", /* Re-aim (corr-w25-faccessat2): corr ledger row admitted pair-adjacent to the review row */
        "| w25-fadvise |", /* Re-aim (w25-fadvise): this lane's ledger row admitted sorted (pair-adjacent seat superseded; reseated by integrator) */
        "| w25-fadvise-rev |", /* Re-aim (rev-w25-fadvise): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-fadvise |", /* Re-aim (corr-w25-fadvise): corr ledger row admitted pair-adjacent to the review row */
        "| w25-fanotify |", /* Re-aim (w25-fanotify): this lane's ledger row admitted sorted */
        "| w25-fanotify-rev |", /* Re-aim (rev-w25-fanotify): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-fchmodat2 |", /* Re-aim (w25-fchmodat2): this lane's ledger row admitted sorted */
        "| w25-fchmodat2-rev |", /* Re-aim (rev-w25-fchmodat2): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-fchmodat2 |", /* Re-aim (corr-w25-fchmodat2): corr ledger row admitted pair-adjacent to the review row */
        "| w25-fcntl-lock |",  /* Re-aim (w25-fcntl-lock): this lane's ledger row admitted sorted */
        "| w25-fcntl-lock-rev |", /* Re-aim (rev-w25-fcntl-lock): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-file-mmap |", /* Re-aim (w25-file-mmap): this lane's ledger row admitted sorted */
        "| w25-file-mmap-rev |", /* Re-aim (rev-w25-file-mmap): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-fd-notify |", /* Re-aim (w25-fd-notify): this lane's ledger row admitted sorted */
        "| w25-fd-notify-rev |", /* Re-aim (rev-w25-fd-notify): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-fifo-pipe |", /* Re-aim (w25-fifo-pipe): this lane's ledger row admitted sorted */
        "| w25-fifo-pipe-rev |", /* Re-aim (rev-w25-fifo-pipe): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-fileio-persist |", /* Re-aim (w25-fileio-persist): this lane's ledger row admitted sorted */
        "| w25-fileio-persist-rev |", /* Re-aim (rev-w25-fileio-persist): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-fix-acpi-firmware |", /* Re-aim (w25-fix-acpi-firmware): this lane's ledger row admitted sorted */
        "| rev-w25-fix-acpi-firmware |", /* Re-aim (rev-w25-fix-acpi-firmware): review ledger row admitted (pair-adjacent to the impl row) */
        "| corr-w25-acfix-rev |", /* Re-aim (corr-w25-acfix-rev): corr ledger row admitted pair-adjacent to the review row */
        "| w25-fix-capspace-rev |", /* Re-aim (rev-w25-fix-capspace): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-fix-capspace-rev |", /* Re-aim (corr-w25-fix-capspace-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-fix-component-parser |", /* Re-aim (w25-fix-component-parser): this lane's ledger row admitted sorted */
        "| w25-fix-component-parser-rev |", /* Re-aim (rev-w25-fix-component-parser): this lane's ledger row admitted pair-adjacent */
        "| w25-fix-ipc-signal-wake |", /* Re-aim (w25-fix-ipc-signal-wake): this lane's ledger row admitted sorted */
        "| w25-fix-tlb-liveness |", /* Re-aim (w25-fix-tlb-liveness): this lane's ledger row admitted sorted */
        "| w25-fix-tlb-liveness-rev |", /* Re-aim (rev-w25-fix-tlb-liveness): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-fix-tlb-rev |", /* Re-aim (corr-w25-fix-tlb-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-fix-untyped-retype |", /* Re-aim (w25-fix-untyped-retype): this lane's ledger row admitted sorted */

        "| w25-fix-pci-config |", /* Re-aim (w25-fix-pci-config): this lane's ledger row admitted sorted */
        "| w25-fix-vmexit-dispatch |", /* Re-aim (w25-fix-vmexit-dispatch): this lane's ledger row admitted sorted */
        "| w25-fix-vspace-ucv-rev |", /* Re-aim (rev-w25-fix-vspace-ucv): review ledger row admitted sorted */
        "| corr-w25-fix-vspace-ucv |", /* Re-aim (corr-w25-fix-vspace-ucv): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-corr-vu-rev |", /* Re-aim (rev-w25-corr-vu): corr-review ledger row admitted (pair-adjacent to the corr row) */
        "| corr-w25-corr-vu |", /* Re-aim (corr-w25-corr-vu): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-fork-exec |", /* Re-aim (w25-fork-exec): this lane's ledger row admitted sorted */
        "| w25-fork-exec-rev |", /* Re-aim (rev-w25-fork-exec): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-fspick |", /* Re-aim (w25-fspick): this lane's ledger row admitted sorted */
        "| w25-fspick-rev |", /* Re-aim (rev-w25-fspick): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-fspick-corr |", /* Re-aim (corr-w25-fspick): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-fsync-dir |", /* Re-aim (w25-fsync-dir): this lane's ledger row admitted sorted */
        "| w25-fsync-dir-rev |", /* Re-aim (rev-w25-fsync-dir): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-fsync-dir |", /* Re-aim (corr-w25-fsync-dir): corr ledger row admitted pair-adjacent to the review row */
        "| w25-futex |", /* Re-aim (w25-futex): this lane's ledger row admitted sorted */
        "| w25-futex-rev |", /* Re-aim (rev-w25-futex): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-futex |", /* Re-aim (corr-w25-futex): corr ledger row admitted pair-adjacent to the review row */
        "| w25-futex-waitv |", /* Re-aim (w25-futex-waitv): this lane's ledger row admitted sorted */
        "| w25-futex-waitv-rev |", /* Re-aim (rev-w25-futex-waitv): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-futex-waitv |", /* Re-aim (corr-w25-futex-waitv): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-getrandom |", /* Re-aim (w25-getrandom): this lane's ledger row admitted sorted */
        "| w25-getrandom-rev |", /* Re-aim (rev-w25-getrandom): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-getrandom |", /* Re-aim (corr-w25-getrandom): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-guest-shell |", /* Re-aim (w25-guest-shell): this lane's ledger row admitted sorted */
        "| w25-guest-shell-rev |", /* Re-aim (rev-w25-guest-shell): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-handle-at |", /* Re-aim (w25-handle-at): this lane's ledger row admitted sorted */
        "| w25-heal-ambient20 |", /* Re-aim (w25-heal-ambient20): this lane's ledger row admitted sorted */
        "| w25-heal-ambient20-rev |", /* Re-aim (rev-w25-heal-ambient20): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-heal-ambient20-rev |", /* Re-aim (corr-w25-heal-ambient20-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-heal-derived |", /* Re-aim (w25-heal-derived): this lane's ledger row admitted sorted */
        "| w25-handle-at-rev |", /* Re-aim (rev-w25-handle-at): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-handle-at |", /* Re-aim (corr-w25-handle-at): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-heal-mechanical |", /* Re-aim (w25-heal-mechanical): this lane's ledger row admitted sorted */
        "| w25-inj-fixes |", /* Re-aim (w25-inj-fixes): this lane's ledger row admitted sorted */
        "| w25-inotify |", /* Re-aim (w25-inotify): this lane's ledger row admitted sorted */
        "| w25-inotify-rev |", /* Re-aim (rev-w25-inotify): review ledger row admitted sorted */
        "| w25-integrator-union-rev |", /* Re-aim (rev-integrator-union): review ledger row admitted sorted */
        "| w25-integrator-union-corr |", /* Re-aim (corr-integrator-union): corr ledger row admitted sorted, pair-adjacent to the review row; F-UNION-REV-4 repack note -- this lane's heal reseated the broken impl->rev->corr triads (w25-bpf/itimer/perf-event/sched/sendfile/signalfd/futex) adjacent + dedup'd the duplicate `| w25-signalfd |` impl row; zero row loss otherwise */
        "| w25-intx-latemask-records |", /* Re-aim (w25-intx-latemask-records): this lane's ledger row admitted sorted */
        "| w25-io-uring |", /* Re-aim (w25-io-uring): this lane's ledger row admitted sorted */
        "| w25-io-uring-rev |", /* Re-aim (rev-w25-io-uring): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-io-uring |", /* Re-aim (corr-w25-io-uring): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-iommu2-fixes |", /* Re-aim (w25-iommu2-fixes): this lane's ledger row admitted sorted */
        "| w25-ipc-signal-gen |", /* Re-aim (w25-ipc-signal-gen): this lane's ledger row admitted sorted */
        "| w25-ipv6 |", /* Re-aim (w25-ipv6): this lane's ledger row admitted sorted */
        "| w25-ipv6-rev |", /* Re-aim (rev-w25-ipv6): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-ipv6 |", /* Re-aim (corr-w25-ipv6): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-irq-delivery-fixes |", /* Re-aim (w25-irq-delivery-fixes): this lane's ledger row admitted sorted */
        "| w25-itimer |", /* Re-aim (w25-itimer): this lane's ledger row admitted sorted */
        "| w25-itimer-rev |", /* Re-aim (rev-w25-itimer): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-itimer-corr |", /* Re-aim (corr-w25-itimer): corr ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-kcmp |", /* Re-aim (w25-kcmp): this lane's ledger row admitted sorted */
        "| w25-kcmp-rev |", /* Re-aim (rev-w25-kcmp): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-kcmp |", /* Re-aim (corr-w25-kcmp): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-keyctl |", /* Re-aim (w25-keyctl): this lane's ledger row admitted sorted */
        "| w25-keyctl-rev |", /* Re-aim (rev-w25-keyctl): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-keyctl |", /* Re-aim (corr-w25-keyctl): corr ledger row admitted (pair-adjacent to the review row) */
        "| w25-landlock |", /* Re-aim (w25-landlock): this lane's ledger row admitted sorted */
        "| w25-landlock-rev |", /* Re-aim (rev-w25-landlock): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-landlock |", /* Re-aim (corr-w25-landlock): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-loader |", /* Re-aim (fix-w25-loader): this lane's ledger row admitted sorted */
        "| w25-loader-harden |", /* Re-aim (w25-loader-harden): this lane's ledger row admitted sorted */
        "| w25-loader-rev |", /* Re-aim (rev-w25-fix-loader): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-loader-spawn |", /* Re-aim (fix-w25-loader-spawn): this lane's ledger row admitted sorted */
        "| w25-loader-spawn-rev |", /* Re-aim (rev-w25-fix-loader-spawn): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-lsr-doccell |", /* Re-aim (corr-w25-lsr-doccell): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| rev-corr-lsr-doccell |", /* Re-aim (rev-corr-lsr-doccell): corr-review ledger row admitted pair-adjacent to the corr row */
        "| corr-w25-lsr-rev1 |", /* Re-aim (corr-w25-lsr-rev1): corr ledger row admitted pair-adjacent to the lsr-doccell pair */
        "| rev-corr-lsr-rev1 |", /* Re-aim (rev-corr-lsr-rev1): rev-corr ledger row admitted pair-adjacent */
        "| w25-madvise |", /* Re-aim (w25-madvise): this lane's ledger row admitted sorted */
        /* Re-aim (corr-w25-madvise): pair moved to sorted position (F-W25MAD-REV-3) */
        "| w25-madvise-rev |", /* Re-aim (rev-w25-madvise): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-madvise |", /* Re-aim (corr-w25-madvise): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-map-shadow-stack |", /* Re-aim (w25-map-shadow-stack): this lane's ledger row admitted sorted */
        "| w25-map-shadow-stack-rev |", /* Re-aim (rev-w25-map-shadow-stack): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-map-shadow-stack |", /* Re-aim (corr-w25-map-shadow-stack): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-membarrier |", /* Re-aim (w25-membarrier): this lane's ledger row admitted sorted */
        "| w25-membarrier-rev |", /* Re-aim (rev-w25-membarrier): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-membarrier |", /* Re-aim (corr-w25-membarrier): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-memfd-seal |", /* Re-aim (w25-memfd-seal): this lane's ledger row admitted sorted */
        "| w25-memfd-seal-rev |", /* Re-aim (rev-w25-memfd-seal): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-memfd-seal |", /* Re-aim (corr-w25-memfd-seal): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-memfd-secret |", /* impl row (F-2 re-seat) */
        "| w25-memfd-secret-rev |", /* review row (F-2 re-seat) */
        "| corr-w25-memfd-secret |", /* Re-aim (corr-w25-memfd-secret): corr ledger row admitted pair-adjacent to the review row */
        "| w25-mempolicy |", /* Re-aim (corr-w25-mempolicy): impl row re-seated OUT of the memfd-seal impl->rev->corr trio (F-W25MP-REV-3) -- the mempolicy family's own impl->rev->corr block opens here */
        "| w25-mempolicy-rev |", /* Re-aim (rev-w25-mempolicy): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-mempolicy |", /* Re-aim (corr-w25-mempolicy): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-mempolicy-home |", /* Re-aim (w25-mempolicy-home): this lane's ledger row admitted sorted */
        "| w25-mempolicy-home-rev |", /* Re-aim (rev-w25-mempolicy-home): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-mempolicy-home-corr |", /* Re-aim (corr-w25-mempolicy-home): corr ledger row admitted pair-adjacent to the review row */
        "| w25-mincore |", /* Re-aim (w25-mincore): this lane's ledger row admitted sorted */
        "| w25-mincore-rev |", /* Re-aim (rev-w25-mincore): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-mmap-fault |", /* Re-aim (w25-mmap-fault): this lane's ledger row admitted sorted */
        "| w25-mmap-fault-rev |", /* Re-aim (rev-w25-mmap-fault): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-mount-api |", /* Re-aim (w25-mount-api): this lane's ledger row admitted sorted */
        "| w25-mount-api-rev |", /* Re-aim (rev-w25-mount-api): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-mount-api |", /* Re-aim (corr-w25-mount-api): corr ledger row admitted sorted (pair-adjacent to the rev row) */
        "| w25-mount-fs |", /* Re-aim (w25-mount-fs): this lane's ledger row admitted sorted */
        "| w25-mount-fs-rev |", /* Re-aim (rev-w25-mount-fs): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-mount-setattr |", /* Re-aim (w25-mount-setattr): this lane's ledger row admitted sorted */
        "| w25-mount-setattr-rev |", /* Re-aim (rev-w25-mount-setattr): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-mount-setattr |", /* Re-aim (corr-w25-mount-setattr): corr ledger row admitted sorted (pair-adjacent to the rev row) */
        "| w25-mremap |", /* Re-aim (w25-mremap): this lane's ledger row admitted sorted -- stale pair-adjacent copies of w25-madvise/w25-fadvise/w25-fadvise-rev deduplicated from this block by integrator at the rev-w25-fadvise union (F-W25FA-REV-3 class); sorted seats at the fadvise/madvise slots */
        "| w25-mremap-rev |", /* Re-aim (rev-w25-mremap): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-mremap |", /* Re-aim (corr-w25-mremap): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-netlink-route |", /* Re-aim (w25-netlink-route): this lane's ledger row admitted sorted */
        "| w25-netlink-route-rev |", /* Re-aim (rev-w25-netlink-route): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-netlink-route |", /* Re-aim (corr-w25-netlink-route): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-openat2 |", /* Re-aim (w25-openat2): this lane's ledger row admitted sorted */
        "| w25-openat2-rev |", /* Re-aim (rev-w25-openat2): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-pci-config |", /* Re-aim (w25-audit-pci-config): this lane's ledger row admitted sorted */
        "| w25-pci-config-rev |", /* Re-aim (rev-w25-fix-pci-config): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-physdeny-swallow |", /* Re-aim (corr-w25-physdeny-swallow): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-perf-event |", /* Re-aim (w25-perf-event): this lane's ledger row admitted sorted */
        "| w25-perf-event-rev |", /* Re-aim (rev-w25-perf-event): review ledger row admitted pair-adjacent to the impl row */
        "| w25-perf-event-corr |", /* Re-aim (corr-w25-perf-event): corr ledger row admitted pair-adjacent to the impl row */
        "| w25-pidfd |", /* Re-aim (w25-pidfd): this lane's ledger row admitted sorted */
        "| w25-pidfd-corr |", /* Re-aim (corr-w25-pidfd): corr ledger row admitted pair-adjacent to the impl row */
        "| w25-pkeys |", /* Re-aim (w25-pkeys): this lane's ledger row admitted sorted */
        "| w25-pkeys-rev |", /* Re-aim (rev-w25-pkeys): review ledger row admitted pair-adjacent to the impl row */
        "| corr-w25-pkeys |", /* Re-aim (corr-w25-pkeys): corr ledger row admitted pair-adjacent to the impl/rev rows */
        "| w25-pmm-cdt |", /* Re-aim (fix-w25-pmm-cdt): this lane's ledger row admitted sorted */
        "| rev-fix-pmm-cdt |", /* Re-aim (rev-fix-pmm-cdt): review ledger row admitted (pair-adjacent to the impl row) */
        "| corr-fix-pmm-cdt-rev |", /* Re-aim (corr-w25-fix-pmm-cdt-rev): corr ledger row admitted pair-adjacent to the rev row */
        "| rev-corr-pmm-cdt |", /* Re-aim (rev-corr-pmm-cdt): corr-review ledger row admitted pair-adjacent to the corr row */
        "| corr-w25-pmm-freedoc |", /* Re-aim (corr-w25-pmm-freedoc): corr ledger row admitted pair-adjacent to the rev row */
        "| rev-corr-pmm-freedoc |", /* Re-aim (rev-corr-pmm-freedoc): corr-review ledger row admitted pair-adjacent to the corr row */
        "| w25-posix-mq |", /* Re-aim (w25-posix-mq): this lane's ledger row admitted sorted */
        "| w25-posix-mq-rev |", /* Re-aim (rev-w25-posix-mq): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-posix-timer |", /* Re-aim (w25-posix-timer): this lane's ledger row admitted sorted */
        "| w25-posix-timer-rev |", /* Re-aim (rev-w25-posix-timer): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-posix-timer |", /* Re-aim (corr-w25-posix-timer): corr ledger row admitted pair-adjacent to the impl/rev rows */
        "| w25-ppoll |", /* Re-aim (w25-ppoll): this lane's ledger row admitted sorted */
        "| w25-ppoll-rev |", /* Re-aim (rev-w25-ppoll): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-ppoll |", /* Re-aim (corr-w25-ppoll): corr ledger row admitted pair-adjacent to the review row */
        "| w25-process-lifecycle |", /* Re-aim (w25-process-lifecycle): this lane's ledger row admitted sorted */
        "| w25-process-lifecycle-rev |", /* Re-aim (rev-w25-process-lifecycle): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-process-madvise |", /* Re-aim (w25-process-madvise): this lane's ledger row admitted sorted */
        "| w25-process-madvise-rev |", /* Re-aim (rev-w25-process-madvise): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-process-madvise-corr |", /* Re-aim (corr-w25-process-madvise): corr ledger row admitted pair-adjacent to the review row */
        "| w25-process-mrelease |", /* Re-aim (w25-process-mrelease): this lane's ledger row admitted sorted */
        "| w25-process-mrelease-rev |", /* Re-aim (rev-w25-process-mrelease): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-process-mrelease |", /* Re-aim (corr-w25-process-mrelease): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-process-vm |", /* Re-aim (w25-process-vm): this lane's ledger row admitted sorted */
        "| w25-process-vm-rev |", /* Re-aim (rev-w25-process-vm): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-process-vm |", /* Re-aim (corr-w25-process-vm): corr ledger row admitted pair-adjacent to the impl/rev rows */
        "| w25-pthread |", /* Re-aim (w25-pthread): this lane's ledger row admitted sorted */
        "| w25-pthread-rev |", /* Re-aim (rev-w25-pthread): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-ptrace |", /* Re-aim (w25-ptrace): this lane's ledger row admitted sorted */
        "| w25-ptrace-rev |", /* Re-aim (rev-w25-ptrace): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-ptrace |", /* Re-aim (corr-w25-ptrace): corr ledger row admitted pair-adjacent to the impl/rev rows */
        "| w25-quotactl |", /* Re-aim (w25-quotactl): this lane's ledger row admitted sorted */
        "| w25-quotactl-rev |", /* Re-aim (rev-w25-quotactl): review ledger row pair-adjacent */
        "| corr-w25-quotactl |", /* Re-aim (corr-w25-quotactl): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-rlimit-rusage |", /* Re-aim (w25-rlimit-rusage): this lane's ledger row admitted sorted */
        "| w25-rlimit-rusage-rev |", /* Re-aim (rev-w25-rlimit-rusage): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-rlimit-rusage |", /* Re-aim (corr-w25-rlimit-rusage): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-rseq |", /* Re-aim (w25-rseq): this lane's ledger row admitted sorted */
        "| w25-rseq-rev |", /* Re-aim (rev-w25-rseq): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-rseq |", /* Re-aim (corr-w25-rseq): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-restart-syscall |", /* Re-aim (w25-restart-syscall): this lane's ledger row admitted sorted */
        "| w25-restart-syscall-rev |", /* Re-aim (rev-w25-restart-syscall): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-restart-syscall |", /* Re-aim (corr-w25-restart-syscall): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-rtc-wallclock |", /* Re-aim (w25-rtc-wallclock): this lane's ledger row admitted sorted */
        "| w25-rtc-wallclock-rev |", /* Re-aim (rev-w25-rtc-wallclock): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-sched |", /* Re-aim (w25-sched): this lane's ledger row admitted sorted */ /* Re-aim (corr-w25-sched): F-W25SD-REV-2 -- seat re-sorted from admission order (was after seccomp) */
        "| w25-sched-rev |", /* Re-aim (rev-w25-sched): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-sched |", /* Re-aim (corr-w25-sched): corr ledger row admitted sorted */
        "| w25-sched-affinity |", /* Re-aim (w25-sched-affinity): this lane's ledger row admitted sorted (family-adjacent to the w25-sched seat) */
        "| w25-sched-attr |", /* Re-aim (w25-sched-attr): this lane's ledger row admitted sorted (family-adjacent to the w25-sched seat, after sched-affinity) */
        "| w25-sched-attr-rev |", /* Re-aim (rev-w25-sched-attr): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-sched-attr |", /* Re-aim (corr-w25-sched-attr): corr ledger row admitted sorted (pair-adjacent to the review row) */
        "| w25-sched-idle |", /* Re-aim (w25-sched-idle): this lane's ledger row admitted sorted */
        "| w25-sched-smp |", /* Re-aim (fix-w25-sched-smp): this lane's ledger row admitted sorted */
        "| w25-scm-rights |", /* Re-aim (w25-scm-rights): this lane's ledger row admitted sorted */
        "| w25-scm-rights-rev |", /* Re-aim (rev-w25-scm-rights): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-scm-rights |", /* Re-aim (corr-w25-scm-rights): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-seccomp |", /* Re-aim (w25-seccomp): this lane's ledger row admitted sorted */
        "| w25-seccomp-rev |", /* Re-aim (rev-w25-seccomp): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-seccomp |", /* Re-aim (corr-w25-seccomp): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-sendfile |", /* Re-aim (w25-sendfile): this lane's ledger row admitted sorted */
        "| w25-sendfile-rev |", /* Re-aim (rev-w25-sendfile): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-sendfile-corr |", /* Re-aim (corr-w25-sendfile): corr ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-signal-delivery |", /* Re-aim (w25-signal-delivery): this lane's ledger row admitted sorted */
        "| w25-signal-delivery-rev |", /* Re-aim (rev-w25-signal-delivery): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-signalfd |", /* Re-aim (w25-signalfd): this lane's ledger row admitted sorted */
        "| w25-signalfd-rev |", /* Re-aim (rev-w25-signalfd): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-signalfd |", /* Re-aim (corr-w25-signalfd): corr ledger row admitted sorted */
        "| w25-splice |", /* Re-aim (w25-splice): this lane's ledger row admitted sorted */
        "| w25-splice-rev |", /* Re-aim (rev-w25-splice): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-statfs |", /* Re-aim (w25-statfs): this lane's ledger row admitted sorted */
        "| w25-statfs-rev |", /* Re-aim (rev-w25-statfs): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-statfs |", /* Re-aim (corr-w25-statfs): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-statx |", /* Re-aim (w25-statx): this lane's ledger row admitted sorted */
        "| w25-statx-rev |", /* Re-aim (rev-w25-statx): review lane's ledger row admitted pair-adjacent its impl row */
        "| corr-w25-statx |", /* Re-aim (corr-w25-statx): corr ledger row admitted pair-adjacent to the review row */
        "| w25-syncfs |", /* Re-aim (w25-syncfs): this lane's ledger row admitted sorted */
        "| w25-syncfs-rev |", /* Re-aim (rev-w25-syncfs): review lane's ledger row admitted pair-adjacent its impl row */
        "| corr-w25-syncfs |", /* Re-aim (corr-w25-syncfs): corr ledger row admitted pair-adjacent to the rev row */
        "| w25-sys2-atomicity |", /* Re-aim (w25-sys2-atomicity): this lane's ledger row admitted sorted */
        "| w25-sys2-vspace |", /* Re-aim (w25-sys2-vspace): this lane's ledger row admitted sorted */
        "| w25-syslog-kmsg |", /* Re-aim (w25-syslog-kmsg): this lane's ledger row admitted sorted */
        "| w25-syslog-kmsg-rev |", /* Re-aim (rev-w25-syslog-kmsg): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-sysv-msq |", /* Re-aim (w25-sysv-msq): this lane's ledger row admitted sorted */
        "| w25-sysv-msq-rev |", /* Re-aim (rev-w25-sysv-msq): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-sysv-msq |", /* Re-aim (corr-w25-sysv-msq): corr ledger row admitted pair-adjacent to the impl/rev rows */
        "| w25-sysv-sem |",      /* Re-aim (w25-sysv-sem): this lane's ledger row admitted sorted */
        "| w25-sysv-sem-rev |", /* Re-aim (rev-w25-sysv-sem): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-sysv-shm |",     /* Re-aim (w25-sysv-shm): this lane's ledger row admitted sorted */
        "| w25-sysv-shm-rev |", /* Re-aim (rev-w25-sysv-shm): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-tcp-bulk |",     /* Re-aim (w25-tcp-bulk): this lane's ledger row admitted sorted */
        "| w25-tcp-bulk-rev |", /* Re-aim (rev-w25-tcp-bulk): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-tcp-listen |", /* Re-aim (w25-tcp-listen): this lane's ledger row admitted sorted */
        "| w25-tcp-listen-rev |", /* Re-aim (rev-w25-tcp-listen): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-timerfd |",        /* Re-aim (w25-timerfd): this lane's ledger row admitted sorted */
        "| corr-w25-timerfd |", /* Re-aim (corr-w25-timerfd): corr ledger row admitted (pair-adjacent to the impl row; the findings-only review carries no rev row) */
        "| w25-tmr6-fixes |", /* Re-aim (w25-tmr6-fixes): this lane's ledger row admitted sorted */
        "| w25-ucv-aliasing |", /* Re-aim (fix-w25-ucv-aliasing): this lane's ledger row admitted sorted */
        "| w25-udp-datagram |", /* Re-aim (w25-udp-datagram): this lane's ledger row admitted sorted */
        "| w25-udp-datagram-rev |", /* Re-aim (rev-w25-udp-datagram): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-unix-socket |", /* Re-aim (w25-unix-socket): this lane's ledger row admitted sorted */
        "| w25-unix-socket-rev |", /* Re-aim (rev-w25-unix-socket): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-unshare |", /* Re-aim (w25-unshare): this lane's ledger row admitted sorted */
        "| w25-unshare-rev |", /* Re-aim (rev-w25-unshare): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-unshare |", /* Re-aim (corr-w25-unshare): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-untyped-retype |", /* Re-aim (w25-audit-untyped-retype): this lane's ledger row admitted sorted */
        "| w25-userfaultfd |", /* Re-aim (w25-userfaultfd): this lane's ledger row admitted sorted */
        "| w25-userfaultfd-rev |", /* Re-aim (rev-w25-userfaultfd): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-userfaultfd |", /* Re-aim (corr-w25-userfaultfd): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-v03-virtio-enable |", /* Re-aim (w25-v03-virtio-enable): this lane's ledger row admitted sorted */
        "| w25-vcpu-inject |", /* Re-aim (w25-vcpu-inject): this lane's ledger row admitted sorted */
        "| w25-vcpu-inject-rev |", /* Re-aim (rev-w25-vcpu-inject): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| w25-vfs-links |", /* Re-aim (w25-vfs-links): this lane's ledger row admitted sorted */
        "| w25-vfs-links-rev |", /* Re-aim (rev-w25-vfs-links): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-vfs-links |", /* Re-aim (corr-w25-vfs-links): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-vfs-mock |", /* Re-aim (w25-vfs-mock): this lane's ledger row admitted sorted */
        "| w25-virtio-dev |", /* Re-aim (w25-virtio-dev): this lane's ledger row admitted sorted */
        "| w25-virtio-dev-rev |", /* Re-aim (rev-w25-virtio-dev): this lane's ledger row admitted sorted */
        "| corr-w25-virtio-dev-rev |", /* Re-aim (corr-w25-virtio-dev-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-vmm-atomicity |", /* Re-aim (w25-vmm-atomicity): this lane's ledger row admitted sorted */
        "| w25-vmm-destroy |", /* Re-aim (w25-vmm-destroy): this lane's ledger row admitted sorted */
        "| w25-vspace-memory |", /* Re-aim (fix-w25-vspace-memory): this lane's ledger row admitted sorted */
        "| rev-w25-fix-vspace-memory |", /* Re-aim (rev-w25-fix-vspace-memory): review ledger row admitted (pair-adjacent to the impl row) */
        "| corr-w25-fix-vspace-memory-rev |", /* Re-aim (corr-w25-fix-vspace-memory-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| w25-vmx-ept |",       /* Re-aim (w25-vmx-ept): this lane's ledger row admitted sorted */
        "| w25-vmx-worldswitch |", /* Re-aim (fix-w25-vmx-worldswitch): this lane's ledger row admitted sorted */
        "| rev-w25-fix-vmx-worldswitch |", /* Re-aim (rev-w25-fix-vmx-worldswitch): review ledger row admitted (pair-adjacent to the impl row) */
        "| corr-w25-fix-vmx-worldswitch-rev |", /* Re-aim (corr-w25-fix-vmx-worldswitch-rev): corr ledger row admitted (pair-adjacent to the rev row) */
        "| rev-corr-vmx-ws |", /* Re-aim (rev-corr-vmx-ws): rev-of-corr ledger row admitted (pair-adjacent to the corr row) */
        "| w25-xattr |",         /* Re-aim (w25-xattr): this lane's ledger row admitted sorted */
        "| w25-xattr-rev |", /* Re-aim (rev-w25-xattr): review ledger row admitted sorted (pair-adjacent to the impl row) */
        "| corr-w25-xattr |", /* Re-aim (corr-w25-xattr): corr ledger row admitted (pair-adjacent to the rev row) */

        "| w3-sharedframe-2mib |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w3-sharedframe-2mib): lane ledger row admitted sorted */
        "| w3-sharedframe-dma-bind |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w3-sharedframe-dma-bind): this lane's ledger row admitted sorted */
        "| w3-sharedframe-protect |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* this lane's ledger row admitted sorted */
        "| w3-linux-guest-r2 |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* this lane's ledger row admitted sorted */
        "| w4-bzimage-consumer |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w4-bzimage-consumer): lane ledger row admitted sorted */
        "| w4-scheduler-mutex-leak |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* this lane's ledger row admitted sorted */
        "| w4-sharedframe-1gib |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w4-sharedframe-1gib): lane ledger row admitted sorted */
        "| w4-vcpu-sregs-live-write |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* this lane's ledger row admitted sorted */
        "| w5-sharedframe-nested |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w5-sharedframe-nested): lane ledger row admitted sorted */
        "| w5-sharedframe-rights-narrowing |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w5-sharedframe-rights-narrowing): lane ledger row admitted sorted */
        "| w5-sharedframe-uc-iomem |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w5-sharedframe-uc-iomem): this lane's ledger row admitted sorted */
        "| w5-sharedframe-protect-leaf |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w5-sharedframe-protect-leaf): this lane's ledger row admitted sorted */
        "| w5-sharedframe-nested |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w5-sharedframe-nested): lane ledger row admitted sorted */
        "| w6-dma-bind-perms |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w6-dma-bind-perms): lane ledger row admitted sorted */
        "| w6-gmem-large-map |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w6-gmem-large-map): lane ledger row admitted sorted */
        "| w6-sf-dma-program |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w6-sf-dma-program): this lane's ledger row admitted sorted */
        "| w7-iommu-multi-device |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w7-iommu-multi-device): lane ledger row admitted sorted */
        "| w7-sf-dma-unbind |", /* Re-aim (merge-corr-w8-dma-bind-widen): theirs-only ROWS admit restored */
        /* Re-aim (w7-sf-dma-unbind): this lane's ledger row admitted sorted */
        "| w7-linux-guest-init |", /* Re-aim (merge-corr-w8-dma-bind-widen): w7-linux-guest-init impl admit restored */
        "| w8-dma-bind-widen |",   /* Re-aim (w8-dma-bind-widen): lane ledger row admitted sorted */
        "| w8-sparse-init-null |", /* Re-aim (w8-sparse-init-null): this lane's ledger row admitted sorted */
        "| w9-iommu-nested-shadow |", /* Re-aim (w9-iommu-nested-shadow): lane ledger row admitted sorted */
        "| w9-native-halt-console |", /* Re-aim (w9-native-halt-console): this lane's ledger row admitted sorted */
        "| wave-4-rev |",
        "| wave-a-c1 |", /* Re-aim (wave-a-c1): this lane's row admitted sorted */
        "| wave-a-c2 |", /* Re-aim (wave-a-c2): this lane's row admitted sorted */
        "| wave-a-c3 |", /* Re-aim (wave-a-c3): this lane's row admitted sorted */
        "| wave-a-c4 |", /* Re-aim (wave-a-c4): this lane's row admitted sorted */
        "| wave-a-c5 |", /* Re-aim (wave-a-c5): this lane's row admitted sorted */
        "| wave-a-c6 |", /* Re-aim (wave-a-c6): this lane's row admitted sorted */
        "| wave4-corr-rev-1 |", /* Re-aim (wave4-corr-rev1): successor admits */
        "| wave4-r2-corr |", /* Re-aim (wave4-r2-corr): successor admits */
        "| wave4-r2-rev-1 |", /* Re-aim (wave4-r2-rev-1): successor admits */
    ];
    let l = label.trim();
    // `concat!` keeps this file free of the declaration prefix as a
    // source substring so rfind-based last-mod pins are not poisoned.
    const P: &str = concat!("pub", " mod ");
    if let Some(rest) = l.strip_prefix(P) {
        // Trailing `//` / `/* */` markers ride on admitted decls — cut at `;`.
        let n = rest.split(';').next().unwrap_or("");
        return MODS.contains(&n.trim());
    }
    ROWS.iter().any(|r| l.starts_with(r))
}

#[path = "/workspace/scratch/sec01-irq11-implementation/tree/kernel/tests/r01a-host/src/r_w25_intx_latemask_records.rs"]
mod records;
