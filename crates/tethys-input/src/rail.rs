//! O **trilho** da linha do tempo: uma linha fina com o "agora" na direita. Habilidades e trocas são
//! nós redondos (como os botões de habilidade do HUD do jogo) com o ícone de quem estava em campo; o
//! ataque, que se repete o tempo todo, tem a faixa dele embaixo. Da troca em diante o trilho fica na
//! cor do elemento de quem entrou.
//!
//! O lugar de tudo é sempre o do tempo: de dois comandos quase juntos, um sobe, e nenhum é empurrado
//! para trás. Uma série de toques é uma faixa com um risco por toque e o nó na ponta, que fica no
//! "agora" enquanto a pessoa aperta; segurar é uma faixa cheia, que cresce até soltar.

use crate::draw::{alpha, badge, ease_out, mix, smoothstep, strong, Look, BASE, STAR};
use crate::input::{Device, Live};
use crate::team::Team;
use crate::timeline::{empty_hint, gap_text, items, node, portrait, pulse, tip, track, vignette, Chip, Face, Item, ENTER_MS};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Rect, Stroke, Vec2};

/// Pontos por segundo: a largura do trilho diz quantos segundos aparecem.
pub const PX_PER_S: f32 = 84.0;
const PAD_L: f32 = 28.0;
/// À direita do "agora": meio nó, para o que acabou de ser apertado não ser cortado.
pub const PAD_R: f32 = 24.0;
pub const H: f32 = 106.0;
/// Altura do trilho dentro da área: em cima dele cabe um nó levantado, com a tecla.
const RAIL_Y: f32 = 54.0;
const NODE_R: f32 = 17.0;
const PORTRAIT_R: f32 = 21.0;
/// O nó que divide o lugar com outro sobe isto, e fica um pouco menor.
const LIFT: f32 = 31.0;
const LIFT_R: f32 = 14.0;
/// A faixa do ataque, abaixo do trilho.
const LANE_Y: f32 = 38.0;
const LANE_R: f32 = 10.0;
/// O menor espaço entre dois nós na mesma altura.
const NODE_GAP: f32 = 4.0;

pub fn size(secs: f32) -> Vec2 {
    vec2(PAD_L + secs * PX_PER_S + PAD_R, H)
}

/// Quantos segundos cabem num trilho dessa largura.
pub fn secs(width: f32) -> f32 {
    (width - PAD_L - PAD_R) / PX_PER_S
}

// ---------------------------------------------------------------------------
// Lugar de cada um
// ---------------------------------------------------------------------------

fn radius(it: &Item) -> f32 {
    match it {
        Item::Switch(..) => PORTRAIT_R,
        Item::Press(c) if c.attack() => LANE_R,
        Item::Press(_) => NODE_R,
    }
}

/// Quando `old` e `new` (que começou depois) passam a ocupar o mesmo lugar no trilho, se passam.
fn meet(old: &Item, new: &Item) -> Option<i64> {
    let need = ((radius(old) + radius(new) + NODE_GAP) * 1_000.0 / PX_PER_S) as i64;
    let edge = new.t0() - need;
    let at = match old {
        Item::Switch(t, ..) => Some(*t).filter(|t| *t > edge),
        Item::Press(c) if c.s.hold => Some(c.s.end).filter(|t| *t > edge),
        Item::Press(c) => c.s.taps.iter().copied().find(|t| *t > edge),
    };
    at.map(|t| t.max(new.t0()))
}

/// Desde quando cada item está levantado, para dar lugar a outro. A troca nunca sobe: é ela que
/// muda a cor do trilho. Entre dois comandos, sobe o mais novo.
fn lifts(list: &[Item]) -> Vec<Option<i64>> {
    let mut up: Vec<Option<i64>> = vec![None; list.len()];
    for (i, it) in list.iter().enumerate() {
        if !matches!(it, Item::Press(c) if !c.attack()) {
            continue;
        }
        let over = |(k, o): (usize, &Item)| match o {
            Item::Switch(..) if k < i => meet(o, it),
            Item::Switch(..) => meet(it, o),
            // Um que já tinha subido não ocupa o trilho.
            Item::Press(c) if k < i && !c.attack() && up[k].is_none_or(|t| t > it.t0()) => meet(o, it),
            Item::Press(_) => None,
        };
        up[i] = list.iter().enumerate().filter_map(over).min();
    }
    up
}

