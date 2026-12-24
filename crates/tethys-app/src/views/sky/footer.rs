//! Rodapé do quadro do Céu: a dica de teclas (keycaps; depois de uns segundos vira um "?") e a
//! legenda das linhas, recolhível.

use super::*;

/// Dica de teclas à esquerda do rodapé e, no Céu com as constelações à vista, a legenda das linhas.
#[allow(clippy::too_many_arguments)]
pub(super) fn footer(ui: &mut egui::Ui, p: &egui::Painter, st: &mut SkyState, rect: Rect, route: &[u32], hovered: Option<usize>, t_now: f64, w_bh: f32, w_con: f32) {
    // Dica de rodapé: teclas em "keycaps", e o que fazem.
    let steps = format!("rota de sinergia · {}", super::plural(route.len().saturating_sub(1), "passo", "passos"));
    let hint: Vec<(&str, &str)> = if !route.is_empty() {
        vec![("", steps.as_str()), ("Esc", "limpa")]
    } else if st.tour.is_some() {
        vec![("← →", "constelação anterior / próxima"), ("T", "para"), ("Esc", "sai")]
    } else if st.sys.w >= 0.5 {
        // Cada altura tem os gestos dela (ver `heights`).
        if theme::compact(ui.ctx()) {
            vec![("toque", "abre o planeta"), ("pinça", "volta à constelação")]
        } else {
            vec![("clique", "abre o planeta"), ("← →", "troca"), ("Enter", "abre a ficha"), ("Esc", "volta")]
        }
    } else if st.alt.w >= 0.5 && !st.hints_pin {
        if theme::compact(ui.ctx()) {
            vec![("toque", "escolhe"), ("pinça", "mais perto"), ("toque duplo", "abre a ficha")]
        } else if hovered.is_some() {
            vec![("clique", "escolhe"), ("roda", "entra no sistema"), ("duplo clique", "abre a ficha")]
        } else {
            vec![("roda", "mais perto ou mais longe"), ("arraste", "leva a constelação"), ("Esc", "céu inteiro"), ("?", "atalhos")]
        }
    } else if st.mode == Mode::Timeline && st.zoom_t <= 1.001 && !st.hints_pin && hovered.is_none() {
        // No túnel a roda e o arrasto são do tempo.
        if theme::compact(ui.ctx()) {
            vec![("arraste", "anda no tempo"), ("toque", "escolhe"), ("toque duplo", "abre a ficha")]
        } else {
            vec![("roda", "anda no tempo"), ("← →", "banner a banner"), ("P", "volta para hoje"), ("?", "atalhos")]
        }
    } else if theme::compact(ui.ctx()) {
        // Celular: gestos de toque (teclas e roda não existem lá).
        vec![("pinça", "zoom"), ("arraste", "mover"), ("toque duplo", "abre a ficha")]
    } else if hovered.is_some() {
        vec![("clique", "seleciona"), ("duplo clique", "abre a ficha"), ("Shift+clique", "rota até a selecionada")]
    } else if !st.hints_pin && t_now - st.hints_t0 > 10.0 {
        // Depois dos primeiros segundos na tela, a lista vira só um "?" (clique ou ? a fixa).
        vec![("?", "atalhos")]
    } else {
        if !st.hints_pin {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((10.05 - (t_now - st.hints_t0)).max(0.05)));
        }
        // Na entrada, só o essencial (quatro gestos); a lista inteira fica no "?".
        if !st.hints_pin {
            vec![("roda", "zoom"), ("arraste", "mover"), ("0", "enquadrar"), ("/", "busca"), ("?", "mais atalhos")]
        } else {
            let mut h = vec![
                ("roda", "zoom"),
                ("arraste", "mover"),
                ("0", "enquadrar"),
                ("1–4", "arranjos"),
            ];
            if st.mode == Mode::Synergy {
                h.push(("O", "galáxia"));
            }
            h.extend([
                ("/", "busca"),
                ("T", "passeio"),
                ("L", "troca a lente"),
                ("V", "camadas"),
                ("N", "mini-mapa"),
                ("Enter", "abre a ficha"),
                ("M", "detalhes"),
                ("C", "descanso"),
                ("A", "monta um trio"),
                ("P", "máquina do tempo"),
                ("F3", "desempenho"),
                ("◆", "pontos de ligação"),
            ]);
            if w_bh > 0.5 {
                h.push(("B", "lente gravitacional"));
            }
            h.push(("?", "esconder"));
            h
        }
    };
    let p = &faded(ui, p);
    keycaps(ui, p, st, rect, &hint);
    // Dentro do sistema de alguém não há constelação para explicar.
    if st.sys.w < 0.5 {
        legend(ui, p, st, rect, w_bh, w_con);
    }
}

