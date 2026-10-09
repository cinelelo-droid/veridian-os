# HEAL_AMBIENT20_LOG -- w25-heal-ambient20 lane ledger

Mass-heal over the 20 ambient-red rows of the
`## Post-census addendum -- corr-wave-25 merged tip` table in
docs/tracku/AMBIENT_RED.md (wave1/integration tip `0e07b96d4`,
PRs #720/#721/#722 merged): 17 `verbatim-admit-drift`
`corr_scope_*` guards, 1 `merge-base-drift` record, 2
`ledger-count` censuses. Heal convention: each scope guard
re-scoped from the live `merge_base()..HEAD` window to the
lane's FROZEN `BASE..LANE_HEAD` window (LANE_HEAD = the corr
lane's second parent on its integration merge, the audit-mega2
/ itimer `const LANE_HEAD` precedent); the merge-base record
re-anchored to the live tip; the two adjacency censuses
re-derived at merged tip (impl < rev < corr). Every healed pin
carries an inline `healed by w25-heal-ambient20` disclosure.
Zero `deferred:` rows -- every frozen window diffs only the
lane's own bytes (verified per lane: `git diff --name-only
<BASE>..<LANE_HEAD>` shows only the lane's declared record
surfaces).

| row | file | pin | old | live | result |
| --- | --- | --- | --- | --- | --- |
| r_corr_w25_blk_write_path::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_blk_write_path.rs | corr_scope_zero_production_bytes | live `merge_base()..HEAD` window | frozen `46efd095a70a6824376770bd9d1ffaff35e15df8..2f4a508ffd2af145f5cb0b652f06461e95fb629a` | healed-green |
| r_corr_w25_dns_resolve::tests::corr_scope_records_and_declared_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_dns_resolve.rs | corr_scope_records_and_declared_surfaces_only | live `merge_base()..HEAD` window | frozen `9efdc31372982bc14d85f176d41dd55ee3df9894..87dd1950bc642b88686700dcdbe02729568bd335` | healed-green |
| r_corr_w25_eventfd::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_eventfd.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `df79c9ef709b7d63a3b25d5c7d5854f35d649d81..57260240a71f8677a9b078d24e1fcdc23ffd11dc` | healed-green |
| r_corr_w25_exit_freeze::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_exit_freeze.rs | corr_scope_zero_production_bytes | live `merge_base()..HEAD` window | frozen `4743cfa20564382e84d18890abf45ebede62a222..465aa11f24161fa3e9da729345825bf6163e20ef` | healed-green |
| r_corr_w25_fifo_pipe::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_fifo_pipe.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `a75b429b9fee27fb6ef02d03af741abc22c5308f..9e3a1d1eab380b5070be5effcf10f3805de98603` | healed-green |
| r_corr_w25_fileio_persist::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_fileio_persist.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `2382535c6cb426f5d8167a5f66d9908d33e72cb6..50922ec1e8429199357c2428bbc6941ddadda21c` | healed-green |
| r_corr_w25_futex::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_futex.rs | corr_scope_declared_surfaces | live `merge_base()..HEAD` window | frozen `287bcffe583ceb62801842a3d77c44adb29234e4..6c7ff33f84d7ddb64b5efce1c388785f2d19ae9d` | healed-green |
| r_corr_w25_ipv6::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_ipv6.rs | corr_scope_declared_surfaces | live `merge_base()..HEAD` window | frozen `42e2c5aadfa57260f366e205526bfea01904d85e..ef629bd02838bc68f8a3cacdd0f24096c0230d66` | healed-green |
| r_corr_w25_madvise::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_madvise.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `89de722c504ac892f89cac2c49ce47622d8baad9..378c6608b9c6ceab48a1d53060fe625e5958ceee` | healed-green |
| r_corr_w25_pidfd::tests::corr_scope_declared_surfaces | kernel/tests/r01a-host/src/r_corr_w25_pidfd.rs | corr_scope_declared_surfaces | MERGE_BASE `b1cec22c6` live-window check | MERGE_BASE re-anchored `0e07b96d4` (frozen `a4483279b..e11b33b2e` window kept) | healed-green |
| r_corr_w25_rtc_wallclock::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_rtc_wallclock.rs | corr_scope_zero_production_bytes | live `merge_base()..HEAD` window | frozen `c202a613e2c854e058faff8ae6b45e51c9fa9ccb..2ce68da0b1ac46b3433a648ad0f402cdbab43aa2` | healed-green |
| r_corr_w25_sched::tests::corr_scope_zero_production_bytes | kernel/tests/r01a-host/src/r_corr_w25_sched.rs | corr_scope_zero_production_bytes | live `merge_base()..HEAD` window | frozen `e84a710c5c596bca54977a6474a09e254f795f92..935d6f8768acea2b4c9076d9e1ff0af036be9e79` | healed-green |
| r_corr_w25_scm_rights::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_scm_rights.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `91283b8cadddd8fd8d8ff9a7d5a88c8242e01e89..52ea7fe8ae31776f0ebd23859b78fa538236ee63` | healed-green |
| r_corr_w25_signalfd::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_signalfd.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `44f642181678297fa761f69dd4809d86adb38abc..c6f39b683f69b44690f32a98e784a7537cc75982` | healed-green |
| r_corr_w25_splice::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_splice.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `4ce57e000d9276e3bcd5c0ba9fcd33629bceb46a..da7377d07e2e570c80945f77ae331d71ea6f3b63` | healed-green |
| r_corr_w25_sysv_msq::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_sysv_msq.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `36c8ac12e2713296c2d3f2d9f24d9d5a40fa60ae..3f74c3e7788380161e9ce072b0c6c968915feccf` | healed-green |
| r_corr_w25_sysv_shm::tests::corr_scope_record_surfaces_only | kernel/tests/r01a-host/src/r_corr_w25_sysv_shm.rs | corr_scope_record_surfaces_only | live `merge_base()..HEAD` window | frozen `4a61d37da835e6e5254714dda4a0b9e60cce97eb..a14fc8f53e83f1bfed01f42901b4b6f775208f6e` | healed-green |
| r_corr_w25_fix_vspace_ucv::tests::corr_window_identity | kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs | corr_window_identity | BASE_SHA record `1f5e79d42` | BASE_SHA re-anchored `0e07b96d4` (authored `bae339c7d..59ce97049` window kept) | healed-green |
| r_corr_w25_itimer::tests::corr_bookkeeping | kernel/tests/r01a-host/src/r_corr_w25_itimer.rs | corr_bookkeeping | corr row pair-adjacent to impl row (`impl+1`) | impl < rev < corr census at merged tip | healed-green |
| r_corr_w25_sendfile::tests::corr_bookkeeping | kernel/tests/r01a-host/src/r_corr_w25_sendfile.rs | corr_bookkeeping | corr row between impl and rev (`impl+1`, `corr+1==rev`) | impl < rev < corr census at merged tip | healed-green |
