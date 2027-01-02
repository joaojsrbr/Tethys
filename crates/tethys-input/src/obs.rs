//! A Rotação ao vivo no OBS, para live e para gravação: uma página deste PC, que o OBS abre como
//! fonte **Navegador**, com fundo transparente.
//!
//! O desenho é o mesmo do jogo: a cena ([`scene::paint`]) é montada aqui, sem janela, e a página
//! só recebe os triângulos prontos e pinta. Nada do overlay é refeito em JavaScript.
//!
//! A página pede um quadro de cada vez, no ritmo do OBS. Sem nada mudando, a resposta espera até
//! um segundo: fonte parada não gasta nada.
//!
//! O overlay roda como administrador, então a porta é estreita: desligada de início, só em
//! `127.0.0.1`, só com a chave do endereço, só estes dois pedidos (a página e o quadro). Nenhum
//! deles abre arquivo nem muda nada.

use crate::draw::{self, Look, PULSE_MS};
use crate::geom;
use crate::input::{now_ms, Device, Live, Sim, DEMO_MS, TRAIL_LIFE};
use crate::scene;
use crate::team::{self, Team};
use egui::epaint::{ClippedPrimitive, ImageData, Primitive};
use egui::{vec2, Pos2, Rect, TextureId, Vec2};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tethys_sync::overlay::{self, Config, Obs, ObsLink, Place};

/// O arquivo que vai para o OBS. O nome dele vira o nome da fonte.
pub const FILE: &str = "TETHYS Rotação ao vivo.html";
const PAGE: &str = include_str!("../obs/index.html");
/// O formato do quadro. A página mais velha que isso se recarrega.
const FORMAT: u32 = 1;

/// Fontes abertas ao mesmo tempo (cenas diferentes, outro programa).
const CLIENTS: usize = 4;
const CONNECTIONS: usize = 16;
/// Fonte que não pede nada por isso (ms) foi embora.
const GONE_MS: i64 = 10_000;
/// O pedido inteiro, sem o corpo (bytes).
const HEAD: u64 = 8 * 1_024;
/// Maior lado da fonte (px).
const SIDE: std::ops::RangeInclusive<f32> = 16.0..=7_680.0;
/// Quanto a resposta espera algo mudar.
const HOLD: Duration = Duration::from_secs(1);
/// Aparecer e sumir (s).
const FADE: f32 = 0.25;
const IDLE_MS: i64 = 5_000;

// ---------------------------------------------------------------------------
// O que o app usa
// ---------------------------------------------------------------------------

/// Uma chave nova, do sorteio do sistema.
pub fn new_key() -> Option<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).ok()?;
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// O endereço da página: só o overlay, do tamanho da fonte.
pub fn link(o: &Obs) -> String {
    format!("http://127.0.0.1:{}/{}/", o.port, o.key)
}

/// O tamanho bom para a fonte aberta pelo endereço: a moldura do overlay com folga para ampliar.
pub fn link_size(c: &Config) -> [u32; 2] {
    let s = geom::layout(c).size * 2.0;
    [s.x.ceil() as u32, s.y.ceil() as u32]
}

fn page(o: &Obs, whole_screen: bool) -> String {
    let base = if whole_screen { format!("http://127.0.0.1:{}/{}/", o.port, o.key) } else { String::new() };
    PAGE.replace("{{BASE}}", &base).replace("{{TELA}}", if whole_screen { "1" } else { "0" }).replace("{{FORMATO}}", &FORMAT.to_string())
}

/// Grava o arquivo que se arrasta para o OBS. Solto lá, ele vira uma fonte do tamanho da tela, com
/// o overlay no mesmo lugar do jogo.
pub fn write_file(data: &Path, o: &Obs) -> std::io::Result<PathBuf> {
    let path = overlay::dir(data).join(FILE);
    let text = page(o, true);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(&text) {
        std::fs::create_dir_all(overlay::dir(data))?;
        std::fs::write(&path, text)?;
    }
    Ok(path)
}

