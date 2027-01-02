//! O medidor: quanto o time dá em 1 rotação e em 4, de quem é o dano, e onde os ecos de quem está aberto
//! ficam entre "sem eco nenhum" e "o melhor que estes ecos podem dar".

use super::super::*;
use super::bits::{self, Field, Unit};
use super::model::Swap;
use super::{draft, CalcState, Work};
use crate::app::{Action, Ctx, View};
use crate::motion::{QUICK, SETTLE};
use egui::{pos2, vec2, Align, Align2, Id, Layout, UiBuilder};
use tethys_sync::model::Monster;

const H: f32 = 142.0;
/// A escolha de onde sai o número, acima dele.
const FROM: f32 = 28.0 + S3;
/// O que o botão de tocar ocupa na mesma linha.
const PLAY: f32 = 80.0;
/// A linha do inimigo escolhido.
const RIVAL: f32 = 38.0;

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work) {
    let full = ui.available_width();
    let side_by_side = full >= 760.0;
    let has_ruler = w.focus.is_some();
    let counted = !(st.measured && st.play.is_none());
    let rival = st.rival.and_then(|id| w.lib.monster(id)).filter(|_| counted);
    // A linha do inimigo só ocupa espaço quando há um.
    let extra = if rival.is_some() { S2 + RIVAL } else { 0.0 };
    let h = FROM + extra + if side_by_side || !has_ruler { H } else { 2.0 * H + S4 };
    let (area, _) = ui.allocate_exact_size(vec2(full, h), Sense::hover());
    let gap = S5 + S2;
    let lw = if side_by_side && has_ruler { ((full - gap) * 0.4).clamp(330.0, 460.0) } else { full };
    let top = Rect::from_min_size(area.min, vec2(lw, 28.0));
    let left = Rect::from_min_size(area.min + vec2(0.0, FROM), vec2(lw, H));
    source(ui, st, top);
    if counted {
        total(ui, cx, st, w, left);
    } else {
        super::measured::meter(ui, w, left);
    }
    if let Some(m) = rival {
        let r = Rect::from_min_size(pos2(left.left(), left.bottom() + S2), vec2(lw, RIVAL));
        if !against(ui, cx, w, m, r) {
            st.rival = None;
        }
    }
    if has_ruler {
        let right = if side_by_side { Rect::from_min_max(pos2(left.right() + gap, area.top()), area.max) } else { Rect::from_min_max(pos2(area.left(), left.bottom() + extra + S4), area.max) };
        ruler(ui, cx, w, right);
    }
}

/// De onde sai o dano: a conta com a build da pessoa, ou o que a comunidade mediu com o mesmo time.
fn source(ui: &mut egui::Ui, st: &mut CalcState, r: Rect) {
    let mut c = ui.new_child(UiBuilder::new().scope_id(Id::unique("calc_from")).max_rect(r).layout(Layout::left_to_right(Align::Min)));
    let all = [
        bits::Way { short: "Fórmulas", name: "Pelas fórmulas do jogo", tip: "Joga a sua build e a sua sequência, golpe por golpe, com as fórmulas do cliente do jogo e da documentação do The Wuwa Calculator." },
        bits::Way { short: "Planilha", name: "Pela planilha da comunidade", tip: "O que a DPR Calc Results mediu com este time. É um número pronto: não muda com a sua build." },
    ];
    if let Some(i) = bits::choose(&mut c, Id::unique("calc_from_w"), "Dano", &all, st.measured as usize, STAR, (r.width() - PLAY).min(260.0)) {
        st.measured = i == 1;
    }
}

/// Quem do time bate num destes elementos, e a parte do dano que é dessas pessoas (%).
fn clash(w: &Work, elements: &[u32]) -> (Vec<u32>, f64) {
    let run = &w.report.run;
    let dealt = run.dealt();
    let hit = |id: u32| w.lib.resonator(id).is_some_and(|r| elements.contains(&r.element_id));
    let sum: f64 = dealt.iter().sum();
    // Quem fecha a rotação vem primeiro, como na barra.
    let who: Vec<u32> = run.members.iter().rev().map(|m| m.id).filter(|id| hit(*id)).collect();
    let part: f64 = run.members.iter().zip(dealt.iter()).filter(|(m, _)| hit(m.id)).map(|(_, d)| d).sum();
    (who, if sum > 0.0 { part / sum * 100.0 } else { 0.0 })
}

