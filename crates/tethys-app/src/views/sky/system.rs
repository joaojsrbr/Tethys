//! Zoom infinito: chegando bem perto de uma estrela, ela vira um sistema, no próprio céu.
//!
//! Não é uma tela por cima: é a mesma câmera. De 8× a 12× o sistema se monta, anel por anel, em
//! volta da pessoa (a selecionada ou a que estava sob o mouse), e rolar para fora desmonta na
//! ordem inversa. Tudo vem da ficha (`ResonatorDetail`) e do histórico (o desenho está em `rings`):
//!
//! - **Centro:** a figura de corpo inteiro (`cast`), com os anéis passando por trás e pela frente.
//! - **Anel de sequência:** S1–S6 (`chain`), acesos até a sequência que você tem pelo histórico.
//! - **Planetas de habilidade:** `skills`; à esquerda o que se usa na luta, à direita entrada, saída e
//!   inerentes ([`sides`]).
//! - **Armas**, à esquerda: `recommended_weapons` (até 3, a de cima é a mais recomendada).
//! - **Time**, à direita: as vagas do Time 1 dos guias; o aro do colega se completa conforme os guias que
//!   o citam (`presence`).
//! - **Cinturão de materiais:** os itens de ascensão e de habilidade, com quanto custa cada um.
//! - **Régua de nível:** a órbita de fora, que se arrasta do 1 ao máximo (`ascent`).
//!
//! Clique num planeta ou num nó de sequência abre o cartão com o texto real (e os
//! multiplicadores por nível, numa régua). Passar de 28× num planeta abre o cartão dele sozinho.
//! ← → trocam de planeta, Enter abre a ficha, Esc fecha o cartão e depois volta a câmera de antes.
//! Sem ficha, o sistema diz isso; sem kit (sync antigo), mostra só o que tem.

use super::*;
use tethys_sync::model::ResonatorDetail;

/// Zoom em que o sistema começa a se montar, em que está inteiro e o máximo da câmera.
pub(super) const ENTER: f32 = 8.0;
pub(super) const FULL: f32 = 12.0;
pub(super) const MAX_ZOOM: f32 = 32.0;
/// Zoom em que o planeta mais perto abre o cartão sozinho.
pub(super) const CARD_ZOOM: f32 = 28.0;
/// Até onde os anéis crescem com o zoom: aqui o kit ainda cabe inteiro na tela. Mais perto que isso eles
/// sairiam todos pelas bordas, e o que muda é o cartão.
pub(super) const NEAR: f32 = 20.0;

/// Onde uma rolada pousa: o sistema inteiro à vista, por mais forte que ela seja. O próximo gesto segue
/// até os planetas.
pub(super) const LAND: f32 = 12.5;

/// O pouso de uma rolada (ou de uma pinça): há quanto tempo ela empurra contra ele.
#[derive(Clone, Copy, Default)]
pub(super) struct Landing(Option<f64>);

impl Landing {
    /// O zoom depois de um passo de `z0` a `z1`.
    pub fn step(&mut self, z0: f32, z1: f32, now: f64) -> f32 {
        let pushing = self.0.is_some_and(|t| now - t < 0.22);
        let stop = z1 > LAND && (z0 < LAND - 0.01 || (pushing && z0 < LAND + 0.01));
        self.0 = stop.then_some(now);
        if stop { LAND } else { z1 }
    }
}

/// O que está aberto no cartão.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Pick {
    Skill(usize),
    Chain(usize),
}

/// O que está sob o mouse no sistema (o clique vai para o céu).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hit {
    Center,
    Skill(usize),
    Chain(usize),
    Weapon(u32),
    Mate(u32),
    Item(u32),
    /// Um nível da régua (ver `ascent`).
    Level(u32),
}

