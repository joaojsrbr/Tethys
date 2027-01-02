//! O overlay de botões por dentro: o estado dos comandos ([`input`]), o desenho ([`keys`], [`pad`],
//! [`rail`], [`timeline`], com o que têm em comum em [`draw`]), o time ([`team`]) e a moldura ([`geom`],
//! [`bar`]) e a gravação das lutas ([`rec`]).
//!
//! É uma biblioteca porque a aba "Rotação ao vivo" do app mostra a prévia com este mesmo desenho:
//! o que se vê lá é o que aparece no jogo. A leitura das teclas ([`reader`]) é só do executável.

pub mod bar;
pub mod draw;
pub mod geom;
pub mod guide;
pub mod input;
pub mod keys;
pub mod pad;
pub mod rail;
#[cfg(windows)]
pub mod reader;
pub mod rec;
pub mod scene;
pub mod team;
pub mod timeline;
#[cfg(windows)]
pub mod win;
