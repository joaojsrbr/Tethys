# Ícones

`lucide-subset.ttf` é um recorte da fonte de ícones [Lucide](https://lucide.dev) 0.469.0 (o conjunto padrão do shadcn/ui), licença ISC (`LICENSE-lucide.txt`).

Só os glifos usados entram no recorte. Os códigos ficam em `theme::icon`. Para adicionar um ícone:

1. Ache o código em `lucide-static/font/lucide.css` (`.icon-<nome>:before { content: "\eXXX" }`).
2. Gere o recorte de novo com o fontTools, incluindo o novo código:
   `python -m fontTools.subset lucide.ttf --unicodes="U+e0f8,..." --output-file=lucide-subset.ttf --no-hinting`
3. Adicione a constante em `theme::icon` e desenhe com `FontId::new(16.0, theme::icons())`.
