//! # tethys-input
//!
//! Overlay de botões do TETHYS: mostra por cima do jogo os comandos que você aperta, no teclado
//! e mouse ou no controle (XInput), numa linha do tempo com o ícone da habilidade de quem está em
//! campo (o time vem da aba Rotação ao vivo, do app). Dois estilos: Trilho e Lista.
//!
//! - Roda à parte e como administrador: o jogo roda elevado, e o Windows não entrega o estado do
//!   teclado de uma janela elevada a um processo comum. O TETHYS continua sem privilégio.
//! - Lê só os comandos escolhidos na aba ([`tethys_sync::overlay::Binds`]; de início, os do
//!   esquema padrão do jogo) e só com a janela do jogo na frente, ou com o próprio overlay na
//!   frente no modo Ajustar (para testar sem o jogo). Fora disso, só o atalho de ajustar.
//!   Digitação em outro programa não é lida nem guardada.
//! - De início nada é gravado: o que aparece some sozinho (ou fica parado enquanto você congela).
//!   Com a gravação ligada na aba ou no atalho, cada luta vai para o histórico do app
//!   ([`tethys_input::rec`]), só no PC da pessoa.
//! - O que aparece, o tamanho e o lugar vêm de `overlay/` ([`tethys_sync::overlay`]), relidos
//!   quando mudam.
//! - No jogo, a janela tem o tamanho do overlay e o clique atravessa. No modo Ajustar ela cobre a
//!   tela inteira e o overlay é uma moldura dentro dela ([`geom`]): mover e redimensionar não
//!   mexem na janela, então nada pisca nem se perde no meio do gesto.
//! - Fecha quando o TETHYS pede (`overlay/.parar`), quando o TETHYS fecha ou pelo X da barra.
//!
//! `tethys-input --data <pasta do app> [--parent <pid>]`

// Sem console, nem no build de desenvolvimento (a janela preta aparecia junto com o overlay).
#![windows_subsystem = "windows"]

#[cfg(all(windows, debug_assertions))]
mod foto;
#[cfg(all(windows, debug_assertions))]
mod gesture_demo;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() -> eframe::Result {
    window::run()
}

/// O overlay só existe no Windows (o jogo também).
#[cfg(not(windows))]
fn main() {}
