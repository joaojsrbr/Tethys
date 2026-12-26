//! As fontes da sincronização: uma linha por fonte, com o interruptor e uma amostra do que ela
//! trouxe (o rosto, a arma, o time e o número de verdade). Desligar diz o que se perde.

use super::super::calc::bits;
use super::super::calc::draft::stat_label;
use super::super::*;
use super::row::*;
use super::{fold_panel, SourcesState};
use crate::app::{Action, Ctx, View};
use crate::motion::SETTLE;
use egui::{pos2, vec2};
use std::cell::Cell;
use std::sync::Arc;
use tethys_sync::dpr_sheet::SHEET;
use tethys_sync::model::{Echo, SourceInfo, SyncSummary};
use tethys_sync::SourceSet;

const ENCORE: &str = "encore";

/// Uma fonte complementar (a Encore é a base e não desliga).
struct Extra {
    id: &'static str,
    /// Nome que o motor usa nos avisos do sync.
    engine: &'static str,
    title: &'static str,
    brings: &'static str,
    without: &'static str,
}

const EXTRAS: [Extra; 4] = [
    Extra {
        id: "nanoka",
        engine: "Nanoka",
        title: "Nanoka",
        brings: "Números extraídos do jogo: armas recomendadas, EXP por nível e o dano de cada golpe.",
        without: "Sem ela, as fichas ficam sem armas recomendadas e a Mesa de farm não converte EXP em poções.",
    },
    Extra {
        id: "kuro_guides",
        engine: "Guias oficiais (Kuro)",
        title: "Guias oficiais (Kuro)",
        brings: "Times, builds e sequências de golpes da plataforma oficial de guias.",
        without: "Sem ela, as fichas e a Oficina ficam sem times e builds prontos.",
    },
    Extra {
        id: "echo_tables",
        engine: "Tabelas do jogo (sistema de ecos)",
        title: "Tabelas do jogo (ecos)",
        brings: "O atributo principal de cada custo, os sub-atributos que existem e o crescimento por nível, das tabelas do próprio jogo.",
        without: "Sem ela, a Oficina não sabe que atributos cada eco pode ter nem quanto eles valem.",
    },
    Extra {
        id: "dpr_sheet",
        engine: "DPR Calc Results (planilha da comunidade)",
        title: "Planilha da comunidade (DPR)",
        brings: "Dano por rotação de times que a comunidade mediu, para comparar com a conta da Oficina.",
        without: "Sem ela, a Oficina não sugere times medidos nem compara o seu dano com o da comunidade.",
    },
];

fn flag<'a>(set: &'a mut SourceSet, id: &str) -> &'a mut bool {
    match id {
        "nanoka" => &mut set.nanoka,
        "kuro_guides" => &mut set.kuro_guides,
        "echo_tables" => &mut set.echo_tables,
        _ => &mut set.dpr_sheet,
    }
}

/// Onde a fonte está, juntando a escolha de agora com o último sync.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stand {
    Ready,
    /// Ligada, mas o último sync foi feito sem ela.
    Enters,
    /// Desligada, mas o que ela trouxe ainda está na biblioteca.
    Leaves,
    /// Ligada, e não respondeu no último sync.
    Failed,
    Off,
}

fn stand(on: bool, used: bool, failed: bool) -> Stand {
    match (on, used) {
        (true, true) => Stand::Ready,
        (true, false) if failed => Stand::Failed,
        (true, false) => Stand::Enters,
        (false, true) => Stand::Leaves,
        (false, false) => Stand::Off,
    }
}

/// Por que a fonte `engine` não entrou no último sync, se foi por falha.
fn failure<'a>(sum: Option<&'a SyncSummary>, engine: &str) -> Option<&'a str> {
    sum?.details_failed.iter().find_map(|l| l.strip_prefix(engine)?.strip_prefix(": "))
}

fn info<'a>(cx: &'a Ctx, id: &str) -> Option<&'a SourceInfo> {
    cx.store.library.as_ref()?.meta.sources.iter().find(|s| s.id == id)
}

fn stand_of(cx: &Ctx, set: &mut SourceSet, x: &Extra) -> Stand {
    let sum = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref());
    stand(*flag(set, x.id), info(cx, x.id).is_some(), failure(sum, x.engine).is_some())
}

