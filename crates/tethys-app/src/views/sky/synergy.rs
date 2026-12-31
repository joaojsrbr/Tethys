//! Grafo de sinergia do Céu: o arranjo de forças (quem aparece junto nos guias), as constelações
//! (facções, regiões e casas, com as figuras e os emblemas) e a árvore que traça cada uma.

use super::*;
use crate::regions::{self, sky_groups};

/// Grafo de sinergia: posições (0–1) do arranjo de forças e as ligações com peso.
pub struct Synergy {
    pub(super) pos: HashMap<u32, Pos2>,
    /// (a, b, guias em que aparecem juntos, somando os guias de a e de b)
    pub(super) edges: Vec<(u32, u32, u32)>,
    pub(super) max_w: u32,
    /// Aglomerado de cada Resonator no arranjo (a facção, ou ele sozinho).
    pub(super) comm: HashMap<u32, usize>,
    /// Constelações = facções do jogo com 2+ estrelas: (estrela-guia = a mais votada, membros,
    /// nome da facção).
    pub(super) groups: Vec<(u32, Vec<u32>, String)>,
    /// "região" ou "casa" (mesma ordem de `groups`): de onde veio a constelação.
    pub(super) kinds: Vec<&'static str>,
    /// Casa (Afiliação) de cada Resonator, quando conhecida.
    pub(super) house: HashMap<u32, String>,
    /// Por qual caminho do dado a estrela entrou na constelação (ver `regions::sky_groups`).
    pub(super) why: HashMap<u32, &'static str>,
    /// Traçado de cada constelação (mesma ordem de `groups`): árvore geradora máxima na
    /// associação, (a, b, força 0–1; 0 = sem laço, ligado pelo vizinho mais perto).
    pub(super) bones: Vec<Vec<(u32, u32, f32)>>,
    /// Centralidade (PageRank no grafo normalizado), 0–1 relativa à maior.
    pub(super) rank: HashMap<u32, f32>,
    /// Posição no ranking de centralidade (1 = mais central).
    pub(super) place: HashMap<u32, usize>,
    /// Figura de cada constelação (mesma ordem de `groups`), quando a região tem emblema oficial.
    pub(super) figures: Vec<Option<Figure>>,
    /// Pontes entre constelações (índices em `groups`, força 0–1): soma da associação dos guias
    /// entre membros de uma e da outra, relativa à maior ponte.
    pub(super) bridges: Vec<(usize, usize, f32)>,
    /// Temporada: constelação do Resonator mais recente (maior `source_order`) que está numa
    /// constelação, e quem é ele. O fundo do céu ganha a cor dela.
    pub(super) season: Option<(usize, u32)>,
    /// Altura (0–1) de cada Resonator no céu inclinado: guias com time (ou raridade, sem guias).
    /// A constelação inteira fica na média dos membros.
    pub(super) height: HashMap<u32, f32>,
    /// A altura veio dos guias (`false` = raridade, sem guias na biblioteca).
    pub(super) by_guides: bool,
}

/// Constelação desenhada no emblema oficial da região (Encore, `IconForceLogo`): as estrelas
/// ficam em pontos do contorno da silhueta e o emblema aparece fraco por trás, como as figuras de
/// uma carta celeste. Sem emblema no dado, a constelação fica no arranjo de sempre.
pub struct Figure {
    /// Asset do emblema (branco com transparência).
    pub(super) logo: String,
    /// Onde cada estrela fica no emblema (0–1, y para baixo).
    pub(super) at: HashMap<u32, Pos2>,
}

/// Emblemas que vêm com o app: (nome da constelação, PNG branco com transparência, quadrado).
/// Imagens fornecidas pelo usuário. Valem para constelações sem emblema no dado sincronizado e
/// ganham do emblema sincronizado quando a fonte erra (a Encore dá o `T_Logo_18` genérico para
/// Nova Federação, Roya e Lahai-Roi). O `Figure.logo` delas é `BUNDLED_PREFIX` + nome.
const BUNDLED: &[(&str, &[u8])] = &[
    ("Fractiverso", include_bytes!("../../../assets/emblems/fractiverso.png")),
    ("Colaboração", include_bytes!("../../../assets/emblems/colaboracao.png")),
    ("Mengzhou", include_bytes!("../../../assets/emblems/mengzhou.png")),
    ("Nova Federação", include_bytes!("../../../assets/emblems/nova-federacao.png")),
];
pub(super) const BUNDLED_PREFIX: &str = "app:";

pub(super) fn bundled(name: &str) -> Option<&'static [u8]> {
    BUNDLED.iter().find(|b| b.0.to_lowercase() == name.to_lowercase()).map(|b| b.1)
}

/// Textura do emblema de uma figura: do banco (asset do sync) ou embutido no app (decodificado
/// uma vez e guardado no contexto).
pub(super) fn figure_texture(ctx: &egui::Context, store: &Store, logo: &str) -> Option<egui::TextureId> {
    let Some(name) = logo.strip_prefix(BUNDLED_PREFIX) else {
        return crate::assets::texture(ctx, &store.asset_uri(logo), Vec2::splat(256.0), crate::assets::Fit::Contain).map(|t| t.id);
    };
    let id = egui::Id::unique(("sky_bundled_emblem", name));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t.id());
    }
    let img = image::load_from_memory(bundled(name)?).ok()?.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img);
    let t = ctx.load_texture(format!("sky_emblem_{name}"), color, egui::TextureOptions::LINEAR);
    let tid = t.id();
    ctx.data_mut(|d| d.insert_temp(id, t));
    Some(tid)
}

