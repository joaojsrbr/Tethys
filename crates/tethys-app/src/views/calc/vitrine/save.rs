//! O que sai do cartão: uma imagem no tamanho cheio, ou um GIF da volta inteira da cena no maior tamanho que
//! cabe no peso pedido.
//!
//! Nada disto trava a tela: a placa tira algumas fotos por quadro (`offscreen`) e o GIF é comprimido numa
//! thread. No navegador, que não tem thread, ele é comprimido aos poucos, algumas linhas por quadro.

use super::super::super::*;
use super::card::{self, Format, Plan, Sign};
use super::data::Card;
use super::pen::Pen;
use super::stage::{self, Frame};
use crate::gif::{palette, Gif};
use crate::offscreen::{self, Roll, Still};
use egui::Context;
use std::cell::Cell;
use std::sync::{Arc, Mutex};
use web_time::{Duration, Instant};

/// Quanto se espera por uma imagem ou cena que não chega antes de gravar sem ela.
const PATIENCE: Duration = Duration::from_secs(6);
/// Quadros de amostra de onde sai a paleta, espalhados pela volta.
const SAMPLES: usize = 8;
/// Quadros fotografados e ainda não comprimidos.
const AHEAD: usize = 4;
/// Lado maior da primeira volta, que só mede o peso, e quanto dela conta no progresso.
const PROBE: f32 = 440.0;
const PROBE_PART: f32 = 0.15;
/// O peso cresce com o lado elevado a isto; a conta mira um pouco abaixo do limite.
const POWER: f32 = 1.8;
const AIM: f32 = 0.94;
const TRIES: usize = 4;

/// O cartão como estava quando mandaram gravar.
pub struct Subject {
    pub card: Card,
    pub who: usize,
    pub plan: Plan,
    pub sign: Sign,
    pub frame: Frame,
    /// Instante da volta (0–1) e quanto ela dura (s).
    pub at: f64,
    pub secs: f32,
}

impl Subject {
    fn long(&self) -> f32 {
        self.frame.w.max(self.frame.h)
    }
    fn px(&self, wide: f32) -> [u32; 2] {
        let k = wide / self.long();
        [(self.frame.w * k).round() as u32, (self.frame.h * k).round() as u32]
    }
    /// As camadas paradas, se todas as imagens já chegaram (ou se `force`).
    fn still(&self, ctx: &Context, px: [u32; 2], force: bool) -> Option<Still> {
        let wait = Cell::new(false);
        let k = px[0] as f32 / self.frame.w / ctx.pixels_per_point();
        let size = egui::vec2(self.frame.w, self.frame.h) * k;
        fn pen<'a>(p: &'a egui::Painter, k: f32, wait: &'a Cell<bool>) -> Pen<'a> {
            Pen { p, o: egui::Pos2::ZERO, k, alpha: 1.0, mini: false, wait }
        }
        let back = offscreen::record(ctx, size, |p| stage::back(&pen(p, k, &wait), &self.card, &self.frame));
        let at = self.plan.at.map(|s| s.map(|s| (s, 1.0)));
        let front = offscreen::record(ctx, size, |p| card::paint(&pen(p, k, &wait), &self.card, self.who, &self.plan, &at, &self.sign));
        let ready = !wait.get() && stage::ready(ctx, &self.card, &self.frame);
        (ready || force).then_some(Still { back, front })
    }
    fn takes(&self, ctx: &Context, px: [u32; 2], at: f64) -> Vec<crate::scene::Take> {
        stage::takes(ctx, &self.card, &self.frame, egui::Pos2::ZERO, px[0] as f32 / self.frame.w, at, self.secs, crate::scene::Screen::File).into_iter().map(|x| x.1).collect()
    }
    pub fn file(&self, ext: &str) -> String {
        let name = fold(self.card.faces.get(self.who).map_or("vitrine", |f| &f.name));
        let who: String = name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        match self.plan.f {
            Format::Wide => format!("{who}-deitado.{ext}"),
            Format::Tall => format!("{who}-em-pe.{ext}"),
            Format::Square => format!("{who}-quadrado.{ext}"),
            Format::Team => format!("time-{}.{ext}", if self.card.faces.len() == 2 { "dupla" } else { "trio" }),
        }
    }
}

/// Para onde vai a imagem.
pub enum Goal {
    Copy,
    File(Place),
}

/// O arquivo: escolhido antes de começar no programa instalado, os downloads no navegador.
pub struct Place {
    name: String,
    #[cfg(not(target_arch = "wasm32"))]
    path: std::path::PathBuf,
}

