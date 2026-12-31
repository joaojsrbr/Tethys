//! As fontes que não passam pela sincronização: as que o app consulta em outra hora (agenda de
//! banners, histórico de convocações, cenas e os arquivos do jogo) e as que já vêm dentro dele
//! (sorteio dos sub-atributos, conta de dano e wiki). Texto e números de cada uma em
//! `docs/DATA_SOURCES.md`.

use super::super::calc::bits;
use super::super::convene::{days_hours, featured_id, now_unix, schedule};
use super::super::*;
use super::row::*;
use super::SourcesState;
use crate::app::{Action, Ctx, Section, View};
use std::sync::Arc;
use tethys_sync::convene::{self, BannerKind, FiveStar, Schedule, ScheduledBanner};
use tethys_sync::echo_tables::SUB_ROLLS;

/// Itens guardados de cada amostra: mais do que cabe em duas fileiras.
const KEEP: usize = 16;

/// O que o app busca fora da sincronização.
pub fn live(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut SourcesState) {
    let (sch, busy) = schedule(ui.ctx(), &cx.store.data_dir);
    let days = days(cx, st, sch.as_ref());
    let pulls = pulls(cx, &mut st.pulls, false);
    rows(ui, |ui| {
        calendar(ui, cx, sch.as_deref(), busy, &days);
        history(ui, cx, &pulls);
        scenes(ui, cx);
        #[cfg(not(target_arch = "wasm32"))]
        game_files(ui, cx);
    });
}

/// O que já vem no app e só muda com uma versão nova.
pub fn built_in(ui: &mut egui::Ui, cx: &mut Ctx) {
    rows(ui, |ui| {
        rolls(ui, cx);
        damage(ui, cx);
        wiki(ui, cx);
    });
}

// ---------------------------------------------------------------------------
// Agenda de banners
// ---------------------------------------------------------------------------

/// Um banner da amostra, pronto para mostrar.
pub struct Day {
    weapon: bool,
    id: Option<u32>,
    name: String,
    sub: String,
    tone: Color32,
    /// "Estreia, versão 3.8": no rótulo da dica, porque o corpo troca ponto por vírgula.
    kicker: String,
    tip: String,
}

/// Guardados na tela, com o que faz cada um ser refeito.
pub type Days = Option<((usize, usize, i64), Arc<Vec<Day>>)>;
pub type Past = Option<((std::path::PathBuf, f64, bool), Arc<Pulls>)>;

/// O que a amostra mostra primeiro: os abertos, os confirmados que vêm aí e os últimos que
/// fecharam. Cada destaque uma vez, no banner mais próximo dele.
fn order(sch: &Schedule, now: i64) -> Vec<&ScheduledBanner> {
    let mut seen = std::collections::HashSet::new();
    let next = sch.banners.iter().filter(|b| b.start > now);
    let past = sch.banners.iter().rev().filter(|b| b.end.is_some_and(|e| e <= now));
    sch.current(now).into_iter().chain(next).chain(past).filter(|b| seen.insert((b.kind == BannerKind::Weapon, b.featured.to_lowercase()))).collect()
}

/// Montada uma vez por minuto: casar os nomes com a biblioteca não é de graça.
fn days(cx: &Ctx, st: &mut SourcesState, sch: Option<&Arc<Schedule>>) -> Arc<Vec<Day>> {
    let (Some(sch), Some(lib)) = (sch, cx.store.library.as_ref()) else { return Default::default() };
    let now = now_unix();
    let key = (Arc::as_ptr(sch) as usize, Arc::as_ptr(lib) as usize, now / 60);
    if let Some((k, d)) = &st.days {
        if *k == key {
            return d.clone();
        }
    }
    let list: Vec<Day> = order(sch, now)
        .into_iter()
        .filter_map(|b| {
            let weapon = b.kind == BannerKind::Weapon;
            let id = featured_id(cx, &b.kind, &b.featured);
            // Do que já fechou, só o que tem imagem; o que está aberto aparece de qualquer jeito.
            let art = id.is_some_and(|id| if weapon { lib.weapon(id).is_some_and(|w| w.icon.is_some()) } else { lib.resonator(id).is_some_and(|r| r.icon.is_some()) });
            let closed = b.end.is_some_and(|e| e <= now);
            if closed && !art {
                return None;
            }
            let name = id.and_then(|id| if weapon { lib.weapon(id).map(|w| loc(&w.name)) } else { lib.resonator(id).map(|r| loc(&r.name)) }).unwrap_or(&b.featured).to_owned();
            let until = b.end.map(guides::date);
            let (sub, tone) = if b.start > now {
                (format!("abre em {}", days_hours(b.start - now)), TEXT)
            } else if closed {
                (format!("fechou em {}", until.clone().unwrap_or_default()), MUTED)
            } else {
                (b.end.map_or("aberto agora".into(), |e| format!("fecha em {}", days_hours(e - now))), CALM)
            };
            let when = until.map_or(format!("Desde {}.", guides::date(b.start)), |u| format!("De {} a {u}.", guides::date(b.start)));
            let kicker = format!("{}, versão {}", if b.rerun { "Reprise" } else { "Estreia" }, b.version);
            let tip = format!("**{}**\n{when}", b.title);
            Some(Day { weapon, id: id.filter(|_| art), name, sub, tone, kicker, tip })
        })
        .take(KEEP)
        .collect();
    let list = Arc::new(list);
    st.days = Some((key, list.clone()));
    list
}