// ---------------------------------------------------------------------------
// Peças
// ---------------------------------------------------------------------------

/// Faixa de pontas redondas entre `x0` e `x1`. De `fade.1` a `fade.0` ela some, em vez de acabar
/// cortada na esquerda do trilho.
fn ribbon(p: &Painter, (x0, x1): (f32, f32), y: f32, h: f32, color: Color32, fade: (f32, f32)) {
    const CAP: usize = 6;
    let edge = |x: f32| ((x - fade.0) / (fade.1 - fade.0)).clamp(0.0, 1.0);
    let turn = |i: usize| (i as f32 / CAP as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
    // (x, meia altura)
    let mut cols: Vec<(f32, f32)> = (0..=CAP).map(|i| (x0 - h * turn(i).1, h * turn(i).0)).collect();
    cols.extend([fade.0, fade.1].into_iter().filter(|x| *x > x0 && *x < x1).map(|x| (x, h)));
    cols.extend((0..=CAP).map(|i| (x1 + h * turn(i).0, h * turn(i).1)));
    let mut mesh = egui::Mesh::default();
    for (x, half) in cols {
        // A beirada de meio ponto é o que não deixa a borda serrilhar.
        let inner = (half - 0.5).max(0.0);
        let c = alpha(color, edge(x));
        for (dy, c) in [(-half - 0.5, Color32::TRANSPARENT), (-inner, c), (inner, c), (half + 0.5, Color32::TRANSPARENT)] {
            mesh.colored_vertex(pos2(x, y + dy), c);
        }
    }
    for i in 0..mesh.vertices.len() as u32 / 4 - 1 {
        for j in 0..3 {
            let a = i * 4 + j;
            mesh.add_triangle(a, a + 1, a + 4);
            mesh.add_triangle(a + 1, a + 5, a + 4);
        }
    }
    p.add(mesh);
}

/// Onde um item fica: começo e nó, a altura e o tamanho do nó.
#[derive(Clone, Copy)]
struct Spot {
    x0: f32,
    /// O nó; na faixa de segurar, o fim dela (o nó fica no começo).
    x1: f32,
    y: f32,
    r: f32,
    /// 0 no trilho, 1 levantado.
    up: f32,
}

/// Texto com contorno escuro: dá para ler por cima de uma tela branca.
fn outlined(p: &Painter, at: egui::Pos2, g: std::sync::Arc<egui::Galley>, color: Color32, a: f32) {
    for d in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
        p.galley(at + d, g.clone(), alpha(BASE, 0.6 * a));
    }
    p.galley(at, g, alpha(color, a));
}

