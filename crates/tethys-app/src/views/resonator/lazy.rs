//! Só monta as seções que aparecem.
//!
//! A ficha tem sete seções e umas dez telas de altura, e o egui refaz tudo a cada quadro. Com a cena
//! viva atrás, isso era refazer dez telas, várias vezes por segundo, para mostrar uma. Aqui a seção
//! fora da tela vira só o espaço que ela ocupa: a altura medida na última vez que foi montada.
//!
//! Uma altura pode envelhecer (a janela mudou de largura, a pessoa abriu um bloco, chegou dado novo).
//! Quando isso acontece, as seções escondidas são medidas de novo, uma por quadro.

use egui::{vec2, Context, Id, Rect, Ui};

/// Quanto além da tela já conta como visível: a seção está pronta antes de a rolagem chegar nela.
const MARGIN: f32 = 240.0;
/// Altura de uma seção nunca medida, até a vez dela.
const GUESS: f32 = 900.0;

#[derive(Clone, Copy, Default, Debug)]
struct Slot {
    h: Option<f32>,
    stale: bool,
}

#[derive(Clone, Default)]
struct Mem {
    key: u64,
    slots: Vec<Slot>,
}

/// As seções de uma página neste quadro. Chame `show` para cada uma, na ordem, e `end` no fim.
pub struct Lazy {
    id: Id,
    mem: Mem,
    /// Monta tudo: quem anda por Tab ou usa leitor de tela precisa achar o que está fora da tela.
    whole: bool,
    /// Já mediu uma seção escondida neste quadro.
    spent: bool,
}

impl Lazy {
    /// `key`: tudo que muda a altura das seções por fora delas (largura, escala, dados).
    pub fn begin(ui: &Ui, id: Id, key: u64) -> Self {
        let ctx = ui.ctx();
        let mut mem: Mem = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
        // Um clique ou uma tecla pode abrir um bloco ou trocar um nível que outra seção também mostra.
        let touched = ctx.input(|i| i.pointer.any_released() || i.events.iter().any(|e| matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        if mem.key != key || touched {
            mem.key = key;
            mem.slots.iter_mut().for_each(|s| s.stale = true);
        }
        Lazy { id, mem, whole: whole(ctx), spent: false }
    }

    /// Desenha a seção `k` com `f`, ou só guarda o lugar dela. `force` monta mesmo escondida.
    pub fn show(&mut self, ui: &mut Ui, k: usize, force: bool, f: impl FnOnce(&mut Ui)) {
        if self.mem.slots.len() <= k {
            self.mem.slots.resize(k + 1, Slot { h: None, stale: true });
        }
        let slot = self.mem.slots[k];
        let top = ui.cursor().top();
        let h = slot.h.unwrap_or(GUESS);
        let shown = in_view(ui.clip_rect(), top, h);
        let turn = slot.stale && !self.spent;
        if !(shown || force || self.whole || turn) {
            // Ocupa o mesmo que o `scope` da seção montada, inclusive um id: os das outras não mudam.
            ui.allocate_space(vec2(ui.available_width(), h));
            return;
        }
        self.spent |= !shown;
        f(ui);
        let real = (ui.cursor().top() - top - ui.spacing().item_spacing.y).max(0.0);
        // Há blocos que se ajeitam no quadro seguinte: só vale a altura que se repetiu.
        let steady = slot.h.is_some_and(|h| (h - real).abs() < 0.5);
        self.mem.slots[k] = Slot { h: Some(real), stale: !steady };
    }

    pub fn end(self, ctx: &Context) {
        if self.mem.slots.iter().any(|s| s.stale) {
            ctx.request_repaint();
        }
        let (id, mem) = (self.id, self.mem);
        ctx.data_mut(|d| d.insert_temp(id, mem));
    }
}

fn in_view(clip: Rect, top: f32, h: f32) -> bool {
    top < clip.bottom() + MARGIN && top + h > clip.top() - MARGIN
}

fn whole(ctx: &Context) -> bool {
    crate::motion::keyboard_nav(ctx) || ctx.text_edit_focused() || ctx.has_accesskit_node(egui::accesskit_root_id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, Event, PointerButton, RawInput};

    /// Uma página de cinco seções de 1.000 pontos numa tela de 600: quais foram montadas neste quadro e
    /// a altura total.
    fn frame(ctx: &Context, scroll: f32, key: u64, tall: f32, events: Vec<Event>) -> (Vec<usize>, f32) {
        let (mut built, mut total) = (vec![], 0.0);
        let input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 600.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            built.clear();
            egui::ScrollArea::vertical().vertical_scroll_offset(scroll).show(ui, |ui| {
                let top = ui.cursor().top();
                let mut lazy = Lazy::begin(ui, Id::unique("teste"), key);
                for k in 0..5 {
                    lazy.show(ui, k, false, |ui| {
                        built.push(k);
                        let h = if k == 0 { tall } else { 1000.0 };
                        ui.scope(|ui| ui.allocate_space(vec2(100.0, h)));
                    });
                }
                lazy.end(ui.ctx());
                total = ui.cursor().top() - top - 5.0 * ui.spacing().item_spacing.y;
            });
        });
        out.textures_delta.clear();
        (built, total)
    }

    fn settle(ctx: &Context, scroll: f32, key: u64, tall: f32) -> (Vec<usize>, f32) {
        for _ in 0..12 {
            frame(ctx, scroll, key, tall, vec![]);
        }
        frame(ctx, scroll, key, tall, vec![])
    }

    #[test]
    fn so_monta_o_que_aparece_e_a_pagina_tem_o_tamanho_certo() {
        let ctx = Context::default();
        let (first, _) = frame(&ctx, 0.0, 1, 1000.0, vec![]);
        assert!(first.len() <= 2, "abrir não monta a página inteira: {first:?}");
        assert_eq!(settle(&ctx, 0.0, 1, 1000.0), (vec![0], 5000.0));
        // A vizinha que está quase entrando já fica pronta.
        assert_eq!(settle(&ctx, 2100.0, 1, 1000.0), (vec![1, 2], 5000.0));
        assert_eq!(settle(&ctx, 3300.0, 1, 1000.0), (vec![3, 4], 5000.0));
    }

    #[test]
    fn uma_secao_escondida_que_cresceu_e_medida_de_novo() {
        let ctx = Context::default();
        settle(&ctx, 2200.0, 1, 1000.0);
        // Cresceu sem ninguém mexer: ninguém tem como saber.
        assert_eq!(settle(&ctx, 2200.0, 1, 1500.0).1, 5000.0);
        // Um clique em qualquer lugar mede de novo.
        let at = pos2(50.0, 50.0);
        for pressed in [true, false] {
            frame(&ctx, 2200.0, 1, 1500.0, vec![Event::PointerMoved(at), Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
        assert_eq!(settle(&ctx, 2200.0, 1, 1500.0).1, 5500.0);
        // Dado novo ou outra largura também.
        assert_eq!(settle(&ctx, 2200.0, 2, 1200.0).1, 5200.0);
    }

    #[test]
    fn com_o_teclado_a_pagina_fica_inteira() {
        let ctx = Context::default();
        settle(&ctx, 0.0, 1, 1000.0);
        crate::motion::keyboard_on(&ctx);
        assert_eq!(frame(&ctx, 0.0, 1, 1000.0, vec![]).0, vec![0, 1, 2, 3, 4]);
    }
}
