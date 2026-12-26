//! As cenas animadas do convene: esqueleto 2D com malhas, lido direto do arquivo que a fonte publica.
//!
//! - [`Scene::parse`]: esqueleto (`.skel`, versão 4.1) + mapa do recorte (`.atlas`) → dados imutáveis.
//! - [`Pose::seek`]: aplica a animação no instante `t` e resolve ossos e vínculos.
//! - [`Pose::mesh`]: triângulos prontos para a placa de vídeo, na ordem de pintura.
//!
//! Só contas: sem rede, sem imagem e sem janela. O arquivo vem de fora, então a leitura confere cada
//! índice e tamanho: arquivo quebrado vira `Err`, nunca pânico.
//!
//! Conferência contra valores de referência (arquivos locais, fora do repositório):
//! `TETHYS_SCENES=<pasta> cargo test -p tethys-scene --release -- --ignored --nocapture`.

mod affine;
mod atlas;
mod constraints;
mod data;
mod keys;
mod mesh;
mod pose;
mod read;

pub use data::Scene;
pub use mesh::{Blend, Mesh, Vertex};
pub use pose::Pose;

/// As folhas de imagem que um recorte (`.atlas`) usa, na ordem em que devem ser empilhadas.
pub fn pages(atlas: &str) -> std::result::Result<Vec<String>, Error> {
    Ok(atlas::Atlas::parse(atlas)?.pages)
}

/// Erro de leitura: o que faltou ou não bate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub(crate) type Result<T> = std::result::Result<T, Error>;

pub(crate) fn bad<T>(what: impl Into<String>) -> Result<T> {
    Err(Error(what.into()))
}

#[cfg(test)]
mod reference;