impl Place {
    /// Pergunta onde salvar. `None` = a pessoa desistiu.
    pub fn ask(name: String, _title: &str, _kind: &str, _ext: &str) -> Option<Place> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = rfd::FileDialog::new().set_title(_title).set_file_name(&name).add_filter(_kind, &[_ext]).save_file()?;
            Some(Place { name, path })
        }
        #[cfg(target_arch = "wasm32")]
        Some(Place { name })
    }
    fn write(&self, bytes: &[u8]) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        return std::fs::write(&self.path, bytes).map_err(|e| format!("{}: {e}", self.name));
        #[cfg(target_arch = "wasm32")]
        {
            crate::web::download(&self.name, bytes);
            Ok(())
        }
    }
}

/// Como terminou.
pub enum Done {
    Copied,
    Saved,
    /// Tamanho em pixels e em bytes.
    Gif([u32; 2], usize),
    Failed(String),
}

pub struct Job {
    subject: Subject,
    t0: Instant,
    kind: Kind,
    pub progress: f32,
}

enum Kind {
    Photo { goal: Option<Goal>, roll: Option<Arc<Mutex<Roll>>>, out: Option<std::sync::mpsc::Receiver<Result<(), String>>> },
    Gif(Box<Reel>),
}

struct Reel {
    place: Place,
    max: f32,
    /// Centésimos de segundo por quadro.
    pace: u16,
    wide: f32,
    /// 0 = a volta que mede.
    round: usize,
    lap: Option<Lap>,
}

/// Uma volta gravada num tamanho.
struct Lap {
    px: [u32; 2],
    n: usize,
    roll: Arc<Mutex<Roll>>,
    asked: usize,
    sent: usize,
    coder: Coder,
}

impl Job {
    pub fn photo(subject: Subject, goal: Goal) -> Job {
        Job { subject, t0: Instant::now(), kind: Kind::Photo { goal: Some(goal), roll: None, out: None }, progress: 0.0 }
    }
    pub fn gif(subject: Subject, place: Place, mb: u32, pace: u16) -> Job {
        Job { subject, t0: Instant::now(), kind: Kind::Gif(Box::new(Reel { place, max: mb as f32 * 1e6, pace, wide: PROBE, round: 0, lap: None })), progress: 0.0 }
    }
    pub fn is_gif(&self) -> bool {
        matches!(self.kind, Kind::Gif(_))
    }

    /// Um passo por quadro. `at` é um lugar qualquer que esteja à vista.
    pub fn step(&mut self, ui: &egui::Ui, at: Rect) -> Option<Done> {
        let ctx = ui.ctx();
        ctx.request_repaint();
        let out = match &mut self.kind {
            Kind::Photo { goal, roll, out } => photo(ui, at, &self.subject, self.t0, goal, roll, out),
            Kind::Gif(reel) => reel.step(ui, at, &self.subject, &mut self.t0, &mut self.progress),
        };
        out.unwrap_or_else(|e| Some(Done::Failed(e)))
    }
}

type Slot = Option<Arc<Mutex<Roll>>>;

fn photo(ui: &egui::Ui, at: Rect, s: &Subject, t0: Instant, goal: &mut Option<Goal>, roll: &mut Slot, out: &mut Option<std::sync::mpsc::Receiver<Result<(), String>>>) -> Result<Option<Done>, String> {
    let ctx = ui.ctx();
    if let Some(rx) = out {
        return match rx.try_recv() {
            Ok(r) => r.map(|()| Some(Done::Saved)),
            Err(std::sync::mpsc::TryRecvError::Empty) => Ok(None),
            Err(_) => Err("a gravação parou no meio".into()),
        };
    }
    let px = s.px(s.long());
    let Some(r) = roll else {
        if let Some(still) = s.still(ctx, px, t0.elapsed() > PATIENCE) {
            let r = Roll::new(ctx, px, still);
            if let Ok(mut r) = r.lock() {
                r.ask(s.takes(ctx, px, s.at));
            }
            ui.painter().add(offscreen::shape(ctx, at, r.clone()));
            *roll = Some(r);
        }
        return Ok(None);
    };
    ui.painter().add(offscreen::shape(ctx, at, r.clone()));
    let mut r = r.lock().map_err(|_| "a gravação parou no meio")?;
    if let Some(e) = r.error.take() {
        return Err(e);
    }
    let Some(rgba) = r.done.pop_front() else { return Ok(None) };
    match goal.take() {
        Some(Goal::File(place)) => {
            let (tx, rx) = std::sync::mpsc::channel();
            let work = move || {
                let _ = tx.send(png(px, rgba).and_then(|b| place.write(&b)));
            };
            #[cfg(not(target_arch = "wasm32"))]
            std::thread::spawn(work);
            #[cfg(target_arch = "wasm32")]
            work();
            *out = Some(rx);
            Ok(None)
        }
        _ => {
            ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied(px.map(|v| v as usize), &rgba));
            Ok(Some(Done::Copied))
        }
    }
}

