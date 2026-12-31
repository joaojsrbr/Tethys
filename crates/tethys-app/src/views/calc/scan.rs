//! Lê a imagem que o bot oficial da Kuro gera no Discord (`/create`) e devolve os cinco ecos.
//!
//! Sem servidor e sem OCR genérico: a disposição do cartão é fixa (1920 × 1080) e tudo o que pode
//! aparecer nele já está no banco. Cada pedaço da imagem é comparado só com as respostas possíveis: a
//! arte com os ícones dos ecos, o nome com os 13 atributos, o valor com os degraus daquele atributo.
//! O que não fica claro volta vazio ([`Peca::doubts`]): o leitor nunca chuta.
//!
//! Módulo puro (sem tela): quem usa é [`super::import`].

use egui::epaint::text::{FontData, FontDefinitions, Fonts, TextOptions};
use egui::{Color32, FontFamily, FontId};
use image::imageops::{self, FilterType};
use image::RgbaImage;
use std::collections::{HashMap, HashSet};
use tethys_sync::model::{EchoStat, EchoSystem};

const W: u32 = 1920;
const H: u32 = 1080;
/// Onde começa a arte de cada um dos cinco ecos.
const PANEL: [i32; 5] = [22, 397, 771, 1145, 1518];
const ART: (u32, u32, u32) = (652, 190, 179);
/// Centro de cada linha de sorteio.
const ROWS: [i32; 5] = [893, 927, 961, 995, 1029];

/// Tudo com que o cartão é comparado, já fora do banco (a leitura roda em outra thread).
pub struct Book {
    pub es: EchoSystem,
    pub echoes: Vec<EchoRef>,
    /// Sonata e o ícone dela.
    pub sonatas: Vec<(u32, Vec<u8>)>,
    /// Id, nome em inglês e tipo de arma de cada Resonator e de cada arma.
    pub people: Vec<(u32, String, u32)>,
    pub weapons: Vec<(u32, String, u32)>,
    pub font: &'static [u8],
}

pub struct EchoRef {
    pub id: u32,
    pub cost: u8,
    pub sonatas: Vec<u32>,
    pub icon: Vec<u8>,
}

// ---------------------------------------------------------------------------
// Texto
// ---------------------------------------------------------------------------

/// Tinta de um pedaço da imagem: 0 = fundo, 1 = letra, recortada na caixa da letra.
#[derive(Clone)]
struct Ink {
    w: usize,
    h: usize,
    a: Vec<f32>,
}

impl Ink {
    fn trim(w: usize, h: usize, a: Vec<f32>) -> Option<Ink> {
        let on = |x: usize, y: usize| a[y * w + x] > 0.4;
        let x0 = (0..w).find(|x| (0..h).any(|y| on(*x, y)))?;
        let x1 = (0..w).rfind(|x| (0..h).any(|y| on(*x, y)))?;
        let y0 = (0..h).find(|y| (0..w).any(|x| on(x, *y)))?;
        let y1 = (0..h).rfind(|y| (0..w).any(|x| on(x, *y)))?;
        let mut out = Vec::with_capacity((x1 - x0 + 1) * (y1 - y0 + 1));
        for y in y0..=y1 {
            out.extend_from_slice(&a[y * w + x0..=y * w + x1]);
        }
        Some(Ink { w: x1 - x0 + 1, h: y1 - y0 + 1, a: out })
    }

    /// Lê a tinta de `x` × `y`. `None` se ali não há letra. `of` diz o quanto cada cor é letra.
    fn read(img: &RgbaImage, x: (i32, i32), y: (i32, i32), of: fn([u8; 4]) -> u8) -> Option<Ink> {
        let (w, h) = ((x.1 - x.0).max(1) as usize, (y.1 - y.0) as usize);
        let v: Vec<f32> = (0..w * h).map(|i| of(img.get_pixel((x.0 + (i % w) as i32).min(W as i32 - 1) as u32, (y.0 + (i / w) as i32) as u32).0) as f32).collect();
        let mut s = v.clone();
        s.sort_by(f32::total_cmp);
        let (lo, hi) = (s[s.len() / 2], s[s.len() - 1 - s.len() / 200]);
        if hi - lo < 60.0 {
            return None;
        }
        Ink::trim(w, h, v.iter().map(|v| ((v - lo) / (hi - lo)).clamp(0.0, 1.0)).collect())
    }

    /// Média de cada célula ao mudar de tamanho.
    fn resize(&self, w: usize, h: usize) -> Vec<f32> {
        let pass = |src: &[f32], n: usize, stride: usize, count: usize, step: usize, to: usize| -> Vec<f32> {
            let mut out = vec![0.0; to * count];
            let k = n as f32 / to as f32;
            for i in 0..to {
                let (a, b) = (i as f32 * k, (i + 1) as f32 * k);
                for j in a.floor() as usize..(b.ceil() as usize).min(n) {
                    let part = (b.min((j + 1) as f32) - a.max(j as f32)).max(0.0) / k;
                    for c in 0..count {
                        out[i * count + c] += part * src[j * stride + c * step];
                    }
                }
            }
            out
        };
        // Linhas e depois colunas; a segunda passada sai com as colunas em ordem, e volta.
        let rows = pass(&self.a, self.h, self.w, self.w, 1, h);
        let cols = pass(&rows, self.w, 1, h, self.w, w);
        (0..w * h).map(|i| cols[(i % w) * h + i / w]).collect()
    }

