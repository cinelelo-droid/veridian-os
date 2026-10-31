P = 'tools/ci-boot-smoke.ps1'
d = open(P, 'rb').read().decode('utf-8').replace('\r\n', '\n')

anchor = """                @{ Command = 'dmesg 2'; Expected = 'dmesg: last' },

                # Row-0 filler for the natural-exit proof below"""
assert d.count(anchor) == 1, d.count(anchor)

ESC = "' + [char]27 + '"
block = f"""                @{{ Command = 'dmesg 2'; Expected = 'dmesg: last' }},

                # Lane-01 round-2: readline-depth editing + the
                # discoverability surface, all driven through the
                # shared parse tables in init/src/shellkeys.rs (the
                # host crate runs the same machine byte-for-byte).
                #
                # ^W (0x17) unix-word-rubout at end of line: kills the
                # 'BB' word and the space run ahead of it, so 'CC'
                # lands after 'AA '. Anchors on the echo output — a
                # dropped ^W would leave 'KW AA BBCC', a ^U-style
                # whole-line kill would leave 'CC'.
                @{{ Command = 'echo KW AA BB' + [char]23 + 'CC'
                   Expected = "KW AA CC`n" }},
                # Mid-line ^W: cursor parked on the last 'B' kills only
                # the run before it; the tail 'B' survives the redraw.
                @{{ Command = 'echo KW AA BB' + {ESC}[D' + [char]23 + 'CC'
                   Expected = "KW AA CCB`n" }},
                # ^K (0x0B) kill-to-end: LEFT x3 parks on the space
                # after 'AA', the kill drops ' BB', 'CC' appends.
                @{{ Command = 'echo KK AA BB' + {ESC}[D' + {ESC}[D' + {ESC}[D' + [char]11 + 'CC'
                   Expected = "KK AA CC`n" }},
                # ^Y (0x19) yanks the last kill at the cursor: ^W kills
                # 'AA' into the kill buffer, 'Z' inserts, ^Y restores
                # the span after it -> 'echo YK ZAA'.
                @{{ Command = 'echo YK AA' + [char]23 + 'Z' + [char]25
                   Expected = "YK ZAA`n" }},
                # ^L (0x0C) clears the screen and re-renders prompt +
                # buffer inline (no dispatch runs, so the ANSI pair and
                # 'veridian> ' are emitted by hand). The anchor is the
                # literal redraw span — a dropped ^L shows no ESC[2J
                # before the prompt. '[2J'/'[H' survive the reply
                # view's tag strip ('2' is not in the tag alphabet and
                # '[H' never meets its closing ']').
                @{{ Command = 'echo LR XY' + [char]12
                   Expected = [char]27 + '[2J' + [char]27 + '[Hveridian> echo LR XY' }},
                # CSI H (Home): 'Q' inserts at column 0, so the line
                # submits 'Qecho HM AB' and the Unknown-command echo
                # carries the anchor. A swallowed Home appends 'Q' at
                # EOL -> 'echo HM ABQ' -> 'HM ABQ' output instead.
                @{{ Command = 'echo HM AB' + {ESC}[H' + 'Q'
                   Expected = 'Qecho HM AB' }},
                # Home then End (CSI F): 'X' lands at column 0, 'Y'
                # appends at end of line — a dead End would insert 'Y'
                # after 'X' instead ('XYecho EN AB').
                @{{ Command = 'echo EN AB' + {ESC}[H' + 'X' + {ESC}[F' + 'Y'
                   Expected = 'Xecho EN ABY' }},
                # ^A/^E are the same Home/End move on bare keys.
                @{{ Command = 'echo CA AB' + [char]1 + 'Q'
                   Expected = 'Qecho CA AB' }},
                # xterm-param Home/End: ESC[1~ / ESC[4~ resolve through
                # the generalized CSI param digit (previously '3'-only).
                @{{ Command = 'echo TI AB' + {ESC}[1~' + 'X' + {ESC}[4~' + 'Y'
                   Expected = 'Xecho TI ABY' }},
                # SS3 Home (ESC O H) — application-mode keypad form.
                @{{ Command = 'echo SA AB' + {ESC}OH' + 'Q'
                   Expected = 'Qecho SA AB' }},
                # ^B/^F are Left/Right on bare keys (readline
                # backward-char/forward-char).
                @{{ Command = 'echo BF GH' + [char]2 + 'I'
                   Expected = "BF GIH`n" }},
                # ^D is delete-at (readline delete-char): LEFT parks
                # on 'U', ^D erases it -> 'echo DF T'. History slot:
                # this submits 'echo DF T' for the recall step below.
                @{{ Command = 'echo DF TU' + [char]2 + [char]4
                   Expected = "DF T`n" }},
                # Stray-ESC restart: 'ESC ESC [A' is an Up-arrow — the
                # old machine ate the second ESC *and* the '[', leaking
                # 'A' into the buffer ('echo EE XX[A' -> 'EE XX[A').
                # The restart recalls 'echo DF T', which re-runs.
                @{{ Command = 'echo EE XX' + [char]27 + [char]27 + '[A'
                   Expected = "DF T`n" }},
                # Multi-digit CSI params invalidate instead of keeping
                # the first digit: 'ESC[31~' swallows (the old machine
                # would have forward-deleted at the cursor under the
                # stale '3'), so 'Z' inserts mid-line -> 'echo MD AZB'.
                @{{ Command = 'echo MD AB' + {ESC}[D' + {ESC}[31~' + 'Z'
                   Expected = "MD AZB`n" }},
                # ^P/^N are Up/Down on bare keys: ^P recalls 'echo MD
                # AZB' (submitted by the step above) and re-runs it.
                @{{ Command = [char]16
                   Expected = "MD AZB`n" }},
                # ^N then clears the recall so 'ver' runs clean — a
                # dead ^N submits 'echo MD AZBver' -> Unknown command.
                @{{ Command = [char]16 + [char]14 + 'ver'
                   Expected = 'VeridianOS v0.1.0' }},
                # Help-coverage contract: every dispatchable verb must
                # answer `help <verb>` AND appear in the bare `help`
                # listing — the host test scans execute_command's
                # dispatch arms against shell_help_topic + the listing
                # and fails on any gap, so this spot-pin exercises the
                # live path: two real topics, an alias topic, and the
                # negative fallback.
                @{{ Command = 'help dmesg'; Expected = 'usage: dmesg' }},
                @{{ Command = 'help run'; Expected = 'usage: run' }},
                @{{ Command = 'help lsinit'; Expected = 'alias: lsinit' }},
                @{{ Command = 'help bogus'; Expected = "no help for 'bogus'" }},

                # Row-0 filler for the natural-exit proof below"""

d = d.replace(anchor, block)
open(P, 'wb').write(d.replace('\n', '\r\n').encode('utf-8'))
print('gate steps inserted')