/// O rodapé se apaga junto com os outros controles (`hud::quiet`).
fn faded(ui: &egui::Ui, p: &egui::Painter) -> egui::Painter {
    let mut p = p.clone();
    p.multiply_opacity(chrome(ui.ctx()));
    p
}

/// O rodapé da Galáxia: o que a mão faz ali e, numa linha, o que a posição quer dizer: `mean`, ou, com
/// alguém em foco, quem divide mais com essa pessoa (`focus` = o nome, se há com quem, e se a conta é
/// de materiais no lugar de guias).
#[allow(clippy::too_many_arguments)]
pub(super) fn galaxy_footer(ui: &mut egui::Ui, p: &egui::Painter, st: &mut SkyState, rect: Rect, star: bool, hole: bool, t_now: f64, mean: &str, focus: Option<(&str, bool, bool)>) {
    let p = &faded(ui, p);
    let calm = theme::reduced(ui.ctx());
    let hint: Vec<(&str, &str)> = if theme::compact(ui.ctx()) {
        vec![("pinça", "zoom"), ("arraste", "gira"), ("toque duplo", "abre a ficha")]
    } else if star {
        vec![("arraste", "arremessa"), ("clique", "traz os parceiros"), ("duplo clique", "abre a ficha")]
    } else if hole && calm {
        vec![("clique", "minijogos"), ("duplo clique", "devolve todas")]
    } else if hole {
        vec![("segure", "puxa a galáxia"), ("role em cima", "atravessa"), ("clique", "minijogos")]
    } else if st.hints_pin {
        vec![
            ("arraste", "gira a galáxia"),
            ("roda", "zoom"),
            ("0", "enquadrar"),
            ("O", "constelações"),
            ("← →", "por peso"),
            ("↑ ↓", "por anel"),
            ("/", "busca"),
            ("L", "troca a lente"),
            ("V", "camadas"),
            ("N", "mini-mapa"),
            ("Enter", "abre a ficha"),
            ("M", "detalhes"),
            ("?", "esconder"),
        ]
    } else if t_now - st.hints_t0 > 10.0 {
        vec![("?", "atalhos")]
    } else {
        vec![("arraste", "gira a galáxia"), ("roda", "zoom"), ("clique", "traz os parceiros"), ("O", "constelações"), ("?", "mais atalhos")]
    };
    // Fundo escuro atrás das teclas e da frase: estrelas passam por aqui quando a câmera chega perto.
    let (under_keys, under_text) = (p.add(egui::Shape::Noop), p.add(egui::Shape::Noop));
    let back = |r: Rect| egui::Shape::rect_filled(r, 9.0, with_alpha(BASE, 0.72));
    let keys = keycaps(ui, p, st, rect, &hint);
    p.set(under_keys, back(keys.expand2(vec2(7.0, 3.0))));
    // Celular: a frase divide a linha com o zoom.
    let what = match (focus, theme::compact(ui.ctx())) {
        (None, _) => mean.to_string(),
        (Some((name, true, false)), true) => format!("Perto: quem joga com {name}"),
        (Some((name, true, true)), true) => format!("Perto: gasta o mesmo que {name}"),
        (Some((name, false, false)), true) => format!("Sem guias com {name}"),
        (Some((name, false, true)), true) => format!("Sem materiais com {name}"),
        (Some((name, true, false)), false) => format!("Nos anéis de dentro: quem mais divide guias com {name}"),
        (Some((name, true, true)), false) => format!("Nos anéis de dentro: quem mais gasta os mesmos materiais que {name}"),
        (Some((name, false, false)), false) => format!("Nenhum guia desta biblioteca põe {name} num time com mais alguém"),
        (Some((name, false, true)), false) => format!("Ninguém desta biblioteca gasta quase os mesmos materiais que {name}"),
    };
    let x = corner(st, rect);
    let top = rect.bottom() - 52.0;
    let r = super::text_elided(p, pos2(x, top), &what, FontId::proportional(FS_LABEL - 1.0), with_alpha(MUTED, 0.95), stop(st, rect, x, top + 8.0) - x);
    p.set(under_text, back(r.expand2(vec2(7.0, 3.0))));
}

