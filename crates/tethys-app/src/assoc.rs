//! Dois cliques num `.tethysrun` abrem a luta no TETHYS.
//!
//! - O registro é só do usuário (`HKCU\Software\Classes`). O instalador faz o mesmo
//!   (`installer/tethys.iss`); na versão portátil, é o botão do Histórico.
//! - O Windows abre outro `tethys.exe` com o arquivo. Ele deixa o pedido na pasta de dados
//!   ([`tethys_sync::overlay::request_open`]) e, se já houver uma janela, traz ela para a frente e sai.

use anyhow::Result;
use std::path::PathBuf;

/// O arquivo de luta passado na linha de comando.
pub fn file_arg(args: &[String]) -> Option<PathBuf> {
    let p = PathBuf::from(args.get(1)?);
    let ours = p.extension().is_some_and(|e| e.eq_ignore_ascii_case(tethys_sync::run::EXT));
    (ours && p.is_file()).then(|| std::path::absolute(&p).unwrap_or(p))
}

#[cfg(windows)]
mod sys {
    use super::*;
    use anyhow::{anyhow, bail};

    const HKCU: isize = 0x8000_0001_u32 as i32 as isize;
    const REG_SZ: u32 = 1;
    const RRF_RT_REG_SZ: u32 = 2;
    const EXT_KEY: &str = r"Software\Classes\.tethysrun";
    const PROG: &str = "TETHYS.Luta";
    const COMMAND_KEY: &str = r"Software\Classes\TETHYS.Luta\shell\open\command";

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, kind: u32, data: *const u16, bytes: u32) -> i32;
        fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, bytes: *mut u32) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(event: i32, flags: u32, a: *const u8, b: *const u8);
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> isize;
        fn IsIconic(w: isize) -> i32;
        fn ShowWindow(w: isize, show: i32) -> i32;
        fn SetForegroundWindow(w: isize) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn command() -> Option<String> {
        Some(format!("\"{}\" \"%1\"", std::env::current_exe().ok()?.display()))
    }

    /// O valor padrão de uma chave.
    fn get(sub: &str) -> Option<String> {
        let mut buf = [0u16; 1024];
        let mut bytes = std::mem::size_of_val(&buf) as u32;
        // SAFETY: `sub` termina em zero e `bytes` é o tamanho de `buf`.
        let r = unsafe { RegGetValueW(HKCU, wide(sub).as_ptr(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr(), &mut bytes) };
        let n = (bytes as usize / 2).saturating_sub(1).min(buf.len());
        (r == 0).then(|| String::from_utf16_lossy(&buf[..n]))
    }

    fn set(sub: &str, value: &str) -> Result<()> {
        let v = wide(value);
        // SAFETY: as strings terminam em zero e vivem até o fim da chamada, que copia os dados.
        match unsafe { RegSetKeyValueW(HKCU, wide(sub).as_ptr(), std::ptr::null(), REG_SZ, v.as_ptr(), (v.len() * 2) as u32) } {
            0 => Ok(()),
            e => bail!("código {e}"),
        }
    }

    /// Os `.tethysrun` já abrem neste executável.
    pub fn registered() -> bool {
        get(EXT_KEY).as_deref() == Some(PROG) && get(COMMAND_KEY).zip(command()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(&b))
    }

    pub fn register() -> Result<()> {
        let cmd = command().ok_or_else(|| anyhow!("não achei o executável"))?;
        set(r"Software\Classes\TETHYS.Luta", "Luta do TETHYS")?;
        set(COMMAND_KEY, &cmd)?;
        set(EXT_KEY, PROG)?;
        // SAFETY: SHCNE_ASSOCCHANGED não usa os ponteiros.
        unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()) };
        Ok(())
    }

    /// Traz a janela que já está aberta para a frente. `false`: não há nenhuma.
    pub fn show_open(title: &str) -> bool {
        // SAFETY: o título termina em zero; um identificador velho só faz as chamadas falharem.
        unsafe {
            let w = FindWindowW(std::ptr::null(), wide(title).as_ptr());
            if w == 0 {
                return false;
            }
            if IsIconic(w) != 0 {
                ShowWindow(w, 9); // SW_RESTORE
            }
            SetForegroundWindow(w);
            true
        }
    }
}

#[cfg(windows)]
pub use sys::{register, registered, show_open};

/// Fora do Windows não há o que registrar (nem o overlay): o botão não aparece.
#[cfg(not(windows))]
pub fn registered() -> bool {
    true
}

#[cfg(not(windows))]
pub fn register() -> Result<()> {
    Ok(())
}

#[cfg(not(windows))]
pub fn show_open(_title: &str) -> bool {
    false
}
