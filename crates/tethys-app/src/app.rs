//! Shell do TETHYS: barra lateral, uma view por vez com histórico, paleta Ctrl+K e barra de status.

use crate::archive::Archive;
use crate::sync_ctl::{SyncController, SyncStatus};
use crate::theme::{self, *};
use crate::views::{self, catalog::CatalogState, sources::SourcesState, weapons::WeaponsState, echoes::{EchoesState, MonstersState}};
use egui::{Align, Color32, Key, KeyboardShortcut, Layout, Modifiers, RichText, Sense, Stroke, Vec2};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tethys_sync::model::{Library, Manifest, ResonatorDetail, WeaponDetail};

// ---------------------------------------------------------------------------
// Navegação
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Section {
    Weapons,
    Echoes,
    Enemies,
    /// Time, builds e dano na mesma tela. Os três nomes antigos vêm de sessões guardadas.
    #[serde(alias = "Builds", alias = "Teams", alias = "Damage")]
    Calc,
    Convene,
    /// O Arquivo ([`View::Archive`]). Os nomes antigos vêm de sessões guardadas.
    #[serde(alias = "Factions", alias = "Regions", alias = "Timeline", alias = "Glossary")]
    Archive,
    /// Overlay de botões no jogo (só no app nativo: abre um processo à parte, como administrador).
    Overlay,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::Weapons => "Armas",
            Section::Echoes => "Echoes e Sonatas",
            Section::Enemies => "Inimigos",
            Section::Calc => "Oficina",
            Section::Convene => "Convene e pity",
            Section::Archive => "Arquivo",
            Section::Overlay => "Rotação ao vivo",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            // Ícones Lucide; desenhar com `theme::icons()`.
            Section::Weapons => theme::icon::SWORDS,
            Section::Echoes => theme::icon::AUDIO_WAVEFORM,
            Section::Enemies => theme::icon::SKULL,
            Section::Calc => theme::icon::SLIDERS,
            Section::Convene => theme::icon::GEM,
            Section::Archive => theme::icon::BOOK_OPEN,
            Section::Overlay => theme::icon::KEYBOARD,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    Home,
    Weapons,
    Weapon(u32),
    Echoes,
    Echo(u32),
    Monsters,
    Catalog,
    Resonator(u32),
    Sources,
    Settings,
    /// Soma da Mesa de farm de todos os Resonators marcados.
    Farm,
    /// Céu do Tethys em tela cheia.
    Sky,
    Section(Section),
    /// O que mudou em cada versão (o CHANGELOG embutido).
    News,
    /// Quem fala de quê, com este assunto aberto (o nome no endereço; vazio = o primeiro).
    Archive(String),
    /// Cabine da Náia: a conversa com a agente (só no Windows).
    Cabin,
}

impl View {
    /// A tela de verdade por trás de um endereço ou de uma sessão guardada.
    fn settle(self) -> Self {
        match self {
            // O Céu é o Início: os dois endereços levam à mesma tela.
            View::Sky => View::Home,
            View::Section(Section::Archive) => View::Archive(String::new()),
            View::Section(Section::Weapons) => View::Weapons,
            View::Section(Section::Echoes) => View::Echoes,
            View::Section(Section::Enemies) => View::Monsters,
            #[cfg(target_arch = "wasm32")]
            View::Section(Section::Overlay) | View::Cabin => View::Home,
            v => v,
        }
    }
}

/// Posição da tela na barra lateral (de cima para baixo), para a direção da transição.
/// Páginas de detalhe ficam logo abaixo da lista de onde vêm.
fn nav_order(v: &View) -> f32 {
    match v {
        View::Home => 0.0,
        View::Sky => 0.5,
        View::Catalog => 1.0,
        View::Resonator(_) => 1.5,
        View::Weapons => 2.0,
        View::Weapon(_) => 2.5,
        View::Echoes => 3.0,
        View::Echo(_) => 3.5,
        View::Monsters => 4.0,
        View::Farm => 5.0,
        View::Archive(_) => 6.0,
        View::Sources => 10.0,
        View::Settings => 11.0,
        View::News => 12.0,
        // A Oficina abre o menu.
        View::Section(Section::Calc) => -1.0,
        View::Cabin => -0.5,
        View::Section(s) => 20.0 + *s as u8 as f32,
    }
}

fn is_detail(v: &View) -> bool {
    matches!(v, View::Resonator(_) | View::Weapon(_) | View::Echo(_))
}

/// Céu do Tethys (o Início): tela cheia, sem a barra lateral fixa.
fn is_sky(v: &View) -> bool {
    matches!(v, View::Home | View::Sky)
}

/// O que as views pedem ao shell; aplicado depois do frame para não brigar com empréstimos.
#[derive(Debug, Clone)]
pub enum Action {
    Go(View),
    /// Vai para a tela sem reordenar Recentes (atalhos `[` e `]`).
    Switch(View),
    /// Troca a ficha aberta pela vizinha da lista (← →) sem empilhar no Voltar: ele continua
    /// levando à lista.
    Turn(View),
    /// Rotação ao vivo com este time escolhido.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    LiveTeam([Option<u32>; 3]),
    /// Pula para a seção `i` da página do Resonator (índice do card na barra lateral).
    JumpSection(usize),
    ToggleReduceMotion,
    ToggleSharpScenes,
    Back,
    Forward,
    ToggleFavorite(u32),
    Sync { force_assets: bool },
    /// Trocar a pasta do app (só no desktop).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    SetDataDir(PathBuf),
    OpenFolder(PathBuf),
    ToggleSidebar,
    OpenPalette,
    /// Echoes filtrados por uma Sonata.
    OpenSonata(u32),
    /// Inimigos com o painel de um inimigo aberto.
    OpenMonster(u32),
    /// Oficina, montando um time com este Resonator de principal.
    BuildTeam(u32),
    /// Oficina, com a build deste Resonator aberta.
    OpenBuild(u32),
    /// Oficina, com um time já completo (laço no Céu): principal e colegas.
    NewTeam(u32, Vec<u32>),
    /// A ficha de quem disse, no texto de onde a fala saiu.
    OpenText { id: u32, source: crate::archive::Source, title: String },
    /// Oficina, com esta arma na mão de quem a usa.
    TryWeapon(u32),
    /// Oficina, no time principal, com esta vaga à vista.
    OpenMain(usize),
    /// Põe a pessoa no time principal: na vaga dada ou na primeira livre. `from` é de onde o retrato
    /// dela parte.
    JoinTeam { id: u32, slot: Option<usize>, from: egui::Rect },
    /// Tira a pessoa do time principal.
    LeaveTeam(u32),
    /// Escala da interface escolhida pelo usuário (1.0 = automática pura).
    SetScale(f32),
    /// Atualização: verificar agora, aplicar a versão pronta (reinicia), ligar/desligar a
    /// verificação automática.
    CheckUpdate,
    ApplyUpdate,
    SetUpdateAuto(bool),
    /// Copia o endereço web da tela aberta (`route`).
    CopyLink,
    /// Cabine da Náia, com o assunto da tela aberta no campo.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    AskNaia,
}

/// Dados da pasta do app (`tethys.db`), já carregados.
///
/// As listas ficam em memória com índice por id (`Library::resonator(id)` etc.). As fichas saem
/// do banco na primeira consulta e ficam num cache por id. Um `Store` novo (depois de um sync ou
/// de trocar a pasta) começa com os caches vazios: é assim que eles são invalidados.
pub struct Store {
    pub data_dir: PathBuf,
    db: Option<rusqlite::Connection>,
    pub library: Option<Arc<Library>>,
    pub manifest: Option<Manifest>,
    pub error: Option<String>,
    /// Caminho do asset → imagem no banco (sha256 + tamanho original).
    assets: HashMap<String, tethys_sync::db::AssetRef>,
    /// Fichas por id, lidas sob demanda (`None` = o banco não tem essa ficha).
    details: RefCell<HashMap<u32, Option<Arc<ResonatorDetail>>>>,
    weapon_details: RefCell<HashMap<u32, Option<Arc<WeaponDetail>>>>,
    echo_details: RefCell<HashMap<u32, Option<Arc<tethys_sync::model::EchoDetail>>>>,
    /// Índice invertido material → quem usa (montado na primeira consulta).
    usage: RefCell<Option<Arc<HashMap<u32, Usage>>>>,
    /// Índice invertido das equipes: Resonator → quem o leva (montado na primeira consulta).
    calls: RefCell<Option<Arc<Calls>>>,
    /// O índice do Arquivo, e a montagem dele enquanto não fica pronto.
    archive: RefCell<Option<Arc<Archive>>>,
    archiving: RefCell<Option<crate::archive::Builder>>,
}

/// Assets pedidos com [`Store::gather`], por caminho. `None` enquanto não chegam.
pub type Shelf = Arc<Mutex<Option<HashMap<String, Vec<u8>>>>>;

/// Resonator → quem o leva na equipe.
pub type Calls = HashMap<u32, Vec<Call>>;

/// Um Resonator que leva outro na equipe dos guias oficiais.
#[derive(Clone, Debug)]
pub struct Call {
    /// Quem leva.
    pub by: u32,
    /// Vaga na equipe do guia mais curtido (0 ou 1) se for titular; `None` se não for.
    pub slot: Option<usize>,
    /// Alternativa de alguma vaga no guia mais curtido.
    pub alt: bool,
    /// Em quantos guias de `by` aparece, de `guides`.
    pub seen: u32,
    pub guides: u32,
}

impl Call {
    /// Fração dos guias de `by` que o levam (0–1).
    pub fn share(&self) -> f32 {
        if self.guides == 0 { 0.0 } else { self.seen as f32 / self.guides as f32 }
    }
}

/// Quem usa um material: Resonators (ascensão, habilidades, nós) e armas (ascensão).
#[derive(Default)]
pub struct Usage {
    pub resonators: Vec<u32>,
    pub weapons: Vec<u32>,
    /// Só quando a chave é uma arma: Resonators para quem o jogo a recomenda.
    pub recommended_by: Vec<u32>,
    /// Só quando a chave é uma arma: Resonators que a têm como 1ª recomendada.
    pub first_for: Vec<u32>,
}

impl Store {
    /// Arma assinatura de um Resonator, derivada só da fonte: a 1ª recomendada pelo jogo, se
    /// for 5★, o Resonator for 5★ e nenhum outro Resonator a tiver em 1º (armas padrão como
    /// "Gênese Esmeralda" vêm em 1º para vários e não contam).
    pub fn signature_weapon(&self, r: &tethys_sync::model::Resonator, d: &ResonatorDetail) -> Option<u32> {
        let lib = self.library.as_ref()?;
        let first = *d.recommended_weapons.first()?;
        let w = lib.weapons.iter().find(|w| w.id == first)?;
        let only_me = self.usage().get(&first).is_some_and(|u| u.first_for == [r.id]);
        (r.rarity == 5 && w.rarity == 5 && only_me).then_some(first)
    }
}

impl Store {
    pub fn load(data_dir: PathBuf) -> Self {
        let mut store = Self {
            data_dir,
            db: None,
            library: None,
            manifest: None,
            error: None,
            assets: HashMap::new(),
            details: RefCell::default(),
            weapon_details: RefCell::default(),
            echo_details: RefCell::default(),
            usage: RefCell::default(),
            calls: RefCell::default(),
            archive: RefCell::default(),
            archiving: RefCell::default(),
        };
        if let Err(e) = store.open() {
            store.error = Some(format!("{e:#}"));
        }
        store
    }

    fn open(&mut self) -> anyhow::Result<()> {
        // Pasta ainda no formato antigo (JSON): importa uma vez, sem rede.
        tethys_sync::import_legacy(&self.data_dir)?;
        let Some(db) = tethys_sync::db::open_read(&self.data_dir)? else { return Ok(()) };
        self.library = tethys_sync::db::load_library(&db)?.map(Arc::new);
        self.manifest = Some(tethys_sync::db::load_manifest(&db)?);
        self.assets = tethys_sync::db::asset_index(&db)?;
        self.db = Some(db);
        Ok(())
    }

    /// Quem mais usa cada material. Lê todas as fichas uma vez (só os custos que a fonte trouxe).
    pub fn usage(&self) -> Arc<HashMap<u32, Usage>> {
        if let Some(u) = self.usage.borrow().as_ref() {
            return u.clone();
        }
        let mut m: HashMap<u32, Usage> = HashMap::new();
        if let Some(lib) = self.library.clone() {
            for r in &lib.resonators {
                if let Some(d) = self.detail(r.id) {
                    let ids: BTreeSet<u32> = d
                        .ascension
                        .iter()
                        .flat_map(|a| &a.items)
                        .chain(d.skill_costs.iter().flat_map(|c| &c.items))
                        .chain(d.stat_nodes.iter().flat_map(|n| &n.cost))
                        .map(|i| i.id)
                        .collect();
                    for id in ids {
                        m.entry(id).or_default().resonators.push(r.id);
                    }
                    for w in &d.recommended_weapons {
                        m.entry(*w).or_default().recommended_by.push(r.id);
                    }
                    if let Some(w) = d.recommended_weapons.first() {
                        m.entry(*w).or_default().first_for.push(r.id);
                    }
                }
            }
            for w in &lib.weapons {
                if let Some(d) = self.weapon_detail(w.id) {
                    let ids: BTreeSet<u32> = d.ascension.iter().flat_map(|a| &a.items).map(|i| i.id).collect();
                    for id in ids {
                        m.entry(id).or_default().weapons.push(w.id);
                    }
                }
            }
        }
        let rc = Arc::new(m);
        *self.usage.borrow_mut() = Some(rc.clone());
        rc
    }

    /// Quem leva cada Resonator na equipe (guias oficiais da Kuro): titular, alternativa ou só
    /// citado em outros guias. Ordem: titulares primeiro, depois pela fração de guias.
    pub fn calls(&self) -> Arc<Calls> {
        if let Some(c) = self.calls.borrow().as_ref() {
            return c.clone();
        }
        let mut m: HashMap<u32, Vec<Call>> = HashMap::new();
        if let Some(lib) = self.library.clone() {
            for r in &lib.resonators {
                let Some(d) = self.detail(r.id) else { continue };
                let Some(t) = &d.team else { continue };
                let mut ids: Vec<u32> = t.presence.iter().map(|p| p.0).collect();
                for s in &t.slots {
                    ids.push(s.main);
                    ids.extend(&s.alternatives);
                }
                ids.sort_unstable();
                ids.dedup();
                for id in ids.into_iter().filter(|id| *id != r.id) {
                    let slot = t.slots.iter().position(|s| s.main == id);
                    let alt = t.slots.iter().any(|s| s.alternatives.contains(&id));
                    let seen = t.presence.iter().find(|p| p.0 == id).map_or(0, |p| p.1);
                    m.entry(id).or_default().push(Call { by: r.id, slot, alt, seen, guides: t.guides });
                }
            }
        }
        for v in m.values_mut() {
            v.sort_by(|a, b| b.slot.is_some().cmp(&a.slot.is_some()).then(b.share().total_cmp(&a.share())).then(b.seen.cmp(&a.seen)));
        }
        let rc = Arc::new(m);
        *self.calls.borrow_mut() = Some(rc.clone());
        rc
    }

    /// O banco tem este asset (na web, nem todo ícone vem no pacote).
    pub fn has_asset(&self, rel: &str) -> bool {
        self.assets.contains_key(rel)
    }

    /// URI de um asset do banco (`tethys://asset/<sha256>/<l>x<a>`), lido por `crate::assets`.
    /// O endereço é o conteúdo: depois de um sync, só as imagens que mudaram ganham URI nova.
    pub fn asset_uri(&self, rel: &str) -> String {
        match self.assets.get(rel) {
            Some(a) => crate::assets::uri(a),
            None => crate::assets::MISSING.to_owned(),
        }
    }