/// Estado do sistema (dentro do `SkyState`).
#[derive(Clone, Default)]
pub(super) struct Sys {
    /// Estrela do sistema (fica a mesma enquanto ele estiver aberto).
    pub(super) id: Option<u32>,
    /// Peso do quadro anterior (0 = fechado).
    pub(super) w: f32,
    /// Há quantos segundos o sistema de `id` está se montando (ver [`Arrival`]).
    pub(super) born: f32,
    /// De quem é o que está abaixo: trocar de pessoa recomeça a montagem e a régua.
    pub(super) of: Option<u32>,
    /// O nível escolhido na régua, o passo que as setas pediram e o marco que acabou de responder
    /// (nível e quanto do pulso já passou).
    pub(super) goal: Option<u32>,
    pub(super) step: i8,
    pub(super) beat: Option<(u32, f32)>,
    pub(super) pick: Option<Pick>,
    /// Nível da habilidade no cartão (1 = primeiro).
    pub(super) level: usize,
    /// Do meio do quadro das estrelas ao meio do sistema na tela.
    pub(super) shift: Vec2,
    /// Câmera antes de entrar (zoom e pan), para o Esc voltar exatamente lá.
    pub(super) back: Option<(f32, Vec2)>,
    pub(super) zoom_prev: f32,
    /// A câmera já trouxe esta estrela para o meio (uma vez por mergulho).
    pub(super) centered: bool,
    /// Posição da estrela sem a câmera no quadro anterior: com as Órbitas girando, a câmera
    /// anda junto e o sistema não escorrega pela tela.
    pub(super) u_prev: Option<Vec2>,
}

/// Peso do sistema pelo zoom: 0 até 8×, 1 a partir de 12×.
pub(super) fn weight(zoom: f32) -> f32 {
    smooth((zoom - ENTER) / (FULL - ENTER))
}

/// Entrada de cada anel (0 = centro, 5 = cinturão): os de fora chegam depois e saem antes.
pub(super) fn ring_k(w: f32, k: usize) -> f32 {
    ease_out(((w - k as f32 * 0.1) / 0.5).clamp(0.0, 1.0))
}

/// A chegada: quando a câmera entra no sistema, ele se monta sozinho a partir do aro da pessoa, uma vez
/// por mergulho. As órbitas se abrem para fora; os nós da sequência acendem um a um; habilidades e armas
/// saem do centro em espiral; os colegas de time vêm voando das estrelas deles; os materiais entram numa
/// varredura. A roda manda sempre: rolar para fora no meio desmonta na hora.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Arrival(pub f32);

impl Arrival {
    /// Peso do sistema a partir do qual a montagem corre, e abaixo do qual ela volta ao começo.
    const START: f32 = 0.3;
    const REWIND: f32 = 0.15;
    /// Tudo no lugar (s).
    pub const DONE: f32 = 2.0;

    /// Anda o relógio.
    pub fn tick(born: f32, w: f32, dt: f32) -> f32 {
        if w < Self::REWIND { 0.0 } else if w > Self::START || born > 0.0 { (born + dt).min(Self::DONE) } else { 0.0 }
    }
    fn at(self, delay: f32, dur: f32) -> f32 {
        ((self.0 - delay) / dur).clamp(0.0, 1.0)
    }
    /// A órbita `ring` se abrindo do aro até o lugar dela.
    pub fn orbit(self, ring: usize) -> f32 {
        ease_out(self.at(0.05 * ring as f32, 0.6))
    }
    /// A régua de nível: fecha a montagem, com os atributos contando junto.
    pub fn dial(self) -> f32 {
        smooth(self.at(1.0, 0.95))
    }
    /// O corpo `i` de `n` no anel `ring`, do centro ao lugar dele.
    pub fn body(self, ring: usize, i: usize, n: usize) -> f32 {
        let along = i as f32 / n.max(1) as f32;
        match ring {
            0 => self.at(0.12 + 0.45 * along, 0.3),
            1 => self.at(0.25 + 0.30 * along, 0.7),
            2 => self.at(0.45 + 0.25 * along, 0.7),
            3 => self.at(0.55 + 0.25 * along, 0.85),
            _ => self.at(0.80 + 0.70 * along, 0.4),
        }
    }
}

/// Um material do cinturão: id, raridade, ícone, total na ascensão, total de uma habilidade do
/// nível 1 ao máximo.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mat {
    pub id: u32,
    pub rarity: u8,
    pub icon: Option<String>,
    pub ascension: u32,
    pub per_skill: u32,
}

