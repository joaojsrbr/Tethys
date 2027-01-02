//! Modelo normalizado da biblioteca. É isso que a UI lê da pasta do app.
//! Nada aqui é escrito à mão: tudo é preenchido pelas fontes durante a sincronização.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Texto por idioma (`"pt"`, `"en"`, ...).
pub type Localized = BTreeMap<String, String>;

/// Caminho de um asset relativo à pasta do app (ex.: `assets/encore/Game/.../X.webp`).
pub type AssetPath = String;

pub const LIBRARY_SCHEMA: u32 = 1;
pub const MANIFEST_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Library {
    pub schema: u32,
    pub meta: LibraryMeta,
    pub elements: Vec<Element>,
    pub weapon_types: Vec<WeaponType>,
    pub resonators: Vec<Resonator>,
    #[serde(default)]
    pub weapons: Vec<Weapon>,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub echoes: Vec<Echo>,
    #[serde(default)]
    pub sonatas: Vec<Sonata>,
    #[serde(default)]
    pub monsters: Vec<Monster>,
    /// Países do jogo com o emblema oficial (Encore, relatórios de exploração).
    #[serde(default)]
    pub regions: Vec<Region>,
    /// Sistema de ecos do jogo (tabelas do cliente). `None` sem essa fonte no sync.
    #[serde(default)]
    pub echo_system: Option<EchoSystem>,
    /// Times medidos pela comunidade, do maior dano por rotação ao menor (`dpr_sheet`).
    #[serde(default)]
    pub measured: Vec<MeasuredTeam>,
    /// Posição de cada id nas listas (montado ao carregar; não é gravado).
    #[serde(skip)]
    pub index: LibIndex,
}

/// Índices id → posição na lista, para as consultas por id não varrerem a lista a cada quadro.
#[derive(Debug, Clone, Default)]
pub struct LibIndex {
    elements: HashMap<u32, usize>,
    weapon_types: HashMap<u32, usize>,
    resonators: HashMap<u32, usize>,
    weapons: HashMap<u32, usize>,
    items: HashMap<u32, usize>,
    echoes: HashMap<u32, usize>,
    sonatas: HashMap<u32, usize>,
    monsters: HashMap<u32, usize>,
}

fn positions(ids: impl Iterator<Item = u32>) -> HashMap<u32, usize> {
    let mut m = HashMap::new();
    for (i, id) in ids.enumerate() {
        // Id repetido: vale a primeira ocorrência, como no banco.
        m.entry(id).or_insert(i);
    }
    m
}

impl Library {
    /// (Re)monta os índices por id. Chamar depois de carregar ou alterar as listas.
    pub fn build_index(&mut self) {
        self.index = LibIndex {
            elements: positions(self.elements.iter().map(|x| x.id)),
            weapon_types: positions(self.weapon_types.iter().map(|x| x.id)),
            resonators: positions(self.resonators.iter().map(|x| x.id)),
            weapons: positions(self.weapons.iter().map(|x| x.id)),
            items: positions(self.items.iter().map(|x| x.id)),
            echoes: positions(self.echoes.iter().map(|x| x.id)),
            sonatas: positions(self.sonatas.iter().map(|x| x.id)),
            monsters: positions(self.monsters.iter().map(|x| x.id)),
        };
    }
    pub fn element(&self, id: u32) -> Option<&Element> {
        self.index.elements.get(&id).and_then(|&i| self.elements.get(i))
    }
    pub fn weapon_type(&self, id: u32) -> Option<&WeaponType> {
        self.index.weapon_types.get(&id).and_then(|&i| self.weapon_types.get(i))
    }
    pub fn resonator(&self, id: u32) -> Option<&Resonator> {
        self.index.resonators.get(&id).and_then(|&i| self.resonators.get(i))
    }
    pub fn weapon(&self, id: u32) -> Option<&Weapon> {
        self.index.weapons.get(&id).and_then(|&i| self.weapons.get(i))
    }
    pub fn item(&self, id: u32) -> Option<&Item> {
        self.index.items.get(&id).and_then(|&i| self.items.get(i))
    }
    pub fn echo(&self, id: u32) -> Option<&Echo> {
        self.index.echoes.get(&id).and_then(|&i| self.echoes.get(i))
    }
    pub fn sonata(&self, id: u32) -> Option<&Sonata> {
        self.index.sonatas.get(&id).and_then(|&i| self.sonatas.get(i))
    }
    pub fn monster(&self, id: u32) -> Option<&Monster> {
        self.index.monsters.get(&id).and_then(|&i| self.monsters.get(i))
    }

