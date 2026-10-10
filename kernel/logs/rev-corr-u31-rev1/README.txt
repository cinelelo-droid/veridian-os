rev-corr-u31-rev1 evidence dir -- RECORD-ONLY hostile
re-verification of merge 18501d4b9 (PR #829), verdict
SOUND 0c/0M/0m/3n.

own-pins.log   -- filtered suite tail for r_rev_corr_u31_rev1
               (13 ok / 4 expected-red at records commit:
               3 armed defect_n_u31r1rev_* findings pins +
               window_diff_is_records_only on the PENDING head).
ambient.log    -- paired ambient run: w5sn space.rs-drift reds
               (ambient, pre-dating the window) + census cells of
               the two adjacent pins (armed +1/+1 in-lane drift
               until the next integrator re-aim; defect flips
               stay green via the real literal).
abi-freeze.log -- bash tools/check-abi-freeze.sh exit 0, all 91
               transitions amendment-covered.
fmt.log        -- rustfmt --edition 2021 --check on the pin file:
               clean.
