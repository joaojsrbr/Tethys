//! A régua do Arquivo: todos os Resonators, por versão de chegada ou por lugar de origem. Quem fala do
//! assunto aparece com o rosto; os outros são pontos. Trocar de assunto ou de ordem move todo mundo.

use super::Dates;
use crate::app::Ctx;
use crate::archive::{Person, NOWHERE};
use crate::theme::{self, *};
use crate::{motion, views};
use egui::{pos2, vec2, Align, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::HashMap;

/// Quem a agenda de banners não cita.
const UNDATED: &str = "Sem data";
const DOT: Color32 = Color32::from_rgb(0x71, 0x71, 0x7A);

/// Medidas de um rosto e de um ponto (pt).
struct Size {
    face: f32,
    gap: f32,
    dot: f32,
    step: f32,
    between: f32,
}

/// Uma coluna da régua: o nome e quem está nela.
pub type Group = (String, Vec<u32>);

#[derive(Clone, Copy, PartialEq)]
struct Place {
    at: Pos2,
    r: f32,
}

struct Spot {
    from: Place,
    to: Place,
    t0: f64,
}

#[derive(Default)]
pub struct Ruler {
    spots: HashMap<Id, Spot>,
    pass: u64,
    /// Do canto da pista rolada até a tela.
    origin: Vec2,
    /// Largura da escolha de ordem, medida no quadro anterior (o fundo é pintado antes dela).
    pub mode_w: f32,
    /// Quem estava falando e em que ordem, para rolar até ele quando mudar.
    shown: Option<(u32, bool)>,
}

/// O que foi clicado: alguém, de onde, e se já fala do assunto.
pub struct Pick {
    pub who: u32,
    pub at: Pos2,
}

pub fn groups(people: &[Person], dates: &Dates, by_place: bool) -> Vec<Group> {
    // O que ordena cada coluna: a versão, ou a chegada mais antiga de quem é do lugar. Sem data no começo
    // da linha do tempo; sem lugar no fim do mapa.
    let mut out: Vec<((bool, i64), Group)> = vec![];
    for p in people {
        let date = dates.get(&p.id);
        let (name, key) = if by_place {
            (p.region.as_str(), (p.region == NOWHERE, date.map_or(i64::MAX, |d| d.1)))
        } else {
            (date.map_or(UNDATED, |d| d.0.as_str()), (date.is_some(), date.map_or(0, |d| d.1)))
        };
        match out.iter_mut().find(|g| g.1 .0 == name) {
            Some(g) => {
                g.0 = g.0.min(key);
                g.1 .1.push(p.id);
            }
            None => out.push((key, (name.to_owned(), vec![p.id]))),
        }
    }
    out.sort_by_key(|g| g.0);
    out.into_iter().map(|g| g.1).collect()
}

/// Onde cada um fica: os rostos em duas linhas e os pontos em colunas de quatro. Devolve também onde
/// escrever o nome de cada coluna (o meio) e a largura de tudo.
fn arrange(groups: &[Group], labels: &[f32], voices: &[u32], room: f32, z: &Size) -> (Vec<(u32, Place)>, Vec<f32>, f32) {
    let cell = z.face + z.gap;
    let split: Vec<(Vec<u32>, Vec<u32>)> = groups
        .iter()
        .map(|(_, all)| {
            let mut faces: Vec<u32> = all.iter().copied().filter(|i| voices.contains(i)).collect();
            faces.sort_by_key(|i| voices.iter().position(|v| v == i));
            (faces, all.iter().copied().filter(|i| !voices.contains(i)).collect())
        })
        .collect();
    let wide: Vec<f32> = split.iter().map(|(f, d)| f.len().div_ceil(2) as f32 * cell + d.len().div_ceil(4) as f32 * z.step).collect();
    let cols: Vec<f32> = wide.iter().zip(labels).map(|(w, l)| w.max(l + 4.0)).collect();
    let gap = ((room - cols.iter().sum::<f32>()) / (cols.len().max(2) - 1) as f32).max(z.between);
    let (mut x, mut out, mut mids) = (0.0, vec![], vec![]);
    let floor = 2.0 * cell - z.gap;
    for (k, (faces, dots)) in split.iter().enumerate() {
        let left = x + (cols[k] - wide[k]) / 2.0;
        for (j, id) in faces.iter().enumerate() {
            // O último de um número ímpar desce para a linha de baixo.
            let row = if j % 2 == 0 && j + 1 == faces.len() { 1 } else { j % 2 };
            let at = pos2(left + (j / 2) as f32 * cell + z.face / 2.0, row as f32 * cell + z.face / 2.0);
            out.push((*id, Place { at, r: z.face / 2.0 }));
        }
        let from = left + faces.len().div_ceil(2) as f32 * cell;
        for (j, id) in dots.iter().enumerate() {
            let at = pos2(from + ((j / 4) as f32 + 0.5) * z.step, floor - z.dot / 2.0 - 3.0 - (j % 4) as f32 * z.step);
            out.push((*id, Place { at, r: z.dot / 2.0 }));
        }
        mids.push(x + cols[k] / 2.0);
        x += cols[k] + gap;
    }
    (out, mids, x - gap)
}

impl Ruler {
    /// Onde `who` está na tela.
    pub fn at(&self, who: u32) -> Option<Pos2> {
        self.spots.get(&spot(who)).map(|s| s.to.at + self.origin)
    }

    /// `voices`: quem fala do assunto, na ordem. `now`: quem está falando. `subject`: a pessoa de quem se
    /// fala, se o assunto é uma.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut egui::Ui, cx: &Ctx, track: Rect, groups: &[Group], by_place: bool, voices: &[u32], who: u32, subject: &[u32]) -> Option<Pick> {
        let ctx = ui.ctx().clone();
        let phone = theme::compact(&ctx);
        let z = if phone { Size { face: 40.0, gap: 6.0, dot: 8.0, step: 12.5, between: 13.0 } } else { Size { face: 45.0, gap: 7.0, dot: 8.0, step: 13.5, between: 9.0 } };
        let (time, still) = (ctx.input(|i| i.time), theme::reduced(&ctx));
        let pass = ctx.cumulative_pass_nr();
        if self.pass + 1 < pass || still {
            self.spots.clear();
        }
        self.pass = pass;
        let font = FontId::proportional(FS_CONTROL);
        let names: Vec<_> = groups.iter().map(|g| ui.painter().layout_no_wrap(g.0.clone(), font.clone(), Color32::PLACEHOLDER)).collect();
        let room = track.width() - 2.0 * EDGE;
        let (places, mids, total) = arrange(groups, &names.iter().map(|n| n.size().x).collect::<Vec<_>>(), voices, room, &z);
        let mut moving = false;
        let mut go = |spots: &mut HashMap<Id, Spot>, id: Id, to: Place| {
            let s = spots.entry(id).or_insert(Spot { from: to, to, t0: f64::MIN });
            let ease = |s: &Spot| {
                let k = ((time - s.t0) as f32 / motion::TRAVEL).clamp(0.0, 1.0);
                let e = 1.0 - (1.0 - k).powi(4);
                (Place { at: s.from.at.lerp(s.to.at, e), r: egui::lerp(s.from.r..=s.to.r, e) }, k < 1.0)
            };
            if s.to != to {
                *s = Spot { from: ease(s).0, to, t0: time };
            }
            let (p, on) = ease(s);
            moving |= on;
            p
        };
        let mut pick = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(track), |ui| {
            egui::ScrollArea::horizontal().id_salt("archive_ruler").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(total.max(room) + 2.0 * EDGE, track.height()), Sense::hover());
                let o = r.min.to_vec2() + vec2(EDGE, EDGE);
                self.origin = o;
                let p = ui.painter().clone();
                let base = 2.0 * z.face + z.gap + if phone { 14.0 } else { 16.0 };
                for ((g, name), mid) in groups.iter().zip(names).zip(mids) {
                    let on = g.1.iter().any(|i| voices.contains(i));
                    let at = go(&mut self.spots, Id::unique(("ruler_label", &g.0)), Place { at: pos2(mid, base), r: 1.0 }).at;
                    p.galley(at + o - vec2(name.size().x / 2.0, 0.0), name, if on { STAR } else { FAINT });
                }
                // Os pontos primeiro: um rosto que passa por eles fica na frente.
                let mut all: Vec<(u32, Place, Place)> = places.iter().map(|(id, to)| (*id, *to, go(&mut self.spots, spot(*id), *to))).collect();
                all.sort_by_key(|(id, to, _)| (*id == who, to.r as i32));
                for (id, to, at) in all {
                    let speaks = voices.contains(&id);
                    let (c, goal) = (at.at + o, to.at + o);
                    let hit = Rect::from_center_size(goal, Vec2::splat(if speaks { z.face } else { z.step }));
                    // Só quem fala entra no Tab: os pontos são dezenas.
                    let resp = ui.interact(hit, Id::unique(("ruler_hit", id)), if speaks { Sense::click() } else { Sense::CLICK });
                    let name = views::resonator_name(cx.store, id).unwrap_or_default();
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, id == who, &name));
                    let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), motion::QUICK);
                    let k = ((at.r - z.dot / 2.0) / (z.face - z.dot) * 2.0).clamp(0.0, 1.0);
                    let dot = if subject.contains(&id) { STAR } else { mix(DOT, STAR, hov) };
                    p.circle_filled(c, at.r + if speaks { 0.0 } else { 1.5 * hov }, mix(dot, CONTROL, k));
                    if k > 0.0 {
                        if let Some(icon) = cx.store.library.as_ref().and_then(|l| l.resonator(id)).and_then(|r| r.icon.as_deref()) {
                            let grow = if speaks && id != who { 1.5 * hov } else { 0.0 };
                            views::paint_round_image(&ctx, &p, &cx.store.asset_uri(icon), Rect::from_center_size(c, Vec2::splat(2.0 * (at.r + grow))), Color32::WHITE.gamma_multiply(k));
                        }
                    }
                    if id == who {
                        p.circle_stroke(c, at.r + 3.5, Stroke::new(2.0, STAR));
                        let moved = self.shown.replace((who, by_place)) != Some((who, by_place));
                        if moved && total > room {
                            ui.scroll_to_rect(hit, Some(Align::Center));
                        }
                    }
                    motion::focus_ring(ui, &resp, hit, (z.face / 2.0) as u8);
                    if views::action_tip(resp, &name, None).clicked() {
                        pick = Some(Pick { who: id, at: goal });
                    }
                }
            });
        });
        if moving {
            ctx.request_repaint();
        }
        pick
    }
}

