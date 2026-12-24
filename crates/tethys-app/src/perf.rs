//! Medidor de desempenho (F3): quadros por segundo, tempo de CPU por quadro, texturas na GPU e
//! memória do processo (desktop) ou do WebAssembly (web). Desligado, custa um `insert_temp`.
//!
//! "Quadros/s" conta só os quadros que o app pintou: parado, o egui não repinta, e o número
//! cai para perto de zero — isso é o esperado (e o que queremos).

use crate::theme::{self, mix, with_alpha, FAINT, LINE, MUTED, PANEL, SIGNAL, STAR, TEXT};
use egui::{pos2, vec2, Align2, Color32, FontId, Id, Rect, Stroke};
use std::collections::VecDeque;

/// Alocador do desktop: o do sistema, contando os bytes vivos (dois atômicos por alocação). Separa
/// o que é do app (heap do Rust) do resto da memória privada (driver de vídeo, sistema).
#[cfg(not(target_arch = "wasm32"))]
pub struct Counting;

#[cfg(not(target_arch = "wasm32"))]
static LIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

// SAFETY: repassa tudo ao alocador do sistema sem mexer nos ponteiros; só soma e subtrai tamanhos.
#[cfg(not(target_arch = "wasm32"))]
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        let p = unsafe { std::alloc::System.alloc(l) };
        if !p.is_null() {
            LIVE.fetch_add(l.size(), std::sync::atomic::Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        unsafe { std::alloc::System.dealloc(p, l) };
        LIVE.fetch_sub(l.size(), std::sync::atomic::Ordering::Relaxed);
    }
    unsafe fn alloc_zeroed(&self, l: std::alloc::Layout) -> *mut u8 {
        let p = unsafe { std::alloc::System.alloc_zeroed(l) };
        if !p.is_null() {
            LIVE.fetch_add(l.size(), std::sync::atomic::Ordering::Relaxed);
        }
        p
    }
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, new: usize) -> *mut u8 {
        let q = unsafe { std::alloc::System.realloc(p, l, new) };
        if !q.is_null() {
            LIVE.fetch_add(new, std::sync::atomic::Ordering::Relaxed);
            LIVE.fetch_sub(l.size(), std::sync::atomic::Ordering::Relaxed);
        }
        q
    }
}

/// Bytes vivos no heap do app (desktop).
pub fn heap_mb() -> Option<f32> {
    #[cfg(not(target_arch = "wasm32"))]
    return Some(LIVE.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1_048_576.0);
    #[cfg(target_arch = "wasm32")]
    None
}

/// Quantos quadros ficam no histórico (gráfico e máximos).
const HISTORY: usize = 120;

#[derive(Clone, Default)]
struct Probe {
    on: bool,
    /// (instante do quadro, ms de CPU do quadro anterior).
    frames: VecDeque<(f64, f32)>,
    /// Memória lida pela última vez (MB) e quando (a leitura no desktop é uma chamada ao sistema).
    mem: Option<(f64, f32)>,
}

fn id() -> Id {
    Id::unique("perf_probe")
}

/// Medidor aberto (lido sem tocar no contexto, para `span` custar nada com ele fechado).
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    /// ms por trecho medido (média móvel), na ordem em que apareceram.
    static SPANS: std::cell::RefCell<Vec<(&'static str, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Mede quanto `f` custa por quadro e mostra no F3 (só com o medidor aberto). Para achar onde o
/// tempo de CPU vai: `perf::span("céu · estrelas", || ...)`.
pub fn span<R>(name: &'static str, f: impl FnOnce() -> R) -> R {
    if !ON.load(std::sync::atomic::Ordering::Relaxed) {
        return f();
    }
    let t0 = web_time::Instant::now();
    let r = f();
    record(name, t0.elapsed().as_secs_f32() * 1000.0);
    r
}

/// Voltas dentro de uma função comprida: cada `lap` mede do ponto anterior até ali.
pub struct Laps(Option<web_time::Instant>);

impl Laps {
    pub fn start() -> Self {
        Laps(ON.load(std::sync::atomic::Ordering::Relaxed).then(web_time::Instant::now))
    }
    pub fn lap(&mut self, name: &'static str) {
        if let Some(t) = self.0 {
            let now = web_time::Instant::now();
            record(name, (now - t).as_secs_f32() * 1000.0);
            self.0 = Some(now);
        }
    }
}

fn record(name: &'static str, ms: f32) {
    SPANS.with(|s| {
        let mut s = s.borrow_mut();
        match s.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) => *v = *v * 0.9 + ms * 0.1,
            None => s.push((name, ms)),
        }
    });
}