/// Onde o rodapé começa: depois do que flutua no canto de baixo à esquerda (o botão Menu e, em cima
/// dele, o mini-mapa). As linhas do rodapé começam todas no mesmo lugar.
fn corner(st: &SkyState, rect: Rect) -> f32 {
    st.blocked.iter().filter(|b| b.bottom() > rect.bottom() - 60.0 && b.left() < rect.left() + 80.0).map(|b| b.right() + 18.0).fold(rect.left() + 20.0, f32::max)
}

/// Onde uma linha do rodapé na altura `y` termina: antes do que ocupa essa faixa mais à direita
/// (cartão do passeio, painel, zoom no celular).
fn stop(st: &SkyState, rect: Rect, x: f32, y: f32) -> f32 {
    st.blocked.iter().filter(|b| b.top() < y + 9.0 && b.bottom() > y - 9.0 && b.left() > x).map(|b| b.left() - 14.0).fold(rect.right() - 20.0, f32::min)
}

/// Uma linha de teclas e o que cada uma faz. Devolve o espaço que ela ocupou.
fn keycaps(ui: &egui::Ui, p: &egui::Painter, st: &mut SkyState, rect: Rect, hint: &[(&str, &str)]) -> Rect {
    let y = rect.bottom() - 20.0;
    let mut x = corner(st, rect);
    let mut used = Rect::from_min_max(pos2(x, y - 9.0), pos2(x, y + 9.0));
    // Em tela estreita, as últimas dicas somem inteiras em vez de passar por baixo.
    let stop = stop(st, rect, x, y);
    for (key, what) in hint.iter().copied() {
        let font = FontId::proportional(FS_LABEL - 1.0);
        let need = if key.is_empty() { 0.0 } else { p.layout_no_wrap(key.to_owned(), font.clone(), MUTED).size().x + 15.0 } + p.layout_no_wrap(what.to_owned(), font, FAINT).size().x;
        if x + need > stop {
            break;
        }
        if !key.is_empty() {
            let g = p.layout_no_wrap(key.to_owned(), FontId::proportional(FS_LABEL - 1.0), MUTED);
            let kr = Rect::from_min_size(pos2(x, y - 9.0), vec2(g.size().x + 10.0, 18.0));
            p.rect(kr, 5.0, with_alpha(CONTROL, 0.7), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.8)), egui::StrokeKind::Inside);
            p.galley(pos2(kr.left() + 5.0, y - g.size().y / 2.0), g, MUTED);
            x = kr.right() + 5.0;
        }
        let r = p.text(pos2(x, y), Align2::LEFT_CENTER, what, FontId::proportional(FS_LABEL - 1.0), with_alpha(FAINT, 0.9));
        // O "?" é clicável: fixa ou esconde a lista de atalhos.
        if key == "?" {
            let hit = Rect::from_min_max(pos2(x - 26.0, y - 10.0), pos2(r.right() + 2.0, y + 10.0));
            let resp = ui.interact(hit, egui::Id::unique("sky_hints_toggle"), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                st.hints_pin = !st.hints_pin;
            }
        }
        used.max.x = r.right();
        x = r.right() + 14.0;
    }
    used
}

