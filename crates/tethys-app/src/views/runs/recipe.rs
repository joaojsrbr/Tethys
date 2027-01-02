//! A receita: a luta escrita como sequência, para ler sem assistir. Cada volta é uma seção que abre e
//! fecha; dentro dela, uma linha por entrada em campo, com os comandos na ordem
//! ([`tethys_sync::run::Run::recipe`]).

use super::*;
use tethys_sync::run::{Entry, Lap, Move};

/// Voltas à vista antes do "Mostrar todas".
const FEW: usize = 8;
/// Um comando: o ícone e, ao lado, quantos golpes ou quanto segurou.
const ICON: f32 = 26.0;
const LINE: f32 = 32.0;
/// Com isto de largura cabem o nome de quem entrou e a diferença para a volta mais rápida.
const ROOMY: f32 = 620.0;
const NAME_W: f32 = 120.0;
/// Diferença de tempo que vale mostrar (ms): abaixo disso é só o dedo.
const WORTH: u32 = 300;

fn len(l: &Lap) -> u32 {
    l.to - l.from
}

/// O que vai ao lado do ícone.
fn amount(m: &Move) -> String {
    match m {
        m if m.hold > 0 => format!("{:.1} s", m.hold as f32 / 1_000.0).replace('.', ","),
        m if m.n > 1 => format!("×{}", m.n),
        _ => String::new(),
    }
}

/// "Ataque, 4 vezes, em 1:02".
fn spoken(m: &Move) -> String {
    let name = input::def(m.cmd).name;
    let how = match m {
        m if m.hold > 0 => format!(", segurado por {}", secs(m.hold)),
        m if m.n > 1 => format!(", {} vezes", m.n),
        _ => String::new(),
    };
    format!("{name}{how}, em {}", clock(m.t as i64))
}

/// O painel. Mexe no instante e no toque da luta aberta.
pub(super) fn panel(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, it: &Item, o: &mut Open, want: &mut Option<Target>) {
    let laps = &it.stats.laps;
    let whole = laps.iter().enumerate().filter(|(_, l)| l.whole);
    let best = whole.clone().min_by_key(|(_, l)| len(l)).map(|(i, _)| i);
    let worst = whole.clone().max_by_key(|(_, l)| len(l)).map(|(i, _)| i).filter(|_| whole.count() > 2);
    let opened = o.laps.get_or_insert_with(|| best.into_iter().collect()).clone();
    // O que aconteceu antes da primeira volta entra nela.
    let inside = |i: usize| {
        let from = if i == 0 { 0 } else { laps[i].from };
        let a = it.recipe.partition_point(|e| e.from < from);
        a..it.recipe.partition_point(|e| e.from < laps[i].to)
    };
    let model: &[Entry] = best.map_or(&[], |b| &it.recipe[inside(b)]);
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = S1;
        ui.label(theme::title("Receita", FS_CONTROL));
        let sub = if laps.is_empty() {
            "Uma linha por entrada em campo, com os comandos na ordem. Clique para ver o momento."
        } else {
            "Uma linha por entrada em campo, com os comandos na ordem. A volta fecha quando quem abriu a luta retorna depois de todos jogarem."
        };
        ui.add(egui::Label::new(RichText::new(sub).color(MUTED).size(FS_LABEL)).wrap());
        ui.add_space(S2);
        if laps.is_empty() {
            for e in &it.recipe {
                entry(ui, cx, lib, it, o, e, None);
            }
            return;
        }
        let shown = if o.all_laps { laps.len() } else { FEW.min(laps.len()) };
        for (i, l) in laps[..shown].iter().enumerate() {
            let open = opened.contains(&i);
            let note = match len(l) {
                _ if !l.whole => "incompleta".to_owned(),
                _ if best == Some(i) && laps.len() > 2 => "a mais rápida".into(),
                d if best.is_some_and(|b| b != i) => {
                    let by = diff(d, len(&laps[best.unwrap_or(i)]));
                    if worst == Some(i) { format!("{by}, a mais lenta") } else { by }
                }
                _ => String::new(),
            };
            let narrow = ui.available_width() < ROOMY;
            let mut target = false;
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = S3;
                target = !narrow && as_target(ui, l);
                if header(ui, o, i, l, laps, open, &note, best == Some(i)) {
                    let set = o.laps.get_or_insert_default();
                    if !set.remove(&i) {
                        set.insert(i);
                    }
                }
            });
            if open {
                for (k, e) in it.recipe[inside(i)].iter().enumerate() {
                    let rival = model.get(k).filter(|m| m.slot == e.slot && best != Some(i) && l.whole);
                    entry(ui, cx, lib, it, o, e, rival);
                }
                if narrow {
                    ui.add_space(S1);
                    target = as_target(ui, l);
                }
                ui.add_space(S3);
            }
            if target {
                *want = Some(Target { name: format!("{}, volta {}", it.title, i + 1), repeat: true, ..Target::from_run(&it.run, l.from, l.to) });
            }
        }
        if laps.len() > FEW && pill(ui, &if o.all_laps { "Mostrar menos".to_owned() } else { format!("Mostrar as {} voltas", laps.len()) }, Btn::Ghost, true).clicked() {
            o.all_laps = !o.all_laps;
        }
    });
}

