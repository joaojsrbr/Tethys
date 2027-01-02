//! O arranjo do cartão e a pintura de cada bloco.
//!
//! Cada bloco sabe a altura que ocupa; os ligados são empilhados e o que sobra vira arte, com a câmera
//! acompanhando. As medidas são do cartão no tamanho cheio (1600 × 900 no deitado).

use super::super::super::*;
use super::data::{Card, Face, Glyph, Shell, Stat1};
use super::pen::{bold, sans, Ink, Pen, BODY, DIM};
use crate::assets::Fit;
use egui::pos2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Debug)]
pub enum Format {
    #[default]
    Wide,
    Tall,
    Square,
    Team,
}
use Format::*;

pub const FORMATS: [Format; 4] = [Wide, Tall, Square, Team];

impl Format {
    pub fn size(self) -> [f32; 2] {
        match self {
            Tall => [1080.0, 1920.0],
            Square => [1080.0, 1080.0],
            _ => [1600.0, 900.0],
        }
    }
    fn pick<T>(self, wide: T, tall: T, square: T) -> T {
        match self {
            Tall => tall,
            Square => square,
            _ => wide,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum Many {
    #[default]
    All,
    Few,
    None,
}

/// O que aparece no cartão.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Show {
    pub damage: bool,
    pub share: bool,
    pub goals: bool,
    pub weapon: bool,
    pub gain: bool,
    pub chain: bool,
    /// Todos, os dois que decidem, ou nenhum.
    pub stats: Many,
    /// Com os sorteios, só o principal, ou nenhum.
    pub echoes: Many,
}

impl Default for Show {
    fn default() -> Self {
        Show { damage: true, share: true, goals: true, weapon: true, gain: true, chain: true, stats: Many::All, echoes: Many::All }
    }
}

impl Show {
    pub const FEW: Show = Show { damage: true, share: false, goals: false, weapon: true, gain: false, chain: false, stats: Many::Few, echoes: Many::Few };
    pub const ART: Show = Show { damage: false, share: false, goals: false, weapon: false, gain: false, chain: false, stats: Many::None, echoes: Many::None };
}

/// Os blocos: primeiro os do cartão de uma pessoa, depois os do time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Block {
    Name,
    Damage,
    Stats,
    Weapon,
    Echoes,
    Chain,
    Total,
    Who,
    Part,
    Arm,
    Mains,
}
use Block::*;
pub const BLOCKS: usize = 11;

/// Onde um bloco está: o canto, o tamanho e a largura na medida dele.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub k: f32,
    pub w: f32,
}

/// Um cartão arrumado.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Plan {
    pub f: Format,
    pub at: [Option<Spot>; BLOCKS],
    /// Tamanho do nome.
    name: f32,
    /// Altura de cada atributo.
    row: f32,
    /// Atributos em duas colunas; só os dois principais.
    half: bool,
    two: bool,
    /// Arma deitada, com o texto ao lado.
    flat: bool,
    goals: bool,
    share: bool,
    gain: bool,
    subs: bool,
    /// A cadeia deita quando falta altura.
    lying: bool,
    /// Onde a noite começa embaixo, e a da direita (opacidade 0 ou 1, e a altura dela quando não toma tudo).
    veil: f32,
    right: Option<Option<f32>>,
    /// O que a câmera lê: quanto o lado direito está ocupado, se sobrou o pé, e onde o texto começa.
    side: f32,
    free: bool,
    top: f32,
}

const GOLD: f32 = 1.2;

struct Sizes {
    fs: f32,
    pad: f32,
    end: f32,
    /// Linha do nome: folga em cima, letra, espaço e ícone.
    sub: [f32; 4],
    /// Dano: letra, folga, uma rotação, todas elas, espaço, "do máximo" e a porcentagem dele.
    dmg: [f32; 7],
    /// Parte de cada uma: folga, altura, retrato e letra.
    part: [f32; 4],
    /// Arma: largura, altura da arte, arte, folga, nome, folga, letra e linha.
    arm: [f32; 8],
}

fn sizes(f: Format) -> Sizes {
    match f {
        Tall => Sizes {
            fs: 28.0,
            pad: 48.0,
            end: 1858.0,
            sub: [16.0, 29.0, 16.0, 36.0],
            dmg: [28.0, 6.0, 96.0, 52.0, 28.0, 23.0, 29.0],
            part: [16.0, 64.0, 48.0, 28.0],
            arm: [272.0, 192.0, 182.0, 14.0, 28.0, 4.0, 25.0, 35.0],
        },
        Square => Sizes {
            fs: 22.0,
            pad: 44.0,
            end: 1034.0,
            sub: [10.0, 22.0, 12.0, 28.0],
            dmg: [22.0, 4.0, 78.0, 42.0, 24.0, 18.0, 23.0],
            part: [10.0, 46.0, 36.0, 22.0],
            arm: [212.0, 118.0, 112.0, 10.0, 22.0, 0.0, 20.0, 24.0],
        },
        _ => Sizes {
            fs: 19.0,
            pad: 40.0,
            end: 856.0,
            sub: [12.0, 20.0, 12.0, 26.0],
            dmg: [19.0, 4.0, 70.0, 38.0, 20.0, 16.0, 20.0],
            part: [12.0, 46.0, 34.0, 20.0],
            arm: [206.0, 186.0, 166.0, 12.0, 21.0, 6.0, 18.0, 27.9],
        },
    }
}