    /// O inimigo de onde o eco sai: a fonte não os liga, mas os dois têm o mesmo nome em algum idioma.
    pub fn monster_of(&self, e: &Echo) -> Option<&Monster> {
        self.monsters.iter().find(|m| same_name(&e.name, &m.name))
    }

    /// O eco que o inimigo deixa. As cópias de evento têm o mesmo nome: vale o que se equipa.
    pub fn echo_of(&self, m: &Monster) -> Option<&Echo> {
        self.echoes.iter().filter(|e| same_name(&e.name, &m.name)).min_by_key(|e| !e.equippable)
    }

    /// As variantes que a fonte lista com o mesmo nome e a mesma imagem ("Exilado" ×9), ele incluso.
    pub fn variants<'a>(&'a self, m: &'a Monster) -> impl Iterator<Item = &'a Monster> {
        self.monsters.iter().filter(move |x| x.name == m.name && x.icon == m.icon)
    }

    /// Os elementos a que o inimigo resiste mais, como a descrição dele no jogo diz ("Este inimigo tem
    /// maior RES contra Dano Térmico"). Nem sempre é o elemento dele. Vazio quando o texto não diz.
    pub fn resists(&self, m: &Monster) -> Vec<&Element> {
        let text = m.description.as_deref().unwrap_or_default().replace("**", "");
        const MORE: [&str; 5] = ["maior RES", "RES maior", "RES mais alta", "RES de Todos os Atributos mais alta", "higher RES"];
        let says: Vec<String> = text.lines().filter(|l| MORE.iter().any(|w| l.contains(w))).map(str::to_lowercase).collect();
        let all = says.iter().any(|l| ["todos os atributos", "all attributes", "all-attribute"].iter().any(|w| l.contains(w)));
        self.elements.iter().filter(|e| all || e.name.values().any(|n| !n.is_empty() && says.iter().any(|l| l.contains(&n.to_lowercase())))).collect()
    }
}

