//! Link do céu: o estado que dá para mandar a alguém (arranjo, estrela em foco e camadas).
//!
//! - **Web:** a URL acompanha o céu (`#ceu?modo=elementos&foco=1404&camadas=0.2.5`), trocada no
//!   lugar com `history.replaceState` (sem encher o "voltar"). Abrir a página com um link desses
//!   abre o Céu assim; colar outro link na barra de endereço reaplica.
//! - **Desktop e web:** "Copiar link" copia o endereço da versão web com o estado de agora.
//! - **Desktop:** `tethys --link "<endereço>"` abre o céu como o link pede.
//!
//! As camadas vão pelo índice em `Layer::ALL`; camada nova entra sempre no fim, então links
//! antigos continuam valendo.

use super::{Mode, SkyState, N_LAYERS};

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
        Mode::Galaxy => "convocacoes",
    }
}

/// O estado de agora como fragmento (`#ceu?...`).
pub(super) fn encode(st: &SkyState) -> String {
    let mut s = format!("#ceu?modo={}", mode_key(st.mode));
    if let Some(id) = st.sel {
        s.push_str(&format!("&foco={id}"));
    }
    let on: Vec<String> = (0..N_LAYERS).filter(|k| st.layers[*k]).map(|k| k.to_string()).collect();
    s.push_str(&format!("&camadas={}", on.join(".")));
    s
}

/// O que um link pede. Campos ausentes ficam como estão.
#[derive(Debug, PartialEq)]
pub(super) struct Wanted {
    mode: Option<Mode>,
    focus: Option<u32>,
    layers: Option<Vec<usize>>,
}

/// Lê `#ceu?...` (com ou sem o `#`). Outra coisa: `None`.
pub(super) fn parse(h: &str) -> Option<Wanted> {
    let h = h.trim_start_matches('#');
    let rest = h.strip_prefix("ceu")?;
    let q = rest.strip_prefix('?').unwrap_or("");
    let mut w = Wanted { mode: None, focus: None, layers: None };
    for kv in q.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        match k {
            "modo" => {
                w.mode = match v {
                    "ceu" => Some(Mode::Synergy),
                    "linha" => Some(Mode::Timeline),
                    "elementos" => Some(Mode::Elements),
                    "convocacoes" => Some(Mode::Galaxy),
                    _ => None,
                }
            }
            "foco" => w.focus = v.parse().ok(),
            "camadas" => w.layers = Some(v.split('.').filter_map(|x| x.parse().ok()).filter(|k| *k < N_LAYERS).collect()),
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
    if let Some(ls) = w.layers {
        for (k, on) in st.layers.iter_mut().enumerate() {
            *on = ls.contains(&k);
        }
    }
    if let Some(id) = w.focus {
        st.select(Some(id), t);
        st.fly = Some(id);
    }
}

/// Endereço completo para copiar.
pub(super) fn url(st: &SkyState) -> String {
    format!("{WEB_URL}{}", encode(st))
}

/// A cada quadro do céu: na web, aplica um link novo da barra de endereço e mantém a URL em dia.
#[cfg(target_arch = "wasm32")]
pub(super) fn sync(st: &mut SkyState, t: f64) {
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
    let now = encode(st);
    if now != hash {
        if let Some(h) = web_sys::window().and_then(|w| w.history().ok()) {
            let _ = h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&now));
        }
    }
    st.link_last = now;
}

/// Desktop: `tethys --link "<endereço com #ceu?...>"` abre o céu assim (uma vez por sessão).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn sync(st: &mut SkyState, t: f64) {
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
        let mut layers = [false; N_LAYERS];
        layers[0] = true;
        layers[2] = true;
        let st = SkyState { mode: Mode::Elements, sel: Some(1404), layers, ..Default::default() };
        let h = encode(&st);
        assert_eq!(h, "#ceu?modo=elementos&foco=1404&camadas=0.2");
        let w = parse(&h).unwrap();
        assert_eq!(w, Wanted { mode: Some(Mode::Elements), focus: Some(1404), layers: Some(vec![0, 2]) });
    }

    #[test]
    fn link_tolerante() {
        assert_eq!(parse("#catalogo"), None);
        let w = parse("ceu?foco=abc&camadas=1.999.x&modo=?").unwrap();
        assert_eq!(w, Wanted { mode: None, focus: None, layers: Some(vec![1]) });
        assert!(parse("#ceu").is_some());
    }
}