    /// Bytes originais de um asset, lidos na hora (para quem precisa do desenho e não da textura,
    /// como as figuras das constelações). `None` se o banco não tem o asset. Na web, só os emblemas das
    /// regiões ficam no banco: para o resto, [`Store::gather`].
    pub fn asset_bytes(&self, rel: &str) -> Option<Vec<u8>> {
        let a = self.assets.get(rel)?;
        tethys_sync::db::read_blob(self.db.as_ref()?, &a.sha256).ok().flatten()
    }

    /// Bytes originais de vários assets, que podem demorar: na web, vêm do pacote de imagens. Os que
    /// faltarem ficam de fora.
    pub fn gather(&self, ctx: &egui::Context, rels: Vec<String>) -> Shelf {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = ctx;
            let got = rels.into_iter().filter_map(|rel| self.asset_bytes(&rel).map(|b| (rel, b))).collect();
            Shelf::new(Mutex::new(Some(got)))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let out = Shelf::default();
            let slot = |rel: &str| tethys_sync::pack::find(self.db.as_ref()?, &self.assets.get(rel)?.sha256).ok().flatten();
            let (mut here, mut away) = (HashMap::new(), vec![]);
            for rel in rels {
                match (slot(&rel), self.asset_bytes(&rel)) {
                    (Some(s), _) => away.push((rel, s)),
                    (None, Some(b)) => drop(here.insert(rel, b)),
                    (None, None) => {}
                }
            }
            let (put, ctx) = (out.clone(), ctx.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let got = futures_util::future::join_all(away.into_iter().map(|(rel, s)| async move { Some((rel, crate::web::pack::bytes(&s).await.ok()?)) })).await;
                here.extend(got.into_iter().flatten());
                *put.lock().unwrap() = Some(here);
                ctx.request_repaint();
            });
            out
        }
    }

    /// Ficha lida do banco uma vez e guardada por id.
    fn cached<T>(&self, cache: &RefCell<HashMap<u32, Option<Arc<T>>>>, id: u32, read: fn(&rusqlite::Connection, u32) -> anyhow::Result<Option<T>>) -> Option<Arc<T>> {
        if let Some(hit) = cache.borrow().get(&id) {
            return hit.clone();
        }
        let v = self.db.as_ref().and_then(|db| read(db, id).ok().flatten()).map(Arc::new);
        cache.borrow_mut().insert(id, v.clone());
        v
    }

    pub fn detail(&self, id: u32) -> Option<Arc<ResonatorDetail>> {
        if let Some(hit) = self.details.borrow().get(&id) {
            return hit.clone();
        }
        let v = self.db.as_ref().and_then(|db| tethys_sync::db::load_detail(db, id).ok().flatten()).map(|mut d| {
            tethys_sync::encore::enrich_detail_from_raw(&mut d, &self.data_dir);
            Arc::new(d)
        });
        self.details.borrow_mut().insert(id, v.clone());
        v
    }

    /// Pré-carrega as fichas dos Resonators aos poucos, até `budget` por quadro. Abrir uma ficha
    /// custa ~2 ms no desktop (mais na web), e o Céu, a lista de pessoas da Oficina leem todas no
    /// mesmo quadro: sem isto, a primeira entrada nessas telas travava ~130 ms. Devolve `true`
    /// enquanto falta ficha.
    pub fn warm_details(&self, budget: std::time::Duration) -> bool {
        let Some(lib) = self.library.as_ref() else { return false };
        let t0 = web_time::Instant::now();
        let mut left = false;
        for r in &lib.resonators {
            if self.details.borrow().contains_key(&r.id) {
                continue;
            }
            if t0.elapsed() >= budget {
                left = true;
                break;
            }
            self.detail(r.id);
        }
        left
    }

    /// O índice do Arquivo, se já está montado ([`Store::warm_archive`]).
    pub fn archive(&self) -> Option<Arc<Archive>> {
        self.archive.borrow().clone()
    }

    /// Monta o índice do Arquivo aos poucos, até `budget` por quadro. Devolve `true` enquanto falta.
    pub fn warm_archive(&self, budget: std::time::Duration) -> bool {
        if self.archive.borrow().is_some() {
            return false;
        }
        let Some(mut b) = self.archiving.take().or_else(|| crate::archive::Builder::new(self)) else { return false };
        let t0 = web_time::Instant::now();
        while t0.elapsed() < budget {
            if let Some(done) = b.step(self) {
                *self.archive.borrow_mut() = Some(Arc::new(done));
                return false;
            }
        }
        *self.archiving.borrow_mut() = Some(b);
        true
    }

    pub fn weapon_detail(&self, id: u32) -> Option<Arc<WeaponDetail>> {
        self.cached(&self.weapon_details, id, tethys_sync::db::load_weapon_detail)
    }

    pub fn echo_detail(&self, id: u32) -> Option<Arc<tethys_sync::model::EchoDetail>> {
        self.cached(&self.echo_details, id, tethys_sync::db::load_echo_detail)
    }

    /// Materiais de EXP de um tipo (poções ou núcleos), do que dá mais EXP para o que dá menos.
    /// Vazio se a fonte de EXP (Nanoka) não entrou no último sync.
    pub fn exp_items(&self, kind: tethys_sync::model::ExpKind) -> Vec<(tethys_sync::model::ItemCost, u32)> {
        let Some(lib) = self.library.as_ref() else { return vec![] };
        let mut v: Vec<_> = lib
            .items
            .iter()
            .filter_map(|it| it.exp.filter(|e| e.kind == kind).map(|e| (tethys_sync::model::ItemCost { id: it.id, count: 0, rarity: it.rarity, icon: it.icon.clone() }, e.amount)))
            .collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        v
    }

    /// Item (material) pelo id.
    pub fn item(&self, id: u32) -> Option<&tethys_sync::model::Item> {
        self.library.as_ref()?.item(id)
    }

    pub fn assets_bytes(&self) -> u64 {
        self.manifest.as_ref().map(|m| m.assets.values().map(|a| a.bytes).sum()).unwrap_or(0)
    }
}

/// Contexto que cada view recebe.
pub struct Ctx<'a> {
    pub store: &'a Store,
    pub favorites: &'a BTreeSet<u32>,
    pub recent: &'a [u32],
    pub sync: &'a SyncStatus,
    /// Fontes complementares ligadas nas preferências do app.
    pub sync_sources: tethys_sync::SourceSet,
    pub actions: &'a mut Vec<Action>,
    /// Planos da Mesa de farm, por Resonator.
    pub farm: &'a mut views::farm::Plans,
    /// Instante em que a tela atual foi aberta pela navegação. Muda só quando se troca de tela
    /// dentro do app (nunca ao minimizar/restaurar ou trocar de janela): é o que dispara as
    /// animações de entrada.
    pub entered: f64,
    /// A tela atual foi aberta saindo da ficha deste Resonator (por voltar, pelo menu ou por um
    /// link): o Céu faz a volta para a estrela dele.
    pub came_from: Option<u32>,
}

// ---------------------------------------------------------------------------
// Estado persistido entre sessões
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Persisted {
    data_dir: Option<PathBuf>,
    view: Option<View>,
    sidebar_collapsed: bool,
    sidebar_width: Option<f32>,
    closed_groups: BTreeSet<String>,
    recent: Vec<u32>,
    favorites: BTreeSet<u32>,
    catalog: CatalogState,
    weapons: WeaponsState,
    echoes: EchoesState,
    monsters: MonstersState,
    reduce_motion: bool,
    /// Cenas em alta definição desligadas (padrão: ligadas).
    plain_scenes: bool,
    ui_scale: Option<f32>,
    farm: views::farm::Plans,
    sync_sources: tethys_sync::SourceSet,
    /// Última versão do app aberta (a tela Novidades abre sozinha quando ela muda).
    news_seen: Option<String>,
    /// Verificação automática de versão nova desligada (padrão: ligada).
    update_auto_off: bool,
    /// Com quem a agente fala (a chave não: mora no cofre do Windows).
    #[cfg(not(target_arch = "wasm32"))]
    agent: crate::agent::Prefs,
}

const STORAGE_KEY: &str = "tethys";

pub struct TethysApp {
    store: Store,
    updater: crate::updater::Updater,
    update_auto: bool,
    /// Falha ao aplicar a atualização (mostrada em Configurações).
    update_error: Option<String>,
    /// Aviso "versão pronta": (versão, quando apareceu) e a versão que você mandou para depois.
    update_prompt: Option<(String, f64)>,
    update_later: Option<String>,
    /// Endereço da tela na barra do navegador (`route`).
    route: crate::route::Sync,
    /// "Link copiado": quando e o texto do aviso.
    link_t0: (f64, String),
    data_dir_from_env: bool,
    sync: SyncController,
    view: View,
    back: Vec<View>,
    forward: Vec<View>,
    sidebar_collapsed: bool,
    /// Estado da sidebar antes de entrar no Céu do Tethys (restaurado ao sair).
    sidebar_before_sky: Option<bool>,
    /// Céu do Tethys: barra lateral aberta por cima do mapa (no Céu ela não ocupa espaço).
    sky_menu: bool,
    /// Tela estreita (celular): a barra lateral é uma gaveta por cima da tela, aberta pelo botão
    /// de menu do cabeçalho. No Céu a gaveta é o próprio `sky_menu`.
    drawer: bool,
    /// Cantos arredondados já pedidos ao Windows (DWM).
    native_edge: bool,
    sidebar_width: f32,
    sidebar_dragging: bool,
    closed_groups: BTreeSet<String>,
    recent: Vec<u32>,
    favorites: BTreeSet<u32>,
    catalog: CatalogState,
    weapons: WeaponsState,
    echoes: EchoesState,
    monsters: MonstersState,
    weapon_page: views::weapons::WeaponPage,
    sky_view: views::sky::SkyState,
    convene: views::convene::ConveneState,
    #[cfg(not(target_arch = "wasm32"))]
    overlay: views::overlay::OverlayState,
    calc: views::calc::CalcState,
    sources: SourcesState,
    settings: views::settings::State,
    page: views::resonator::PageState,
    archive: views::archive::ArchiveState,
    palette: Palette,
    actions: Vec<Action>,
    /// Transição entre abas: última tela desenhada e quando a atual entrou.
    shown_view: Option<View>,
    /// Tela desenhada antes da atual (o Céu anima a volta quando ela é a ficha de alguém).
    came_from: Option<View>,
    view_t0: f64,
    /// Direção da entrada: +1 vem de baixo, −1 de cima, 0 só fade (página de detalhe).
    view_dir: f32,
    /// Quando a barra lateral fixa começou a entrar (saindo do Céu).
    side_t0: f64,
    reduce_motion: bool,
    autoscroll: AutoScroll,
    /// Escala escolhida pelo usuário (Ctrl + / Ctrl − / Ctrl 0), multiplicada pela automática.
    ui_scale: f32,
    /// Quando a escala mudou por último (mostra o aviso "Interface 110%").
    scale_t0: f64,
    /// Escala automática em uso e a largura física (px) em que foi medida.
    auto: (f32, f32),
    /// Planos da Mesa de farm (salvos no conta.db).
    farm: views::farm::Plans,
    /// Últimos favoritos e planos gravados no conta.db (para gravar só quando mudam).
    saved_favorites: BTreeSet<u32>,
    saved_farm: views::farm::Plans,
    /// Fontes complementares ligadas (Configurações → Dados do jogo).
    sync_sources: tethys_sync::SourceSet,
    news: views::news::NewsState,
    /// A conversa com a Náia: anda com qualquer tela aberta.
    #[cfg(not(target_arch = "wasm32"))]
    chat: crate::agent::chat::Chat,
    #[cfg(not(target_arch = "wasm32"))]
    cabin: views::cabin::State,
}

/// Chaves no `user_kv` do conta.db.
const KEY_FAVORITES: &str = "favorites";
const KEY_FARM: &str = "farm_plans";

/// Escala automática pela largura da janela: telas grandes ganham densidade (texto, ícones e cards
/// maiores) em vez de só sobrar espaço. Degraus de 5% para não refazer o atlas de fontes a cada pixel.
/// A largura vem em pixels físicos (área × pixels por ponto do mesmo quadro), que não muda com o
/// zoom; assim trocar a escala não altera a medida e não há realimentação (o app piscava).
fn auto_scale(ctx: &egui::Context) -> f32 {
    let native = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.5);
    let w = ctx.content_rect().width() * ctx.pixels_per_point() / native;
    if !w.is_finite() || w <= 0.0 {
        return 1.0;
    }
    // Celular: texto e alvos de toque um pouco maiores (a escala padrão de 80% é pensada para
    // monitor a meio metro, não para a mão).
    if w < 600.0 {
        return 1.15;
    }
    ((w / 1560.0).clamp(1.0, 1.3) * 20.0).round() / 20.0
}

/// Escalas internas; na tela aparecem relativas ao padrão (0,8 = "100%"): 80% 90% 100% 110% 125%
/// 150% 175% 200%.
const SCALE_STEPS: [f32; 8] = [0.64, 0.72, 0.8, 0.88, 1.0, 1.2, 1.4, 1.6];
/// Escala padrão escolhida pelo usuário (Ctrl 0 volta a ela). Mostrada como 100%.
pub const DEFAULT_SCALE: f32 = 0.8;

/// Porcentagem mostrada ao usuário: relativa ao padrão (a escala 0,8 é "100%").
pub fn scale_pct(s: f32) -> f32 {
    s / DEFAULT_SCALE * 100.0
}

/// O próximo degrau para cima ou para baixo; `None` no fim da escala.
pub fn next_scale(now: f32, up: bool) -> Option<f32> {
    if up {
        SCALE_STEPS.into_iter().find(|s| *s > now + 0.01)
    } else {
        SCALE_STEPS.into_iter().rev().find(|s| *s < now - 0.01)
    }
}

/// Rolagem automática do botão do meio (como no Windows): clique solta o modo, que rola na direção
/// do ponteiro com velocidade proporcional à distância da âncora; segurar e arrastar rola até soltar.
#[derive(Default)]
struct AutoScroll {
    anchor: Option<egui::Pos2>,
    pressed_at: f64,
    held_far: bool,
}

impl AutoScroll {
    const DEAD: f32 = 12.0;

    fn run(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let (mid_pressed, mid_released, other, esc, pos, dt) = ctx.input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Middle),
                i.pointer.button_released(egui::PointerButton::Middle),
                i.pointer.button_pressed(egui::PointerButton::Primary) || i.pointer.button_pressed(egui::PointerButton::Secondary),
                i.key_pressed(Key::Escape),
                i.pointer.latest_pos(),
                i.stable_dt.min(0.05),
            )
        });
        if mid_pressed {
            if self.anchor.is_some() {
                self.anchor = None;
            } else if let Some(p) = pos {
                *self = AutoScroll { anchor: Some(p), pressed_at: now, held_far: false };
            }
        }
        let Some(anchor) = self.anchor else { return };
        if other || esc {
            self.anchor = None;
            return;
        }
        let Some(p) = pos else { return };
        let d = p - anchor;
        if d.length() > Self::DEAD * 2.0 {
            self.held_far = true;
        }
        // Segurou e arrastou (ou segurou bastante): soltar encerra.
        if mid_released && (self.held_far || now - self.pressed_at > 0.35) {
            self.anchor = None;
            return;
        }
        let speed = |x: f32| {
            let m = (x.abs() - Self::DEAD).max(0.0);
            x.signum() * (m * 6.0 + m * m * 0.08)
        };
        let v = egui::vec2(speed(d.x), speed(d.y));
        if v != Vec2::ZERO {
            ctx.input_mut(|i| i.smooth_scroll_delta -= v * dt);
        }
        ctx.set_cursor_icon(match (v.x != 0.0, v.y) {
            (true, _) => egui::CursorIcon::AllScroll,
            (false, y) if y < 0.0 => egui::CursorIcon::ResizeNorth,
            (false, y) if y > 0.0 => egui::CursorIcon::ResizeSouth,
            _ => egui::CursorIcon::AllScroll,
        });
        // Âncora: círculo com setas, a seta da direção atual acesa.
        let pt = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("autoscroll")));
        pt.circle(anchor, 14.0, theme::with_alpha(PANEL, 0.92), Stroke::new(1.0, LINE_STRONG));
        pt.circle_filled(anchor, 2.5, MUTED);
        let tri = |dir: Vec2, on: bool| {
            let tip = anchor + dir * 10.0;
            let side = egui::vec2(-dir.y, dir.x) * 3.5;
            let base = anchor + dir * 6.0;
            pt.add(egui::Shape::convex_polygon(vec![tip, base + side, base - side], if on { SKY } else { MUTED }, Stroke::NONE));
        };
        tri(egui::vec2(0.0, -1.0), v.y < 0.0);
        tri(egui::vec2(0.0, 1.0), v.y > 0.0);
        tri(egui::vec2(-1.0, 0.0), v.x < 0.0);
        tri(egui::vec2(1.0, 0.0), v.x > 0.0);
        ctx.request_repaint();
    }
}

