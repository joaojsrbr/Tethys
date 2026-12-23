//! O Céu de verdade, sem janela: quadros inteiros com a biblioteca real e um mouse simulado.
//!
//! Os testes daqui pegam o que os de física não veem (um gesto que não chega a quem devia). Pedem
//! uma **cópia** da pasta de dados, porque o Céu grava preferências nela:
//!
//! ```text
//! TETHYS_PALCO=target/scratch/palco cargo test -p tethys-app palco -- --ignored
//! ```

use super::*;
use egui::{Event, Key, Modifiers, PointerButton, RawInput};

struct Palco {
    ctx: egui::Context,
    store: Store,
    st: SkyState,
    size: Vec2,
    now: f64,
    mods: Modifiers,
    ptr: Pos2,
    queue: Vec<Event>,
    favorites: std::collections::BTreeSet<u32>,
    farm: crate::views::farm::Plans,
    actions: Vec<Action>,
    entered: f64,
    came_from: Option<u32>,
}

impl Palco {
    fn new(w: f32, h: f32) -> Self {
        let dir = std::env::var_os("TETHYS_PALCO").map(std::path::PathBuf::from).expect("TETHYS_PALCO = cópia da pasta de dados");
        // Preferências novas a cada teste: a conta é só deste palco.
        let own = std::env::temp_dir().join(format!("tethys-palco-{:?}", std::thread::current().id()).replace(['(', ')'], ""));
        let _ = std::fs::remove_dir_all(&own);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::copy(dir.join("tethys.db"), own.join("tethys.db")).unwrap();
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let store = Store::load(own);
        assert!(store.library.is_some(), "sem biblioteca: {:?}", store.error);
        let mut p = Self { ctx, store, st: SkyState::default(), size: vec2(w, h), now: 1.0, mods: Modifiers::NONE, ptr: pos2(-1.0, -1.0), queue: vec![], favorites: Default::default(), farm: Default::default(), actions: vec![], entered: 1.0, came_from: None };
        p.st.layers = std::array::from_fn(|k| matches!(Layer::ALL[k], Layer::Constellations | Layer::BlackHole));
        p.run(3.0);
        p
    }

    fn frame(&mut self) {
        self.now += 1.0 / 60.0;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.now), predicted_dt: 1.0 / 60.0, events: std::mem::take(&mut self.queue), focused: true, ..Default::default() };
        let sync = crate::sync_ctl::SyncStatus::default();
        let ctx = self.ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            let mut cx = Ctx { store: &self.store, favorites: &self.favorites, recent: &[], sync: &sync, actions: &mut self.actions, farm: &mut self.farm, entered: self.entered, came_from: self.came_from };
            show(ui, &mut cx, &mut self.st);
        });
        out.textures_delta.clear();
    }

    fn run(&mut self, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            self.frame();
        }
    }

    /// Segura (ou solta) as teclas de comando.
    fn hold(&mut self, m: Modifiers) {
        self.mods = m;
        self.queue.push(Event::ModifiersChanged(m));
        self.frame();
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.queue.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: self.mods });
            self.frame();
        }
    }

    fn mouse(&mut self, q: Pos2) {
        self.ptr = q;
        self.queue.push(Event::PointerMoved(q));
        self.frame();
    }

    fn button(&mut self, button: PointerButton, pressed: bool) {
        self.queue.push(Event::PointerButton { pos: self.ptr, button, pressed, modifiers: self.mods });
        self.frame();
    }

    fn slide(&mut self, to: Pos2) {
        let from = self.ptr;
        for k in 1..=16 {
            self.mouse(from.lerp(to, k as f32 / 16.0));
        }
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        // Passa um tempo com o mouse em cima (a lente abre) e segura antes de mover, como a mão faz.
        self.mouse(from);
        self.run(0.5);
        self.button(PointerButton::Primary, true);
        self.run(0.1);
        self.slide(to);
        self.run(0.3);
        self.button(PointerButton::Primary, false);
    }

    /// O mesmo gesto num quadro só: mão rápida, ou o app engasgado bem na hora de pegar.
    fn flick(&mut self, from: Pos2, to: Pos2) {
        self.mouse(from);
        self.run(0.5);
        self.button(PointerButton::Primary, true);
        self.mouse(to);
        self.run(0.3);
        self.button(PointerButton::Primary, false);
    }

    fn at(&self, id: u32) -> Pos2 {
        handoff::star_at(&self.ctx, id).expect("estrela à vista")
    }

    /// Centro do buraco negro das constelações.
    fn hole(&self) -> Pos2 {
        let plot = self.plot();
        plot.center() + self.st.pan
    }

    /// O quadro das estrelas, tirado de duas delas (posição guardada × posição na tela).
    fn plot(&self) -> Rect {
        let ids: Vec<u32> = self.store.library.as_ref().unwrap().resonators.iter().map(|r| r.id).collect();
        let seen: Vec<(Pos2, Pos2)> = ids.iter().filter_map(|id| Some((*self.st.last_u.get(id)?, handoff::star_at(&self.ctx, *id)?))).collect();
        let (z, pan) = (self.st.zoom, self.st.pan);
        let far = |f: fn(&Pos2) -> f32| {
            let a = seen.iter().min_by(|a, b| f(&a.0).total_cmp(&f(&b.0))).unwrap();
            let b = seen.iter().max_by(|a, b| f(&a.0).total_cmp(&f(&b.0))).unwrap();
            let size = (f(&b.1) - f(&a.1)) / (f(&b.0) - f(&a.0)) / z;
            (size, f(&a.1) - (f(&a.0) - 0.5) * size * z)
        };
        let ((w, cx), (h, cy)) = (far(|q| q.x), far(|q| q.y));
        Rect::from_center_size(pos2(cx, cy) - pan, vec2(w, h))
    }

    /// Um membro da constelação `g` e o nome dela.
    fn member(&self, g: usize) -> (u32, String) {
        let gr = self.st.graph.as_ref().unwrap();
        (gr.groups[g].0, gr.groups[g].2.clone())
    }
}

