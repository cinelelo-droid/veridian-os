#!/usr/bin/env python3
"""AQ05 host gate: run the real ttf/text_raster/text (and AQ06 icon) modules
natively against expectations computed independently with fontTools.

Usage: check-aq05-host.py --output-dir DIR [--test-filter F]
fontTools supplies advances, bounding boxes, cmap, GPOS pair kerning (via
its own GPOS reader) and exact outline areas, so the Rust parser and the
coverage rasterizer are checked against a separate implementation.
"""
import argparse, json, subprocess
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.pens.areaPen import AreaPen

ROOT = Path(__file__).resolve().parents[2]
FONTS = {'regular': 'console/assets/inter-regular-latin1.ttf', 'semibold': 'console/assets/inter-semibold-latin1.ttf'}
SAMPLE = 'AVTaoWYyLkfrvjgçãéêõúíóÁÉÇÃÕàâ…«»€0123456789.,;:!?()[]{}@&%$#*+-=/\\\'"Ficheiros Definições'
MODULES = ['layout', 'fonts', 'canvas', 'ttf', 'text_raster', 'text', 'icons', 'icon_raster', 'app_icons', 'cursors', 'menubar', 'dock_view', 'chrome']


def pair_kerning(font):
    """fontTools-side GPOS PairPos evaluation (kern feature, first match per lookup)."""
    gpos = font['GPOS'].table
    lookups = set()
    for rec in gpos.FeatureList.FeatureRecord:
        if rec.FeatureTag == 'kern':
            lookups.update(rec.Feature.LookupListIndex)
    def kern(left, right):
        total = 0
        for index in sorted(lookups):
            lookup = gpos.LookupList.Lookup[index]
            for sub in lookup.SubTable:
                if lookup.LookupType == 9:
                    sub = sub.ExtSubTable
                if sub.LookupType != 2 if hasattr(sub, 'LookupType') else False:
                    continue
                cov = sub.Coverage.glyphs
                if left not in cov:
                    continue
                if sub.Format == 1:
                    pset = sub.PairSet[cov.index(left)]
                    hit = next((r for r in pset.PairValueRecord if r.SecondGlyph == right), None)
                    if hit is None:
                        continue
                    total += getattr(hit.Value1, 'XAdvance', 0) or 0 if hit.Value1 else 0
                    break
                c1 = sub.ClassDef1.classDefs.get(left, 0)
                c2 = sub.ClassDef2.classDefs.get(right, 0)
                rec = sub.Class1Record[c1].Class2Record[c2]
                total += (getattr(rec.Value1, 'XAdvance', 0) or 0) if rec.Value1 else 0
                break
        return total
    return kern


def expectations():
    out = {}
    for key, path in FONTS.items():
        font = TTFont(ROOT / path)
        cmap = font.getBestCmap()
        order = font.getGlyphOrder()
        gid = {name: i for i, name in enumerate(order)}
        glyf = font['glyf']
        hmtx = font['hmtx']
        kern = pair_kerning(font)
        glyphs = []
        for ch in sorted(set(SAMPLE)):
            name = cmap.get(ord(ch))
            if name is None:
                raise SystemExit(f'{key}: {ch!r} missing from subset')
            g = glyf[name]
            pen = AreaPen(font.getGlyphSet())
            font.getGlyphSet()[name].draw(pen)
            bbox = (g.xMin, g.yMin, g.xMax, g.yMax) if g.numberOfContours != 0 else None
            glyphs.append((ord(ch), gid[name], hmtx[name][0], bbox, abs(pen.value), g.isComposite()))
        pairs = []
        names = [cmap[ord(c)] for c in sorted(set(SAMPLE))]
        for a in names:
            for b in names:
                value = kern(a, b)
                if value or (a, b) in (('A', 'A'),):
                    pairs.append((gid[a], gid[b], value))
        out[key] = dict(upem=font['head'].unitsPerEm, ascender=font['hhea'].ascent, descender=font['hhea'].descent,
                        glyphs=glyphs, pairs=pairs, count=len(order))
    return out


def rust_expectations(data):
    lines = []
    for key, value in data.items():
        k = key.upper()
        lines.append(f'pub const {k}_UPEM: u16 = {value["upem"]};')
        lines.append(f'pub const {k}_ASCENDER: i16 = {value["ascender"]};')
        lines.append(f'pub const {k}_DESCENDER: i16 = {value["descender"]};')
        lines.append(f'pub const {k}_COUNT: u16 = {value["count"]};')
        lines.append(f'pub const {k}_GLYPHS: &[(u32, u16, u16, Option<(i16, i16, i16, i16)>, u64, bool)] = &[')
        for code, gid, adv, bbox, area, comp in value['glyphs']:
            b = 'None' if bbox is None else f'Some(({bbox[0]}, {bbox[1]}, {bbox[2]}, {bbox[3]}))'
            lines.append(f'    ({code}, {gid}, {adv}, {b}, {int(round(area))}, {str(comp).lower()}),')
        lines.append('];')
        lines.append(f'pub const {k}_PAIRS: &[(u16, u16, i32)] = &[')
        for a, b, v in value['pairs']:
            lines.append(f'    ({a}, {b}, {v}),')
        lines.append('];')
    return '\n'.join(lines) + '\n'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output-dir', required=True)
    parser.add_argument('--test-filter')
    args = parser.parse_args()
    out = Path(args.output_dir).resolve()
    out.mkdir(parents=True, exist_ok=True)
    data = expectations()
    (out / 'expected.rs').write_text(rust_expectations(data))
    (out / 'expected-summary.json').write_text(json.dumps({k: dict(glyphs=len(v['glyphs']), nonzero_pairs=len(v['pairs'])) for k, v in data.items()}, indent=2) + '\n')
    source = '#![allow(dead_code, unused_imports)]\n'
    for name in MODULES:
        path = ROOT / 'console/src' / (name + '.rs')
        if path.exists():
            source += f'#[path={json.dumps(str(path))}] pub mod {name};\n'
    source += f'#[path={json.dumps(str(out / "expected.rs"))}] mod expected;\n'
    for fixture in sorted((ROOT / 'kernel/tests/r01a-host/fixtures').glob('aq0*.rs.in')) + sorted((ROOT / 'kernel/tests/r01a-host/fixtures').glob('aq2*.rs.in')):
        # AQ01-04 fixtures (vector/compositor/shadow/vibrancy) run in
        # tools/check-aqua-host.py with their own module set.
        if fixture.name[:4] in ('aq01', 'aq02', 'aq03', 'aq04'):
            continue
        source += fixture.read_text() + '\n'
    driver = out / 'aq05.rs'
    driver.write_text(source)
    subprocess.run(['rustc', '--edition=2024', '--test', '-C', 'opt-level=1', '-C', 'overflow-checks=yes',
                    '-C', 'debug-assertions=yes', str(driver), '-o', str(out / 'aq05-tests')], check=True)
    subprocess.run([str(out / 'aq05-tests'), '--test-threads=1'] + ([args.test_filter] if args.test_filter else []), check=True)


if __name__ == '__main__':
    main()