pub fn remove_file(data: &Path) {
    let _ = std::fs::remove_file(overlay::dir(data).join(FILE));
}

// ---------------------------------------------------------------------------
// O que a janela do overlay conta para a página
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Stage {
    config: Config,
    place: Option<Place>,
    screen: Vec2,
    unit: f32,
    /// Cresce quando o time no disco pode ter mudado.
    team: u64,
}

/// A ponte entre a janela, a leitura das teclas e a página.
pub struct Hub {
    stage: Mutex<Stage>,
    obs: Mutex<Obs>,
    clients: Mutex<HashMap<u64, Arc<Mutex<Client>>>>,
    /// O último pedido de quadro (Unix ms).
    asked: AtomicI64,
    link: Mutex<ObsLink>,
    open: AtomicUsize,
}

impl Default for Hub {
    fn default() -> Self {
        Hub {
            stage: Mutex::new(Stage { config: Config::default(), place: None, screen: vec2(1_920.0, 1_080.0), unit: 1.0, team: 0 }),
            obs: Mutex::new(Obs::default()),
            clients: Mutex::default(),
            asked: AtomicI64::new(0),
            link: Mutex::new(ObsLink::Off),
            open: AtomicUsize::new(0),
        }
    }
}

/// Uma página que caiu no meio de um quadro não pode derrubar as outras.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Hub {
    /// A cada quadro da janela: o que vale agora. `team`: o time pode ter mudado no disco.
    pub fn publish(&self, config: Config, place: Option<Place>, screen: Vec2, unit: f32, team: bool) {
        let mut s = lock(&self.stage);
        let n = s.team + team as u64;
        *s = Stage { config, place, screen, unit, team: n };
    }

    pub fn state(&self, now: i64) -> ObsLink {
        match *lock(&self.link) {
            ObsLink::Waiting if now - self.asked.load(Ordering::Relaxed) < 3_000 => ObsLink::Connected,
            l => l,
        }
    }
}

// ---------------------------------------------------------------------------
// Um quadro
// ---------------------------------------------------------------------------

/// Uma página aberta: o contexto onde a cena dela é montada.
struct Client {
    ctx: egui::Context,
    team: Team,
    team_n: Option<u64>,
    /// O número do último quadro enviado. Se a página não recebeu, tudo recomeça.
    n: u32,
    dev_k: f32,
    shown: f32,
    sim: Sim,
    last: Option<Instant>,
    /// O que já está na tela: sem nada disto mudar, não há quadro novo.
    drawn: Option<(u64, Seen)>,
    used: i64,
}

#[derive(Clone, Copy, PartialEq)]
struct Seen {
    config: Config,
    place: Option<Place>,
    screen: Vec2,
    unit: f32,
    team: u64,
    size: Vec2,
}

impl Client {
    fn new() -> Client {
        let ctx = egui::Context::default();
        draw::fonts(&ctx);
        Client { ctx, team: Team::default(), team_n: None, n: 0, dev_k: 0.0, shown: 0.0, sim: Sim::default(), last: None, drawn: None, used: 0 }
    }
}

/// Onde o overlay fica numa fonte de `out` px: a escala e o canto (px).
///
/// `whole`: a fonte é a tela do jogo, e ele fica no mesmo lugar. Senão ela é só ele, no meio.
fn fit(c: &Config, place: Option<Place>, screen: Vec2, unit: f32, out: Vec2, whole: bool) -> (f32, Pos2) {
    if whole && screen.x > 0.0 && screen.y > 0.0 {
        let k = (out.x / screen.x).min(out.y / screen.y);
        let f = geom::frame(c, place, geom::DEFAULT_SCALE, screen, unit);
        let scale = place.map_or(geom::DEFAULT_SCALE, |p| p.scale);
        return (scale * unit * k, ((out - screen * k) / 2.0 + f.min.to_vec2() * k).to_pos2());
    }
    let size = geom::layout(c).size;
    let k = (out.x / size.x).min(out.y / size.y);
    (k, ((out - size * k) / 2.0).to_pos2())
}

