//! Chamadas do Windows: teclado, controle (XInput), janela em primeiro plano e a janela do overlay.

use crate::input::Gamepad;

type Hwnd = isize;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn GetForegroundWindow() -> Hwnd;
    fn GetClassNameW(h: Hwnd, buf: *mut u16, max: i32) -> i32;
    fn GetWindowTextW(h: Hwnd, buf: *mut u16, max: i32) -> i32;
    fn FindWindowExW(parent: Hwnd, after: Hwnd, class: *const u16, title: *const u16) -> Hwnd;
    fn GetWindowThreadProcessId(h: Hwnd, pid: *mut u32) -> u32;
    fn SetLayeredWindowAttributes(h: Hwnd, key: u32, alpha: u8, flags: u32) -> i32;
    fn GetWindowLongPtrW(h: Hwnd, i: i32) -> isize;
    fn SetWindowLongPtrW(h: Hwnd, i: i32, v: isize) -> isize;
    fn SetWindowPos(h: Hwnd, after: Hwnd, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn GetWindowRect(h: Hwnd, r: *mut [i32; 4]) -> i32;
    fn GetClientRect(h: Hwnd, r: *mut [i32; 4]) -> i32;
    fn ClientToScreen(h: Hwnd, p: *mut [i32; 2]) -> i32;
    fn SetWindowRgn(h: Hwnd, rgn: isize, redraw: i32) -> i32;
    fn GetCursorPos(p: *mut [i32; 2]) -> i32;
    fn SetForegroundWindow(h: Hwnd) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn GetDpiForSystem() -> u32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateRectRgn(l: i32, t: i32, r: i32, b: i32) -> isize;
    fn DeleteObject(o: isize) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn CloseHandle(h: isize) -> i32;
    fn FileTimeToSystemTime(ft: *const u64, st: *mut [u16; 8]) -> i32;
    fn SystemTimeToTzSpecificLocalTime(tz: *const u8, utc: *const [u16; 8], local: *mut [u16; 8]) -> i32;
}

/// Um instante (Unix ms) no fuso do PC: ano, mês, dia, hora e minuto.
pub fn local_time(unix_ms: i64) -> Option<[u16; 5]> {
    // FILETIME: passos de 100 ns desde 1601.
    let ft = u64::try_from(unix_ms.checked_add(11_644_473_600_000)?.checked_mul(10_000)?).ok()?;
    let (mut utc, mut local) = ([0u16; 8], [0u16; 8]);
    // SAFETY: ponteiros para valores locais do tamanho de FILETIME e SYSTEMTIME (alinhados); fuso
    // nulo = o do sistema.
    let ok = unsafe { FileTimeToSystemTime(&ft, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) != 0 };
    // SYSTEMTIME: ano, mês, dia da semana, dia, hora, minuto, segundo, ms.
    ok.then(|| [local[0], local[1], local[3], local[4], local[5]])
}
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(h: Hwnd, attr: u32, value: *const u32, size: u32) -> i32;
    fn DwmExtendFrameIntoClientArea(h: Hwnd, margins: *const [i32; 4]) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn IsUserAnAdmin() -> i32;
    fn ShellExecuteW(h: Hwnd, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_admin() -> bool {
    // SAFETY: sem argumentos; só consulta o token do processo.
    unsafe { IsUserAnAdmin() != 0 }
}

/// Reabre este executável como administrador (o Windows mostra o pedido) com os mesmos
/// argumentos. `true` se a cópia elevada abriu; a atual deve fechar.
pub fn elevate(args: &[String]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let params = args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ");
    let (verb, file, params) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&params));
    // SAFETY: strings terminadas em zero que vivem até o fim da chamada.
    unsafe { ShellExecuteW(0, verb.as_ptr(), file.as_ptr(), params.as_ptr(), std::ptr::null(), 4) > 32 }
}

#[repr(C)]
#[derive(Default)]
struct State {
    packet: u32,
    pad: Gamepad,
}

#[link(name = "xinput")]
unsafe extern "system" {
    fn XInputGetState(user: u32, state: *mut State) -> u32;
}

pub fn down(vk: i32) -> bool {
    // SAFETY: só lê o estado da tecla.
    unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
}

