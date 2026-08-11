# WS1 — Font asset blocker: resolution record

## Selected option
**Option B — deterministic generator embedding a cited public-domain table.**
(Option A was attempted first: the local untracked bytes `cef40873…` were
byte-compared against Linux kernel, SeaBIOS `vgafont16`, SeaBIOS VGABIOS ROMs,
`hubenchang0515/font8x16`, dhepper/font8x8, and all installed PSF console fonts.
**No citable upstream is byte-identical**, so per the mandatory condition the
local opaque bytes were NOT committed and the asset was regenerated from the
cited public-domain table. Fallback order A→B→C honored; C not needed.)

## Outputs (directive requirements)

| Output | Value |
| --- | --- |
| Selected option | B (deterministic generator) |
| Asset SHA-256 | `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f` (1520 B) |
| Upstream citation | SeaBIOS `vgasrc/vgafonts.c` @ `81ec9ec0bcf45df11fb7f98339ec9036b546fca0` — `vgafont16[256*16]`; collection by Joseph Gil (`fntcol16.zip`, SIMTEL), in-file statement: *"The individual fonts are public domain"* |
| Generator | `tools/gen-font8x16.py` — sha256 `af52bd24b47554603c3e59e50838ce81fcea67911dea642fb54c6e7b2ed89673`; deterministic (no network, no nondeterministic toolchain), `--verify` and `--emit-sha256` modes |
| Provenance record | `kernel/src/font8x16.PROVENANCE.md` (sha256 `4a054303…d04be40`) |
| .gitignore exception | `!kernel/src/font8x16.raw` (added after the generic `*.raw` ignore) |
| Manifest | `kernel/logs/font-asset/MANIFEST.sha256` (asset, generator, provenance, upstream fetched copy, and original-untracked hash for traceability) |
| Build proof | clean clone of `ws1-font-asset` → `cargo build -p veridian-kernel --features r02b-i3af-hpet-tsc-calibration` → `BUILD_EXIT=0`, log sha256 `d6248523…` (see `clean-checkout-proof.txt`) |
| Clean-checkout proof | `kernel/logs/font-asset/clean-checkout-proof.txt` |
| Kernel logic changes | **none** (framebuffer/scheduler/TLB/SMP/C-space untouched; only embedded font bytes changed) |

## Commit
`8e96d70` on branch `ws1-font-asset` (base = sealed `552c5e7`):
`build: resolve font8x16.raw provenance (WS1 Option B deterministic generator)`

The sealed baseline `552c5e7` and all sealed R2 evidence are untouched.
