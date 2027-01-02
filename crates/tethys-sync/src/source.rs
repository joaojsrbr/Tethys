//! Contrato de uma fonte de dados. Cada fonte (Encore, futuras APIs oficiais/comunitárias)
//! devolve um `Batch` normalizado e a lista de assets de que precisa. O motor cuida do resto.

use crate::model::*;
use anyhow::Result;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AssetRequest {
    pub url: String,
    /// Caminho relativo à pasta do app onde o arquivo fica guardado.
    pub path: AssetPath,
}

#[derive(Debug, Default)]
pub struct Batch {
    pub elements: Vec<Element>,
    pub weapon_types: Vec<WeaponType>,
    pub resonators: Vec<Resonator>,
    pub details: Vec<ResonatorDetail>,
    pub details_failed: Vec<String>,
    pub weapons: Vec<Weapon>,
    pub weapon_details: Vec<WeaponDetail>,
    pub items: Vec<Item>,
    pub echoes: Vec<Echo>,
    pub echo_details: Vec<EchoDetail>,
    pub sonatas: Vec<Sonata>,
    pub monsters: Vec<Monster>,
    pub regions: Vec<Region>,
    pub assets: Vec<AssetRequest>,
    /// Complementos de uma fonte secundária, aplicados por id às fichas de outra fonte.
    pub resonator_extras: Vec<ResonatorExtra>,
    /// EXP de cada material de EXP, por id de item.
    pub item_exp: Vec<(u32, ItemExp)>,
    /// Tipo e origem dos materiais.
    pub item_origin: Vec<ItemOrigin>,
    /// Ids equivalentes que a fonte declara (ex.: as duas variantes do Rover de um elemento).
    /// O motor troca o id que a biblioteca não conhece pelo equivalente que ela conhece.
    pub id_aliases: Vec<(u32, u32)>,
    /// Sistema de ecos do jogo (tabelas do cliente).
    pub echo_system: Option<EchoSystem>,
    /// Times que a comunidade mediu, ainda com os nomes que ela escreveu.
    pub measured: Vec<MeasuredRow>,
}

/// Uma linha da planilha de dano por rotação, antes de saber quem é quem.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredRow {
    /// A aba (`gid`) e o nome dela.
    pub page: u32,
    pub tab: String,
    pub title: String,
    pub setup: String,
    pub total: f64,
}

/// O nome e o texto de uma habilidade em inglês, com o tipo como o jogo o chama ("Forte Circuit").
#[derive(Debug, Clone, PartialEq)]
pub struct SkillText {
    pub kind: String,
    pub name: String,
    pub description: Rich,
}

/// O que uma fonte secundária acrescenta à ficha de um Resonator (sem substituir nada).
#[derive(Debug, Clone, Default)]
pub struct ResonatorExtra {
    pub id: u32,
    pub recommended_weapons: Vec<u32>,
    pub level_exp: Vec<u32>,
    pub team: Option<TeamRec>,
    pub build: Option<GuideBuild>,
    pub guides: Vec<GuideBuild>,
    pub damage: Vec<DamageRow>,
    /// Nome e texto das habilidades em inglês, para quem ainda não tem tradução.
    pub skill_texts: Vec<SkillText>,
    pub tune_boost: u32,
}

/// `raw_sink(caminho_relativo, bytes)` guarda a resposta bruta para auditoria e proveniência.
pub type RawSink<'a> = &'a (dyn Fn(&str, &[u8]) -> Result<()> + Sync);

pub trait Source: Send + Sync {
    fn info(&self, langs: &[String]) -> SourceInfo;
    fn fetch(&self, http: &dyn crate::http::Http, langs: &[String], raw_sink: RawSink) -> Result<Batch>;
}