impl Plan {
    fn put(&mut self, b: Block, x: f32, y: f32, k: f32, w: f32) {
        self.at[b as usize] = Some(Spot { x, y, k, w: w / k });
    }
    fn stats<'a>(&self, who: &'a Face) -> Vec<&'a Stat1> {
        let n = who.stats.len();
        who.stats.iter().enumerate().filter(|(i, _)| if self.two { *i < 2 } else { !(self.f == Square && n == 7 && *i == 4) }).map(|x| x.1).collect()
    }
    fn stats_h(&self, who: &Face) -> f32 {
        let fs = sizes(self.f).fs;
        let list = self.stats(who);
        if self.two {
            return fs * if self.goals && list.iter().any(|s| s.goal.is_some()) { 5.37 } else { 4.24 };
        }
        let cols = if self.half || self.f == Square { 2 } else { 1 };
        list.len().div_ceil(cols) as f32 * self.row
    }
    fn weapon_h(&self, pen: &Pen, who: &Face) -> f32 {
        let s = sizes(self.f);
        let [w, art, _, m1, name, m2, _, line] = s.arm;
        let lines = |w: f32| who.weapon.as_ref().map_or(1, |x| pen.wrap(&x.name, bold(name, STAR), w, 2).len()) as f32 * name * GOLD;
        if self.flat {
            return (s.fs * 6.6).max(lines(s.fs * 12.5) + s.fs * 0.25 + 3.0 * line);
        }
        art + m1 + lines(w) + if self.f == Square { 0.0 } else { m2 + 3.0 * line }
    }
    fn damage_h(&self) -> f32 {
        let s = sizes(self.f);
        s.dmg[0] * GOLD + s.dmg[1] + s.dmg[2] + if self.share { s.part[0] + s.part[1] } else { 0.0 }
    }
    fn name_h(&self) -> f32 {
        let [gap, fs, _, art] = sizes(self.f).sub;
        self.name + gap + art.max(fs * GOLD)
    }
    fn echo_h(&self, pen: &Pen, who: &Face, w: f32) -> f32 {
        let rows = who.echoes.iter().map(|e| e.subs.len()).max().unwrap_or(0).max(1) as f32;
        match self.f {
            Tall => 112.0 + 70.8 + if self.subs { 42.0 + 28.0 * rows } else { 34.0 + 12.0 + self.names(pen, who, w) * 24.0 + if self.gain { 27.0 } else { 0.0 } },
            Square => 57.8 + 24.0 + 9.0 + 18.6 + if self.gain { 25.8 } else { 0.0 } + if self.subs { 6.0 + 23.0 * rows } else { 0.0 },
            _ => 24.0 + if self.gain { 74.0 } else { 66.0 } + 36.0 + if self.subs { 35.0 + 24.0 * rows } else { 26.0 },
        }
    }
    /// Quantas linhas o nome de eco mais comprido pede no cartão em pé.
    fn names(&self, pen: &Pen, who: &Face, w: f32) -> f32 {
        let col = (w - 4.0 * 24.0) / 5.0;
        who.echoes.iter().map(|e| pen.wrap(echo_name(e), bold(20.0, STAR), col, 2).len()).max().unwrap_or(1) as f32
    }
}

fn echo_name(e: &Shell) -> &str {
    e.name.as_deref().unwrap_or("Eco a escolher")
}

/// O nome enche a largura dele, sem passar da altura.
fn name_size(pen: &Pen, f: Format, name: &str) -> f32 {
    let (max, w) = f.pick((96.0, 540.0), (132.0, 860.0), (92.0, 600.0));
    let one = pen.width(name, bold(100.0, STAR)) * 0.965 / 100.0;
    (w / one.max(0.1)).min(max)
}

/// Arruma o cartão de `who`, ou o do time.
pub fn arrange(pen: &Pen, card: &Card, who: usize, f: Format, show: &Show) -> Plan {
    let mut p = Plan { f, name: 96.0, row: 50.0, goals: show.goals, share: show.share, ..Default::default() };
    if f == Team {
        team(&mut p, card, show);
        return p;
    }
    let Some(face) = card.faces.get(who) else { return p };
    p.name = name_size(pen, f, &face.name);
    p.two = show.stats == Many::Few;
    p.flat = show.stats != Many::All;
    p.gain = show.gain && show.echoes != Many::None && face.gains();
    let s = sizes(f);
    let bw = f.size()[0];
    let w = bw - 2.0 * s.pad;
    let (dmg, echoes) = (show.damage && card.total > 0.0, show.echoes != Many::None && !face.echoes.is_empty());
    let best = face.rated;
    if f == Wide {
        let mut foot = s.end;
        if echoes {
            p.subs = show.echoes == Many::All;
            foot = s.end - p.echo_h(pen, face, w);
            p.put(Echoes, s.pad, foot, 1.0, w);
        }
        let top = if echoes { foot - 24.0 } else { s.end + 4.0 };
        p.put(Name, s.pad, top - p.name_h() - if echoes { 12.0 } else { 18.0 }, 1.0, 800.0);
        // À direita: o dano em cima, atributos e arma embaixo. Pouca coisa desce para o pé.
        let (x, rw, bot) = (884.0, 676.0, if echoes { foot - 34.0 } else { s.end });
        let (room, kd) = (bot - 30.0, if best { 1.0 } else { 1.14 });
        let hd = if dmg { p.damage_h() * kd } else { 0.0 };
        let gap = if dmg { 26.0 } else { 0.0 };
        let m = middle(&mut p, pen, face, show, rw, Some(room - hd - gap));
        let sum = hd + m.as_ref().map_or(0.0, |m| m.h + gap);
        let any = dmg || m.is_some();
        let full = sum > room * 0.8;
        let y0 = if full { 30.0 + (room - sum).max(0.0) / 2.0 } else { bot - sum };
        if dmg {
            p.put(Damage, x, y0, kd, rw);
        }
        if let Some(m) = m {
            m.go(&mut p, x, y0 + hd + gap);
        }
        p.right = any.then_some((!full).then_some(y0));
        p.veil = if echoes { foot } else { s.end + 70.0 };
        p.side = if !any { 0.0 } else if full { 1.0 } else { 0.45 };
        p.free = !echoes;
    } else {
        // Em pé e quadrado: uma pilha só, de baixo para cima.
        let (g, last) = f.pick((0.0, 0.0), (34.0, 34.0), (20.0, 18.0));
        let stack = |p: &mut Plan| {
            let mut y = s.end;
            let mut any = false;
            if echoes {
                y -= p.echo_h(pen, face, w);
                p.put(Echoes, s.pad, y, 1.0, w);
                (y, any) = (y - g, true);
            }
            if let Some(m) = middle(p, pen, face, show, w, None) {
                y -= m.h;
                m.go(p, s.pad, y);
                (y, any) = (y - g, true);
            }
            if dmg {
                let k = if best { 1.0 } else { f.pick(1.0, 1.12, 1.08) };
                y -= p.damage_h() * k;
                p.put(Damage, s.pad, y, k, w);
                (y, any) = (y - g, true);
            }
            let y = if any { y + g - last } else { s.end - 10.0 } - p.name_h();
            p.put(Name, s.pad, y, 1.0, w);
            y
        };
        p.subs = f == Tall && show.echoes == Many::All;
        let mut y = stack(&mut p);
        // No quadrado os sorteios só entram quando sobra lugar para eles.
        if f == Square && show.echoes == Many::All {
            p.subs = true;
            let with = stack(&mut p);
            if with < 330.0 {
                p.subs = false;
                y = stack(&mut p);
            } else {
                y = with;
            }
        }
        p.lying = y < 360.0;
        (p.veil, p.top) = (y, y);
    }
    if show.chain && !face.nodes.is_empty() {
        let (x, _, _) = chain_size(f);
        p.put(Chain, x, x, 1.0, 100.0);
    }
    p
}

