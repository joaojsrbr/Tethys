//! Um vídeo do PC tocando dentro do app, com som: o tocador do próprio Windows (Media Foundation), sem
//! biblioteca a mais. Só lê o arquivo.
//!
//! - O tocador vive numa thread: abrir, pular e decodificar não travam a tela. A placa de vídeo
//!   decodifica e reduz; só chega aqui a imagem do tamanho em que ela aparece.
//! - Cada quadro vem com o instante dele ([`Film::frame`]): quem desenha algo por cima usa esse
//!   instante, e não um relógio à parte, então os dois nunca se separam.
//! - Ninguém olhando (outra tela, janela minimizada), ele para sozinho.

use egui::{ColorImage, TextureHandle};
use std::path::Path;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Sem ninguém pedir quadro por isso, o vídeo para.
const UNSEEN: Duration = Duration::from_millis(600);

/// O que dá para saber depois que o arquivo abre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Info {
    /// Duração (ms).
    pub ms: f64,
    pub size: [u32; 2],
}

struct Frame {
    image: Option<ColorImage>,
    /// Instante do quadro (ms), e de qual pulo ele já é.
    at: f64,
    jump: u64,
}

struct Shared {
    frame: Option<Frame>,
    info: Option<Info>,
    error: Option<String>,
    ended: bool,
    seen: Instant,
}

enum Ask {
    Play(bool),
    Rate(f64),
    Mute(bool),
    /// Para onde (ms) e o número do pulo.
    Seek(f64, u64),
    /// Largura em que a imagem aparece (px).
    Width(u32),
    /// Aviso do tocador.
    #[cfg_attr(not(windows), allow(dead_code))]
    Event(u32),
    Close,
}

pub struct Film {
    tx: Sender<Ask>,
    shared: Arc<Mutex<Shared>>,
    tex: Option<TextureHandle>,
    jump: u64,
    playing: bool,
    rate: f64,
    mute: bool,
    width: u32,
}

impl Drop for Film {
    fn drop(&mut self) {
        let _ = self.tx.send(Ask::Close);
    }
}

impl Film {
    /// Começa a abrir, parado no primeiro quadro.
    pub fn open(ctx: &egui::Context, path: &Path) -> Film {
        let shared = Arc::new(Mutex::new(Shared { frame: None, info: None, error: None, ended: false, seen: Instant::now() }));
        let (tx, rx) = channel();
        let (path, ctx, out, back) = (path.to_path_buf(), ctx.clone(), shared.clone(), tx.clone());
        std::thread::spawn(move || {
            #[cfg(windows)]
            let r = player::run(&path, &ctx, &out, &rx, back).map_err(|e| format!("O Windows não abriu o vídeo: {}.", e.message().trim_end_matches('.')));
            #[cfg(not(windows))]
            let r: Result<(), String> = {
                let _ = (path, back, rx);
                Err("Tocar o vídeo só funciona no Windows.".into())
            };
            if let Err(e) = r {
                out.lock().unwrap().error.get_or_insert(e);
                ctx.request_repaint();
            }
        });
        Film { tx, shared, tex: None, jump: 0, playing: false, rate: 1.0, mute: false, width: 0 }
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap()
    }

    pub fn info(&self) -> Option<Info> {
        self.lock().info
    }

    pub fn error(&self) -> Option<String> {
        self.lock().error.clone()
    }

    /// Chegou ao fim.
    pub fn ended(&self) -> bool {
        self.lock().ended
    }

    pub fn play(&mut self, on: bool, rate: f64, mute: bool) {
        if rate != self.rate {
            let _ = self.tx.send(Ask::Rate(rate));
        }
        if mute != self.mute {
            let _ = self.tx.send(Ask::Mute(mute));
        }
        if on != self.playing {
            let _ = self.tx.send(Ask::Play(on));
        }
        (self.playing, self.rate, self.mute) = (on, rate, mute);
    }

