//! Link do céu: o estado que dá para mandar a alguém (arranjo, estrela em foco e lente).
//!
//! - **Web:** a URL acompanha o céu (`#ceu?modo=elementos&foco=1404&lente=times`), trocada no
//!   lugar com `history.replaceState` (sem encher o "voltar"). Abrir a página com um link desses
//!   abre o Céu assim; colar outro link na barra de endereço reaplica.
//! - **Desktop e web:** "Copiar link" copia o endereço da versão web com o estado de agora.
//! - **Desktop:** `tethys --link "<endereço>"` abre o céu como o link pede.
//!
//! Com camadas trocadas à mão, o link leva também as que estão ligadas, pelo índice em `Layer::ALL`
//! (`camadas=0.2.5`). Os links de antes das lentes só têm isso: abrem na lente mais parecida, com o que
//! difere dela trocado.

use super::{layers, lens::Lens, Layer, Mode, SkyState};

/// Endereço da versão web. `TETHYS_WEB_URL` na compilação troca (fork, domínio próprio).
pub const WEB_URL: &str = match option_env!("TETHYS_WEB_URL") {
    Some(u) => u,
    None => "https://joaojsrbr.github.io/Tethys/",
};

fn mode_key(m: Mode) -> &'static str {
    match m {
        Mode::Synergy => "ceu",
        Mode::Timeline => "linha",
        Mode::Elements => "elementos",
        Mode::Summit => "convocacoes",
    }
}

/// O estado de agora como fragmento (`#ceu?...`).
pub(super) fn encode(st: &SkyState) -> String {
    // A Galáxia é o outro desenho do Céu: no link, um modo próprio.
    let mut s = format!("#ceu?modo={}", if st.in_galaxy() { "galaxia" } else { mode_key(st.mode) });
    if let Some(id) = st.sel {
        s.push_str(&format!("&foco={id}"));
    }
    s.push_str(&format!("&lente={}", st.lens.key()));
    if st.flips != 0 {
        let on: Vec<String> = Layer::ALL.into_iter().filter(|l| st.lens.shows(*l) != (st.flips & layers::bit(*l) != 0)).map(|l| (l as usize).to_string()).collect();
        s.push_str(&format!("&camadas={}", on.join(".")));
    }
    // Máquina do tempo aberta: o céu da data (campo no fim; links antigos continuam valendo). Nos
    // arranjos que já têm régua, hoje não precisa ser dito.
    if let Some(t) = st.past() {
        let (y, m, d) = super::chrono::ymd(t);
        s.push_str(&format!("&data={y:04}-{m:02}-{d:02}"));
    }
    s
}

/// O que um link pede. Campos ausentes ficam como estão.
#[derive(Debug, PartialEq)]
pub(super) struct Wanted {
    mode: Option<Mode>,
    /// `modo=galaxia` liga a Galáxia de Fibonacci e `modo=ceu` a desliga (os dois são o Céu).
    galaxy: Option<bool>,
    focus: Option<u32>,
    lens: Option<Lens>,
    /// As camadas ligadas, quando o link diz quais.
    on: Option<Vec<usize>>,
    /// `data=AAAA-MM-DD`: abre a máquina do tempo nesse dia (meio-dia UTC, longe da virada).
    date: Option<i64>,
}

fn parse_date(v: &str) -> Option<i64> {
    let mut it = v.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    if it.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(2000..=2200).contains(&y) {
        return None;
    }
    Some(super::feats::civil_days(y, m, d) * 86_400 + 43_200)
}

/// Lê `#ceu?...` (com ou sem o `#`). Outra coisa: `None`.
pub(super) fn parse(h: &str) -> Option<Wanted> {
    let h = h.trim_start_matches('#');
    let rest = h.strip_prefix("ceu")?;
    let q = rest.strip_prefix('?').unwrap_or("");
    let mut w = Wanted { mode: None, galaxy: None, focus: None, lens: None, on: None, date: None };
    for kv in q.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        match k {
            "modo" => {
                w.galaxy = match v {
                    "ceu" => Some(false),
                    "galaxia" => Some(true),
                    _ => None,
                };
                w.mode = match v {
                    "ceu" | "galaxia" => Some(Mode::Synergy),
                    "linha" => Some(Mode::Timeline),
                    "elementos" => Some(Mode::Elements),
                    "convocacoes" => Some(Mode::Summit),
                    _ => None,
                }
            }
            "foco" => w.focus = v.parse().ok(),
            "lente" => w.lens = Lens::of_key(v),
            "camadas" => w.on = Some(v.split('.').filter_map(|x| x.parse().ok()).filter(|k| *k < Layer::ALL.len()).collect()),
            "data" => w.date = parse_date(v),
            _ => {}
        }
    }
    Some(w)
}