/// Atributos e arma, que dividem a largura ou empilham.
struct Middle {
    h: f32,
    parts: Vec<(Block, f32, f32, f32, f32)>,
}

impl Middle {
    fn go(self, p: &mut Plan, x: f32, y: f32) {
        for (b, dx, dy, k, w) in self.parts {
            p.put(b, x + dx, y + dy, k, w);
        }
    }
}

fn middle(p: &mut Plan, pen: &Pen, who: &Face, show: &Show, w: f32, lim: Option<f32>) -> Option<Middle> {
    let f = p.f;
    let stats = show.stats != Many::None && !who.stats.is_empty();
    let arm = show.weapon && who.weapon.is_some();
    let n = p.stats(who).len().max(1) as f32;
    let fit = |k: f32, less: f32| lim.map_or(50.0, |l| ((l - less) / n / k).clamp(43.0, 58.0));
    if stats && !p.two && arm {
        let ww = sizes(f).arm[0];
        let gap = f.pick(30.0, 72.0, 64.0);
        p.row = fit(1.0, 0.0);
        let dy = f.pick(12.0, 12.0, 6.0);
        let h = p.stats_h(who).max(p.weapon_h(pen, who) + dy);
        return Some(Middle { h, parts: vec![(Stats, 0.0, 0.0, 1.0, w - ww - gap), (Weapon, w - ww, dy, 1.0, ww)] });
    }
    if stats && !p.two {
        // Sem arma a lista toma a largura; no quadrado, e em pé sem metas, em duas colunas.
        p.half = f == Square || (f == Tall && !show.goals);
        let k = f.pick(1.1, if p.half { 1.06 } else { 1.2 }, 1.08);
        p.row = fit(k, 6.0);
        return Some(Middle { h: p.stats_h(who) * k, parts: vec![(Stats, 0.0, 0.0, k, w)] });
    }
    if !stats && !arm {
        return None;
    }
    let ks = f.pick(1.2, 1.28, 1.22);
    let kw = if stats { f.pick(1.0, 1.1, 1.0) } else { f.pick(1.3, 1.3, 1.2) };
    let hs = if stats { p.stats_h(who) * ks } else { 0.0 };
    let gap = if stats && arm { f.pick(30.0, 36.0, 24.0) } else { 0.0 };
    let hw = if arm { p.weapon_h(pen, who) * kw } else { 0.0 };
    let mut parts = vec![];
    if stats {
        parts.push((Stats, 0.0, 0.0, ks, w));
    }
    if arm {
        parts.push((Weapon, 0.0, hs + gap, kw, w));
    }
    Some(Middle { h: hs + gap + hw, parts })
}

fn team(p: &mut Plan, card: &Card, show: &Show) {
    let mut y = 854.0;
    if show.damage && card.total > 0.0 {
        y -= 62.0;
        p.put(Total, 40.0, y, 1.0, 1524.0);
        y -= 26.0;
    }
    let w = 1600.0 / card.faces.len().max(1) as f32 - 76.0;
    let has = [show.echoes != Many::None && card.faces.iter().any(|f| !f.mains().is_empty()), show.weapon && card.faces.iter().any(|f| f.weapon.is_some()), show.damage && card.total > 0.0, true];
    for (i, (b, h, gap)) in [(Mains, 62.4, 26.0), (Arm, 80.0, 24.0), (Part, 56.0, 10.0), (Who, 96.0, 0.0)].into_iter().enumerate() {
        if has[i] {
            y -= h;
            p.put(b, 40.0, y, 1.0, w);
            p.top = y;
            y -= gap;
        }
    }
    p.veil = p.top;
}

/// Onde fica o meio do rosto (fração do cartão) e a aproximação.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Debug)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// O enquadramento de partida de cada pessoa com o cartão completo. Quem não está aqui usa o geral, que
/// serve porque `scene::cast` já diz onde é o rosto e quanto mostrar.
fn home(id: u32, f: Format) -> View {
    let v = |x, y, z| View { x, y, z };
    match (id, f) {
        (_, Team) => v(0.5, 0.26, 1.2),
        (1311, Wide) => v(0.33, 0.3, 1.36),
        (1311, Tall) => v(0.55, 0.2, 2.35),
        (1311, Square) => v(0.56, 0.22, 1.6),
        // Ela está de cabeça para baixo: o rosto fica no pé da cena, bem onde o nome é escrito.
        (1603, Wide) => v(0.36, 0.0, 1.3),
        (1603, Tall) => v(0.5, 0.06, 1.8),
        (1603, Square) => v(0.56, -0.07, 1.4),
        (_, Wide) => v(0.32, 0.3, 1.42),
        (_, Tall) => v(0.5, 0.2, 2.0),
        (_, Square) => v(0.52, 0.24, 1.6),
    }
}

/// A câmera segue o arranjo: com mais espaço livre a pessoa cresce e desce.
pub fn camera(id: u32, p: &Plan) -> View {
    let h = home(id, p.f);
    let r = match p.f {
        Wide => {
            let go = (1.0 - p.side) * if p.side > 0.0 { 0.6 } else { 1.0 };
            return View { x: h.x + (0.5 - h.x) * go, y: h.y + if p.free { 0.07 } else { 0.0 }, z: h.z * if p.free { 1.1 } else { 1.0 } };
        }
        Tall => 690.0,
        Square => 400.0,
        Team => 414.0,
    };
    let d = (p.top - r) / r;
    let g = 1.0 + d.clamp(-0.1, 1.0) * 0.22;
    View { x: h.x - (g - 1.0) * if p.f == Team { 0.3 } else { 0.45 }, y: h.y * (1.0 + d.clamp(-0.15, 1.4) * 0.55), z: h.z * g }
}