/// Legenda das linhas (só no Céu, com as constelações à vista): o que é traço fino, traço com
/// brilho, ponte e estrela-guia. Recolhida, é uma pílula no canto.
fn legend(ui: &egui::Ui, p: &egui::Painter, st: &mut SkyState, rect: Rect, w_bh: f32, w_con: f32) {
    if w_con > 0.5 && st.mode == Mode::Synergy {
        let left = corner(st, rect);
        let pill = Rect::from_min_size(pos2(left, rect.bottom() - 62.0), vec2(92.0, 24.0));
        let resp = ui.interact(pill, egui::Id::unique("sky_legend"), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
        let open = ui.ctx().animate_bool_with_time(egui::Id::unique("sky_legend_open"), st.legend_open, crate::motion::QUICK);
        p.rect(pill, 12.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.85), Stroke::new(1.0, with_alpha(LINE_STRONG, 0.6 + 0.4 * hov)), egui::StrokeKind::Inside);
        let g = p.layout_job(theme::ic_after("Legenda", if st.legend_open { theme::icon::CHEVRON_UP } else { theme::icon::CHEVRON_DOWN }, FS_LABEL - 1.0, Some(mix(MUTED, STAR, hov))));
        p.galley(pill.center() - g.size() / 2.0, g, STAR);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            st.legend_open = !st.legend_open;
        }
        if open > 0.01 {
            let rows: Vec<(u8, &str)> = {
                let mut v = vec![(0u8, "Mesma constelação (região ou casa)"), (1, "Também jogam juntos nos guias"), (2, "Ponte: as duas constelações jogam juntas"), (3, "Estrela-guia: a mais votada da constelação")];
                if w_bh > 0.5 {
                    v.push((4, "Buraco negro: arraste até ele e solte"));
                }
                v
            };
            let h = 14.0 + rows.len() as f32 * 22.0;
            let panel = Rect::from_min_size(pos2(left, pill.top() - 8.0 - h), vec2(300.0, h));
            let a = open;
            p.rect(panel, 10.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.92 * a), Stroke::new(1.0, with_alpha(LINE, a)), egui::StrokeKind::Inside);
            let col = with_alpha(mix(SYN, STAR, 0.3), a);
            for (k, (kind, txt)) in rows.iter().enumerate() {
                let cy = panel.top() + 18.0 + k as f32 * 22.0;
                let (s0, s1) = (pos2(panel.left() + 14.0, cy), pos2(panel.left() + 50.0, cy));
                match kind {
                    0 => {
                        p.line_segment([s0, s1], Stroke::new(0.8, with_alpha(col, 0.6 * a)));
                    }
                    1 => {
                        p.line_segment([s0, s1], Stroke::new(6.0, with_alpha(col, 0.08 * a)));
                        p.line_segment([s0, s1], Stroke::new(2.0, with_alpha(col, 0.9 * a)));
                    }
                    2 => {
                        let pts: Vec<Pos2> = (0..=12).map(|j| {
                            let t = j as f32 / 12.0;
                            pos2(egui::lerp(s0.x..=s1.x, t), cy + 5.0 - (t * (1.0 - t) * 4.0) * 9.0)
                        }).collect();
                        p.add(egui::Shape::line(pts, Stroke::new(1.6, with_alpha(mix(CONSTELLATION[0], CONSTELLATION[1], 0.5), 0.8 * a))));
                    }
                    3 => {
                        let c = pos2((s0.x + s1.x) / 2.0, cy);
                        for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
                            p.line_segment([c - d * 8.0, c + d * 8.0], Stroke::new(1.0, with_alpha(STAR, 0.7 * a)));
                        }
                        p.circle_filled(c, 2.5, with_alpha(STAR, a));
                    }
                    _ => {
                        let c = pos2((s0.x + s1.x) / 2.0, cy);
                        p.circle_filled(c, 6.0, with_alpha(BASE, a));
                        p.circle_stroke(c, 7.5, Stroke::new(1.2, with_alpha(HOLE, 0.8 * a)));
                    }
                }
                p.text(pos2(panel.left() + 62.0, cy), Align2::LEFT_CENTER, *txt, FontId::proportional(FS_LABEL - 1.0), with_alpha(TEXT, a));
            }
        }
    }
}