/// Aplica o pedido ao céu (o voo até a estrela sai no próximo quadro).
pub(super) fn apply(st: &mut SkyState, w: Wanted, t: f64) {
    if let Some(m) = w.mode {
        st.switch_mode(m, t);
    }
    if let Some(g) = w.galaxy {
        st.galaxy = g;
    }
    let on = |l: Layer| w.on.as_ref().is_some_and(|v| v.contains(&(l as usize)));
    if let Some(l) = w.lens.or(w.on.as_ref().map(|_| Lens::from_layers(on))) {
        st.look_through(l, t);
        st.flips = if w.on.is_some() { layers::flips_from(l, on) } else { 0 };
    }
    if let Some(id) = w.focus {
        st.select(Some(id), t);
        st.fly = Some(id);
    }
    // A data não passa de hoje: a régua acaba em hoje. A Galáxia não tem régua (o peso é o de hoje).
    let date = w.date.filter(|_| !st.in_galaxy());
    st.chrono = date.map(|d| super::chrono::Chrono { t: d.min(crate::views::convene::now_unix()) as f64, playing: false });
}

/// Endereço completo para copiar.
pub(super) fn url(st: &SkyState) -> String {
    format!("{WEB_URL}{}", encode(st))
}

/// De quanto em quanto tempo o endereço pode mudar (s). O navegador recusa trocas demais (o Chrome para
/// em 200 a cada 10 s), e tocando a régua a data muda a cada quadro.
#[cfg(target_arch = "wasm32")]
const PACE: f64 = 0.25;

/// A cada quadro do céu: na web, aplica um link novo da barra de endereço e mantém a URL em dia.
#[cfg(target_arch = "wasm32")]
pub(super) fn sync(ctx: &egui::Context, st: &mut SkyState, t: f64) {
    let Some(loc) = web_sys::window().map(|w| w.location()) else { return };
    let hash = loc.hash().unwrap_or_default();
    // Endereço de outra tela colado na barra (`#novidades`, `#resonator/…`): é do `route`, que
    // navega para lá neste quadro. Não sobrescrever.
    if hash != st.link_last && !hash.is_empty() && !hash.starts_with("#ceu") {
        return;
    }
    if hash != st.link_last && hash.starts_with("#ceu") {
        if let Some(w) = parse(&hash) {
            apply(st, w, t);
        }
    }
    st.link_last = hash;
    let now = encode(st);
    if now == st.link_last {
        return;
    }
    let wrote = egui::Id::unique("sky_link_t");
    let left = ctx.data(|d| d.get_temp::<f64>(wrote)).map_or(0.0, |at| PACE - (t - at));
    if left > 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        return;
    }
    ctx.data_mut(|d| d.insert_temp(wrote, t));
    if let Some(h) = web_sys::window().and_then(|w| w.history().ok()) {
        let _ = h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&now));
    }
    // O que ficou na barra, e não o que se pediu: uma troca recusada não pode parecer um link novo.
    st.link_last = loc.hash().unwrap_or_default();
}

/// Desktop: `tethys --link "<endereço com #ceu?...>"` abre o céu assim (uma vez por sessão).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn sync(_: &egui::Context, st: &mut SkyState, t: f64) {
    if !st.link_last.is_empty() {
        return;
    }
    st.link_last = "lido".into();
    let args: Vec<String> = std::env::args().collect();
    let Some(arg) = args.iter().position(|a| a == "--link").and_then(|i| args.get(i + 1)) else { return };
    let frag = arg.find('#').map_or(arg.as_str(), |i| &arg[i..]);
    if let Some(w) = parse(frag) {
        apply(st, w, t);
    }
}

/// Desktop: o app abriu com `--link`? (para a tela inicial ser o Céu)
#[cfg(not(target_arch = "wasm32"))]
fn has_link_arg() -> bool {
    std::env::args().any(|a| a == "--link")
}

