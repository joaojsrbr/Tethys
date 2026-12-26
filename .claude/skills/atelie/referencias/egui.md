# egui: levar o movimento e o acabamento para Rust

Leia quando a tela é em egui. As outras referências dão o princípio e o número; aqui está o como.
Conferido no código do egui 0.38. Em outra versão, confira os nomes antes de usar.

Antes de tudo, procure no projeto um módulo de movimento e de tema. Se existe, use as durações, as curvas
e os componentes dele, não os daqui.

## Como o egui é diferente

- Não há transição declarada: a tela é redesenhada, e a cada quadro você calcula o valor daquele instante.
- Parado, o egui não desenha. Quem anima pede o próximo quadro; quem esquece de parar gasta processador
  para sempre.
- O tamanho de um item só é conhecido depois de montado. Se precisar antes, guarde o do quadro anterior.

## Curvas

| No Emil | Em egui |
|---|---|
| Entrar e sair | `emath::easing::cubic_out` |
| Mover ou mudar de forma | `emath::easing::cubic_in_out` |
| Contínuo | `emath::easing::linear` |

São parecidas com as do Emil, não iguais. Não há curva de Bézier nem mola prontas. `back_out` e
`bounce_out` passam do ponto: só em produto brincalhão.

## Interromper no meio

É o erro mais fácil de cometer em egui. `animate_bool_responsive` e `animate_bool_with_easing` **viram a
curva ao contrário quando o alvo muda**. Com curva que não é simétrica, como `cubic_out`, o valor salta.
Medido: abrir em 200 ms e fechar na metade pula 80% do caminho em um quadro.

| Função | Interromper | Use para |
|---|---|---|
| `animate_bool`, `animate_bool_with_time` | não salta, é linear | opacidade e cor |
| `animate_bool_with_time_and_easing` com `cubic_in_out` | não salta | abrir e fechar |
| `animate_bool_responsive`, ou `cubic_out` em qualquer uma | **salta** | só o que nunca é interrompido |
| `animate_value_with_time` | não salta, é linear | número que muda de alvo |

Para chegar rápido, assentar e poder mudar de rumo, guarde de onde partiu:

```rust
/// Vai ao alvo atual partindo de onde está. Mudar o alvo no meio não pula.
pub fn rumo(ctx: &egui::Context, id: egui::Id, alvo: f32, dur: f32) -> f32 {
    #[derive(Clone, Copy)]
    struct Rumo { de: f32, para: f32, t0: f64 }

    let agora = ctx.input(|i| i.time);
    let mut r = ctx.data(|d| d.get_temp::<Rumo>(id)).unwrap_or(Rumo { de: alvo, para: alvo, t0: agora });
    let valor = |r: Rumo| {
        let k = if dur <= 0.0 { 1.0 } else { ((agora - r.t0) as f32 / dur).clamp(0.0, 1.0) };
        egui::lerp(r.de..=r.para, egui::emath::easing::cubic_out(k))
    };
    if r.para != alvo {
        r = Rumo { de: valor(r), para: alvo, t0: agora };
    }
    ctx.data_mut(|d| d.insert_temp(id, r));
    let v = valor(r);
    if v != alvo {
        ctx.request_repaint();
    }
    v
}
```

O `Id` tem de ser do item, não da posição na lista. Se for da posição, ordenar a lista troca as animações
de dono.

## Do CSS para o egui

| Em CSS | Em egui |
|---|---|
| `opacity` | `ui.multiply_opacity(k)`, que respeita a do pai; `set_opacity` troca |
| `transform` só visual | `ui.with_visual_transform(…)`. O clique continua no lugar original |
| `transform` que leva o clique junto | `ctx.set_transform_layer(…)`, para a camada inteira |
| Pressionar a 0,97 | `with_visual_transform` com escala em torno do centro do item |
| Altura de sanfona | altura medida no quadro anterior vezes `k`, com recorte só enquanto anima |
| `prefers-reduced-motion` | o egui e o eframe 0.38 não leem. Ponha a opção no app; na web, leia pelo navegador |

## Reduzir movimento

- Deslocamento e escala: passe duração 0 e vá direto ao alvo.
- Opacidade e cor: ficam, curtas.
- Os componentes prontos usam `style.animation_time` (0,2 s de fábrica). Zere no estilo para eles também.

## Quanto custa

- `request_repaint()` só no que responde à pessoa e tem fim.
- Ambiente que se mexe sozinho usa `request_repaint_after(…)`, com menos quadros sem foco e nenhum com a
  janela minimizada.
- Confira parado: os quadros por segundo têm de cair para perto de zero. Não caíram? Alguém pede repintura
  sem condição.

## Acabamento

- Tamanho sai do espaço que sobra (`ui.available_width()`), não de número solto. Teste em 390 px.
- Linha com texto de tamanho variável usa `horizontal_wrapped`. Dentro de um `horizontal` comum, nada
  quebra.
- Texto cortado termina em reticências e mostra o inteiro na dica.
- Ícone de fonte é centrado pela tinta, não pela caixa da letra. Confira com zoom de 5 vezes.
- Foco do teclado aparece, e Esc fecha o que abriu.
