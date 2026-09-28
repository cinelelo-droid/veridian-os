#!/usr/bin/env bash
set -euo pipefail

# The pm and D3 death probes were retired when their scratch TCBs
# could not prove cross-root death. There is no current reclaim/sweep
# contract for this evidence lane.
printf '%s\n' 'run-u-corr2-tcg: retired: pm/D3 dead-holder reclaim is not observable or implemented.' >&2
printf '%s\n' 'Use tools/check-echo-readback.sh for the current claimed-COM1 RUNV/STATUS gate.' >&2
exit 2
