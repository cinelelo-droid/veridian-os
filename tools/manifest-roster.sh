#!/usr/bin/env bash
# Shared preflight for composition TCG runners; source this file.
# manifest_roster_read REPO_ROOT CALLER_DIR PATH publishes manifest_path
# and manifest_rows only after successful validation and roster reading.
# Errors print a diagnostic and return 1. No artifact or build work occurs.

_manifest_roster_error() {
    printf '[ERROR] %s\n' "$*" >&2
}

manifest_roster_read() {
    local repo_root="$1" caller_dir="$2" selected_path="$3"
    local manifest_tool="$repo_root/tools/manifest.py"
    local roster_data

    if [[ -z "$selected_path" ]]; then
        _manifest_roster_error "manifest path must not be empty"
        return 1
    fi
    [[ "$selected_path" == /* ]] || selected_path="$caller_dir/$selected_path"
    if ! command -v python3 >/dev/null; then
        _manifest_roster_error "python3 not found"
        return 1
    fi
    if [[ ! -f "$selected_path" ]]; then
        _manifest_roster_error "manifest not found: $selected_path"
        return 1
    fi
    if ! python3 "$manifest_tool" check --manifest "$selected_path" >/dev/null; then
        _manifest_roster_error "invalid composition manifest: $selected_path"
        return 1
    fi
    # Capture status directly: process substitution hides reader failures.
    if ! roster_data="$(python3 "$manifest_tool" members --manifest "$selected_path")"; then
        _manifest_roster_error "cannot read manifest members: $selected_path"
        return 1
    fi
    if [[ -z "$roster_data" ]]; then
        _manifest_roster_error "manifest declared no members: $selected_path"
        return 1
    fi

    local -a rows=()
    local m_name m_kind m_elf m_package m_run m_features m_optional
    while IFS='|' read -r m_name m_kind m_elf m_package m_run m_features m_optional; do
        rows+=("$m_name|$m_kind|$m_elf|$m_package|$m_run|$m_features|$m_optional")
    done <<< "$roster_data"
    manifest_path="$selected_path"
    manifest_rows=("${rows[@]}")
    return 0
}