/// Constelação para as outras telas agruparem: nome, emblema (quando há) e membros (o guia
/// primeiro).
pub struct Constellation {
    pub name: String,
    pub logo: Option<String>,
    pub members: Vec<u32>,
}

/// As constelações do Céu (regiões e casas), na ordem do Céu (maiores primeiro). Montadas uma vez
/// por biblioteca e guardadas no contexto.
pub fn constellations(ctx: &egui::Context, store: &Store, lib: &Arc<Library>) -> Arc<Vec<Constellation>> {
    let key = Arc::as_ptr(lib) as usize;
    let id = egui::Id::unique("sky_constellations");
    if let Some((k, v)) = ctx.data(|d| d.get_temp::<(usize, Arc<Vec<Constellation>>)>(id)) {
        if k == key {
            return v;
        }
    }
    let g = build_synergy(store, lib);
    // O emblema sai direto da região (ou do que vem no app), sem depender da figura do Céu: na
    // web os bytes do emblema não estão à mão para montar a figura, mas a textura carrega.
    let logo_of = |kind: &str, name: &str| {
        let key = name.to_lowercase();
        let synced = || lib.regions.iter().filter(|_| kind == "região").find(|r| r.name.values().any(|v| v.to_lowercase() == key)).and_then(|r| r.logo.clone());
        bundled(name).map(|_| format!("{BUNDLED_PREFIX}{name}")).or_else(synced)
    };
    let v: Arc<Vec<Constellation>> = Arc::new(
        g.groups
            .iter()
            .zip(&g.kinds)
            .map(|((_, m, name), kind)| Constellation { name: name.clone(), logo: logo_of(kind, name), members: m.clone() })
            .collect(),
    );
    ctx.data_mut(|d| d.insert_temp(id, (key, v.clone())));
    v
}

/// Textura de um emblema de constelação (do sync ou embutido no app).
pub fn emblem_texture(ctx: &egui::Context, store: &Store, logo: &str) -> Option<egui::TextureId> {
    figure_texture(ctx, store, logo)
}

/// Folga extra (unidades do arranjo, antes de normalizar) entre a constelação do centro e as
/// outras.
const CENTER_GAP: f32 = 0.1;

/// Na órbita, duas constelações ficam a pelo menos essa fração da soma dos raios: abaixo de 1,
/// as bordas podem se tocar de leve, sem uma cobrir a outra.
pub(super) const DISK_TOUCH: f32 = 0.9;

/// Pontes mais fracas que isso (relativas à maior) não aparecem: viraria uma teia.
pub(super) const BRIDGE_MIN: f32 = 0.2;

/// Quanto o desenho de um emblema ocupa além do raio das suas estrelas, no empacotamento.
const FIG_ROOM: f32 = 1.3;

/// Menor constelação com figura. Com poucas estrelas o contorno não se lê sozinho, mas o emblema
/// ao fundo (encaixado nelas) mostra a forma; duas estrelas já fixam posição, escala e giro.
const FIGURE_MIN: usize = 2;

/// Pinta o emblema de uma figura onde as estrelas estão agora. `at` = (ponto no emblema 0–1,
/// posição na tela) de cada estrela visível. A transformação é a semelhança (translação, escala
/// e rotação) que melhor leva os pontos do emblema às estrelas (Procrustes, mínimos quadrados):
/// o desenho acompanha a órbita, o giro do céu e o zoom sem se deformar.
#[derive(Clone, Copy)]
pub(super) struct Fit {
    /// Centro dos pontos no emblema (0–1) e na tela.
    bc: Vec2,
    qc: Vec2,
    /// Escala × (cos, sen) do giro: um lado do emblema mede `|(cs, sn)|` pontos na tela.
    cs: f32,
    sn: f32,
}

impl Fit {
    pub(super) fn map(&self, u: Vec2) -> Pos2 {
        let d = u - self.bc;
        (self.qc + vec2(self.cs * d.x - self.sn * d.y, self.sn * d.x + self.cs * d.y)).to_pos2()
    }
    pub(super) fn side(&self) -> f32 {
        self.cs.hypot(self.sn)
    }
    /// Giro do emblema na tela (rad).
    pub(super) fn angle(&self) -> f32 {
        self.sn.atan2(self.cs)
    }
}

/// Semelhança que leva os pontos do emblema às estrelas (ver `paint_figure`).
pub(super) fn figure_fit(at: &[(Pos2, Pos2)]) -> Option<Fit> {
    if at.len() < 2 {
        return None;
    }
    let k = at.len() as f32;
    let bc = at.iter().fold(Vec2::ZERO, |s, (b, _)| s + b.to_vec2()) / k;
    let qc = at.iter().fold(Vec2::ZERO, |s, (_, q)| s + q.to_vec2()) / k;
    let (mut dot, mut cross, mut norm) = (0.0, 0.0, 0.0);
    for (b, q) in at {
        let (b, q) = (b.to_vec2() - bc, q.to_vec2() - qc);
        dot += b.x * q.x + b.y * q.y;
        cross += b.x * q.y - b.y * q.x;
        norm += b.length_sq();
    }
    if norm < 1e-6 {
        return None;
    }
    let fit = Fit { bc, qc, cs: dot / norm, sn: cross / norm };
    (fit.side() >= 8.0).then_some(fit)
}