    /// Vai para `at` (ms). Pulos seguidos (arrastando a barra) não fazem fila: vale o último.
    pub fn seek(&mut self, at: f64) {
        self.jump += 1;
        self.lock().ended = false;
        let _ = self.tx.send(Ask::Seek(at, self.jump));
    }

    /// O quadro de agora, para pintar com `width` px de largura, e o instante dele (ms). O instante é
    /// `None` enquanto um pulo não chega.
    pub fn frame(&mut self, ctx: &egui::Context, width: u32) -> Option<(egui::TextureId, Option<f64>)> {
        // De 64 em 64: mudar o tamanho da janela não refaz tudo a cada quadro.
        let width = width.next_multiple_of(64);
        if width != self.width {
            self.width = width;
            let _ = self.tx.send(Ask::Width(width));
        }
        let (image, at) = {
            let mut s = self.lock();
            s.seen = Instant::now();
            let jump = self.jump;
            s.frame.as_mut().map_or((None, None), |f| (f.image.take(), (f.jump == jump).then_some(f.at)))
        };
        if let Some(i) = image {
            match &mut self.tex {
                Some(t) => t.set(i, egui::TextureOptions::LINEAR),
                None => self.tex = Some(ctx.load_texture("video", i, egui::TextureOptions::LINEAR)),
            }
        }
        self.tex.as_ref().map(|t| (t.id(), at))
    }
}