    /// Parecença de 0 a 1 com `other` esticado à mesma caixa.
    fn like(&self, other: &Ink) -> f32 {
        correlation(&self.a, &other.resize(self.w, self.h))
    }

    fn aspect(&self) -> f32 {
        self.w as f32 / self.h as f32
    }

    /// Pedaços separados por ao menos `gap` colunas em que nada passa de `faint`, na altura da linha toda.
    fn pieces(&self, gap: usize, faint: f32) -> Vec<Ink> {
        let empty = |x: usize| (0..self.h).all(|y| self.a[y * self.w + x] < faint);
        let mut spans: Vec<(usize, usize)> = Vec::new();
        for x in (0..self.w).filter(|x| !empty(*x)) {
            match spans.last_mut() {
                Some((_, b)) if x < *b + gap.max(1) => *b = x + 1,
                _ => spans.push((x, x + 1)),
            }
        }
        let cut = |(a, b): (usize, usize)| Ink { w: b - a, h: self.h, a: (0..(b - a) * self.h).map(|i| self.a[(i / (b - a)) * self.w + a + i % (b - a)]).collect() };
        spans.into_iter().map(cut).collect()
    }
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f32;
    let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (x - ma, y - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    if aa * bb <= 0.0 { 0.0 } else { ab / (aa * bb).sqrt() }
}

/// Escreve os textos possíveis com a fonte do app, para comparar.
struct Pen {
    fonts: Fonts,
    done: HashMap<String, Option<Ink>>,
}

impl Pen {
    fn new(font: &'static [u8]) -> Pen {
        let mut defs = FontDefinitions::empty();
        defs.font_data.insert("f".into(), std::sync::Arc::new(FontData::from_static(font)));
        for f in [FontFamily::Proportional, FontFamily::Monospace] {
            defs.families.insert(f, vec!["f".into()]);
        }
        Pen { fonts: Fonts::new(TextOptions { font_hinting: false, ..Default::default() }, defs), done: HashMap::new() }
    }

    fn write(&mut self, text: &str) -> Option<&Ink> {
        if !self.done.contains_key(text) {
            let ink = self.draw(text);
            self.done.insert(text.to_owned(), ink);
        }
        self.done[text].as_ref()
    }

    fn draw(&mut self, text: &str) -> Option<Ink> {
        let g = self.fonts.with_pixels_per_point(1.0).layout_no_wrap(text.to_owned(), FontId::proportional(36.0), Color32::WHITE);
        let sheet = self.fonts.texture_atlas().image();
        let (w, h) = (g.size().x.ceil() as usize + 8, g.size().y.ceil() as usize + 8);
        let mut a = vec![0.0f32; w * h];
        for row in &g.rows {
            for gl in row.row.glyphs.iter().filter(|g| !g.uv_rect.is_nothing()) {
                let at = row.pos + gl.pos.to_vec2() + gl.uv_rect.offset;
                let (ox, oy) = (at.x.round() as i32 + 4, at.y.round() as i32 + 4);
                for v in gl.uv_rect.min[1]..gl.uv_rect.max[1] {
                    for u in gl.uv_rect.min[0]..gl.uv_rect.max[0] {
                        let (x, y) = (ox + (u - gl.uv_rect.min[0]) as i32, oy + (v - gl.uv_rect.min[1]) as i32);
                        if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                            let k = sheet[(u as usize, v as usize)].a() as f32 / 255.0;
                            let c = &mut a[y as usize * w + x as usize];
                            *c = c.max(k);
                        }
                    }
                }
            }
        }
        Ink::trim(w, h, a)
    }
}

/// Parecença de dois pedaços já na mesma escala: o desenho, menos a largura que não bate.
fn shape_like(a: &Ink, b: &Ink) -> f32 {
    a.like(b) - 0.6 * (a.aspect() / b.aspect()).ln().abs()
}

/// Parecença de um texto: letra por letra quando as duas escritas têm as mesmas letras separadas (a letra
/// do cartão não é a do app, e num texto comprido a diferença de largura se acumula), senão palavra por
/// palavra ou o texto inteiro.
fn text_like(pen: &mut Pen, ink: &Ink, text: &str) -> f32 {
    let Some(r) = pen.write(text) else { return 0.0 };
    let whole = shape_like(ink, r);
    let by = |gap: usize, gap_ref: usize| {
        let (a, b) = (ink.pieces(gap, 0.3), r.pieces(gap_ref, 0.3));
        if a.len() != b.len() {
            return None;
        }
        let w = |i: &Ink| i.w as f32 / ink.w as f32;
        let sum: f32 = a.iter().map(w).sum();
        Some(a.iter().zip(&b).map(|(x, y)| shape_like(x, y) * w(x)).sum::<f32>() / sum)
    };
    // Na folha do app a letra é mais alta que a do cartão: a folga entre palavras cresce junto.
    let word = (r.h as f32 * 0.17) as usize;
    let fine = by(1, 1).or_else(|| by((ink.h as f32 * 0.17) as usize, word));
    whole.max(fine.unwrap_or(f32::MIN))
}

