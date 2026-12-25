# shellcheck shell=bash
# lib-net-probe.sh -- the `--net` legs of check-boot-smoke.sh (sourced only
# when the flag is given). Uses that script's $log_path, $cmd_side, $qpid,
# fd 8 and say().

net_probe_start_host() { # before QEMU: HTTP + UDP echo on loopback
    net_ready="$boot_dir/net-host.env"
    python3 "$script_dir/net-probe-host.py" "$net_ready" >"$boot_dir/net-host.log" 2>&1 &
    net_host_pid=$!
    local i
    for i in $(seq 1 50); do [[ -f "$net_ready" ]] && break; sleep 0.1; done
    [[ -f "$net_ready" ]] || die_harness "net-probe-host.py did not start (see $boot_dir/net-host.log)"
    # shellcheck disable=SC1090
    source "$net_ready"
}

net_probe_stop_host() {
    [[ -z "${net_host_pid:-}" ]] || kill "$net_host_pid" 2>/dev/null || true
    net_host_pid=""
}

# One leg: inject <command>, wait for a line matching <regex> written after
# the injection. The first legs re-ask, since DHCP may still be running.
net_leg() { # <name> <command> <regex>
    local o until text
    o="$(wc -c < "$log_path" | tr -d ' ')"
    printf '%s\n' "$2" >&8
    until=$(( $(date +%s) + ${NET_LEG_TIMEOUT:-90} ))
    while [[ $(date +%s) -lt $until ]]; do
        kill -0 "$qpid" 2>/dev/null || break
        text="$(tail -c +"$((o + 1))" "$log_path" | tr -d '\r')"
        if grep -aqE -- "$3" <<< "$text"; then
            echo "net_leg_$1=PASS [$(grep -aE -- "$3" <<< "$text" | head -1)]" >> "$cmd_side"
            say "net: $1 -> $(grep -aE -- "$3" <<< "$text" | head -1)"
            # Let the shell report the exit before the next command.
            local settle=$(( $(date +%s) + 30 ))
            while [[ $(date +%s) -lt $settle ]]; do
                tail -c +"$((o + 1))" "$log_path" | grep -aqE 'wait pid=[0-9]+ ' && break
                sleep 1
            done
            net_exit="$(tail -c +"$((o + 1))" "$log_path" | grep -aoE 'wait pid=[0-9]+ exited code=[0-9]+' | tail -1 | grep -oE '[0-9]+$' || true)"
            return 0
        fi
        sleep 1
    done
    echo "net_leg_$1=FAIL" >> "$cmd_side"
    say "net-probe FAIL at $1"
    return 1
}

# The shell's foreground wait is bounded (~1 s) and reports `running` for a
# slower program, so the exit code is checked only when it was reported.
net_expect_exit() { # <name> <code>
    [[ -z "$net_exit" || "$net_exit" == "$2" ]] && return 0
    echo "net_leg_$1_exit=FAIL got=[${net_exit}] want=$2" >> "$cmd_side"
    say "net-probe FAIL at $1: exit [${net_exit}], want $2"
    return 1
}

net_probe_run() {
    local h=10.0.2.2
    net_leg netinfo "run netinfo" '^net0: ip=10\.0\.2\.15/24 gateway=10\.0\.2\.2 dns=10\.0\.2\.3' || return 1
    net_leg ping "run ping $h 3" '^ping: sent=3 received=3 lost=0' || return 1
    net_expect_exit ping 0 || return 1
    net_leg udp "run nc $h $net_udp hello-udp" '^nc: reply: echo:hello-udp$' || return 1
    net_expect_exit udp 0 || return 1
    net_leg http "run wget http://$h:$net_http/file" "^wget: ${net_small_sum}\$" || return 1
    net_expect_exit http 0 || return 1
    # The body is shown, with control bytes from the peer neutralised.
    grep -aqE '^VERIDIAN-NET-OK line one' "$log_path" \
        && grep -aqE '^line two \?\?\?\[31m control' "$log_path" \
        || { say "net-probe FAIL at http-body"; return 1; }
    net_leg http-big "run wget http://$h:$net_http/big" "^wget: ${net_big_sum}\$" || return 1
    net_expect_exit http-big 0 || return 1
    net_leg http-404 "run wget http://$h:$net_http/nope" '^wget: HTTP status 404' || return 1
    net_expect_exit http-404 1 || return 1
    net_leg http-short "run wget http://$h:$net_http/short" '^wget: transfer truncated' || return 1
    net_leg tcp-refused "run wget http://$h:$net_closed/" '^wget: connection-refused' || return 1
    net_leg bad-url "run wget ftp://x/" '^wget: usage: ' || return 1
    # NET_DNS=1: see net-probe-host.py for the resolver setup.
    if [[ "${NET_DNS:-0}" == 1 ]]; then
        net_leg dns "run netinfo host.test" '^host\.test -> 10\.0\.2\.2$' || return 1
        net_leg dns-nxdomain "run ping nope.test" '^ping: nope\.test: name-not-found$' || return 1
        net_leg dns-http "run wget http://host.test:$net_http/file" "^wget: ${net_small_sum}\$" || return 1
    fi
    # Every session above was released: six more fit in a table of four.
    net_leg sessions "run netinfo" '^net0: rx=[0-9]+ tx=[0-9]+ rx-dropped=0 sessions=0' || return 1
    echo "net_probe=PASS" >> "$cmd_side"
    say "net-probe PASS"
}
