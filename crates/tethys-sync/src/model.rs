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