impl Drop for Palco {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.store.data_dir);
    }
}

#[test]
#[ignore]
fn palco_arrastar_leva_a_constelacao_e_ctrl_leva_uma() {
    let mut p = Palco::new(1440.0, 900.0);
    let n = p.st.graph.as_ref().unwrap().groups.len();
    let (id, name) = p.member(n - 1);
    let pan = p.st.pan;
    let (from, hole) = (p.at(id), p.hole());
    p.drag(from, hole);
    assert_eq!(p.st.eaten, std::slice::from_ref(&name), "a constelação entra inteira (o céu andou {:?})", p.st.pan - pan);
    p.run(2.0);
    let (id, _) = p.member(n - 2);
    let from = p.at(id);
    p.hold(Modifiers::COMMAND | Modifiers::CTRL);
    p.drag(from, hole);
    p.hold(Modifiers::NONE);
    assert_eq!(p.st.swallowed, [id], "com Ctrl, vai só a estrela");
    assert_eq!(p.st.eaten, [name]);
    p.key(Key::Escape);
    p.run(1.0);
}

#[test]
#[ignore]
fn palco_gesto_rapido_pega_a_estrela_e_nao_o_ceu() {
    let mut p = Palco::new(1440.0, 900.0);
    let n = p.st.graph.as_ref().unwrap().groups.len();
    let pan = p.st.pan;
    let hole = p.hole();
    let (id, name) = p.member(n - 1);
    p.flick(p.at(id), hole);
    assert_eq!(p.st.eaten, [name], "a constelação entra inteira");
    p.run(2.0);
    let (id, _) = p.member(n - 2);
    let from = p.at(id);
    p.hold(Modifiers::COMMAND | Modifiers::CTRL);
    p.flick(from, hole);
    p.hold(Modifiers::NONE);
    assert_eq!(p.st.swallowed, [id], "com Ctrl, só a estrela");
    p.run(2.0);
    assert!((p.st.pan - pan).length() < 1.0, "o céu não anda junto: {:?}", p.st.pan - pan);
    // Fora das constelações, uma estrela de cada vez.
    p.st.switch_mode(Mode::Elements, p.now);
    p.run(3.0);
    let (id, _) = p.member(n - 3);
    p.flick(p.at(id), p.hole());
    assert!(p.st.swallowed.contains(&id), "em Elementos, a estrela entra");
    // Puxar o vazio continua andando com o céu, desde o primeiro quadro.
    p.run(2.0);
    let (pan, void) = (p.st.pan, p.plot().left_top() + vec2(4.0, 4.0));
    p.flick(void, void + vec2(90.0, 40.0));
    assert!((p.st.pan - pan - vec2(90.0, 40.0)).length() < 12.0, "o céu anda com a mão: {:?}", p.st.pan - pan);
}