// ---------------------------------------------------------------------------
// Pintura
// ---------------------------------------------------------------------------

/// O que assina o cartão.
#[derive(Clone, PartialEq, Default)]
pub struct Sign {
    pub name: String,
    pub id: String,
}

/// Véu, blocos e assinatura, por cima da cena. `at` diz onde cada bloco está agora e quanto se vê dele.
pub fn paint(pen: &Pen, card: &Card, who: usize, p: &Plan, at: &[Option<(Spot, f32)>; BLOCKS], sign: &Sign) {
    let [w, h] = p.f.size();
    veil(pen, p);
    let on = |b: Block| at[b as usize].map(|(s, a)| (pen.moved(s.x, s.y, s.k, a), s.w));
    if p.f == Team {
        let col = w / card.faces.len().max(1) as f32;
        for (i, face) in card.faces.iter().enumerate() {
            let x = i as f32 * col;
            if i > 0 {
                pen.fill(x, 0.0, 2.0, h, 0.0, BASE);
            }
            let put = |b| on(b).map(|(pen, w)| (pen.moved(x, 0.0, 1.0, 1.0), w));
            if let Some((pen, w)) = put(Who) {
                let size = (w / (pen.width(&face.name, bold(100.0, STAR)) * 0.97 / 100.0).max(0.1)).min(96.0);
                pen.line(-4.0, 48.0, 0.0, &face.name, bold(size, STAR).track(-0.03));
            }
            if let Some((pen, _)) = put(Part) {
                let n = pen.figure(0.0, 48.4, 0.0, &percent(face.share), bold(56.0, STAR).track(-0.03), 0.76, false);
                pen.text(n + 12.0, 48.4, 0.0, &format!("do dano, {}", super::super::bits::dmg(card.per_round(face.dealt))), sans(21.0, BODY));
            }
            if let Some((pen, w)) = put(Arm) {
                arm(&pen, face, w);
            }
            if let Some((pen, w)) = put(Mains) {
                mains(&pen, face, w);
            }
        }
        if let Some((pen, w)) = on(Total) {
            total(&pen, card, w, p.share);
        }
    } else if let Some(face) = card.faces.get(who) {
        if let Some((pen, _)) = on(Chain) {
            chain(&pen, face, p);
        }
        if let Some((pen, _)) = on(Name) {
            name(&pen, face, p);
        }
        if let Some((pen, w)) = on(Damage) {
            damage(&pen, card, face, p, w);
        }
        if let Some((pen, w)) = on(Stats) {
            stats(&pen, face, p, w);
        }
        if let Some((pen, _)) = on(Weapon) {
            weapon(&pen, face, p);
        }
        if let Some((pen, w)) = on(Echoes) {
            echoes(&pen, face, p, w);
        }
    }
    let (left, right, up, fs, mark) = match p.f {
        Wide => (40.0, 40.0, 14.0, 18.0, 15.0),
        Tall => (48.0, 48.0, 26.0, 27.0, 21.0),
        Square => (44.0, 44.0, 18.0, 20.0, 16.0),
        Team => (40.0, 36.0, 14.0, 18.0, 16.0),
    };
    // Tudo na mesma linha de base.
    let base = h - up - fs * 0.5 + fs * 0.364;
    let mut x = left;
    if !sign.name.is_empty() {
        x += pen.text(x, base, 0.0, &sign.name, bold(fs, STAR)) + 0.7 * fs;
    }
    if !sign.id.is_empty() {
        pen.text(x, base, 0.0, &format!("ID {}", sign.id), sans(fs, BODY));
    }
    pen.text(w - right, base, 1.0, "TETHYS", sans(mark, DIM));
}

fn percent(f: f64) -> String {
    format!("{}%", super::super::bits::short(f * 100.0))
}

fn veil(pen: &Pen, p: &Plan) {
    let [w, h] = p.f.size();
    let (a, b, top, foot) = match p.f {
        Wide => (270.0, 6.0, 0.93, 0.95),
        Tall => (90.0, 300.0, 0.92, 0.97),
        Square => (130.0, 176.0, 0.9, 0.97),
        Team => (90.0, 170.0, 0.88, 0.97),
    };
    let (y0, y1) = (p.veil - a, p.veil + b);
    // Do nada à noite cheia em curva: em linha reta a borda de cima aparece como uma faixa.
    let mut ys = vec![(0.0f32.min(y0), 0.0)];
    for i in 0..=8 {
        let t = i as f32 / 8.0;
        ys.push((y0 + (y1 - y0) * t, top * t));
    }
    if y1 < h {
        ys.push((h, foot));
    }
    let clip = pen.p.with_clip_rect(pen.rect(0.0, 0.0, w, h).intersect(pen.p.clip_rect()));
    let pen = &Pen { p: &clip, ..*pen };
    pen.night(&[(0.0, 1.0), (w, 1.0)], &ys);
    if let Some(low) = p.right {
        let xs = [(0.38 * w, 0.0), (0.56 * w, 0.88), (0.76 * w, 0.94), (0.88 * w, 1.0), (w, 1.0)];
        match low {
            Some(y) => pen.night(&xs, &[(y - 260.0, 0.0), (y + 10.0, 1.0), (h, 1.0)]),
            None => pen.night(&xs, &[(0.0, 1.0), (h, 1.0)]),
        }
    }
}

/// Margem, espaço e diâmetro dos nós da cadeia.
fn chain_size(f: Format) -> (f32, f32, f32) {
    f.pick((28.0, 10.0, 46.0), (36.0, 14.0, 64.0), (28.0, 8.0, 46.0))
}

fn chain(pen: &Pen, who: &Face, p: &Plan) {
    let (_, gap, d) = chain_size(p.f);
    for (i, art) in who.nodes.iter().enumerate() {
        let at = i as f32 * (d + gap);
        let (x, y) = if p.lying { (at, 0.0) } else { (0.0, at) };
        let on = i < who.chain as usize;
        let c = pen.at(x + d / 2.0, y + d / 2.0);
        pen.p.circle_filled(c, d / 2.0 * pen.k, pen.color(with_alpha(BASE, 0.74)));
        let side = d * 0.68;
        let r = Rect::from_min_size(pos2(x + (d - side) / 2.0, y + (d - side) / 2.0), Vec2::splat(side));
        Pen { alpha: pen.alpha * if on { 1.0 } else { 0.45 }, ..*pen }.image(art, r, Fit::Contain, 0.0);
        pen.p.circle_stroke(c, (d / 2.0 - 0.75) * pen.k, Stroke::new((1.5 * pen.k).max(0.6), pen.color(if on { who.tint } else { with_alpha(STAR, 0.2) })));
    }
}