fn png([w, h]: [u32; 2], rgba: Vec<u8>) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_raw(w, h, rgba).ok_or("imagem vazia")?;
    let mut out = std::io::Cursor::new(Vec::new());
    // Sem transparência nenhuma: três canais.
    image::DynamicImage::ImageRgb8(image::DynamicImage::ImageRgba8(img).to_rgb8()).write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

impl Reel {
    fn step(&mut self, ui: &egui::Ui, at: Rect, s: &Subject, t0: &mut Instant, progress: &mut f32) -> Result<Option<Done>, String> {
        let ctx = ui.ctx();
        let Some(lap) = &mut self.lap else {
            let px = s.px(((self.wide / 2.0).round() * 2.0).min(s.long()));
            if let Some(still) = s.still(ctx, px, t0.elapsed() > PATIENCE) {
                let n = ((s.secs * 100.0 / self.pace as f32).round() as usize).max(1);
                self.lap = Some(Lap { px, n, roll: Roll::new(ctx, px, still), asked: 0, sent: 0, coder: Coder::new(px, self.pace) });
                return self.step(ui, at, s, t0, progress);
            }
            return Ok(None);
        };
        // Não assina o mesmo texto de erro duas vezes: o primeiro que parar encerra tudo.
        {
            let mut r = lap.roll.lock().map_err(|_| "a gravação parou no meio")?;
            if let Some(e) = r.error.take() {
                return Err(e);
            }
            let eaten = lap.coder.eaten();
            let all = SAMPLES + lap.n;
            while lap.asked < all && lap.asked - eaten < AHEAD {
                let i = if lap.asked < SAMPLES { lap.asked * lap.n / SAMPLES } else { lap.asked - SAMPLES };
                r.ask(s.takes(ctx, lap.px, i as f64 / lap.n as f64));
                lap.asked += 1;
            }
            while let Some(rgba) = r.done.pop_front() {
                lap.coder.push(rgba);
                lap.sent += 1;
            }
            if lap.sent == all {
                lap.coder.end();
            }
        }
        ui.painter().add(offscreen::shape(ctx, at, lap.roll.clone()));
        let out = lap.coder.step()?;
        let p = lap.coder.eaten().saturating_sub(SAMPLES) as f32 / lap.n as f32;
        let whole = if self.round == 0 { p * PROBE_PART } else { PROBE_PART + p * (1.0 - PROBE_PART) };
        *progress = progress.max(whole);
        // Na metade já dá para saber se passa do limite: para e recomeça menor.
        let guess = lap.coder.bytes() as f32 / p.max(0.01);
        let weight = match &out {
            Some(b) => b.len() as f32,
            None if self.round > 0 && p > 0.5 && guess > self.max * 1.02 => guess,
            None => return Ok(None),
        };
        let px = lap.px;
        if let Some(b) = out.filter(|b| b.len() as f32 <= self.max && (self.round > 0 || px == s.px(s.long()))) {
            self.place.write(&b)?;
            return Ok(Some(Done::Gif(px, b.len())));
        }
        if self.round == TRIES {
            return Err("não coube no peso escolhido".into());
        }
        self.wide = (self.wide * (self.max * AIM / weight).powf(1.0 / POWER)).min(s.long());
        self.round += 1;
        self.lap = None;
        *t0 = Instant::now();
        Ok(None)
    }
}

/// Recebe os quadros na ordem: as amostras, de onde sai a paleta, e depois a volta.
struct Press {
    px: [usize; 2],
    pace: u16,
    left: usize,
    pool: Vec<u8>,
    gif: Option<Gif>,
}