/// Pinta o emblema no encaixe `fit`. `sweep` < 1 desenha só a fatia de um giro de ponteiro (a
/// partir do alto, no sentido horário) com a borda de tinta acesa: o emblema "se desenha".
pub(super) fn paint_figure(ctx: &egui::Context, p: &egui::Painter, logo: &str, tex: Option<egui::TextureId>, fit: Fit, tint: Color32, sweep: f32) {
    if tint.a() == 0 || sweep <= 0.0 {
        return;
    }
    // Sempre a mesma resolução (o emblema tem 256 px): sem troca de faixa no meio do zoom. E entra
    // com um esmaecimento curto quando a textura fica pronta, em vez de surgir de repente.
    let fade = ctx.animate_bool_with_time(egui::Id::unique(("figura", logo)), tex.is_some(), 0.4);
    let Some(tex) = tex else { return };
    let tint = tint.gamma_multiply(fade);
    let mut mesh = egui::Mesh::with_texture(tex);
    let vert = |u: Vec2| egui::epaint::Vertex { pos: fit.map(u), uv: u.to_pos2(), color: tint };
    if sweep >= 1.0 {
        for u in [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)] {
            mesh.vertices.push(vert(u));
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        p.add(egui::Shape::mesh(mesh));
        return;
    }
    // Leque a partir do meio: cada raio vai até a borda do quadrado (os cantos entram inteiros).
    let to_edge = |a: f32| -> Vec2 {
        let d = vec2(a.sin(), -a.cos());
        let t = 0.5 / d.x.abs().max(d.y.abs()).max(1e-4);
        vec2(0.5, 0.5) + d * t
    };
    let steps = 72;
    let end = sweep * TAU;
    mesh.vertices.push(vert(vec2(0.5, 0.5)));
    for k in 0..=steps {
        mesh.vertices.push(vert(to_edge(end * k as f32 / steps as f32)));
    }
    for k in 0..steps as u32 {
        mesh.indices.extend([0, k + 1, k + 2]);
    }
    p.add(egui::Shape::mesh(mesh));
    // Borda de tinta: o raio que avança, aceso e esmaecendo para fora.
    let (c, e) = (fit.map(vec2(0.5, 0.5)), fit.map(to_edge(end)));
    let ink = Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 255);
    p.line_segment([c, e], Stroke::new(3.0, with_alpha(ink, 0.12)));
    p.line_segment([c, e], Stroke::new(1.0, with_alpha(ink, 0.55)));
    p.circle_filled(e, 2.2, with_alpha(ink, 0.8));
}

/// Raio do arco do nome em volta de `c`: o de base, ou o que passa por fora dos retratos no caminho (a
/// até ~50° de `up`, o alto do emblema). Quem está mais de lado conta menos: girando, o arco não salta.
fn arc_radius(c: Pos2, base: f32, up: f32, clear: &[(Pos2, f32)]) -> f32 {
    clear.iter().fold(base, |r, (q, pr)| {
        let d = *q - c;
        let off = (d.angle() - up).sin().atan2((d.angle() - up).cos()).abs();
        let k = smooth((0.95 - off) / 0.25);
        r.max(base + (d.length() + pr + 14.0 - base).max(0.0) * k)
    })
}

/// Nome da região em arco por cima da figura, letra a letra e espaçado, como nas cartas celestes
/// antigas. Gira junto com o emblema e fica sempre de pé (lê da esquerda para a direita).
/// Devolve as caixas das letras: os rótulos das estrelas desviam delas. `clear` = lugar e raio dos
/// retratos: o arco sobe o que for preciso para passar por cima dos que estão no caminho dele.
pub(super) fn paint_arc_name(p: &egui::Painter, fit: Fit, name: &str, col: Color32, clear: &[(Pos2, f32)]) -> Vec<Rect> {
    let mut boxes = vec![];
    let side = fit.side();
    if side < 70.0 || col.a() == 0 {
        return boxes;
    }
    let c = fit.map(vec2(0.5, 0.5));
    let r = arc_radius(c, side * 0.56 + 8.0, fit.angle() - FRAC_PI_2, clear);
    let font = FontId::new((side * 0.055).clamp(9.0, 13.0), theme::strong());
    let glyphs: Vec<std::sync::Arc<egui::Galley>> = name.to_uppercase().chars().map(|ch| p.layout_no_wrap(ch.to_string(), font.clone(), col)).collect();
    let track = font.size * 0.45;
    let total: f32 = glyphs.iter().map(|g| g.size().x + track).sum::<f32>() - track;
    if total > r * PI * 0.9 {
        return boxes;
    }
    // Topo do emblema na tela: segue o giro, mas o texto vira se ficaria de cabeça para baixo.
    let up = fit.angle() - FRAC_PI_2;
    let flip = up.sin() > 0.35;
    let mid = if flip { up + PI } else { up };
    let dir = if flip { -1.0 } else { 1.0 };
    let mut a = mid - dir * total / 2.0 / r;
    for g in glyphs {
        let w = g.size().x;
        let at = a + dir * w / 2.0 / r;
        let pos = c + vec2(at.cos(), at.sin()) * r;
        let rot = at + dir * FRAC_PI_2;
        let off = vec2(-w / 2.0, -g.size().y / 2.0);
        let (s, co) = rot.sin_cos();
        let corner = pos + vec2(off.x * co - off.y * s, off.x * s + off.y * co);
        boxes.push(Rect::from_center_size(pos, Vec2::splat(g.size().x.max(g.size().y))).expand(2.0));
        p.add(egui::epaint::TextShape::new(corner, g, col).with_angle(rot));
        a += dir * (w + track) / r;
    }
    boxes
}