/// O inimigo escolhido: quem é, e se ele resiste ao que o time usa. Devolve `false` quando é tirado.
fn against(ui: &mut egui::Ui, cx: &mut Ctx, w: &Work, m: &Monster, r: Rect) -> bool {
    let id = Id::unique("calc_rival");
    let strong = w.lib.resists(m);
    let (who, part) = clash(w, &strong.iter().map(|e| e.id).collect::<Vec<_>>());
    let to = match strong.len() {
        n if n == w.lib.elements.len() => "todos os elementos".to_owned(),
        _ => strong.iter().map(|e| loc(&e.name)).collect::<Vec<_>>().join(" e "),
    };
    let (says, col) = match (strong.is_empty(), who.is_empty()) {
        (true, _) => ("O jogo não diz a que ele resiste".to_owned(), MUTED),
        (_, true) => (format!("Resiste mais a {to}: ninguém do time usa"), MUTED),
        _ => (format!("Resiste mais a {to}: {}% do seu dano", bits::short(part)), SIGNAL),
    };

    let x = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), Vec2::splat(28.0));
    let body = Rect::from_min_max(r.min, pos2(x.left() - S2, r.bottom()));
    let resp = ui.interact(body, id.with("open"), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {says}", loc(&m.name))));
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), QUICK);
    let face = Rect::from_min_size(r.min, Vec2::splat(r.height()));
    avatar(ui, cx.store, face, m.icon.as_deref(), mix(LINE_STRONG, MUTED, hov));
    let left = face.right() + S2 + 2.0;
    let room = body.right() - left;
    text_elided(ui.painter(), pos2(left, r.top() + 1.0), loc(&m.name), bits::bold(FS_LABEL), mix(TEXT, STAR, hov), room);
    text_elided(ui.painter(), pos2(left, r.top() + 20.0), &says, bits::sans(FS_LABEL), col, room);
    crate::motion::focus_ring(ui, &resp, body, R_CONTROL);
    let team = who.iter().map(|i| format!("**{}**", w.name(*i))).collect::<Vec<_>>().join(" e ");
    let why = if who.is_empty() { String::new() } else { format!("Ele resiste mais ao dano de {team}.\n\n") };
    let tip = format!("{why}A descrição do jogo diz a que ele resiste, mas não quanto. A conta segue com a resistência da linha de cima: se souber a dele, mude ali.");
    if rich_tip(resp, Some("Inimigo"), loc(&m.name), &tip, Some("Clique para abrir a ficha.")).clicked() {
        cx.actions.push(Action::OpenMonster(m.id));
    }
    let mut c = ui.new_child(UiBuilder::new().scope_id(id.with("off")).max_rect(x).layout(Layout::left_to_right(Align::Center)));
    !icon_btn(&mut c, theme::icon::X, "Tirar este inimigo", None, true).clicked()
}

