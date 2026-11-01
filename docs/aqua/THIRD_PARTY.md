# Aqua — atribuições de terceiros

Código e técnicas de terceiros usados na pista gráfica Aqua (crate `console`).
Nenhum ficheiro foi copiado verbatim; os algoritmos abaixo foram reimplementados
em Rust inteiro (sem FPU, sem heap) e adaptados ao console `no_std`.

| Componente | Origem | Licença | Uso |
|---|---|---|---|
| Acumulação de área assinada + soma prefixa por linha (`console/src/vector.rs`, `Raster::coverage`, `accumulate`, `span`) | font-rs (Raph Levien), mesma técnica usada nos caminhos analíticos de tiny-skia e zeno | Apache-2.0 (font-rs), BSD-3-Clause (tiny-skia), Apache-2.0/MIT (zeno) | Rasterização anti-aliased por cobertura analítica (AQ01) |
| Construção do "squircle" (canto de curvatura contínua: Bézier → arco 36° → Bézier, suavização 60 %) (`Path::squircle`) | figma-squircle (Phamfoo) / artigo "Desperately seeking squircles" (Figma) | MIT | Retângulos arredondados estilo Apple (AQ01, AQ02, AQ03) |
| Aproximação gaussiana por três passagens de box blur (`shadow::box_line`, `vibrancy::blur`) | W. Wells / P. Kovesi, "Fast Almost-Gaussian Filtering"; especificação CSS/SVG feGaussianBlur (W3C) | técnica pública | Sombras (AQ03) e vibrancy (AQ04) |
| Fórmula de luminância para saturação (`vibrancy::finish`, pesos BT.709 em 1/256) | ITU-R BT.709 | norma pública | Materiais (AQ04) |
| Inter 4.1 (Regular, SemiBold), subconjunto Latin-1 | https://github.com/rsms/inter | SIL Open Font License 1.1 (`console/assets/INTER-LICENSE.txt`) | `console/assets/inter-*-latin1.ttf`, texto da interface (AQ05). Subconjunto gerado por `tools/aqua/build-aq05-fonts.py`; proveniência em `console/assets/aq05-fonts.json`. |
| Esquema de acumulação de área com sinal (font-rs / ab_glyph_rasterizer) | https://github.com/raphlinus/font-rs, https://github.com/alexheretic/ab-glyph | Apache-2.0 / MIT | Ideia algorítmica portada para ponto fixo em `console/src/text_raster.rs` (sem cópia de código). |

Os desenhos dos ícones (`console/src/icons.rs`, `console/src/app_icons.rs`) são originais do VeridianOS, inspirados no estilo SF Symbols/macOS; nenhuma arte da Apple foi copiada.
