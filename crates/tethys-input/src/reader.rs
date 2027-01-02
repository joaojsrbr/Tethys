//! A leitura das teclas, do mouse e do controle, a cada 4 ms.
//!
//! Só os comandos escolhidos na aba entram, e só com a janela do jogo na frente (ou a do overlay,
//! no modo Ajustar). Fora disso, só o atalho de ajustar.

use crate::input::{demo, now_ms, Gamepad, Live};
use crate::obs::Hub;
use crate::win;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tethys_sync::overlay::{self, Cmd, Hotkey, Hotkeys, Shortcut};

/// Intervalo de leitura: 4 ms pega até toque rápido de 30 ms.
const POLL: Duration = Duration::from_millis(4);

fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Ctrl, Shift e Alt apertados agora.
#[derive(Clone, Copy, Default)]
struct Mods {
    ctrl: bool,
    shift: bool,
    alt: bool,
}

/// As teclas de apoio são exatamente as do atalho. Uma tecla F sozinha vale com qualquer uma
/// apertada (correr com Shift não pode travar o atalho).
fn mods_match(k: Hotkey, m: Mods) -> bool {
    let alone = !(k.ctrl || k.shift || k.alt);
    k.vk != 0 && (alone || (k.ctrl, k.shift, k.alt) == (m.ctrl, m.shift, m.alt))
}

/// Esta tecla agora é parte de um atalho, não um comando: a letra dele com as de apoio apertadas,
/// ou uma das de apoio junto com outra (Shift com Ctrl apertado não é esquiva).
fn part_of_hotkey(keys: &Hotkeys, vk: u16, m: Mods) -> bool {
    let (is_ctrl, is_shift, is_alt) = (matches!(vk, 0xA2 | 0xA3), matches!(vk, 0xA0 | 0xA1), matches!(vk, 0xA4 | 0xA5));
    Shortcut::ALL.into_iter().map(|s| keys.get(s)).filter(|k| k.vk != 0).any(|k| {
        if k.vk == vk {
            return mods_match(k, m);
        }
        let mine = (is_ctrl && k.ctrl) || (is_shift && k.shift) || (is_alt && k.alt);
        mine && ((!is_ctrl && k.ctrl && m.ctrl) || (!is_shift && k.shift && m.shift) || (!is_alt && k.alt && m.alt))
    })
}