/// A escolha de fontes mudou desde o último sync (falha não conta: ninguém mudou nada).
pub fn changed(cx: &Ctx, set: &mut SourceSet) -> bool {
    cx.store.library.is_some() && EXTRAS.iter().any(|x| matches!(stand_of(cx, set, x), Stand::Enters | Stand::Leaves))
}

// ---------------------------------------------------------------------------
// O que cada fonte trouxe
// ---------------------------------------------------------------------------

struct Guide {
    who: u32,
    mates: Vec<u32>,
    author: String,
    likes: u32,
}

/// A conta do que veio em cada fonte. Lê todas as fichas: feita uma vez por biblioteca.
#[derive(Default)]
pub struct Brought {
    /// Os mais novos com imagem, por porta: Resonators, armas, Echoes e inimigos.
    newest: [Vec<u32>; 4],
    /// Resonators com arma recomendada e com a tabela de dano.
    armed: usize,
    hits: usize,
    /// (Resonator, a arma que o jogo recomenda primeiro), só com imagem.
    pairs: Vec<(u32, u32)>,
    /// O time de maior dano de cada principal, por posição em `Library::measured`.
    strongest: Vec<usize>,
    guides: usize,
    guided: usize,
    /// O guia mais curtido de cada Resonator, do mais curtido ao menos.
    top: Vec<Guide>,
    /// Um eco de cada custo.
    costs: Vec<(u8, u32)>,
}

fn newest<T>(v: &[T], order: impl Fn(&T) -> u32, id: impl Fn(&T) -> Option<u32>) -> Vec<u32> {
    let mut v: Vec<(u32, u32)> = v.iter().filter_map(|x| Some((order(x), id(x)?))).collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.into_iter().map(|x| x.1).take(24).collect()
}

impl Brought {
    fn new(store: &Store, lib: &Library) -> Self {
        let mut b = Brought {
            newest: [
                newest(&lib.resonators, |x| x.source_order, |x| x.icon.as_ref().map(|_| x.id)),
                newest(&lib.weapons, |x| x.source_order, |x| x.icon.as_ref().map(|_| x.id)),
                newest(&lib.echoes, |x| x.source_order, |x| x.icon.as_ref().map(|_| x.id)),
                newest(&lib.monsters, |x| x.source_order, |x| x.icon.as_ref().map(|_| x.id)),
            ],
            ..Default::default()
        };
        let mut seen = std::collections::BTreeSet::new();
        let mut people: Vec<&Resonator> = lib.resonators.iter().collect();
        people.sort_by_key(|r| std::cmp::Reverse((r.rarity, r.source_order)));
        for r in people {
            let Some(d) = store.detail(r.id) else { continue };
            b.armed += usize::from(!d.recommended_weapons.is_empty());
            b.hits += usize::from(!d.damage.is_empty());
            if let Some(w) = d.recommended_weapons.first().filter(|w| lib.weapon(**w).is_some_and(|w| w.icon.is_some())) {
                b.pairs.push((r.id, *w));
            }
            let list = guides::all(&d);
            // Biblioteca antiga traz só o mais curtido, com a contagem do total.
            let extra = if d.guides.is_empty() { d.team.as_ref().map_or(0, |t| t.guides as usize).saturating_sub(list.len()) } else { 0 };
            b.guides += extra + list.iter().filter(|g| seen.insert(g.guide_id)).count();
            b.guided += usize::from(!list.is_empty());
            if let Some(g) = list.iter().max_by_key(|g| g.likes) {
                b.top.push(Guide { who: r.id, mates: g.team.iter().map(|s| s.main).collect(), author: guides::author(g).to_owned(), likes: g.likes });
            }
        }
        b.top.sort_by_key(|g| std::cmp::Reverse(g.likes));
        // A lista vem do maior dano ao menor: os primeiros são quase o mesmo time com outra cadeia.
        seen.clear();
        b.strongest = lib.measured.iter().enumerate().filter(|(_, t)| t.members.first().is_some_and(|m| seen.insert(m.id))).map(|(i, _)| i).collect();
        if let Some(es) = &lib.echo_system {
            for c in &es.costs {
                let fits = |e: &&Echo| e.equippable && e.cost == Some(c.cost) && e.icon.is_some();
                if let Some(e) = lib.echoes.iter().filter(fits).max_by_key(|e| e.source_order) {
                    b.costs.push((c.cost, e.id));
                }
            }
            b.costs.sort_by_key(|c| std::cmp::Reverse(c.0));
        }
        b
    }
}