fn total(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut CalcState, w: &mut Work, r: Rect) {
    let report = w.report.clone();
    let run = &report.run;
    let id = Id::unique("calc_total");
    // Tocando, o total é a soma do que já saiu.
    let (sum, parts) = match w.playing {
        Some((i, k)) => {
            let mut parts = vec![0.0; run.members.len()];
            for (j, s) in report.steps(w.lap).iter().enumerate().take(i + 1) {
                let f = if j < i { 1.0 } else { crate::motion::ease_out(k * 1.6) as f64 };
                parts[s.owner] += run.step_total(s) * f;
            }
            (parts.iter().sum::<f64>(), parts)
        }
        None => (report.total / run.rounds() as f64, run.dealt().iter().map(|d| d / run.rounds() as f64).collect()),
    };
    let shown = if w.playing.is_some() { sum } else { bits::rolling(ui.ctx(), id, sum) };
    if w.playing.is_some() {
        // Ao parar, o número continua de onde estava.
        ui.ctx().animate_value_with_time(id, sum as f32, 0.0);
    }
    let p = ui.painter();
    let rounds = run.rounds();
    let head = if w.playing.is_some() { format!("Tocando: {}", bits::lap_name(run, w.lap)) } else { "Dano por rotação".to_owned() };
    p.text(r.min, Align2::LEFT_TOP, head, bits::sans(FS_LABEL), MUTED);
    let text = if sum > 0.0 { bits::full(shown) } else { "—".into() };
    let mut size = 46.0;
    // Os dois números dividem a linha: o longo encolhe em vez de bater no vizinho.
    let one = (w.playing.is_none() && sum > 0.0).then(|| p.layout_no_wrap(bits::full(shown * rounds as f64), egui::FontId::new(30.0, theme::display()), STAR));
    let room = r.width() - one.as_ref().map_or(0.0, |g| g.size().x.max(60.0) + S5);
    let mut g = p.layout_no_wrap(text.clone(), egui::FontId::new(size, theme::display()), STAR);
    if g.size().x > room {
        size = (size * room / g.size().x).max(26.0).floor();
        g = p.layout_no_wrap(text.clone(), egui::FontId::new(size, theme::display()), STAR);
    }
    let gy = r.top() + 46.0 - g.size().y / 2.0;
    let nr = Rect::from_min_size(pos2(r.left() - 1.0, gy), g.size());
    let foot = nr.top() + g.rows.first().map_or(0.0, |x| x.glyphs.first().map_or(0.0, |c| c.pos.y));
    p.galley(nr.min, g, STAR);
    if let Some(g) = one {
        let x = nr.right() + S5;
        let up = g.rows.first().map_or(0.0, |x| x.glyphs.first().map_or(0.0, |c| c.pos.y));
        let or = Rect::from_min_size(pos2(x, foot - up), g.size());
        let text = g.text().to_owned();
        p.text(pos2(x + 1.0, r.top()), Align2::LEFT_TOP, format!("{rounds} rotações"), bits::sans(FS_LABEL), MUTED);
        p.galley(or.min, g, STAR);
        let mut tip = "O time joga a rotação 4 vezes seguidas, perto de 2 minutos de luta. A Outro da última pessoa chega à primeira, e o bônus de time de 30 s ou mais passa para a rotação seguinte.".to_owned();
        if run.laps.len() > 1 {
            tip += "\n";
            for i in 0..run.laps.len() {
                tip += &format!("\n{}: **{}**", bits::lap_name(run, i), bits::full(run.lap_total(i)));
            }
            tip += "\n\nA primeira rende menos: quem abre entra sem Intro, e nenhum bônus chega de antes.";
        }
        rich_tip(ui.interact(or, id.with("one"), Sense::hover()), None, &text, &tip, None);
    }
    let n = run.steps.len();
    rich_tip(
        ui.interact(nr, id.with("tip"), Sense::hover()),
        None,
        &text,
        &format!("A média de {rounds} rotações seguidas, o mesmo número que a planilha da comunidade publica. Cada golpe já conta a chance de crítico.\n\nNão é dano por segundo: o jogo não publica quanto dura cada animação."),
        None,
    );

    let mut c = ui.new_child(UiBuilder::new().scope_id(id.with("play")).max_rect(Rect::from_min_max(pos2(r.right() - 110.0, r.top() - FROM), pos2(r.right(), r.top() - FROM + 28.0))).layout(Layout::right_to_left(Align::Center)));
    let (glyph, word) = if st.play.is_some() { (theme::icon::PAUSE, "Parar") } else { (theme::icon::PLAY, "Tocar") };
    if action_tip(pill_small(&mut c, &with_icon(glyph, word), Btn::Ghost, n > 0), "Joga a rotação golpe a golpe", Some("Espaço")).clicked() {
        super::toggle_play(st, w.now);
    }

    // De quem são os golpes, como a planilha separa. O que os bônus de cada uma rendem fica na dica.
    let by = r.top() + 78.0;
    let bar = Rect::from_min_size(pos2(r.left(), by), vec2(r.width(), 6.0));
    ui.painter().rect_filled(bar, 3.0, CONTROL);
    let whole = if w.playing.is_some() { run.lap_total(w.lap) } else { sum }.max(1.0);
    let mut x = bar.left();
    let mut legend = pos2(r.left(), by + 14.0);
    for (o, m) in run.members.iter().enumerate().rev() {
        let t = if w.reduced || w.playing.is_some() { 0.0 } else { SETTLE };
        let f = ui.ctx().animate_value_with_time(id.with(("part", st.crew.sel, o)), (parts[o] / whole) as f32, t);
        let col = w.tint(m.id);
        let seg = Rect::from_min_size(pos2(x, bar.top()), vec2(bar.width() * f, bar.height()));
        if seg.width() > 0.5 {
            // Na ordem da coluna: quem fecha a rotação vem primeiro.
            let (head, last) = (o + 1 == run.members.len(), o == 0);
            let rad = |on: bool| if on { 3 } else { 0 };
            ui.painter().rect_filled(seg, CornerRadius { nw: rad(head), sw: rad(head), ne: rad(last), se: rad(last) }, col);
        }
        x = seg.right();
        let on = w.me().is_some_and(|p| p.id == m.id);
        let share = if sum > 0.0 { parts[o] / sum * 100.0 } else { 0.0 };
        let name = w.name(m.id).to_owned();
        let max = r.width() / run.members.len() as f32;
        let pct = ui.painter().layout_no_wrap(format!("{}%", bits::short(share)), bits::bold(FS_LABEL), STAR);
        let nw = ui.painter().layout_no_wrap(name.clone(), bits::sans(FS_LABEL), TEXT).size().x.min(max - pct.size().x - 26.0);
        let hit = Rect::from_min_size(legend, vec2(12.0 + nw + 5.0 + pct.size().x, 20.0));
        let resp = ui.interact(hit, id.with(("who", o)), Sense::click());
        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), QUICK);
        ui.painter().rect_filled(Rect::from_center_size(pos2(legend.x + 4.0, legend.y + 10.0), Vec2::splat(8.0)), 2.0, col);
        text_elided(ui.painter(), pos2(legend.x + 13.0, legend.y + 2.0), &name, bits::sans(FS_LABEL), mix(MUTED, STAR, hov.max(if on { 1.0 } else { 0.0 })), nw + 1.0);
        ui.painter().galley(pos2(legend.x + 13.0 + nw + 5.0, legend.y + 2.0), pct, STAR);
        legend.x = hit.right() + S3;
        let own = run.dealt()[o];
        let per = |v: f64| bits::dmg(v / rounds as f64);
        let tip = format!("Golpes dela, por rotação: **{}**.\nRepartindo o que os bônus de cada uma rendem nas outras: **{}**.", per(own), per(report.credit[o]));
        if rich_tip(resp, None, &name, &tip, None).clicked() {
            if let Some(s) = w.slot_of(m.id) {
                st.play = None;
                st.select(st.crew.sel, s);
            }
        }
    }

    // Sem colega, metade do que a ficha promete não acontece: a tela diz isso ao lado do número.
    if run.alone() {
        let lr = Rect::from_min_max(pos2(legend.x, legend.y), pos2(r.right(), legend.y + 20.0));
        text_elided(ui.painter(), pos2(lr.left(), lr.top() + 2.0), "Sem colegas: sem Intro, Outro nem Uníssono", bits::sans(FS_LABEL), MUTED, lr.width());
        rich_tip(ui.interact(lr, id.with("alone"), Sense::hover()), None, "Sem colegas", "Intro, Outro e Uníssono só acontecem na troca de personagem. A Ruptura de Sintonia também fica de fora: a medida de uma por rotação é a de um time de três. Ponha os colegas para ver o dano de uma luta de verdade.", None);
    }

    // O alvo.
    let mut c = ui.new_child(UiBuilder::new().scope_id(id.with("foe")).max_rect(Rect::from_min_size(pos2(r.left(), r.bottom() - 22.0), vec2(r.width(), 22.0))).layout(Layout::left_to_right(Align::Center)));
    c.spacing_mut().item_spacing.x = 4.0;
    let base = tethys_calc::formula::Enemy::default();
    let word = |ui: &mut egui::Ui, t: &str| {
        ui.label(RichText::new(t).size(FS_LABEL).color(MUTED));
    };
    word(&mut c, "Inimigo Nv.");
    let mut v = w.foe.level as f64;
    if bits::field(&mut c, id.with("foe_level"), &mut v, Field::int(1, 150).size(FS_LABEL).edited(w.foe.level != base.level)).changed() {
        w.foe.level = v as u32;
    }
    c.add_space(S2);
    word(&mut c, "Resistência");
    let mut v = w.foe.res;
    let f = Field { range: (-100.0, 200.0), ..Field { unit: Unit::Pct, ..Field::pct(200.0) } };
    let res = bits::field(&mut c, id.with("foe_res"), &mut v, f.size(FS_LABEL).edited(w.foe.res != base.res));
    if res.changed() {
        w.foe.res = (v * 10.0).round() / 10.0;
    }
    action_tip(res, "Resistência do alvo ao elemento de cada golpe. O jogo não mostra a de cada inimigo; as contas da comunidade usam nível 100 e 20%.", None);
    if w.foe != base && link(&mut c, "Voltar ao comum").clicked() {
        w.foe = base;
    }
    if st.rival.is_none() && w.foe == base && action_tip(link(&mut c, "Escolher inimigo"), "Veja se ele resiste ao dano do seu time", None).clicked() {
        cx.actions.push(Action::Go(View::Monsters));
    }
}