/// Materiais da ficha, somados por item: raros primeiro, depois os mais pedidos.
pub(super) fn belt(d: &ResonatorDetail) -> Vec<Mat> {
    let mut out: Vec<Mat> = vec![];
    let mut add = |id: u32, rarity: u8, icon: &Option<String>, asc: u32, skill: u32| match out.iter_mut().find(|m| m.id == id) {
        Some(m) => {
            m.ascension += asc;
            m.per_skill += skill;
        }
        None => out.push(Mat { id, rarity, icon: icon.clone(), ascension: asc, per_skill: skill }),
    };
    for a in &d.ascension {
        for it in &a.items {
            add(it.id, it.rarity, &it.icon, it.count, 0);
        }
    }
    for c in &d.skill_costs {
        for it in &c.items {
            add(it.id, it.rarity, &it.icon, 0, it.count);
        }
    }
    out.sort_by(|a, b| b.rarity.cmp(&a.rarity).then((b.ascension + b.per_skill).cmp(&(a.ascension + a.per_skill))).then(a.id.cmp(&b.id)));
    out
}

/// As habilidades dos dois lados da pessoa, de cima para baixo: à esquerda o que se usa na luta (ataque,
/// habilidade, circuito, liberação); à direita entrada, saída e as inerentes.
pub(super) fn sides(d: &ResonatorDetail) -> (Vec<usize>, Vec<usize>) {
    let quiet = |k: &str| ["Intro", "Outro", "Inerente"].iter().any(|w| k.contains(w));
    (0..d.skills.len()).partition(|i| !quiet(&d.skills[*i].kind))
}

/// O tipo da habilidade como se fala dele ("Liberação de Ressonância" → "Liberação").
pub(super) fn short(kind: &str) -> &str {
    let k = kind.strip_suffix(" de Ressonância").or(kind.strip_suffix(" Ressonante")).unwrap_or(kind);
    k.strip_prefix("Habilidade ").unwrap_or(k)
}

/// Zoom a partir do qual a estrela do mergulho já é escolhida (antes do sistema aparecer): a
/// mais perto do mouse fica presa, e o sistema nasce nela mesmo que ela saia do quadro. Mais longe que
/// isso, quem está em cena é a constelação (`heights`).
pub(super) const PRELOCK: f32 = 6.0;

/// Escolhe a estrela do sistema: a selecionada (se está no quadro); senão a que já estava (se
/// ainda existe); senão a do quadro mais perto do mouse.
pub(super) fn choose(sel: Option<u32>, cur: Option<u32>, visible: &[(u32, Pos2)], exists: impl Fn(u32) -> bool, at: Pos2) -> Option<u32> {
    if let Some(s) = sel.filter(|s| visible.iter().any(|x| x.0 == *s)) {
        return Some(s);
    }
    if let Some(c) = cur.filter(|c| exists(*c)) {
        return Some(c);
    }
    visible.iter().min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))).map(|x| x.0)
}

/// Teclas do sistema aberto: ← → trocam de planeta, na ordem em que eles aparecem, ↑ ↓ andam na régua de
/// nível, Enter abre a ficha. Devolve o id a abrir.
pub(super) fn keys(ui: &egui::Ui, s: &mut Sys, store: &Store) -> Option<u32> {
    if s.w < 0.5 || ui.ctx().text_edit_focused() {
        return None;
    }
    let order: Vec<usize> = s.id.and_then(|id| store.detail(id)).map(|d| sides(&d)).map(|(a, b)| a.into_iter().chain(b).collect()).unwrap_or_default();
    let n_skills = order.len();
    let (up, down) = ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)));
    s.step = i8::from(up) - i8::from(down);
    let (left, right, enter) = ui.input_mut(|i| {
        (
            n_skills > 0 && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
            n_skills > 0 && i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
        )
    });
    if left || right {
        let here = if let Some(Pick::Skill(k)) = s.pick { order.iter().position(|x| *x == k) } else { None };
        let cur = here.map_or(if right { -1 } else { 0 }, |x| x as i32);
        s.pick = Some(Pick::Skill(order[(cur + if right { 1 } else { -1 }).rem_euclid(n_skills as i32) as usize]));
    }
    enter.then_some(s.id).flatten()
}

/// Ícone do elemento; sem o asset (a web não traz todos), uma marca curta no lugar.
pub(super) fn glyph(ui: &egui::Ui, store: &Store, icon: Option<&str>, r: Rect, tint: Color32, mark: &str, object: bool) {
    match icon.filter(|i| store.has_asset(i)) {
        Some(i) if object => paint_object(ui, &store.asset_uri(i), r, tint),
        Some(i) => paint_icon(ui, &store.asset_uri(i), r, tint),
        None => {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, mark, FontId::new((r.height() * 0.42).clamp(8.0, 22.0), theme::strong()), tint);
        }
    }
}