/// O quadro de agora, ou `None` se ele seria igual ao último.
fn frame(data: &Path, cl: &mut Client, live: &Mutex<Live>, stage: Stage, demo: bool, out: Vec2, whole: bool) -> Option<Vec<u8>> {
    let now = now_ms();
    let dt = cl.last.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32().min(0.1));
    let c = stage.config;
    if cl.team_n != Some(stage.team) {
        cl.team = team::load(&cl.ctx, data);
        cl.team_n = Some(stage.team);
    }
    let reset = cl.n == 0;
    let (ppp, at) = fit(&c, stage.place, stage.screen, stage.unit, out, whole);
    let seen = Seen { config: c, place: stage.place, screen: stage.screen, unit: stage.unit, team: stage.team, size: out };
    let mut lay = geom::layout(&c);

    let t = if demo { DEMO_MS * 4 + now.rem_euclid(DEMO_MS * 1_000) } else { now };
    if demo {
        cl.sim.advance(t, &c);
    }
    let real = (!demo).then(|| lock(live));
    let l = real.as_deref().unwrap_or(&cl.sim.live);
    // Sem alvo escolhido, o lugar do guia fica vazio: o aviso é para quem joga, não para o vídeo.
    lay.guide = lay.guide.filter(|_| l.guide.target().is_some());
    // Aqui "Esconder" não vale: é no jogo que ele esconde. Fora do jogo, nada vai para o vídeo.
    let idle = if l.busy() { 0 } else { now - l.last_input };
    let want = match () {
        _ if demo => 1.0,
        _ if !(l.game || l.adjust) => 0.0,
        _ if c.fade_idle && l.frozen.is_none() && idle > IDLE_MS => 0.35,
        _ => 1.0,
    };
    let pad = if scene::device(lay.shown, l) == Device::Pad { 1.0 } else { 0.0 };
    let step = |from: f32, to: f32, secs: f32| from + (to - from).signum() * (dt / secs).min((to - from).abs());
    // Aparecendo agora, o aparelho já é o certo.
    cl.dev_k = if cl.shown == 0.0 { pad } else { step(cl.dev_k, pad, 0.24) };
    let was = cl.shown;
    cl.shown = step(cl.shown, want, FADE);

    let mark = (if demo { u64::MAX } else { l.rev }, seen);
    let still = was == cl.shown && cl.dev_k == pad && !l.busy() && !l.pulsing(t, PULSE_MS as i64 + 200);
    let calm = cl.shown == 0.0 || l.frozen.is_some() || (l.trail.iter().all(|w| t - w.last >= TRAIL_LIFE) && l.marks.iter().all(|m| m.t1.is_some_and(|e| t - e > span_ms(&c))));
    if !demo && !reset && still && calm && (!c.timers || cl.shown == 0.0) && cl.drawn == Some(mark) {
        return None;
    }
    let look = Look::new(&c, l.frozen.unwrap_or(t), cl.shown);
    let mut raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, out / ppp)), ..Default::default() };
    raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
    let (team, dev_k) = (&cl.team, cl.dev_k);
    let mut full = cl.ctx.run_ui(raw, |ui| {
        if look.a > 0.0 {
            let o = (at.to_vec2() / ppp).to_pos2() + Vec2::splat(geom::MARGIN);
            scene::paint(ui.painter(), o, &lay, l, team, &c, dev_k, &look);
        }
    });
    drop(real);
    let prims = cl.ctx.tessellate(full.shapes, ppp);
    cl.drawn = Some(mark);
    cl.n = cl.n.wrapping_add(1).max(1);
    let b = pack(cl.n, reset, out, ppp, &full.textures_delta, &prims);
    full.textures_delta.clear();
    Some(b)
}

/// Quanto um comando leva para sair da linha do tempo (ms), com folga.
fn span_ms(c: &Config) -> i64 {
    (geom::layout(c).secs * 1_000.0) as i64 + 1_500
}