fn ruler(ui: &mut egui::Ui, cx: &Ctx, w: &mut Work, r: Rect) {
    let (Some(focus), Some(es), Some(pid)) = (w.focus.clone(), w.es, w.me().map(|p| p.id)) else { return };
    let id = Id::unique("calc_ruler");
    let now = w.report.total;
    let per = w.report.run.rounds() as f64;
    let best = w.best.clone();
    let top = best.as_ref().map_or(0.0, |b| b.perfect).max(now).max(focus.guide.unwrap_or(0.0));
    let span = (top - focus.bare).max(1.0);
    let at = |v: f64| ((v - focus.bare) / span).clamp(0.0, 1.0) as f32;
    let name = w.name(pid).to_owned();
    let p = ui.painter();
    let head = p.text(r.min, Align2::LEFT_TOP, format!("Ecos de {name}"), bits::bold(FS_LABEL), STAR);
    if best.is_some() {
        text_elided(p, pos2(head.right() + S2, r.top()), &format!("{}% do que estes ecos podem dar", bits::short((at(now) * 100.0) as f64)), bits::sans(FS_LABEL), MUTED, r.right() - head.right() - S2);
    }
    let bar = Rect::from_min_size(pos2(r.left(), r.top() + 28.0), vec2(r.width(), 14.0));
    p.rect_filled(bar, 2.0, CONTROL);
    let t = if w.reduced || ui.input(|i| i.pointer.any_down()) { 0.0 } else { SETTLE };
    let f = ui.ctx().animate_value_with_time(id.with(pid), at(now), t);
    let tint = w.tint(pid);
    let p = ui.painter();
    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f, bar.height())), 2.0, mix(CONTROL, tint, 0.62));
    let x = bar.left() + bar.width() * f;
    p.vline(x.clamp(bar.left() + 1.0, bar.right() - 1.0), bar.y_range().expand(3.0), Stroke::new(3.0, STAR));

    // Embaixo: de onde sai, o guia e o teto. O do guia cede quando não cabe.
    let y = bar.bottom() + 8.0;
    let label = |p: &egui::Painter, a: &str, v: f64| {
        let mut j = egui::text::LayoutJob::default();
        let f = |font, color| egui::TextFormat { font_id: font, color, ..Default::default() };
        j.append(a, 0.0, f(bits::sans(FS_LABEL), MUTED));
        j.append(&bits::dmg(v / per), 5.0, f(bits::bold(FS_LABEL), TEXT));
        p.layout_job(j)
    };
    let a = label(p, "Sem ecos", focus.bare);
    let ax = r.left() + a.size().x;
    p.galley(pos2(r.left(), y), a, TEXT);
    let mut bx = r.right();
    if let Some(b) = &best {
        let g = label(p, "Perfeito", b.perfect);
        bx -= g.size().x;
        p.galley(pos2(bx, y), g, TEXT);
    }
    let mut tips = format!("Sem ecos: **{}**", bits::full(focus.bare / per));
    if let Some(v) = focus.guide {
        let gx = bar.left() + bar.width() * at(v);
        p.vline(gx, bar.y_range(), Stroke::new(1.0, with_alpha(STAR, 0.55)));
        let g = label(p, "Guia", v);
        let half = g.size().x / 2.0;
        let (lo, hi) = (ax + S3 + half, bx - S3 - half);
        if lo <= hi {
            p.galley(pos2(gx.clamp(lo, hi) - half, y), g, TEXT);
        }
        tips += &format!("\nEcos do guia com cinco sorteios medianos: **{}**", bits::full(v / per));
    }
    tips += &format!("\nAgora: **{}**", bits::full(now / per));
    if let Some(b) = &best {
        tips += &format!("\nPerfeito: **{}**, com o melhor atributo principal e os cinco melhores sorteios no máximo, nestas sonatas e nestes custos.", bits::full(b.perfect / per));
    }
    rich_tip(ui.interact(bar.expand2(vec2(0.0, 6.0)), id.with("tip"), Sense::hover()), None, "Dano por rotação conforme os ecos", &tips, None);

    let row = Rect::from_min_size(pos2(r.left(), r.top() + 78.0), vec2(r.width(), 32.0));
    let filled = w.me().is_some_and(|p| p.d.slots.iter().any(|s| !s.subs.is_empty()));
    if !filled && focus.guide.is_some() {
        let mut c = ui.new_child(UiBuilder::new().scope_id(id.with("fill")).max_rect(row).layout(Layout::left_to_right(Align::Center)));
        c.spacing_mut().item_spacing.x = S2;
        let b = pill_small(&mut c, "Preencher com sorteios medianos", Btn::Ghost, true);
        if action_tip(b, "O guia não diz os sorteios. Isto põe os cinco que mais rendem em cada eco, no valor do meio, para a conta não sair baixa demais.", None).clicked() {
            fill(w);
        }
        let m = c.max_rect();
        text_elided(c.painter(), pos2(c.cursor().left(), m.center().y - 8.0), "o guia não traz os sorteios", bits::sans(FS_LABEL), MUTED, m.right() - c.cursor().left());
        return;
    }
    match best.as_ref().map(|b| b.swap.clone()) {
        Some(Some(s)) => {
            if swap_chip(ui, cx, w, &s, row) {
                if let Some(p) = w.me_mut() {
                    let open = es.open_subs(p.d.slots.get(s.slot).map_or(0, |x| x.level));
                    apply(&mut p.d, &s, open);
                }
            }
        }
        Some(None) => {
            ui.painter().text(pos2(row.left(), row.center().y), Align2::LEFT_CENTER, "Nenhuma troca de um atributo só rende mais", bits::sans(FS_LABEL), MUTED);
        }
        None => {}
    }
}