/// Fora do céu, a URL perde o `#ceu` (o link não fica apontando para uma tela que não está aberta).
#[cfg(target_arch = "wasm32")]
pub fn leave() {
    let Some(w) = web_sys::window() else { return };
    if w.location().hash().unwrap_or_default().starts_with("#ceu") {
        if let Ok(h) = w.history() {
            let path = w.location().pathname().unwrap_or_default() + &w.location().search().unwrap_or_default();
            let _ = h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&path));
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn leave() {}

/// A página abriu com um link do céu? (para a tela inicial ser o Céu)
pub fn opened_with_link() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window().and_then(|w| w.location().hash().ok()).is_some_and(|h| h.starts_with("#ceu"))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        has_link_arg()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_ida_e_volta() {
        let st = SkyState { mode: Mode::Elements, sel: Some(1404), lens: Lens::Prep, ..Default::default() };
        let h = encode(&st);
        assert_eq!(h, "#ceu?modo=elementos&foco=1404&lente=preparo");
        let w = parse(&h).unwrap();
        assert_eq!(w, Wanted { mode: Some(Mode::Elements), galaxy: None, focus: Some(1404), lens: Some(Lens::Prep), on: None, date: None });
    }

    #[test]
    fn link_leva_as_camadas_trocadas() {
        let flips = layers::bit(Layer::Orbits) | layers::bit(Layer::Horizon);
        let st = SkyState { lens: Lens::Times, flips, ..Default::default() };
        let h = encode(&st);
        assert_eq!(h, "#ceu?modo=ceu&lente=times&camadas=0.1.2.3.6.10.11");
        let mut outro = SkyState::default();
        apply(&mut outro, parse(&h).unwrap(), 0.0);
        assert_eq!((outro.lens, outro.flips), (Lens::Times, flips));
        // Um link de antes das lentes abre com as mesmas camadas.
        apply(&mut outro, parse("#ceu?camadas=1.2.5.7.15").unwrap(), 1.0);
        assert_eq!(outro.lens, Lens::Mine);
        for l in Layer::ALL {
            assert_eq!(outro.lens.shows(l) != (outro.flips & layers::bit(l) != 0), [1, 2, 5, 7, 15].contains(&(l as usize)), "{l:?}");
        }
    }

    #[test]
    fn link_tolerante() {
        assert_eq!(parse("#catalogo"), None);
        let w = parse("ceu?foco=abc&camadas=1.999.x&modo=?&data=2024-13-01").unwrap();
        assert_eq!(w, Wanted { mode: None, galaxy: None, focus: None, lens: None, on: Some(vec![1]), date: None });
        assert_eq!(parse("#ceu?lente=outra").unwrap().lens, None);
        assert!(parse("#ceu").is_some());
        assert_eq!(parse("#ceu?data=2024-05").unwrap().date, None);
    }

    #[test]
    fn link_da_galaxia_ida_e_volta() {
        let st = SkyState { mode: Mode::Synergy, galaxy: true, sel: Some(1404), ..Default::default() };
        let h = encode(&st);
        assert_eq!(h, "#ceu?modo=galaxia&foco=1404&lente=times");
        let mut outro = SkyState::default();
        apply(&mut outro, parse(&h).unwrap(), 0.0);
        assert!(outro.in_galaxy());
        assert_eq!(outro.sel, Some(1404));
        // O link do Céu volta às constelações, e a data não abre a régua dentro da Galáxia.
        apply(&mut outro, parse("#ceu?modo=galaxia&data=2024-05-23").unwrap(), 1.0);
        assert!(outro.in_galaxy() && outro.chrono.is_none());
        apply(&mut outro, parse("#ceu?modo=ceu").unwrap(), 2.0);
        assert!(!outro.in_galaxy());
    }

    #[test]
    fn o_app_abre_nas_constelacoes() {
        // Quem fechou o app na Galáxia, numa versão que a guardava.
        let st = SkyState { mode: Mode::Synergy, galaxy: true, lens: Lens::Prep, ..Default::default() };
        let mut salvo = serde_json::to_value(st.prefs()).unwrap();
        assert!(salvo.get("galaxy").is_none());
        salvo["galaxy"] = true.into();
        let mut volta = SkyState::default();
        volta.apply(serde_json::from_value(salvo).unwrap());
        assert!(!volta.in_galaxy());
        assert!(volta.lens == Lens::Prep, "o resto das preferências continua");
    }

    #[test]
    fn link_com_data_ida_e_volta() {
        // 23/05/2024, meio-dia UTC.
        let t = 1_716_465_600;
        let st = SkyState { chrono: Some(crate::views::sky::chrono::Chrono { t: t as f64, playing: true }), ..Default::default() };
        let h = encode(&st);
        assert!(h.ends_with("&data=2024-05-23"), "{h}");
        assert_eq!(parse(&h).unwrap().date, Some(t));
    }
}
