# Native UI bitmap fonts

The Veridian UI Sans and Terminal Mono raster atlases are generated from
DejaVu Sans13px and DejaVu Sans Mono12px. Bitstream copyright/permission
and the public-domain DejaVu changes are retained in FONT-LICENSE.txt.
No Apple logo, SF font or proprietary wallpaper is included.

fonts.json records exact original font file hashes, Pillow/FreeType
versions and output hashes. The outputs are bounded ASCII32..126 coverage
masks, sampled in ring3 without allocation, a TrueType parser or floating
point. Normal OS builds use the committed assets.

On a machine with the recorded DejaVu/Pillow/FreeType inputs:

```sh
python3 tools/build-u54-fonts.py --check
```

Each VUI1 atlas has an8-byte header,95 eight-byte descriptors
(advance,width,height,x,y,reserved,u16 offset), then cropped u8 coverage.
The mono atlas has an8x16 cell; UI uses proportional advances. Every
sampled mask extent is checked before drawing and every pixel is clipped.
