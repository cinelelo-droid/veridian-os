# Provenance & license record — `kernel/src/font8x16.raw`

Status: **RESOLVED (Option B — deterministic generator embedding a cited public-domain table)**

Asset: `kernel/src/font8x16.raw` — 1520 bytes, 95 glyphs (ASCII 32..126), 16 bytes/glyph,
8x16 px bitmap font used by the framebuffer console (`kernel/src/framebuffer.rs`).

---

## 1. Byte-level verification (mandatory conditions 1–2)

| Item | Value |
| --- | --- |
| Committed bytes (this file) | `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f` |
| Size | 1520 bytes (= 95 × 16) |
| Derivation | `font8x16.raw` = bytes `[32*16 .. 127*16]` of the `vgafont16[256 * 16]` array in SeaBIOS `vgasrc/vgafonts.c` at the pinned revision (glyphs 32..126, contiguous, no reordering, no padding) |
| Verifier | `tools/gen-font8x16.py` embeds the exact bytes and asserts `sha256(DATA) == EXPECTED_SHA256` before writing; `--verify` re-checks an existing file byte-for-byte |

### Why the asset was regenerated (mandatory condition: local bytes could not be tied to a cited upstream)

The pre-existing *untracked, ignored* local file (SHA-256 `cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50`)
was a stylistic variant of the classic bold VGA/CP437 8x16 font (slashed zero, `0xc6`-stem
`M/V/W/X`, glyph bodies vertically shifted). In this session it was byte-compared against the
following citable public tables — **none** is byte-identical to `cef40873…`:

| Candidate upstream | Result |
| --- | --- |
| Linux kernel `lib/fonts/font_8x16.c` (GPL-2.0) | no match |
| SeaBIOS `vgasrc/vgafonts.c` `vgafont16` (Joseph Gil, public domain) | 74/95 glyphs identical, 21 differ (incl. `0`, `$`, `M`, `W`, `X`, `f`, `g`, `m`, `y`) |
| SeaBIOS `vgabios-stdvga.bin` / `vgabios.bin` ROM tables | no match |
| `hubenchang0515/font8x16` (MIT, commit `805663a…`) | no match |
| dhepper/font8x8 (8x8 only) | n/a (no 8x16 table) |
| All installed PSF console fonts (`/usr/share/consolefonts`) | no match |

Per WS1 policy, `cef40873…` was **not** committed. The asset was regenerated from the cited
public-domain table below; the old hash is preserved for traceability in
`kernel/logs/font-asset/MANIFEST.sha256`.

---

## 2. Cited upstream (mandatory condition 1)

| Field | Value |
| --- | --- |
| Project | coreboot / SeaBIOS |
| File | `vgasrc/vgafonts.c` — array `vgafont16[256 * 16]` |
| URL | `https://github.com/coreboot/seabios/blob/81ec9ec0bcf45df11fb7f98339ec9036b546fca0/vgasrc/vgafonts.c` |
| Revision | `81ec9ec0bcf45df11fb7f98339ec9036b546fca0` (master, fetched 2026-08-11) |
| Fetched copy | SHA-256 of fetched `vgafonts.c`: see `kernel/logs/font-asset/MANIFEST.sha256` |

### License statement (verbatim, from the cited file's own header)

> ```
> /*
>  * These fonts come from ftp://ftp.simtel.net/pub/simtelnet/msdos/screen/fntcol16.zip
>  * The package is (c) by Joseph Gil
>  * The individual fonts are public domain
>  */
> ```

Original collection: `fntcol16.zip` by **Joseph Gil** (MS-DOS screen-font package, historically
distributed via the SIMTEL archive: `ftp://ftp.simtel.net/pub/simtelnet/msdos/screen/fntcol16.zip`).
The package is © Joseph Gil; **the individual fonts are explicitly public domain** per SeaBIOS's
in-file statement. The 8x16 table embedded here is the "individual font" data (public domain);
no SeaBIOS code is copied.

---

## 3. Derivation procedure

1. Fetch the cited file at the pinned revision.
2. Parse the `vgafont16[256 * 16]` byte array (256 glyphs × 16 bytes = 4096 bytes).
3. Slice glyphs 32..126 → 95 × 16 = 1520 bytes → `kernel/src/font8x16.raw`.
4. Embed the exact bytes in `tools/gen-font8x16.py` (deterministic generator).
5. `python3 tools/gen-font8x16.py` writes the asset; `--verify` proves byte-identity;
   `--emit-sha256` prints the expected hash.

The generator is the reproducible, network-free source of truth for sealed validation.
Output SHA-256 `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f`
is recorded in `kernel/logs/font-asset/MANIFEST.sha256`.

---

## 4. Repository hygiene

- `.gitignore` gains the exact exception `!kernel/src/font8x16.raw` (the generic `*.raw`
  ignore remains for all other raw assets).
- No kernel logic, scheduler, TLB, SMP, or C-space changes. `framebuffer.rs` is untouched;
  only the byte content of the embedded font data changed (cosmetic console rendering).
- Clean-checkout proof: see `kernel/logs/font-asset/clean-checkout-proof.txt` (fresh checkout,
  build command, exit code, log hash).
