//! O esquema de teclas e de controle do próprio jogo, lido do `Input.ini` que ele grava (texto
//! puro, na pasta `Saved/Config`). Só leitura, e só as linhas dos comandos de combate: nada do
//! processo do jogo é tocado.
//!
//! O nome interno de cada comando está em chinês. A Ruptura de Sintonia (Tune Break) não tem linha
//! própria: usa a da interação (`通用交互`, F no teclado e B no controle por padrão).

use crate::overlay::{Binds, Cmd, PadBinds};
use std::path::{Path, PathBuf};

const TAIL: &str = "Config/WindowsNoEditor/Input.ini";

/// Comando do overlay ↔ nome interno do jogo. A esquiva aceita duas teclas e é tratada à parte.
const ACTIONS: [(Cmd, &str); 14] = [
    (Cmd::Slot1, "切换角色1"),
    (Cmd::Slot2, "切换角色2"),
    (Cmd::Slot3, "切换角色3"),
    (Cmd::Echo, "幻象2"),
    (Cmd::Tool, "幻象1"),
    (Cmd::Resonance, "技能1"),
    (Cmd::Liberation, "大招"),
    (Cmd::Break, "通用交互"),
    (Cmd::Attack, "攻击"),
    (Cmd::Evade, "闪避"),
    (Cmd::Jump, "跳跃"),
    (Cmd::Lock, "锁定目标"),
    (Cmd::Up, "向前移动"),
    (Cmd::Left, "向左移动"),
];
const MORE: [(Cmd, &str); 2] = [(Cmd::Down, "向后移动"), (Cmd::Right, "向右移动")];

/// O `Input.ini` do jogo instalado (o usado por último, se houver mais de um).
pub fn find() -> Option<PathBuf> {
    // `…/Client/Saved/Logs/Client.log` → `…/Client/Saved/Config/…`
    crate::convene::find_logs().iter().filter_map(|log| Some(log.parent()?.parent()?.join(TAIL))).find(|p| p.is_file())
}

/// O esquema do arquivo; `None` se ele não tem os comandos esperados.
pub fn read(path: &Path) -> Option<(Binds, PadBinds)> {
    parse(&String::from_utf8_lossy(&std::fs::read(path).ok()?))
}

fn parse(text: &str) -> Option<(Binds, PadBinds)> {
    // ActionMappings=(ActionName="跳跃",bShift=False,…,Key=SpaceBar)
    let rows: Vec<(&str, &str)> = text
        .lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("ActionMappings=(ActionName=\"")?;
            let (name, rest) = rest.split_once('"')?;
            let key = rest.rsplit_once("Key=")?.1.trim_end_matches(')');
            Some((name, key))
        })
        .collect();
    let keys = |name: &str| rows.iter().filter(|r| r.0 == name).map(|r| r.1).collect::<Vec<_>>();
    let vks = |name: &str| keys(name).into_iter().filter_map(vk).collect::<Vec<u16>>();
    // Sem o ataque e as trocas, o arquivo é de outra coisa (ou o jogo mudou os nomes).
    if vks("攻击").is_empty() || vks("切换角色1").is_empty() {
        return None;
    }
    let (mut binds, mut pad) = (Binds::default(), PadBinds::default());
    for (c, name) in ACTIONS.iter().chain(&MORE) {
        let k = vks(name);
        binds.put(*c, k.first().copied().unwrap_or(0));
        if *c == Cmd::Evade {
            binds.put(Cmd::Evade2, k.get(1).copied().unwrap_or(0));
        }
        pad.put(*c, keys(name).into_iter().find_map(button));
    }
    Some((binds, pad))
}

/// Botão do controle (índice de `overlay::PAD_BUTTONS`) pelo nome do Unreal.
fn button(key: &str) -> Option<usize> {
    Some(match key.strip_prefix("Gamepad_")? {
        "FaceButton_Bottom" => 0,
        "FaceButton_Right" => 1,
        "FaceButton_Left" => 2,
        "FaceButton_Top" => 3,
        "LeftShoulder" => 4,
        "RightShoulder" => 5,
        "LeftThumbstick" => 6,
        "RightThumbstick" => 7,
        "DPad_Up" => 8,
        "DPad_Down" => 9,
        "DPad_Left" => 10,
        "DPad_Right" => 11,
        "Special_Left" => 12,
        "Special_Right" => 13,
        "LeftTrigger" => 14,
        "RightTrigger" => 15,
        _ => return None,
    })
}