/// Tudo o que está apertado agora (teclado e mouse), para a aba do app trocar uma tecla. Shift,
/// Ctrl e Alt saem com o lado (0xA0–0xA5), sem o código genérico repetido.
pub fn pressed() -> Vec<u16> {
    (1u16..0xFF).filter(|vk| !matches!(vk, 0x10..=0x12) && down(*vk as i32)).collect()
}

pub fn foreground() -> isize {
    // SAFETY: sem argumentos; devolve 0 quando não há janela.
    unsafe { GetForegroundWindow() }
}

fn text(h: Hwnd, f: unsafe extern "system" fn(Hwnd, *mut u16, i32) -> i32) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: o buffer tem o tamanho passado.
    let n = unsafe { f(h, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// A janela é deste processo.
pub fn is_own(h: Hwnd) -> bool {
    let mut pid = 0u32;
    // SAFETY: só lê o dono da janela.
    h != 0 && unsafe { GetWindowThreadProcessId(h, &mut pid) } != 0 && pid == std::process::id()
}

/// Devolve o teclado para a janela `h` (o jogo, ao sair do modo Ajustar).
pub fn focus(h: Hwnd) {
    if h != 0 {
        // SAFETY: janela inválida só faz a chamada falhar.
        unsafe { SetForegroundWindow(h) };
    }
}

/// O mouse na tela, em pixels.
pub fn cursor() -> Option<[i32; 2]> {
    let mut p = [0i32; 2];
    // SAFETY: escreve no par passado.
    (unsafe { GetCursorPos(&mut p) } != 0).then_some(p)
}

/// Tamanho do monitor principal (px) e pixels por ponto do sistema (1,0 = 100%).
pub fn screen() -> ([i32; 2], f32) {
    // SAFETY: só consultas; 0 e 1 = SM_CXSCREEN e SM_CYSCREEN.
    unsafe { ([GetSystemMetrics(0), GetSystemMetrics(1)], GetDpiForSystem().max(96) as f32 / 96.0) }
}

/// A janela é a do jogo: classe do Unreal e título do Wuthering Waves. Não abre o processo do
/// jogo (nada de handle no processo protegido pelo anticheat).
pub fn is_game(h: Hwnd) -> bool {
    h != 0 && text(h, GetClassNameW) == "UnrealWindow" && ["Wuthering", "鸣潮"].iter().any(|t| text(h, GetWindowTextW).contains(t))
}

/// As janelas do sistema com essa classe e esse título (`None` = qualquer).
fn windows(class: Option<&str>, title: Option<&str>) -> impl Iterator<Item = Hwnd> {
    let (class, title) = (class.map(wide), title.map(wide));
    let mut after = 0;
    std::iter::from_fn(move || {
        let p = |s: &Option<Vec<u16>>| s.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
        // SAFETY: textos terminados em zero, vivos durante a chamada; 0 = janelas de topo.
        after = unsafe { FindWindowExW(0, after, p(&class), p(&title)) };
        (after != 0).then_some(after)
    })
    // Uma janela que some no meio da busca recomeça a lista: sem limite, ela não teria fim.
    .take(64)
}

/// O jogo está aberto (na frente ou não).
pub fn game_open() -> bool {
    windows(Some("UnrealWindow"), None).any(is_game)
}

/// Estado do controle `user` (0–3), ou `None` se não está ligado.
pub fn pad(user: u32) -> Option<Gamepad> {
    let mut s = State::default();
    // SAFETY: a estrutura tem o layout do XINPUT_STATE.
    (unsafe { XInputGetState(user, &mut s) } == 0).then_some(s.pad)
}

/// Acerta a janela do overlay (achada pelo título, e só se for deste processo):
/// - o clique atravessa porque a janela é "layered" + "transparent"; layered sem atributos não
///   mostra nada do OpenGL, então ela recebe opacidade 255 (o alfa por pixel continua valendo);
/// - sem a moldura, a sombra e os cantos arredondados que o Windows 11 põe em toda janela. O
///   winit deixa o estilo de barra de título mesmo sem decoração, e o Windows desenha 1 px de
///   borda no alto por causa dele: a janela vira "popup" pura.
///
/// `true` quando achou a janela.
///
/// `rect` = `[x, y, largura, altura]` na tela, em pixels: a janela vai para lá na mesma chamada
/// (e o recorte acompanha), sem passar pelos comandos do egui, que chegam um quadro depois.
pub fn fix_overlay_window(title: &str, rect: [i32; 4]) -> bool {
    // Outro overlay ainda fechando tem o mesmo título: procura entre todas até achar a deste.
    let Some(h) = windows(None, Some(title)).find(|h| is_own(*h)) else { return false };
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_LAYERED: isize = 0x0008_0000;
    const LWA_ALPHA: u32 = 0x2;
    const DWMWA_NCRENDERING_POLICY: u32 = 2;
    const DWMNCRP_DISABLED: u32 = 1;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_DONOTROUND: u32 = 1;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    const GWL_STYLE: i32 = -16;
    const WS_POPUP: isize = 0x8000_0000u32 as i32 as isize;
    // Barra de título, menu do sistema, borda de redimensionar, minimizar e maximizar.
    const FRAME: isize = 0x00CF_0000;
    const SWP_FLAGS: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020; // NOSIZE NOMOVE NOZORDER NOACTIVATE FRAMECHANGED
    // SAFETY: `h` é a janela deste processo; os valores têm o tamanho informado.
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_STYLE);
        if style & FRAME != 0 || style & WS_POPUP == 0 {
            SetWindowLongPtrW(h, GWL_STYLE, (style & !FRAME) | WS_POPUP);
            SetWindowPos(h, 0, 0, 0, 0, 0, SWP_FLAGS);
        }
        if GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED != 0 {
            SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        }
        DwmSetWindowAttribute(h, DWMWA_NCRENDERING_POLICY, &DWMNCRP_DISABLED, 4);
        DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_DONOTROUND, 4);
        DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &DWMWA_COLOR_NONE, 4);
        // A "sombra" de janela sem borda do winit estende a moldura 1 px para dentro: é a linha
        // clara no alto. Margem zero tira.
        DwmExtendFrameIntoClientArea(h, &[0, 0, 0, 0]);
        // Por cima de tudo (-1 = HWND_TOPMOST): o jogo pode ter passado na frente. NOSIZE NOMOVE
        // NOACTIVATE.
        SetWindowPos(h, -1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
        let mut at = [0i32; 4];
        if GetWindowRect(h, &mut at) != 0 && at != [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]] {
            SetWindowPos(h, 0, rect[0], rect[1], rect[2], rect[3], 0x0004 | 0x0010); // NOZORDER NOACTIVATE
        }
        // E o que sobra: com a "sombra" ligada (o egui-winit liga em toda janela sem decoração),
        // o winit empurra a área do app 1 px para baixo, e a fileira de cima é moldura que o DWM
        // pinta de claro. Recorta a janela na área do app: fora dela nada aparece.
        let (mut w, mut c) = ([0i32; 4], [0i32; 4]);
        let mut origin = [0i32; 2];
        if GetWindowRect(h, &mut w) != 0 && GetClientRect(h, &mut c) != 0 && ClientToScreen(h, &mut origin) != 0 {
            let (x, y) = (origin[0] - w[0], origin[1] - w[1]);
            let rgn = CreateRectRgn(x, y, x + c[2], y + c[3]);
            // O sistema passa a ser dono da região (não apagar).
            if rgn != 0 && SetWindowRgn(h, rgn, 1) == 0 {
                DeleteObject(rgn);
            }
        }
    }
    true
}

/// O TETHYS que abriu o overlay (para fechar junto).
pub struct Process(isize);

impl Process {
    pub fn open(pid: u32) -> Option<Process> {
        const SYNCHRONIZE: u32 = 0x0010_0000;
        // SAFETY: devolve 0 se não der; o handle é fechado no Drop.
        let h = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
        (h != 0).then_some(Process(h))
    }
    pub fn exited(&self) -> bool {
        // SAFETY: handle válido até o Drop.
        unsafe { WaitForSingleObject(self.0, 0) == 0 }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: handle aberto em `open`.
        unsafe { CloseHandle(self.0) };
    }
}