pub fn read(data: PathBuf, parent: Option<u32>, live: Arc<Mutex<Live>>, hub: Arc<Hub>, ctx: egui::Context, demo_mode: bool) {
    let parent = parent.and_then(win::Process::open);
    let (mut fg, mut game, mut own) = (0isize, false, false);
    let mut pad_user: Option<u32> = None;
    let mut last_scan = i64::MIN;
    let mut last_beat = i64::MIN;
    let mut last_files = i64::MIN;
    let watched = [overlay::CONFIG, overlay::TEAM, overlay::PLACE, tethys_sync::target::FILE].map(|f| overlay::dir(&data).join(f));
    let mut stamps = watched.clone().map(|p| mtime(&p));
    let mut held = [false; Shortcut::N];
    loop {
        let t = now_ms();
        let h = win::foreground();
        if h != fg {
            fg = h;
            own = win::is_own(h);
            game = win::is_game(h);
        } else if !game && !own && t.saturating_sub(last_beat) >= 1_000 {
            // O jogo cria a janela antes de pôr o título: confere de novo a cada segundo.
            game = win::is_game(h);
        }
        // Só no build de desenvolvimento: teclas de mentira, e as de verdade não são lidas.
        let fake = demo_mode.then(|| demo(t));
        let game = game || fake.is_some();
        // Controle: procurar um ligado custa (o XInput demora com porta vazia), então só a cada 1 s.
        let real_pad = match pad_user {
            Some(u) => win::pad(u).or_else(|| {
                pad_user = None;
                None
            }),
            None if t.saturating_sub(last_scan) > 1_000 => {
                last_scan = t;
                (0..4).find_map(|u| win::pad(u).map(|p| (u, p))).map(|(u, p)| {
                    pad_user = Some(u);
                    p
                })
            }
            None => None,
        };
        let mut l = live.lock().unwrap();
        if h != 0 && !own {
            l.behind = h;
        }
        let mut changed = l.game != game;
        l.game = game;

        // Atalhos. O de ajustar funciona fora do jogo também (para trazer a barra de volta na área
        // de trabalho); os outros, só com o jogo ou o overlay na frente.
        let keys = l.hotkeys;
        let mods = if fake.is_some() { Mods::default() } else { Mods { ctrl: win::down(0x11), shift: win::down(0x10), alt: win::down(0x12) } };
        for (i, s) in Shortcut::ALL.into_iter().enumerate() {
            let k = keys.get(s);
            let here = game || own || s == Shortcut::Adjust;
            let on = here && fake.is_none() && mods_match(k, mods) && win::down(k.vk as i32);
            if on && !held[i] {
                l.fired[i] = true;
                changed = true;
            }
            held[i] = on;
        }

        // Lê com o jogo na frente ou, no modo Ajustar, com o overlay na frente (para testar).
        let reading = (game || (own && l.adjust)) && l.frozen.is_none();
        let pad = match &fake {
            Some((_, p)) => *p,
            None => real_pad.unwrap_or_default(),
        };
        let (binds, mouse_busy) = (l.binds, l.mouse_busy && !game);
        let down = |c: Cmd| match &fake {
            Some((cmds, _)) => cmds.contains(&c),
            None => {
                let vk = binds.get(c);
                // No teste, os cliques na moldura e na barra são de ajuste, não comandos.
                vk != 0 && win::down(vk as i32) && !(mouse_busy && vk <= 6) && !part_of_hotkey(&keys, vk, mods)
            }
        };
        // Quem estava em campo antes desta leitura: se ela é a primeira troca, a luta começa nele.
        let slot = l.active;
        changed |= l.feed(|c| reading && down(c), if reading { pad } else { Gamepad::default() }, t);
        // A gravação só vale no jogo, e o atalho Congelar para a linha do tempo, não a luta.
        let recording = game && !l.adjust && fake.is_none();
        changed |= l.rec.feed(|c| recording && down(c), if recording { pad } else { Gamepad::default() }, slot, t);

        // Arquivos que o app escreve: relidos quando mudam (4×/s, barato).
        if t.saturating_sub(last_files) >= 250 {
            last_files = t;
            let now_stamps = watched.clone().map(|p| mtime(&p));
            if now_stamps != stamps {
                stamps = now_stamps;
                l.reload = true;
                changed = true;
            }
        }
        if t.saturating_sub(last_beat) >= 1_000 {
            last_beat = t;
            // Com o jogo aberto, o overlay fica mesmo se o TETHYS fechar (ou reiniciar para
            // atualizar): sumir no meio da luta seria pior. Sem os dois, fecha.
            let orphan = parent.as_ref().is_some_and(win::Process::exited) && !win::game_open();
            if overlay::take_stop(&data) || orphan {
                l.rec.finish(t, false);
                overlay::clear(&data);
                l.stop = true;
                drop(l);
                ctx.request_repaint();
                return;
            }
            let _ = overlay::write_alive(&data, &overlay::Alive { pid: std::process::id(), beat: t, game, obs: hub.state(t) });
        }
        l.rev += changed as u64;
        drop(l);
        if changed {
            ctx.request_repaint();
        }
        std::thread::sleep(POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atalho_nao_vira_comando() {
        let mut keys = Hotkeys::default();
        keys.set(Shortcut::Keys, Hotkey { ctrl: true, shift: true, alt: false, vk: 0x4B });
        let none = Mods::default();
        let ctrl = Mods { ctrl: true, ..none };
        let both = Mods { ctrl: true, shift: true, ..none };
        // Shift sozinho é esquiva; com Ctrl, é o começo de um atalho.
        assert!(!part_of_hotkey(&keys, 0xA0, Mods { shift: true, ..none }));
        assert!(part_of_hotkey(&keys, 0xA0, both));
        // A letra do atalho só é dele com as de apoio.
        assert!(!part_of_hotkey(&keys, 0x4B, ctrl));
        assert!(part_of_hotkey(&keys, 0x4B, both));
        assert!(!part_of_hotkey(&keys, 0x45, both));
    }

    #[test]
    fn apoio_exato_menos_na_tecla_f() {
        let k = Hotkeys::default().get(Shortcut::Adjust);
        assert!(mods_match(k, Mods { ctrl: true, ..Mods::default() }));
        assert!(!mods_match(k, Mods { ctrl: true, shift: true, alt: true }));
        let f9 = Hotkey { vk: 0x78, ..Default::default() };
        assert!(mods_match(f9, Mods { shift: true, ..Mods::default() }));
        assert!(!mods_match(Hotkey::default(), Mods::default()));
    }
}