/// A conta desta biblioteca. `None` enquanto as fichas ainda estão sendo lidas (o app lê aos
/// poucos, sem travar a entrada na tela).
fn brought(ui: &egui::Ui, cx: &Ctx, st: &mut SourcesState) -> Option<Arc<Brought>> {
    let lib = cx.store.library.as_ref()?;
    let key = (Arc::as_ptr(lib) as usize, lib.meta.synced_at_unix);
    if let Some((k, b)) = &st.brought {
        if *k == key {
            return Some(b.clone());
        }
    }
    if cx.store.warm_details(std::time::Duration::from_millis(4)) {
        ui.ctx().request_repaint();
        return None;
    }
    let b = Arc::new(Brought::new(cx.store, lib));
    st.brought = Some((key, b.clone()));
    Some(b)
}

// ---------------------------------------------------------------------------
// Linhas
// ---------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState, set: &mut SourceSet) {
    let b = brought(ui, cx, st);
    rows(ui, |ui| {
        encore(ui, cx, b.as_deref());
        for x in &EXTRAS {
            extra(ui, cx, x, set, b.as_deref());
        }
    });
}

/// O sync está consultando esta fonte agora. (Na web o motor só sabe o endereço, e chama os guias
/// de outro jeito.)
fn fetching(cx: &Ctx, engine: &str) -> bool {
    let s = cx.sync;
    let now = s.source.as_deref().unwrap_or_default();
    s.running && matches!(s.stage, Some(tethys_sync::Stage::FetchingSources)) && (now == engine || (now == "guias da Kuro" && engine == "Guias oficiais (Kuro)"))
}

fn encore(ui: &mut egui::Ui, cx: &mut Ctx, b: Option<&Brought>) {
    row(
        ui,
        true,
        cx,
        |ui, cx| {
            head(ui, "Encore API", fetching(cx, "Encore API"), |ui| when(ui, "sempre ligada"));
            text(ui, "A base de tudo: nomes e textos em português, imagens, fichas, custos, armas, Echoes e inimigos.", MUTED);
            ui.add_space(S1);
            let Some(lib) = &cx.store.library else {
                text(ui, "Nada baixado ainda. Entra na primeira sincronização.", TEXT);
                return;
            };
            let images = cx.store.manifest.as_ref().map_or(0, |m| m.assets.len());
            let langs: Vec<&str> = lib.meta.langs.iter().map(|l| if l == "pt" { "português" } else if l == "en" { "inglês" } else { l }).collect();
            text(ui, &format!("{} ({}) e textos em {}.", plural(images, "imagem guardada", "imagens guardadas"), human_bytes(cx.store.assets_bytes()), langs.join(" e ")), TEXT);
            technical(ui, info(cx, ENCORE));
        },
        |ui, cx| {
            let Some(lib) = cx.store.library.clone() else { return };
            let doors = [("Resonators", lib.resonators.len(), View::Catalog), ("armas", lib.weapons.len(), View::Weapons), ("Echoes", lib.echoes.len(), View::Echoes), ("inimigos", lib.monsters.len(), View::Monsters)];
            grid(ui, &doors, 2, |ui, w, k, (name, n, view)| {
                if door(ui, cx.store, &lib, w, k, b, name, *n).clicked() {
                    cx.actions.push(Action::Go(view.clone()));
                }
            });
        },
    );
}

