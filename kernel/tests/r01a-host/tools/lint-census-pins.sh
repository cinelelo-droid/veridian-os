#!/bin/sh
# Ban NEW hardcoded census literals outside pins.rs.
#
# Scans only the ADDED lines of the diff against a base ref, so the
# existing unmigrated sites do not need exemptions. A line that must
# carry a literal on purpose (e.g. a `let (files, loc, ...) =`
# destructuring matched by the census-tuple pattern) is exempted with
# the marker `census-pin-exempt` and a reason.
#
# Usage: sh tools/lint-census-pins.sh [base-ref]
set -eu
base="${1:-origin/alpha/integration}"
bad=0
git diff -U0 "$base" -- kernel/tests/r01a-host/src ':(exclude)*/pins.rs' \
| grep '^+' | grep -v '^+++' | sed 's/^+//' \
| grep -n -E \
    -e 'lines\(\)\.count\(\),?[[:space:]]*[0-9]' \
    -e '\(files,[[:space:]]*(loc|unsafe)' \
    -e '"(unsafe \{|CDT\.lock\(\))"\),?[[:space:]]*[0-9]' \
    -e '"(unsafe \{|CDT\.lock\(\))"\)\.count\(\),?[[:space:]]*[0-9]' \
| grep -v 'census-pin-exempt' \
| grep -v 'crate::pins::' && bad=1 || true
if [ "$bad" = 1 ]; then
    echo "hardcoded census literal: use crate::pins::* (see pins.rs)" >&2
    exit 1
fi
