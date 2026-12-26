//! TETHYS, a conta de dano: tudo o que o app calcula sobre build, equipe e golpe sai daqui.
//!
//! - [`formula`]: atributo e golpe como o cliente do jogo calcula, com os mesmos arredondamentos.
//! - [`effect`]: lê os bônus nos textos do jogo (inerentes, cadeia, armas, sonatas, ecos).
//!
//! - [`kit`]: golpes, atributos e bônus de cada personagem, arma, eco e sonata, tirados das fichas.
//! - [`negative`]: o dano próprio dos efeitos negativos, por acúmulo.
//! - [`routes`]: a rotação de cada pessoa em golpes da ficha, com os modos de quem tem mais de um.
//! - [`run`]: joga a rotação do time e soma; responde "e se" sem jogar de novo.
//! - [`tune`]: quanto rende cada sorteio e cada principal, e qual é o teto.
//!
//! Só contas: não lê arquivo, não faz rede e não desenha.

mod chains;
pub mod effect;
pub mod formula;
pub mod kit;
pub mod negative;
pub mod routes;
pub mod rules;
pub mod run;
pub mod text;
#[cfg(test)]
mod squads;
pub mod tune;