fn tex(id: TextureId) -> Option<u32> {
    match id {
        TextureId::Managed(n) => Some(n as u32),
        TextureId::User(_) => None,
    }
}

/// O quadro em números de 4 bytes (little-endian), na ordem em que `obs/index.html` lê.
fn pack(n: u32, reset: bool, out: Vec2, ppp: f32, tx: &egui::TexturesDelta, prims: &[ClippedPrimitive]) -> Vec<u8> {
    let set: Vec<_> = tx.set.iter().filter_map(|(id, d)| Some((tex(*id)?, d))).flat_map(|(id, d)| d.iter().map(move |d| (id, d))).collect();
    let free: Vec<u32> = tx.free.iter().filter_map(|id| tex(*id)).collect();
    let meshes: Vec<_> = prims.iter().filter_map(|p| if let Primitive::Mesh(m) = &p.primitive { Some((p.clip_rect, tex(m.texture_id)?, m)) } else { None }).filter(|m| !m.2.indices.is_empty()).collect();
    let mut b: Vec<u8> = Vec::with_capacity(64 + meshes.iter().map(|m| 32 + m.2.vertices.len() * 20 + m.2.indices.len() * 4).sum::<usize>());
    let u = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
    let f = |b: &mut Vec<u8>, v: f32| b.extend_from_slice(&v.to_le_bytes());
    for v in [FORMAT, n, reset as u32, out.x as u32, out.y as u32, set.len() as u32, free.len() as u32, meshes.len() as u32] {
        u(&mut b, v);
    }
    for (id, d) in set {
        let ImageData::Color(img) = &d.image;
        let [w, h] = img.resolution();
        let [x, y] = d.pos.unwrap_or_default();
        for v in [id, d.pos.is_some() as u32 | (d.options.mipmap_mode.is_some() as u32) << 1, x as u32, y as u32, w as u32, h as u32] {
            u(&mut b, v);
        }
        b.extend(img.pixels().iter().flat_map(|c| c.to_array()));
    }
    for id in free {
        u(&mut b, id);
    }
    for (clip, id, m) in meshes {
        for v in [clip.min.x, clip.min.y, clip.max.x, clip.max.y] {
            f(&mut b, v * ppp);
        }
        for v in [id, m.vertices.len() as u32, m.indices.len() as u32] {
            u(&mut b, v);
        }
        for v in &m.vertices {
            for k in [v.pos.x * ppp, v.pos.y * ppp, v.uv.x, v.uv.y] {
                f(&mut b, k);
            }
            b.extend_from_slice(&v.color.to_array());
        }
        for i in &m.indices {
            u(&mut b, *i);
        }
    }
    b
}

// ---------------------------------------------------------------------------
// A porta
// ---------------------------------------------------------------------------