fn calendar(ui: &mut egui::Ui, cx: &mut Ctx, sch: Option<&Schedule>, busy: bool, days: &[Day]) {
    row(
        ui,
        true,
        cx,
        |ui, _| {
            head(ui, "Agenda de banners", busy, |ui| when(ui, "sozinha"));
            text(ui, "As datas dos banners no Convene, no Céu e na Oficina. O jogo não publica essa agenda: ela vem da Wuthering Waves Wiki (CC BY-SA).", MUTED);
            ui.add_space(S1);
            match sch {
                Some(s) => {
                    let since = s.banners.first().map_or(String::new(), |b| format!(" desde {}", guides::date(b.start)));
                    let open = match s.current(now_unix()).len() {
                        0 => "nenhum aberto agora".to_owned(),
                        n => plural(n, "aberto agora", "abertos agora"),
                    };
                    text(ui, &format!("{}{since}, {open}. Baixada {}.", plural(s.banners.len(), "banner confirmado", "banners confirmados"), ago(s.fetched_at)), TEXT);
                }
                None if busy => text(ui, "Baixando…", TEXT),
                None => text(ui, "Não respondeu. Tenta de novo quando você abrir o app.", LAMENT),
            }
            sites(ui, &[("tide-tracker-data", convene::SCHEDULE_SOURCE), ("Wuthering Waves Wiki", "https://wutheringwaves.fandom.com")]);
        },
        |ui, cx| {
            let Some(lib) = cx.store.library.clone() else { return };
            let n = cols(ui, CELL_W);
            grid(ui, &days[..fit(days.len(), n)], n, |ui, w, _, d| {
                let resp = cell(ui, w, ART, &d.name, &d.sub, d.tone, |ui, q| match (d.weapon, d.id) {
                    (true, Some(id)) => arm(ui, cx.store, &lib, q, id),
                    (false, Some(id)) => face(ui, cx.store, &lib, q, id),
                    _ => avatar(ui, cx.store, q, None, LINE_STRONG),
                });
                if rich_tip(resp, Some(&d.kicker), &d.name, &d.tip, Some("Clique para abrir o Convene")).clicked() {
                    cx.actions.push(Action::Go(View::Section(Section::Convene)));
                }
            });
        },
    );
}

// ---------------------------------------------------------------------------
// Histórico de convocações
// ---------------------------------------------------------------------------

/// O que o histórico guardado tem. Sem conta nenhuma, tudo zero.
#[derive(Default)]
pub struct Pulls {
    pub total: i64,
    last: Option<i64>,
    /// As 5★ da conta importada por último, da mais nova à mais antiga.
    fives: Vec<FiveStar>,
}

impl Pulls {
    fn read(dir: &std::path::Path) -> anyhow::Result<Self> {
        // Sem conta.db ainda: não cria o arquivo só por abrir a tela.
        if cfg!(not(target_arch = "wasm32")) && !tethys_sync::account::account_path(dir).is_file() {
            return Ok(Self::default());
        }
        let conn = tethys_sync::account::open(dir)?;
        let all = convene::profiles(&conn)?;
        let Some(p) = all.first() else { return Ok(Self::default()) };
        let pulls = convene::load_pulls(&conn, p.id)?;
        let mut fives: Vec<FiveStar> = convene::load_pools(&conn, p.id)?.iter().flat_map(|pool| convene::pool_stats(pool, &pulls).fives).collect();
        fives.sort_by(|a, b| b.pull.obtained_at.cmp(&a.pull.obtained_at));
        fives.truncate(KEEP);
        Ok(Self { total: all.iter().map(|p| p.pulls).sum(), last: Some(p.last_imported_at), fives })
    }
}

