//! "No OBS": liga a página que o overlay entrega neste PC ([`tethys_input::obs`]) e ajuda a pôr
//! ela na cena. A escolha fica em `overlay/obs.json`.

use super::*;
use tethys_input::obs;
use tethys_sync::overlay::{Obs, ObsLink};

/// Quanto o exemplo fica no OBS (ms): dá para trazer a fonte e acertar o lugar.
const DEMO_MS: i64 = 60_000;
/// Quanto o botão diz "Copiado" (s).
const COPIED: f64 = 2.0;
/// Abaixo disto o botão desce para baixo do texto.
const NARROW: f32 = 560.0;

#[derive(Default)]
pub struct ObsState {
    pub now: Obs,
    copied: Option<f64>,
}

fn clock_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

impl ObsState {
    /// O arquivo é refeito ao abrir a tela: uma versão nova do app pode ter mudado a página.
    pub fn load(&mut self, dir: &Path) {
        self.now = overlay::load_obs(dir);
        if self.now.ready() {
            let _ = obs::write_file(dir, &self.now);
        }
    }

    fn set(&mut self, dir: &Path, f: impl FnOnce(&mut Obs)) -> Result<(), String> {
        let mut o = self.now.clone();
        f(&mut o);
        if o.on && !o.ready() {
            o.key = obs::new_key().ok_or("o Windows não sorteou a chave do endereço")?;
        }
        overlay::save_obs(dir, &o).map_err(|e| format!("{e:#}"))?;
        if o.on {
            obs::write_file(dir, &o).map_err(|e| e.to_string())?;
        } else {
            obs::remove_file(dir);
        }
        self.now = o;
        Ok(())
    }
}

/// Abre a pasta com o arquivo já escolhido, pronto para arrastar.
fn reveal(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
    }
    #[cfg(not(windows))]
    let _ = path;
}

/// Uma linha da lista: ao lado, ou com o botão embaixo em tela estreita.
fn line(ui: &mut egui::Ui, title: &str, sub: &str, add: impl FnOnce(&mut egui::Ui)) {
    if ui.available_width() >= NARROW {
        return opt(ui, true, title, sub, add);
    }
    ui.add_space(S2);
    ui.label(RichText::new(title).color(STAR).size(FS_CONTROL));
    ui.add(egui::Label::new(RichText::new(sub).color(MUTED).size(FS_LABEL)).wrap());
    ui.add_space(S2);
    ui.horizontal(add);
    ui.add_space(S2);
}

pub fn section(ui: &mut egui::Ui, st: &mut OverlayState, dir: &Path) {
    let now = clock_ms();
    let link = st.alive.map(|a| a.obs);
    let on = st.obs.now.on;
    section_title(ui, "No OBS", "Para live e para gravação: o overlay vira uma fonte do OBS, com fundo transparente.");
    let mut done = Ok(());
    let time = ui.input(|i| i.time);
    theme::panel_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut want = on;
        opt(ui, true, "Mostrar no OBS", if on { "Só este PC vê" } else { "Desligado: nada fica aberto neste PC" }, |ui| {
            switch(ui, &mut want);
            if on {
                let (text, color) = match link {
                    None => ("Overlay fechado", MUTED),
                    Some(ObsLink::Connected) => ("Conectado", CALM),
                    Some(ObsLink::Busy) => ("Sem porta", LAMENT),
                    Some(_) => ("Esperando o OBS", MUTED),
                };
                ui.add_space(S2);
                dot(ui, text, color, 0.0);
            }
        });
        if want != on {
            // Ligou: o exemplo já começa, e a fonte aparece assim que chega no OBS.
            done = st.obs.set(dir, |o| (o.on, o.demo_until) = (want, if want { now + 2 * DEMO_MS } else { 0 }));
        }
        if !on {
            return;
        }
        if link == Some(ObsLink::Busy) {
            line(ui, "Outro programa está usando a porta", "Trocando, tire a fonte antiga do OBS e arraste o arquivo de novo", |ui| {
                if pill(ui, "Trocar a porta", Btn::Ghost, true).clicked() {
                    done = st.obs.set(dir, |o| o.port = if o.port >= 47_699 { Obs::default().port } else { o.port + 1 });
                }
            });
        }
        line(ui, "Arraste o arquivo para dentro do OBS", "A fonte entra do tamanho da tela, com o overlay no mesmo lugar do jogo", |ui| {
            if pill(ui, &format!("{} Mostrar o arquivo", theme::icon::EXTERNAL_LINK), Btn::Ghost, true).clicked() {
                match obs::write_file(dir, &st.obs.now) {
                    Ok(p) => reveal(&p),
                    Err(e) => done = Err(e.to_string()),
                }
            }
        });
        let left = st.obs.now.demo_until - now;
        let sub = if link.is_none() { "Abra o overlay antes: é ele que manda o desenho" } else { "Uma rotação de mentira, para acertar o lugar sem abrir o jogo" };
        line(ui, "Mostrar um exemplo no OBS", sub, |ui| {
            let (text, next) = if left > 0 && link.is_some() { (format!("Parar · {} s", (left + 999) / 1_000), 0) } else { ("Mostrar por 1 minuto".to_owned(), now + DEMO_MS) };
            if pill(ui, &text, Btn::Ghost, link.is_some()).clicked() {
                done = st.obs.set(dir, |o| o.demo_until = next);
            }
        });
        let [w, h] = obs::link_size(&st.config);
        line(ui, "Ou uma fonte só com o overlay", &format!("Crie uma fonte Navegador de {w} × {h}. Serve também se o OBS está como administrador: aí o Windows não deixa arrastar"), |ui| {
            let copied = st.obs.copied.is_some_and(|t| time - t < COPIED);
            if pill(ui, if copied { "Copiado" } else { "Copiar endereço" }, Btn::Ghost, true).clicked() {
                ui.ctx().copy_text(obs::link(&st.obs.now));
                st.obs.copied = Some(time);
            }
        });
    });
    if on {
        let combo = st.config.hotkeys.get(Shortcut::Hide).text();
        let how = if combo.is_empty() { "esconda o overlay no jogo".to_owned() } else { format!("esconda o overlay no jogo com {combo}") };
        ui.add_space(S2);
        ui.add(egui::Label::new(RichText::new(format!("Se o OBS captura a tela inteira, {how}, para ele não aparecer duas vezes. No OBS ele continua.")).color(MUTED).size(FS_LABEL)).wrap());
    }
    if let Err(e) = done {
        st.note = Some(format!("Não deu para mudar o OBS: {e}."));
    }
}
