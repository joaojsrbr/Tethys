//! A luta tocando junto com o vídeo já gravado dela ([`crate::film`]).
//!
//! - Com vídeo, quem anda é ele: a luta vai para o instante do quadro que está na tela. Antes de o
//!   vídeo começar e depois de ele acabar, a luta segue no relógio dela.
//! - Qual vídeo e quando ele começou é com [`tethys_sync::film`]: o log do OBS diz os dois. Sem ele, a
//!   pessoa escolhe o arquivo e acerta o tempo aqui.

use super::*;
use tethys_sync::film::{self, Film as Link, Films, Origin, Take};
use tethys_sync::overlay::{Layout as Pieces, Style};

/// A imagem não passa disto da altura da janela: os botões continuam à vista.
const TALL: f32 = 0.5;
/// A linha do tempo embaixo da imagem, no estilo lista, que é alto.
const BAND: f32 = 220.0;

pub(super) struct Reel {
    link: Link,
    /// `None`: o arquivo saiu do lugar.
    film: Option<crate::film::Film>,
    /// Já se sabe quando o vídeo começou.
    known: bool,
    /// De onde veio o começo (`None`: já estava guardado).
    origin: Option<Origin>,
    mute: bool,
    tuning: bool,
    /// Onde a luta ficou no quadro anterior: se mudou, alguém pulou, e o vídeo pula junto.
    last: Option<f64>,
    /// Largura da imagem (px), do quadro anterior.
    width: u32,
    tex: Option<egui::TextureId>,
}

/// O que a pessoa pediu nos botões do vídeo.
pub(super) enum Ask {
    Pick,
    Remove,
    /// O tempo mudou: guardar.
    Save,
}

/// Quanto o relógio da parede está à frente do UTC (ms).
fn offset(ms: i64) -> i64 {
    #[cfg(windows)]
    if let Some([y, m, d, h, min]) = tethys_input::win::local_time(ms).map(|t| t.map(i64::from)) {
        return film::civil(y, m, d, h, min, 0) - ms.div_euclid(60_000) * 60_000;
    }
    let _ = ms;
    0
}

/// As gravações que o OBS deste PC conta nos logs.
pub(super) fn obs() -> Vec<Take> {
    let Some(d) = std::env::var_os("APPDATA") else { return Vec::new() };
    film::obs_takes(&Path::new(&d).join("obs-studio").join("logs"), offset)
}