fn name(pen: &Pen, who: &Face, p: &Plan) {
    let [gap, fs, sp, art] = sizes(p.f).sub;
    pen.line(0.0, p.name / 2.0, 0.0, &who.name, bold(p.name, STAR).track(-0.025));
    let mid = p.name + gap + art.max(fs * GOLD) / 2.0;
    let mut x = pen.line(0.0, mid, 0.0, &super::super::bits::stars(who.rarity), sans(fs, theme::rarity_color(who.rarity)).track(0.1)) + sp;
    pen.image(&who.element_icon, Rect::from_min_size(pos2(x, mid - art / 2.0), Vec2::splat(art)), Fit::Contain, 0.0);
    x += art + sp;
    x += pen.line(x, mid, 0.0, &who.element, sans(fs, BODY)) + sp;
    x += pen.line(x, mid, 0.0, "Nv. ", sans(fs, BODY));
    pen.line(x, mid, 0.0, &who.level.to_string(), bold(fs, STAR));
}

fn damage(pen: &Pen, card: &Card, who: &Face, p: &Plan, w: f32) {
    let s = sizes(p.f);
    let [fs, gap, big, all, sp, note, pct] = s.dmg;
    let head = if card.rounds > 1 { format!("Dano do time em 1 rotação, e em {}", card.rounds) } else { "Dano do time em 1 rotação".into() };
    pen.line(0.0, fs * GOLD / 2.0, 0.0, &head, sans(fs, BODY));
    let y = fs * GOLD + gap;
    let mut room = w;
    if let Some(b) = who.best {
        // Duas linhas encostadas à direita, no pé do número.
        let (a, base2) = (percent(b), y + big - note * 0.65 + note * 0.364);
        let base1 = base2 - note * 1.3;
        let tail = pen.width(" do máximo", sans(note, BODY));
        let n = pen.figure(w - tail, base1, 1.0, &a, bold(pct, STAR), 0.76, false);
        pen.text(w, base1, 1.0, " do máximo", sans(note, BODY));
        let l2 = pen.text(w, base2, 1.0, "que os ecos dão", sans(note, BODY));
        room -= (n + tail).max(l2) + sp;
    }
    let base = y + big * 0.864;
    let (a, b) = (super::super::bits::full(card.per_round(card.total)), super::super::bits::full(card.total));
    let (i, j) = (bold(big, STAR).track(-0.03), bold(all, Color32::from_rgb(0xD4, 0xD4, 0xD8)).track(-0.03));
    let two = card.rounds > 1;
    let need = pen.width(&a, i) + if two { sp + pen.width(&b, j) } else { 0.0 };
    // Número comprido encolhe em vez de bater no vizinho.
    let k = (room / need.max(1.0)).min(1.0);
    let x = pen.text(0.0, base, 0.0, &a, Ink { size: i.size * k, ..i });
    if two {
        pen.text(x + sp * k, base, 0.0, &b, Ink { size: j.size * k, ..j });
    }
    if p.share {
        shares(pen, card, who.id, y + big + s.part[0], w, s.part);
    }
}

/// Duas pessoas do mesmo elemento no time têm a mesma cor: a segunda escurece.
fn tints(card: &Card) -> Vec<Color32> {
    card.faces.iter().enumerate().map(|(i, f)| if card.faces[..i].iter().any(|g| g.tint == f.tint) { mix(f.tint, BASE, 0.28 * card.faces[..i].iter().filter(|g| g.tint == f.tint).count() as f32) } else { f.tint }).collect()
}

/// A parte de cada uma, da maior para a menor, na largura que ela tem. Ninguém fica menor que o próprio
/// número.
fn shares(pen: &Pen, card: &Card, me: u32, y: f32, w: f32, [_, h, art, fs]: [f32; 4]) {
    let colors = tints(card);
    let mut list: Vec<(&Face, Color32)> = card.faces.iter().zip(colors).collect();
    list.sort_by(|a, b| b.0.share.total_cmp(&a.0.share));
    let room = w - 4.0 * (list.len().max(1) - 1) as f32;
    let least = art + 12.0 + pen.width("88,8%", bold(fs, STAR));
    let part = split(&list.iter().map(|x| x.0.share as f32).collect::<Vec<_>>(), room, least);
    let mut x = 0.0;
    for ((f, tint), pw) in list.iter().zip(part) {
        let pen = Pen { alpha: pen.alpha * if f.id == me { 1.0 } else { 0.72 }, ..*pen };
        pen.fill(x, y + h - 4.0, pw, 4.0, 0.0, *tint);
        let mid = y + (h - 4.0) / 2.0;
        pen.image(&f.icon, Rect::from_min_size(pos2(x, mid - art / 2.0), Vec2::splat(art)), Fit::Cover, art / 2.0);
        pen.figure(x + art + 9.0, mid + 0.364 * fs, 0.0, &percent(f.share), bold(fs, STAR), 0.76, false);
        x += pw + 4.0;
    }
}

/// Divide `room` na proporção de `parts`, com o mínimo `least` para cada um.
fn split(parts: &[f32], room: f32, least: f32) -> Vec<f32> {
    let least = least.min(room / parts.len().max(1) as f32);
    let mut fixed = vec![false; parts.len()];
    loop {
        let left = room - least * fixed.iter().filter(|f| **f).count() as f32;
        let sum: f32 = parts.iter().zip(&fixed).filter(|x| !x.1).map(|x| x.0).sum();
        let size = |i: usize| if fixed[i] { least } else if sum > 0.0 { left * parts[i] / sum } else { left / fixed.iter().filter(|f| !**f).count().max(1) as f32 };
        match (0..parts.len()).find(|i| !fixed[*i] && size(*i) < least - 0.01) {
            Some(i) => fixed[i] = true,
            None => return (0..parts.len()).map(size).collect(),
        }
    }
}