/// `n` pontos do contorno da silhueta de um emblema (alfa), bem espalhados, e o centro de massa
/// do desenho, tudo em 0–1. Os traços finos são engrossados 1 px antes, para o contorno seguir a
/// forma e não cada fio do desenho. A escolha é a do mais distante (começa no ponto mais alto e
/// cada próximo é o mais longe dos já escolhidos): pega as pontas primeiro e é determinística.
fn emblem_points(bytes: &[u8], n: usize) -> Option<(Vec<Pos2>, Pos2)> {
    const S: usize = 96;
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let small = image::imageops::resize(&img, S as u32, S as u32, image::imageops::FilterType::Triangle);
    let solid: Vec<bool> = small.pixels().map(|p| p[3] > 110).collect();
    let at = |m: &[bool], x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < S && (y as usize) < S && m[y as usize * S + x as usize];
    let mut fat = vec![false; S * S];
    for y in 0..S as i32 {
        for x in 0..S as i32 {
            fat[y as usize * S + x as usize] = (-1..=1).any(|dy| (-1..=1).any(|dx| at(&solid, x + dx, y + dy)));
        }
    }
    let (mut edge, mut sum, mut cnt) = (vec![], Vec2::ZERO, 0.0);
    for y in 0..S as i32 {
        for x in 0..S as i32 {
            if !at(&fat, x, y) {
                continue;
            }
            let q = vec2(x as f32 + 0.5, y as f32 + 0.5) / S as f32;
            sum += q;
            cnt += 1.0;
            if !at(&fat, x - 1, y) || !at(&fat, x + 1, y) || !at(&fat, x, y - 1) || !at(&fat, x, y + 1) {
                edge.push(q.to_pos2());
            }
        }
    }
    if edge.len() < n * 3 {
        return None;
    }
    let mut dist = vec![f32::INFINITY; edge.len()];
    let mut next = 0; // `edge` está em ordem de linha: o primeiro é o mais alto.
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let q = edge[next];
        out.push(q);
        for (d, e) in dist.iter_mut().zip(&edge) {
            *d = d.min(e.distance_sq(q));
        }
        next = (0..edge.len()).max_by(|a, b| dist[*a].total_cmp(&dist[*b])).unwrap_or(0);
    }
    Some((out, (sum / cnt).to_pos2()))
}

impl Synergy {
    pub(super) fn neighbors(&self, id: u32) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> = self.edges.iter().filter_map(|(a, b, w)| if *a == id { Some((*b, *w)) } else if *b == id { Some((*a, *w)) } else { None }).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }

    /// Rota de sinergia mais forte entre duas estrelas (Dijkstra, custo = 1 / peso).
    pub(super) fn route(&self, from: u32, to: u32) -> Option<Vec<u32>> {
        let mut ids: Vec<u32> = self.pos.keys().copied().collect();
        ids.sort_unstable();
        let ix: HashMap<u32, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let n = ids.len();
        let mut adj: Vec<Vec<(usize, f32)>> = vec![vec![]; n];
        for (a, b, w) in &self.edges {
            let (Some(&i), Some(&j)) = (ix.get(a), ix.get(b)) else { continue };
            let c = 1.0 / *w as f32;
            adj[i].push((j, c));
            adj[j].push((i, c));
        }
        let (s, t) = (*ix.get(&from)?, *ix.get(&to)?);
        let mut dist = vec![f32::INFINITY; n];
        let mut prev = vec![usize::MAX; n];
        let mut done = vec![false; n];
        dist[s] = 0.0;
        for _ in 0..n {
            let u = (0..n).filter(|i| !done[*i]).min_by(|a, b| dist[*a].total_cmp(&dist[*b]))?;
            if dist[u].is_infinite() {
                break;
            }
            done[u] = true;
            if u == t {
                break;
            }
            for &(v, c) in &adj[u] {
                if dist[u] + c < dist[v] {
                    dist[v] = dist[u] + c;
                    prev[v] = u;
                }
            }
        }
        if dist[t].is_infinite() {
            return None;
        }
        let mut path = vec![ids[t]];
        let mut cur = t;
        while cur != s {
            cur = prev[cur];
            path.push(ids[cur]);
        }
        path.reverse();
        Some(path)
    }

    pub(super) fn weight(&self, a: u32, b: u32) -> u32 {
        self.edges.iter().find(|(x, y, _)| (*x == a && *y == b) || (*x == b && *y == a)).map_or(0, |e| e.2)
    }
}