/// Código virtual do Windows pelo nome da tecla no Unreal.
fn vk(key: &str) -> Option<u16> {
    const WORDS: [&str; 10] = ["Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];
    if let [b] = key.as_bytes() {
        return b.is_ascii_uppercase().then_some(*b as u16);
    }
    if let Some(i) = WORDS.iter().position(|w| *w == key) {
        return Some(0x30 + i as u16);
    }
    if let Some(i) = key.strip_prefix("NumPad").and_then(|w| WORDS.iter().position(|x| *x == w)) {
        return Some(0x60 + i as u16);
    }
    if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=12).contains(n)) {
        return Some(0x6F + n);
    }
    Some(match key {
        "LeftMouseButton" => 0x01,
        "RightMouseButton" => 0x02,
        "MiddleMouseButton" => 0x04,
        "ThumbMouseButton" => 0x05,
        "ThumbMouseButton2" => 0x06,
        "BackSpace" => 0x08,
        "Tab" => 0x09,
        "Enter" => 0x0D,
        "CapsLock" => 0x14,
        "SpaceBar" => 0x20,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "Left" => 0x25,
        "Up" => 0x26,
        "Right" => 0x27,
        "Down" => 0x28,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "LeftShift" => 0xA0,
        "RightShift" => 0xA1,
        "LeftControl" => 0xA2,
        "RightControl" => 0xA3,
        "LeftAlt" => 0xA4,
        "RightAlt" => 0xA5,
        "Semicolon" => 0xBA,
        "Equals" => 0xBB,
        "Comma" => 0xBC,
        "Hyphen" => 0xBD,
        "Period" => 0xBE,
        "Slash" => 0xBF,
        "Tilde" => 0xC0,
        "LeftBracket" => 0xDB,
        "Backslash" => 0xDC,
        "RightBracket" => 0xDD,
        "Apostrophe" => 0xDE,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ini(rows: &[(&str, &str)]) -> String {
        let mut s = String::from("[/Script/Engine.InputSettings]\r\n");
        for (n, k) in rows {
            s.push_str(&format!("ActionMappings=(ActionName=\"{n}\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key={k})\r\n"));
        }
        s
    }

    #[test]
    fn le_o_esquema_do_jogo() {
        let t = ini(&[
            ("切换角色1", "One"),
            ("切换角色1", "Gamepad_DPad_Up"),
            ("攻击", "ThumbMouseButton"),
            ("攻击", "Gamepad_FaceButton_Left"),
            ("闪避", "RightMouseButton"),
            ("闪避", "LeftShift"),
            ("闪避", "Gamepad_RightShoulder"),
            ("通用交互", "G"),
            ("通用交互", "Gamepad_FaceButton_Right"),
            ("向前移动", "Gamepad_LeftStick_Up"),
            ("向前移动", "W"),
        ]);
        let (b, p) = parse(&t).unwrap();
        assert_eq!((b.get(Cmd::Slot1), b.get(Cmd::Attack), b.get(Cmd::Break), b.get(Cmd::Up)), (0x31, 0x05, 0x47, 0x57));
        assert_eq!((b.get(Cmd::Evade), b.get(Cmd::Evade2)), (0x02, 0xA0));
        // Comando que o arquivo não traz fica sem tecla: nada é inventado.
        assert_eq!((b.get(Cmd::Jump), p.get(Cmd::Jump)), (0, None));
        assert_eq!((p.get(Cmd::Slot1), p.get(Cmd::Attack), p.get(Cmd::Evade), p.get(Cmd::Break), p.get(Cmd::Up)), (Some(8), Some(2), Some(5), Some(1), None));
        assert!(parse("[outra coisa]").is_none());
    }
}