/// Liga e desliga a página conforme `overlay/obs.json`, até o overlay fechar.
pub fn serve(data: PathBuf, live: Arc<Mutex<Live>>, hub: Arc<Hub>) {
    let path = overlay::dir(&data).join(overlay::OBS);
    let (mut stamp, mut read) = (None, false);
    let mut door: Option<(u16, TcpListener)> = None;
    let mut looked = Instant::now();
    loop {
        if !read || looked.elapsed() >= Duration::from_millis(300) {
            looked = Instant::now();
            let now = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            if !read || now != stamp {
                (stamp, read) = (now, true);
                let o = overlay::load_obs(&data);
                if o.key != lock(&hub.obs).key {
                    lock(&hub.clients).clear();
                }
                *lock(&hub.obs) = o;
            }
            let o = lock(&hub.obs).clone();
            if !o.ready() {
                door = None;
                *lock(&hub.link) = ObsLink::Off;
            } else if door.as_ref().is_none_or(|d| d.0 != o.port) {
                // Porta ocupada: tenta de novo na próxima volta.
                door = TcpListener::bind((Ipv4Addr::LOCALHOST, o.port)).ok().filter(|l| l.set_nonblocking(true).is_ok()).map(|l| (o.port, l));
                *lock(&hub.link) = if door.is_some() { ObsLink::Waiting } else { ObsLink::Busy };
            }
            let now = now_ms();
            lock(&hub.clients).retain(|_, c| c.try_lock().map_or(true, |c| now - c.used < GONE_MS));
        }
        let Some((_, l)) = &door else {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        };
        match l.accept() {
            Ok((s, _)) if hub.open.load(Ordering::Relaxed) < CONNECTIONS => {
                hub.open.fetch_add(1, Ordering::Relaxed);
                let (data, live, hub) = (data.clone(), live.clone(), hub.clone());
                std::thread::spawn(move || {
                    let _ = talk(s, &data, &live, &hub);
                    hub.open.fetch_sub(1, Ordering::Relaxed);
                });
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// O que interessa de um pedido.
#[derive(Debug, PartialEq)]
struct Ask {
    method: String,
    path: String,
    query: HashMap<String, String>,
    host: String,
}

/// Lê um pedido (só a linha e os cabeçalhos). `None`: fim da conversa ou pedido torto.
fn read_ask(r: &mut impl BufRead) -> Option<Ask> {
    let mut r = r.take(HEAD);
    let mut line = || {
        let mut s = Vec::new();
        r.read_until(b'\n', &mut s).ok()?;
        s.pop().filter(|c| *c == b'\n')?;
        String::from_utf8(s).ok().map(|s| s.trim_end_matches('\r').to_owned())
    };
    let first = line()?;
    let mut w = first.split(' ');
    let (method, target) = (w.next()?.to_owned(), w.next()?);
    if !w.next()?.starts_with("HTTP/1.") {
        return None;
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query = query.split('&').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.to_owned(), b.to_owned())).collect();
    let mut host = String::new();
    loop {
        let h = line()?;
        if h.is_empty() {
            return Some(Ask { method, path: path.to_owned(), query, host });
        }
        let (k, v) = h.split_once(':')?;
        match k.to_ascii_lowercase().as_str() {
            "host" => host = v.trim().to_owned(),
            // Nenhum pedido daqui tem corpo.
            "content-length" if v.trim() != "0" => return None,
            "transfer-encoding" => return None,
            _ => {}
        }
    }
}

/// O que o pedido quer. `Host` diferente é outro site se passando por este endereço.
#[derive(Debug, PartialEq)]
enum Want {
    Page,
    Frame,
    Preflight,
    Nothing,
}

fn sort(a: &Ask, o: &Obs) -> Want {
    if a.host != format!("127.0.0.1:{}", o.port) && a.host != format!("localhost:{}", o.port) {
        return Want::Nothing;
    }
    let Some(rest) = a.path.strip_prefix('/').and_then(|p| p.split_once('/')).filter(|(k, _)| same(k, &o.key)).map(|x| x.1) else { return Want::Nothing };
    match (a.method.as_str(), rest) {
        ("GET", "") => Want::Page,
        ("GET", "quadro") => Want::Frame,
        ("OPTIONS", "quadro") => Want::Preflight,
        _ => Want::Nothing,
    }
}

/// Compara sem dizer, pelo tempo, onde a chave começou a errar.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |n, (x, y)| n | (x ^ y)) == 0
}

fn reply(s: &mut TcpStream, status: &str, kind: &str, extra: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n{extra}\r\n", body.len());
    s.write_all(head.as_bytes())?;
    s.write_all(body)
}

/// O arquivo solto no OBS não é desta origem: só com a chave certa a resposta pode ser lida de lá.
const OPEN_TO_FILE: &str = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Private-Network: true\r\n";

fn talk(mut s: TcpStream, data: &Path, live: &Mutex<Live>, hub: &Hub) -> std::io::Result<()> {
    s.set_nonblocking(false)?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_secs(20)))?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut r = BufReader::new(s.try_clone()?);
    while let Some(a) = read_ask(&mut r) {
        let o = lock(&hub.obs).clone();
        if !o.ready() {
            break;
        }
        match sort(&a, &o) {
            Want::Page => {
                let csp = "Content-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'\r\n";
                reply(&mut s, "200 OK", "text/html; charset=utf-8", csp, page(&o, false).as_bytes())?;
            }
            Want::Preflight => reply(&mut s, "204 No Content", "text/plain", &format!("{OPEN_TO_FILE}Access-Control-Allow-Methods: GET\r\n"), b"")?,
            Want::Frame => match wait_frame(&a, data, live, hub) {
                Ok(Some(b)) => reply(&mut s, "200 OK", "application/octet-stream", OPEN_TO_FILE, &b)?,
                Ok(None) => reply(&mut s, "204 No Content", "application/octet-stream", OPEN_TO_FILE, b"")?,
                Err(why) => reply(&mut s, why, "text/plain", OPEN_TO_FILE, b"")?,
            },
            Want::Nothing => {
                reply(&mut s, "404 Not Found", "text/plain", "Connection: close\r\n", b"")?;
                break;
            }
        }
    }
    Ok(())
}

