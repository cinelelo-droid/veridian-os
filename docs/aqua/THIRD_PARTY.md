# Atribuições de terceiros — Aqua (lane B: AQ05/AQ06)

| Componente | Origem | Licença | Uso |
|---|---|---|---|
| Inter 4.1 (Regular, SemiBold), subconjunto Latin-1 | https://github.com/rsms/inter | SIL Open Font License 1.1 (`console/assets/INTER-LICENSE.txt`) | `console/assets/inter-*-latin1.ttf`, texto da interface (AQ05). Subconjunto gerado por `tools/aqua/build-aq05-fonts.py`; proveniência em `console/assets/aq05-fonts.json`. |
| Esquema de acumulação de área com sinal (font-rs / ab_glyph_rasterizer) | https://github.com/raphlinus/font-rs, https://github.com/alexheretic/ab-glyph | Apache-2.0 / MIT | Ideia algorítmica portada para ponto fixo em `console/src/text_raster.rs` (sem cópia de código). |

Os desenhos dos ícones (`console/src/icons.rs`, `console/src/app_icons.rs`) são originais do VeridianOS, inspirados no estilo SF Symbols/macOS; nenhuma arte da Apple foi copiada.