pub(super) fn is_video(p: &Path) -> bool {
    p.extension().is_some_and(|e| film::EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

impl Reel {
    /// Um vídeo cujo começo já se sabe.
    pub fn saved(ctx: &egui::Context, link: Link, origin: Option<Origin>) -> Reel {
        let film = link.path.is_file().then(|| crate::film::Film::open(ctx, &link.path));
        Reel { link, film, known: true, origin, mute: false, tuning: false, last: None, width: 640, tex: None }
    }

    /// Um vídeo que a pessoa escolheu: o começo sai da duração, quando ele abrir. Se é o de antes
    /// (`old`) noutra pasta, o tempo já acertado continua valendo.
    pub fn picked(ctx: &egui::Context, path: PathBuf, r: &Run, old: Option<&Reel>) -> Reel {
        if let Some(o) = old.filter(|o| o.known && o.link.path.file_name() == path.file_name()) {
            return Reel::saved(ctx, Link { path, ..o.link.clone() }, None);
        }
        Reel { known: false, ..Reel::saved(ctx, Link { path, start: r.at, ms: 0 }, None) }
    }

    pub fn link(&self) -> &Link {
        &self.link
    }

    fn name(&self) -> String {
        self.link.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    /// O que impede o vídeo de tocar.
    fn trouble(&self) -> Option<String> {
        match &self.film {
            Some(f) => f.error(),
            None => Some("O vídeo saiu do lugar.".into()),
        }
    }

    /// Há imagem para mostrar (ou está abrindo).
    pub fn plays(&self) -> bool {
        self.trouble().is_none()
    }

    fn set(&mut self, start: i64) {
        // O vídeo pula para o novo lugar no próximo quadro.
        (self.link.start, self.last) = (start, None);
    }
}

/// Anda a luta junto com o vídeo. `None`: sem vídeo para acompanhar, o relógio é o da luta. Com ele,
/// diz se há algo novo para guardar.
pub(super) fn tick(ctx: &egui::Context, o: &mut Open, r: &Run, rate: f64, dt: f64, takes: &[Take]) -> Option<bool> {
    let len = r.ms as f64;
    let reel = o.reel.as_mut()?;
    if !reel.plays() {
        return None;
    }
    let f = reel.film.as_mut()?;
    let shown = f.frame(ctx, reel.width);
    reel.tex = shown.map(|s| s.0);
    // Abrindo: a luta espera.
    let Some(info) = f.info() else {
        ctx.request_repaint_after(Duration::from_millis(50));
        return Some(false);
    };
    let mut news = false;
    if !reel.known {
        let modified = std::fs::metadata(&reel.link.path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64);
        let (start, origin) = film::start_of(&reel.link.path, modified, info.ms as i64, r, takes, offset);
        (reel.link.start, reel.origin, reel.known, news) = (start, Some(origin), true, true);
        if origin == Origin::Nothing {
            (reel.tuning, o.playing) = (true, false);
        }
    }
    if reel.link.ms != info.ms as i64 {
        (reel.link.ms, news) = (info.ms as i64, true);
    }
    let v = reel.link.at(r, o.t);
    let inside = v >= 0.0 && v < info.ms;
    let jumped = reel.last.is_none_or(|l| (l - o.t).abs() > 0.5);
    if inside && jumped {
        f.seek(v);
    }
    // No fim do arquivo o último quadro fica: dali em diante a luta anda sozinha.
    let led = inside && (jumped || !f.ended());
    f.play(o.playing && led, rate, reel.mute);
    let was = o.t;
    if o.playing {
        match shown.and_then(|s| s.1).filter(|_| led && !jumped) {
            Some(at) => o.t = reel.link.run_t(r, at).clamp(0.0, len),
            None if led => {}
            None => o.t += dt * rate,
        }
        if o.t >= len {
            (o.t, o.playing) = (len, false);
            f.play(false, rate, reel.mute);
        }
        crate::motion::steady(ctx, 16);
    }
    // Entrar no vídeo vindo de fora é um pulo: ele não estava tocando.
    let out = reel.link.at(r, was) < 0.0 && reel.link.at(r, o.t) >= 0.0;
    reel.last = (!out).then_some(o.t);
    Some(news)
}

/// A imagem em cima e a linha do tempo embaixo, sem cobrir o jogo. Devolve o clique.
pub(super) fn stage(ui: &mut egui::Ui, o: &mut Open, r: &Run, team: &Team, c: &Config, clock_t: i64) -> Response {
    let w = ui.available_width();
    let mut cfg = Config { layout: Pieces::TimelineOnly, ..o.player.config(c) };
    if cfg.style == Style::Rail {
        // O trilho na largura toda: com a imagem em cima, mais tempo à vista diz mais que o tamanho.
        cfg.timeline_secs = tethys_input::rail::secs(w - 2.0 * S4).max(cfg.timeline_secs);
    }
    let natural = tethys_input::geom::layout(&cfg).size - vec2(2.0, 2.0) * tethys_input::geom::MARGIN - vec2(0.0, tethys_input::geom::Layout::TOP);
    let band = (natural.y * ((w - 2.0 * S4) / natural.x).min(1.0) + 2.0 * S4).min(BAND);
    let info = o.reel.as_ref().and_then(|r| r.film.as_ref()?.info());
    let aspect = info.map_or(16.0 / 9.0, |i| i.size[0] as f32 / i.size[1].max(1) as f32);
    let tall = ui.ctx().content_rect().height() * TALL;
    let h = (w / aspect).min(tall.max(200.0));
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h + band), Sense::click());
    let p = ui.painter().clone();
    p.rect_filled(rect, R_PANEL, PANEL);
    let image = Rect::from_center_size(pos2(rect.center().x, rect.top() + h / 2.0), vec2((h * aspect).min(w), h));
    let top = egui::CornerRadius { nw: R_PANEL, ne: R_PANEL, sw: 0, se: 0 };
    p.rect_filled(Rect::from_min_size(rect.min, vec2(w, h)), top, BASE);
    let ppp = ui.ctx().pixels_per_point();
    if let Some(reel) = &mut o.reel {
        reel.width = (image.width() * ppp).round() as u32;
        let v = reel.link.at(r, o.t);
        let why = match info {
            None => Some("Abrindo o vídeo…"),
            Some(_) if v < 0.0 => Some("O vídeo começa depois deste momento"),
            Some(i) if v >= i.ms => Some("O vídeo acabou antes deste momento"),
            _ => None,
        };
        match (why, reel.tex) {
            (Some(t), _) => {
                p.text(image.center(), Align2::CENTER_CENTER, t, FontId::proportional(FS_CONTROL), MUTED);
            }
            (None, Some(tex)) => {
                let corners = if image.width() >= w - 1.0 { top } else { egui::CornerRadius::ZERO };
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                p.add(egui::epaint::RectShape::filled(image, corners, Color32::WHITE).with_texture(tex, uv));
            }
            _ => {}
        }
    }
    let line = Rect::from_min_max(pos2(rect.left(), rect.top() + h), rect.max);
    paint_overlay(ui, line, &o.player.live, team, &cfg, &mut o.dev_k, clock_t, 1.0);
    p.rect_stroke(rect, R_PANEL, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// O nome do vídeo, o que houve com ele e o que dá para fazer.
pub(super) fn row(ui: &mut egui::Ui, it: &Item, o: &mut Open) -> Option<Ask> {
    let mut ask = None;
    let trouble = o.reel.as_ref()?.trouble();
    let reel = o.reel.as_mut()?;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        let name = reel.name();
        let w = (ui.available_width() - S2).min(260.0);
        let (r, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
        theme::paint_icon(ui.painter(), pos2(r.left() + 9.0, r.center().y), theme::icon::CLAPPERBOARD, 15.0, MUTED);
        text_elided(ui.painter(), pos2(r.left() + 26.0, r.center().y - 8.0), &name, FontId::proportional(FS_CONTROL), TEXT, w - 30.0);
        action_tip(resp, &name, None);
        if trouble.is_none() {
            if pill(ui, if reel.mute { "Ligar o som" } else { "Tirar o som" }, Btn::Ghost, true).clicked() {
                reel.mute = !reel.mute;
            }
            if action_tip(pill(ui, "Acertar o tempo", Btn::Ghost, !reel.tuning && reel.known), "Se os comandos aparecem antes ou depois do que se vê", None).clicked() {
                (reel.tuning, o.playing) = (true, false);
            }
        }
        if pill(ui, if reel.film.is_none() { "Achar o vídeo" } else { "Trocar" }, Btn::Ghost, true).clicked() {
            ask = Some(Ask::Pick);
        }
        if action_tip(pill(ui, "Tirar o vídeo", Btn::Ghost, true), "A luta volta a tocar sozinha. O arquivo continua onde está.", None).clicked() {
            ask = Some(Ask::Remove);
        }
    });
    let said = match (&trouble, reel.origin) {
        (Some(t), _) => Some((t.as_str(), LAMENT)),
        (None, Some(Origin::File)) => Some(("O tempo veio da data do arquivo: pode errar uns décimos de segundo.", MUTED)),
        (None, Some(Origin::Nothing)) => Some(("Não deu para saber quando este vídeo começou. Acerte o tempo:", MUTED)),
        _ => None,
    };
    if let Some((t, color)) = said {
        ui.add_space(S1);
        ui.add(egui::Label::new(RichText::new(t).color(color).size(FS_LABEL)).wrap());
    }
    if reel.tuning && trouble.is_none() {
        ui.add_space(S2);
        if tune(ui, it, reel, &mut o.t) {
            ask = ask.or(Some(Ask::Save));
        }
    }
    ask
}

/// Os comandos ficam parados e o vídeo anda até bater. `true`: mudou.
fn tune(ui: &mut egui::Ui, it: &Item, reel: &mut Reel, t: &mut f64) -> bool {
    let Some(info) = reel.film.as_ref().and_then(crate::film::Film::info) else { return false };
    let was = reel.link.start;
    let mut changed = false;
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(S2, S2);
        ui.add(egui::Label::new(RichText::new("Aqui os comandos ficam parados e só o vídeo anda. Vá para uma troca de personagem e ande o vídeo até ela acontecer na imagem.").color(MUTED).size(FS_LABEL)).wrap());
        let mut v = reel.link.at(&it.run, *t).clamp(0.0, info.ms);
        ui.spacing_mut().slider_width = ui.available_width();
        if ui.add(egui::Slider::new(&mut v, 0.0..=info.ms).show_value(false)).changed() {
            reel.set(it.run.at + (*t - v) as i64);
        }
        ui.horizontal_wrapped(|ui| {
            if pill(ui, "Ir para uma troca", Btn::Ghost, it.recipe.len() > 1).clicked() {
                let after = it.recipe.iter().skip(1).find(|e| e.from as f64 > *t + 1.0).or(it.recipe.get(1));
                *t = after.map_or(*t, |e| e.from as f64);
            }
            for (text, by) in [("−1 s", -1_000), ("−0,1 s", -100), ("−0,02 s", -20), ("+0,02 s", 20), ("+0,1 s", 100), ("+1 s", 1_000)] {
                if pill_small(ui, text, Btn::Ghost, true).clicked() {
                    reel.set(reel.link.start - by);
                }
            }
            if pill(ui, "Pronto", Btn::Primary, true).clicked() {
                (reel.tuning, reel.origin, changed) = (false, None, true);
            }
        });
    });
    changed || reel.link.start != was
}

/// O vídeo guardado desta luta.
pub(super) fn of(ctx: &egui::Context, films: &Films, r: &Run) -> Option<Reel> {
    films.of(r).map(|l| Reel::saved(ctx, l.clone(), None))
}