/// Espera até haver um quadro novo para quem pediu, ou [`HOLD`].
fn wait_frame(a: &Ask, data: &Path, live: &Mutex<Live>, hub: &Hub) -> Result<Option<Vec<u8>>, &'static str> {
    const BAD: &str = "400 Bad Request";
    let num = |k: &str| a.query.get(k).and_then(|v| v.parse::<u64>().ok()).ok_or(BAD);
    let (id, n) = (num("c")?, num("n")? as u32);
    let (w, h) = (num("w")? as f32, num("h")? as f32);
    if !SIDE.contains(&w) || !SIDE.contains(&h) {
        return Err(BAD);
    }
    let whole = a.query.get("tela").is_some_and(|v| v == "1");
    let cl = {
        let mut all = lock(&hub.clients);
        if !all.contains_key(&id) && all.len() >= CLIENTS {
            return Err("503 Service Unavailable");
        }
        all.entry(id).or_insert_with(|| Arc::new(Mutex::new(Client::new()))).clone()
    };
    let mut cl = lock(&cl);
    // Quadro perdido no caminho, ou página nova com o mesmo número: as texturas dela não valem.
    if cl.n != n {
        *cl = Client::new();
    }
    let start = Instant::now();
    loop {
        let now = now_ms();
        cl.used = now;
        hub.asked.store(now, Ordering::Relaxed);
        let (on, demo) = {
            let o = lock(&hub.obs);
            (o.ready(), now < o.demo_until)
        };
        if !on {
            return Ok(None);
        }
        let stage = *lock(&hub.stage);
        if let Some(b) = frame(data, &mut cl, live, stage, demo, vec2(w, h), whole) {
            return Ok(Some(b));
        }
        if start.elapsed() >= HOLD {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn obs() -> Obs {
        Obs { on: true, key: "0123456789abcdef0123456789abcdef".into(), ..Obs::default() }
    }

    fn ask(text: &str) -> Option<Ask> {
        read_ask(&mut BufReader::new(text.as_bytes()))
    }

    #[test]
    fn so_entra_com_a_chave_e_por_este_endereco() {
        let o = obs();
        let get = |path: &str, host: &str| sort(&ask(&format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n")).unwrap(), &o);
        let here = "127.0.0.1:47613";
        assert_eq!(get(&format!("/{}/", o.key), here), Want::Page);
        assert_eq!(get(&format!("/{}/quadro?c=1&n=0", o.key), here), Want::Frame);
        for path in ["/", "/quadro", "/0123456789abcdef0123456789abcdee/", "//", "/../overlay/config.json"] {
            assert_eq!(get(path, here), Want::Nothing, "{path}");
        }
        assert_eq!(get(&format!("/{}/../config.json", o.key), here), Want::Nothing);
        // Um site que aponta o próprio nome para este PC.
        assert_eq!(get(&format!("/{}/", o.key), "exemplo.com:47613"), Want::Nothing);
        let post = ask(&format!("POST /{}/quadro HTTP/1.1\r\nHost: {here}\r\n\r\n", o.key)).unwrap();
        assert_eq!(sort(&post, &o), Want::Nothing);
    }

    #[test]
    fn pedido_torto_ou_grande_demais_encerra() {
        assert_eq!(ask("GET / HTTP/1.1\r\nHost: a"), None);
        assert_eq!(ask("GET /\r\n\r\n"), None);
        assert_eq!(ask("GET / HTTP/1.1\r\nContent-Length: 5\r\n\r\nabcde"), None);
        assert_eq!(ask(&format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(9_000))), None);
    }

    #[test]
    fn sem_chave_de_verdade_nao_liga() {
        assert!(obs().ready() && !Obs::default().ready());
        assert!(!Obs { key: String::new(), ..obs() }.ready());
        assert!(!Obs { key: "../../../../../../../../windows/a".into(), ..obs() }.ready());
        let (a, b) = (new_key().unwrap(), new_key().unwrap());
        assert!(a != b && Obs { key: a, ..obs() }.ready());
    }

    #[test]
    fn na_fonte_do_tamanho_da_tela_fica_no_lugar_do_jogo() {
        let c = Config::default();
        let place = Some(Place { x: 0.25, y: 0.5, scale: 1.5 });
        let game = vec2(2_560.0, 1_440.0);
        let (k, at) = fit(&c, place, game, 1.25, vec2(1_920.0, 1_080.0), true);
        assert!((at - pos2(480.0, 540.0)).length() < 1.0, "{at:?}");
        assert!((k - 1.5 * 1.25 * 0.75).abs() < 1e-4);
        // Monitor mais largo que o vídeo: faixas em cima e embaixo, como o OBS faz.
        let (_, at) = fit(&c, Some(Place { x: 0.0, y: 0.0, scale: 1.0 }), vec2(3_440.0, 1_440.0), 1.0, vec2(1_920.0, 1_080.0), true);
        assert!(at.x.abs() < 0.5 && (at.y - 138.1).abs() < 0.5, "{at:?}");
        // Pelo endereço, o overlay inteiro cabe na fonte.
        let out = vec2(700.0, 300.0);
        let (k, at) = fit(&c, place, game, 1.25, out, false);
        let r = Rect::from_min_size(at, geom::layout(&c).size * k);
        assert!(Rect::from_min_size(Pos2::ZERO, out).expand(0.5).contains_rect(r), "{r:?}");
    }

    /// Parado não manda nada; um toque manda, e quem perdeu um quadro recebe tudo de novo.
    #[test]
    fn so_manda_quadro_quando_algo_muda() {
        let data = std::env::temp_dir().join(format!("tethys_obs_{}", std::process::id()));
        let live = Mutex::new(Live::default());
        let stage = *lock(&Hub::default().stage);
        let out = vec2(800.0, 450.0);
        let mut cl = Client::new();
        let word = |b: &[u8], i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());
        let first = frame(&data, &mut cl, &live, stage, false, out, true).expect("o primeiro vai");
        assert_eq!((word(&first, 0), word(&first, 1), word(&first, 2), word(&first, 7)), (FORMAT, 1, 1, 0), "fora do jogo, nada à vista");
        assert!(frame(&data, &mut cl, &live, stage, false, out, true).is_none());
        let demo = frame(&data, &mut cl, &live, stage, true, out, true).unwrap();
        assert_eq!(word(&demo, 2), 0);
        std::thread::sleep(Duration::from_millis(60));
        let demo = frame(&data, &mut cl, &live, stage, true, out, true).unwrap();
        assert!(word(&demo, 7) > 0, "o exemplo aparece");
        assert_eq!(demo.len() % 4, 0);
    }
}