/// `--view catalog | sources | resonator:<id>` abre direto numa tela.
fn start_view_from_args() -> Option<View> {
    let args: Vec<String> = std::env::args().collect();
    let v = args.iter().position(|a| a == "--view").and_then(|i| args.get(i + 1))?;
    match v.split_once(':') {
        Some(("resonator", id)) => id.parse().ok().map(View::Resonator),
        Some(("catalog", _)) => Some(View::Catalog),
        Some(("weapon", id)) => id.parse().ok().map(View::Weapon),
        Some(("echo", id)) => id.parse().ok().map(View::Echo),
        Some(("archive", key)) => Some(View::Archive(key.to_owned())),
        _ => match v.as_str() {
            "catalog" => Some(View::Catalog),
            "sources" => Some(View::Sources),
            "settings" => Some(View::Settings),
            "news" => Some(View::News),
            "cabin" => Some(View::Cabin),
            "farm" => Some(View::Farm),
            "archive" => Some(View::Archive(String::new())),
            "home" => Some(View::Home),
            "sky" => Some(View::Sky),
            "weapons" => Some(View::Weapons),
            "echoes" => Some(View::Echoes),
            "convene" => Some(View::Section(Section::Convene)),
            "monsters" => Some(View::Monsters),
            "calc" | "teams" | "builds" => Some(View::Section(Section::Calc)),
            "overlay" => Some(View::Section(Section::Overlay)),
            _ => None,
        },
    }
}

#[derive(Default)]
struct Palette {
    open: bool,
    query: String,
    selected: usize,
    /// Índice em `Kind::SCOPES` (0 = tudo).
    scope: usize,
    /// A seleção mudou pelo teclado: rolar a lista até ela.
    follow: bool,
    opened_at: f64,
}

/// Tipo de resultado da busca global.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Resonator,
    Weapon,
    Echo,
    Sonata,
    Monster,
    Archive,
    Command,
}

impl Kind {
    /// Escopos das abas da busca (None = tudo).
    const SCOPES: [Option<Kind>; 8] = [None, Some(Kind::Resonator), Some(Kind::Weapon), Some(Kind::Echo), Some(Kind::Sonata), Some(Kind::Monster), Some(Kind::Archive), Some(Kind::Command)];
    fn title(self) -> &'static str {
        match self {
            Kind::Resonator => "Resonators",
            Kind::Weapon => "Armas",
            Kind::Echo => "Echoes",
            Kind::Sonata => "Sonatas",
            Kind::Monster => "Inimigos",
            Kind::Archive => "Arquivo",
            Kind::Command => "Comandos",
        }
    }
    fn one(self) -> &'static str {
        match self {
            Kind::Resonator => "Resonator",
            Kind::Weapon => "Arma",
            Kind::Echo => "Echo",
            Kind::Sonata => "Sonata",
            Kind::Monster => "Inimigo",
            Kind::Archive => "Assunto",
            Kind::Command => "Comando",
        }
    }
    /// Prefixo que fixa o escopo direto no texto ("a:" armas…).
    fn prefix(self) -> &'static str {
        match self {
            Kind::Resonator => "r:",
            Kind::Weapon => "a:",
            Kind::Echo => "e:",
            Kind::Sonata => "s:",
            Kind::Monster => "i:",
            Kind::Archive => "q:",
            Kind::Command => ">",
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Kind::Resonator => theme::icon::USERS,
            Kind::Weapon => theme::icon::SWORDS,
            Kind::Echo => theme::icon::AUDIO_WAVEFORM,
            Kind::Sonata => theme::icon::AUDIO_WAVEFORM,
            Kind::Monster => theme::icon::SKULL,
            Kind::Archive => theme::icon::BOOK_OPEN,
            Kind::Command => theme::icon::HAMMER,
        }
    }
}

/// Pontua o quanto `q` casa com o nome; devolve também o trecho casado (em caracteres) para destacar.
fn match_score(q: &str, name: &str, alt: Option<&str>) -> Option<(i32, Option<(usize, usize)>)> {
    let n = views::fold(name);
    let qn = q.chars().count();
    if let Some(b) = n.find(q) {
        let start = n[..b].chars().count();
        let word = start == 0 || n[..b].ends_with([' ', '-', ':', '(', '\'']);
        let s = if start == 0 { 1000 } else if word { 760 } else { 520 } - n.chars().count() as i32;
        return Some((s, Some((start, start + qn))));
    }
    if let Some(a) = alt.map(views::fold).filter(|a| a.contains(q)) {
        return Some((300 - a.chars().count() as i32, None));
    }
    // Siglas e digitação aproximada: as letras da busca aparecem em ordem no nome.
    let mut it = n.chars();
    if q.chars().filter(|c| !c.is_whitespace()).all(|c| it.any(|x| x == c)) {
        return Some((100 - n.chars().count() as i32, None));
    }
    None
}