impl Press {
    /// Trabalha até `rows` linhas do quadro. `true` = terminou com ele.
    fn eat(&mut self, rgba: &[u8], rows: usize) -> Result<bool, String> {
        if self.left > 0 {
            let jump = (rgba.len() / 4 / 30_000).max(1);
            self.pool.extend(rgba.as_chunks::<4>().0.iter().step_by(jump).flatten());
            self.left -= 1;
            if self.left == 0 {
                let colors = palette(&std::mem::take(&mut self.pool), 255);
                self.gif = Some(Gif::new(self.px, self.pace, colors)?);
            }
            return Ok(true);
        }
        self.gif.as_mut().ok_or("GIF sem paleta")?.rows(rgba, rows)
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Coder {
    tx: Option<std::sync::mpsc::Sender<Vec<u8>>>,
    rx: std::sync::mpsc::Receiver<Result<Vec<u8>, String>>,
    /// Quadros prontos e bytes até agora.
    done: Arc<(std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicUsize)>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Coder {
    fn new(px: [u32; 2], pace: u16) -> Coder {
        use std::sync::atomic::Ordering::Relaxed;
        let (tx, frames) = std::sync::mpsc::channel::<Vec<u8>>();
        let (back, rx) = std::sync::mpsc::channel();
        let done = Arc::new((Default::default(), Default::default()));
        let mark: Arc<(std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicUsize)> = done.clone();
        std::thread::spawn(move || {
            let mut press = Press { px: px.map(|v| v as usize), pace, left: SAMPLES, pool: vec![], gif: None };
            let work = || {
                for f in frames {
                    while !press.eat(&f, usize::MAX / 2)? {}
                    mark.1.store(press.gif.as_ref().map_or(0, Gif::len), Relaxed);
                    mark.0.fetch_add(1, Relaxed);
                }
                press.gif.take().ok_or("GIF sem quadros")?.finish()
            };
            let _ = back.send(work());
        });
        Coder { tx: Some(tx), rx, done }
    }
    fn push(&mut self, rgba: Vec<u8>) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(rgba);
        }
    }
    fn end(&mut self) {
        self.tx = None;
    }
    fn eaten(&self) -> usize {
        self.done.0.load(std::sync::atomic::Ordering::Relaxed)
    }
    fn bytes(&self) -> usize {
        self.done.1.load(std::sync::atomic::Ordering::Relaxed)
    }
    fn step(&mut self) -> Result<Option<Vec<u8>>, String> {
        match self.rx.try_recv() {
            Ok(r) => r.map(Some),
            Err(std::sync::mpsc::TryRecvError::Empty) => Ok(None),
            Err(_) => Err("a gravação parou no meio".into()),
        }
    }
}

/// Quanto do quadro da tela a compressão pode tomar no navegador.
#[cfg(target_arch = "wasm32")]
const SLICE: Duration = Duration::from_millis(14);

#[cfg(target_arch = "wasm32")]
struct Coder {
    press: Press,
    queue: std::collections::VecDeque<Vec<u8>>,
    eaten: usize,
    ended: bool,
}

#[cfg(target_arch = "wasm32")]
impl Coder {
    fn new(px: [u32; 2], pace: u16) -> Coder {
        Coder { press: Press { px: px.map(|v| v as usize), pace, left: SAMPLES, pool: vec![], gif: None }, queue: Default::default(), eaten: 0, ended: false }
    }
    fn push(&mut self, rgba: Vec<u8>) {
        self.queue.push_back(rgba);
    }
    fn end(&mut self) {
        self.ended = true;
    }
    fn eaten(&self) -> usize {
        self.eaten
    }
    fn bytes(&self) -> usize {
        self.press.gif.as_ref().map_or(0, Gif::len)
    }
    fn step(&mut self) -> Result<Option<Vec<u8>>, String> {
        let t0 = Instant::now();
        while let Some(f) = self.queue.front() {
            if self.press.eat(f, 32)? {
                self.queue.pop_front();
                self.eaten += 1;
            }
            if t0.elapsed() > SLICE {
                return Ok(None);
            }
        }
        if self.ended { self.press.gif.take().ok_or("GIF sem quadros")?.finish().map(Some) } else { Ok(None) }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn o_gif_sai_com_todos_os_quadros() {
        let mut c = Coder::new([20, 10], 5);
        for i in 0..SAMPLES + 6 {
            let v = (i * 17 % 255) as u8;
            c.push([v, 40, 255 - v, 255].repeat(200));
        }
        c.end();
        let t0 = Instant::now();
        let out = loop {
            if let Some(b) = c.step().unwrap() {
                break b;
            }
            assert!(t0.elapsed().as_secs() < 20, "a thread do GIF não terminou");
            std::thread::sleep(Duration::from_millis(2));
        };
        assert_eq!((c.eaten(), &out[..6]), (SAMPLES + 6, &b"GIF89a"[..]));
    }
}
