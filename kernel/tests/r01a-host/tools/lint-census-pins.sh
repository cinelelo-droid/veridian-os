#!/bin/sh
# Ban NEW hardcoded census literals outside pins.rs.
#
# Scans only the ADDED lines of the diff against a base ref, so the
# existing unmigrated sites do not need exemptions. Covered shapes:
#   - `...lines().count(), <N>`             (count first)
#   - `assert_eq!(<N>, ...lines().count())`  (literal first, same line)
#   - `let n = ...lines().count();` followed in the same hunk by
#     `assert_eq!(n, <N>)`                   (count bound to a variable)
#   - `(files, loc ...)` census tuples
#   - `"unsafe {"` / `"CDT.lock()"` occurrence censuses, direct or
#     through `.count()`
# A line that already references `crate::pins::` is considered migrated.
# A line that must keep a literal carries `census-pin-exempt: <reason>`.
#
# Usage: sh tools/lint-census-pins.sh [base-ref]
set -eu
base="${1:-origin/alpha/integration}"
git diff -U0 "$base" -- kernel/tests/r01a-host/src ':(exclude)*/pins.rs' \
| awk '
/^@@/ { delete seen; next }
/^\+/ && !/^\+\+\+/ {
    line = substr($0, 2)
    if (line ~ /census-pin-exempt/ || line ~ /crate::pins::/) next
    if (line ~ /lines\(\)\.count\(\),?[ \t]*[0-9]/ ||
        line ~ /assert_eq!\([ \t]*[0-9][0-9_]*[ \t]*,[^;]*lines\(\)\.count\(\)/ ||
        line ~ /\(files,[ \t]*(loc|unsafe)/ ||
        line ~ /"(unsafe \{|CDT\.lock\(\))"\),?[ \t]*[0-9]/ ||
        line ~ /"(unsafe \{|CDT\.lock\(\))"\)\.count\(\),?[ \t]*[0-9]/) {
        print "census literal: " line
        bad = 1
        next
    }
    if (match(line, /let[ \t]+[A-Za-z0-9_]+[ \t]*=[^;]*lines\(\)\.count\(\)/)) {
        v = substr(line, RSTART, RLENGTH)
        sub(/^let[ \t]+/, "", v)
        sub(/[ \t]*=.*/, "", v)
        seen[v] = 1
        next
    }
    if (match(line, /assert_eq!\([ \t]*[A-Za-z0-9_]+[ \t]*,[ \t]*[0-9]/)) {
        v = substr(line, RSTART, RLENGTH)
        sub(/^assert_eq!\([ \t]*/, "", v)
        sub(/[ \t,].*/, "", v)
        if (v in seen) {
            print "split-line census pin: " line
            bad = 1
        }
    }
}
END { exit bad ? 1 : 0 }'