fn stats(pen: &Pen, who: &Face, p: &Plan, w: f32) {
    let fs = sizes(p.f).fs;
    let list = p.stats(who);
    let icon = |x: f32, mid: f32, s: &Stat1, bright: bool| match &s.glyph {
        Glyph::Art(u) => pen.image(u, Rect::from_min_size(pos2(x, mid - 0.65 * fs), Vec2::splat(1.3 * fs)), Fit::Contain, 0.0),
        Glyph::Lucide(g) => pen.glyph(x + 0.65 * fs, mid, g, 1.02 * fs, if bright { STAR } else { BODY }),
    };
    let goal = |x: f32, mid: f32, side: f32, s: &Stat1| -> f32 {
        let Some((text, ok)) = s.goal.as_ref().filter(|_| p.goals) else { return 0.0 };
        let i = sans(0.86 * fs, if *ok { Color32::from_rgb(0x4A, 0xDE, 0x80) } else { Color32::from_rgb(0xA9, 0xA9, 0xB1) });
        let mark = if *ok { 1.3 * i.size } else { 0.0 };
        let tw = pen.width(text, i);
        let left = x - (tw + mark) * side;
        if *ok {
            pen.glyph(left + 0.5 * i.size, mid, theme::icon::CHECK, i.size, i.color);
        }
        pen.line(left + mark, mid, 0.0, text, i);
        tw + mark
    };
    if p.two {
        let gap = 1.4 * fs;
        let n = list.len().max(1) as f32;
        let cw = (w - gap * (n - 1.0)) / n;
        for (i, s) in list.iter().enumerate() {
            let x = i as f32 * (cw + gap);
            icon(x, 0.65 * fs, s, true);
            pen.line(x + 1.5 * fs + 0.55 * fs, 0.65 * fs, 0.0, &s.name, sans(fs, STAR));
            pen.figure(x, 1.4 * fs + 2.835 * fs / 2.0 + 0.364 * 2.7 * fs, 0.0, &s.value, bold(2.7 * fs, STAR).track(-0.035), 0.56, false);
            goal(x, (1.3 + 0.1 + 2.835 + 0.1 + 0.515) * fs, 0.0, s);
        }
        return;
    }
    let square = p.f == Square;
    let cols = if p.half || square { 2 } else { 1 };
    let gap = if p.half { 2.4 * fs } else { 40.0 };
    let cw = if cols == 2 { (w - gap) / 2.0 } else { w };
    let col_gap = if square { 0.4 } else { 0.55 } * fs;
    for (i, s) in list.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let (x, y) = (c as f32 * (cw + gap), r as f32 * p.row);
        if r > 0 {
            pen.hair(x, y, cw, 0.11);
        }
        let mid = y + p.row / 2.0;
        let key = i < 2;
        icon(x, mid, s, key);
        let nx = x + 1.5 * fs + col_gap;
        let v = bold(if key { 1.3 } else { 1.06 } * fs, STAR).track(if key { -0.02 } else { 0.0 });
        let vw = pen.figure(x + cw, mid + 0.364 * v.size, 1.0, &s.value, v, 0.76, true);
        let mut right = x + cw - if square { vw } else { vw.max(4.87 * fs) } - col_gap;
        if !square {
            let g = goal(right, mid, 1.0, s);
            right -= if g > 0.0 { g + col_gap } else { 0.0 };
        }
        let ink = sans(fs, if key { STAR } else { BODY });
        let label = pen.wrap(&s.name, ink, (right - nx).max(20.0), 1);
        pen.line(nx, mid, 0.0, label.first().map_or("", |l| l), ink);
    }
}

/// O quadro da arma, na cor da raridade dela.
fn frame(pen: &Pen, x: f32, y: f32, w: f32, h: f32, rarity: u8) {
    let c = theme::rarity_gradient(rarity).0;
    let r = pen.rect(x, y, w, h);
    theme::gradient_rounded(pen.p, r, (10.0 * pen.k).round() as u8, pen.color(c).gamma_multiply(0.08), pen.color(c).gamma_multiply(0.28), false);
}

fn weapon(pen: &Pen, who: &Face, p: &Plan) {
    let Some(x) = &who.weapon else { return };
    let s = sizes(p.f);
    let [w, ah, art, m1, name, m2, fs, line] = s.arm;
    let (tx, mut y, tw);
    let i = bold(name, STAR);
    if p.flat {
        let side = 6.6 * s.fs;
        let inner = 6.0 * s.fs;
        tw = 12.5 * s.fs;
        let text = pen.wrap(&x.name, i, tw, 2).len() as f32 * name * GOLD + 0.25 * s.fs + 3.0 * line;
        let h = side.max(text);
        frame(pen, 0.0, (h - side) / 2.0, side, side, x.rarity);
        pen.relic(&x.icon, Rect::from_min_size(pos2((side - inner) / 2.0, (h - inner) / 2.0), Vec2::splat(inner)));
        (tx, y) = (side + 1.2 * s.fs, (h - text) / 2.0);
    } else {
        frame(pen, 0.0, 0.0, w, ah, x.rarity);
        pen.relic(&x.icon, Rect::from_min_size(pos2((w - art) / 2.0, (ah - art) / 2.0), Vec2::splat(art)));
        (tx, y, tw) = (0.0, ah + m1, w);
    }
    for l in pen.wrap(&x.name, i, tw, 2) {
        pen.line(tx, y + name * GOLD / 2.0, 0.0, &l, i);
        y += name * GOLD;
    }
    if p.f == Square && !p.flat {
        return;
    }
    y += if p.flat { 0.25 * s.fs } else { m2 };
    let mut row = |a: &str, b: &str, c: &str| {
        let mid = y + line / 2.0;
        pen.line(tx, mid, 0.0, a, sans(fs, BODY));
        let n = pen.figure(tx + tw, mid + 0.364 * fs, 1.0, c, bold(fs, STAR), 0.76, false);
        pen.line(tx + tw - n, mid, 1.0, b, sans(fs, BODY));
        y += line;
    };
    row(&format!("Nv. {}", x.level), "Refin. ", &x.rank.to_string());
    row("ATQ", "", &x.atk);
    if let Some((k, v)) = &x.sub {
        row(k, "", v);
    }
}