impl TethysApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let p: Persisted = cc.storage.and_then(|s| eframe::get_value(s, STORAGE_KEY)).unwrap_or_default();
        // TETHYS_DATA_DIR (dev/testes) vence a pasta salva nas preferências.
        let env_dir = std::env::var_os("TETHYS_DATA_DIR").filter(|v| !v.is_empty()).map(PathBuf::from);
        let data_dir_from_env = env_dir.is_some();
        let data_dir = env_dir.or(p.data_dir).unwrap_or_else(tethys_sync::default_data_dir);
        let _ = std::fs::create_dir_all(&data_dir);
        let store = Store::load(data_dir);
        crate::assets::install(&cc.egui_ctx, &store.data_dir);
        crate::scene::init(&store.data_dir);
        crate::scene::set_sharp(!p.plain_scenes);
        // Favoritos e planos de farm moram no conta.db; os que ainda estavam no app.ron entram lá
        // na primeira abertura.
        crate::user::init(&cc.egui_ctx, &store.data_dir);
        let favorites = crate::user::get_or_seed(&cc.egui_ctx, KEY_FAVORITES, p.favorites.clone());
        let farm = crate::user::get_or_seed(&cc.egui_ctx, KEY_FARM, p.farm.clone());
        // Página aberta por um link do céu (`#ceu?...`): começa no Céu, que lê o resto do link.
        let linked = views::sky::link::opened_with_link().then_some(View::Home);
        // Versão nova desde a última abertura (atualizou): começa em Novidades, com o que mudou
        // desde a versão anterior marcado. Primeira abertura de todas (sem biblioteca) não.
        let news_since = views::news::opened_after_update(p.news_seen.as_deref(), store.library.is_some());
        let explicit = start_view_from_args().or(linked);
        let initial_view = explicit.or(news_since.is_some().then_some(View::News)).or(p.view).unwrap_or(View::Home).settle();
        let (sidebar_collapsed, sidebar_before_sky) = (p.sidebar_collapsed, None);
        let updater = crate::updater::Updater::start(&cc.egui_ctx, !p.update_auto_off, store.data_dir.clone());
        let app = Self {
            updater,
            update_auto: !p.update_auto_off,
            update_error: None,
            update_prompt: None,
            update_later: None,
            route: Default::default(),
            link_t0: (-10.0, String::new()),
            sources: Default::default(),
            settings: views::settings::State::new(
                &store.data_dir,
                #[cfg(not(target_arch = "wasm32"))]
                p.agent,
            ),
            #[cfg(not(target_arch = "wasm32"))]
            chat: crate::agent::chat::Chat::open(&store.data_dir),
            #[cfg(not(target_arch = "wasm32"))]
            cabin: Default::default(),
            store,
            data_dir_from_env,
            sync: SyncController::default(),
            view: initial_view,
            back: vec![],
            forward: vec![],
            sidebar_collapsed,
            sidebar_before_sky,
            sky_menu: false,
            drawer: false,
            native_edge: false,
            sidebar_width: p.sidebar_width.unwrap_or(232.0).clamp(crate::sidebar::MIN_W, crate::sidebar::MAX_W),
            sidebar_dragging: false,
            closed_groups: p.closed_groups,
            recent: p.recent,
            saved_favorites: favorites.clone(),
            favorites,
            catalog: p.catalog,
            weapons: p.weapons,
            echoes: p.echoes,
            monsters: p.monsters,
            weapon_page: Default::default(),
            sky_view: Default::default(),
            convene: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            overlay: Default::default(),
            calc: Default::default(),
            page: Default::default(),
            archive: Default::default(),
            palette: Palette::default(),
            actions: vec![],
            shown_view: None,
            came_from: None,
            view_t0: 0.0,
            view_dir: 0.0,
            side_t0: -10.0,
            reduce_motion: p.reduce_motion,
            saved_farm: farm.clone(),
            farm,
            sync_sources: p.sync_sources,
            news: views::news::NewsState::opened_since(news_since.flatten()),
            autoscroll: AutoScroll::default(),
            ui_scale: p.ui_scale.unwrap_or(DEFAULT_SCALE).clamp(SCALE_STEPS[0], SCALE_STEPS[SCALE_STEPS.len() - 1]),
            scale_t0: -10.0,
            auto: (1.0, 0.0),
        };
        // O zoom do teclado é nosso (combina com a escala automática).
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // Primeira execução: sem biblioteca na pasta do app → sincroniza sozinho.
        if app.store.library.is_none() {
            app.sync.start(app.store.data_dir.clone(), false, app.sync_sources, cc.egui_ctx.clone());
        }
        app
    }

    /// Endereço da tela aberta (`#resonator/yangyang`); `None` no Início/Céu.
    fn route_hash(&self) -> Option<String> {
        crate::route::encode(&self.view, self.store.library.as_deref(), self.echoes.sonata, self.monsters.selected, self.calc.open_id())
    }

    /// Barra de endereço (web) ou `--link` (desktop): abre a tela pedida e mantém o endereço em dia.
    fn sync_route(&mut self) {
        let want = self.route_hash();
        let Some(r) = self.route.frame(want, self.store.library.as_deref()) else { return };
        self.actions.push(match r {
            crate::route::Route::View(v) => Action::Go(v),
            crate::route::Route::Monster(id) => Action::OpenMonster(id),
            crate::route::Route::Sonata(id) => Action::OpenSonata(id),
            crate::route::Route::Build(id) => Action::OpenBuild(id),
        });
    }

    fn transition_view(&mut self, next: View) -> View {
        std::mem::replace(&mut self.view, next.settle())
    }

    /// Conta trocada por uma importada: relê favoritos, planos e o que as telas guardaram dela.
    fn reload_account(&mut self, ctx: &egui::Context) {
        // Uma resposta no meio leria uma conta e mudaria a outra.
        #[cfg(not(target_arch = "wasm32"))]
        self.chat.halt();
        crate::user::forget(ctx);
        crate::user::init(ctx, &self.store.data_dir);
        self.favorites = crate::user::get(ctx, KEY_FAVORITES).unwrap_or_default();
        self.farm = crate::user::get(ctx, KEY_FARM).unwrap_or_default();
        self.saved_favorites = self.favorites.clone();
        self.saved_farm = self.farm.clone();
        self.convene = Default::default();
        self.calc = Default::default();
        self.sky_view = Default::default();
        crate::roster::forget(ctx);
    }

    fn go(&mut self, v: View) {
        // De fora, o Arquivo volta no assunto em que ficou.
        let v = match v.settle() {
            View::Archive(key) if key.is_empty() && !matches!(self.view, View::Archive(_)) => View::Archive(self.archive.last.clone()),
            v => v,
        };
        // Clicar no Resonator aberto (ex.: o item dele em Recentes) volta ao topo da página.
        if v == self.view && matches!(v, View::Resonator(_)) {
            self.page.request_top();
        }
        if let View::Resonator(id) = v {
            self.recent.retain(|r| *r != id);
            self.recent.insert(0, id);
            self.recent.truncate(5);
            if v != self.view {
                self.page.open_top();
            }
        }
        if v != self.view {
            let prev = self.transition_view(v);
            self.back.push(prev);
            self.forward.clear();
        }
    }

    fn apply_actions(&mut self, ctx: &egui::Context) {
        for a in std::mem::take(&mut self.actions) {
            // A gaveta (celular) fecha em qualquer navegação; abrir/fechar é o ToggleSidebar.
            if !matches!(a, Action::ToggleSidebar | Action::ToggleReduceMotion | Action::ToggleSharpScenes | Action::ToggleFavorite(_) | Action::LeaveTeam(_)) {
                self.drawer = false;
            }
            match a {
                Action::Go(v) => {
                    self.sky_menu = false;
                    self.go(v)
                }
                Action::ToggleReduceMotion => self.reduce_motion = !self.reduce_motion,
                Action::ToggleSharpScenes => crate::scene::set_sharp(!crate::scene::sharp()),
                Action::JumpSection(i) => self.page.jump_index(i, ctx.input(|i| i.time)),
                Action::Switch(v) => {
                    if v != self.view {
                        let prev = self.transition_view(v);
                        self.back.push(prev);
                        self.forward.clear();
                    }
                }
                Action::Turn(v) => {
                    self.transition_view(v);
                }
                #[cfg(target_arch = "wasm32")]
                Action::LiveTeam(_) => {}
                #[cfg(not(target_arch = "wasm32"))]
                Action::LiveTeam(team) => {
                    self.overlay.set_team(ctx, &self.store.data_dir, team);
                    self.go(View::Section(Section::Overlay));
                }
                Action::Back => {
                    if let Some(v) = self.back.pop() {
                        let prev = self.transition_view(v);
                        self.forward.push(prev);
                    }
                }
                Action::Forward => {
                    if let Some(v) = self.forward.pop() {
                        let prev = self.transition_view(v);
                        self.back.push(prev);
                    }
                }
                Action::ToggleFavorite(id) => {
                    if !self.favorites.remove(&id) {
                        self.favorites.insert(id);
                    }
                }
                Action::Sync { force_assets } => self.sync.start(self.store.data_dir.clone(), force_assets, self.sync_sources, ctx.clone()),
                Action::SetDataDir(dir) => {
                    let _ = std::fs::create_dir_all(&dir);
                    self.data_dir_from_env = false;
                    self.store = Store::load(dir);
                    self.sources = Default::default();
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        self.chat.halt();
                        self.chat = crate::agent::chat::Chat::open(&self.store.data_dir);
                        self.cabin = Default::default();
                    }
                    self.settings = views::settings::State::new(
                        &self.store.data_dir,
                        #[cfg(not(target_arch = "wasm32"))]
                        std::mem::take(&mut self.settings.agent.prefs),
                    );
                    // URIs são o conteúdo (sha256): texturas iguais seguem válidas na pasta nova.
                    crate::assets::refresh(ctx, &self.store.data_dir);
                    crate::scene::init(&self.store.data_dir);
                    // Favoritos e planos são da conta desta pasta; pasta sem eles herda os atuais.
                    crate::user::init(ctx, &self.store.data_dir);
                    self.favorites = crate::user::get_or_seed(ctx, KEY_FAVORITES, std::mem::take(&mut self.favorites));
                    self.farm = crate::user::get_or_seed(ctx, KEY_FARM, std::mem::take(&mut self.farm));
                    self.saved_favorites = self.favorites.clone();
                    self.saved_farm = self.farm.clone();
                    self.updater.set_data_dir(self.store.data_dir.clone());
                    if self.store.library.is_none() {
                        self.sync.start(self.store.data_dir.clone(), false, self.sync_sources, ctx.clone());
                    }
                }
                Action::OpenFolder(dir) => {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                }
                // No Céu a barra só existe por cima do mapa: o atalho abre/fecha esse menu.
                Action::ToggleSidebar if is_sky(&self.view) => self.sky_menu = !self.sky_menu,
                Action::ToggleSidebar if theme::compact(ctx) => self.drawer = !self.drawer,
                Action::ToggleSidebar => self.sidebar_collapsed = !self.sidebar_collapsed,
                Action::OpenPalette => {
                    // Reabre no último escopo usado; a busca começa vazia.
                    self.palette = Palette { open: true, scope: self.palette.scope, opened_at: ctx.input(|i| i.time), ..Default::default() };
                }
                Action::OpenSonata(id) => {
                    self.echoes.sonata = Some(id);
                    self.echoes.sonatas_open = false;
                    self.go(View::Echoes);
                }
                Action::OpenText { id, source, title } => {
                    self.go(View::Resonator(id));
                    self.page.open_text(source, title);
                }
                Action::OpenMonster(id) => {
                    self.monsters.selected = Some(id);
                    self.go(View::Monsters);
                }
                Action::NewTeam(main, mates) => {
                    self.calc.open_team(ctx, &self.store, main, &mates);
                    self.sky_menu = false;
                    self.go(View::Section(Section::Calc));
                }
                Action::OpenBuild(id) => {
                    self.calc.open(ctx, &self.store, id);
                    self.sky_menu = false;
                    self.go(View::Section(Section::Calc));
                }
                Action::BuildTeam(id) => {
                    self.calc.new_team(ctx, &self.store, id);
                    self.sky_menu = false;
                    self.go(View::Section(Section::Calc));
                }
                Action::TryWeapon(id) => {
                    self.calc.try_weapon(ctx, &self.store, id);
                    self.sky_menu = false;
                    self.go(View::Section(Section::Calc));
                }
                Action::OpenMain(slot) => {
                    self.calc.open_star(ctx, &self.store, slot);
                    self.sky_menu = false;
                    self.go(View::Section(Section::Calc));
                }
                Action::JoinTeam { id, slot, from } => {
                    if self.calc.join(ctx, &self.store, id, slot) {
                        views::crew::takeoff(ctx, id, from);
                    }
                }
                Action::LeaveTeam(id) => {
                    self.calc.leave(ctx, &self.store, id);
                }
                Action::SetScale(s) => {
                    self.ui_scale = s;
                    self.scale_t0 = ctx.input(|i| i.time);
                }
                Action::CheckUpdate => self.updater.check_now(),
                Action::ApplyUpdate => {
                    if let Err(e) = self.updater.apply(ctx) {
                        self.update_error = Some(format!("{e:#}"));
                    }
                }
                Action::SetUpdateAuto(on) => {
                    self.update_auto = on;
                    self.updater.set_auto(on);
                }
                #[cfg(target_arch = "wasm32")]
                Action::AskNaia => {}
                #[cfg(not(target_arch = "wasm32"))]
                Action::AskNaia if self.view == View::Cabin => self.cabin.focus(),
                #[cfg(not(target_arch = "wasm32"))]
                Action::AskNaia => {
                    self.cabin.ask_about(self.subject());
                    self.go(View::Cabin);
                }
                Action::CopyLink => {
                    let hash = self.route_hash().unwrap_or_default();
                    ctx.copy_text(crate::route::url(&hash));
                    self.link_t0 = (ctx.input(|i| i.time), format!("Link copiado  ·  {}", crate::route::url(&hash)));
                }
            }
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // A aba do overlay está esperando uma tecla: ela não é um atalho do app.
        #[cfg(not(target_arch = "wasm32"))]
        if ctx.data(|d| d.get_temp::<u64>(egui::Id::unique(views::overlay::CAPTURING))).is_some_and(|p| p + 2 >= ctx.cumulative_pass_nr()) {
            return;
        }
        let ctrl = |k| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let alt = |k| KeyboardShortcut::new(Modifiers::ALT, k);
        ctx.input_mut(|i| {
            if i.consume_shortcut(&ctrl(Key::K)) {
                self.actions.push(Action::OpenPalette);
            }
            #[cfg(not(target_arch = "wasm32"))]
            if i.consume_shortcut(&ctrl(Key::J)) {
                self.actions.push(Action::AskNaia);
            }
            if i.consume_shortcut(&ctrl(Key::B)) {
                self.actions.push(Action::ToggleSidebar);
            }
            if i.consume_shortcut(&alt(Key::ArrowLeft)) || i.pointer.button_pressed(egui::PointerButton::Extra1) {
                self.actions.push(Action::Back);
            }
            if i.consume_shortcut(&alt(Key::ArrowRight)) || i.pointer.button_pressed(egui::PointerButton::Extra2) {
                self.actions.push(Action::Forward);
            }
            if i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::S)) {
                self.actions.push(Action::Sync { force_assets: false });
            }
            // Escala da interface: Ctrl + / Ctrl − / Ctrl 0 (e Ctrl + roda do mouse).
            // Um mesmo toque pode chegar como tecla E como zoom (ou repetir): no máximo um degrau
            // a cada 200 ms, venha de onde vier.
            let mut step: i32 = 0;
            let plus = i.consume_shortcut(&ctrl(Key::Plus)) | i.consume_shortcut(&ctrl(Key::Equals));
            let minus = i.consume_shortcut(&ctrl(Key::Minus));
            let z = i.zoom_delta();
            if plus {
                step = 1;
            } else if minus {
                step = -1;
            } else if i.modifiers.command && (z - 1.0).abs() > 0.001 {
                step = if z > 1.0 { 1 } else { -1 };
            }
            if i.time - self.scale_t0 < 0.2 {
                step = 0;
            }
            if i.consume_shortcut(&ctrl(Key::Num0)) {
                self.actions.push(Action::SetScale(DEFAULT_SCALE));
            }
            if step != 0 {
                // Degrau mais próximo (escalas salvas na grade antiga também andam certo).
                let cur = (0..SCALE_STEPS.len()).min_by(|a, b| (SCALE_STEPS[*a] - self.ui_scale).abs().total_cmp(&(SCALE_STEPS[*b] - self.ui_scale).abs())).unwrap_or(2) as i32;
                let next = (cur + step).clamp(0, SCALE_STEPS.len() as i32 - 1) as usize;
                self.actions.push(Action::SetScale(SCALE_STEPS[next]));
            }
        });
    }

    /// `sky`: abertura do menu no Céu (a barra abre sempre expandida; o recolhido é da barra fixa).
    fn sidebar(&mut self, ui: &mut egui::Ui, st: &SyncStatus, sky: Option<f32>) {
        let mut expanded = false;
        let state = crate::sidebar::SidebarState {
            // Menu do Céu e gaveta do celular abrem sempre expandidos.
            collapsed: if sky.is_some() || theme::compact(ui.ctx()) { &mut expanded } else { &mut self.sidebar_collapsed },
            width: &mut self.sidebar_width,
            closed_groups: &mut self.closed_groups,
            dragging: &mut self.sidebar_dragging,
        };
        let dock = match self.view {
            View::Resonator(id) => self.page.dock(id),
            _ => None,
        };
        // Arma e Echo abertos: card "Aberto agora" com o progresso que a página publicou.
        let (p, read) = ui.ctx().data(|d| d.get_temp::<(f32, f32)>(egui::Id::unique(views::OPEN_SCROLL))).unwrap_or((0.0, 0.0));
        let open = self.store.library.as_ref().and_then(|lib| match self.view {
            View::Weapon(id) => lib.weapon(id).map(|w| crate::sidebar::OpenNow {
                title: views::loc(&w.name).to_string(),
                sub: format!("{} · {}", "★".repeat(w.rarity as usize), views::weapon(lib, w.weapon_type_id).map(|t| views::loc(&t.name)).unwrap_or("Arma")),
                icon: w.icon.clone(),
                tint: theme::rarity_gradient(w.rarity).0,
                p,
                read,
            }),
            View::Echo(id) => lib.echo(id).map(|e| {
                let el = e.element_id.and_then(|x| views::element(lib, x));
                crate::sidebar::OpenNow {
                    title: views::loc(&e.name).to_string(),
                    // Curto para caber no card da barra lateral; o ícone já diz que é um Echo.
                    sub: format!("Classe {} · {}", e.class + 1, el.map(|x| views::loc(&x.name)).unwrap_or("—")),
                    icon: e.icon.clone(),
                    tint: el.map(|x| element_color(&x.key)).unwrap_or(VIOLET),
                    p,
                    read,
                }
            }),
            _ => None,
        });
        let farm_n = self.farm.values().filter(|p| p.tracked).count();
        // Quando o aviso flutuante "Versão pronta" está na tela, o rodapé da barra mantém o sync
        // sem duplicar o mesmo cartão; ao clicar "Depois", ele se recolhe para cá.
        let card_open = matches!(
            self.updater.status(),
            crate::updater::Status::Ready(ref v) if self.update_later.as_deref() != Some(v.as_str())
        );
        let update = (!card_open).then(|| self.updater.status().footer()).flatten();
        crate::sidebar::show(ui, state, &self.store, &self.favorites, &self.recent, farm_n, &self.view, dock, open, st, update, sky, &mut self.actions);
    }

    /// Abertura do menu do Céu neste quadro (0–1), pelo botão Menu ou Ctrl+B. A barra é uma coluna de
    /// verdade: o céu (e os controles dele) se reposicionam ao lado dela, sem véu nem nada por cima.
    fn sky_menu_k(&self, ctx: &egui::Context) -> f32 {
        let k = ctx.animate_bool_with_time(egui::Id::unique("sky_menu_k"), self.sky_menu, if self.reduce_motion { 0.0 } else { 0.7 });
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::sidebar::MENU_K), k));
        if k > 0.0 && k < 1.0 {
            ctx.request_repaint();
        }
        k
    }

    /// O botão Menu do Céu (área só do tamanho dele: o céu segue recebendo gestos em volta). Com a barra
    /// abrindo, ele entra no rodapé dela e fecha dali: nada fica solto no céu.
    fn sky_chrome(&mut self, ctx: &egui::Context, central: egui::Rect, st: &SyncStatus, k: f32) {
        // A barra empurra o céu; o botão parte sempre da borda da janela.
        let window = egui::Rect::from_min_max(egui::pos2(ctx.content_rect().left(), central.top()), central.max);
        let dock = crate::sidebar::sky_dock_rect(window);
        ctx.data_mut(|d| {
            let key = egui::Id::unique(crate::sidebar::DOCK_RECT);
            if k <= 0.0 {
                d.insert_temp(key, dock);
            } else {
                d.remove::<egui::Rect>(key);
            }
        });
        let btn = crate::sidebar::sky_dock_btn(window, k);
        let size = if k < 0.5 { dock.size() } else { btn.size() };
        let mut clicked = false;
        egui::Area::new(egui::Id::unique("sky_dock")).order(egui::Order::Middle).fixed_pos(btn.min).constrain(false).show(ctx, |ui| {
            ui.set_min_size(size);
            clicked = crate::sidebar::sky_dock(ui, &self.store, st, btn, k, &mut self.actions);
        });
        if clicked {
            self.sky_menu = !self.sky_menu;
        } else if self.sky_menu && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.sky_menu = false;
        }
    }

    /// Celular: a barra lateral como gaveta. Desliza da borda esquerda por cima da tela, com um
    /// véu escuro no resto; tocar no véu, Esc ou navegar fecham. No Céu ela é o menu do Céu.
    fn drawer_overlay(&mut self, ctx: &egui::Context, st: &SyncStatus, on_sky: bool) {
        let open = if on_sky { self.sky_menu } else { self.drawer };
        let k = ctx.animate_bool_with_time(egui::Id::unique("drawer_k"), open, if self.reduce_motion { 0.0 } else { 0.26 });
        if k <= 0.0 {
            return;
        }
        let screen = ctx.content_rect();
        let close = |s: &mut Self| {
            s.drawer = false;
            s.sky_menu = false;
        };
        if open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            close(self);
        }
        let mut hit_scrim = false;
        egui::Area::new(egui::Id::unique("drawer")).order(egui::Order::Foreground).fixed_pos(screen.min).constrain(false).show(ctx, |ui| {
            ui.set_min_size(screen.size());
            ui.set_max_size(screen.size());
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha((150.0 * k) as u8));
            // A gaveta entra pela animação de entrada da barra fixa (fundo e conteúdo juntos).
            let enter = crate::motion::ease_out(k);
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::sidebar::ENTER_K), if self.reduce_motion { 1.0 } else { enter }));
            ui.multiply_opacity(if self.reduce_motion { k } else { 1.0 });
            // A gaveta deixa sempre uma faixa do véu à vista (para fechar com um toque).
            let keep = self.sidebar_width;
            self.sidebar_width = keep.min((screen.width() * 0.84).max(crate::sidebar::MIN_W));
            self.sidebar(ui, st, None);
            if !self.sidebar_dragging {
                self.sidebar_width = keep;
            }
            // O resto da tela é o véu: tocar fecha.
            let rest = ui.available_rect_before_wrap();
            hit_scrim = ui.interact(rest, egui::Id::unique("drawer_scrim"), Sense::click()).clicked();
        });
        // A gaveta não é lugar de pouso do avatar nem do "Aberto agora".
        ctx.data_mut(|d| {
            d.remove::<egui::Rect>(egui::Id::unique(crate::views::resonator::DOCK_SLOT));
            d.remove::<egui::Rect>(egui::Id::unique(crate::motion::OPEN_SLOT));
        });
        if hit_scrim {
            close(self);
        }
        if k < 1.0 {
            ctx.request_repaint();
        }
    }

    // -----------------------------------------------------------------------
    // Cabeçalho da view: voltar/avançar, breadcrumb, busca global
    // -----------------------------------------------------------------------
    fn header(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        egui::Panel::top("header")
            .exact_size(44.0)
            .frame(egui::Frame::new().fill(SHELL).stroke(Stroke::new(1.0, LINE)).inner_margin(egui::Margin { left: S3 as i8, right: 0, top: 0, bottom: 0 }))
            .show(ui, |ui| {
                // Área livre da barra: arrastar move a janela, duplo clique maximiza.
                let bar = ui.max_rect();
                {
                    let line = egui::Rect::from_min_max(egui::pos2(bar.left() - S3, bar.bottom() - 1.0), egui::pos2(bar.right(), bar.bottom()));
                    let half = egui::Rect::from_min_max(line.min, egui::pos2(line.center().x, line.max.y));
                    theme::gradient(ui.painter(), half, theme::with_alpha(SKY, 0.0), theme::with_alpha(SKY, 0.35), true);
                    let half2 = egui::Rect::from_min_max(egui::pos2(line.center().x, line.min.y), line.max);
                    theme::gradient(ui.painter(), half2, theme::with_alpha(VIOLET, 0.35), theme::with_alpha(VIOLET, 0.0), true);
                }
                let drag = ui.interact(bar, egui::Id::unique("titlebar"), Sense::click_and_drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag.double_clicked() && !cfg!(target_arch = "wasm32") {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                ui.horizontal_centered(|ui| {
                    let nav = |ui: &mut egui::Ui, glyph: &str, enabled: bool, tip: &str| -> bool {
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() && enabled, 0.12);
                        ui.painter().rect_filled(r, R_CONTROL, theme::with_alpha(STAR, 0.06 * hov));
                        let color = if enabled { theme::mix(MUTED, STAR, hov) } else { theme::with_alpha(FAINT, 0.5) };
                        theme::paint_icon(ui.painter(), r.center(), glyph, 16.0, color);
                        // "Voltar (Alt+←)" → texto + teclas.
                        let (text, keys) = match tip.split_once(" (") {
                            Some((t, k)) => (t, Some(k.trim_end_matches(')'))),
                            None => (tip, None),
                        };
                        enabled && views::action_tip(resp, text, keys).clicked()
                    };
                    let compact = theme::compact(&ctx);
                    if compact {
                        // Celular: o menu (gaveta) no lugar da barra lateral.
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::click());
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || self.drawer, 0.12);
                        ui.painter().rect_filled(r, R_CONTROL, theme::with_alpha(STAR, 0.06 * hov));
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, theme::icon::PANEL_LEFT_OPEN, egui::FontId::new(18.0, theme::icons()), theme::mix(MUTED, STAR, hov));
                        if views::action_tip(resp, "Menu", Some("Ctrl+B")).clicked() {
                            self.actions.push(Action::ToggleSidebar);
                        }
                    }
                    if nav(ui, theme::icon::ARROW_LEFT, !self.back.is_empty(), "Voltar (Alt+←)") {
                        self.actions.push(Action::Back);
                    }
                    if !compact && nav(ui, theme::icon::ARROW_RIGHT, !self.forward.is_empty(), "Avançar (Alt+→)") {
                        self.actions.push(Action::Forward);
                    }
                    ui.add_space(S2);
                    let crumbs: Vec<(String, Option<View>)> = match &self.view {
                        View::Home => vec![("Céu do Tethys".into(), None)],
                        View::Weapons => vec![("Armas".into(), None)],
                        View::Weapon(id) => vec![
                            ("Armas".into(), Some(View::Weapons)),
                            (self.store.library.as_ref().and_then(|l| l.weapon(*id)).map(|w| views::loc(&w.name).to_string()).unwrap_or_else(|| format!("#{id}")), None),
                        ],
                        View::Echoes => vec![("Echoes".into(), None)],
                        View::Echo(id) => vec![
                            ("Echoes".into(), Some(View::Echoes)),
                            (self.store.library.as_ref().and_then(|l| l.echo(*id)).map(|w| views::loc(&w.name).to_string()).unwrap_or_else(|| format!("#{id}")), None),
                        ],
                        View::Monsters => vec![("Inimigos".into(), None)],
                        View::Catalog => vec![("Resonators".into(), None)],
                        View::Resonator(id) => vec![
                            ("Resonators".into(), Some(View::Catalog)),
                            (views::resonator_name(&self.store, *id).unwrap_or_else(|| format!("#{id}")), None),
                        ],
                        View::Sources => vec![("Fontes de dados".into(), None)],
                        View::Settings => vec![("Configurações".into(), None)],
                        View::News => vec![("Novidades".into(), None)],
                        View::Farm => vec![("Plano de farm".into(), None)],
                        View::Archive(_) => vec![("Arquivo".into(), None)],
                        View::Cabin => vec![("Cabine da Náia".into(), None)],
                        View::Sky => vec![("Céu do Tethys".into(), None)],
                        View::Section(s) => vec![(s.title().into(), None)],
                    };
                    // Celular: só a última migalha (o voltar leva à anterior), cortada com "…" antes
                    // da lupa.
                    let crumbs = if compact { crumbs.into_iter().last().into_iter().collect() } else { crumbs };
                    // O botão que leva esta tela à conversa.
                    let naia = !cfg!(target_arch = "wasm32") && self.view != View::Cabin;
                    if compact {
                        let text = crumbs.first().map(|c| c.0.clone()).unwrap_or_default();
                        let w = (ui.available_width() - if naia { 72.0 } else { 36.0 } - S4 - S3).max(40.0);
                        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::hover());
                        views::text_elided(ui.painter(), egui::pos2(r.left(), r.center().y - 9.0), &text, egui::FontId::new(FS_CONTROL + 1.0, theme::strong()), STAR, w);
                    }
                    for (i, (text, target)) in crumbs.into_iter().enumerate().filter(|_| !compact) {
                        if i > 0 {
                            ui.label(RichText::new("/").color(FAINT));
                        }
                        match target {
                            Some(v) => {
                                if ui.link(RichText::new(text).color(MUTED)).clicked() {
                                    self.actions.push(Action::Go(v));
                                }
                            }
                            None => {
                                ui.label(RichText::new(text).color(STAR));
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        // Botões de janela: fechar, maximizar/restaurar, minimizar
                        let wbtn = |ui: &mut egui::Ui, glyph: &str, danger: bool| -> bool {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(46.0, 44.0), Sense::click());
                            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
                            let bg = if danger { Color32::from_rgb(196, 43, 28) } else { CONTROL };
                            ui.painter().rect_filled(r, 0.0, theme::with_alpha(bg, hov));
                            theme::paint_icon(ui.painter(), r.center(), glyph, 15.0, theme::mix(MUTED, STAR, hov));
                            resp.clicked()
                        };
                        // Na web a janela é a aba do navegador: sem botões de janela.
                        if cfg!(target_arch = "wasm32") {
                            ui.add_space(S4);
                        } else {
                            if wbtn(ui, theme::icon::X, true) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if wbtn(ui, if maximized { theme::icon::COPY } else { theme::icon::SQUARE }, false) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                            }
                            if wbtn(ui, theme::icon::MINUS, false) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                            }
                            ui.add_space(S3);
                        }
                        // Busca global (no celular, só a lupa).
                        if compact {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::click());
                            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                            ui.painter().rect_filled(r, R_CONTROL, theme::with_alpha(STAR, 0.06 * hov));
                            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, theme::icon::SEARCH, egui::FontId::new(17.0, theme::icons()), theme::mix(MUTED, STAR, hov));
                            if views::action_tip(resp, "Buscar Resonators, armas, Echoes", Some("Ctrl+K")).clicked() {
                                self.actions.push(Action::OpenPalette);
                            }
                            if naia && nav(ui, theme::icon::COMPASS, true, "Perguntar à Náia (Ctrl+J)") {
                                self.actions.push(Action::AskNaia);
                            }
                            return;
                        }
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(330.0, 30.0), Sense::click());
                        let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
                        ui.painter().rect_filled(r, R_PANEL, theme::mix(BASE, PANEL, hov));
                        ui.painter().rect_stroke(r, R_PANEL, Stroke::new(1.0, theme::mix(LINE_STRONG, theme::with_alpha(SKY, 0.5), hov)), egui::StrokeKind::Inside);
                        let g = ui.painter().layout_job(theme::ic(theme::icon::SEARCH, "Buscar Resonators, armas, Echoes…", FS_CONTROL, Some(theme::mix(FAINT, TEXT, hov))));
                        ui.painter().galley(egui::pos2(r.left() + S3, r.center().y - g.size().y / 2.0), g, TEXT);
                        let kr = egui::Rect::from_center_size(r.right_center() - Vec2::new(32.0, 0.0), Vec2::new(50.0, 18.0));
                        ui.painter().rect_filled(kr, R_CONTROL, CONTROL);
                        ui.painter().text(kr.center(), egui::Align2::CENTER_CENTER, "Ctrl K", egui::FontId::monospace(FS_LABEL - 1.0), MUTED);
                        if resp.clicked() {
                            self.actions.push(Action::OpenPalette);
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.add_space(S2);
                        if naia && nav(ui, theme::icon::COMPASS, true, "Perguntar à Náia (Ctrl+J)") {
                            self.actions.push(Action::AskNaia);
                        }
                    });
                });
            });
    }

    /// O assunto da tela aberta, para a conversa com a Náia. Tela sem assunto próprio não tem.
    #[cfg(not(target_arch = "wasm32"))]
    fn subject(&self) -> Option<String> {
        let lib = self.store.library.as_deref()?;
        Some(match &self.view {
            View::Resonator(id) => format!("a ficha de {}", views::loc(&lib.resonator(*id)?.name)),
            View::Weapon(id) => format!("a arma {}", views::loc(&lib.weapon(*id)?.name)),
            View::Echo(id) => format!("o eco {}", views::loc(&lib.echo(*id)?.name)),
            View::Farm => "o plano de farm".into(),
            View::Archive(key) => {
                let a = self.store.archive();
                match a.as_ref().and_then(|a| a.subjects.iter().find(|s| s.key == *key)) {
                    Some(s) => format!("{}, no Arquivo", s.name),
                    None => "o Arquivo".into(),
                }
            }
            View::Section(Section::Convene) => "o Convene".into(),
            View::Section(Section::Calc) => match self.calc.open_id().and_then(|id| lib.resonator(id)) {
                Some(r) => format!("a build de {}", views::loc(&r.name)),
                None => "o time na Oficina".into(),
            },
            _ => return None,
        })
    }

    /// Aviso rápido no topo quando a escala muda ("Interface 110% · Ctrl 0 volta ao padrão").
    fn scale_toast(&self, ctx: &egui::Context) {
        let text = format!("Interface {:.0}%  ·  ajuste da tela {:.0}%  ·  Ctrl 0 volta ao padrão (100%)", scale_pct(self.ui_scale), self.auto.0 * 100.0);
        Self::toast(ctx, self.scale_t0, &text);
        Self::toast(ctx, self.link_t0.0, &self.link_t0.1);
    }

    /// Aviso "versão pronta" no canto de baixo à direita: aparece quando o download termina, com
    /// "Atualizar agora" (reinicia na mesma tela) e "Depois" (some nesta sessão; o card do rodapé
    /// da barra lateral continua, e fechar o app aplica a versão).
    fn update_card(&mut self, ctx: &egui::Context) {
        let crate::updater::Status::Ready(v) = self.updater.status() else {
            self.update_prompt = None;
            return;
        };
        if self.update_later.as_deref() == Some(v.as_str()) {
            return;
        }
        let now = ctx.input(|i| i.time);
        if self.update_prompt.as_ref().is_none_or(|(pv, _)| *pv != v) {
            self.update_prompt = Some((v.clone(), now));
        }
        let t0 = self.update_prompt.as_ref().map_or(now, |p| p.1);
        let k = if theme::reduced(ctx) { 1.0 } else { crate::motion::ease_out(crate::motion::progress(ctx, t0, crate::motion::SETTLE)) };
        if k < 1.0 {
            ctx.request_repaint();
        }
        let screen = ctx.content_rect();
        let w = 340.0;
        let pos = egui::pos2(screen.right() - w - S5, screen.bottom() - S5 + 12.0 * (1.0 - k));
        let mut act: Option<bool> = None;
        egui::Area::new(egui::Id::unique("update_card")).order(egui::Order::Foreground).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(pos).show(ctx, |ui| {
            ui.multiply_opacity(k);
            egui::Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.0, theme::with_alpha(STAR, 0.3)))
                .corner_radius(R_PANEL)
                .inner_margin(egui::Margin::same(S4 as i8))
                .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(120) })
                .show(ui, |ui| {
                    ui.set_width(w - 2.0 * S4);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let tag = ui.painter().layout_no_wrap("Atualização".to_owned(), egui::FontId::monospace(FS_LABEL - 1.5), MUTED);
                            let (tr, _) = ui.allocate_exact_size(egui::vec2(tag.size().x + 14.0, 20.0), egui::Sense::hover());
                            ui.painter().rect(tr, 10.0, CONTROL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
                            ui.painter().galley(tr.center() - tag.size() / 2.0, tag, MUTED);
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.label(theme::title(format!("Versão {v} pronta"), FS_CONTROL + 2.0));
                            });
                        });
                    });
                    ui.add_space(S1);
                    ui.label(egui::RichText::new("Já baixada. O app fecha e abre de novo na mesma tela, em cerca de um segundo; sua conta é copiada antes.").size(FS_LABEL).color(MUTED));
                    ui.add_space(S3);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = S2;
                        if views::pill(ui, "Atualizar agora", views::Btn::Primary, true).clicked() {
                            act = Some(true);
                        }
                        let later = views::pill(ui, "Depois", views::Btn::Ghost, true);
                        if views::action_tip(later, "Some até a próxima abertura. Ao fechar o app, a versão nova entra sozinha.", None).clicked() {
                            act = Some(false);
                        }
                    });
                });
        });
        match act {
            Some(true) => self.actions.push(Action::ApplyUpdate),
            Some(false) => self.update_later = Some(v),
            None => {}
        }
    }

    /// Aviso de 1,6 s no topo da janela (mesmo desenho para escala e "link copiado").
    fn toast(ctx: &egui::Context, t0: f64, text: &str) {
        let age = ctx.input(|i| i.time) - t0;
        if !(0.0..1.6).contains(&age) {
            return;
        }
        ctx.request_repaint();
        let a = (((1.6 - age) / 0.3).min(age / 0.12)).clamp(0.0, 1.0) as f32;
        let text = text.to_owned();
        let screen = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("scale_toast")));
        let g = p.layout_no_wrap(text, egui::FontId::proportional(FS_CONTROL), theme::with_alpha(STAR, a));
        let r = egui::Rect::from_center_size(egui::pos2(screen.center().x, screen.top() + 70.0), g.size() + Vec2::new(28.0, 14.0));
        p.rect(r, R_PANEL, theme::with_alpha(PANEL, 0.95 * a), Stroke::new(1.0, theme::with_alpha(LINE_STRONG, a)), egui::StrokeKind::Inside);
        p.galley(r.min + Vec2::new(14.0, 7.0), g, STAR);
    }

    /// Janela sem moldura maximizada cobre o monitor inteiro, inclusive atrás da barra de tarefas.
    /// Reserva (em pontos) a parte da janela que fica fora da área de trabalho, para nada ser cortado.
    fn taskbar_insets(ctx: &egui::Context) -> [f32; 4] {
        // Área de conteúdo (inner): a moldura externa inclui a borda invisível de redimensionar,
        // que no Windows passa ~8 px da tela quando maximizada e criava um "padding" em volta.
        let (maximized, outer) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().inner_rect));
        let (true, Some(outer)) = (maximized, outer) else { return [0.0; 4] };
        let ppp = ctx.pixels_per_point();
        let Some([l, t, r, b]) = work_area_at(outer.center().x * ppp, outer.center().y * ppp) else { return [0.0; 4] };
        [
            ((l as f32 - outer.left() * ppp) / ppp).max(0.0),
            ((t as f32 - outer.top() * ppp) / ppp).max(0.0),
            ((outer.right() * ppp - r as f32) / ppp).max(0.0),
            ((outer.bottom() * ppp - b as f32) / ppp).max(0.0),
        ]
    }

    /// Borda da janela sem moldura: cantos arredondados do Windows 11 (pedidos ao DWM uma vez, sem
    /// a borda colorida do sistema) e um contorno fino do tema por cima de tudo, acompanhando o
    /// raio dos cantos. Maximizada, a janela vai de ponta a ponta, sem contorno.
    fn window_edge(&mut self, ctx: &egui::Context) {
        // Na web a página ocupa a aba toda: sem moldura de janela.
        if cfg!(target_arch = "wasm32") {
            return;
        }
        if !self.native_edge {
            self.native_edge = round_window_corners();
        }
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
            return;
        }
        let r = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::unique("window_edge")));
        p.rect_stroke(r.shrink(0.5), 8.0, Stroke::new(1.0, theme::with_alpha(LINE_STRONG, 0.9)), egui::StrokeKind::Inside);
    }

    /// Bordas de redimensionar da janela sem moldura.
    fn resize_edges(&self, ctx: &egui::Context) {
        if cfg!(target_arch = "wasm32") || ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        use egui::{CursorIcon as C, ResizeDirection as D};
        let rect = ctx.content_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
        let m = 5.0;
        let (l, r, t, b) = (pos.x - rect.left() < m, rect.right() - pos.x < m, pos.y - rect.top() < m, rect.bottom() - pos.y < m);
        let dir = match (l, r, t, b) {
            (true, _, true, _) => Some((D::NorthWest, C::ResizeNorthWest)),
            (_, true, true, _) => Some((D::NorthEast, C::ResizeNorthEast)),
            (true, _, _, true) => Some((D::SouthWest, C::ResizeSouthWest)),
            (_, true, _, true) => Some((D::SouthEast, C::ResizeSouthEast)),
            (true, _, _, _) => Some((D::West, C::ResizeWest)),
            (_, true, _, _) => Some((D::East, C::ResizeEast)),
            (_, _, true, _) => Some((D::North, C::ResizeNorth)),
            (_, _, _, true) => Some((D::South, C::ResizeSouth)),
            _ => None,
        };
        if let Some((d, c)) = dir {
            ctx.set_cursor_icon(c);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
            }
        }
    }

    // -----------------------------------------------------------------------
    // Paleta de comandos (véu translúcido)
    // -----------------------------------------------------------------------
    fn palette(&mut self, ctx: &egui::Context) {
        if !self.palette.open {
            return;
        }
        struct Entry {
            kind: Kind,
            label: String,
            /// Nome em inglês (também buscável).
            alt: Option<String>,
            sub: String,
            icon: Option<String>,
            round: bool,
            color: Color32,
            action: Action,
            score: i32,
            hl: Option<(usize, usize)>,
        }
        let entry = |kind, label: &str, sub: String, action| Entry {
            kind,
            label: label.to_string(),
            alt: None,
            sub,
            icon: None,
            round: false,
            color: MUTED,
            action,
            score: 0,
            hl: None,
        };
        // --- índice: tudo vem da biblioteca sincronizada ---
        let mut entries: Vec<Entry> = vec![
            entry(Kind::Command, "Início", "Ir para".into(), Action::Go(View::Home)),
            entry(Kind::Command, "Céu do Tethys", "Ir para · mapa de equipes, farm e armas".into(), Action::Go(View::Sky)),
            entry(Kind::Command, "Resonators", "Ir para · catálogo".into(), Action::Go(View::Catalog)),
            entry(Kind::Command, "Armas", "Ir para · catálogo".into(), Action::Go(View::Weapons)),
            entry(Kind::Command, "Echoes e Sonatas", "Ir para · catálogo".into(), Action::Go(View::Echoes)),
            entry(Kind::Command, "Inimigos", "Ir para · catálogo".into(), Action::Go(View::Monsters)),
            entry(Kind::Command, "Fontes de dados", "Ir para".into(), Action::Go(View::Sources)),
            entry(Kind::Command, "Configurações", "Ir para · agente, aparência, dados, conta e atualizações".into(), Action::Go(View::Settings)),
            entry(Kind::Command, "Novidades", "Ir para · o que mudou em cada versão".into(), Action::Go(View::News)),
            entry(Kind::Command, "Plano de farm", "Ir para · materiais que faltam".into(), Action::Go(View::Farm)),
            entry(Kind::Command, "Arquivo", "Ir para · quem fala de cada pessoa, lugar e termo".into(), Action::Go(View::Archive(String::new()))),
            entry(Kind::Command, "Oficina", "Ir para · time, builds e dano golpe por golpe".into(), Action::Go(View::Section(Section::Calc))),
            entry(Kind::Command, "Equipes", "Ir para · os times, na Oficina".into(), Action::Go(View::Section(Section::Calc))),
            entry(Kind::Command, "Builds", "Ir para · armas e ecos, na Oficina".into(), Action::Go(View::Section(Section::Calc))),
            entry(Kind::Command, "Calculadora de dano", "Ir para · o dano do time, na Oficina".into(), Action::Go(View::Section(Section::Calc))),
            #[cfg(not(target_arch = "wasm32"))]
            entry(Kind::Command, "Rotação ao vivo", "Ir para · overlay com os botões que você aperta no jogo".into(), Action::Go(View::Section(Section::Overlay))),
            #[cfg(not(target_arch = "wasm32"))]
            entry(Kind::Command, "Cabine da Náia", "Ir para · conversar com a agente · Ctrl+J".into(), Action::Go(View::Cabin)),
            entry(Kind::Command, "Sincronizar agora", "Ctrl+Shift+S".into(), Action::Sync { force_assets: false }),
            entry(
                Kind::Command,
                "Copiar link desta tela",
                match self.route_hash() {
                    Some(h) => format!("Endereço da versão web · {h}"),
                    None => "Endereço da versão web".into(),
                },
                Action::CopyLink,
            ),
            entry(Kind::Command, "Abrir pasta do app", "Explorer".into(), Action::OpenFolder(self.store.data_dir.clone())),
            entry(Kind::Command, "Recolher/expandir barra lateral", "Ctrl+B".into(), Action::ToggleSidebar),
            entry(
                Kind::Command,
                "Aumentar interface",
                format!("Ctrl + · agora {:.0}%", scale_pct(self.ui_scale)),
                Action::SetScale(next_scale(self.ui_scale, true).unwrap_or(self.ui_scale)),
            ),
            entry(
                Kind::Command,
                "Diminuir interface",
                format!("Ctrl − · agora {:.0}%", scale_pct(self.ui_scale)),
                Action::SetScale(next_scale(self.ui_scale, false).unwrap_or(self.ui_scale)),
            ),
            entry(Kind::Command, "Tamanho padrão da interface", "Ctrl 0 · 100%".into(), Action::SetScale(DEFAULT_SCALE)),
            entry(
                Kind::Command,
                if self.reduce_motion { "Reduzir movimento: desligar" } else { "Reduzir movimento: ligar" },
                "Preferência".into(),
                Action::ToggleReduceMotion,
            ),
        ];
        // Na web não há pasta para abrir.
        if cfg!(target_arch = "wasm32") {
            entries.retain(|e| !matches!(e.action, Action::OpenFolder(_)));
        }
        let en = |l: &tethys_sync::model::Localized| l.get("en").filter(|e| e.as_str() != views::loc(l)).cloned();
        if let Some(lib) = &self.store.library {
            for r in &lib.resonators {
                let el = views::element(lib, r.element_id);
                let wt = views::weapon(lib, r.weapon_type_id).map(|w| views::loc(&w.name)).unwrap_or("—");
                let fav = if self.favorites.contains(&r.id) { " · favorito" } else { "" };
                entries.push(Entry {
                    alt: en(&r.name),
                    icon: r.icon.clone(),
                    round: true,
                    color: el.map(|e| element_color(&e.key)).unwrap_or(MUTED),
                    ..entry(
                        Kind::Resonator,
                        views::loc(&r.name),
                        format!("{} · {} · {wt}{fav}", "★".repeat(r.rarity as usize), el.map(|e| views::loc(&e.name)).unwrap_or("—")),
                        Action::Go(View::Resonator(r.id)),
                    )
                });
            }
            for w in &lib.weapons {
                let wt = views::weapon(lib, w.weapon_type_id).map(|t| views::loc(&t.name)).unwrap_or("—");
                entries.push(Entry {
                    alt: en(&w.name),
                    icon: w.icon.clone(),
                    color: theme::rarity_gradient(w.rarity).0,
                    ..entry(Kind::Weapon, views::loc(&w.name), format!("{} · {wt}", "★".repeat(w.rarity as usize)), Action::Go(View::Weapon(w.id)))
                });
            }
            for e in &lib.echoes {
                let el = e.element_id.and_then(|x| views::element(lib, x));
                entries.push(Entry {
                    alt: en(&e.name),
                    icon: e.icon.clone(),
                    color: el.map(|x| element_color(&x.key)).unwrap_or(MUTED),
                    ..entry(
                        Kind::Echo,
                        views::loc(&e.name),
                        format!("Classe {} · {} · {}", e.class + 1, el.map(|x| views::loc(&x.name)).unwrap_or("—"), views::plural(e.sonatas.len(), "Sonata", "Sonatas")),
                        Action::Go(View::Echo(e.id)),
                    )
                });
            }
            for s in &lib.sonatas {
                let n = lib.echoes.iter().filter(|e| e.sonatas.contains(&s.id)).count();
                let pcs: Vec<String> = s.effects.iter().filter_map(|f| f.pieces).map(|p| p.to_string()).collect();
                let pcs = if pcs.is_empty() { String::new() } else { format!(" · {} peças", pcs.join("/")) };
                entries.push(Entry {
                    alt: en(&s.name),
                    icon: s.icon.clone(),
                    round: true,
                    color: SKY,
                    ..entry(Kind::Sonata, views::loc(&s.name), format!("{}{pcs}", views::plural(n, "Echo", "Echoes")), Action::OpenSonata(s.id))
                });
            }
            // A fonte repete variantes com mesmo nome e imagem: um resultado por grupo.
            let mut seen: Vec<(&tethys_sync::model::Localized, &Option<String>)> = vec![];
            for m in &lib.monsters {
                if seen.iter().any(|(n, i)| *n == &m.name && *i == &m.icon) {
                    continue;
                }
                seen.push((&m.name, &m.icon));
                entries.push(Entry {
                    alt: en(&m.name),
                    icon: m.icon.clone(),
                    color: ROSE,
                    ..entry(Kind::Monster, views::loc(&m.name), format!("{} · Classe {}", views::loc(&m.element_name), m.class), Action::OpenMonster(m.id))
                });
            }
        }

        // Os assuntos do Arquivo que não são pessoas: elas já estão nos Resonators.
        for s in self.store.archive().iter().flat_map(|a| &a.subjects).filter(|s| s.theme != crate::archive::Theme::Person) {
            entries.push(Entry {
                color: SKY,
                ..entry(Kind::Archive, &s.name, format!("{} · {}", s.theme.title(), views::plural(s.voices.len(), "voz", "vozes")), Action::Go(View::Archive(s.key.clone())))
            });
        }

        // --- escopo: aba escolhida ou prefixo digitado ("a: lux") ---
        let raw = self.palette.query.trim_start().to_string();
        let mut scope = Kind::SCOPES[self.palette.scope.min(Kind::SCOPES.len() - 1)];
        let mut text = raw.as_str();
        for k in Kind::SCOPES.iter().flatten() {
            if let Some(rest) = views::fold(text).strip_prefix(k.prefix()).map(|r| r.len()) {
                scope = Some(*k);
                text = &text[text.len() - rest..];
                break;
            }
        }
        let q = views::fold(text.trim());
        let in_scope = |k: Kind| scope.is_none_or(|s| s == k);
        let mut counts = [0usize; Kind::SCOPES.len()];
        let mut hits: Vec<Entry> = vec![];
        if q.is_empty() {
            // Sem texto: recentes primeiro, depois favoritos, depois comandos.
            let recent: Vec<u32> = self.recent.clone();
            for e in entries {
                let id = match e.action {
                    Action::Go(View::Resonator(id)) => Some(id),
                    _ => None,
                };
                let boost = match id {
                    Some(id) if recent.contains(&id) => Some(2000 - recent.iter().position(|r| *r == id).unwrap_or(0) as i32),
                    Some(id) if self.favorites.contains(&id) => Some(1000),
                    _ if e.kind == Kind::Command => Some(500),
                    _ if scope.is_some() => Some(0),
                    _ => None,
                };
                if let Some(b) = boost {
                    if in_scope(e.kind) {
                        hits.push(Entry { score: b, ..e });
                    }
                }
            }
        } else {
            for e in entries {
                if let Some((s, hl)) = match_score(&q, &e.label, e.alt.as_deref()) {
                    let slot = Kind::SCOPES.iter().position(|k| *k == Some(e.kind)).unwrap_or(0);
                    counts[slot] += 1;
                    counts[0] += 1;
                    if in_scope(e.kind) {
                        hits.push(Entry { score: s, hl, ..e });
                    }
                }
            }
        }
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(a.label.cmp(&b.label)));
        // Em "tudo", agrupa por tipo na ordem do melhor resultado de cada grupo; até 5 por grupo.
        if scope.is_none() {
            let mut order: Vec<Kind> = vec![];
            for h in &hits {
                if !order.contains(&h.kind) {
                    order.push(h.kind);
                }
            }
            // Por índice: o resultado tirado não pode deixar um vazio que outro grupo pegue.
            let mut slots: Vec<Option<Entry>> = hits.into_iter().map(Some).collect();
            let mut grouped = vec![];
            for k in order {
                let mut taken = 0;
                for slot in slots.iter_mut() {
                    if taken < 5 && slot.as_ref().is_some_and(|h| h.kind == k) {
                        grouped.extend(slot.take());
                        taken += 1;
                    }
                }
            }
            hits = grouped;
        } else {
            hits.truncate(60);
        }
        let n = hits.len();
        if self.palette.selected >= n {
            self.palette.selected = n.saturating_sub(1);
        }

        let mut close = false;
        let store = &self.store;
        let now = ctx.input(|i| i.time);
        let appear = (((now - self.palette.opened_at) / 0.14) as f32).clamp(0.0, 1.0);
        if appear < 1.0 {
            ctx.request_repaint();
        }
        let modal = egui::Modal::new(egui::Id::unique("palette"))
            .backdrop_color(Color32::from_black_alpha(150))
            .frame(egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINE_STRONG)).corner_radius(R_PANEL).inner_margin(0))
            .show(ctx, |ui| {
                ui.multiply_opacity(views::ease_in_out_cubic(appear));
                ui.set_width(640.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                // --- campo ---
                egui::Frame::new().inner_margin(egui::Margin { left: S4 as i8, right: S4 as i8, top: S3 as i8, bottom: S2 as i8 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(theme::icon::SEARCH).family(theme::icons()).size(19.0).color(SKY));
                        let te = ui.add(
                            egui::TextEdit::singleline(&mut self.palette.query)
                                .hint_text("Buscar no arquivo…   r: a: e: s: i: >")
                                .desired_width(f32::INFINITY)
                                .font(egui::FontId::proportional(FS_PANEL_TITLE))
                                .frame(egui::Frame::NONE),
                        );
                        te.request_focus();
                        if te.changed() {
                            self.palette.selected = 0;
                        }
                    });
                });
                // --- abas de escopo (Tab / Shift+Tab alternam) ---
                ui.input_mut(|i| {
                    let ns = Kind::SCOPES.len();
                    if i.consume_key(Modifiers::SHIFT, Key::Tab) {
                        self.palette.scope = (self.palette.scope + ns - 1) % ns;
                        self.palette.selected = 0;
                    } else if i.consume_key(Modifiers::NONE, Key::Tab) {
                        self.palette.scope = (self.palette.scope + 1) % ns;
                        self.palette.selected = 0;
                    }
                });
                egui::Frame::new().inner_margin(egui::Margin { left: S4 as i8, right: S4 as i8, top: 0, bottom: S2 as i8 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (i, k) in Kind::SCOPES.iter().enumerate() {
                            let on = scope == *k;
                            let name = k.map(Kind::title).unwrap_or("Tudo");
                            let label = if q.is_empty() { name.to_string() } else { format!("{name} {}", counts[i]) };
                            let g = ui.painter().layout_no_wrap(label, egui::FontId::proportional(FS_LABEL), if on { STAR } else { MUTED });
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 18.0, 24.0), Sense::click());
                            let hov = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.1);
                            let p = ui.painter();
                            if on {
                                p.rect(r, 12, theme::with_alpha(SKY, 0.16), Stroke::new(1.0, theme::with_alpha(SKY, 0.6)), egui::StrokeKind::Inside);
                            } else {
                                p.rect_filled(r, 12, theme::with_alpha(STAR, 0.05 * hov));
                            }
                            p.galley(egui::pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, STAR);
                            if resp.clicked() {
                                self.palette.scope = i;
                                self.palette.selected = 0;
                            }
                        }
                    });
                });
                let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(line, 0.0, LINE);
                // --- teclado ---
                ui.input_mut(|i| {
                    if n > 0 && i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                        self.palette.selected = (self.palette.selected + 1) % n;
                        self.palette.follow = true;
                    }
                    if n > 0 && i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                        self.palette.selected = (self.palette.selected + n - 1) % n;
                        self.palette.follow = true;
                    }
                    if n > 0 && i.consume_key(Modifiers::NONE, Key::PageDown) {
                        self.palette.selected = (self.palette.selected + 8).min(n - 1);
                        self.palette.follow = true;
                    }
                    if n > 0 && i.consume_key(Modifiers::NONE, Key::PageUp) {
                        self.palette.selected = self.palette.selected.saturating_sub(8);
                        self.palette.follow = true;
                    }
                });
                // --- resultados ---
                egui::ScrollArea::vertical().max_height(440.0).auto_shrink([false, true]).show(ui, |ui| {
                    egui::Frame::new().inner_margin(egui::Margin::symmetric(S2 as i8, S2 as i8)).show(ui, |ui| {
                        if n == 0 {
                            ui.add_space(S4);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("Nada encontrado no arquivo").color(TEXT).size(FS_BODY));
                                let tip = if scope.is_some() { "Tente outra aba (Tab) ou outro nome — PT ou EN." } else { "Tente outro nome — a busca aceita PT, EN e siglas (ex.: \"cdf\")." };
                                ui.label(RichText::new(tip).color(MUTED).size(FS_LABEL));
                            });
                            ui.add_space(S4);
                            return;
                        }
                        let mut last: Option<Kind> = None;
                        for (i, e) in hits.iter().enumerate() {
                            let header = if q.is_empty() && scope.is_none() {
                                // Sem texto: rótulos de intenção em vez de tipo.
                                let tag = match (&e.action, e.kind) {
                                    (_, Kind::Command) => "Comandos",
                                    (Action::Go(View::Resonator(id)), _) if self.recent.contains(id) => "Recentes",
                                    _ => "Favoritos",
                                };
                                let prev = i.checked_sub(1).map(|j| match (&hits[j].action, hits[j].kind) {
                                    (_, Kind::Command) => "Comandos",
                                    (Action::Go(View::Resonator(id)), _) if self.recent.contains(id) => "Recentes",
                                    _ => "Favoritos",
                                });
                                (prev != Some(tag)).then(|| tag.to_string())
                            } else if scope.is_none() && last != Some(e.kind) {
                                let total = counts[Kind::SCOPES.iter().position(|k| *k == Some(e.kind)).unwrap_or(0)];
                                Some(format!("{} · {total}", e.kind.title()))
                            } else {
                                None
                            };
                            last = Some(e.kind);
                            if let Some(h) = header {
                                ui.add_space(if i == 0 { 2.0 } else { S2 });
                                let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
                                ui.painter().text(hr.left_center() + Vec2::new(S2, 0.0), egui::Align2::LEFT_CENTER, h.to_uppercase(), egui::FontId::proportional(FS_LABEL - 1.0), FAINT);
                            }
                            let sel = i == self.palette.selected;
                            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
                            if resp.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                                self.palette.selected = i;
                            }
                            if sel && self.palette.follow {
                                resp.scroll_to_me(None);
                            }
                            let hov = ui.ctx().animate_bool_with_time(resp.id, sel, 0.08);
                            let p = ui.painter();
                            if hov > 0.0 {
                                p.rect_filled(rect, R_CONTROL, theme::with_alpha(CONTROL, hov));
                                p.rect_filled(egui::Rect::from_min_size(rect.min + Vec2::new(0.0, 10.0), Vec2::new(2.0, 24.0)), 1.0, theme::with_alpha(e.color, hov));
                            }
                            // ícone
                            let ir = egui::Rect::from_center_size(egui::pos2(rect.left() + 26.0, rect.center().y), Vec2::splat(32.0));
                            match &e.icon {
                                Some(icon) => {
                                    let cr = if e.round { 255 } else { R_CONTROL };
                                    p.rect_filled(ir, cr, SHELL);
                                    if e.round {
                                        views::paint_round_image(ui.ctx(), ui.painter(), &store.asset_uri(icon), ir, Color32::WHITE);
                                    } else {
                                        views::paint_rounded_image(ui, &store.asset_uri(icon), ir, cr);
                                    }
                                    p.rect_stroke(ir, cr, Stroke::new(1.0, theme::with_alpha(e.color, 0.35 + 0.4 * hov)), egui::StrokeKind::Inside);
                                }
                                None => {
                                    p.rect_filled(ir, R_CONTROL, BASE);
                                    p.text(ir.center(), egui::Align2::CENTER_CENTER, e.kind.glyph(), egui::FontId::new(15.0, theme::icons()), theme::mix(MUTED, STAR, hov));
                                }
                            }
                            // nome com o trecho casado em destaque
                            let base_c = theme::mix(TEXT, STAR, hov);
                            let mut job = egui::text::LayoutJob::default();
                            let font = egui::FontId::proportional(FS_BODY);
                            let chars: Vec<char> = e.label.chars().collect();
                            let (a, b) = e.hl.map(|(a, b)| (a.min(chars.len()), b.min(chars.len()))).unwrap_or((0, 0));
                            for (seg, on) in [(&chars[..a], false), (&chars[a..b], true), (&chars[b..], false)] {
                                if seg.is_empty() {
                                    continue;
                                }
                                let fmt = egui::text::TextFormat {
                                    font_id: if on { egui::FontId::new(FS_BODY, theme::strong()) } else { font.clone() },
                                    color: if on { STAR } else { base_c },
                                    underline: if on { Stroke::new(1.0, theme::with_alpha(SKY, 0.8)) } else { Stroke::NONE },
                                    ..Default::default()
                                };
                                job.append(&seg.iter().collect::<String>(), 0.0, fmt);
                            }
                            let tx = ir.right() + S3;
                            let g = ui.painter().layout_job(job);
                            ui.painter().galley(egui::pos2(tx, rect.top() + 5.0), g, base_c);
                            let sub = match (&e.alt, e.hl) {
                                (Some(alt), None) if !q.is_empty() => format!("{} · EN: {alt}", e.sub),
                                _ => e.sub.clone(),
                            };
                            views::text_elided(ui.painter(), egui::pos2(tx, rect.top() + 25.0), &sub, egui::FontId::proportional(FS_LABEL), MUTED, rect.right() - tx - 110.0);
                            // tipo à direita
                            let kt = ui.painter().layout_no_wrap(e.kind.one().to_string(),egui::FontId::proportional(FS_LABEL - 1.0), theme::mix(FAINT, MUTED, hov));
                            let kr = egui::Rect::from_min_size(egui::pos2(rect.right() - kt.size().x - 22.0, rect.center().y - 10.0), kt.size() + Vec2::new(12.0, 6.0));
                            ui.painter().rect_stroke(kr, 10, Stroke::new(1.0, theme::mix(LINE, LINE_STRONG, hov)), egui::StrokeKind::Inside);
                            ui.painter().galley(kr.min + Vec2::new(6.0, 3.0), kt, MUTED);
                            if sel {
                                ui.painter().text(egui::pos2(kr.left() - S2, rect.center().y), egui::Align2::RIGHT_CENTER, "↵", egui::FontId::proportional(FS_CONTROL), SKY);
                            }
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                self.actions.push(e.action.clone());
                                close = true;
                            }
                        }
                    });
                });
                self.palette.follow = false;
                // --- rodapé com atalhos ---
                let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(line, 0.0, LINE);
                egui::Frame::new().fill(theme::with_alpha(BASE, 0.6)).inner_margin(egui::Margin::symmetric(S4 as i8, 7)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let key = |ui: &mut egui::Ui, k: &str, what: &str| {
                            let g = ui.painter().layout_no_wrap(k.to_string(), egui::FontId::monospace(FS_LABEL - 1.0), TEXT);
                            let (r, _) = ui.allocate_exact_size(g.size() + Vec2::new(10.0, 6.0), Sense::hover());
                            ui.painter().rect(r, R_CONTROL, CONTROL, Stroke::new(1.0, LINE_STRONG), egui::StrokeKind::Inside);
                            ui.painter().galley(r.min + Vec2::new(5.0, 3.0), g, TEXT);
                            ui.label(RichText::new(what).size(FS_LABEL).color(FAINT));
                            ui.add_space(S2);
                        };
                        key(ui, "↑↓", "navegar");
                        key(ui, "↵", "abrir");
                        key(ui, "Tab", "trocar aba");
                        key(ui, "Esc", "fechar");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(RichText::new(format!("{n} resultado{}", if n == 1 { "" } else { "s" })).size(FS_LABEL).color(FAINT));
                        });
                    });
                });
                if ui.input(|i| i.key_pressed(Key::Enter)) && n > 0 {
                    let e = hits.swap_remove(self.palette.selected.min(n - 1));
                    self.actions.push(e.action);
                    close = true;
                }
            });
        if close || modal.should_close() {
            self.palette.open = false;
        }
    }
}

