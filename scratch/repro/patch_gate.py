import io

CRLF = chr(13) + chr(10)

def patch(path, old, new, tag):
    s = io.open(path, encoding='utf-8', newline='').read()
    old = old.replace('\n', CRLF)
    new = new.replace('\n', CRLF)
    assert s.count(old) == 1, f'{tag}: count={s.count(old)} in {path}'
    s = s.replace(old, new)
    io.open(path, 'w', encoding='utf-8', newline='').write(s)
    print(tag, 'ok')

# ── 1. tools/build_d1_disk.py: demo.sh entry (index 4, after scratch.bin —
# WRITABLE_MASK 1<<3 is untouched) ──────────────────────────────
old = '''    # D2's fixed-length writable entry occupies exactly one sector.
    ("scratch.bin", (b"VERIDIAN-D2-SCRATCH-INIT " + b"\\x00" * 512)[:512]),
)'''
new = '''    # D2's fixed-length writable entry occupies exactly one sector.
    ("scratch.bin", (b"VERIDIAN-D2-SCRATCH-INIT " + b"\\x00" * 512)[:512]),
    # Lane-01 `sh <name>` fixture: a real script — comment lines skip,
    # echo/ls/run/wait dispatch through the interactive path, the
    # nested `sh demo.sh` hits the depth-1 refusal (continue-on-error),
    # and SCRIPT-DONE proves the tail still ran. The same bytes are
    # staged in initramfs (create-disk.ps1) so `sh demo.sh` behaves
    # identically on vfs-less profiles via the cat-path fallback.
    ("demo.sh", b"# veridian lane-01 demo script\\n"
               b"echo SCRIPT-LINE-1\\n"
               b"ls\\n"
               b"run hello\\n"
               b"wait 0\\n"
               b"sh demo.sh\\n"
               b"# a skipped comment line\\n"
               b"echo SCRIPT-DONE\\n"),
)'''
patch('tools/build_d1_disk.py', old, new, 'd1')

# ── 2. tools/create-disk.ps1: stage demo.sh into initramfs (both lists) ──
old = '''Set-Content -Path "hello.txt" -Value "Hello from the VeridianOS initramfs!`nThis file is served by 'cat' through the spawn service.`n" -NoNewline -Encoding Ascii
# Note: Windows tar might include paths if not careful, so we run it from inside target/
$initramfsEntries = @("llm_agent.elf", "hello.elf", "spawn_exit.elf", "dummy.safetensors", "hello.txt")
if (-not $DisableMultiProcess) {
    $initramfsEntries = @("registry.elf", "llm_agent.elf", "vision_agent.elf", "hello.elf", "spawn_exit.elf", "dummy.safetensors", "hello.txt")
}'''
new = '''Set-Content -Path "hello.txt" -Value "Hello from the VeridianOS initramfs!`nThis file is served by 'cat' through the spawn service.`n" -NoNewline -Encoding Ascii
# Lane-01 `sh <name>` fixture: the same demo script the VRD1FS image
# carries (tools/build_d1_disk.py), staged here so `sh demo.sh` works
# on profiles without a mounted volume too — the spawn-srv read path
# falls back to initramfs when the vfs leg is unreachable.
Set-Content -Path "demo.sh" -Value "# veridian lane-01 demo script`necho SCRIPT-LINE-1`nls`nrun hello`nwait 0`nsh demo.sh`n# a skipped comment line`necho SCRIPT-DONE`n" -NoNewline -Encoding Ascii
# Note: Windows tar might include paths if not careful, so we run it from inside target/
$initramfsEntries = @("llm_agent.elf", "hello.elf", "spawn_exit.elf", "dummy.safetensors", "hello.txt", "demo.sh")
if (-not $DisableMultiProcess) {
    $initramfsEntries = @("registry.elf", "llm_agent.elf", "vision_agent.elf", "hello.elf", "spawn_exit.elf", "dummy.safetensors", "hello.txt", "demo.sh")
}'''
patch('tools/create-disk.ps1', old, new, 'createdisk')

# ── 3. tools/ci-boot-smoke.ps1 ─────────────────────────────────
# 3a. built-in battery: append `sh` steps at the end (after the
#     wait/kill ordering steps). demo.sh is reachable on every profile:
#     VRD1FS when mounted, initramfs fallback when not — the cat lookup.
old = '''                # wait-vs-kill ordering: kill the row-0 hello, then a
                # post-kill `wait 0` returns the KILLED epitaph
                # instantly — 'ended by kill' is a wait verdict too.
                @{ Command = 'kill 0'; Expected = 'kill: task 0 terminated' },
                @{ Command = 'wait 0'; Expected = 'wait: task 0 killed' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' }
            )'''
new = '''                # wait-vs-kill ordering: kill the row-0 hello, then a
                # post-kill `wait 0` returns the KILLED epitaph
                # instantly — 'ended by kill' is a wait verdict too.
                @{ Command = 'kill 0'; Expected = 'kill: task 0 terminated' },
                @{ Command = 'wait 0'; Expected = 'wait: task 0 killed' },
                @{ Command = 'tasks'; Expected = 'run-spawned tasks' },
                # Lane-01 `sh <name>`: run a script file's lines
                # through THIS dispatcher. demo.sh ships in initramfs
                # AND on the VRD1FS image — the same VFS_READ lookup
                # 'cat' uses serves either. The file carries comments
                # (skipped), echo/ls/run/wait (dispatched verbatim),
                # and a nested `sh demo.sh` that hits the depth-1
                # refusal — SCRIPT-DONE still prints because a line's
                # error never aborts the rest.
                @{ Command = 'sh demo.sh'; Expected = 'SCRIPT-DONE' },
                @{ Command = 'help sh'; Expected = 'usage: sh <name>' },
                @{ Command = 'sh nosuch.sh'; Expected = 'not found' },
                @{ Command = 'sh'; Expected = 'usage: sh' }
            )'''
patch('tools/ci-boot-smoke.ps1', old, new, 'battery')

# 3b. storage-d2-shell row steps: echo-author a one-line script on the
#     mounted volume, run it, read it back — the write->sh->cat chain.
old = '''            'mkdir sub=>no directories',
            'rmdir sub=>no directories',
            'rm ci3.txt=>removed',
            'rm ci.txt=>removed',
            'lsinit=>initramfs contents ('
        )'''
new = '''            'mkdir sub=>no directories',
            'rmdir sub=>no directories',
            'rm ci3.txt=>removed',
            'rm ci.txt=>removed',
            'lsinit=>initramfs contents (',
            # Lane-01 `sh`: author a one-line script on the MOUNTED
            # volume through the echo redirect (typed input cannot
            # embed a newline, so multi-line scripts come from the
            # image — see demo.sh), run it, then read the bytes back.
            'echo echo VIA-SHELL-LINE > one.sh=>echo ->',
            'sh one.sh=>VIA-SHELL-LINE',
            'cat one.sh=>echo VIA-SHELL-LINE',
            'rm one.sh=>removed'
        )'''
patch('tools/ci-boot-smoke.ps1', old, new, 'd2shell')
PYEOF
