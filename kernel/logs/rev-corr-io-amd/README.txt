rev-corr-io-amd evidence index (verbatim gate tails)

r_rev_corr_io_amd.tail.txt            pin suite at records commit (14/16 -- LANE_HEAD pending + armed defect)
r_rev_corr_io_amd.post-freeze.tail.txt pin suite post-freeze (15/16 -- only defect_n_ioamd_rev2 armed red)
r_corr_w25_io_amd.tail.txt            corr lane's own suite re-run (7/9; 2 ambient frozen-literal reds)
r_audit_iommu.tail.txt                audit pin re-run (11/14; 3 ambient: verbatim-amd legs, spine, census)
r_audit_sched.tail.txt                sched audit re-run (ambient drift; sched10/11 green)
r_audit_sched_smp_timer.tail.txt      smp_timer re-run (14/16; ambient census+spine)
check-abi-freeze.tail.txt             ABI freeze gate PASS
rustfmt.tail.txt                      rustfmt --check own pin (empty == clean)
us-ascii.tail.txt                     non-ASCII scan of authored files (empty == clean)
git-status.tail.txt                   lane status at records commit (records-only)
git-diff-stat.tail.txt                lane diff-stat at records commit