/// A letra clara do cartão, branca ou dourada.
fn bright(p: [u8; 4]) -> u8 {
    p[0].max(p[1]).max(p[2])
}
/// Só a branca: o selo dourado do nível fica ao lado do nome.
fn white(p: [u8; 4]) -> u8 {
    let (lo, hi) = (p[0].min(p[1]).min(p[2]), bright(p));
    lo.saturating_sub(hi - lo)
}
/// Letra escura sobre o selo dourado.
fn dark(p: [u8; 4]) -> u8 {
    255 - p[0]
}

/// Forma média de cada algarismo no cartão, em 8 × 14 pontos de 0 a f, e a largura sobre a altura. Medida
/// num cartão: a letra do app serve para os nomes, mas o 1, o 6 e o 8 dela são outros.
const DIGITS: [(char, f32, &str); 11] = [
    ('%', 1.129, "153003105db008108392190091743700a164640091749110928486e669b46a4a2a673a0a00091a0a00281a0a00451a0a00821a3a018006e6"),
    ('0', 0.643, "0026521005ceed402bc55cb24e7018d48c4004d8ac3003cabb2002bbbb2002cbbc2002ca9c3003c97d5005d63d8018d419d99d9203adeb30"),
    ('1', 0.595, "0124520017aee5002bced400012ad500001ae510011ad500001ae5000019d500001ae500001ad500001ae500011ad5105aadeca88eeeefeb"),
    ('2', 0.643, "014651003befea30bc539e8123002bb1000009e200001ac100004c8100018e410015d920003bb30002ac610029d700009ddbbca5ceddede9"),
    ('3', 0.643, "015652004ceeec407b637db212002ae200001ae200016da1017bdb20029eea3000026cb2000009e5100007d7730018e5dea8bec24adeea30"),
    ('4', 0.728, "000056300002ce600006ee60002b9d60017d5d6003b83d6017c33e603b813e606d746e839edddeea46668e9400003d6000003e6000003d60"),
    ('5', 0.643, "0243344218eeeee618d9777319c300001ab200002ab775101aedeec2045229e9000003cd000001be000102bd261007e98eb89dd417defc50"),
    ('6', 0.643, "00146520029eeec517d845a43b9300106d6000008c4232119c8cee81aec75ad69c5103c98c4002ab6c6113ba3b9205c918da8bc5028dec61"),
    ('7', 0.655, "66666664accccde855667bc500003b8100017b400003b8100005b5000017a300002a9200003b8100005c7100016c7100017c6100117c6100"),
    ('8', 0.643, "0135420018eeeb305e925c918c3019d27c4008c14d922ba118ebab4018ddeb207c428db1d90018e4e80106d6ea1007e59e957cc228eeeb30"),
    ('9', 0.607, "014752001aeeec407e926db2dc1006d5ea0003daeb0003abbd3016eb7eb8addb17dda5bb000013c9000104e711002bc48d87cd804befd711"),
];

/// Os algarismos já abertos em [`Ink`].
struct Digits(Vec<(char, f32, Ink)>);

impl Digits {
    fn new() -> Digits {
        Digits(DIGITS.iter().map(|(c, w, s)| (*c, *w, Ink { w: 8, h: 14, a: s.chars().map(|x| x.to_digit(16).unwrap_or(0) as f32 / 15.0).collect() })).collect())
    }

    /// O algarismo de um pedaço, ou `None` se dois empatam ou nenhum serve.
    fn of(&self, p: &Ink) -> Option<char> {
        let low = p.h * 2 / 3;
        if p.a[..low * p.w].iter().all(|v| *v < 0.4) {
            return Some('.');
        }
        let q = Ink { w: 8, h: 14, a: p.resize(8, 14) };
        let marks = self.0.iter().map(|(c, w, i)| (correlation(&q.a, &i.a) - 0.6 * (p.aspect() / w).ln().abs(), *c));
        clear(marks, 0.55, 0.08)
    }

    /// O número escrito em `ink`, entre os que podem estar ali: algarismo por algarismo e, se as letras se
    /// tocam (imagem reduzida), a linha inteira contra cada número possível.
    fn read<T: Clone>(&self, ink: &Ink, options: &[(String, T)]) -> Option<T> {
        let spelled = [0.2, 0.3, 0.4, 0.5, 0.6].into_iter().find_map(|faint| {
            let s = ink.pieces(1, faint).iter().map(|p| self.of(p)).collect::<Option<String>>()?;
            let mut hits = options.iter().filter(|o| o.0 == s);
            hits.next().map(|o| o.1.clone())
        });
        spelled.or_else(|| {
            let marks = options.iter().filter_map(|(s, t)| {
                let r = self.write(s)?;
                Some((ink.like(&r) - (ink.aspect() / r.aspect()).ln().abs(), t.clone()))
            });
            clear(marks, 0.6, 0.12)
        })
    }