/// Monta o grafo de sinergia (equipes dos guias), as constelações (facções do jogo) e o arranjo
/// em dois níveis (determinístico). ~60 nós: roda uma vez e fica guardado.
pub(super) fn build_synergy(store: &Store, lib: &Library) -> Synergy {
    let mut w: HashMap<(u32, u32), u32> = HashMap::new();
    for r in &lib.resonators {
        let Some(d) = store.detail(r.id) else { continue };
        let Some(t) = &d.team else { continue };
        for (id, n) in &t.presence {
            if *id != r.id && lib.resonator(*id).is_some() {
                *w.entry((r.id.min(*id), r.id.max(*id))).or_default() += n;
            }
        }
    }
    let mut edges: Vec<(u32, u32, u32)> = w.into_iter().map(|((a, b), n)| (a, b, n)).collect();
    edges.sort_unstable();
    let max_w = edges.iter().map(|e| e.2).max().unwrap_or(1).max(1);
    let mut degree: HashMap<u32, u32> = HashMap::new();
    for (a, b, n) in &edges {
        *degree.entry(*a).or_default() += n;
        *degree.entry(*b).or_default() += n;
    }

    let mut ids: Vec<u32> = lib.resonators.iter().map(|r| r.id).collect();
    ids.sort_unstable();
    let n = ids.len().max(1);
    let index: HashMap<u32, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();

    // 1) Associação normalizada (cosseno): s = w / √(Wa·Wb). A contagem crua favorece quem entra
    // em tudo (suportes populares puxariam o céu inteiro); o cosseno mede o quanto o par é
    // específico um do outro.
    let strength = |id: u32| *degree.get(&id).unwrap_or(&1) as f32;
    let assoc: Vec<(usize, usize, f32)> = edges.iter().filter_map(|(a, b, w)| Some((*index.get(a)?, *index.get(b)?, *w as f32 / (strength(*a) * strength(*b)).sqrt()))).collect();
    let max_s = assoc.iter().map(|e| e.2).fold(0.0, f32::max).max(1e-6);
    let mut adj: Vec<Vec<(usize, f32)>> = vec![vec![]; n];
    for &(a, b, s) in &assoc {
        adj[a].push((b, s / max_s));
        adj[b].push((a, s / max_s));
    }
    let k_of: Vec<f32> = adj.iter().map(|v| v.iter().map(|e| e.1).sum()).collect();

    // 2) Centralidade: PageRank ponderado (amortecimento 0,85) no grafo normalizado.
    let mut pr = vec![1.0 / n as f32; n];
    for _ in 0..60 {
        let mut next = vec![0.15 / n as f32; n];
        for i in 0..n {
            if k_of[i] <= 0.0 {
                for v in next.iter_mut() {
                    *v += 0.85 * pr[i] / n as f32;
                }
                continue;
            }
            for &(j, w) in &adj[i] {
                next[j] += 0.85 * pr[i] * w / k_of[i];
            }
        }
        pr = next;
    }
    let max_pr = pr.iter().copied().fold(0.0, f32::max).max(1e-9);
    let rank: HashMap<u32, f32> = ids.iter().zip(&pr).map(|(id, v)| (*id, v / max_pr)).collect();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|a, b| pr[*b].total_cmp(&pr[*a]).then(a.cmp(b)));
    let place: HashMap<u32, usize> = order.iter().enumerate().map(|(k, i)| (ids[*i], k + 1)).collect();
    // 3) Constelações = facções do jogo: a "Afiliação" do perfil oficial de cada Resonator
    // (Jinzhou, Costa Negra, Septimont, Trupe dos Tolos, Família Montelli, Academia Tochestrela,
    // Fractiverso...). Facção com 2+ membros vira constelação; quem está sozinho na sua (ou tem
    // afiliação desconhecida) fica como estrela solta. A estrela que brilha (✦) é a mais votada
    // da facção (curtidas do guia mais curtido; empate: guias, depois centralidade).
    let votes: Vec<(u32, u32)> = ids.iter().map(|id| store.detail(*id).and_then(|d| d.team.as_ref().map(|t| (t.likes, t.guides))).unwrap_or((0, 0))).collect();
    let lore = regions::lore(store, lib, &ids, &index);
    let house: HashMap<u32, String> = ids.iter().zip(&lore).filter_map(|(id, l)| Some((*id, l.house.as_ref()?.1.clone()))).collect();
    let (found, why_of) = sky_groups(&lore);
    let why: HashMap<u32, &'static str> = ids.iter().zip(&why_of).filter_map(|(id, w)| Some((*id, (*w)?))).collect();
    // Aglomerados do arranjo: as constelações (maiores primeiro) e depois cada estrela solta.
    type Named = Option<(String, &'static str)>;
    let mut clusters: Vec<(Named, Vec<usize>)> = found.into_iter().map(|(name, kind, m)| (Some((name, kind)), m)).collect();
    clusters.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    let in_cl: std::collections::HashSet<usize> = clusters.iter().flat_map(|c| c.1.iter().copied()).collect();
    clusters.extend((0..n).filter(|i| !in_cl.contains(i)).map(|i| (None, vec![i])));
    let mut comm_of: HashMap<u32, usize> = HashMap::new();
    let mut groups: Vec<(u32, Vec<u32>, String)> = vec![];
    let mut kinds: Vec<&'static str> = vec![];
    for (c, (name, members)) in clusters.iter_mut().enumerate() {
        // A mais votada da região fica no centro (é em volta dela que as outras orbitam).
        members.sort_by(|a, b| votes[*b].cmp(&votes[*a]).then(pr[*b].total_cmp(&pr[*a])).then(a.cmp(b)));
        for i in members.iter() {
            comm_of.insert(ids[*i], c);
        }
        if let Some((name, kind)) = name {
            groups.push((ids[members[0]], members.iter().map(|i| ids[*i]).collect(), name.clone()));
            kinds.push(kind);
        }
    }

    // 4) Arranjo em dois níveis: cada facção ganha a sua região do céu e nunca se mistura com
    // outra. Os aglomerados se arranjam por forças (Fruchterman–Reingold) com colisão entre os
    // discos; facções que jogam juntas (soma da associação entre membros) se atraem e ficam
    // vizinhas. Dentro de cada uma, as estrelas se abrem em girassol (ângulo de ouro) a partir da
    // mais votada, com um tremor estável pelo id.
    let nc = clusters.len();
    let cl_of: Vec<usize> = {
        let mut v = vec![0; n];
        for (c, (_, m)) in clusters.iter().enumerate() {
            for i in m {
                v[*i] = c;
            }
        }
        v
    };
    let radius: Vec<f32> = clusters.iter().map(|(_, m)| if m.len() > 1 { 0.045 * (m.len() as f32).sqrt() } else { 0.018 }).collect();
    // Emblemas: região cujo país o sync traz com emblema (o nome da constelação comparado com o do
    // país em qualquer idioma do sync) ou constelação com emblema que vem no app (`BUNDLED`).
    let mut shapes: Vec<Option<(String, Vec<Pos2>, Pos2)>> = groups
        .iter()
        .enumerate()
        .map(|(g, (_, members, name))| {
            if kinds[g] == "personagem" || members.len() < FIGURE_MIN {
                return None;
            }
            let key = name.to_lowercase();
            let synced = lib.regions.iter().filter(|_| kinds[g] == "região").find(|r| r.name.values().any(|v| v.to_lowercase() == key)).and_then(|r| r.logo.clone());
            let (logo, bytes) = match (bundled(name), synced) {
                (Some(b), _) => (format!("{BUNDLED_PREFIX}{name}"), b.to_vec()),
                (None, Some(logo)) => {
                    let b = store.asset_bytes(&logo)?;
                    (logo, b)
                }
                (None, None) => return None,
            };
            let (pts, center) = emblem_points(&bytes, members.len())?;
            Some((logo, pts, center))
        })
        .collect();
    // Espaço que cada aglomerado ocupa no empacotamento: com figura, o desenho do emblema passa
    // um pouco das estrelas, então reserva mais (as estrelas continuam no `radius`).
    let room: Vec<f32> = radius.iter().enumerate().map(|(c, r)| if shapes.get(c).is_some_and(Option::is_some) { r * FIG_ROOM } else { *r }).collect();
    let mut cw: HashMap<(usize, usize), f32> = HashMap::new();
    for &(a, b, s) in &assoc {
        let (ca, cb) = (cl_of[a], cl_of[b]);
        if ca != cb {
            *cw.entry((ca.min(cb), ca.max(cb))).or_default() += s / max_s;
        }
    }
    let max_cw = cw.values().copied().fold(0.0, f32::max).max(1e-6);
    let mut cw: Vec<((usize, usize), f32)> = cw.into_iter().map(|(k, w)| (k, w / max_cw)).collect();
    cw.sort_by_key(|e| e.0);
    // Pontes: só entre constelações (os aglomerados nomeados vêm primeiro, mesma ordem de `groups`).
    let bridges: Vec<(usize, usize, f32)> = {
        let v: Vec<(usize, usize, f32)> = cw.iter().filter(|((a, b), _)| *a < groups.len() && *b < groups.len()).map(|((a, b), w)| (*a, *b, *w)).collect();
        let top = v.iter().map(|e| e.2).fold(0.0, f32::max).max(1e-6);
        v.into_iter().map(|(a, b, w)| (a, b, w / top)).collect()
    };
    let ax = 1.8;
    let center = vec2(ax / 2.0, 0.5);
    // Empacotamento guloso de círculos: a maior facção no centro; cada aglomerado seguinte (na
    // ordem: constelações por tamanho, depois as estrelas soltas) encosta num já posto, no lugar
    // livre que melhor equilibra "perto do centro" (medido numa elipse larga, como a tela) e
    // "perto de quem joga junto". Ninguém se sobrepõe e sobra folga para o nome de cada facção.
    let w_of = |a: usize, b: usize| cw.iter().find(|e| e.0 == (a.min(b), a.max(b))).map_or(0.0, |e| e.1);
    // A maior (no centro, em volta do buraco negro) ganha uma faixa livre a mais: as outras
    // ficam afastadas do centro gravitacional e a do meio respira.
    let gap_of = |a: usize, b: usize| (if clusters[a].1.len() > 1 && clusters[b].1.len() > 1 { 0.075 } else { 0.03 }) + if a == 0 || b == 0 { CENTER_GAP } else { 0.0 };
    let mut cp: Vec<Vec2> = vec![center; nc];
    for c in 1..nc {
        let mut best: Option<(Vec2, f32)> = None;
        for d in 0..c {
            for k in 0..48 {
                let ang = k as f32 / 48.0 * TAU;
                let q = cp[d] + vec2(ang.cos(), ang.sin()) * (room[c] + room[d] + gap_of(c, d));
                if (0..c).any(|e| (q - cp[e]).length() < room[c] + room[e] + gap_of(c, e) - 1e-4) {
                    continue;
                }
                let off = q - center;
                let far = vec2(off.x / 1.7, off.y).length();
                let pull: f32 = (0..c).map(|e| w_of(c, e) * (-(q - cp[e]).length() / 0.25).exp()).sum();
                let score = far - 0.12 * pull;
                if best.is_none_or(|b| score < b.1) {
                    best = Some((q, score));
                }
            }
        }
        cp[c] = best.map_or(center, |b| b.0);
    }
    let mut p = vec![Vec2::ZERO; n];
    let mut figures: Vec<Option<Figure>> = (0..groups.len()).map(|_| None).collect();
    // Dentro da região, cada casa (afiliação) ganha uma fatia do disco proporcional ao tamanho, e
    // os membros preenchem a fatia (raio ~ √ da ordem, ângulo pela razão áurea dentro dela): a
    // região se lê inteira e as casas aparecem como gomos vizinhos. Região com emblema: as
    // estrelas vão para o contorno do emblema (ver `Figure`).
    for (c, (_, m)) in clusters.iter().enumerate() {
        let rot = Rng::new(c as u64 * 31 + 5).next() * TAU;
        let step = radius[c] / (m.len() as f32).sqrt().max(1.0);
        p[m[0]] = cp[c];
        let rest = &m[1..];
        if rest.is_empty() {
            continue;
        }
        let mut houses: Vec<(String, Vec<usize>)> = vec![];
        for i in rest {
            let h = house.get(&ids[*i]).cloned().unwrap_or_default();
            match houses.iter_mut().find(|x| x.0 == h) {
                Some(x) => x.1.push(*i),
                None => houses.push((h, vec![*i])),
            }
        }
        houses.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        if let Some((logo, pts, center)) = shapes.get_mut(c).and_then(Option::take) {
            // A estrela-guia fica no ponto mais perto do centro do desenho; as outras seguem o
            // contorno em volta dele, casa por casa (as casas viram trechos vizinhos da figura).
            let hub_k = (0..pts.len()).min_by(|a, b| pts[*a].distance_sq(center).total_cmp(&pts[*b].distance_sq(center))).unwrap_or(0);
            let ang = |q: &Pos2| (q.y - center.y).atan2(q.x - center.x);
            let mut ring: Vec<Pos2> = pts.iter().enumerate().filter(|(k, _)| *k != hub_k).map(|(_, q)| *q).collect();
            ring.sort_by(|a, b| ang(a).total_cmp(&ang(b)));
            let mut at: HashMap<u32, Pos2> = HashMap::new();
            at.insert(ids[m[0]], pts[hub_k]);
            for (i, q) in houses.iter().flat_map(|h| h.1.iter()).zip(&ring) {
                at.insert(ids[*i], *q);
            }
            // O ponto mais longe do meio da figura encosta na borda do disco do aglomerado.
            let mid = Rect::from_points(&pts).center();
            let reach = at.values().map(|q| q.distance(mid)).fold(0.0, f32::max).max(1e-3);
            for i in m {
                if let Some(q) = at.get(&ids[*i]) {
                    p[*i] = cp[c] + (*q - mid) * (radius[c] / reach);
                }
            }
            figures[c] = Some(Figure { logo, at });
            continue;
        }
        let mut start = rot;
        for (_, hm) in &houses {
            let width = TAU * hm.len() as f32 / rest.len() as f32;
            for (k, i) in hm.iter().enumerate() {
                let rr = radius[c] * (0.35 + 0.65 * ((k as f32 + 0.6) / hm.len() as f32).sqrt());
                let a = start + width * (0.1 + 0.8 * ((k as f32 * 0.618_034 + 0.5).fract()));
                let mut rg = Rng::new(ids[*i] as u64 * 7 + 3);
                let jitter = vec2(rg.next() - 0.5, rg.next() - 0.5) * step * 0.35;
                p[*i] = cp[c] + vec2(a.cos(), a.sin()) * rr + jitter;
            }
            start += width;
        }
    }
    // Normaliza para 0–1 com escala única (os discos não viram elipses).
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for v in &p {
        x0 = x0.min(v.x);
        x1 = x1.max(v.x);
        y0 = y0.min(v.y);
        y1 = y1.max(v.y);
    }
    let s = ((x1 - x0) / ax).max(y1 - y0).max(1e-3);
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let pos: HashMap<u32, Pos2> = ids.iter().zip(&p).map(|(id, v)| (*id, pos2(0.5 + (v.x - mx) / (s * ax), 0.5 + (v.y - my) / s))).collect();

    // 5) Traçado de cada constelação: árvore geradora mínima euclidiana (Prim) entre os membros,
    // como numa carta celeste: traços curtos e que nunca se cruzam (a árvore mínima no plano é
    // sempre plana). Cada traço leva a força do laço nos guias (0 = só história, sem time junto).
    let season = lib
        .resonators
        .iter()
        .filter_map(|r| Some((r.source_order, groups.iter().position(|(_, m, _)| m.contains(&r.id))?, r.id)))
        .max_by_key(|x| x.0)
        .map(|(_, g, id)| (g, id));
    let link: HashMap<(usize, usize), f32> =assoc.iter().flat_map(|&(a, b, s)| [((a, b), s / max_s), ((b, a), s / max_s)]).collect();
    let bones: Vec<Vec<(u32, u32, f32)>> = groups
        .iter()
        .map(|(_, members, _)| {
            let m: Vec<usize> = members.iter().map(|id| index[id]).collect();
            let pts: Vec<Pos2> = m.iter().map(|i| p[*i].to_pos2()).collect();
            prim_tree(&pts).into_iter().map(|(u, v)| (ids[m[u]], ids[m[v]], link.get(&(m[u], m[v])).copied().unwrap_or(0.0))).collect()
        })
        .collect();
    // 6) Altura no céu inclinado (ver `depth`): guias com time; constelação na média dos membros.
    let rows: Vec<(u32, u32, u8)> = ids.iter().zip(&votes).map(|(id, v)| (*id, v.1, lib.resonator(*id).map_or(4, |r| r.rarity))).collect();
    let (z, by_guides) = depth::heights(&rows);
    let mut height: HashMap<u32, f32> = ids.iter().copied().zip(z).collect();
    for (_, members, _) in &groups {
        let mean = members.iter().filter_map(|m| height.get(m)).sum::<f32>() / members.len().max(1) as f32;
        for m in members {
            height.insert(*m, mean);
        }
    }
    Synergy { pos, edges, max_w, comm: comm_of, groups, kinds, house, why, bones, rank, place, figures, bridges, season, height, by_guides }
}