#[cfg(windows)]
mod player {
    use super::{Ask, Frame, Info, Shared, UNSEEN};
    use egui::{Color32, ColorImage};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, Result, BSTR, PCWSTR};
    use windows::Win32::Foundation::{HMODULE, RECT, S_OK};
    use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

    /// Com o vídeo andando, de quanto em quanto tempo procurar quadro novo; e com ele parado.
    const TICK: Duration = Duration::from_millis(4);
    const IDLE: Duration = Duration::from_millis(200);
    /// Depois de um pedido, quanto tempo procurar depressa: o quadro de um pulo demora a chegar.
    const AWAKE: Duration = Duration::from_secs(2);

    #[implement(IMFMediaEngineNotify)]
    struct Notify(Sender<Ask>);

    impl IMFMediaEngineNotify_Impl for Notify_Impl {
        fn EventNotify(&self, event: u32, _: usize, _: u32) -> Result<()> {
            let _ = self.0.send(Ask::Event(event));
            Ok(())
        }
    }

    /// O COM e o Media Foundation abertos nesta thread.
    struct Session;

    impl Session {
        fn start() -> Result<Session> {
            // SAFETY: cada abertura tem o par dela no `Drop`; em caso de erro no meio, desfaz.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                MFStartup(MF_VERSION, MFSTARTUP_LITE).inspect_err(|_| CoUninitialize())?;
            }
            Ok(Session)
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            // SAFETY: par de `start`, na mesma thread.
            unsafe {
                let _ = MFShutdown();
                CoUninitialize();
            }
        }
    }

    /// Onde a placa escreve o quadro e de onde o processador lê.
    struct Canvas {
        size: [u32; 2],
        draw: ID3D11Texture2D,
        read: ID3D11Texture2D,
    }

    struct Gpu {
        device: ID3D11Device,
        ctx: ID3D11DeviceContext,
        canvas: Option<Canvas>,
    }

    impl Gpu {
        fn open() -> Result<Gpu> {
            let mut last = None;
            // Sem placa que decodifique vídeo, a do próprio Windows, por software.
            for (kind, flags) in [(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT), (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT)] {
                let (mut device, mut ctx) = (None, None);
                // SAFETY: os ponteiros são de variáveis locais que vivem até o fim da chamada.
                let r = unsafe { D3D11CreateDevice(None, kind, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx)) };
                match (r, device, ctx) {
                    (Ok(()), Some(device), Some(ctx)) => {
                        // O tocador usa a mesma placa nas threads dele.
                        // SAFETY: interface válida, recém-criada.
                        unsafe {
                            let _ = device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
                        }
                        return Ok(Gpu { device, ctx, canvas: None });
                    }
                    (r, ..) => last = r.err(),
                }
            }
            Err(last.unwrap_or_else(windows::core::Error::empty))
        }

        fn canvas(&mut self, size: [u32; 2]) -> Result<&Canvas> {
            if self.canvas.as_ref().is_none_or(|c| c.size != size) {
                let make = |usage, bind: D3D11_BIND_FLAG, cpu: D3D11_CPU_ACCESS_FLAG| -> Result<ID3D11Texture2D> {
                    let desc = D3D11_TEXTURE2D_DESC {
                        Width: size[0],
                        Height: size[1],
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: usage,
                        BindFlags: bind.0 as u32,
                        CPUAccessFlags: cpu.0 as u32,
                        MiscFlags: 0,
                    };
                    let mut t = None;
                    // SAFETY: descrição e saída locais.
                    unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut t))? };
                    t.ok_or_else(windows::core::Error::empty)
                };
                let draw = make(D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_FLAG(0))?;
                let read = make(D3D11_USAGE_STAGING, D3D11_BIND_FLAG(0), D3D11_CPU_ACCESS_READ)?;
                self.canvas = Some(Canvas { size, draw, read });
            }
            Ok(self.canvas.as_ref().expect("acabou de ser feita"))
        }

        /// O quadro de agora, reduzido para `size`.
        fn grab(&mut self, engine: &IMFMediaEngine, size: [u32; 2]) -> Result<ColorImage> {
            let ctx = self.ctx.clone();
            let c = self.canvas(size)?;
            let (w, h) = (size[0] as usize, size[1] as usize);
            let all = RECT { left: 0, top: 0, right: size[0] as i32, bottom: size[1] as i32 };
            let mut px = Vec::with_capacity(w * h);
            // SAFETY: as duas texturas têm `size` e o mesmo formato. Entre o `Map` e o `Unmap`,
            // `pData` aponta para `h` linhas de `RowPitch` bytes, cada uma com ao menos `w` pixels.
            unsafe {
                engine.TransferVideoFrame(&c.draw, None, &all, None)?;
                ctx.CopyResource(&c.read, &c.draw);
                let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                ctx.Map(&c.read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                for y in 0..h {
                    let row = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w * 4);
                    px.extend(row.as_chunks::<4>().0.iter().map(|b| Color32::from_rgb(b[2], b[1], b[0])));
                }
                ctx.Unmap(&c.read, 0);
            }
            Ok(ColorImage::new([w, h], px))
        }
    }

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain([0]).collect()
    }

    /// Abre o tocador com o vídeo de `path`.
    fn engine(path: &Path, gpu: &Gpu, back: Sender<Ask>) -> Result<IMFMediaEngine> {
        let notify: IMFMediaEngineNotify = Notify(back).into();
        // SAFETY: todos os ponteiros são de variáveis locais, e cada interface é conferida antes de
        // ser usada. O texto do caminho vive até o fim da chamada.
        unsafe {
            let (mut token, mut manager) = (0, None);
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or_else(windows::core::Error::empty)?;
            manager.ResetDevice(&gpu.device, token)?;
            let mut attrs = None;
            MFCreateAttributes(&mut attrs, 3)?;
            let attrs = attrs.ok_or_else(windows::core::Error::empty)?;
            attrs.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            attrs.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager)?;
            attrs.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            let factory: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &attrs)?;
            // O arquivo aberto, e não o caminho como endereço: nome com "#" ou "%" também vale.
            let p = wide(path.as_os_str());
            let bytes = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, PCWSTR(p.as_ptr()))?;
            let name = BSTR::from(path.file_name().unwrap_or_default().to_string_lossy().as_ref());
            engine.cast::<IMFMediaEngineEx>()?.SetSourceFromByteStream(&bytes, &name)?;
            Ok(engine)
        }
    }

    /// O tocador até a tela soltar o vídeo.
    pub fn run(path: &Path, ui: &egui::Context, out: &Mutex<Shared>, rx: &Receiver<Ask>, back: Sender<Ask>) -> Result<()> {
        let _session = Session::start()?;
        let mut gpu = Gpu::open()?;
        let engine = engine(path, &gpu, back)?;
        let r = play(&engine, &mut gpu, ui, out, rx);
        // SAFETY: interface válida; depois disto ela não é mais usada.
        unsafe {
            let _ = engine.Shutdown();
        }
        r
    }

    fn play(engine: &IMFMediaEngine, gpu: &mut Gpu, ui: &egui::Context, out: &Mutex<Shared>, rx: &Receiver<Ask>) -> Result<()> {
        let mut info: Option<Info> = None;
        // O que a tela quer, e se ela ainda está olhando.
        let (mut on, mut running) = (false, false);
        // O pulo que ainda não foi pedido, o que está a caminho e o último que chegou.
        let (mut next, mut going, mut jump): (Option<(f64, u64)>, Option<u64>, u64) = (None, None, 0);
        let (mut width, mut redraw) = (0, false);
        let mut awake = Instant::now() + AWAKE;
        loop {
            let first = match rx.recv_timeout(if running || Instant::now() < awake { TICK } else { IDLE }) {
                Ok(a) => Some(a),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            };
            // SAFETY (todas as chamadas ao tocador): a interface vive até `run` acabar.
            for a in first.into_iter().chain(rx.try_iter()) {
                awake = Instant::now() + AWAKE;
                match a {
                    Ask::Close => return Ok(()),
                    Ask::Play(p) => on = p,
                    Ask::Mute(m) => unsafe { engine.SetMuted(m)? },
                    // Abrir o arquivo volta a velocidade para a padrão: por isso as duas.
                    Ask::Rate(r) => unsafe {
                        engine.SetDefaultPlaybackRate(r)?;
                        engine.SetPlaybackRate(r)?;
                    },
                    Ask::Seek(t, n) => next = Some((t, n)),
                    Ask::Width(w) => (width, redraw) = (w, true),
                    Ask::Event(e) => match MF_MEDIA_ENGINE_EVENT(e as i32) {
                        MF_MEDIA_ENGINE_EVENT_LOADEDDATA => {
                            let (mut w, mut h) = (0, 0);
                            let ms = unsafe {
                                let _ = engine.GetNativeVideoSize(Some(&mut w), Some(&mut h));
                                engine.GetDuration() * 1_000.0
                            };
                            let mut o = out.lock().unwrap();
                            if w == 0 || h == 0 {
                                o.error = Some("O Windows só abriu o som deste vídeo. Se ele é HEVC ou AV1, instale a extensão de vídeo na Microsoft Store.".into());
                                drop(o);
                                ui.request_repaint();
                                return Ok(());
                            }
                            info = Some(Info { ms: if ms.is_finite() { ms } else { 0.0 }, size: [w, h] });
                            o.info = info;
                            redraw = true;
                            drop(o);
                            ui.request_repaint();
                        }
                        MF_MEDIA_ENGINE_EVENT_SEEKED => {
                            if let Some(n) = going.take() {
                                (jump, redraw) = (n, true);
                            }
                        }
                        MF_MEDIA_ENGINE_EVENT_ENDED => {
                            out.lock().unwrap().ended = true;
                            ui.request_repaint();
                        }
                        MF_MEDIA_ENGINE_EVENT_ERROR => {
                            out.lock().unwrap().error = Some("O Windows não abriu este vídeo. Se ele é HEVC ou AV1, instale a extensão de vídeo na Microsoft Store.".into());
                            ui.request_repaint();
                            return Ok(());
                        }
                        _ => {}
                    },
                }
            }
            let Some(i) = info else { continue };
            if going.is_none() {
                if let Some((t, n)) = next.take() {
                    unsafe { engine.SetCurrentTime((t / 1_000.0).clamp(0.0, (i.ms / 1_000.0 - 0.05).max(0.0)))? };
                    going = Some(n);
                }
            }
            let want = on && out.lock().unwrap().seen.elapsed() < UNSEEN;
            if want != running {
                unsafe { if want { engine.Play()? } else { engine.Pause()? } };
                running = want;
            }
            if width == 0 {
                continue;
            }
            let mut pts = 0;
            // Direto na tabela: a versão pronta não conta se há quadro novo (`S_OK`) ou não.
            let new = unsafe { (Interface::vtable(engine).OnVideoStreamTick)(engine.as_raw(), &mut pts) } == S_OK;
            if !new && !redraw {
                continue;
            }
            let w = width.min(i.size[0]).max(64);
            let size = [w, (w as u64 * i.size[1] as u64 / i.size[0] as u64).max(1) as u32];
            // Logo depois de abrir ou pular ainda pode não haver quadro: fica para a próxima volta.
            let Ok(image) = gpu.grab(engine, size) else { continue };
            let at = if new { pts as f64 / 10_000.0 } else { unsafe { engine.GetCurrentTime() * 1_000.0 } };
            redraw = false;
            out.lock().unwrap().frame = Some(Frame { image: Some(image), at, jump });
            ui.request_repaint();
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Com um vídeo de verdade: `TETHYS_VIDEO=<arquivo> cargo test -p tethys-app film -- --ignored`.
    #[test]
    #[ignore = "precisa de um vídeo"]
    fn abre_pula_e_toca_no_instante_certo() {
        let path = std::env::var_os("TETHYS_VIDEO").expect("TETHYS_VIDEO");
        let ctx = egui::Context::default();
        let mut f = Film::open(&ctx, Path::new(&path));
        f.play(false, 1.0, true);
        let at = |f: &mut Film| f.frame(&ctx, 1_280).and_then(|x| x.1);
        let wait = |f: &mut Film, what: &str, ok: &dyn Fn(f64) -> bool| {
            let t0 = Instant::now();
            loop {
                assert!(f.error().is_none(), "{what}: {:?}", f.error());
                assert!(t0.elapsed() < Duration::from_secs(10), "{what} demorou");
                if let Some(a) = at(f).filter(|a| ok(*a)) {
                    println!("{what}: {:?}, em {a}", t0.elapsed());
                    return a;
                }
                std::thread::sleep(Duration::from_millis(3));
            }
        };
        wait(&mut f, "abrir", &|_| true);
        let i = f.info().unwrap();
        println!("{i:?}");
        for to in [i.ms * 0.5, i.ms * 0.25, 1_234.0] {
            f.seek(to);
            let a = wait(&mut f, "pular", &|_| true);
            assert!((a - to).abs() < 40.0, "pediu {to}, veio {a}");
        }
        // Dois segundos tocando: o instante dos quadros anda junto com o relógio.
        f.play(true, 1.0, true);
        let a0 = wait(&mut f, "tocar", &|a| a > 1_434.0);
        let (t0, mut seen, mut last) = (Instant::now(), 0, 0.0);
        while t0.elapsed() < Duration::from_secs(2) {
            let a = at(&mut f).unwrap();
            if a != last {
                assert!(a > last, "voltou de {last} para {a}");
                (seen, last) = (seen + 1, a);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        println!("{seen} quadros em 2 s, e o vídeo andou {:.0} ms", last - a0);
        assert!((last - a0 - 2_000.0).abs() < 120.0);
        // Sem ninguém pedindo quadro, para.
        std::thread::sleep(UNSEEN + Duration::from_millis(600));
        let a = at(&mut f).unwrap();
        assert!(a - last < 1_000.0, "andou {} ms sem ninguém olhando", a - last);
    }
}
