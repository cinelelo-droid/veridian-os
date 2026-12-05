#!/usr/bin/env bash
set -euo pipefail

qemu_version='1:8.2.2+ds-0ubuntu1.18'
ovmf_version='2024.02-2ubuntu0.10'

fail() {
    printf '[setup] ERROR: %s\n' "$*" >&2
    exit 1
}

[[ -r /etc/os-release ]] || fail 'cannot identify the operating system; expected Ubuntu 24.04 Noble'
# shellcheck disable=SC1091
. /etc/os-release
if [[ "${ID:-}" != ubuntu || "${VERSION_ID:-}" != 24.04 || "${VERSION_CODENAME:-}" != noble ]]; then
    fail "unsupported OS: ${PRETTY_NAME:-unknown}; requires Ubuntu 24.04 Noble"
fi

command -v dpkg-query >/dev/null 2>&1 || fail 'dpkg-query is required'
package_status=""
package_version=""
read_package_state() {
    local package="$1"
    local state
    state="$(dpkg-query -W -f='${db:Status-Status} ${Version}' "$package" 2>/dev/null || true)"
    if [[ -n "$state" ]]; then
        read -r package_status package_version <<< "$state"
    else
        package_status="not-installed"
        package_version=""
    fi
}

read_package_state qemu-system-x86
qemu_status="$package_status"
installed_qemu="$package_version"
read_package_state ovmf
ovmf_status="$package_status"
installed_ovmf="$package_version"

if [[ "$qemu_status" == installed && "$installed_qemu" != "$qemu_version" ]]; then
    fail "qemu-system-x86 is installed at $installed_qemu, but this setup requires $qemu_version; refusing to change the existing runtime. Use an environment with the approved pin or resolve the package version explicitly outside this setup."
fi
if [[ "$ovmf_status" == installed && "$installed_ovmf" != "$ovmf_version" ]]; then
    fail "ovmf is installed at $installed_ovmf, but this setup requires $ovmf_version; refusing to change the existing runtime. Use an environment with the approved pin or resolve the package version explicitly outside this setup."
fi

if [[ "$qemu_status" == installed && "$ovmf_status" == installed ]]; then
    printf '[setup] QEMU and OVMF already match the pinned Noble versions\n'
    exit 0
fi

command -v apt-get >/dev/null 2>&1 || fail 'apt-get is required'
if [[ "$EUID" -eq 0 ]]; then
    apt_get=(apt-get)
else
    command -v sudo >/dev/null 2>&1 || fail 'run as root or install sudo to obtain APT privileges'
    apt_get=(sudo -n apt-get)
fi

"${apt_get[@]}" update
"${apt_get[@]}" install -y --no-install-recommends \
    "qemu-system-x86=$qemu_version" \
    "ovmf=$ovmf_version"

read_package_state qemu-system-x86
[[ "$package_status" == installed && "$package_version" == "$qemu_version" ]] || fail "qemu-system-x86 version mismatch: expected installed $qemu_version, found ${package_status:-unknown} ${package_version:-}"
read_package_state ovmf
[[ "$package_status" == installed && "$package_version" == "$ovmf_version" ]] || fail "ovmf version mismatch: expected installed $ovmf_version, found ${package_status:-unknown} ${package_version:-}"
printf '[setup] installed pinned QEMU and OVMF versions\n'