/// Cinco sorteios medianos em cada eco que ainda não tem nenhum.
pub fn fill(w: &mut Work) {
    let Some(es) = w.es else { return };
    let report = w.report.clone();
    let slot = w.slot;
    if let Some(p) = w.people[slot].as_mut() {
        super::model::fill_subs(&w.lab.dex, es, &report.team, p.id, &mut p.d);
    }
}

fn swap_chip(ui: &mut egui::Ui, cx: &Ctx, w: &Work, s: &Swap, row: Rect) -> bool {
    let Some(slot) = w.me().and_then(|p| p.d.slots.get(s.slot)) else { return false };
    let font = bits::sans(FS_LABEL);
    let from = s.out.as_deref().map_or("Vazio".to_owned(), |k| bits::sub_name(w.lib, k));
    let to = format!("{} {}", bits::sub_name(w.lib, &s.key), bits::stat_value(&s.key, s.value));
    let mut j = egui::text::LayoutJob::default();
    let f = |font_id, color| egui::TextFormat { font_id, color, valign: Align::Center, ..Default::default() };
    j.append(&from, 0.0, f(font.clone(), MUTED));
    j.append(theme::icon::ARROW_RIGHT, 6.0, f(egui::FontId::new(FS_LABEL, theme::icons()), FAINT));
    j.append(&to, 6.0, f(bits::bold(FS_LABEL), STAR));
    j.append(&bits::gain(s.gain), 8.0, f(bits::bold(FS_LABEL), CALM));
    j.wrap = egui::text::TextWrapping::truncate_at_width(row.width() - 48.0);
    let g = ui.painter().layout_job(j);
    let r = Rect::from_min_size(row.min, vec2(g.size().x + 48.0, row.height()));
    let resp = ui.interact(r, Id::unique("calc_swap"), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), QUICK);
    let p = ui.painter();
    p.rect(r, R_CONTROL, with_alpha(STAR, 0.03 + 0.05 * hov), Stroke::new(1.0, mix(LINE_STRONG, with_alpha(STAR, 0.5), hov)), egui::StrokeKind::Inside);
    let ar = Rect::from_center_size(pos2(r.left() + 19.0, r.center().y), Vec2::splat(24.0));
    let icon = slot.echo.and_then(|e| w.lib.echo(e)).and_then(|e| e.icon.as_deref()).or_else(|| slot.sonata.and_then(|x| w.lib.sonata(x)).and_then(|x| x.icon.as_deref()));
    if let Some(i) = icon {
        bits::medal(ui, cx.store, i, ar, CONTROL, Color32::WHITE);
    }
    ui.painter().galley(pos2(r.left() + 38.0, r.center().y - g.size().y / 2.0), g, TEXT);
    let left = row.right() - r.right() - S2;
    if left > 150.0 {
        ui.painter().text(pos2(r.right() + S2, r.center().y), Align2::LEFT_CENTER, "a troca que mais rende", font, MUTED);
    }
    crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Trocar {from} por {to}")));
    let what = if s.main { "o atributo principal" } else { "um sorteio" };
    action_tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), &format!("Troca {what} do eco {}, no valor do meio. Clique para aplicar.", s.slot + 1), None).clicked()
}

