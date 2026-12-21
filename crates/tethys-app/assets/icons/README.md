# Ícones

`lucide-subset.ttf` é um recorte da fonte de ícones [Lucide](https://lucide.dev) 0.469.0 (o conjunto padrão do shadcn/ui), licença ISC (`LICENSE-lucide.txt`).

Só os glifos usados entram no recorte. Os códigos ficam em `theme::icon`. Para adicionar um ícone:

1. Ache o código em `lucide-static/font/lucide.css` (`.icon-<nome>:before { content: "\eXXX" }`).
2. Gere o recorte de novo com o fontTools, incluindo o novo código:
   `python -m fontTools.subset lucide.ttf --unicodes="U+e0f8,..." --output-file=lucide-subset.ttf --no-hinting`
3. **Corrija o `lsb`.** A fonte original traz `lsb = 0` no `hmtx` de todos os glifos, com a tinta
   começando em x≈334. O egui confia no `hmtx` e desenha cada ícone grudado à esquerda da caixa.
   Em cada glifo com contorno, troque o `lsb` pelo `xMin`:

   ```python
   from fontTools.ttLib import TTFont
   f = TTFont("lucide-subset.ttf"); glyf, hmtx = f["glyf"], f["hmtx"]
   for n in f.getGlyphOrder():
       g = glyf[n]
       if g.numberOfContours:
           g.recalcBounds(glyf); hmtx[n] = (hmtx[n][0], g.xMin)
   f["head"].flags |= 2
   f.save("lucide-subset.ttf")
   ```
4. Adicione a constante em `theme::icon` e desenhe com `theme::paint_icon` (sozinho) ou
   `theme::ic` (com texto).
5. Rode `cargo test -p tethys-app icones_centrados_na_caixa`.