/// Um comando: a faixa (dos toques ou do tempo segurado) e o nó. `free`: até onde o "×n" do ataque
/// pode ir para a esquerda.
#[allow(clippy::too_many_arguments)]
fn press(p: &Painter, c: &Chip, s: Spot, x_of: &dyn Fn(i64) -> f32, free: f32, fade: (f32, f32), a: f32, enter: f32, team: &Team, look: &Look) {
    let color = look.color(team, c.first.slot);
    let face = Face::of(c.first, team);
    let lane = c.attack();
    let text = |t: String, size: f32| p.layout_no_wrap(t, FontId::new(size, strong()), Color32::PLACEHOLDER);
    let nx = if c.s.hold { s.x0 } else { s.x1 };
    let count = (c.s.n() > 1).then(|| format!("×{}", c.s.n()));
    if c.s.hold {
        let h = if lane { 8.0 } else { s.r * 0.66 };
        ribbon(p, (s.x0, s.x1), s.y, h + 2.0, alpha(BASE, 0.55 * a), fade);
        ribbon(p, (s.x0, s.x1), s.y, h, alpha(mix(BASE, color, 0.6), 0.97 * a), fade);
        if c.open {
            p.circle_filled(pos2(s.x1, s.y), 4.0, alpha(STAR, a));
        }
        // Quanto tempo segurou, assim que a faixa abre.
        let (lo, hi) = (s.x0 + s.r + 2.0, s.x1 + h - if c.open { 14.0 } else { 4.0 });
        let g = text(gap_text(c.dur()), if lane { 11.0 } else { 12.0 });
        if g.size().x <= hi - lo {
            p.galley(pos2((lo + hi) / 2.0, s.y) - g.size() / 2.0, g, alpha(STAR, a));
        }
    } else if c.s.n() > 1 {
        let h = if lane { 6.0 } else { 5.0 };
        ribbon(p, (s.x0, s.x1), s.y, h + 2.0, alpha(BASE, 0.5 * a), fade);
        ribbon(p, (s.x0, s.x1), s.y, h, alpha(mix(BASE, color, 0.34), 0.95 * a), fade);
        // Quantos ataques: dentro da faixa, junto do nó; curta demais, antes dela.
        let mut skip = (nx, nx);
        if let Some(t) = count.clone().filter(|_| lane) {
            let g = text(t, 11.0);
            let w = g.size().x;
            let inside = nx - s.r - 4.0 - w;
            let x = if inside > s.x0 + 2.0 { inside } else { s.x0 - h - 5.0 - w };
            if x >= free {
                skip = (x - 3.0, x + w + 3.0);
                outlined(p, pos2(x, s.y - g.size().y / 2.0), g, STAR, a * ((x - fade.0) / 24.0).clamp(0.0, 1.0));
            }
        }
        for t in &c.s.taps {
            let x = x_of(*t);
            if x > fade.0 && x < nx && !(skip.0..=skip.1).contains(&x) {
                let k = ((x - fade.0) / (fade.1 - fade.0)).clamp(0.0, 1.0);
                p.vline(x, s.y - h + 1.5..=s.y + h - 1.5, Stroke::new(1.5, alpha(mix(color, STAR, 0.5), 0.85 * k * a)));
            }
        }
    }
    let nc = pos2(nx, s.y);
    let na = a * ((nx - fade.0) / (fade.1 - fade.0)).clamp(0.0, 1.0);
    // Levantado, um fio liga o nó ao lugar dele no trilho.
    if s.up > 0.01 {
        let foot = s.y + LIFT * s.up;
        p.vline(nx, s.y + s.r..=foot, Stroke::new(1.5, alpha(mix(color, STAR, 0.25), 0.8 * na)));
    }
    // A repetição pulsa no mesmo nó.
    pulse(p, nc, s.r, color, look.now - c.s.t1(), na);
    node(p, nc, s.r * (0.6 + 0.4 * enter), color, face, na);
    if lane {
        return;
    }
    // Levantado, a tecla vai para cima e a contagem para o lado: embaixo está o vizinho.
    let high = s.up > 0.5;
    if !matches!(face, Face::Cap(_)) {
        badge(p, nc + vec2(0.0, (s.r + 1.0) * if high { -1.0 } else { 1.0 }), c.first.cap, color, na);
    }
    if let Some(t) = count {
        badge(p, nc + if high { vec2(s.r + 10.0, -2.0) } else { vec2(s.r * 0.8, -s.r * 0.85) }, &t, color, na);
    }
}

// ---------------------------------------------------------------------------
// O trilho
// ---------------------------------------------------------------------------