    /// Escreve um número com a letra do cartão, na altura de 14 pontos.
    fn write(&self, s: &str) -> Option<Ink> {
        const GAP: usize = 1;
        let glyphs: Vec<(usize, Option<&Ink>)> = s
            .chars()
            .map(|c| match c {
                '.' => Some((3, None)),
                c => self.0.iter().find(|g| g.0 == c).map(|g| ((g.1 * 14.0).round() as usize, Some(&g.2))),
            })
            .collect::<Option<_>>()?;
        let w = glyphs.iter().map(|g| g.0 + GAP).sum::<usize>().checked_sub(GAP)?;
        let mut a = vec![0.0; w * 14];
        let mut x = 0;
        for (gw, g) in glyphs {
            let cell = g.map(|g| g.resize(gw, 14));
            for y in 0..14 {
                for i in 0..gw {
                    a[y * w + x + i] = match &cell {
                        Some(c) => c[y * gw + i],
                        None if y >= 11 => 0.9,
                        None => 0.0,
                    };
                }
            }
            x += gw + GAP;
        }
        Some(Ink { w, h: 14, a })
    }
}

/// Um valor como o cartão escreve: até uma casa, sem zero sobrando.
fn written(v: f64, pct: bool) -> String {
    if !pct {
        return format!("{v:.0}");
    }
    let s = format!("{v:.1}");
    format!("{}%", s.strip_suffix(".0").unwrap_or(&s))
}

/// O melhor, se passa de `min` e fica `gap` à frente do segundo.
fn clear<T: Clone>(marks: impl Iterator<Item = (f32, T)>, min: f32, gap: f32) -> Option<T> {
    let mut v: Vec<(f32, T)> = marks.collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let next = v.get(1).map_or(f32::MIN, |x| x.0);
    v.first().filter(|x| x.0 >= min && x.0 - next >= gap).map(|x| x.1.clone())
}

// ---------------------------------------------------------------------------
// Desenhos
// ---------------------------------------------------------------------------

/// Uma figura pequena, em cor, sobre o fundo escuro do cartão.
fn swatch(img: &RgbaImage, side: u32) -> Vec<f32> {
    let s = imageops::resize(img, side, side, FilterType::Triangle);
    s.pixels()
        .flat_map(|p| {
            let a = p.0[3] as f32 / 255.0;
            [(p.0[0], 14.0), (p.0[1], 11.0), (p.0[2], 20.0)].map(|(c, bg)| c as f32 * a + bg * (1.0 - a))
        })
        .collect()
}

fn open_icon(bytes: &[u8]) -> Option<RgbaImage> {
    Some(image::load_from_memory(bytes).ok()?.to_rgba8())
}

// ---------------------------------------------------------------------------
// O cartão
// ---------------------------------------------------------------------------

/// Um eco lido. O que não ficou claro está vazio e em `doubts`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    pub cost: Option<u8>,
    pub echo: Option<u32>,
    pub sonata: Option<u32>,
    pub main: Option<String>,
    pub level: u32,
    pub subs: Vec<(String, Option<f64>)>,
    pub doubts: Vec<Doubt>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    Echo,
    Sonata,
    Main,
    /// O principal foi lido, mas o valor dele não: o nível é o que o número de sorteios pede.
    Level,
    /// Uma linha de sorteio, a partir de 0.
    Sub(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub who: Option<u32>,
    pub level: Option<u32>,
    pub weapon: Option<u32>,
    pub weapon_level: Option<u32>,
    /// `None` = encaixe vazio no cartão.
    pub pieces: Vec<Option<Piece>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Não abre como imagem.
    Broken,
    /// Imagem de outra forma ou pequena demais para ler as letras.
    Size(u32, u32),
    /// Do tamanho certo, mas sem os ecos no lugar deles.
    NotCard,
}

/// Uma leitura em andamento: [`Reader::step`] lê um eco por vez, para a web não travar o quadro.
pub struct Reader {
    img: RgbaImage,
    pen: Pen,
    digits: Digits,
    /// Ícones já abertos: os cinco ecos costumam ser da mesma sonata.
    icons: HashMap<u32, Option<Vec<f32>>>,
    sonatas: Vec<(u32, Vec<f32>)>,
    card: Card,
}

/// O nome em inglês de cada atributo, como o cartão escreve. O fixo e o de porcentagem têm o mesmo nome:
/// quem os separa é o `%` do valor. O comprido quebra a linha, e basta a primeira.
const NAMES: [(&str, &str); 19] = [
    ("10002", "HP"),
    ("10007", "ATK"),
    ("10010", "DEF"),
    ("8%", "Crit. Rate"),
    ("9%", "Crit. DMG"),
    ("11%", "Energy Regen"),
    ("35%", "Healing Bonus"),
    ("17%", "Basic Attack DMG Bonus"),
    ("18%", "Heavy Attack DMG Bonus"),
    ("14%", "Resonance Skill DMG"),
    ("14%", "Resonance Skill DMG Bonus"),
    ("19%", "Resonance Liberation"),
    ("19%", "Resonance Liberation DMG"),
    ("22%", "Glacio DMG Bonus"),
    ("23%", "Fusion DMG Bonus"),
    ("24%", "Electro DMG Bonus"),
    ("25%", "Aero DMG Bonus"),
    ("26%", "Spectro DMG Bonus"),
    ("27%", "Havoc DMG Bonus"),
];