fn as_target(ui: &mut egui::Ui, l: &Lap) -> bool {
    let tip = if l.whole { "O overlay mostra esta volta, repetindo" } else { "A luta acabou antes de esta volta fechar" };
    action_tip(pill(ui, "Usar como alvo", Btn::Ghost, l.whole), tip, None).clicked()
}

/// A linha de uma volta: quanto durou, contra a mais rápida. `true`: abrir ou fechar.
#[allow(clippy::too_many_arguments)]
fn header(ui: &mut egui::Ui, o: &Open, i: usize, l: &Lap, laps: &[Lap], open: bool, note: &str, best: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    let now = o.t >= l.from as f64 && o.t < l.to as f64;
    let p = ui.painter();
    p.rect_filled(r, R_CONTROL, with_alpha(STAR, 0.05 * hov + if now { 0.04 } else { 0.0 }));
    let y = r.center().y;
    let turn = ui.ctx().animate_bool_with_time(resp.id.with("abre"), open, crate::motion::QUICK);
    theme::icon_rotated(p, pos2(r.left() + 14.0, y), theme::icon::CHEVRON_RIGHT, 14.0, mix(MUTED, STAR, hov), turn * std::f32::consts::FRAC_PI_2);
    p.text(pos2(r.left() + 30.0, y), Align2::LEFT_CENTER, format!("Volta {}", i + 1), FontId::proportional(FS_CONTROL), if now { STAR } else { TEXT });
    p.text(pos2(r.left() + 150.0, y), Align2::RIGHT_CENTER, secs(len(l)), FontId::new(FS_CONTROL, theme::strong()), STAR);
    let g = p.layout_no_wrap(note.to_owned(), FontId::proportional(FS_LABEL), MUTED);
    let bar = Rect::from_min_max(pos2(r.left() + 150.0 + S4, y - 3.0), pos2(r.right() - 150.0, y + 3.0));
    if bar.width() > 40.0 {
        let top = laps.iter().map(len).max().unwrap_or(1).max(1);
        p.rect_filled(bar, 3.0, with_alpha(STAR, 0.06));
        let color = with_alpha(STAR, if !l.whole { 0.2 } else if best { 0.85 } else { 0.45 });
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * len(l) as f32 / top as f32, bar.height())), 3.0, color);
    }
    p.galley(pos2(r.right() - S2 - g.size().x, y - g.size().y / 2.0), g, MUTED);
    crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Uma entrada em campo. Clicar num comando vai para ele; no resto da linha, para o começo dela.