fn echoes(pen: &Pen, who: &Face, p: &Plan, w: f32) {
    let gap = p.f.pick(36.0, 24.0, 24.0);
    let n = who.echoes.len().max(1) as f32;
    let cw = (w - gap * (n - 1.0)) / n;
    let h = p.echo_h(pen, who, w);
    let names = if p.f == Tall && !p.subs { p.names(pen, who, w) } else { 0.0 };
    for (i, e) in who.echoes.iter().enumerate() {
        let c = pen.moved(i as f32 * (cw + gap), 0.0, 1.0, 1.0);
        if i > 0 {
            c.p.vline(c.at(-gap / 2.0, 0.0).x, c.at(0.0, 0.0).y..=c.at(0.0, h).y, Stroke::new(c.k.max(0.5), c.color(with_alpha(STAR, 0.13))));
        }
        match p.f {
            Tall => echo_tall(&c, e, p, cw, names),
            Square => echo_square(&c, e, p, cw),
            _ => echo_wide(&c, e, p, cw, who.tint),
        }
    }
}

fn echo_art(pen: &Pen, e: &Shell, x: f32, y: f32, side: f32) {
    let r = Rect::from_min_size(pos2(x, y), Vec2::splat(side));
    match &e.icon {
        Some(u) => pen.relic(u, r),
        None => {
            let r = pen.rect(x, y, side, side).shrink(side * 0.08 * pen.k);
            pen.p.extend(egui::Shape::dashed_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], Stroke::new((2.0 * pen.k).max(0.6), pen.color(with_alpha(STAR, 0.22))), 6.0 * pen.k, 5.0 * pen.k));
        }
    }
}

fn echo_wide(pen: &Pen, e: &Shell, p: &Plan, w: f32, tint: Color32) {
    let art = if p.gain { 100.0 } else { 92.0 };
    echo_art(pen, e, w - art, -6.0, art);
    // Quem é: sonata, custo, nível, nome e quanto rende.
    let mut x = 0.0;
    if let Some(s) = &e.sonata {
        pen.image(s, Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(24.0)), Fit::Contain, 0.0);
        x = 24.0 + 7.6;
    }
    x += pen.line(x, 12.0, 0.0, &format!("C{}", e.cost), sans(19.0, BODY)) + 7.6;
    pen.line(x, 12.0, 0.0, &format!("+{}", e.level), sans(19.0, DIM));
    let i = bold(17.0, if e.name.is_some() { STAR } else { DIM });
    for (j, l) in pen.wrap(echo_name(e), i, w - 106.0, 2).iter().enumerate() {
        pen.line(0.0, 28.0 + 10.2 + 20.4 * j as f32, 0.0, l, i);
    }
    let block = if p.gain { 62.0 } else { 54.0 };
    if let Some(g) = e.gain.as_ref().filter(|_| p.gain) {
        pen.line(0.0, 28.0 + block - 10.2, 0.0, &format!("{g} de dano"), bold(17.0, Color32::from_rgb(0x4A, 0xDE, 0x80)));
    }
    let y = 24.0 + 4.0 + block + 8.0;
    // Os dois principais, na mesma régua dos sorteios: nome à esquerda, valor à direita.
    let base = y + 31.1;
    match &e.main {
        Some((k, v)) => {
            pen.text(0.0, base, 0.0, k, sans(19.0, STAR));
            pen.figure(w, base, 1.0, v, bold(36.0, STAR).track(-0.025), 0.76, false);
        }
        None => {
            pen.text(0.0, base, 0.0, "Principal a escolher", sans(19.0, DIM));
        }
    }
    let y = y + 36.0;
    if let Some((k, v)) = &e.fixed {
        let mid = y + if p.subs { 12.0 } else { 13.0 };
        pen.line(0.0, mid, 0.0, k, sans(18.0, STAR));
        pen.figure(w, mid + 0.364 * 18.0, 1.0, v, bold(18.0, STAR), 0.76, true);
    }
    if !p.subs {
        return;
    }
    pen.hair(0.0, y + 29.5, w, 0.2);
    let mut y = y + 35.0;
    if e.subs.is_empty() {
        pen.line(0.0, y + 12.0, 0.0, "Sem sorteios", sans(18.0, DIM));
    }
    for (j, r) in e.subs.iter().enumerate() {
        let mid = y + 12.0;
        pen.line(0.0, mid, 0.0, &r.name, sans(18.0, if j < 2 { STAR } else { BODY }));
        let vw = pen.figure(w, mid + 0.364 * 18.0, 1.0, &r.value, bold(18.0, STAR), 0.76, true).max(60.3);
        if let Some((n, of)) = r.tier.filter(|_| !pen.mini) {
            let x = w - vw - 10.0 - 46.0;
            for t in 0..of {
                pen.fill(x + 6.0 * t as f32, mid - 5.5, 4.0, 11.0, 1.0, if t < n { tint } else { with_alpha(STAR, 0.17) });
            }
        }
        y += 24.0;
    }
}

fn echo_tall(pen: &Pen, e: &Shell, p: &Plan, w: f32, names: f32) {
    echo_art(pen, e, w / 2.0 - 60.0, -22.0, 120.0);
    let mut y = 112.0;
    match &e.main {
        Some((k, v)) => {
            pen.figure(0.0, y + 40.0 * 0.864, 0.0, v, bold(40.0, STAR).track(-0.025), 0.76, false);
            pen.line(0.0, y + 42.0 + 14.4, 0.0, k, sans(24.0, BODY));
        }
        None => {
            pen.line(0.0, y + 42.0 + 14.4, 0.0, "A escolher", sans(24.0, DIM));
        }
    }
    y += 70.8;
    if let Some((k, v)) = &e.fixed {
        let mid = y + if p.subs { 16.0 } else { 17.0 };
        pen.line(0.0, mid, 0.0, k, sans(21.0, STAR));
        pen.figure(w, mid + 0.364 * 21.0, 1.0, v, bold(21.0, STAR), 0.76, true);
    }
    if !p.subs {
        y += 34.0 + 12.0;
        let i = bold(20.0, if e.name.is_some() { STAR } else { DIM });
        for (j, l) in pen.wrap(echo_name(e), i, w, 2).iter().enumerate() {
            pen.line(0.0, y + 12.0 + 24.0 * j as f32, 0.0, l, i);
        }
        if let Some(g) = e.gain.as_ref().filter(|_| p.gain) {
            pen.line(0.0, y + names * 24.0 + 3.0 + 12.0, 0.0, &format!("{g} de dano"), bold(20.0, Color32::from_rgb(0x4A, 0xDE, 0x80)));
        }
        return;
    }
    pen.hair(0.0, y + 35.5, w, 0.2);
    y += 42.0;
    if e.subs.is_empty() {
        pen.line(0.0, y + 14.0, 0.0, "Sem sorteios", sans(21.0, DIM));
    }
    rolls(pen, e, y, w, 21.0, 28.0);
}