/// Iniciais de um nome ("Liberação de Ressonância" → "LR"), para a marca sem ícone.
pub(super) fn initials(s: &str) -> String {
    s.split_whitespace().filter(|w| w.chars().next().is_some_and(|c| c.is_uppercase())).filter_map(|w| w.chars().next()).take(2).collect()
}

/// Rótulo pequeno ao lado de um elemento (nome e detalhe): à direita, ou à esquerda sem espaço.
pub(super) fn tag(p: &egui::Painter, at: Pos2, gap: f32, text: String, col: Color32, bounds: Rect) {
    let g = p.layout_no_wrap(text, FontId::proportional(FS_LABEL), STAR);
    let size = g.size() + vec2(14.0, 8.0);
    let mut r = Rect::from_min_size(at + vec2(gap, -size.y / 2.0), size);
    if r.right() > bounds.right() - 8.0 {
        r = r.translate(vec2(-(size.x + gap * 2.0), 0.0));
    }
    let r = r.translate(vec2((bounds.left() + 8.0 - r.left()).max(0.0), 0.0));
    p.rect(r, 9.0, with_alpha(theme::hex_color("#0B0D14").unwrap_or(BASE), 0.94), Stroke::new(1.0, with_alpha(col, 0.55)), egui::StrokeKind::Inside);
    p.galley(r.min + vec2(7.0, 4.0), g, STAR);
}

/// Um multiplicador: o nome e o valor na mesma linha ou, quando a conta é longa, o valor embaixo.
fn row(ui: &mut egui::Ui, name: &str, value: String) {
    let w = ui.available_width();
    let v = ui.painter().layout(value, FontId::proportional(FS_LABEL), STAR, w);
    let one = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(FS_LABEL), MUTED);
    let same = one.size().x + 14.0 + v.size().x <= w;
    let n = if one.size().x <= w { one } else { ui.painter().layout(name.to_string(), FontId::proportional(FS_LABEL), MUTED, w) };
    let h = if same { n.size().y.max(v.size().y) } else { n.size().y + 2.0 + v.size().y };
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let at = if same { pos2(r.right() - v.size().x, r.top()) } else { pos2(r.left(), r.bottom() - v.size().y) };
    ui.painter().galley(r.min, n, MUTED);
    ui.painter().galley(at, v, STAR);
}