impl eframe::App for TethysApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        crate::perf::frame(&ctx, frame);
        let mut whole = crate::perf::Laps::start();
        self.updater.tick(&ctx);
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(theme::REDUCE_MOTION), self.reduce_motion));
        crate::motion::track_input(&ctx);
        // Escala: automática pela largura da janela × a escolhida pelo usuário.
        // Só remede quando a janela muda de largura física de verdade (histerese de 24 px).
        let phys = ctx.content_rect().width() * ctx.pixels_per_point();
        if phys.is_finite() && (phys - self.auto.1).abs() > 24.0 {
            self.auto = (auto_scale(&ctx), phys);
        }
        let zoom = ((self.auto.0 * self.ui_scale) * 20.0).round() / 20.0;
        if (ctx.zoom_factor() - zoom).abs() > 0.001 {
            #[cfg(debug_assertions)]
            eprintln!("[escala] zoom {:.2} → {zoom:.2} (auto {:.2}, largura física {:.0})", ctx.zoom_factor(), self.auto.0, self.auto.1);
            ctx.set_zoom_factor(zoom);
        }
        whole.lap("início do quadro");
        crate::assets::gc(&ctx);
        crate::scene::gc(frame);
        crate::offscreen::gc(frame);
        #[cfg(not(target_arch = "wasm32"))]
        crate::naia::gc(frame);
        whole.lap("imagens (fila)");
        crate::perf::trim_when_away(&ctx);
        if self.sync.take_finished().is_some() {
            // Store novo = caches por id vazios. As imagens não piscam: só as que mudaram têm URI nova.
            self.store = Store::load(self.store.data_dir.clone());
            crate::assets::refresh(&ctx, &self.store.data_dir);
        }
        if self.settings.account.io.poll() {
            self.reload_account(&ctx);
        }
        // Dois cliques num arquivo de luta: a janela vem para a frente (e redesenha) com o pedido lá.
        #[cfg(not(target_arch = "wasm32"))]
        if self.overlay.take_open(ctx.input(|i| i.time), &self.store.data_dir) {
            self.actions.push(Action::Go(View::Section(Section::Overlay)));
        }
        let st = self.sync.status();
        if !self.palette.open {
            self.shortcuts(&ctx);
            self.autoscroll.run(&ctx);
        } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.palette.open = false;
        }
        // Página nova: o progresso de rolagem da anterior não vale para o "Aberto agora".
        if self.shown_view.as_ref() != Some(&self.view) {
            ctx.data_mut(|d| d.remove::<(f32, f32)>(egui::Id::unique(views::OPEN_SCROLL)));
            // "Desfazer" é da tela onde a ação aconteceu.
            views::ui::undo_clear(&ctx);
        }

        // O time principal, para o menu e as telas. Nos primeiros quadros a janela só aparece.
        views::crew::begin(&ctx);
        if ctx.cumulative_frame_nr() > 3 {
            self.calc.glance(&ctx, &self.store, self.view_t0);
        }
        // Depois da troca de conta e antes da tela: o que a Náia mudar já aparece neste quadro.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut w = crate::agent::tools::World { ctx: &ctx, store: &self.store, stamp: self.view_t0, favorites: &mut self.favorites, farm: &mut self.farm, calc: &mut self.calc };
            self.chat.step(&mut w, &self.settings.agent, &mut self.actions);
        }
        whole.lap("time principal");

        // Maximizada: a faixa atrás da barra de tarefas fica reservada (o rodapé da barra lateral
        // e o fim das páginas não somem atrás dela).
        let [il, it, ir, ib] = Self::taskbar_insets(&ctx);
        let filler = || egui::Frame::new().fill(BASE);
        if ib > 0.5 {
            egui::Panel::bottom("taskbar_inset_b").resizable(false).show_separator_line(false).exact_size(ib).frame(filler()).show(ui, |_| {});
        }
        if it > 0.5 {
            egui::Panel::top("taskbar_inset_t").resizable(false).show_separator_line(false).exact_size(it).frame(filler()).show(ui, |_| {});
        }
        if il > 0.5 {
            egui::Panel::left("taskbar_inset_l").resizable(false).show_separator_line(false).exact_size(il).frame(filler()).show(ui, |_| {});
        }
        if ir > 0.5 {
            egui::Panel::right("taskbar_inset_r").resizable(false).show_separator_line(false).exact_size(ir).frame(filler()).show(ui, |_| {});
        }
        // No Céu do Tethys a barra não ocupa espaço: o céu vai até a borda da janela e a barra só
        // abre por cima dele (`sky_overlay`).
        let on_sky = is_sky(&self.view);
        // Celular: a barra vira gaveta por cima da tela (`drawer_overlay`), inclusive no Céu.
        let compact = theme::compact(&ctx);
        let menu_k = if on_sky && !compact {
            self.sky_menu_k(&ctx)
        } else {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::sidebar::MENU_K), 0.0f32));
            0.0
        };
        // Saindo do Céu, a barra lateral fixa entra deslizando da borda (a largura já é a dela
        // desde o 1º quadro: a grade não reflui no meio do voo das estrelas).
        if !on_sky && self.shown_view.as_ref().is_some_and(is_sky) && self.shown_view.as_ref() != Some(&self.view) {
            self.side_t0 = ctx.input(|i| i.time);
        }
        let side_k = if self.reduce_motion { 1.0 } else { crate::motion::ease_out(crate::motion::progress(&ctx, self.side_t0, 0.42)) };
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::sidebar::ENTER_K), side_k));
        if compact {
            // Sem barra fixa: o avatar do Resonator e o "Aberto agora" não têm onde pousar.
            ctx.data_mut(|d| {
                d.remove::<egui::Rect>(egui::Id::unique(crate::views::resonator::DOCK_SLOT));
                d.remove::<egui::Rect>(egui::Id::unique(crate::motion::OPEN_SLOT));
            });
            if !on_sky {
                self.sky_menu = false;
            }
        } else if on_sky {
            ctx.data_mut(|d| d.remove::<egui::Rect>(egui::Id::unique(crate::views::resonator::DOCK_SLOT)));
            if menu_k > 0.0 {
                self.sidebar(ui, &st, Some(menu_k));
            }
        } else {
            self.sky_menu = false;
            self.sidebar(ui, &st, None);
        }
        whole.lap("barra lateral");
        self.header(ui);
        whole.lap("cabeçalho");
        // Transição entre abas: a tela nova entra 16 px de baixo se o item está abaixo do atual na
        // barra lateral, de cima se está acima (240 ms, ease-out; opacidade nos primeiros 160 ms).
        // Página de detalhe entra só com fade.
        let now = ctx.input(|i| i.time);
        // O que sobra da janela para a tela, sem a barra lateral e o cabeçalho.
        let page_area = ui.available_rect_before_wrap();
        // Outro assunto do Arquivo é a mesma tela: a cena troca dentro dela, sem a página entrar de novo.
        if let (Some(View::Archive(_)), View::Archive(_)) = (&self.shown_view, &self.view) {
            self.shown_view = Some(self.view.clone());
        }
        if self.shown_view.as_ref() != Some(&self.view) {
            self.view_dir = match &self.shown_view {
                Some(old) if !is_detail(&self.view) && !is_sky(&self.view) && !is_sky(old) => (nav_order(&self.view) - nav_order(old)).signum(),
                _ => 0.0,
            };
            // Céu ↔ Resonators: as estrelas viram os cards, e os cards voltam a ser estrelas.
            use views::sky::handoff::{start, Dir};
            match &self.shown_view {
                Some(old) if is_sky(old) && self.view == View::Catalog => start(&ctx, Dir::ToGrid, self.reduce_motion),
                Some(View::Catalog) if is_sky(&self.view) => start(&ctx, Dir::ToSky, self.reduce_motion),
                // Céu → ficha por qualquer caminho (figura, busca, Enter, recentes): do mapa, o ícone sai do
                // aro, ou da estrela, e pousa no avatar da ficha. De dentro do sistema quem liga as duas
                // telas é a pessoa inteira, e o avatar só aparece no lugar dele.
                Some(old) if is_sky(old) => {
                    if let View::Resonator(id) = self.view {
                        let star = views::sky::handoff::star_at(&ctx, id);
                        let ring = crate::figure::seated(&ctx, id);
                        let inside = self.sky_view.inside() == Some(id);
                        crate::figure::depart(&ctx, id, star, inside);
                        if inside {
                            // De dentro do sistema, a cena continua e o que está em volta sai com a câmera.
                            crate::shutter::fade(&ctx, id);
                        } else if let Some(q) = ring.map(|r| r.center()).or(star) {
                            // Do mapa, a página se abre em volta da estrela.
                            use crate::shutter::{around, open, Hole};
                            let r = ring.map_or(12.0, |r| r.width() / 2.0);
                            open(&ctx, id, Hole::disc(q, r, 6.0), around(page_area, q), 1.35);
                            crate::scene::seat(&ctx, id, crate::scene::Shot::full(page_area, q, page_area.height() * 0.6));
                        }
                    }
                }
                // Grade ↔ ficha: a tela que sai escurece e a outra acende. O card é uma arte parada e a ficha
                // é uma cena que se move: nada viaja de uma para a outra.
                Some(View::Catalog) => {
                    if let View::Resonator(id) = self.view {
                        crate::shutter::through(&ctx, id);
                    }
                }
                Some(View::Resonator(id)) if self.view == View::Catalog => {
                    crate::shutter::through(&ctx, *id);
                }
                // Ficha → Céu: a página se fecha na estrela.
                Some(View::Resonator(id)) if is_sky(&self.view) => {
                    crate::shutter::fade(&ctx, *id);
                }
                _ => {}
            }
            self.came_from = self.shown_view.replace(self.view.clone());
            self.view_t0 = now;
        }
        let (k, fade) = if self.reduce_motion {
            (1.0, crate::motion::progress(&ctx, self.view_t0, crate::motion::FADE))
        } else {
            (crate::motion::progress(&ctx, self.view_t0, crate::motion::SETTLE), crate::motion::progress(&ctx, self.view_t0, 0.16))
        };
        crate::shutter::page(&ctx, page_area);
        // Com a foto da tela anterior por cima, a nova já está inteira por baixo.
        let enter = if crate::shutter::busy(&ctx) { 1.0 } else { crate::motion::ease_out(fade) };
        let slide = self.view_dir * 16.0 * (1.0 - crate::motion::ease_out(k));
        let central = egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            // O fundo do app é liso: quem dá cena à tela é a arte de cada página.
            ui.painter().rect_filled(ui.max_rect(), 0.0, BASE);
            let rect = ui.max_rect().translate(egui::vec2(0.0, slide));
            let mut cx = Ctx { store: &self.store, favorites: &self.favorites, recent: &self.recent, sync: &st, sync_sources: self.sync_sources, actions: &mut self.actions, farm: &mut self.farm, entered: self.view_t0, came_from: match self.came_from { Some(View::Resonator(id)) => Some(id), _ => None } };
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.multiply_opacity(enter);
            crate::perf::span("tela (ui)", || match self.view.clone() {
                View::Home | View::Sky => views::sky::show(ui, &mut cx, &mut self.sky_view),
                View::Weapons => views::weapons::show(ui, &mut cx, &mut self.weapons),
                View::Echoes => views::echoes::show(ui, &mut cx, &mut self.echoes),
                View::Echo(id) => views::echoes::echo_page(ui, &mut cx, id),
                View::Monsters => views::echoes::monsters(ui, &mut cx, &mut self.monsters),
                View::Weapon(id) => views::weapons::page(ui, &mut cx, &mut self.weapon_page, id),
                View::Catalog => views::catalog::show(ui, &mut cx, &mut self.catalog),
                View::Resonator(id) => views::resonator::show(ui, &mut cx, &mut self.page, id),
                View::Sources => views::sources::show(ui, &mut cx, &mut self.sources, &mut self.sync_sources),
                View::Settings => {
                    let upd = views::settings::UpdateInfo { status: self.updater.status(), kind: self.updater.kind_label(), auto: self.update_auto, notice: self.updater.notice().map(str::to_owned), error: self.update_error.clone() };
                    let look = views::settings::Look { reduce_motion: self.reduce_motion, scale: self.ui_scale };
                    views::settings::show(ui, &mut cx, &mut self.settings, &look, &mut self.sync_sources, &upd)
                }
                View::Farm => views::farm::show_plan(ui, &mut cx),
                View::Archive(key) => views::archive::show(ui, &mut cx, &mut self.archive, &key),
                View::News => views::news::show(ui, &mut cx, &mut self.news),
                #[cfg(not(target_arch = "wasm32"))]
                View::Cabin => views::cabin::show(ui, &mut cx, &mut self.cabin, &mut self.chat, &self.settings.agent),
                #[cfg(target_arch = "wasm32")]
                View::Cabin => {}
                View::Section(Section::Convene) => views::convene::show(ui, &mut cx, &mut self.convene),
                View::Section(Section::Calc) => views::calc::show(ui, &mut cx, &mut self.calc),
                #[cfg(not(target_arch = "wasm32"))]
                View::Section(Section::Overlay) => views::overlay::show(ui, &mut cx, &mut self.overlay),
                // As outras têm tela própria ([`View::settle`]).
                View::Section(_) => {}
            });
            });
        });
        if on_sky && !compact && !views::sky::rest::active(&ctx) {
            self.sky_chrome(&ctx, central.response.rect, &st, menu_k);
        } else {
            // O céu descansando toma a tela toda: a barra se fecha com ele.
            if on_sky && views::sky::rest::active(&ctx) {
                self.sky_menu = false;
            }
            // Celular: o menu está no cabeçalho do app.
            ctx.data_mut(|d| d.remove::<egui::Rect>(egui::Id::unique(crate::sidebar::DOCK_RECT)));
        }
        if !on_sky {
            views::sky::link::leave();
        }
        whole.lap("tela + fundo");
        crate::shutter::paint(&ctx);
        views::sky::handoff::paint(&ctx);
        if compact {
            self.drawer_overlay(&ctx, &st, on_sky);
        } else {
            self.drawer = false;
        }
        self.palette(&ctx);
        self.scale_toast(&ctx);
        self.update_card(&ctx);
        self.resize_edges(&ctx);
        self.window_edge(&ctx);
        views::crew::paint(&ctx, &self.store);
        views::ui::undo_toast(&ctx);
        crate::motion::end_frame(&ctx);
        self.route.listen(&ctx);
        self.sync_route();
        self.apply_actions(&ctx);
        // Uma ficha vai abrir ou fechar no próximo quadro: a passagem precisa da foto deste.
        if let Some(old) = self.shown_view.as_ref().filter(|old| **old != self.view) {
            let ends = |v: &View| is_sky(v) || *v == View::Catalog;
            let page = |v: &View| matches!(v, View::Resonator(_));
            if page(old) && ends(&self.view) || ends(old) && page(&self.view) {
                crate::shutter::take(&ctx);
            }
        }
        // Fichas que faltam, depois da tela pronta e com orçamento curto (não pesa no quadro).
        if self.store.warm_details(std::time::Duration::from_millis(if cfg!(target_arch = "wasm32") { 6 } else { 4 })) {
            ctx.request_repaint();
        }
        // O índice do Arquivo só é montado para quem o usa.
        if (self.palette.open || matches!(self.view, View::Archive(_))) && self.store.warm_archive(std::time::Duration::from_millis(6)) {
            ctx.request_repaint();
        }
        whole.lap("fim do quadro");
        crate::perf::paint(&ctx);
        // Favoritos e planos mudaram neste quadro: vão para o conta.db (a fila junta mudanças seguidas).
        if self.favorites != self.saved_favorites {
            crate::user::set(&ctx, KEY_FAVORITES, &self.favorites);
            self.saved_favorites = self.favorites.clone();
        }
        if self.farm != self.saved_farm {
            crate::user::set(&ctx, KEY_FARM, &self.farm);
            self.saved_farm = self.farm.clone();
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // Também chamado ao fechar: grava direto, sem esperar a fila de escrita.
        crate::user::set_now(&self.store.data_dir, KEY_FAVORITES, &self.favorites);
        crate::user::set_now(&self.store.data_dir, KEY_FARM, &self.farm);
        let default_dir = tethys_sync::default_data_dir();
        let p = Persisted {
            data_dir: persisted_data_dir_to_save(&self.store.data_dir, &default_dir, self.data_dir_from_env),
            view: Some(self.view.clone()),
            sidebar_collapsed: persisted_sidebar_collapsed(self.sidebar_collapsed, self.sidebar_before_sky),
            sidebar_width: Some(self.sidebar_width),
            closed_groups: self.closed_groups.clone(),
            recent: self.recent.clone(),
            // Favoritos e planos de farm valem os do conta.db; aqui fica só uma cópia de reserva
            // (lida quando o conta.db ainda não tem a chave).
            favorites: self.favorites.clone(),
            catalog: self.catalog.clone(),
            weapons: self.weapons.clone(),
            echoes: self.echoes.clone(),
            monsters: self.monsters.clone(),
            reduce_motion: self.reduce_motion,
            plain_scenes: !crate::scene::sharp(),
            ui_scale: Some(self.ui_scale),
            farm: self.farm.clone(),
            sync_sources: self.sync_sources,
            news_seen: Some(env!("CARGO_PKG_VERSION").to_string()),
            update_auto_off: !self.update_auto,
            #[cfg(not(target_arch = "wasm32"))]
            agent: self.settings.agent.prefs.clone(),
        };
        eframe::set_value(storage, STORAGE_KEY, &p);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.updater.on_exit();
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        BASE.to_normalized_gamma_f32()
    }
}