/// Quanto tempo (s) fora de foco (ou minimizado) antes de devolver a memória ao sistema.
const TRIM_AFTER: f64 = 2.0;
/// Quanto tempo (s) sem mexer, com o app em foco, antes de fazer o mesmo.
const IDLE_TRIM: f64 = 10.0;

/// Fora de foco: larga as cópias de imagem em CPU e devolve ao Windows as páginas que o app não
/// está usando (`EmptyWorkingSet`). É a maior parte do que o driver de vídeo reserva e só toca
/// ao desenhar; ao voltar, só o que for usado volta para a RAM. Uma vez por saída de foco.
pub fn trim_when_away(ctx: &egui::Context) {
    #[derive(Clone, Copy, Default)]
    struct Away {
        since: Option<f64>,
        done: bool,
    }
    let key = Id::unique("perf_trim");
    let (focused, minimized, input) = ctx.input(|i| (i.viewport().focused.unwrap_or(true), i.viewport().minimized.unwrap_or(false), !i.events.is_empty() || i.pointer.is_moving()));
    let now = ctx.input(|i| i.time);
    let mut a: Away = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
    // Em foco, parado: o mesmo, depois de `IDLE_TRIM` sem mexer (a tela segue viva; só volta para a
    // RAM o que ela usa de verdade).
    let last_input = {
        let k = Id::unique("perf_last_input");
        let t = if input { now } else { ctx.data(|d| d.get_temp::<f64>(k)).unwrap_or(now) };
        ctx.data_mut(|d| d.insert_temp(k, t));
        t
    };
    if focused && !minimized && now - last_input < IDLE_TRIM {
        a = Away::default();
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(IDLE_TRIM - (now - last_input) + 0.05));
    } else if focused && !minimized {
        if !a.done {
            crate::assets::trim(ctx);
            release_pages();
            a.done = true;
        }
    } else {
        let since = *a.since.get_or_insert(now);
        if !a.done {
            if now - since >= TRIM_AFTER {
                crate::assets::trim(ctx);
                release_pages();
                a.done = true;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(TRIM_AFTER - (now - since) + 0.05));
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(key, a));
}

#[cfg(windows)]
fn release_pages() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32EmptyWorkingSet(process: isize) -> i32;
    }
    // SAFETY: pseudo-handle do próprio processo; a chamada só tira páginas do conjunto de trabalho
    // (elas voltam sozinhas, por falta de página, se forem usadas).
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

#[cfg(not(windows))]
fn release_pages() {}

/// Chamado uma vez por quadro, no começo. F3 liga e desliga.
pub fn frame(ctx: &egui::Context, frame: &eframe::Frame) {
    let toggle = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F3));
    // Web: `window.__tethysPerfToggle = true` no console também liga/desliga (sem foco no canvas).
    #[cfg(target_arch = "wasm32")]
    let toggle = toggle
        || web_sys::window().is_some_and(|w| {
            let key = wasm_bindgen::JsValue::from_str("__tethysPerfToggle");
            let on = js_sys::Reflect::get(&w, &key).ok().and_then(|v| v.as_bool()).unwrap_or(false);
            if on {
                let _ = js_sys::Reflect::set(&w, &key, &false.into());
            }
            on
        });
    let mut p: Probe = ctx.data(|d| d.get_temp(id())).unwrap_or_default();
    if toggle {
        p.on = !p.on;
        p.frames.clear();
        ON.store(p.on, std::sync::atomic::Ordering::Relaxed);
        SPANS.with(|s| s.borrow_mut().clear());
    }
    if !p.on {
        if toggle {
            ctx.data_mut(|d| d.insert_temp(id(), p));
        }
        return;
    }
    let now = ctx.input(|i| i.time);
    let cpu = frame.info().cpu_usage.unwrap_or(0.0) * 1000.0;
    p.frames.push_back((now, cpu));
    while p.frames.len() > HISTORY {
        p.frames.pop_front();
    }
    if p.mem.is_none_or(|(t, _)| now - t > 1.0) {
        p.mem = memory_mb().map(|m| (now, m));
    }
    ctx.data_mut(|d| d.insert_temp(id(), p));
}