/// Lido ao entrar na tela e depois de importar uma conta.
pub fn pulls(cx: &Ctx, past: &mut Past, busy: bool) -> Arc<Pulls> {
    let key = (cx.store.data_dir.clone(), cx.entered, busy);
    if let Some((k, p)) = &*past {
        if *k == key {
            return p.clone();
        }
    }
    let p = Arc::new(Pulls::read(&cx.store.data_dir).unwrap_or_default());
    *past = Some((key, p.clone()));
    p
}

fn history(ui: &mut egui::Ui, cx: &mut Ctx, p: &Pulls) {
    row(
        ui,
        false,
        cx,
        |ui, cx| {
            head(ui, "Histórico de convocações", false, |ui| when(ui, "quando você importa"));
            text(ui, "Os seus tiros, do servidor oficial da Kuro. O link do histórico tem um código de acesso: o app usa na hora e não guarda.", MUTED);
            ui.add_space(S1);
            match p.last {
                Some(at) => text(ui, &format!("{}. Última importação {}.", plural(p.total, "convocação guardada", "convocações guardadas"), ago(at.max(0) as u64)), TEXT),
                None => {
                    text(ui, "Nada importado ainda.", TEXT);
                    if act(ui, "Importar no Convene", theme::icon::ARROW_RIGHT).clicked() {
                        cx.actions.push(Action::Go(View::Section(Section::Convene)));
                    }
                }
            }
        },
        |ui, cx| {
            let Some(lib) = cx.store.library.clone() else { return };
            let n = cols(ui, CELL_W);
            grid(ui, &p.fives[..fit(p.fives.len(), n)], n, |ui, w, _, f| {
                let id = f.pull.resource_id.parse::<u32>().unwrap_or(0);
                let weapon = f.pull.resource_type == "weapon";
                let name = if weapon { lib.weapon(id).map(|w| loc(&w.name)) } else { lib.resonator(id).map(|r| loc(&r.name)) }.unwrap_or(&f.pull.name);
                let day = super::super::convene::date_br(&f.pull.obtained_at).0;
                // A primeira do histórico começou antes dele: sem contagem.
                let sub = f.cost.map_or(day.clone(), |c| format!("{}, {day}", plural(c, "tiro", "tiros")));
                let resp = cell(ui, w, ART, name, &sub, MUTED, |ui, q| if weapon { arm(ui, cx.store, &lib, q, id) } else { face(ui, cx.store, &lib, q, id) });
                let tip = f.cost.map_or(format!("Veio em {day}. É a primeira do histórico: não dá para saber quantos tiros custou."), |c| format!("Veio em {day}, com {}.", plural(c, "tiro", "tiros")));
                if rich_tip(resp, None, name, &tip, Some("Clique para abrir o Convene")).clicked() {
                    cx.actions.push(Action::Go(View::Section(Section::Convene)));
                }
            });
        },
    );
}

// ---------------------------------------------------------------------------
// Cenas e arquivos do jogo
// ---------------------------------------------------------------------------