fn rolls(pen: &Pen, e: &Shell, mut y: f32, w: f32, fs: f32, line: f32) {
    for (j, r) in e.subs.iter().enumerate() {
        let mid = y + line / 2.0;
        pen.line(0.0, mid, 0.0, &r.name, sans(fs, if j < 2 { STAR } else { BODY }));
        pen.figure(w, mid + 0.364 * fs, 1.0, &r.value, bold(fs, STAR), 0.76, true);
        y += line;
    }
}

fn echo_square(pen: &Pen, e: &Shell, p: &Plan, w: f32) {
    echo_art(pen, e, w - 76.0, -6.0, 76.0);
    match &e.main {
        Some((k, v)) => {
            pen.figure(0.0, 32.0 * 0.864, 0.0, v, bold(32.0, STAR).track(-0.025), 0.76, false);
            pen.line(0.0, 35.0 + 11.4, 0.0, k, sans(19.0, BODY));
        }
        None => {
            pen.line(0.0, 35.0 + 11.4, 0.0, "A escolher", sans(19.0, DIM));
        }
    }
    let mut y = 57.8;
    if let Some((k, v)) = &e.fixed {
        let x = pen.line(0.0, y + 12.0, 0.0, k, sans(18.0, STAR)) + 7.2;
        pen.figure(x, y + 12.0 + 0.364 * 18.0, 0.0, v, bold(18.0, STAR), 0.76, false);
    }
    y += 24.0 + 9.0;
    let i = bold(15.5, if e.name.is_some() { STAR } else { DIM });
    pen.line(0.0, y + 9.3, 0.0, pen.wrap(echo_name(e), i, w, 1).first().map_or("", |l| l), i);
    y += 18.6;
    if p.gain {
        if let Some(g) = &e.gain {
            pen.line(0.0, y + 3.0 + 11.4, 0.0, &format!("{g} de dano"), bold(19.0, Color32::from_rgb(0x4A, 0xDE, 0x80)));
        }
        y += 25.8;
    }
    if p.subs {
        rolls(pen, e, y + 6.0, w, 17.0, 23.0);
    }
}

fn arm(pen: &Pen, who: &Face, w: f32) {
    let Some(x) = &who.weapon else { return };
    frame(pen, 0.0, 0.0, 80.0, 80.0, x.rarity);
    pen.relic(&x.icon, Rect::from_min_size(pos2(4.0, 4.0), Vec2::splat(72.0)));
    let i = bold(25.0, STAR);
    let lines = pen.wrap(&x.name, i, w - 96.0 - 52.0, 2);
    let top = 40.0 - lines.len() as f32 * 15.0;
    for (j, l) in lines.iter().enumerate() {
        pen.line(96.0, top + 15.0 + 30.0 * j as f32, 0.0, l, i);
    }
    // A sonata que mais aparece nos ecos.
    let list: Vec<&String> = who.echoes.iter().filter_map(|e| e.sonata.as_ref()).collect();
    if let Some(s) = list.iter().max_by_key(|s| list.iter().filter(|x| x == s).count()) {
        pen.image(s, Rect::from_min_size(pos2(w - 36.0, 22.0), Vec2::splat(36.0)), Fit::Contain, 0.0);
    }
}

fn mains(pen: &Pen, who: &Face, w: f32) {
    let list = who.mains();
    let (big, small) = (bold(32.0, STAR).track(-0.02), sans(21.0, BODY));
    let ws: Vec<f32> = list.iter().map(|(k, v)| pen.width(v, big).max(pen.width(k, small))).collect();
    let sum: f32 = ws.iter().sum();
    let k = (w / (sum + 16.0 * (list.len().max(1) - 1) as f32)).min(1.0);
    let gap = if list.len() > 1 { (w - sum * k) / (list.len() - 1) as f32 } else { 0.0 };
    let mut x = 0.0;
    for ((name, v), cw) in list.iter().zip(ws) {
        pen.figure(x, 17.6 + 0.364 * 32.0, 0.0, v, Ink { size: big.size * k, ..big }, 0.76, false);
        pen.line(x, 37.2 + 12.6, 0.0, name, Ink { size: small.size * k, ..small });
        x += cw * k + gap;
    }
}

fn total(pen: &Pen, card: &Card, w: f32, share: bool) {
    let mut x = pen.line(0.0, 31.0, 0.0, &super::super::bits::full(card.per_round(card.total)), bold(62.0, STAR).track(-0.03)) + 22.0;
    let i = sans(21.0, BODY);
    let mut tw = pen.line(x, 31.0 - if card.rounds > 1 { 12.6 } else { 0.0 }, 0.0, "de dano em 1 rotação", i);
    if card.rounds > 1 {
        let n = pen.line(x, 43.6, 0.0, &super::super::bits::full(card.total), bold(21.0, STAR));
        tw = tw.max(n + pen.line(x + n, 43.6, 0.0, &format!(" em {}", card.rounds), i));
    }
    x += tw + 22.0;
    if !share {
        return;
    }
    let room = w - x - 4.0 * (card.faces.len().max(1) - 1) as f32;
    let part = split(&card.faces.iter().map(|f| f.share as f32).collect::<Vec<_>>(), room, 6.0);
    for (pw, c) in part.iter().zip(tints(card)) {
        pen.fill(x, 28.0, *pw, 6.0, 3.0, c);
        x += pw + 4.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ninguem_some_na_barra_de_partes() {
        let v = split(&[0.97, 0.02, 0.01], 600.0, 90.0);
        assert_eq!((v[1], v[2]), (90.0, 90.0));
        assert!((v.iter().sum::<f32>() - 600.0).abs() < 0.01);
        // Sem dano nenhum, partes iguais.
        assert_eq!(split(&[0.0, 0.0], 100.0, 10.0), [50.0, 50.0]);
        // Mais gente do que cabe no mínimo: divide.
        assert_eq!(split(&[1.0, 0.0], 100.0, 80.0), [50.0, 50.0]);
    }
}