fn apply(d: &mut draft::Draft, s: &Swap, open: usize) {
    let code = format!("eco{}.m", s.slot);
    let Some(x) = d.slots.get_mut(s.slot) else { return };
    if s.main {
        x.main = Some(s.key.clone());
        d.tweaks.remove(&code);
        return;
    }
    let new = draft::Sub { key: s.key.clone(), value: Some(s.value) };
    let at = match &s.out {
        Some(k) => x.subs.iter().position(|y| y.key == *k),
        None => x.subs.iter().take(open).position(|y| y.key.is_empty() || y.value.is_none()),
    };
    match at {
        Some(i) => x.subs[i] = new,
        None => x.subs.push(new),
    }
}

#[cfg(test)]
mod tests {
    use super::draft::{Draft, Slot, Sub};
    use super::*;

    #[test]
    fn aplicar_a_troca() {
        let sub = |k: &str, v| Sub { key: k.into(), value: v };
        let mut d = Draft { slots: vec![Slot { subs: vec![sub("10007", Some(40.0)), sub("", None), sub("9%", Some(15.0))], ..Default::default() }], ..Default::default() };
        let mut s = Swap { slot: 0, main: false, out: Some("10007".into()), key: "8%".into(), value: 7.5, gain: 0.03 };
        apply(&mut d, &s, 5);
        assert_eq!(d.slots[0].subs[0], sub("8%", Some(7.5)));
        // Num lugar vazio, entra nele antes de crescer a lista.
        s = Swap { out: None, key: "11%".into(), ..s };
        apply(&mut d, &s, 5);
        assert_eq!((d.slots[0].subs.len(), d.slots[0].subs[1].key.as_str()), (3, "11%"));
        d.tweaks.insert("eco0.m".into(), Default::default());
        s = Swap { main: true, key: "9%".into(), ..s };
        apply(&mut d, &s, 5);
        assert_eq!((d.slots[0].main.as_deref(), d.tweaks.len()), (Some("9%"), 0));
    }
}