/// Um tipo de coisa da biblioteca: os mais novos e quantos são. Clicar abre a tela dele.
#[allow(clippy::too_many_arguments)]
fn door(ui: &mut egui::Ui, store: &Store, lib: &Library, w: f32, kind: usize, b: Option<&Brought>, name: &str, n: usize) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(w, FACE + S2 + 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {name}", fmt_thousands(n as u64))));
    let hov = bits::wash(ui, &resp, r.expand(S2), false);
    // Passo fixo e uma folga no fim: esticados, um grupo se misturava com o do lado.
    let fit = (((w - S4) / (FACE + S2)).floor() as usize).max(1);
    for (i, id) in b.map_or(&[][..], |b| &b.newest[kind]).iter().take(fit).enumerate() {
        let q = Rect::from_min_size(pos2(r.left() + (FACE + S2) * i as f32, r.top()), Vec2::splat(FACE));
        match kind {
            0 => face(ui, store, lib, q, *id),
            1 => arm(ui, store, lib, q, *id),
            2 => avatar(ui, store, q, lib.echo(*id).and_then(|x| x.icon.as_deref()), LINE_STRONG),
            _ => avatar(ui, store, q, lib.monster(*id).and_then(|x| x.icon.as_deref()), LINE_STRONG),
        }
    }
    let p = ui.painter();
    let y = r.bottom() - 12.0;
    let num = p.text(pos2(r.left(), y), egui::Align2::LEFT_CENTER, fmt_thousands(n as u64), egui::FontId::new(FS_READOUT, theme::display()), STAR);
    p.text(pos2(num.right() + 6.0, y + 2.0), egui::Align2::LEFT_CENTER, name, bits::sans(FS_CONTROL), mix(MUTED, STAR, hov));
    resp
}

fn extra(ui: &mut egui::Ui, cx: &mut Ctx, x: &Extra, set: &mut SourceSet, b: Option<&Brought>) {
    let lit = Cell::new(true);
    row(
        ui,
        false,
        cx,
        |ui, cx| {
            head(ui, x.title, fetching(cx, x.engine), |ui| {
                switch(ui, flag(set, x.id));
            });
            // Depois do interruptor: a resposta aparece no mesmo quadro do clique.
            let at = stand_of(cx, set, x);
            let on = matches!(at, Stand::Ready | Stand::Enters | Stand::Failed);
            lit.set(on);
            text(ui, if on { x.brings } else { x.without }, MUTED);
            ui.add_space(S1);
            let first = cx.store.library.is_none();
            let (line, color) = match at {
                Stand::Ready => (cx.store.library.as_ref().and_then(|lib| fact(lib, x.id, b?)).unwrap_or_default(), TEXT),
                Stand::Enters if first => ("Entra na primeira sincronização.".into(), TEXT),
                Stand::Enters => ("Entra na próxima sincronização.".into(), SIGNAL),
                Stand::Leaves => ("Sai na próxima sincronização.".into(), SIGNAL),
                Stand::Failed => ("Não respondeu na última sincronização. Tenta de novo na próxima.".into(), LAMENT),
                Stand::Off => ("Desligada.".into(), FAINT),
            };
            text(ui, &line, color);
            if at == Stand::Failed {
                let sum = cx.store.manifest.as_ref().and_then(|m| m.last_sync.as_ref());
                ui.add(egui::Label::new(RichText::new(failure(sum, x.engine).unwrap_or_default()).color(FAINT).size(FS_LABEL)).wrap());
            }
            technical(ui, info(cx, x.id));
        },
        |ui, cx| {
            // A amostra só existe se a fonte está na biblioteca; desligada, ela se apaga.
            let k = ui.ctx().animate_bool_with_time(egui::Id::unique(("source_on", x.id)), lit.get(), SETTLE);
            if info(cx, x.id).is_some() {
                ui.multiply_opacity(egui::lerp(0.35..=1.0, k));
                sample(ui, cx, x.id, b);
            }
        },
    );
}

/// O tamanho do que veio, em uma frase.
fn fact(lib: &Library, id: &str, b: &Brought) -> Option<String> {
    let who = |n: usize| plural(n, "Resonator", "Resonators");
    Some(match id {
        "nanoka" if b.armed == b.hits => format!("Armas recomendadas e dano de cada golpe para {}.", who(b.armed)),
        "nanoka" if b.hits == 0 => format!("Armas recomendadas para {}. O dano de cada golpe vem na próxima sincronização.", who(b.armed)),
        "nanoka" => format!("Armas recomendadas para {} e dano de cada golpe para {}.", who(b.armed), who(b.hits)),
        "kuro_guides" => format!("{} de {}.", plural(b.guides, "guia", "guias"), who(b.guided)),
        "echo_tables" => {
            let es = lib.echo_system.as_ref()?;
            // Os valores do sorteio não são daqui: têm linha própria em "Já vem no app".
            format!("{}, {} e níveis até o {}.", plural(es.costs.len(), "custo", "custos"), plural(es.subs.len(), "sub-atributo", "sub-atributos"), es.max_level)
        }
        _ => format!("{}. Os de maior dano por rotação:", plural(lib.measured.len(), "time medido", "times medidos")),
    })
}