/// `rival`: a mesma entrada na volta mais rápida.
#[allow(clippy::too_many_arguments)]
fn entry(ui: &mut egui::Ui, cx: &mut Ctx, lib: &Library, it: &Item, o: &mut Open, e: &Entry, rival: Option<&Entry>) {
    let w = ui.available_width();
    let roomy = w >= ROOMY;
    let (name, color, icon) = who_in(lib, &it.run, e.slot);
    let p = ui.painter().clone();
    let x0 = S2 + 28.0 + S3 + if roomy { NAME_W } else { 0.0 };
    let right = if roomy { 138.0 } else { 62.0 };
    // Cada comando no seu lugar, quebrando a linha quando não cabe.
    let mut at = vec2(x0, 0.0);
    let cells: Vec<(Vec2, f32, Arc<egui::Galley>)> = e
        .moves
        .iter()
        .map(|m| {
            let g = p.layout_no_wrap(amount(m), FontId::proportional(FS_LABEL), TEXT);
            let cw = ICON + if g.size().x > 0.0 { g.size().x + 5.0 } else { 0.0 };
            if at.x > x0 && at.x + cw > w - right {
                at = vec2(x0, at.y + LINE);
            }
            let c = (at, cw, g);
            at.x += cw + S2;
            c
        })
        .collect();
    let (r, resp) = ui.allocate_exact_size(vec2(w, at.y + LINE + S2), Sense::click());
    if !ui.is_rect_visible(r) {
        return;
    }
    let now = o.t >= e.from as f64 && o.t < e.to as f64;
    let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), crate::motion::QUICK);
    p.rect_filled(r, R_CONTROL, with_alpha(STAR, 0.04 * hov + if now { 0.06 } else { 0.0 }));
    let cy = r.top() + S1 + LINE / 2.0;
    avatar(ui, cx.store, Rect::from_center_size(pos2(r.left() + S2 + 14.0, cy), Vec2::splat(28.0)), icon.as_deref(), color);
    if roomy {
        text_elided(&p, pos2(r.left() + S2 + 28.0 + S3, cy - 8.0), &name, FontId::proportional(FS_CONTROL), if now { STAR } else { TEXT }, NAME_W - S3);
    }
    let id = e.slot.map_or(0, |n| it.run.team[n as usize]);
    // O último que já aconteceu, enquanto a luta está nesta linha.
    let last = now.then(|| e.moves.iter().rposition(|m| m.t as f64 <= o.t)).flatten();
    let mouse = resp.hover_pos();
    let mut over = None;
    for (i, (m, (at, cw, g))) in e.moves.iter().zip(&cells).enumerate() {
        let min = r.min + *at + vec2(0.0, S1);
        let c = min + vec2(ICON / 2.0, LINE / 2.0);
        command(ui, cx, lib, id, m.cmd, c, color, 1.0);
        let hit = Rect::from_min_size(min, vec2(*cw, LINE));
        let on = mouse.is_some_and(|q| hit.expand2(vec2(S2 / 2.0, 0.0)).contains(q));
        if on {
            over = Some(m);
        }
        if on || last == Some(i) {
            p.circle_stroke(c, ICON / 2.0 + 1.0, Stroke::new(1.5, STAR));
        }
        p.galley(pos2(c.x + ICON / 2.0 + 5.0, c.y - g.size().y / 2.0), g.clone(), TEXT);
    }
    if e.moves.is_empty() {
        p.text(pos2(r.left() + x0, cy), Align2::LEFT_CENTER, "Só passou", FontId::proportional(FS_LABEL), MUTED);
    }
    let ms = e.to - e.from;
    p.text(pos2(r.right() - S2, cy), Align2::RIGHT_CENTER, secs(ms), FontId::proportional(FS_CONTROL), if now { STAR } else { TEXT });
    if let Some(d) = rival.map(|x| x.to - x.from).filter(|d| roomy && d.abs_diff(ms) >= WORTH) {
        p.text(pos2(r.right() - 70.0, cy), Align2::RIGHT_CENTER, diff(ms, d), FontId::proportional(FS_LABEL), MUTED);
    }
    crate::motion::focus_ring(ui, &resp, r, R_CONTROL);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let tip = over.map_or_else(|| format!("{name} entrou em {}", clock(e.from as i64)), spoken);
    if action_tip(resp, &tip, None).clicked() {
        (o.t, o.playing) = (over.map_or(e.from, |m| m.t) as f64, true);
    }
}
