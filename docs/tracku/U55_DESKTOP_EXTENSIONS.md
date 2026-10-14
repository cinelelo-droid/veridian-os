# U55: Extending the native desktop

The desktop now separates appearance, geometry, components, action intent
and terminal state. The default pastel design remains. F5 switches between
the built-in **Claro** and **Escuro** themes while retaining terminal output,
the cursor and the unsubmitted input line. F1–F4 retain their real services.
Themes are compiled descriptors; the selection lasts for this boot.

## Where to change things

| File in `console/src/` | Responsibility |
| --- | --- |
| `theme.rs` | Semantic colours, wallpaper colours, icon colours and built-in theme list. |
| `layout.rs` | Window/menu/terminal geometry, spacing and dock slot placement. |
| `components.rs` | Window frame, menu, readiness, dock and original icon paths; takes a theme and layout. |
| `actions.rs` | One catalog for key codes, action IDs, titles, dock labels/icons and effects. |
| `desktop.rs` | Terminal text, editing, scrolling, cursor and escape state; delegates the surrounding scene. |
| `canvas.rs` | Clipped integer shapes, gradients, overlays and glyph coverage; contains no theme palette. |
| `graphics.rs` | Cap-backed native backend, provider ownership and bounded composition. |
| `fonts.rs` | Immutable checked UI/terminal coverage masks. |

Changing appearance does not recreate the terminal. Input workers publish
a theme choice atomically; only the provider applies it and repaints.
Each request paints at most24 scanlines, with25 strips completing the
desktop. A later choice restarts composition with the current model.
Choices coalesce to the latest requested theme; no input bytes, shell
command, console CLOSE or process launch belongs to a theme change.

## Add a theme

Define a descriptor in `theme.rs`, then add it to `THEMES`:

```rust
pub const FOREST: Theme = Theme {
    name: b"Forest",
    palette: Palette {
        accent: 0x16775b,
        ..LIGHT.palette
    },
    ..LIGHT
};
pub const THEMES: &[Theme] = &[LIGHT, DARK, FOREST];
```

The F5 cycle uses the list length automatically. Override semantic tokens
such as `paper`, `ink`, `menu`, `dock`, `selection`, `ready` and `shadow`
for a complete appearance. Keep colours as24-bit RGB and names in supported
ASCII that fit the theme label. The guest uses no heap, font rasterizer,
configuration parser or floating point for this change. The host gate
also paints a third custom descriptor through the same components.

## Add an action

Add one `Action` to `ACTIONS`: a unique nonzero ID, a unique Set1 function
key, a short title and an `Effect`. `Effect::Input` supplies an entire
existing console packet. `Effect::CycleTheme` demonstrates a local effect;
adding another local effect requires an explicit console/provider handler.
The keyboard decoder looks up the same catalog that supplies dock labels
and window/menu titles. There is no second shortcut table to keep in sync.

Set `dock: Some(DockEntry { label, icon })` to show an action in the dock,
or `None` for a keyboard-only action. Slots are centered from the actual
entry count. The admitted layout fits at most8 entries; the catalog's
compile-time validator refuses duplicate IDs/keys, missing terminal,
empty/oversized packets and over-capacity docks. Glyph-fit checks cover
the current labels and titles. A new icon adds one typed `Icon` variant,
its path in `components.rs` and palette data in `theme.rs`.

Only register services that exist. New applications still need the
project's manifest, capability/resource bounds and native evidence.
Changing a dock descriptor does not create a service or grant authority.

## Verify an extension

```sh
python3 tools/check-u55-host.py --output-dir /tmp/veridian-u55-host
python3 tools/run-u55-tcg.py --run-root /tmp/veridian-u55 --icount 3
```

The first runs44 production-body cases:39 carried graphics/font/input
checks plus catalog, geometry, model preservation and theme composition
checks. It compares complete painting with25 clipped strips for the
built-in themes and a custom descriptor, including live action/readiness.
Device registers, syscalls and handoff pages remain host hooks.

The second uses the pinned toolchain, QEMU/OVMF and Pillow described by
[U53](U53_GRAPHICAL_CONSOLE.md). It carries the native F1–F4/read/process
scenario, then changes theme halfway through a typed command, completes
that command and returns to light. Actual PNG glyph coverage proves
the text remains visible in both palettes. The documented
`tools/run-u53-tcg.py` command selects the current U55 observer too.

Local use remains:

```sh
tools/run-userland-tcg.sh --run-root /tmp/veridian-graphical \
    --no-assistant --interactive --show-display
```

The layout remains800x600 with92x25 fixed terminal cells. This phase
does not add mouse input, movable windows, runtime plugins, persistent
theme settings, Unicode, another GPU backend or hardware/KVM claims.
Native evidence remains QEMU TCG/max/smp1. The frozen ABI, global resource
bounds and existing providers are unchanged. Results and source receipts
are recorded in [the sidecar](../../kernel/logs/solo-integration/u55.cmd.txt)
and [kernel/logs/u55](../../kernel/logs/u55/).