/// Árvore geradora mínima euclidiana (Prim, O(n²)): pares de índices em `pts`. No plano ela
/// nunca se cruza, por isso serve de traçado de constelação.
pub(super) fn prim_tree(pts: &[Pos2]) -> Vec<(usize, usize)> {
    let n = pts.len();
    let mut out = vec![];
    if n < 2 {
        return out;
    }
    let mut inside = vec![false; n];
    inside[0] = true;
    for _ in 1..n {
        let mut best: Option<(usize, usize, f32)> = None;
        for u in (0..n).filter(|u| inside[*u]) {
            for v in (0..n).filter(|v| !inside[*v]) {
                let d = pts[u].distance(pts[v]);
                if best.is_none_or(|b| d < b.2) {
                    best = Some((u, v, d));
                }
            }
        }
        let Some((u, v, _)) = best else { break };
        inside[v] = true;
        out.push((u, v));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Anel de 64 px: os pontos saem do contorno, espalhados e na quantidade pedida.
    #[test]
    fn emblema_vira_pontos_no_contorno() {
        let img = image::RgbaImage::from_fn(64, 64, |x, y| {
            let d = ((x as f32 - 31.5).powi(2) + (y as f32 - 31.5).powi(2)).sqrt();
            image::Rgba([255, 255, 255, if (18.0..26.0).contains(&d) { 255 } else { 0 }])
        });
        let mut png = vec![];
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let (pts, c) = emblem_points(&png, 8).unwrap();
        assert_eq!(pts.len(), 8);
        assert!(c.distance(pos2(0.5, 0.5)) < 0.02);
        let min_gap = (0..8).flat_map(|i| (i + 1..8).map(move |j| (i, j))).map(|(i, j)| pts[i].distance(pts[j])).fold(f32::MAX, f32::min);
        assert!(min_gap > 0.1, "pontos amontoados: {min_gap}");
        assert!(emblem_points(&png, 400).is_none(), "mais estrelas que contorno não vira figura");
    }

    /// Diagnóstico com os dados reais (só leitura): `cargo test -p tethys-app constelacoes_reais
    /// -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn constelacoes_reais() {
        let dir = std::env::var_os("TETHYS_DATA_DIR").map(std::path::PathBuf::from).unwrap_or_else(tethys_sync::default_data_dir);
        let store = Store::load(dir.clone());
        let Some(lib) = store.library.clone() else {
            println!("sem biblioteca em {}", dir.display());
            return;
        };
        let g = build_synergy(&store, &lib);
        let details = lib.resonators.iter().filter(|r| store.detail(r.id).is_some()).count();
        let teams = lib.resonators.iter().filter(|r| store.detail(r.id).is_some_and(|d| d.team.is_some())).count();
        println!("{} · {} Resonators · {details} fichas · {teams} com time · {} laços · erro: {:?}", dir.display(), lib.resonators.len(), g.edges.len(), store.error);
        let name = |id: u32| lib.resonator(id).map(|r| loc(&r.name).to_string()).unwrap_or_default();
        println!("{} constelações (região, ou casa para quem não tem região)", g.groups.len());
        for (k, (hub, m, faction)) in g.groups.iter().enumerate() {
            let real = g.bones[k].iter().filter(|b| b.2 > 0.0).count();
            println!("  [{}] {faction} · ✦ {} · {} estrelas · {real}/{} traços também jogam juntos · {}", g.kinds[k], name(*hub), m.len(), g.bones[k].len(), m.iter().map(|i| name(*i)).collect::<Vec<_>>().join(", "));
            for (a, b, w) in g.bridges.iter().filter(|e| e.0 == k && e.2 >= BRIDGE_MIN) {
                println!("      ponte {} ↔ {} · {w:.2}", g.groups[*a].2, g.groups[*b].2);
            }
            if let Some(f) = &g.figures[k] {
                println!("      figura: {} ({} estrelas no emblema)", f.logo, f.at.len());
            }
        }
        let open: Vec<String> = lib.sonatas.iter().flat_map(|s| s.effects.iter().filter(|e| crate::views::unfilled_params(&e.text).1).map(move |e| format!("{}: {}", loc(&s.name), e.text))).collect();
        println!("\nefeitos de Sonata com marcador sem valor: {}", open.len());
        for o in open.iter().take(5) {
            println!("  {o}");
        }
        let soltas: Vec<String> = lib.resonators.iter().filter(|r| !g.groups.iter().any(|x| x.1.contains(&r.id))).map(|r| name(r.id)).collect();
        println!("estrelas soltas: {}", soltas.join(", "));
        for (id, w) in &g.why {
            if *w != "região" {
                println!("  {} entrou por: {w}", name(*id));
            }
        }
        println!("\ntimes (titular [alternativas]) por Resonator:");
        for r in &lib.resonators {
            match store.detail(r.id).and_then(|d| d.team.clone()) {
                Some(t) => println!("  {} {}: {}", r.id, name(r.id), t.slots.iter().map(|s| format!("{}{:?}", name(s.main), s.alternatives)).collect::<Vec<_>>().join(" + ")),
                None => println!("  {} {}: SEM TIME", r.id, name(r.id)),
            }
        }
    }
}
