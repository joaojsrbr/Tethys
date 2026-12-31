//! A ficha de verdade, sem janela, com a biblioteca real: confere que montar só o que aparece não muda o
//! tamanho da página e mede quanto custa um quadro. Pede uma **cópia** da pasta de dados (ou só o
//! `tethys.db` dela):
//!
//! ```text
//! TETHYS_PALCO=target/scratch/palco cargo test -p tethys-app resonator::palco -- --ignored --nocapture
//! ```

use super::*;
use egui::{Event, Modifiers, MouseWheelUnit, RawInput, TouchPhase};
use std::time::Instant;

const SCREEN: Vec2 = vec2(1440.0, 900.0);

struct Palco {
    ctx: egui::Context,
    store: Store,
    page: PageState,
    now: f64,
    fps: f64,
    farm: crate::views::farm::Plans,
    favorites: std::collections::BTreeSet<u32>,
    actions: Vec<Action>,
}

impl Palco {
    /// `whole`: monta a página inteira a cada quadro, como com a navegação por Tab.
    fn new(whole: bool) -> Self {
        let dir = std::env::var_os("TETHYS_PALCO").map(std::path::PathBuf::from).expect("TETHYS_PALCO = cópia da pasta de dados");
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        if whole {
            crate::motion::keyboard_on(&ctx);
        }
        let store = Store::load(dir);
        assert!(store.library.is_some(), "sem biblioteca: {:?}", store.error);
        Self { ctx, store, page: PageState::default(), now: 1.0, fps: 60.0, farm: Default::default(), favorites: Default::default(), actions: vec![] }
    }

    /// Um quadro da ficha `id`; devolve quanto levou, com os triângulos prontos para a placa (ms).
    fn frame(&mut self, id: u32, events: Vec<Event>) -> f32 {
        self.now += 1.0 / self.fps;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), time: Some(self.now), predicted_dt: 1.0 / 60.0, events, focused: true, ..Default::default() };
        let sync = crate::sync_ctl::SyncStatus::default();
        let ctx = self.ctx.clone();
        let t = Instant::now();
        let mut out = ctx.run_ui(input, |ui| {
            let mut cx = Ctx { store: &self.store, favorites: &self.favorites, recent: &[], sync: &sync, sync_sources: tethys_sync::SourceSet::default(), actions: &mut self.actions, farm: &mut self.farm, entered: 1.0, came_from: None };
            show(ui, &mut cx, &mut self.page, id);
        });
        out.textures_delta.clear();
        let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
        t.elapsed().as_secs_f32() * 1000.0
    }

    fn run(&mut self, id: u32, secs: f32) -> Vec<f32> {
        (0..(secs * 60.0) as usize).map(|_| self.frame(id, vec![])).collect()
    }

    fn wheel(&mut self, id: u32, y: f32) -> f32 {
        let at = Event::PointerMoved(pos2(600.0, 700.0));
        self.frame(id, vec![at, Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, y), phase: TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE }])
    }
}

fn mid(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

#[test]
#[ignore = "pede uma cópia da pasta de dados"]
fn ficha_tem_o_mesmo_tamanho_montando_so_o_que_aparece() {
    let (mut all, mut few) = (Palco::new(true), Palco::new(false));
    let ids: Vec<u32> = all.store.library.as_ref().unwrap().resonators.iter().map(|r| r.id).collect();
    for id in ids {
        all.run(id, 0.6);
        few.run(id, 0.6);
        let (a, b) = (&all.page, &few.page);
        assert!((a.max_scroll - b.max_scroll).abs() < 1.0, "{id}: {} contra {}", a.max_scroll, b.max_scroll);
        for (x, y) in a.tops.iter().zip(&b.tops) {
            assert!((x.1 - y.1).abs() < 1.0, "{id}: {x:?} contra {y:?}");
        }
    }
}

#[test]
#[ignore = "pede uma cópia da pasta de dados"]
fn ficha_o_pulo_chega_na_secao_e_deixa_a_barra_a_vista() {
    // Também a 4 quadros por segundo, quando o último passo do pulo ainda é grande.
    for fps in [60.0, 4.0] {
        let mut p = Palco::new(false);
        p.fps = fps;
        let id = p.store.library.as_ref().unwrap().resonators[0].id;
        for _ in 0..40 {
            p.frame(id, vec![]);
        }
        for s in [Sec::Skills, Sec::Profile, Sec::Stats] {
            p.page.jump(s, p.now);
            for _ in 0..40 {
                p.frame(id, vec![]);
            }
            let top = p.page.tops.iter().find(|(t, _)| *t == s).unwrap().1;
            let want = (top - p.page.header()).min(p.page.max_scroll);
            assert!((p.page.scroll_y - want).abs() < 1.0, "{fps} qps, {s:?}: parou em {} e a seção está em {want}", p.page.scroll_y);
            assert!(!p.page.nav_hidden, "{fps} qps, {s:?}: a barra de seções sumiu");
        }
    }
}

/// O "Fala de…" do Arquivo abre a ficha já no texto, que fica na última seção.
#[test]
#[ignore = "pede uma cópia da pasta de dados"]
fn ficha_abre_no_texto_pedido_pelo_arquivo() {
    let ends = [true, false].map(|whole| {
        let mut p = Palco::new(whole);
        let id = p.store.library.as_ref().unwrap().resonators[0].id;
        let line = p.store.detail(id).unwrap().voice_lines[3].title.clone();
        p.page.open_text(crate::archive::Source::Line, line);
        p.run(id, 2.0);
        assert!(p.page.want_text.is_none(), "o texto não foi aberto");
        let story = p.page.tops.iter().find(|(s, _)| *s == Sec::Profile).unwrap().1;
        assert!(p.page.scroll_y > story - 400.0, "parou em {}, longe da história ({story})", p.page.scroll_y);
        p.page.scroll_y
    });
    assert!((ends[0] - ends[1]).abs() < 1.0, "montando só o que aparece, parou em outro lugar: {ends:?}");
}

#[test]
#[ignore = "mede tempo: rode sozinho"]
fn ficha_custa_menos_por_quadro() {
    for (name, whole) in [("inteira", true), ("só o que aparece", false)] {
        let mut p = Palco::new(whole);
        let ids: Vec<u32> = p.store.library.as_ref().unwrap().resonators.iter().map(|r| r.id).collect();
        // A primeira ficha da sessão paga as fontes: fica de fora.
        p.run(ids[0], 1.0);
        let (mut open, mut rest, mut roll) = (vec![], vec![], vec![]);
        for &id in ids.iter().skip(1).step_by(6) {
            open.push(p.frame(id, vec![]));
            p.run(id, 1.5);
            rest.push(mid(p.run(id, 1.0)));
            roll.push(mid((0..90).map(|_| p.wheel(id, -90.0)).collect()));
        }
        println!("{name}: abrir {:.2} ms · parada {:.2} ms · rolando {:.2} ms ({} fichas)", mid(open), mid(rest), mid(roll), ids.len().div_ceil(6));
    }
}