impl Reader {
    pub fn open(bytes: &[u8], book: &Book) -> Result<Reader, Refusal> {
        Reader::of(image::load_from_memory(bytes).map_err(|_| Refusal::Broken)?.to_rgba8(), book)
    }

    pub fn of(img: RgbaImage, book: &Book) -> Result<Reader, Refusal> {
        let (w, h) = img.dimensions();
        if w < 1200 || (w as f32 / h as f32 - W as f32 / H as f32).abs() > 0.02 {
            return Err(Refusal::Size(w, h));
        }
        let img = if (w, h) == (W, H) { img } else { imageops::resize(&img, W, H, FilterType::CatmullRom) };
        let sonatas = book.sonatas.iter().filter_map(|(id, b)| Some((*id, swatch(&open_icon(b)?, 32)))).collect();
        Ok(Reader { img, pen: Pen::new(book.font), digits: Digits::new(), icons: HashMap::new(), sonatas, card: Card::default() })
    }

    /// Lê o próximo eco. `Some` quando acabou.
    pub fn step(&mut self, book: &Book) -> Option<Result<Card, Refusal>> {
        let i = self.card.pieces.len();
        if i < PANEL.len() {
            let p = self.piece(book, PANEL[i]);
            self.card.pieces.push(p);
            return None;
        }
        // Quantas linhas o cartão tem de verdade: numa imagem qualquer do mesmo tamanho, nenhuma.
        let rows: usize = self.card.pieces.iter().flatten().map(|p| p.subs.iter().filter(|s| s.1.is_some()).count() + 2 * p.main.is_some() as usize).sum();
        if rows < 3 {
            return Some(Err(Refusal::NotCard));
        }
        self.owner(book);
        Some(Ok(std::mem::take(&mut self.card)))
    }