fn scenes(ui: &mut egui::Ui, cx: &mut Ctx) {
    let Some(lib) = cx.store.library.clone() else { return };
    let mut ids: Vec<(u32, u32)> = lib.resonators.iter().filter(|r| crate::scene::published(r.id).is_some()).map(|r| (r.source_order, r.id)).collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    let ids: Vec<u32> = ids.into_iter().map(|x| x.1).collect();
    let full = ids.iter().filter(|id| crate::scene::published(**id) == Some(true)).count();
    row(
        ui,
        false,
        cx,
        |ui, _| {
            head(ui, "Cenas animadas (Encore)", false, |ui| when(ui, "ao abrir a pessoa"));
            text(ui, "A animação do jogo atrás da ficha e no topo do Convene. São arquivos grandes: cada um só vem quando você abre a pessoa.", MUTED);
            ui.add_space(S1);
            text(ui, &format!("{} e {}.", plural(full, "cena", "cenas"), plural(ids.len() - full, "retrato animado", "retratos animados")), TEXT);
            if cfg!(not(target_arch = "wasm32")) {
                ui.add_space(S1);
                let on = "A Encore publica a imagem reduzida. Com a cena grande na tela, a original vem do repositório Yumeo0/wuwa-assets, no GitHub.";
                let off = "A imagem original (Yumeo0/wuwa-assets, no GitHub) está desligada em Configurações: fica a reduzida da Encore.";
                text(ui, if crate::scene::sharp() { on } else { off }, MUTED);
            }
        },
        |ui, cx| {
            let kind = |id| if crate::scene::published(id) == Some(true) { "Tem a cena do Convene." } else { "Sem cena publicada: tem o retrato animado." };
            if let Some(id) = strip(ui, cx.store, &lib, &ids, kind) {
                cx.actions.push(Action::Go(View::Resonator(id)));
            }
        },
    );
}

/// Só no Windows: na web a pessoa escolhe o arquivo no navegador.
#[cfg(not(target_arch = "wasm32"))]
fn game_files(ui: &mut egui::Ui, cx: &mut Ctx) {
    row(
        ui,
        false,
        cx,
        |ui, _| {
            head(ui, "Jogo instalado", false, |ui| when(ui, "quando você pede"));
            text(ui, "Arquivos que o jogo grava neste computador. O app só lê, e não muda nada neles.", MUTED);
        },
        |ui, cx| {
            let files = [
                ("Client.log ou debug.log", "O link do histórico de convocações", Section::Convene, "Clique para abrir o Convene"),
                ("Input.ini", "As suas teclas e botões do controle", Section::Overlay, "Clique para abrir a Rotação ao vivo"),
            ];
            let n = cols(ui, CELL_W).min(2);
            grid(ui, &files, n, |ui, w, _, (name, what, to, hint)| {
                if rich_tip(cell(ui, w, 0.0, name, what, MUTED, |_, _| {}), None, name, what, Some(hint)).clicked() {
                    cx.actions.push(Action::Go(View::Section(*to)));
                }
            });
        },
    );
}

// ---------------------------------------------------------------------------
// O que já vem no app
// ---------------------------------------------------------------------------

fn rolls(ui: &mut egui::Ui, cx: &mut Ctx) {
    row(
        ui,
        true,
        cx,
        |ui, _| {
            head(ui, "Sorteio dos sub-atributos", false, |_| {});
            text(ui, "Os valores que cada sub-atributo de eco pode ter. O jogo sorteia no servidor e não publica a lista: ela vem da comunidade.", MUTED);
            ui.add_space(S1);
            text(ui, &format!("{} de {}.", plural(SUB_ROLLS.iter().map(|s| s.1.len()).sum::<usize>(), "valor", "valores"), plural(SUB_ROLLS.len(), "sub-atributo", "sub-atributos")), TEXT);
            sites(ui, &[("wuwa.uk", "https://wuwa.uk/articles/echo-substat-math"), ("wutheringwaves.party", "https://wutheringwaves.party")]);
        },
        |ui, cx| {
            let Some(lib) = cx.store.library.clone() else { return };
            // Todos à vista: a lista é curta, e é ela que a Oficina oferece.
            let most = cols(ui, 128.0);
            let n = balanced(SUB_ROLLS.len(), most).first().copied().unwrap_or(1);
            grid(ui, SUB_ROLLS, n, |ui, w, _, (key, v)| {
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(egui::Label::new(RichText::new(bits::sub_name(&lib, key)).color(TEXT).size(FS_CONTROL)).truncate());
                    let (lo, hi) = (v.first().copied().unwrap_or(0.0), v.last().copied().unwrap_or(0.0));
                    // A unidade uma vez só: "6,3 a 10,5%".
                    let range = format!("{} a {}", bits::stat_value(key, lo).trim_end_matches('%'), bits::stat_value(key, hi));
                    ui.add(egui::Label::new(RichText::new(range).color(MUTED).size(FS_LABEL)).truncate());
                });
            });
        },
    );
}