/// Desenha o medidor por cima de tudo (chamado no fim do quadro).
pub fn paint(ctx: &egui::Context) {
    let Some(p) = ctx.data(|d| d.get_temp::<Probe>(id())) else { return };
    if !p.on {
        return;
    }
    let now = ctx.input(|i| i.time);
    let last_s: Vec<&(f64, f32)> = p.frames.iter().filter(|(t, _)| now - t <= 1.0).collect();
    let fps = last_s.len();
    let cpus: Vec<f32> = p.frames.iter().map(|(_, c)| *c).collect();
    let avg = if cpus.is_empty() { 0.0 } else { cpus.iter().sum::<f32>() / cpus.len() as f32 };
    let max = cpus.iter().copied().fold(0.0, f32::max);
    let (tex_n, tex_mb) = textures(ctx);
    let mem = p.mem.map(|(_, m)| m);

    let spans: Vec<(&'static str, f32)> = SPANS.with(|s| s.borrow().clone());
    // Web: os números também ficam em `window.__tethysPerf` (para conferir sem ler o canvas).
    #[cfg(target_arch = "wasm32")]
    if let Some(w) = web_sys::window() {
        let parts: Vec<String> = spans.iter().map(|(n, v)| format!("\"{n}\":{v:.2}")).collect();
        let json = format!("{{\"fps\":{fps},\"cpu_avg\":{avg:.2},\"cpu_max\":{max:.2},\"spans\":{{{}}}}}", parts.join(","));
        let _ = js_sys::Reflect::set(&w, &"__tethysPerf".into(), &json.into());
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, id()));
    let screen = ctx.content_rect();
    let w = 248.0;
    let extra = spans.len() as f32 * 14.0;
    let r = Rect::from_min_size(pos2(screen.right() - w - 14.0, screen.bottom() - 148.0 - extra), vec2(w, 134.0 + extra));
    painter.rect_filled(r, 10.0, with_alpha(PANEL, 0.94));
    painter.rect_stroke(r, 10.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    let mono = |s: f32| FontId::monospace(s);
    let x = r.left() + 12.0;
    painter.text(pos2(x, r.top() + 12.0), Align2::LEFT_CENTER, "DESEMPENHO · F3", FontId::new(theme::FS_LABEL - 1.0, theme::strong()), FAINT);
    let warn = |v: f32, ok: f32, bad: f32| if v <= ok { TEXT } else if v >= bad { theme::LAMENT } else { SIGNAL };
    let rows = [
        ("quadros/s", format!("{fps}"), TEXT),
        ("CPU/quadro", format!("{avg:.1} ms · máx {max:.1}"), warn(avg, 6.0, 14.0)),
        ("texturas", format!("{tex_n} · {tex_mb:.0} MB"), warn(tex_mb, 160.0, 400.0)),
        (if cfg!(target_arch = "wasm32") { "memória wasm" } else { "memória privada" }, mem.map_or("—".into(), |m| format!("{m:.0} MB")), mem.map_or(MUTED, |m| warn(m, 350.0, 700.0))),
        ("· do app", heap_mb().map_or("—".into(), |h| format!("{h:.0} MB · resto {:.0}", mem.map_or(0.0, |m| (m - h).max(0.0)))), MUTED),
    ];
    for (k, (label, value, col)) in rows.into_iter().enumerate() {
        let y = r.top() + 32.0 + k as f32 * 16.0;
        painter.text(pos2(x, y), Align2::LEFT_CENTER, label, mono(11.0), MUTED);
        painter.text(pos2(r.right() - 12.0, y), Align2::RIGHT_CENTER, value, mono(11.0), col);
    }
    // Trechos medidos com `span`, logo abaixo das linhas fixas.
    for (k, (label, ms)) in spans.iter().enumerate() {
        let y = r.top() + 32.0 + 5.0 * 16.0 + k as f32 * 14.0;
        painter.text(pos2(x, y), Align2::LEFT_CENTER, *label, mono(11.0), FAINT);
        painter.text(pos2(r.right() - 12.0, y), Align2::RIGHT_CENTER, format!("{ms:.2} ms"), mono(11.0), warn(*ms, 1.0, 4.0));
    }
    // Gráfico do tempo de CPU por quadro: a linha tracejada é o orçamento de 60 Hz (16,7 ms).
    let g = Rect::from_min_max(pos2(x, r.bottom() - 22.0), pos2(r.right() - 12.0, r.bottom() - 8.0));
    let scale = max.max(16.7);
    let budget_y = g.bottom() - g.height() * (16.7 / scale);
    painter.hline(g.x_range(), budget_y, Stroke::new(1.0, with_alpha(FAINT, 0.35)));
    let n = cpus.len().max(1) as f32;
    let bw = g.width() / HISTORY as f32;
    for (k, c) in cpus.iter().enumerate() {
        let h = (c / scale * g.height()).max(1.0);
        let x0 = g.right() - (n - k as f32) * bw;
        let col: Color32 = if *c > 16.7 { theme::LAMENT } else { mix(MUTED, STAR, (c / 16.7).min(1.0)) };
        painter.rect_filled(Rect::from_min_max(pos2(x0, g.bottom() - h), pos2(x0 + bw * 0.8, g.bottom())), 0.0, col);
    }
    // Enquanto o medidor está aberto ele se atualiza devagar mesmo com o app parado.
    ctx.request_repaint_after(std::time::Duration::from_millis(250));
}

/// Texturas vivas na GPU: quantidade e megabytes (largura × altura × bytes por pixel).
fn textures(ctx: &egui::Context) -> (usize, f32) {
    let tm = ctx.tex_manager();
    let tm = tm.read();
    let mut n = 0;
    let mut bytes = 0usize;
    for (_, meta) in tm.allocated() {
        n += 1;
        bytes += meta.resolution[0] * meta.resolution[1] * meta.bytes_per_pixel;
    }
    (n, bytes as f32 / 1_048_576.0)
}

/// Memória do processo: privada no Windows; o tamanho da memória linear no navegador.
#[cfg(target_arch = "wasm32")]
fn memory_mb() -> Option<f32> {
    use wasm_bindgen::JsCast;
    let mem = wasm_bindgen::memory().dyn_into::<js_sys::WebAssembly::Memory>().ok()?;
    let buf = mem.buffer().dyn_into::<js_sys::ArrayBuffer>().ok()?;
    Some(buf.byte_length() as f32 / 1_048_576.0)
}

#[cfg(windows)]
fn memory_mb() -> Option<f32> {
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set: usize,
        working_set: usize,
        quota_peak_paged_pool: usize,
        quota_paged_pool: usize,
        quota_peak_non_paged_pool: usize,
        quota_non_paged_pool: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, cb: u32) -> i32;
    }
    let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, ..Default::default() };
    // SAFETY: `c` é um PROCESS_MEMORY_COUNTERS_EX válido, com `cb` = tamanho dele; o handle do
    // próprio processo é um pseudo-handle que não precisa ser fechado.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (ok != 0).then_some(c.private_usage as f32 / 1_048_576.0)
}

#[cfg(not(any(windows, target_arch = "wasm32")))]
fn memory_mb() -> Option<f32> {
    None
}
