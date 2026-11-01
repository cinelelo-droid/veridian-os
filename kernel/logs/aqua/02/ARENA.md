# AQ02-04 native TCG evidence (RAM arena)

Run: runs-c8/arena6 — tools/run-aqua-tcg.py --skip-build on the arena5 image, harness at hark/aqua-arena 044d2824c, QEMU TCG --icount 3, 800x600. rc=0 (13:58 UTC 2026-11-01).

Serial: `[AQUA] vram tail refused (fb untyped = visible frame); using ram arena` then
`[AQUA] compositor ready arena=ram frames=43,45 layers=1 shadows=active,inactive vibrancy=menu,dock`.

Captures (inspected):
- desktop.png — Terminal window: soft blurred drop shadow all round, anti-aliased rounded corners with no wallpaper specks, traffic lights, centred title; translucent menu bar and Dock over the pastel wallpaper; Inter text; squircle gradient app icons in the Dock.
- files-window.png — Files window with sidebar and list, same shadow/corner treatment.
- notes-window.png — Notes window, toolbar buttons, Inter text.
- launcher.png — app launcher panel over the Notes window, squircle icons with vector glyphs, selected row in accent colour.

Known cosmetic issue (not arena; belongs to menu-bar status items, AQ07): the right-hand status items sit on opaque white chips and the clock text is clipped ("F11 00").