/// Pede ao DWM cantos arredondados (Windows 11) para a janela visível desta thread e desliga a
/// borda colorida do sistema (o contorno é do app). `true` quando achou a janela; no Windows 10 o
/// pedido é ignorado sem erro.
#[cfg(windows)]
fn round_window_corners() -> bool {
    type Hwnd = isize;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumThreadWindows(tid: u32, f: unsafe extern "system" fn(Hwnd, isize) -> i32, l: isize) -> i32;
        fn IsWindowVisible(h: Hwnd) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(h: Hwnd, attr: u32, v: *const std::ffi::c_void, size: u32) -> i32;
    }
    unsafe extern "system" fn first_visible(h: Hwnd, out: isize) -> i32 {
        // SAFETY: `out` aponta para o `Hwnd` local abaixo, vivo durante a enumeração.
        unsafe {
            if IsWindowVisible(h) != 0 {
                *(out as *mut Hwnd) = h;
                return 0;
            }
        }
        1
    }
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWCP_ROUND: u32 = 2;
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    let mut h: Hwnd = 0;
    // SAFETY: Win32/DWM com ponteiros para valores locais de 4 bytes; o tamanho vai junto.
    unsafe {
        EnumThreadWindows(GetCurrentThreadId(), first_visible, &mut h as *mut Hwnd as isize);
        if h == 0 {
            return false;
        }
        DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const u32 as *const _, 4);
        DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &DWMWA_COLOR_NONE as *const u32 as *const _, 4);
    }
    true
}