/// O cartão do planeta (habilidade) ou do nó (sequência), ao lado dele (o centro `q` e o raio): texto real
/// e multiplicadores por nível.
#[allow(clippy::too_many_arguments)]
pub(super) fn card(ui: &mut egui::Ui, cx: &Ctx, d: &ResonatorDetail, s: &mut Sys, pick: Pick, (q, r): (Pos2, f32), center:Pos2, rect: Rect, col: Color32, a: f32) -> Option<Rect> {
    const W: f32 = 340.0;
    let (kicker, title, body, attrs, icon) = match pick {
        Pick::Skill(j) => {
            let sk = d.skills.get(j)?;
            (sk.kind.clone(), sk.name.clone(), sk.description.clone(), Some(&sk.attributes), sk.icon.clone())
        }
        Pick::Chain(j) => {
            let n = d.chain.get(j)?;
            (format!("Sequência S{}", n.index), n.name.clone(), n.description.clone(), None, n.icon.clone())
        }
    };
    // Do lado de fora do sistema (o planeta à esquerda do centro abre o cartão à esquerda), para
    // não cobrir o retrato; sem espaço desse lado, vai para o outro.
    let gap = (r + 14.0).max(40.0);
    let fits_r = q.x + gap + W < rect.right() - 16.0;
    let fits_l = q.x - gap - W > rect.left() + 16.0;
    let right = if q.x >= center.x { fits_r || !fits_l } else { !fits_l && fits_r };
    let x = if right { q.x + gap } else { q.x - gap - W };
    let id = ui.make_persistent_id(("sky_sys_card", d.id, format!("{pick:?}")));
    // Entre os controles de cima e o zoom, embaixo; a altura é a do quadro anterior.
    let (hi, lo) = (rect.top() + 70.0, rect.bottom() - 68.0);
    let tall = ui.data(|m| m.get_temp::<f32>(id)).unwrap_or(420.0);
    let top = (q.y - 80.0).min(lo - tall).max(hi);
    let area = Rect::from_min_size(pos2(x.clamp(rect.left() + 16.0, rect.right() - 16.0 - W), top), vec2(W, (lo - top).max(120.0)));
    // O que sobra para o texto e os valores, fora o cabeçalho e a régua do nível.
    let room = (lo - hi - 150.0).max(120.0);
    let fill = theme::hex_color("#0B0D14").unwrap_or(BASE);
    let out = ui
        .scope_builder(egui::UiBuilder::new().max_rect(area).id_salt(id), |ui| {
            ui.set_opacity(a);
            glass()
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(W - 28.0);
                    ui.horizontal(|ui| {
                        let (b, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                        ui.painter().circle_filled(b.center(), 17.0, with_alpha(col, 0.18));
                        let mark = initials(&kicker);
                        glyph(ui, cx.store, icon.as_deref(), b.shrink(6.0), STAR, if mark.is_empty() { "✦" } else { &mark }, false);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(egui::RichText::new(kicker.to_uppercase()).size(FS_LABEL - 1.5).color(SKY).extra_letter_spacing(1.0));
                            ui.label(theme::title(&title, FS_PANEL_TITLE));
                        });
                    });
                    ui.add_space(6.0);
                    let text = egui::ScrollArea::vertical().id_salt(id.with("txt")).max_height((room * 0.55).min(220.0)).auto_shrink([false, true]).show(ui, |ui| {
                        rich_text(ui, &body, FS_LABEL + 1.0, TEXT, egui::FontFamily::Proportional);
                    });
                    soft_edges(ui.painter(), &text, fill);
                    if let Some(attrs) = attrs.filter(|a| !a.is_empty()) {
                        let max = attrs.iter().map(|a| a.values.len()).max().unwrap_or(0).min(10);
                        if max > 0 {
                            ui.add_space(6.0);
                            let l = ui.available_rect_before_wrap();
                            ui.painter().hline(l.x_range(), l.top(), Stroke::new(1.0, LINE));
                            ui.add_space(8.0);
                            if s.level == 0 || s.level > max {
                                s.level = max;
                            }
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Nível").size(FS_LABEL).color(MUTED));
                                ui.label(egui::RichText::new(format!("{}", s.level)).size(FS_CONTROL).color(STAR));
                                ui.spacing_mut().slider_width = 180.0;
                                ui.add(egui::Slider::new(&mut s.level, 1..=max).show_value(false));
                                ui.label(egui::RichText::new(format!("de {max}")).size(FS_LABEL - 1.0).color(FAINT));
                            });
                            ui.add_space(4.0);
                            let table = egui::ScrollArea::vertical().id_salt(id.with("attrs")).max_height((room * 0.45).min(180.0)).auto_shrink([false, true]).show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 7.0;
                                for at in attrs {
                                    let v = at.values.get(s.level - 1).or(at.values.last()).cloned().unwrap_or_default();
                                    row(ui, &at.name, crate::views::multiplier(&v));
                                }
                            });
                            soft_edges(ui.painter(), &table, fill);
                        }
                    }
                })
                .response
                .rect
        })
        .inner;
    ui.data_mut(|m| {
        m.insert_temp(id, out.height());
    });
    // Fio do cartão até o planeta.
    let edge = if right { pos2(out.left(), (q.y).clamp(out.top() + 14.0, out.bottom() - 14.0)) } else { pos2(out.right(), (q.y).clamp(out.top() + 14.0, out.bottom() - 14.0)) };
    ui.painter().line_segment([q, edge], Stroke::new(1.0, with_alpha(col, 0.5 * a)));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::{Ascension, ItemCost, LevelCost};

    fn item(id: u32, count: u32, rarity: u8) -> ItemCost {
        ItemCost { id, count, rarity, icon: None }
    }

    #[test]
    fn peso_pelo_zoom() {
        assert_eq!(weight(4.0), 0.0);
        assert_eq!(weight(ENTER), 0.0);
        assert_eq!(weight(FULL), 1.0);
        assert!(weight(10.0) > 0.0 && weight(10.0) < 1.0);
        // Os anéis de fora chegam depois.
        assert!(ring_k(0.3, 0) > ring_k(0.3, 5));
        assert_eq!(ring_k(1.0, 5), 1.0);
    }

    #[test]
    fn a_chegada_monta_de_dentro_para_fora_e_acaba() {
        // Longe, parada; chegando, corre mesmo com a roda parada no meio do caminho.
        assert_eq!(Arrival::tick(0.0, 0.2, 0.1), 0.0);
        assert!(Arrival::tick(0.0, 0.5, 0.1) > 0.0 && Arrival::tick(0.4, 0.2, 0.1) > 0.4);
        assert_eq!(Arrival::tick(1.2, 0.1, 0.1), 0.0, "saindo, a próxima chegada toca de novo");
        let mid = Arrival(0.6);
        assert!((0..4).all(|r| mid.body(r, 0, 6) > mid.body(r + 1, 0, 6)));
        assert!((0..5).all(|r| mid.body(r, 0, 6) >= mid.body(r, 5, 6)));
        let end = Arrival(Arrival::DONE);
        assert!((0..5).all(|r| (0..16).all(|i| end.body(r, i, 16) == 1.0) && end.orbit(r) == 1.0));
    }

    #[test]
    fn a_rolada_pousa_no_sistema_e_a_proxima_segue() {
        let mut l = Landing::default();
        let mut z = 5.0;
        for n in 0..60 {
            z = l.step(z, z * 1.2, n as f64 * 0.016);
        }
        assert_eq!(z, LAND, "uma rolada só, por mais forte que seja");
        z = l.step(z, z * 1.2, 2.0);
        assert!(z > LAND, "a próxima passa");
        assert!(l.step(z, z / 1.5, 2.1) < LAND, "para fora nada segura");
        assert_eq!(l.step(9.0, 10.0, 3.0), 10.0);
    }

    #[test]
    fn cada_habilidade_tem_um_lado_e_um_nome_curto() {
        use tethys_sync::model::Skill;
        let kinds = ["ATQ Normal", "Habilidade de Ressonância", "Liberação de Ressonância", "Habilidade Inerente", "Habilidade Intro", "Circuito Ressonante", "Habilidade Outro", "Ruptura de Sintonia"];
        assert_eq!(kinds.map(short), ["ATQ Normal", "Habilidade", "Liberação", "Inerente", "Intro", "Circuito", "Outro", "Ruptura de Sintonia"]);
        let d = ResonatorDetail { skills: kinds.iter().map(|k| Skill { kind: k.to_string(), name: String::new(), description: Default::default(), icon: None, attributes: vec![], cost: vec![] }).collect(), ..Default::default() };
        assert_eq!(sides(&d), (vec![0, 1, 2, 5, 7], vec![3, 4, 6]));
    }

    #[test]
    fn cinturao_soma_por_item() {
        let d = ResonatorDetail {
            ascension: vec![Ascension { level_limit: 40, gold: 0, items: vec![item(1, 4, 2), item(2, 3, 4)] }, Ascension { level_limit: 50, gold: 0, items: vec![item(1, 8, 2)] }],
            skill_costs: vec![LevelCost { level: 2, items: vec![item(1, 2, 2), item(3, 1, 5)] }],
            ..Default::default()
        };
        let b = belt(&d);
        assert_eq!(b.iter().map(|m| m.id).collect::<Vec<_>>(), vec![3, 2, 1], "raros primeiro");
        let m1 = b.iter().find(|m| m.id == 1).unwrap();
        assert_eq!((m1.ascension, m1.per_skill), (12, 2));
        assert!(belt(&ResonatorDetail::default()).is_empty());
    }

    #[test]
    fn escolhe_selecionada_depois_a_atual_depois_a_mais_perto() {
        let stars = [(1, pos2(0.0, 0.0)), (2, pos2(100.0, 0.0)), (3, pos2(200.0, 0.0))];
        let exists = |id: u32| id <= 5;
        assert_eq!(choose(Some(3), Some(2), &stars, exists, pos2(0.0, 0.0)), Some(3));
        assert_eq!(choose(None, Some(2), &stars, exists, pos2(0.0, 0.0)), Some(2));
        assert_eq!(choose(None, None, &stars, exists, pos2(190.0, 5.0)), Some(3));
        // Selecionada fora do quadro não vale; a presa fora do quadro continua.
        assert_eq!(choose(Some(5), None, &stars, exists, pos2(90.0, 0.0)), Some(2));
        assert_eq!(choose(None, Some(5), &stars, exists, pos2(90.0, 0.0)), Some(5));
        assert_eq!(choose(None, Some(9), &stars, exists, pos2(90.0, 0.0)), Some(2));
    }
}