/// O mesmo nome em algum idioma.
pub(crate) fn same_name(a: &Localized, b: &Localized) -> bool {
    a.iter().any(|(l, n)| !n.is_empty() && b.get(l) == Some(n))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryMeta {
    pub synced_at_unix: u64,
    pub langs: Vec<String>,
    pub sources: Vec<SourceInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub endpoints: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Element {
    pub id: u32,
    /// Chave estável em inglês minúsculo (`"aero"`), usada pela UI para escolher o token de cor.
    pub key: String,
    pub name: Localized,
    pub icon: Option<AssetPath>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeaponType {
    pub id: u32,
    pub key: String,
    pub name: Localized,
    pub icon: Option<AssetPath>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Resonator {
    pub id: u32,
    /// IDs da fonte que representam o mesmo Resonator (ex.: Rover masculino e feminino).
    pub variants: Vec<u32>,
    /// Ordem em que a fonte lista o Resonator (aproxima a ordem de lançamento).
    pub source_order: u32,
    pub rarity: u8,
    pub name: Localized,
    pub element_id: u32,
    pub weapon_type_id: u32,
    pub icon: Option<AssetPath>,
    pub source: String,
    /// A ficha existe no banco (`resonator_detail`).
    #[serde(default)]
    pub has_detail: bool,
}

/// Registro de cada asset guardado na pasta do app. Permite reaproveitar sem baixar de novo.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Manifest {
    pub schema: u32,
    pub assets: BTreeMap<AssetPath, AssetEntry>,
    pub last_sync: Option<SyncSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AssetEntry {
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SyncSummary {
    pub synced_at_unix: u64,
    pub duration_ms: u64,
    pub resonators: usize,
    pub assets_total: usize,
    pub assets_downloaded: usize,
    pub assets_reused: usize,
    pub assets_failed: Vec<String>,
    /// Imagens que a própria fonte não tem (HTTP 404): pedidas de novo a cada sync, mas não são
    /// falha (a referência fica sem imagem, como nas falhas).
    #[serde(default)]
    pub assets_missing: Vec<String>,
    #[serde(default)]
    pub details: usize,
    #[serde(default)]
    pub details_failed: Vec<String>,
    #[serde(default)]
    pub weapons: usize,
    #[serde(default)]
    pub echoes: usize,
    #[serde(default)]
    pub monsters: usize,
    /// Nomes (no primeiro idioma) dos Resonators que não existiam na sincronização anterior.
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

// ---------------------------------------------------------------------------
// Detalhe do Resonator — tabela `resonator_detail` (carregado sob demanda pela UI)
// ---------------------------------------------------------------------------

/// Texto rico normalizado: trechos entre `**` são destaques (termos do jogo).
pub type Rich = String;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ResonatorDetail {
    pub id: u32,
    pub lang: String,
    pub intro: Option<Rich>,
    pub art: Art,
    pub tags: Vec<RoleTag>,
    pub profile: Vec<Fact>,
    pub stats: Vec<Stat>,
    pub skills: Vec<Skill>,
    pub chain: Vec<ChainNode>,
    pub stat_nodes: Vec<StatNode>,
    pub stories: Vec<TextEntry>,
    pub voice_lines: Vec<TextEntry>,
    pub keepsakes: Vec<TextEntry>,
    pub special_dish: Option<Dish>,
    /// Materiais de ascensão do Resonator.
    #[serde(default)]
    pub ascension: Vec<Ascension>,
    /// Custo de cada nível de habilidade (igual para as habilidades ativas).
    #[serde(default)]
    pub skill_costs: Vec<LevelCost>,
    /// `InitWeaponItemId` da fonte. A UI só trata como arma assinatura se for uma arma 5★ da biblioteca.
    #[serde(default)]
    pub init_weapon: Option<u32>,
    /// Armas recomendadas pelo jogo, na ordem da fonte (Nanoka, `recommend.weapon`). Não é
    /// "assinatura": para um 4★ a lista começa por uma 5★ padrão.
    #[serde(default)]
    pub recommended_weapons: Vec<u32>,
    /// EXP para subir de cada nível ao próximo: `level_exp[n]` = EXP do nível `n` para `n + 1`
    /// (índice 0 vale 0). Nanoka, `level_exp`.
    #[serde(default)]
    pub level_exp: Vec<u32>,
    /// Equipe recomendada nos guias oficiais da Kuro (guide-server.aki-game.net).
    #[serde(default)]
    pub team: Option<TeamRec>,
    /// Build do guia mais curtido (mesma plataforma).
    #[serde(default)]
    pub build: Option<GuideBuild>,
    /// Todos os guias da plataforma, do mais curtido ao menos curtido. Vazio em fichas de antes
    /// deste campo: só `team` e `build`.
    #[serde(default)]
    pub guides: Vec<GuideBuild>,
    /// Cada dano da tabela do jogo: elemento, atributo, tipo e taxa inteira por nível (Nanoka,
    /// `skill_trees[].skill.damage`). Vazio sem essa fonte.
    #[serde(default)]
    pub damage: Vec<DamageRow>,
    /// Pontos de Bônus de Ruptura de Sintonia de partida (Nanoka, `stats_weakness.weakness_mastery`).
    #[serde(default)]
    pub tune_boost: u32,
}

/// Um dano da tabela do jogo. A ficha mostra o mesmo golpe como texto ("24.44%*2"), sem dizer com
/// que atributo ele escala nem que bônus vale para ele; é isto que diz.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct DamageRow {
    pub id: u64,
    /// Habilidade de onde sai, em inglês (`"Normal Attack"`).
    pub skill: String,
    pub element: u32,
    /// Atributo de que escala: `ATK`, `HP`, `DEF` ou outro nome da fonte.
    pub stat: String,
    /// Tipo do dano no jogo (0 básico, 1 pesado, 2 liberação, 3 intro, 4 habilidade, 5 eco, 6 outro…).
    pub kind: u8,
    /// Taxa por nível em décimos de milésimo (2444 = 24,44%).
    pub rate: Vec<u32>,
}

/// Equipe de um Resonator segundo os guias da plataforma oficial da Kuro.
/// A equipe mostrada é a do guia mais curtido; `presence` diz em quantos guias cada colega aparece.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TeamRec {
    /// Guia de onde veio a equipe (o mais curtido).
    pub guide_id: u32,
    /// Autor do guia, como a plataforma mostra.
    pub author: Option<String>,
    pub likes: u32,
    /// Quantos guias existem para este Resonator.
    pub guides: u32,
    /// As duas vagas ao lado do Resonator: titular + alternativas, na ordem do guia.
    pub slots: Vec<TeamSlot>,
    /// (id do colega, em quantos guias ele aparece em qualquer vaga), do mais citado ao menos.
    pub presence: Vec<(u32, u32)>,
    /// Segundo time: o do guia mais curtido cujos titulares são outros (vazio se todos os guias
    /// concordam ou se só há um).
    #[serde(default)]
    pub second: Vec<TeamSlot>,
    /// Curtidas do guia do segundo time.
    #[serde(default)]
    pub second_likes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TeamSlot {
    pub main: u32,
    pub alternatives: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Art {
    /// Arte larga do banner (gacha) — usada no hero.
    pub banner: Option<AssetPath>,
    /// Retrato grande (cabeça 256).
    pub portrait: Option<AssetPath>,
    /// Arte vertical do card de formação.
    pub card: Option<AssetPath>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoleTag {
    pub name: String,
    pub description: String,
    /// Cor sugerida pela fonte (hex sem `#`).
    pub color: Option<String>,
    pub icon: Option<AssetPath>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fact {
    pub key: String,
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stat {
    pub name: String,
    pub icon: Option<AssetPath>,
    /// Um ponto por nível (o último valor do nível, já com ascensão).
    pub levels: Vec<StatPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatPoint {
    pub level: u32,
    pub value: f64,
    /// Texto como a fonte mostra (ex.: "5%"); vazio = usar `value`.
    pub display: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Skill {
    pub kind: String,
    pub name: String,
    pub description: Rich,
    pub icon: Option<AssetPath>,
    pub attributes: Vec<SkillAttribute>,
    /// Custo único de desbloqueio, quando a habilidade não sobe de nível (as inerentes). Vazio nas
    /// ativas (o custo delas por nível está em `ResonatorDetail::skill_costs`) e nas que a fonte
    /// não cobra (a inerente de culinária, por exemplo).
    #[serde(default)]
    pub cost: Vec<ItemCost>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkillAttribute {
    pub name: String,
    /// Valor por nível da habilidade (índice 0 = nível 1).
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChainNode {
    pub index: u32,
    pub name: String,
    pub description: Rich,
    pub icon: Option<AssetPath>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatNode {
    pub title: String,
    pub description: String,
    pub icon: Option<AssetPath>,
    #[serde(default)]
    pub cost: Vec<ItemCost>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct TextEntry {
    pub title: String,
    pub content: Rich,
    /// Categoria da fonte (`Type` em `Words` da Encore: `1` = perfil/conversa, `2` = combate/exploração).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<u8>,
    /// Condição de desbloqueio informada pela fonte (`HintText`, ex.: `"Desbloqueado em Intimidade Nv. 1"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Dish {
    pub name: String,
    pub description: Rich,
    pub icon: Option<AssetPath>,
}

impl ResonatorDetail {
    /// Visita todas as referências de asset (para anular as que falharam no download).
    pub fn assets_mut(&mut self) -> Vec<&mut Option<AssetPath>> {
        let mut v: Vec<&mut Option<AssetPath>> = vec![&mut self.art.banner, &mut self.art.portrait, &mut self.art.card];
        v.extend(self.tags.iter_mut().map(|t| &mut t.icon));
        v.extend(self.stats.iter_mut().map(|t| &mut t.icon));
        v.extend(self.skills.iter_mut().flat_map(|t| std::iter::once(&mut t.icon).chain(t.cost.iter_mut().map(|i| &mut i.icon))));
        v.extend(self.chain.iter_mut().map(|t| &mut t.icon));
        v.extend(self.stat_nodes.iter_mut().map(|t| &mut t.icon));
        if let Some(d) = &mut self.special_dish {
            v.push(&mut d.icon);
        }
        v.extend(self.ascension.iter_mut().flat_map(|a| a.items.iter_mut().map(|i| &mut i.icon)));
        v.extend(self.skill_costs.iter_mut().flat_map(|a| a.items.iter_mut().map(|i| &mut i.icon)));
        v
    }
}

// ---------------------------------------------------------------------------
// Armas — tabelas `weapon` (lista) e `weapon_detail` (ficha)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Weapon {
    pub id: u32,
    pub name: Localized,
    pub rarity: u8,
    pub weapon_type_id: u32,
    pub icon: Option<AssetPath>,
    /// Ordem em que a fonte lista a arma.
    pub source_order: u32,
    #[serde(default)]
    pub has_detail: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct WeaponDetail {
    pub id: u32,
    pub lang: String,
    /// Arte grande da arma.
    pub art: Option<AssetPath>,
    /// Nome do efeito passivo.
    pub passive_name: Option<String>,
    /// Efeito passivo; valores por refinamento vêm como `a/b/c/d/e` dentro dos destaques.
    pub passive: Option<Rich>,
    pub story: Option<Rich>,
    pub stats: Vec<Stat>,
    pub ascension: Vec<Ascension>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Ascension {
    /// Nível máximo depois desta ascensão.
    pub level_limit: u32,
    pub gold: u64,
    pub items: Vec<ItemCost>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ItemCost {
    pub id: u32,
    pub count: u32,
    pub rarity: u8,
    pub icon: Option<AssetPath>,
}

impl WeaponDetail {
    pub fn assets_mut(&mut self) -> Vec<&mut Option<AssetPath>> {
        let mut v = vec![&mut self.art];
        v.extend(self.stats.iter_mut().map(|s| &mut s.icon));
        v.extend(self.ascension.iter_mut().flat_map(|a| a.items.iter_mut().map(|i| &mut i.icon)));
        v
    }
}

// ---------------------------------------------------------------------------
// Itens (materiais), Echoes, Sonatas e Inimigos
// ---------------------------------------------------------------------------

/// Item referenciado por algum custo (ascensão, habilidade, nó). Só os usados entram na biblioteca.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: u32,
    pub name: Localized,
    pub rarity: u8,
    pub icon: Option<AssetPath>,
    /// EXP que o item dá, quando é material de EXP (texto da fonte: "Provides 20,000 … EXP").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exp: Option<ItemExp>,
    /// Tipo do material no jogo (7 = ascensão, de chefe; 8 = habilidade, de chefe semanal; 13 =
    /// de inimigos; 42 = do Desafio de Forja; 45 = de coleta; 11 e 12 = EXP; 2 = crédito).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<u32>,
    /// Onde o jogo diz que ele se consegue, com o nome em inglês (a fonte não tem português).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<String>,
}

/// Tipo e origem de um material, por id, vindos da fonte complementar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemOrigin {
    pub id: u32,
    pub tag: Option<u32>,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemExp {
    pub kind: ExpKind,
    pub amount: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ExpKind {
    Resonator,
    Weapon,
}

/// Custo para subir uma habilidade a `level`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LevelCost {
    pub level: u32,
    pub items: Vec<ItemCost>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Echo {
    pub id: u32,
    pub name: Localized,
    /// Classe como a fonte informa (0–3). A fonte não traz o nome da classe nem o custo.
    pub class: u8,
    pub element_id: Option<u32>,
    pub icon: Option<AssetPath>,
    /// Sonatas (conjuntos) às quais este Echo pode pertencer.
    pub sonatas: Vec<u32>,
    pub source_order: u32,
    #[serde(default)]
    pub has_detail: bool,
    /// Custo do eco (1, 3 ou 4), pelo grupo do atributo principal (`MainProp.RandGroupId`) ou,
    /// sem ele, pela classe (nos ecos que trazem o grupo, classe e custo batem sempre).
    #[serde(default)]
    pub cost: Option<u8>,
    /// Dá para equipar numa build: eco normal (`PhantomType` 1; o 2 são cópias de evento com o
    /// mesmo nome) que pode sair dourado (`QualityId` 5).
    #[serde(default)]
    pub equippable: bool,
}

/// Custo do eco pela classe (0 Comum = 1, 1 Elite = 3, 2 Soberano e 3 Calamidade = 4).
pub fn cost_of_class(class: u8) -> Option<u8> {
    match class {
        0 => Some(1),
        1 => Some(3),
        2 | 3 => Some(4),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sonata {
    pub id: u32,
    pub name: Localized,
    pub icon: Option<AssetPath>,
    pub effects: Vec<SonataEffect>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SonataEffect {
    /// Peças necessárias (quando a fonte informa).
    pub pieces: Option<u32>,
    pub text: Rich,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct EchoDetail {
    pub id: u32,
    pub lang: String,
    pub art: Option<AssetPath>,
    pub skill_icon: Option<AssetPath>,
    /// Descrição da habilidade no nível máximo.
    pub skill: Option<Rich>,
    pub skill_short: Option<Rich>,
    pub cooldown: Option<f64>,
}

impl EchoDetail {
    pub fn assets_mut(&mut self) -> Vec<&mut Option<AssetPath>> {
        vec![&mut self.art, &mut self.skill_icon]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Monster {
    pub id: u32,
    pub name: Localized,
    /// Classe como a fonte informa (1–4).
    pub class: u8,
    /// Elemento como a fonte informa (inclui "Físico", que não é elemento de Resonator).
    pub element_name: Localized,
    pub element_icon: Option<AssetPath>,
    pub icon: Option<AssetPath>,
    pub description: Option<Rich>,
    pub source_order: u32,
}

/// País do jogo como a Encore lista nos relatórios de exploração (`/api/{lang}/arearp`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Region {
    pub id: u32,
    pub name: Localized,
    /// Emblema da facção do país (`IconForceLogo`), branco com transparência.
    pub logo: Option<AssetPath>,
}

// ---------------------------------------------------------------------------
// Builds — sistema de ecos (tabelas do cliente) e build dos guias da Kuro
// ---------------------------------------------------------------------------

/// Um time que a comunidade mediu: dano por rotação, na média de quatro seguidas.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeasuredTeam {
    /// Sempre três pessoas diferentes.
    pub members: Vec<MeasuredMember>,
    /// A linha como a pessoa escreveu ("Lucilla S0R1, SK S0R1").
    pub setup: String,
    pub total: f64,
    /// Aba da planilha (`gid`).
    pub page: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeasuredMember {
    pub id: u32,
    /// Cadeia e refinamento, quando a linha diz.
    #[serde(default)]
    pub chain: Option<u8>,
    #[serde(default)]
    pub rank: Option<u8>,
}

/// Sistema de ecos dourados (5★) do jogo. Fonte: tabelas do cliente (`echo_tables`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EchoSystem {
    /// Custo máximo da formação (`PhantomTotalCost`).
    pub total_cost: u32,
    pub max_level: u32,
    /// Níveis que liberam cada sub-atributo.
    pub sub_unlock: Vec<u32>,
    /// Multiplicador do valor base por nível (índice = nível; ×5 no +25).
    pub growth: Vec<f64>,
    /// Atributos principais e o fixo de cada custo.
    pub costs: Vec<CostStats>,
    /// Tipos de sub-atributo, cada um com os valores que pode sortear.
    pub subs: Vec<EchoStat>,
    /// De onde vêm os valores do sorteio (não estão no cliente).
    pub rolls_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CostStats {
    pub cost: u8,
    pub stats: Vec<EchoStat>,
    pub fixed: EchoStat,
}

/// Atributo de eco. `key` = id da propriedade do jogo, com `%` quando é porcentagem (`"8%"` taxa
/// crítica, `"10007"` ATQ fixo, `"10007%"` ATQ%).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EchoStat {
    pub key: String,
    pub pct: bool,
    /// Bônus de dano deste elemento (id da biblioteca).
    #[serde(default)]
    pub element_id: Option<u32>,
    /// Valor no +0 (principal e fixo), na unidade da tela.
    #[serde(default)]
    pub base: f64,
    /// Valores do sorteio (sub-atributos), do menor ao maior.
    #[serde(default)]
    pub rolls: Vec<f64>,
}

impl EchoSystem {
    pub fn cost(&self, cost: u8) -> Option<&CostStats> {
        self.costs.iter().find(|c| c.cost == cost)
    }
    pub fn sub(&self, key: &str) -> Option<&EchoStat> {
        self.subs.iter().find(|s| s.key == key)
    }
    /// Valor de um atributo principal ou fixo no nível `level`.
    pub fn value(&self, s: &EchoStat, level: u32) -> f64 {
        s.base * self.growth.get(level as usize).or(self.growth.last()).copied().unwrap_or(1.0)
    }
    /// Quantos sub-atributos estão liberados no nível `level`.
    pub fn open_subs(&self, level: u32) -> usize {
        self.sub_unlock.iter().filter(|l| **l <= level).count()
    }
}

/// Um guia de um Resonator na plataforma oficial da Kuro: quem escreveu, o time e a build
/// (`/introduction/info`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct GuideBuild {
    pub guide_id: u32,
    pub author: Option<String>,
    /// Título, no idioma do guia.
    #[serde(default)]
    pub title: Option<String>,
    /// Idioma em que o guia foi escrito (`en`, `ja`, `ko`, `zh-Hans`, `zh-Hant`).
    #[serde(default)]
    pub lang: Option<String>,
    /// As duas vagas ao lado do Resonator, na ordem do guia.
    #[serde(default)]
    pub team: Vec<TeamSlot>,
    pub likes: u32,
    /// Quantos guias o Resonator tem.
    pub guides: u32,
    /// Última edição do guia (unix).
    #[serde(default)]
    pub modified: Option<i64>,
    /// Formações de eco: a principal e, quando o guia traz outra, a alternativa.
    pub echoes: Vec<GuideEchoes>,
    /// Armas, na ordem do guia.
    pub weapons: Vec<u32>,
    /// Metas de atributo da build completa, como o guia escreve.
    pub targets: Vec<StatTarget>,
    /// Ordem de subida das habilidades.
    pub skills: Vec<SkillStep>,
    /// As sequências de golpes que o guia ensina (`role.texts[].skillDisplay`).
    #[serde(default)]
    pub combos: Vec<Combo>,
}

/// Uma sequência de golpes de um guia, já sem o idioma dele.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Combo {
    /// Nome que o guia dá quando traz mais de uma, no idioma dele ("Support Combo").
    #[serde(default)]
    pub name: Option<String>,
    pub steps: Vec<ComboStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComboStep {
    pub act: ComboAct,
    /// O guia pede a versão aprimorada.
    #[serde(default)]
    pub enhanced: bool,
    /// O guia pede para segurar o botão.
    #[serde(default)]
    pub hold: bool,
    pub n: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ComboAct {
    Intro,
    Basic,
    Heavy,
    Plunge,
    Skill,
    Liberation,
    Echo,
    Outro,
    /// Resposta ao Uníssono.
    Union,
    Jump,
    Dodge,
}

impl GuideBuild {
    /// O guia traz build (ecos, armas ou habilidades), e não só o time.
    pub fn has_build(&self) -> bool {
        !self.echoes.is_empty() || !self.weapons.is_empty() || !self.skills.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct GuideEchoes {
    /// (Sonata, peças).
    pub sets: Vec<(u32, u32)>,
    /// Eco principal (o da habilidade de eco) e o custo que o guia dá a ele.
    pub main_echo: Option<u32>,
    pub main_cost: Option<u8>,
    /// Os encaixes, com o custo e os atributos que o guia pede. O guia não diz qual eco vai em
    /// cada encaixe (só o principal).
    pub slots: Vec<GuideSlot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GuideSlot {
    pub cost: u8,
    pub main: Option<StatRef>,
    pub fixed: Option<StatRef>,
}

/// Atributo citado num guia: a chave do jogo (veja [`EchoStat::key`]) quando é conhecida, e o nome
/// como o guia escreve (no idioma dele; `en` é o nome do campo desde que só havia guia em inglês).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatRef {
    pub key: Option<String>,
    pub en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StatTarget {
    pub stat: StatRef,
    /// Valor como o guia escreve (`"65.0%"`, `"2000"`).
    pub amount: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkillStep {
    /// Tipo da habilidade em inglês, como o guia escreve (`"Resonance Skill"`).
    pub kind: String,
    pub level: Option<u32>,
    /// Ligação com o próximo passo (`linkNextType` da plataforma: 4 = depois, 0 = fim).
    pub link: u8,
}

/// Chave do atributo (veja [`EchoStat::key`]) pelo nome em inglês que os guias usam.
pub fn stat_key_from_en(en: &str) -> Option<&'static str> {
    Some(match en.trim() {
        "Crit. Rate" => "8%",
        "Crit. DMG" => "9%",
        "Energy Regen" => "11%",
        "Healing Bonus" => "35%",
        "Resonance Skill DMG Bonus" => "14%",
        "Basic Attack DMG Bonus" => "17%",
        "Heavy Attack DMG Bonus" => "18%",
        "Resonance Liberation DMG Bonus" => "19%",
        "HP" => "10002",
        "HP%" => "10002%",
        "ATK" => "10007",
        "ATK%" => "10007%",
        "DEF" => "10010",
        "DEF%" => "10010%",
        // `DamageChangeElementN` na propertyindex: N = id do elemento (1 Glacio … 6 Havoc).
        "Glacio DMG Bonus" => "22%",
        "Fusion DMG Bonus" => "23%",
        "Electro DMG Bonus" => "24%",
        "Aero DMG Bonus" => "25%",
        "Spectro DMG Bonus" => "26%",
        "Havoc DMG Bonus" => "27%",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inimigo_eco_e_resistencia_saem_do_que_a_fonte_diz() {
        let monster = |id: u32, name: &str, text: &str| serde_json::json!({ "id": id, "name": { "pt": name }, "class": 1, "element_name": { "pt": "Térmico" }, "description": text, "source_order": id });
        let echo = |id: u32, name: &str, equippable: bool| serde_json::json!({ "id": id, "name": { "pt": name }, "class": 0, "sonatas": [], "source_order": id, "equippable": equippable });
        let element = |id: u32, name: &str| serde_json::json!({ "id": id, "key": name, "name": { "pt": name } });
        let lib: Library = serde_json::from_value(serde_json::json!({
            "schema": 1,
            "meta": { "synced_at_unix": 0, "langs": [], "sources": [] },
            "elements": [element(1, "Criogênico"), element(2, "Térmico"), element(3, "Voltaico")],
            "weapon_types": [],
            "resonators": [],
            "echoes": [echo(1, "Lobo", false), echo(2, "Lobo", true)],
            "monsters": [
                monster(1, "Lobo", "Este inimigo tem **maior RES** contra **Dano Criogênico**.\nVive no frio."),
                monster(2, "Lobo", "Este inimigo possui uma **RES mais alta** a **Dano Térmico** e uma **RES mais alta** a **Dano Voltaico**."),
                monster(3, "Dois", "Este inimigo possui maior RES a Todos os Atributos."),
                monster(4, "Três", "Causa o maior Dano Térmico e é resistente. Fraqueza: reduzirá sua RES a Todos os Atributos."),
            ],
        }))
        .unwrap();
        let of = |i: usize| lib.resists(&lib.monsters[i]).iter().map(|e| e.id).collect::<Vec<_>>();
        assert_eq!((of(0), of(1), of(2)), (vec![1], vec![2, 3], vec![1, 2, 3]));
        assert_eq!(lib.echo_of(&lib.monsters[0]).map(|e| e.id), Some(2), "vale o que se equipa");
        assert_eq!(lib.monster_of(&lib.echoes[1]).map(|m| m.id), Some(1));
        assert!(lib.echo_of(&lib.monsters[2]).is_none());
        assert!(of(3).is_empty(), "sem o texto, nada é dito");
    }
}