/// Endereço e consultas: detalhe técnico, recolhido.
fn technical(ui: &mut egui::Ui, s: Option<&SourceInfo>) {
    let Some(s) = s.filter(|s| !s.endpoints.is_empty()) else { return };
    let label = format!("{}, {}", host(&s.base_url), plural(s.endpoints.len(), "endereço consultado", "endereços consultados"));
    fold_panel(ui, &format!("src_endpoints_{}", s.id), &label, MUTED, |ui| {
        ui.add(egui::Label::new(RichText::new(&s.base_url).monospace().color(TEXT).size(FS_LABEL)).wrap());
        for e in &s.endpoints {
            ui.add(egui::Label::new(RichText::new(format!("GET {e}")).monospace().color(MUTED).size(FS_LABEL)).wrap());
        }
    });
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    rest.split('/').next().unwrap_or(rest)
}

// ---------------------------------------------------------------------------
// Amostras
// ---------------------------------------------------------------------------

/// Quem chegou na última sincronização, pelo nome que o resumo guarda.
pub fn arrivals(ui: &mut egui::Ui, cx: &mut Ctx, names: &[String]) {
    let Some(lib) = cx.store.library.clone() else { return };
    let new: Vec<&Resonator> = names.iter().filter_map(|n| lib.resonators.iter().find(|r| r.name.values().any(|v| v == n))).collect();
    let cols = cols(ui, CELL_W);
    grid(ui, &new, cols, |ui, w, _, r| {
        let kind = [element(&lib, r.element_id).map(|e| loc(&e.name)), weapon(&lib, r.weapon_type_id).map(|t| loc(&t.name))].into_iter().flatten().collect::<Vec<_>>().join(", ");
        if cell(ui, w, ART, loc(&r.name), &kind, MUTED, |ui, q| face(ui, cx.store, &lib, q, r.id)).clicked() {
            cx.actions.push(Action::Go(View::Resonator(r.id)));
        }
    });
}