fn damage(ui: &mut egui::Ui, cx: &mut Ctx) {
    row(
        ui,
        false,
        cx,
        |ui, _| {
            head(ui, "Conta de dano", false, |_| {});
            text(ui, "A fórmula da Oficina, com o arredondamento, a DEF e a RES dos scripts do próprio jogo. O bônus de cada um sai do texto da Encore.", MUTED);
            ui.add_space(S1);
            text(ui, "Bate com um golpe medido no jogo e publicado pela comunidade.", TEXT);
        },
        |ui, _| {
            let list = [
                ("wuwa_c-script", "Scripts do jogo: a fórmula", "https://github.com/SphinX2k6/wuwa_c-script"),
                ("wuwa_calc", "Calculadora: conferência", "https://github.com/Riley31415/wuwa_calc"),
                ("Game8", "Guia da fórmula: conferência", "https://game8.co/games/Wuthering-Waves/archives/454216"),
                ("thewuwacalculator.com", "Calculadora: conferência", "https://thewuwacalculator.com"),
            ];
            // Quatro sites: duas colunas ou uma, para não sobrar um sozinho.
            let n = if cols(ui, CELL_W) >= 4 { 4 } else { cols(ui, CELL_W).min(2) };
            grid(ui, &list, n, |ui, w, _, (name, what, url)| {
                if rich_tip(cell(ui, w, 0.0, name, what, MUTED, |_, _| {}), None, name, url, Some("Clique para abrir no navegador")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
                }
            });
        },
    );
}

fn wiki(ui: &mut egui::Ui, cx: &mut Ctx) {
    let list = sky::from_wiki();
    row(
        ui,
        false,
        cx,
        |ui, _| {
            head(ui, "Wuthering Waves Wiki", false, |_| {});
            text(ui, "Onde o perfil oficial não diz a constelação da pessoa no Céu, ou diz só a cidade.", MUTED);
            ui.add_space(S1);
            let logos = tethys_sync::encore::wiki_regions().collect::<Vec<_>>().join(" e ");
            text(ui, &format!("{} e qual é o emblema de {logos}.", plural(list.len(), "Resonator", "Resonators")), TEXT);
            sites(ui, &[("wutheringwaves.fandom.com", "https://wutheringwaves.fandom.com")]);
        },
        |ui, cx| {
            let Some(lib) = cx.store.library.clone() else { return };
            let people: Vec<(u32, &str)> = list.iter().filter_map(|(en, group, _)| Some((featured_id(cx, &BannerKind::Resonator, en)?, *group))).collect();
            let n = cols(ui, CELL_W);
            grid(ui, &people[..fit(people.len(), n)], n, |ui, w, _, (id, group)| {
                let name = lib.resonator(*id).map_or("", |r| loc(&r.name));
                let resp = cell(ui, w, ART, name, group, MUTED, |ui, q| face(ui, cx.store, &lib, q, *id));
                if rich_tip(resp, None, name, &format!("No Céu, fica na constelação **{group}**."), Some("Clique para abrir a ficha")).clicked() {
                    cx.actions.push(Action::Go(View::Resonator(*id)));
                }
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_agenda_comeca_pelo_que_esta_aberto() {
        let b = |who: &str, start: i64, end: i64| ScheduledBanner { kind: BannerKind::Resonator, title: String::new(), featured: who.into(), rarity: 5, start, end: Some(end), version: "1.0".into(), phase: 1, rerun: false };
        let s = Schedule { banners: vec![b("Jiyan", 0, 10), b("Yinlin", 10, 20), b("Jinhsi", 20, 30), b("Jiyan", 30, 40), b("Changli", 50, 60)], ..Default::default() };
        let who: Vec<(&str, i64)> = order(&s, 25).into_iter().map(|b| (b.featured.as_str(), b.start)).collect();
        // Aberto, próximos na ordem, e só depois os que fecharam. Jiyan vale pelo próximo.
        assert_eq!(who, [("Jinhsi", 20), ("Jiyan", 30), ("Changli", 50), ("Yinlin", 10)]);
    }

    /// Só o arquivo de teste existe: ler não cria conta nenhuma.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn sem_conta_nao_cria_arquivo() {
        let dir = std::env::temp_dir().join("tethys-fontes-sem-conta");
        let p = Pulls::read(&dir).unwrap();
        assert!(p.total == 0 && p.last.is_none() && p.fives.is_empty());
        assert!(!tethys_sync::account::account_path(&dir).exists());
    }
}