    /// O atributo de uma linha, entre os `keys` que cabem ali (sem o `%` dos que existem dos dois jeitos).
    fn stat(&mut self, ink: &Ink, allowed: &HashSet<&str>) -> Option<&'static str> {
        let mut best: HashMap<&'static str, f32> = HashMap::new();
        for (key, text) in NAMES {
            if allowed.contains(key) || allowed.contains(format!("{key}%").as_str()) {
                let s = text_like(&mut self.pen, ink, text);
                let e = best.entry(key).or_insert(f32::MIN);
                *e = e.max(s);
            }
        }
        clear(best.into_iter().map(|(k, s)| (s, k)), 0.4, 0.15)
    }

    fn piece(&mut self, book: &Book, x: i32) -> Option<Piece> {
        let es = &book.es;
        let right = x + 351;
        let mut p = Piece::default();
        // Principal, valor dele e o fixo: juntos dizem o custo e o nível.
        let name = Ink::read(&self.img, (x + 192, right), (724, 747), bright);
        let value = Ink::read(&self.img, (x + 192, right), (755, 784), bright);
        let fixed = Ink::read(&self.img, (x + 214, right), (844, 867), bright);
        if name.is_none() && value.is_none() && fixed.is_none() {
            return None;
        }
        let all: HashSet<&str> = es.costs.iter().flat_map(|c| c.stats.iter().map(|s| s.key.as_str())).collect();
        let key = name.and_then(|n| self.stat(&n, &all));
        let main = key.zip(value).zip(fixed).and_then(|((key, value), fixed)| {
            // O ícone do atributo fica antes do número, com uma folga maior que a dos algarismos. Depois do 1
            // ela também é grande: tenta mais de um corte.
            (4..=8).find_map(|gap| find_main(&self.digits, es, key, &value.pieces(gap, 0.3).pop()?, &fixed))
        });
        if let Some((cost, key, level)) = &main {
            (p.cost, p.main, p.level) = (Some(*cost), Some(key.clone()), *level);
        }
        // Sorteios.
        let keys: HashSet<&str> = es.subs.iter().map(|s| s.key.as_str()).collect();
        let mut rows = 0;
        for (n, y) in ROWS.into_iter().enumerate() {
            let Some(name) = Ink::read(&self.img, (x + 43, x + 278), (y - 7, y + 10), bright) else { continue };
            rows = n + 1;
            let value = Ink::read(&self.img, (x + 279, right), (y - 9, y + 10), bright);
            let Some(key) = self.stat(&name, &keys) else {
                p.doubts.push(Doubt::Sub(n));
                continue;
            };
            let hit = value.and_then(|v| self.digits.read(&v, &rolls(es, key)));
            match hit {
                // O jogo não repete sorteio no mesmo eco: repetido é leitura errada.
                Some((key, _)) if p.subs.iter().any(|s| s.0 == key) => p.doubts.push(Doubt::Sub(n)),
                Some((key, v)) => p.subs.push((key, Some(v))),
                None => p.doubts.push(Doubt::Sub(n)),
            }
        }
        if main.is_none() {
            p.level = if rows == 0 { 0 } else { es.sub_unlock.get(rows - 1).copied().unwrap_or(es.max_level) };
        }
        // Sonata e eco.
        let spot = imageops::crop_imm(&self.img, (x + 270 - 23) as u32, 687 - 23, 46, 46).to_image();
        let spot = swatch(&spot, 32);
        p.sonata = clear(self.sonatas.iter().map(|(id, s)| (correlation(&spot, s), *id)), 0.6, 0.05);
        let art = imageops::crop_imm(&self.img, x as u32, ART.0, ART.1, ART.2).to_image();
        p.echo = self.echo(book, &art, p.cost, p.sonata);
        if p.sonata.is_none() {
            p.doubts.push(Doubt::Sonata);
        }
        match p.echo.and_then(|id| book.echoes.iter().find(|e| e.id == id)) {
            Some(e) => p.cost = p.cost.or(Some(e.cost)),
            None => p.doubts.push(Doubt::Echo),
        }
        if main.is_none() {
            // O número não ficou claro, mas o nome e o custo do eco bastam para saber qual é o principal.
            let same = |s: &&EchoStat| key.is_some_and(|k| s.key.trim_end_matches('%') == k.trim_end_matches('%'));
            p.main = p.cost.and_then(|c| es.cost(c)).and_then(|c| c.stats.iter().find(same)).map(|s| s.key.clone());
            p.doubts.push(if p.main.is_some() { Doubt::Level } else { Doubt::Main });
        }
        Some(p)
    }

    /// O eco daquela arte, entre os do custo e da sonata lidos; sem os dois, entre todos.
    fn echo(&mut self, book: &Book, art: &RgbaImage, cost: Option<u8>, sonata: Option<u32>) -> Option<u32> {
        // O cartão corta a arte embaixo: põe de volta o quadrado inteiro, com a sobra neutra.
        let face = swatch(art, 32);
        let mut marks = Vec::new();
        for e in &book.echoes {
            if cost.is_some_and(|c| c != e.cost) || sonata.is_some_and(|s| !e.sonatas.contains(&s)) {
                continue;
            }
            let icon = self.icons.entry(e.id).or_insert_with(|| {
                let i = open_icon(&e.icon)?;
                let (w, h) = i.dimensions();
                Some(swatch(&imageops::crop_imm(&i, 0, 0, w, h * ART.2 / ART.1).to_image(), 32))
            });
            if let Some(i) = icon {
                marks.push((correlation(&face, i), e.id));
            }
        }
        clear(marks.into_iter(), 0.8, 0.05)
    }

    /// De quem é o cartão, a arma e os dois níveis.
    fn owner(&mut self, book: &Book) {
        // O selo dourado do nível vem logo depois do nome, e diz onde ele acaba.
        let gold = |x: &i32| (46..60).step_by(4).filter(|y| matches!(self.img.get_pixel(*x as u32, *y).0, [r, _, b, _] if r > 140 && r - b.min(r) > 50)).count() >= 3;
        let badge = (100..640).find(|x| gold(x));
        if let Some(name) = Ink::read(&self.img, (74, badge.map_or(640, |x| x - 4)), (28, 84), white) {
            self.card.who = self.named(&name, book.people.iter().map(|(id, n, _)| (*id, n.as_str())));
        }
        self.card.level = badge.and_then(|x| Ink::read(&self.img, (x + 4, x + 54), (43, 62), dark)).and_then(|i| self.after_lv(&i));
        let kind = self.card.who.and_then(|w| book.people.iter().find(|p| p.0 == w)).map(|p| p.2);
        if let Some(name) = Ink::read(&self.img, (1602, 1892), (452, 484), bright) {
            self.card.weapon = self.named(&name, book.weapons.iter().filter(|w| kind.is_none_or(|k| k == w.2)).map(|(id, n, _)| (*id, n.as_str())));
        }
        self.card.weapon_level = Ink::read(&self.img, (1645, 1708), (509, 536), white).and_then(|i| self.after_lv(&i));
    }

    fn named<'a>(&mut self, ink: &Ink, names: impl Iterator<Item = (u32, &'a str)>) -> Option<u32> {
        let marks: Vec<(f32, u32)> = names.map(|(id, n)| (text_like(&mut self.pen, ink, n), id)).collect();
        clear(marks.into_iter(), 0.5, 0.1)
    }

    /// O número de "LV.90": os algarismos do fim, se a largura da linha pede essa quantidade.
    fn after_lv(&self, ink: &Ink) -> Option<u32> {
        [0.3, 0.4, 0.5, 0.6].into_iter().find_map(|faint| {
            let all: Vec<Option<char>> = ink.pieces(1, faint).iter().map(|p| self.digits.of(p)).collect();
            let from = all.iter().rposition(|c| c.is_none_or(|c| !c.is_ascii_digit()))? + 1;
            if all.len() - from != if ink.aspect() > 2.45 { 2 } else { 1 } {
                return None;
            }
            let n: u32 = all[from..].iter().copied().collect::<Option<String>>()?.parse().ok()?;
            (1..=90).contains(&n).then_some(n)
        })
    }
}