#[cfg(not(windows))]
fn round_window_corners() -> bool {
    true
}

/// Área de trabalho (sem a barra de tarefas) do monitor no ponto, em pixels físicos: [esq, topo, dir, base].
#[cfg(windows)]
fn work_area_at(x: f32, y: f32) -> Option<[i32; 4]> {
    #[repr(C)]
    #[derive(Default)]
    struct Rect32 {
        l: i32,
        t: i32,
        r: i32,
        b: i32,
    }
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct MonitorInfo {
        cb: u32,
        monitor: Rect32,
        work: Rect32,
        flags: u32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MonitorFromPoint(pt: Point, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, info: *mut MonitorInfo) -> i32;
    }
    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    let mut mi = MonitorInfo { cb: std::mem::size_of::<MonitorInfo>() as u32, ..Default::default() };
    // SAFETY: chamadas Win32 com estruturas de layout C; `cb` informa o tamanho de MONITORINFO.
    let ok = unsafe {
        let h = MonitorFromPoint(Point { x: x as i32, y: y as i32 }, MONITOR_DEFAULTTONEAREST);
        h != 0 && GetMonitorInfoW(h, &mut mi) != 0
    };
    ok.then_some([mi.work.l, mi.work.t, mi.work.r, mi.work.b])
}