fn spot(who: u32) -> Id {
    Id::unique(("ruler_who", who))
}

/// Folga em volta da pista: o anel de quem fala não é cortado.
pub const EDGE: f32 = 7.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: u32, region: &str) -> Person {
        Person { id, name: id.to_string(), region: region.into() }
    }

    #[test]
    fn colunas_por_versao_e_por_lugar() {
        let people = [person(1, "Rinascita"), person(2, "Huanglong"), person(3, NOWHERE), person(4, "Huanglong")];
        let dates: Dates = [(1, ("2.0".to_owned(), 200)), (2, ("1.0".to_owned(), 100)), (4, ("2.0".to_owned(), 210))].into();
        let names = |place| groups(&people, &dates, place).into_iter().map(|g| (g.0, g.1.len())).collect::<Vec<_>>();
        assert_eq!(names(false), [("Sem data".into(), 1), ("1.0".into(), 1), ("2.0".into(), 2)]);
        assert_eq!(names(true), [("Huanglong".into(), 2), ("Rinascita".into(), 1), (NOWHERE.into(), 1)]);
    }

    #[test]
    fn ninguem_em_cima_de_ninguem() {
        let z = Size { face: 45.0, gap: 7.0, dot: 8.0, step: 13.5, between: 9.0 };
        let groups: Vec<Group> = (0..9).map(|g| (g.to_string(), (g * 10..g * 10 + 7).collect())).collect();
        let voices: Vec<u32> = (0..90).filter(|i| i % 3 == 0).collect();
        for room in [300.0, 1500.0] {
            let (all, mids, total) = arrange(&groups, &[30.0; 9], &voices, room, &z);
            assert_eq!((all.len(), mids.len()), (63, 9));
            for (i, (_, a)) in all.iter().enumerate() {
                assert!(a.at.x - a.r >= -0.01 && a.at.x + a.r <= total + 0.01);
                assert!(all[i + 1..].iter().all(|(_, b)| a.at.distance(b.at) > a.r + b.r), "{room}: {i}");
            }
        }
    }
}