fn sample(ui: &mut egui::Ui, cx: &mut Ctx, id: &str, b: Option<&Brought>) {
    let Some(lib) = cx.store.library.clone() else { return };
    let cols = cols(ui, CELL_W);
    let Some(b) = b else {
        // As fichas ainda estão sendo lidas: guarda o lugar para a página não pular.
        ui.allocate_space(vec2(ui.available_width(), 2.0 * CELL_H + S3));
        return;
    };
    let store = cx.store;
    let name = |id: u32| lib.resonator(id).map_or("", |r| loc(&r.name));
    match id {
        "nanoka" => grid(ui, &b.pairs[..fit(b.pairs.len(), cols)], cols, |ui, w, _, (who, weapon)| {
            let wname = lib.weapon(*weapon).map_or("", |w| loc(&w.name));
            let resp = cell(ui, w, ART + S2 + ART, name(*who), wname, MUTED, |ui, q| {
                face(ui, store, &lib, Rect::from_min_size(q.min, Vec2::splat(ART)), *who);
                arm(ui, store, &lib, Rect::from_min_size(q.min + vec2(ART + S2, 0.0), Vec2::splat(ART)), *weapon);
            });
            let tip = format!("**{wname}** é a primeira arma que o jogo recomenda.");
            if rich_tip(resp, None, name(*who), &tip, Some("Clique para abrir a ficha")).clicked() {
                cx.actions.push(Action::Go(View::Resonator(*who)));
            }
        }),
        "kuro_guides" => grid(ui, &b.top[..fit(b.top.len(), cols)], cols, |ui, w, _, g| {
            let ids: Vec<u32> = std::iter::once(g.who).chain(g.mates.iter().copied()).filter(|id| lib.resonator(*id).is_some()).collect();
            let likes = plural(g.likes, "curtida", "curtidas");
            let resp = cell(ui, w, faces_w(ids.len()), name(g.who), &likes, MUTED, |ui, q| faces(ui, store, &lib, q, &ids));
            let team = ids.iter().skip(1).map(|id| name(*id)).collect::<Vec<_>>().join(" e ");
            let with = if team.is_empty() { String::new() } else { format!("\nTime com {team}.") };
            let tip = format!("O guia mais curtido, de **{}**, com {likes}.{with}", g.author);
            if rich_tip(resp, None, name(g.who), &tip, Some("Clique para abrir a ficha")).clicked() {
                cx.actions.push(Action::Go(View::Resonator(g.who)));
            }
        }),
        // Três custos, sempre os três: um do lado do outro quando dá, com os atributos por extenso.
        "echo_tables" => grid(ui, &b.costs, if ui.available_width() >= 480.0 { 3 } else { 1 }, |ui, w, _, (cost, echo)| {
            let Some(c) = lib.echo_system.as_ref().and_then(|es| es.cost(*cost)) else { return };
            let e = lib.echo(*echo);
            let mains = plural(c.stats.len(), "atributo principal", "atributos principais");
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = S1;
                let resp = cell(ui, w, ART, &format!("Custo {cost}"), &mains, MUTED, |ui, q| avatar(ui, store, q, e.and_then(|e| e.icon.as_deref()), LINE_STRONG));
                let list = c.stats.iter().map(|s| stat_label(&lib, &s.key)).collect::<Vec<_>>().join(", ");
                let tip = format!("{list}.\n\nNa imagem: {}.", e.map_or("", |e| loc(&e.name)));
                if rich_tip(resp, None, &format!("O que um eco de custo {cost} pode ter"), &tip, Some("Clique para ver os Echoes")).clicked() {
                    cx.actions.push(Action::Go(View::Echoes));
                }
                let short = c.stats.iter().map(|s| bits::tiny_name(&lib, &s.key)).collect::<Vec<_>>().join(", ");
                ui.add(egui::Label::new(RichText::new(short).color(MUTED).size(FS_LABEL)).wrap());
            });
        }),
        _ => grid(ui, &b.strongest[..fit(b.strongest.len(), cols)], cols, |ui, w, _, at| {
            let t = &lib.measured[*at];
            let ids: Vec<u32> = t.members.iter().map(|m| m.id).collect();
            let resp = cell(ui, w, faces_w(ids.len()), &bits::dmg(t.total), &t.setup, MUTED, |ui, q| faces(ui, store, &lib, q, &ids));
            let who = ids.iter().map(|id| name(*id)).collect::<Vec<_>>().join(", ");
            let tip = format!("**{}** por rotação, na média de 4.\nLinha da planilha: {}", bits::full(t.total), t.setup);
            if rich_tip(resp, None, &who, &tip, Some("Clique para abrir a planilha")).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(format!("{SHEET}/edit?gid={0}#gid={0}", t.page)));
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_situacao_junta_a_escolha_e_o_ultimo_sync() {
        assert_eq!(stand(true, true, false), Stand::Ready);
        assert_eq!(stand(true, false, false), Stand::Enters);
        assert_eq!(stand(true, false, true), Stand::Failed);
        assert_eq!(stand(false, true, false), Stand::Leaves);
        assert_eq!(stand(false, false, true), Stand::Off);
    }

    #[test]
    fn a_falha_e_so_da_fonte_inteira() {
        let sum = SyncSummary { details_failed: vec!["ficha 1409: tempo esgotado".into(), "Nanoka: GET manifest: 503".into()], ..Default::default() };
        assert_eq!(failure(Some(&sum), "Nanoka"), Some("GET manifest: 503"));
        assert_eq!(failure(Some(&sum), "Guias oficiais (Kuro)"), None);
    }

    /// Os nomes e ids daqui são os do motor: se um mudar lá, a falha e o "consultando" somem calados.
    #[test]
    fn nomes_iguais_aos_do_motor() {
        let all = SourceSet { nanoka: true, kuro_guides: true, echo_tables: true, dpr_sheet: true };
        let real: Vec<(String, String)> = tethys_sync::default_sources(all).iter().map(|s| s.info(&["pt".into()])).map(|i| (i.id, i.name)).collect();
        let mine: Vec<(String, String)> = std::iter::once((ENCORE, "Encore API")).chain(EXTRAS.iter().map(|x| (x.id, x.engine))).map(|(a, b)| (a.to_owned(), b.to_owned())).collect();
        assert_eq!(real, mine);
    }

    #[test]
    fn so_o_dominio() {
        assert_eq!(host("https://raw.githubusercontent.com/a/b"), "raw.githubusercontent.com");
        assert_eq!(host("https://api-v2.encore.moe"), "api-v2.encore.moe");
    }
}