#[cfg(not(windows))]
fn work_area_at(_x: f32, _y: f32) -> Option<[i32; 4]> {
    None
}

fn persisted_sidebar_collapsed(collapsed: bool, before_sky: Option<bool>) -> bool {
    before_sky.unwrap_or(collapsed)
}

fn persisted_data_dir_to_save(current: &std::path::Path, default_dir: &std::path::Path, from_env: bool) -> Option<PathBuf> {
    if from_env || current == default_dir {
        None
    } else {
        Some(current.to_path_buf())
    }
}

#[cfg(test)]
mod memory_probe {
    use super::*;

    /// Medição (não é teste): quanto o heap do app ocupa com a biblioteca real aberta e as fichas
    /// lidas. `cargo test -p tethys-app memoria_da_biblioteca -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn memoria_da_biblioteca() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/app");
        let mb = || crate::perf::heap_mb().unwrap_or(0.0);
        let h0 = mb();
        let store = Store::load(dir);
        let h1 = mb();
        let lib = store.library.clone().expect("biblioteca");
        for r in &lib.resonators {
            let _ = store.detail(r.id);
        }
        let h2 = mb();
        for w in &lib.weapons {
            let _ = store.weapon_detail(w.id);
        }
        let h3 = mb();
        println!("início {h0:.1} MB · biblioteca aberta +{:.1} · fichas de Resonators +{:.1} · fichas de armas +{:.1} · total {h3:.1} MB", h1 - h0, h2 - h1, h3 - h2);
    }
}

#[cfg(test)]
mod data_dir_tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn nao_persiste_pasta_padrao_nem_override_de_ambiente() {
        let def = Path::new(r"D:\tethys-0.1.2-windows-x64\data");
        assert_eq!(persisted_data_dir_to_save(def, def, false), None);
        assert_eq!(persisted_data_dir_to_save(Path::new(r"D:\projetos\TETHYS\data\app"), def, true), None);
        let custom = Path::new(r"E:\minha-biblioteca-tethys");
        assert_eq!(persisted_data_dir_to_save(custom, def, false), Some(custom.to_path_buf()));
    }

    #[derive(Default)]
    struct Drawer(std::collections::HashMap<String, String>);
    impl eframe::Storage for Drawer {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    #[test]
    fn as_preferencias_com_o_fundo_antigo_ainda_abrem() {
        let mut drawer = Drawer::default();
        eframe::set_value(&mut drawer, STORAGE_KEY, &Persisted { reduce_motion: true, favorites: [1503].into(), ..Default::default() });
        // Até a 0.3.0 o fundo escolhido ficava guardado junto.
        let old = drawer.0[STORAGE_KEY].replacen('(', "(background:(mode:Meridian,intensity:0.65,sky_home:true,tone:Modulation),", 1);
        drawer.0.insert(STORAGE_KEY.to_owned(), old);
        let p: Persisted = eframe::get_value(&drawer, STORAGE_KEY).expect("as preferências antigas abrem");
        assert!(p.reduce_motion && p.favorites.contains(&1503));
    }
}
