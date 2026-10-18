# Lane-01 r2: extend the built-in scripted-shell steps with mid-line
# cursor-editing probes (insert, BS/DEL before/at cursor, LEFT/RIGHT
# repositioning, SS3 arrows, CSI 3~ Delete, recall-then-edit).
P = 'tools/ci-boot-smoke.ps1'
s = open(P, 'r', encoding='utf-8', newline='').read()
assert '\r\n' in s, 'expected CRLF file'

OLD = '''                @{ Command = 'cat he' + [char]9
                   Expected = 'Hello from the VeridianOS initramfs' }
            )'''
NEW = '''                @{ Command = 'cat he' + [char]9
                   Expected = 'Hello from the VeridianOS initramfs' },
                # Lane-01 r2: mid-line cursor editing. ESC[D / ESC O D
                # retreat the insertion cursor (a bare BS rides the
                # wire); ESC[C / ESC O C advance it by re-echoing the
                # covered byte. Printable bytes INSERT at the cursor -
                # the tail shifts right and re-echoes - and BS/DEL
                # erase the byte before / at the cursor with the same
                # tail redraw. Cursor-at-end keeps the append and
                # BS-SP-BS fast paths.
                @{ Command = 'echo ABCD' + [char]27 + '[D' + [char]27 + '[Dzz'
                   Expected = "ABzzCD`n" },
                # Mid-line BS erases the byte BEFORE the cursor ('B'
                # dies); the shifted tail redraws + stale cell blanks.
                @{ Command = 'echo ABCD' + [char]27 + '[D' + [char]27 + '[D' + [char]8
                   Expected = "ACD`n" },
                # Mid-line DEL (0x7F) erases the byte AT the cursor
                # ('C' dies) - forward delete, split from BS semantics.
                @{ Command = 'echo ABCD' + [char]27 + '[D' + [char]27 + '[D' + [char]127
                   Expected = "ABD`n" },
                # LEFT x3 then RIGHT x1 repositions the cursor between
                # 'B' and 'C'; the insert lands mid-line, not at end.
                @{ Command = 'echo ABCD' + [char]27 + '[D' + [char]27 + '[D' + [char]27 + '[D' + [char]27 + '[Cz'
                   Expected = "ABzCD`n" },
                # RIGHT clamps at end of line: LEFT then RIGHT lands
                # back at EOL, so 'zz' takes the append fast path.
                @{ Command = 'echo XY' + [char]27 + '[D' + [char]27 + '[Czz'
                   Expected = "XYzz`n" },
                # SS3 arrows (ESC O D, application mode) move too; a
                # real Delete key's CSI [3~ kills 'Y' at the cursor.
                @{ Command = 'echo WXYZ' + [char]27 + 'OD' + [char]27 + 'OD' + [char]27 + '[3~'
                   Expected = "WXZ`n" },
                # History recall parks the cursor at end of line: Up
                # fetches the 'echo WXZ' submitted above, LEFT x2 parks
                # between 'W' and 'X', 'q' inserts mid-line. A recall
                # that left the cursor at 0 would submit 'qecho WXZ'.
                @{ Command = [char]27 + '[A' + [char]27 + '[D' + [char]27 + '[Dq'
                   Expected = "WqXZ`n" }
            )'''

OLD_C = OLD.replace('\n', '\r\n')
NEW_C = NEW.replace('\n', '\r\n')
c = s.count(OLD_C)
assert c == 1, f'anchor matched {c}x'
s = s.replace(OLD_C, NEW_C)
open(P, 'w', encoding='utf-8', newline='').write(s)
print('gate patch applied OK')