/// Trilho horizontal; devolve true enquanto algo se mexe nele.
pub fn rail(p: &Painter, rect: Rect, l: &Live, team: &Team, only: Option<Device>, span_ms: i64, look: &Look) -> bool {
    let Look { a, now, .. } = *look;
    let list = items(l, only, now - span_ms, now);
    let newest_age = list.iter().map(|i| now - i.end()).min().unwrap_or(i64::MAX);
    // O trilho aparece com o primeiro comando e some depois do último.
    let life = if look.empty.is_some() { 1.0 } else { 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, newest_age as f32) };
    let a_all = a * life;
    if a_all <= 0.01 {
        return false;
    }
    let rail_y = rect.top() + RAIL_Y;
    let x_now = rect.right() - PAD_R;
    let x_left = rect.left() + 6.0;
    let fade = (x_left, x_left + 50.0);
    let x_of = |t: i64| x_now - (now - t) as f32 * PX_PER_S / 1_000.0;
    // A sombra acaba junto do "agora", sem vazar para o que está ao lado.
    let shade = Rect::from_min_max(rect.min - vec2(0.0, 6.0), pos2(x_now + 10.0, rect.bottom() + 6.0));
    vignette(p, shade, look.back * a_all, (130.0, 60.0), rect.height() * 0.42);

    // O trilho em trechos de 6 pt: a cor é a de quem estava em campo ali, e a ponta esquerda some.
    let mut x = x_left;
    while x < x_now {
        let x1 = (x + 6.0).min(x_now);
        let before = list.partition_point(|i| x_of(i.t0()) <= x1);
        let (color, k) = track(look, team, before.checked_sub(1).and_then(|i| list[i].slot()));
        let edge = ((x - x_left) / 70.0).clamp(0.0, 1.0);
        p.line_segment([pos2(x, rail_y), pos2(x1, rail_y)], Stroke::new(3.0, alpha(color, k * edge * a_all)));
        x = x1;
    }
    // Agora: o fim do trilho. Atravessa também a faixa do ataque.
    p.vline(x_now, rail_y - 10.0..=rail_y + LANE_Y + 8.0, Stroke::new(2.0, alpha(STAR, 0.9 * a_all)));

    if list.is_empty() {
        if let Some(text) = look.empty {
            empty_hint(p, pos2((x_left + x_now) / 2.0, rail_y - 18.0), Align2::CENTER_CENTER, text, a);
        }
        return false;
    }

    let up = lifts(&list);
    let spots: Vec<Spot> = list
        .iter()
        .zip(&up)
        .map(|(it, up)| {
            let up = match up {
                Some(t) if *t <= it.t0() => 1.0,
                Some(t) => ease_out((now - t) as f32 / ENTER_MS),
                None => 0.0,
            };
            let r = radius(it);
            let (x0, x1) = match it {
                Item::Switch(t, ..) => (x_of(*t), x_of(*t)),
                Item::Press(c) => (x_of(c.s.t0()), x_of(c.head(now))),
            };
            let y = if matches!(it, Item::Press(c) if c.attack()) { rail_y + LANE_Y } else { rail_y - LIFT * up };
            Spot { x0, x1, y, r: r + (LIFT_R - r) * up, up }
        })
        .collect();
    let fade_t = |it: &Item| 1.0 - smoothstep(span_ms as f32 - 900.0, span_ms as f32, (now - it.end()) as f32);

    // O tempo entre um nó do trilho e o próximo, na linha, onde couber inteiro.
    if look.gaps {
        // (fim, borda direita) do que já passou.
        let mut last: Option<(i64, f32)> = None;
        for (it, s) in list.iter().zip(&spots).filter(|(it, _)| !matches!(it, Item::Press(c) if c.attack())) {
            if let Some((end, edge)) = last.filter(|l| it.t0() > l.0) {
                let g = p.layout_no_wrap(gap_text(it.t0() - end), FontId::new(12.0, strong()), Color32::PLACEHOLDER);
                let room = s.x0 - s.r - edge;
                if room >= g.size().x + 12.0 {
                    let x = edge + (room - g.size().x) / 2.0;
                    // Perto da ponta esquerda o tempo some inteiro, em vez de aparecer cortado.
                    let ia = a * fade_t(it) * ease_out((now - it.t0()) as f32 / ENTER_MS) * ((x - x_left) / 24.0).clamp(0.0, 1.0);
                    outlined(p, pos2(x, rail_y - 5.0 - g.size().y), g, STAR, ia);
                }
            }
            let (end, edge) = (it.reach(), s.x1 + s.r);
            last = Some(last.map_or((end, edge), |l| (l.0.max(end), l.1.max(edge))));
        }
    }

    let mut over: Option<(Rect, usize)> = None;
    // Até onde a faixa do ataque já está ocupada.
    let mut lane = f32::MIN;
    for (i, (it, s)) in list.iter().zip(&spots).enumerate() {
        let enter = ease_out((now - it.t0()) as f32 / ENTER_MS);
        let ia = a * enter * fade_t(it);
        if ia <= 0.01 || s.x1 < x_left {
            continue;
        }
        let hit = Rect::from_min_max(pos2(s.x0.max(x_left), s.y), pos2(s.x1, s.y)).expand(s.r);
        if look.mouse.is_some_and(|q| hit.contains(q)) {
            over = Some((hit, i));
        }
        match it {
            Item::Switch(_, slot, t) => {
                let ia = ia * ((s.x1 - fade.0) / (fade.1 - fade.0)).clamp(0.0, 1.0);
                let color = look.color(team, Some(*slot));
                let c = pos2(s.x1, s.y);
                pulse(p, c, PORTRAIT_R, color, now - t, ia);
                portrait(p, c, PORTRAIT_R * (0.6 + 0.4 * enter), *slot, team, look, ia);
                // O nome em cima do retrato, se ali não ficam os tempos nem um nó levantado.
                let free = spots.iter().all(|o| o.up < 0.5 || (o.x1 - s.x1).abs() > 50.0);
                if let Some(who) = team.slot(Some(*slot)).filter(|_| !look.gaps && free) {
                    p.text(c - vec2(0.0, PORTRAIT_R + 11.0), Align2::CENTER_CENTER, &who.name, FontId::new(10.5, strong()), alpha(mix(color, STAR, 0.4), ia));
                }
            }
            Item::Press(c) => {
                press(p, c, *s, &x_of, lane + 4.0, fade, ia, enter, team, look);
                if c.attack() {
                    lane = lane.max(s.x1 + s.r);
                }
            }
        }
    }
    if let Some((r, i)) = over {
        p.rect_stroke(r.expand(3.0), r.height() / 2.0 + 3.0, Stroke::new(1.5, alpha(STAR, a)), egui::StrokeKind::Outside);
        tip(p, r.expand(4.0), &list[i], i.checked_sub(1).map(|k| &list[k]), team, look);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Gamepad;
    use tethys_sync::overlay::Cmd;

    /// Uma luta: (início, duração, comando).
    fn live(keys: &[(i64, i64, Cmd)], to: i64) -> Live {
        let mut l = Live::starting(Some(0), Device::Keys);
        for t in 0..=to {
            l.feed(|c| keys.iter().any(|k| k.2 == c && t >= k.0 && t < k.0 + k.1), Gamepad::default(), t);
        }
        l
    }

    fn mash(c: Cmd, from: i64, n: i64, every: i64) -> Vec<(i64, i64, Cmd)> {
        (0..n).map(|i| (from + i * every, 80, c)).collect()
    }

    #[test]
    fn apertando_o_ataque_fica_no_agora() {
        let keys = [mash(Cmd::Attack, 0, 20, 170), mash(Cmd::Resonance, 600, 8, 200)].concat();
        for now in (400..3_200).step_by(7) {
            let l = live(&keys, now);
            let list = items(&l, None, now - 8_000, now);
            let Some(Item::Press(c)) = list.first() else { panic!() };
            assert!(c.attack() && now - c.head(now) <= 20, "{} em {now}", now - c.head(now));
        }
        // Parou: volta para o último toque.
        let l = live(&keys, 5_000);
        let list = items(&l, None, 0, 5_000);
        let Item::Press(c) = &list[0] else { panic!() };
        assert_eq!((c.head(5_000), c.s.t0(), c.s.n()), (19 * 170, 0, 20));
    }

    #[test]
    fn segurar_cresce_ate_soltar() {
        let keys = [(100, 1_200, Cmd::Attack)];
        for (now, head) in [(1_000, 1_000), (3_000, 1_300)] {
            let l = live(&keys, now);
            let list = items(&l, None, 0, now);
            let Item::Press(c) = &list[0] else { panic!() };
            assert_eq!((c.s.hold, c.s.t0(), c.head(now), c.label()), (true, 100, head, "Ataque pesado"));
        }
    }

    #[test]
    fn quase_juntos_um_sobe_e_ninguem_sai_do_tempo() {
        let l = live(&[(0, 80, Cmd::Resonance), (200, 80, Cmd::Liberation), (2_000, 80, Cmd::Echo), (2_250, 80, Cmd::Slot2), (2_300, 80, Cmd::Attack)], 4_000);
        let list = items(&l, None, 0, 4_000);
        // A habilidade fica, a Liberação sobe; o Eco cede o lugar à troca, desde que ela chegou.
        assert_eq!(lifts(&list), vec![None, Some(200), Some(2_250), None, None]);
    }
}