/// O custo, o principal e o nível em que os dois números do cartão batem com a tabela do jogo.
fn find_main(digits: &Digits, es: &EchoSystem, key: &str, value: &Ink, fixed: &Ink) -> Option<(u8, String, u32)> {
    let levels = 0..=es.max_level;
    let fixes: Vec<(String, (u8, u32))> = es.costs.iter().flat_map(|c| levels.clone().map(|l| (written(es.value(&c.fixed, l), c.fixed.pct), (c.cost, l)))).collect();
    let mut hits = Vec::new();
    for c in &es.costs {
        // Com o nível achado pelo principal, o fixo do mesmo custo tem de dizer o mesmo.
        for s in c.stats.iter().filter(|s| s.key.trim_end_matches('%') == key.trim_end_matches('%')) {
            let mains: Vec<(String, u32)> = levels.clone().map(|l| (written(es.value(s, l), s.pct), l)).collect();
            let Some(l) = digits.read(value, &mains) else { continue };
            if digits.read(fixed, &fixes) == Some((c.cost, l)) {
                hits.push((c.cost, s.key.clone(), l));
            }
        }
    }
    if hits.len() == 1 { hits.pop() } else { None }
}

/// Os sorteios possíveis de um atributo, como o cartão os escreve.
fn rolls(es: &EchoSystem, key: &str) -> Vec<(String, (String, f64))> {
    let both = [key.to_owned(), format!("{key}%")];
    es.subs.iter().filter(|s| both.contains(&s.key)).flat_map(|s| s.rolls.iter().map(|r| (written(*r, s.pct), (s.key.clone(), *r)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tethys_sync::model::CostStats;

    /// Principal e fixo guardam o valor do nível 0; o do 25 é cinco vezes maior.
    fn system() -> EchoSystem {
        let s = |key: &str, top: f64, rolls: &[f64]| EchoStat { key: key.into(), pct: key.ends_with('%'), element_id: None, base: top / 5.0, rolls: rolls.to_vec() };
        let cost = |cost, stats, fixed| CostStats { cost, stats, fixed };
        EchoSystem {
            total_cost: 12,
            max_level: 25,
            sub_unlock: vec![5, 10, 15, 20, 25],
            growth: (0..=25).map(|l| 1.0 + l as f64 * 0.16).collect(),
            costs: vec![
                cost(4, vec![s("8%", 22.0, &[]), s("10007%", 33.0, &[])], s("10007", 150.0, &[])),
                cost(3, vec![s("23%", 30.0, &[]), s("24%", 30.0, &[]), s("10007%", 30.0, &[])], s("10007", 100.0, &[])),
                cost(1, vec![s("10007%", 18.0, &[]), s("10002%", 22.8, &[])], s("10002", 2280.0, &[])),
            ],
            subs: vec![
                s("8%", 0.0, &[6.3, 6.9, 7.5, 8.1, 8.7, 9.3, 9.9, 10.5]),
                s("9%", 0.0, &[12.6, 13.8, 15.0, 16.2, 17.4, 18.6, 19.8, 21.0]),
                s("11%", 0.0, &[6.8, 7.6, 8.4, 9.2, 10.0, 10.8, 11.6, 12.4]),
                s("19%", 0.0, &[6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6]),
                s("10002", 0.0, &[320.0, 360.0, 390.0, 430.0, 470.0, 510.0, 540.0, 580.0]),
                s("10007", 0.0, &[30.0, 40.0, 50.0, 60.0]),
                s("10007%", 0.0, &[6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6]),
            ],
            rolls_source: String::new(),
        }
    }

    /// Um desenho qualquer, diferente para cada `n`.
    fn art(n: u32) -> RgbaImage {
        RgbaImage::from_fn(64, 64, |x, y| image::Rgba([(x * n * 3 % 256) as u8, ((x + y) * n % 256) as u8, (y * (n + 2) * 2 % 256) as u8, 255]))
    }
    fn file(img: &RgbaImage) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).expect("png");
        out.into_inner()
    }

    fn book() -> Book {
        let echo = |id, cost, sonatas: &[u32]| EchoRef { id, cost, sonatas: sonatas.to_vec(), icon: file(&art(id)) };
        Book {
            es: system(),
            echoes: vec![echo(1, 4, &[7]), echo(2, 3, &[7]), echo(3, 1, &[7, 8]), echo(4, 1, &[8])],
            sonatas: vec![(7, file(&art(11))), (8, file(&art(23)))],
            people: vec![(50, "Lupa".into(), 1), (51, "Yao".into(), 2), (52, "Lumi".into(), 1)],
            weapons: vec![(60, "Wildfire Mark".into(), 1), (61, "Verdant Summit".into(), 1), (62, "Wildfire".into(), 2)],
            font: crate::theme::INTER,
        }
    }

    /// Desenha um cartão nas mesmas posições do bot.
    struct Print {
        img: RgbaImage,
        pen: Pen,
        digits: Digits,
    }
    impl Print {
        fn stamp(&mut self, ink: &Ink, h: usize, x: i32, right: bool, top: i32) {
            let w = (ink.w * h).div_ceil(ink.h);
            let a = ink.resize(w, h);
            let x = if right { x - w as i32 } else { x };
            for (i, v) in a.iter().enumerate() {
                let c = 16 + (v * 180.0) as u8;
                self.img.put_pixel((x + (i % w) as i32) as u32, (top + (i / w) as i32) as u32, image::Rgba([c, c, c, 255]));
            }
        }
        fn text(&mut self, t: &str, scale: f32, x: i32, right: bool, top: i32) {
            let ink = self.pen.write(t).expect("texto").clone();
            self.stamp(&ink, (ink.h as f32 * scale).round() as usize, x, right, top);
        }
        fn number(&mut self, t: &str, h: usize, x: i32, top: i32) {
            let ink = self.digits.write(t).expect("número");
            self.stamp(&ink, h, x, true, top);
        }
        fn echo(&mut self, i: usize, id: u32, set: u32, main: [&str; 3], subs: &[(&str, &str)]) {
            let x = PANEL[i];
            let a = imageops::resize(&art(id), ART.1, ART.1, FilterType::Triangle);
            imageops::replace(&mut self.img, &imageops::crop_imm(&a, 0, 0, ART.1, ART.2).to_image(), x as i64, ART.0 as i64);
            imageops::replace(&mut self.img, &imageops::resize(&art(set), 46, 46, FilterType::Triangle), (x + 247) as i64, 664);
            self.text(main[0], 0.45, x + 348, true, 729);
            self.number(main[1], 20, x + 348, 759);
            self.number(main[2], 14, x + 348, 848);
            for (y, (name, value)) in ROWS.iter().zip(subs) {
                self.text(name, 0.5, x + 44, false, y - 6);
                self.number(value, 14, x + 348, y - 7);
            }
        }
    }

    fn read(img: RgbaImage, book: &Book) -> Result<Card, Refusal> {
        let mut r = Reader::of(img, book)?;
        loop {
            if let Some(out) = r.step(book) {
                return out;
            }
        }
    }

    fn print() -> Print {
        Print { img: RgbaImage::from_pixel(W, H, image::Rgba([16, 16, 16, 255])), pen: Pen::new(crate::theme::INTER), digits: Digits::new() }
    }

    #[test]
    fn le_o_cartao_desenhado_nas_mesmas_posicoes() {
        let mut p = print();
        p.echo(0, 1, 11, ["Crit. Rate", "22%", "150"], &[("HP", "430"), ("Crit. DMG", "17.4%"), ("Resonance Liberation", "9.4%"), ("Crit. Rate", "7.5%"), ("ATK", "40")]);
        p.echo(1, 2, 11, ["Fusion DMG Bonus", "30%", "100"], &[("ATK", "7.1%"), ("Energy Regen", "10%")]);
        // Nível 10: 18% ÷ 5 × 2,6 e 2280 ÷ 5 × 2,6.
        p.echo(2, 4, 23, ["ATK", "9.4%", "1186"], &[("Crit. Rate", "8.7%"), ("HP", "390")]);
        p.text("Wildfire Mark", 0.5, 1608, false, 460);
        let c = read(p.img, &book()).expect("cartão");
        assert_eq!(c.weapon, Some(60));
        let e: Vec<_> = c.pieces.iter().flatten().map(|p| (p.echo, p.sonata, p.cost, p.main.as_deref(), p.level, p.doubts.len())).collect();
        assert_eq!(e, [(Some(1), Some(7), Some(4), Some("8%"), 25, 0), (Some(2), Some(7), Some(3), Some("23%"), 25, 0), (Some(4), Some(8), Some(1), Some("10007%"), 10, 0)]);
        let subs = |i: usize| c.pieces[i].as_ref().map(|p| p.subs.iter().map(|(k, v)| (k.as_str(), v.unwrap_or(0.0))).collect::<Vec<_>>()).unwrap_or_default();
        assert_eq!(subs(0), [("10002", 430.0), ("9%", 17.4), ("19%", 9.4), ("8%", 7.5), ("10007", 40.0)]);
        assert_eq!(subs(1), [("10007%", 7.1), ("11%", 10.0)]);
        assert!(c.pieces[3].is_none() && c.pieces[4].is_none());
    }

    #[test]
    fn o_que_nao_bate_com_o_jogo_fica_em_duvida() {
        let mut p = print();
        // 7,3% não é sorteio de Taxa crít., e "Tune" não é atributo de eco.
        p.echo(0, 1, 11, ["Crit. Rate", "22%", "150"], &[("Crit. Rate", "7.3%"), ("Tune", "8.7%"), ("HP", "430"), ("HP", "390")]);
        let c = read(p.img, &book()).expect("cartão");
        let e = c.pieces[0].as_ref().expect("eco");
        assert_eq!(e.subs, [("10002".to_owned(), Some(430.0))]);
        assert_eq!(e.doubts, [Doubt::Sub(0), Doubt::Sub(1), Doubt::Sub(3)]);
    }

    #[test]
    fn imagem_que_nao_e_o_cartao_e_recusada() {
        let b = book();
        assert_eq!(read(print().img, &b), Err(Refusal::NotCard));
        assert_eq!(read(RgbaImage::new(1920, 600), &b), Err(Refusal::Size(1920, 600)));
        assert_eq!(read(RgbaImage::new(640, 360), &b), Err(Refusal::Size(640, 360)));
        assert!(matches!(Reader::open(b"nada", &b), Err(Refusal::Broken)));
    }

    #[test]
    fn valor_escrito_como_no_cartao() {
        assert_eq!([written(30.0, true), written(8.6, true), written(2280.0, false), written(100.0, false)], ["30%", "8.6%", "2280", "100"]);
    }
}
