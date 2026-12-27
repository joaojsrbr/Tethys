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
    /// Por último: a pasta só pode sair depois que a biblioteca fecha os arquivos dela.
    _own: Own,
}

/// A pasta de dados deste palco, apagada no fim do teste.
struct Own(std::path::PathBuf);

impl Drop for Own {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Palco {
    fn new(w: f32, h: f32) -> Self {
        let dir = std::env::var_os("TETHYS_PALCO").map(std::path::PathBuf::from).expect("TETHYS_PALCO = cópia da pasta de dados");
        // Preferências novas a cada teste: a conta é só deste palco.
        let own = std::env::temp_dir().join(format!("tethys-palco-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        let _ = std::fs::remove_dir_all(&own);
        std::fs::create_dir_all(&own).unwrap();
        std::fs::copy(dir.join("tethys.db"), own.join("tethys.db")).unwrap();
        // A agenda já no lugar: baixada no meio do teste, ela refazia o céu no meio de um gesto.
        std::fs::copy(dir.join("banners.json"), own.join("banners.json")).expect("a cópia da pasta de dados leva a agenda junto");
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let store = Store::load(own.clone());
        assert!(store.library.is_some(), "sem biblioteca: {:?}", store.error);
        let mut p = Self { ctx, store, st: SkyState::default(), size: vec2(w, h), now: 1.0, mods: Modifiers::NONE, ptr: pos2(-1.0, -1.0), queue: vec![], favorites: Default::default(), farm: Default::default(), actions: vec![], entered: 1.0, came_from: None, _own: Own(own) };
        p.st.lens = Lens::None;
        p.run(3.0);
        // O primeiro gesto dispensa o protagonista, e o mapa toma de volta o lugar dele.
        assert!(p.st.cast.lead().is_some(), "o Céu abre com alguém em cena");
        p.key(Key::Escape);
        p.run(2.0);
        assert!(p.st.cast.id().is_none());
        p
    }

    fn frame(&mut self) {
        self.now += 1.0 / 60.0;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.now), predicted_dt: 1.0 / 60.0, events: std::mem::take(&mut self.queue), focused: true, ..Default::default() };
        let sync = crate::sync_ctl::SyncStatus::default();
        let ctx = self.ctx.clone();
        let mut out = ctx.run_ui(input, |ui| {
            let mut cx = Ctx { store: &self.store, favorites: &self.favorites, recent: &[], sync: &sync, sync_sources: tethys_sync::SourceSet::default(), actions: &mut self.actions, farm: &mut self.farm, entered: self.entered, came_from: self.came_from };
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

    fn click(&mut self, q: Pos2, times: usize) {
        self.mouse(q);
        for _ in 0..times {
            self.button(PointerButton::Primary, true);
            self.button(PointerButton::Primary, false);
        }
    }

    /// Um dedo: chega e aperta no mesmo quadro, e some ao soltar.
    fn tap(&mut self, q: Pos2) {
        self.ptr = q;
        self.queue.push(Event::PointerMoved(q));
        self.button(PointerButton::Primary, true);
        self.run(0.08);
        self.button(PointerButton::Primary, false);
        self.queue.push(Event::PointerGone);
        self.frame();
    }

    fn wheel(&mut self, lines: f32) {
        self.queue.push(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, lines), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: self.mods });
        self.frame();
    }

    /// Entra na Galáxia pela tecla O e espera ela assentar.
    fn galaxy(&mut self) {
        self.key(Key::O);
        self.run(9.0);
        assert_eq!(self.st.fib.stage, fib::Stage::On);
    }

    fn still(&mut self, on: bool) {
        self.ctx.data_mut(|d| d.insert_temp(egui::Id::unique(theme::REDUCE_MOTION), on));
        self.frame();
    }

    /// Onde cada estrela está na tela agora.
    fn all(&self) -> Vec<(u32, Pos2)> {
        let lib = self.store.library.as_ref().unwrap();
        lib.resonators.iter().filter_map(|r| Some((r.id, handoff::star_at(&self.ctx, r.id)?))).collect()
    }

    /// Onde está o buraco negro da Galáxia.
    fn core(&self) -> Pos2 {
        self.st.fib.view().at(Vec2::ZERO, 0.0).0
    }

    /// Uma estrela da Galáxia que o mouse alcança (nada por cima dela), a partir da `rank` em peso.
    fn on_arm(&self, rank: usize) -> u32 {
        let f = &self.st.fib;
        let v = f.view();
        let at = |i: usize| v.at(f.orbs[i].p, 0.0).0;
        let gap = if f.small { 18.0 } else { 40.0 };
        let free = |i: &usize| (0..f.orbs.len()).all(|j| j == *i || !f.orbs[j].live() || at(j).distance(at(*i)) > gap) && !self.st.blocked.iter().any(|b| b.expand(30.0).contains(at(*i)));
        let i = (rank..f.orbs.len()).filter(|i| f.orbs[*i].live()).find(free).expect("estrela livre no braço");
        f.orbs[i].m.id
    }

    /// Um membro da constelação `g` e o nome dela.
    fn member(&self, g: usize) -> (u32, String) {
        let gr = self.st.graph.as_ref().unwrap();
        (gr.groups[g].0, gr.groups[g].2.clone())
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
    // Puxar o vazio continua andando com o céu, desde o primeiro quadro.
    let (pan, void) = (p.st.pan, p.plot().left_top() + vec2(4.0, 4.0));
    p.flick(void, void + vec2(90.0, 40.0));
    assert!((p.st.pan - pan - vec2(90.0, 40.0)).length() < 12.0, "o céu anda com a mão: {:?}", p.st.pan - pan);
}

/// Em Elementos a mão leva uma estrela de cada vez até o buraco negro, e a constelação que entrou no Céu
/// não apaga ninguém ali.
#[test]
#[ignore]
fn palco_em_elementos_vai_uma_estrela_de_cada_vez_e_nada_vaza() {
    let mut p = Palco::new(1440.0, 900.0);
    let n = p.st.graph.as_ref().unwrap().groups.len();
    let (id, group) = p.member(n - 1);
    p.drag(p.at(id), p.hole());
    p.run(1.5);
    p.key(Key::Num3);
    p.run(3.0);
    assert!(p.st.mode == Mode::Elements && p.st.chrono.is_none());
    let crew = p.st.graph.as_ref().unwrap().groups[n - 1].1.clone();
    let seen = |p: &Palco, ids: &[u32]| ids.iter().filter(|id| p.hole().distance(p.at(**id)) > 90.0).count();
    assert_eq!(seen(&p, &crew), crew.len(), "a constelação engolida no Céu está inteira aqui");
    let pan = p.st.pan;
    p.drag(p.at(id), p.hole());
    p.run(2.0);
    assert_eq!((p.st.swallowed.clone(), p.st.eaten.clone()), (vec![id], vec![group.clone()]), "só a estrela entra");
    assert_eq!(p.st.pan, pan, "o céu não anda junto");
    // Duplo clique no buraco a devolve; a constelação continua lá dentro, no Céu.
    p.mouse(p.hole());
    p.run(0.3);
    p.click(p.hole(), 2);
    p.run(3.0);
    assert_eq!((p.st.eaten.clone(), p.st.swallowed.len()), (vec![group], 0));
    assert_eq!(seen(&p, &crew), crew.len(), "a estrela voltou");
}

/// Na Linha do tempo cada um fica na faixa do elemento dele, da esquerda para a direita na ordem da
/// fonte. A roda aproxima, a mão não leva ninguém, e a régua só abre se você pedir.
#[test]
#[ignore]
fn palco_a_linha_do_tempo_e_uma_faixa_por_elemento_na_ordem_da_fonte() {
    for (w, h) in [(1440.0, 900.0), (390.0, 844.0)] {
        let mut p = Palco::new(w, h);
        p.key(Key::Num2);
        p.run(4.0);
        assert!(p.st.chrono.is_none(), "{w}: a régua não abre sozinha");
        let lib = p.store.library.clone().unwrap();
        let mut order: Vec<_> = lib.resonators.iter().collect();
        order.sort_by_key(|r| r.source_order);
        let u = |id: u32| p.st.last_u[&id];
        assert!(order.windows(2).all(|x| u(x[0].id).x < u(x[1].id).x), "{w}: na ordem da fonte");
        for (k, e) in lib.elements.iter().enumerate() {
            let lane = (k as f32 + 0.5) / lib.elements.len() as f32;
            assert!(order.iter().filter(|r| r.element_id == e.id).all(|r| (u(r.id).y - lane).abs() < 0.5 / lib.elements.len() as f32), "{w}: na faixa de {}", e.key);
        }
        let mid = order[order.len() / 2].id;
        let (from, zoom) = (p.at(mid), p.st.zoom_t);
        p.drag(from, from + vec2(60.0, 40.0));
        p.run(1.0);
        assert!(p.st.eaten.is_empty() && p.st.swallowed.is_empty() && p.st.grav.hold.is_none());
        p.mouse(p.plot().center());
        p.wheel(3.0);
        p.run(1.0);
        assert!(p.st.zoom_t > zoom, "{w}: a roda aproxima");
        // O Big Bang apaga todos e os acende na ordem.
        p.st.feats.bang = Some(p.now);
        p.run(1.0);
        assert!(p.st.feats.bang.is_some());
        p.run(20.0);
        assert!(p.st.feats.bang.is_none(), "{w}: acaba sozinho");
    }
}

/// Convocações sem histórico importado: ninguém sobe, todos ficam no chão e o botão leva a importar.
#[test]
#[ignore]
fn palco_convocacoes_sem_historico_dizem_o_que_fazer() {
    for (w, h) in [(1440.0, 900.0), (390.0, 844.0)] {
        let mut p = Palco::new(w, h);
        p.key(Key::Num4);
        p.run(3.0);
        let all = p.all();
        let screen = Rect::from_min_size(Pos2::ZERO, p.size);
        assert_eq!(all.len(), p.store.library.as_ref().unwrap().resonators.len());
        assert!(all.iter().all(|(_, q)| screen.contains(*q) && q.y > h * 0.5), "{w}: todos no chão");
        for (i, (a, x)) in all.iter().enumerate() {
            for (b, y) in &all[i + 1..] {
                assert!(x.distance(*y) > 12.0, "{w}: {a} e {b} no mesmo lugar");
            }
        }
        let (id, q) = all[0];
        p.click(q, 1);
        p.run(1.0);
        assert_eq!(p.st.sel, Some(id));
        p.drag(p.at(id), p.plot().center());
        p.run(1.0);
        assert!(p.st.eaten.is_empty() && p.st.swallowed.is_empty(), "aqui ninguém atrai ninguém");
    }
}

/// Parado, o céu descansa sozinho em qualquer arranjo: cada pessoa aparece inteira no quadro, uma de cada
/// vez, e o primeiro gesto devolve a câmera e a data de antes.
#[test]
#[ignore]
fn palco_parado_o_ceu_descansa_e_volta_como_estava() {
    descansa(&[(1440.0, 900.0), (390.0, 844.0)], &[Key::Num1, Key::O]);
}

#[test]
#[ignore]
fn palco_parado_no_tempo_ele_descansa_e_a_data_volta() {
    descansa(&[(1440.0, 900.0), (390.0, 844.0)], &[Key::Num2]);
}

#[test]
#[ignore]
fn palco_parado_em_elementos_e_convocacoes_ele_descansa() {
    descansa(&[(1440.0, 900.0), (390.0, 844.0)], &[Key::Num3, Key::Num4]);
}

/// Parado, o céu conta uma notícia de alguém à vista, e clicar nela abre o aro dessa pessoa. Mexendo o
/// mouse, nada cai; e ninguém é contado duas vezes.
#[test]
#[ignore]
fn palco_ceu_vivo_conta_cada_noticia_uma_vez() {
    for (w, h) in [(1440.0, 900.0), (390.0, 844.0)] {
        let mut p = Palco::new(w, h);
        let view = Rect::from_min_size(Pos2::ZERO, p.size);
        for k in 0..40 {
            p.mouse(pos2(8.0 + (k % 2) as f32 * 3.0, h / 2.0));
            p.run(0.3);
            assert_eq!(p.st.news.told_now(), None, "{w}: com o mouse andando, o céu escuta");
        }
        let mut told = vec![];
        for _ in 0..3 {
            let mut left = 40;
            while p.st.news.told_now().is_none() && left > 0 {
                p.run(0.5);
                left -= 1;
            }
            let (id, at) = p.st.news.told_now().unwrap_or_else(|| panic!("{w}: uma notícia depois de {told:?}"));
            assert!(view.contains_rect(at), "{w}: a notícia de {id} cabe no quadro ({at:?})");
            assert!(!told.contains(&id), "{w}: {id} outra vez");
            assert_eq!(p.st.sel, None);
            told.push(id);
            p.tap(at.center());
            p.run(0.3);
            assert_eq!((p.st.sel, p.st.news.told_now()), (Some(id), None), "{w}: o clique abre o aro, e a notícia sai");
            p.run(1.0);
            p.key(Key::Escape);
            p.run(1.5);
            assert_eq!(p.st.sel, None);
        }
    }
}

fn descansa(sizes: &[(f32, f32)], keys: &[Key]) {
    for &(w, h) in sizes {
        for &key in keys {
            let mut p = Palco::new(w, h);
            p.key(key);
            p.run(4.0);
            let tag = format!("{w} {key:?}");
            let (mode, zoom, pan) = (p.st.mode, p.st.zoom_t, p.st.pan_t);
            // Lendo os detalhes de alguém, ele não começa.
            p.st.details = true;
            p.st.idle_t = p.now - 300.0;
            p.run(0.2);
            assert!(p.st.rest.is_none(), "{tag}");
            p.st.details = false;
            p.st.idle_t = p.now - 119.5;
            p.run(0.2);
            assert!(p.st.rest.is_none(), "{tag}: ainda não");
            p.run(0.6);
            assert!(p.st.rest.is_some(), "{tag}: dois minutos parado");
            let mut seen = vec![];
            for _ in 0..5 {
                p.run(6.0);
                if key == Key::Num4 {
                    // Sem histórico, ninguém subiu: só o céu, sem controles.
                    assert_eq!(p.st.cast.id(), None);
                    p.run(5.0);
                    continue;
                }
                let id = p.st.cast.id().unwrap_or_else(|| panic!("{tag}: alguém em cena depois de {seen:?}"));
                assert_eq!(p.st.cast.lead(), Some(id));
                let port = p.st.cast.ports().find(|x| x.id == id).unwrap();
                let view = Rect::from_min_size(Pos2::ZERO, p.size);
                assert!(view.contains_rect(Rect::from_center_size(p.at(id), Vec2::splat(port.r * 2.0))), "{tag}: o aro de {id} cabe no quadro ({:?}, raio {})", p.at(id), port.r);
                assert!(!seen.contains(&id), "{tag}: cada um uma vez");
                seen.push(id);
                p.run(5.0);
            }
            assert!(p.st.rest.is_some());
            // Uma tremida não acorda; uma tecla acorda, e não vira atalho. No celular, o toque que acorda
            // cai numa estrela e não a escolhe; a rolagem que acorda não vira zoom.
            if key == Key::Num2 {
                p.key(Key::Num3);
            } else if w < 700.0 && key != Key::Num4 {
                let lead = p.st.cast.lead();
                let ids: Vec<u32> = p.store.library.as_ref().unwrap().resonators.iter().map(|r| r.id).collect();
                let view = Rect::from_min_size(Pos2::ZERO, p.size).shrink(40.0);
                let q = ids.iter().filter(|id| Some(**id) != lead).filter_map(|id| handoff::star_at(&p.ctx, *id)).find(|q| view.contains(*q) && p.st.cast.over(*q).is_none()).expect("uma estrela fora do aro");
                p.tap(q);
            } else if key == Key::Num3 {
                p.mouse(pos2(200.0, 300.0));
                p.wheel(6.0);
            } else {
                p.mouse(pos2(200.0, 300.0));
                p.mouse(pos2(204.0, 300.0));
                p.run(0.2);
                p.slide(pos2(300.0, 380.0));
            }
            assert!(p.st.rest.is_none(), "{tag}: acordou");
            p.run(3.0);
            assert_eq!(p.st.mode, mode, "{tag}");
            assert!(p.st.past().is_none(), "{tag}: a data de antes");
            assert!((p.st.zoom_t - zoom).abs() < 1e-3 && (p.st.pan_t - pan).length() < 1.0, "{tag}: a câmera de antes: {} {:?}, era {zoom} {pan:?}", p.st.zoom_t, p.st.pan_t);
            assert!((p.st.zoom - zoom).abs() < 0.02, "{tag}");
            assert_eq!((p.st.sel, p.st.cast.lead()), (None, None), "{tag}: ninguém fica em cena sem pedir");
            // Tocar em quem está no aro acorda o céu e fica com essa pessoa.
            if key == Key::Num1 {
                p.key(Key::C);
                p.run(6.0);
                let id = p.st.cast.lead().expect("alguém no aro");
                p.tap(p.at(id));
                p.run(1.0);
                assert_eq!((p.st.rest.is_none(), p.st.sel), (true, Some(id)), "{tag}");
            }
        }
    }
}

/// Ir e voltar entre os arranjos no meio do voo, com "Reduzir movimento" ou não: ninguém se perde.
#[test]
#[ignore]
fn palco_trocar_de_arranjo_no_meio_do_voo() {
    let mut p = Palco::new(1440.0, 900.0);
    let before = p.all();
    for still in [false, true] {
        p.still(still);
        for wait in [0.02, 0.3, 0.9] {
            for key in [Key::Num2, Key::Num4, Key::Num3, Key::Num1, Key::Num4, Key::Num2, Key::Num1] {
                p.key(key);
                p.run(wait);
                assert!(p.all().iter().all(|(_, q)| q.is_finite()));
            }
        }
        p.run(3.0);
        let after: HashMap<u32, Pos2> = p.all().into_iter().collect();
        let far = before.iter().map(|(id, q)| after.get(id).map_or(f32::INFINITY, |a| a.distance(*q))).fold(0.0, f32::max);
        assert!(far < 60.0, "o Céu é o mesmo na volta: {far}");
    }
}

#[test]
#[ignore]
fn palco_galaxia_responde_a_mao_e_devolve_o_ceu_igual() {
    let mut p = Palco::new(1440.0, 900.0);
    let (cam, before) = ((p.st.zoom, p.st.pan), p.all());
    p.galaxy();
    assert!(p.st.fib.orbs.iter().all(|o| o.live()), "todas nos braços");

    // Clique: a estrela escolhida, e ninguém muda de lugar. Esc desfaz.
    let id = p.on_arm(18);
    let seats: Vec<_> = p.st.fib.orbs.iter().map(|o| o.seat).collect();
    p.click(p.at(id), 1);
    p.run(2.0);
    assert_eq!(p.st.sel, Some(id));
    assert_eq!(p.st.fib.focus, p.st.fib.index(id));
    assert!(p.st.fib.orbs.iter().zip(&seats).all(|(o, s)| o.seat == *s), "a galáxia é um mapa: escolher não embaralha");
    p.key(Key::Escape);
    p.run(2.0);
    assert_eq!((p.st.sel, p.st.fib.focus), (None, None));

    // As camadas mandam no giro e no centro.
    p.mouse(pos2(-1.0, -1.0));
    p.run(2.0);
    let turn = |p: &mut Palco| {
        let a = p.st.fib.turned();
        p.run(2.0);
        p.st.fib.turned() - a
    };
    let one = turn(&mut p);
    p.st.orbit_speed = 2;
    p.run(3.0);
    assert!(one > 0.0 && (turn(&mut p) / one - 4.0).abs() < 0.2, "a 4×");
    p.st.orbit_speed = 0;
    layers::set(&mut p.st, Layer::Orbits, false);
    p.run(3.0);
    assert!(turn(&mut p) < 1e-3, "parada");
    layers::set(&mut p.st, Layer::Orbits, true);
    layers::set(&mut p.st, Layer::BlackHole, false);
    let id = p.on_arm(31);
    p.drag(p.at(id), p.core());
    p.run(3.0);
    assert!(p.st.swallowed.is_empty(), "sem buraco negro, ninguém entra");
    layers::set(&mut p.st, Layer::BlackHole, true);
    p.run(2.0);

    // Arremesso para o vazio: volta ao lugar, ninguém entra no buraco negro.
    let id = p.on_arm(31);
    let from = p.at(id);
    let out = from + (from - p.core()).normalized() * 60.0;
    p.flick(from, out);
    p.run(6.0);
    let i = p.st.fib.index(id).unwrap();
    assert!(p.st.fib.settled(i) > 0.9 && p.st.swallowed.is_empty(), "volta ao braço");

    // Até o buraco negro: ela entra, sozinha. O clique no ponto dela no disco devolve.
    let id = p.on_arm(31);
    let i = p.st.fib.index(id).unwrap();
    p.drag(p.at(id), p.core());
    p.run(2.0);
    assert_eq!(p.st.swallowed, [id]);
    assert!(p.st.eaten.is_empty() && p.st.fib.orbs[i].eaten);
    // O ponto gira rápido: o mouse chega nele no quadro do clique.
    let dot = |p: &Palco| p.st.fib.view().at(p.st.fib.orbs[i].p, 0.0).0;
    p.mouse(dot(&p));
    p.click(dot(&p), 1);
    p.run(3.0);
    assert!(p.st.swallowed.is_empty() && p.st.fib.orbs[i].live(), "o disco devolve");

    // Segurar o buraco negro puxa a galáxia e, ao soltar, não abre nada.
    p.mouse(p.core());
    p.run(0.3);
    p.button(PointerButton::Primary, true);
    p.run(1.5);
    assert!(p.st.fib.pull > 0.8, "puxou {}", p.st.fib.pull);
    p.button(PointerButton::Primary, false);
    p.run(3.0);
    assert!(p.st.fib.pull < 0.1 && p.st.game.is_none() && p.st.hole_click.is_none());

    // De volta: a câmera e cada estrela onde estavam.
    p.mouse(pos2(-1.0, -1.0));
    p.key(Key::O);
    p.run(6.0);
    assert!(!p.st.fib.showing() && !p.st.in_galaxy());
    assert_eq!((p.st.zoom, p.st.pan), cam);
    let after: HashMap<u32, Pos2> = p.all().into_iter().collect();
    // As constelações giram devagar enquanto se está fora: as da borda andam mais.
    let far = before.iter().map(|(id, q)| after.get(id).map_or(f32::INFINITY, |a| a.distance(*q))).fold(0.0, f32::max);
    assert!(far < 40.0, "uma estrela voltou {far} pontos longe");
}

#[test]
#[ignore]
fn palco_galaxia_mergulho_e_constelacao_engolida() {
    let mut p = Palco::new(1440.0, 900.0);
    // A constelação que está no buraco negro das constelações está no disco daqui também.
    let n = p.st.graph.as_ref().unwrap().groups.len();
    let (id, name) = p.member(n - 1);
    let members = p.st.graph.as_ref().unwrap().groups[n - 1].1.clone();
    p.drag(p.at(id), p.hole());
    p.run(1.0);
    assert_eq!(p.st.eaten, std::slice::from_ref(&name));
    p.galaxy();
    let in_hole: Vec<u32> = p.st.fib.orbs.iter().filter(|o| o.eaten).map(|o| o.m.id).collect();
    assert!(in_hole.len() == members.len() && members.iter().all(|m| in_hole.contains(m)));
    // Duplo clique devolve todas, e não abre os minijogos.
    p.mouse(p.core());
    p.run(0.3);
    p.click(p.core(), 2);
    p.run(3.0);
    assert!(p.st.eaten.is_empty() && p.st.swallowed.is_empty() && p.st.game.is_none(), "{:?} {:?}", p.st.eaten, p.st.swallowed);
    // Um clique só abre os minijogos.
    p.click(p.core(), 1);
    p.run(1.0);
    assert!(p.st.game.is_some());
    p.key(Key::Escape);
    p.run(1.5);
    assert!(p.st.game.is_none());
    // Rolar em cima dele atravessa até as constelações, e o resto da rolagem não mexe no zoom delas.
    let zoom = p.st.zoom_t;
    p.mouse(p.core());
    for _ in 0..40 {
        p.wheel(2.0);
        p.run(0.05);
    }
    p.run(4.0);
    assert!(!p.st.in_galaxy() && !p.st.fib.showing(), "do outro lado, as constelações");
    assert_eq!(p.st.zoom_t, zoom);
    // Depois de uma pausa, a roda é do céu de novo.
    p.wheel(2.0);
    p.run(0.5);
    assert!(p.st.zoom_t > zoom);
}

#[test]
#[ignore]
fn palco_galaxia_troca_de_arranjo_a_qualquer_hora() {
    for (w, h) in [(1440.0, 900.0), (390.0, 844.0)] {
        let mut p = Palco::new(w, h);
        for wait in [0.05, 0.5, 1.4, 3.0, 5.0] {
            for key in [Key::Num2, Key::Num3, Key::Num4, Key::O] {
                p.key(Key::Num1);
                if !p.st.in_galaxy() {
                    p.key(Key::O);
                }
                p.run(wait);
                p.key(key);
                p.run(wait);
            }
        }
        p.key(Key::Num1);
        p.st.galaxy = true;
        p.run(6.0);
        assert_eq!(p.st.fib.stage, fib::Stage::On);
        // Uma estrela pedida pela busca, e o filtro que a tira de cena.
        let id = p.on_arm(10);
        p.st.fly = Some(id);
        p.run(2.0);
        assert_eq!(p.st.fib.focus, p.st.fib.index(id));
        let el = p.store.library.as_ref().unwrap().resonator(id).unwrap().element_id;
        p.st.hidden = vec![el];
        p.run(1.0);
        assert!(p.st.fib.focus.is_none() && p.st.fib.orbs[p.st.fib.index(id).unwrap()].off);
        p.st.hidden.clear();
        p.run(3.0);
        assert!(p.st.fib.orbs.iter().all(|o| o.live()));
    }
}

#[test]
#[ignore]
fn palco_galaxia_com_reduzir_movimento_fica_parada() {
    let mut p = Palco::new(1440.0, 900.0);
    p.still(true);
    p.key(Key::O);
    p.run(0.2);
    assert_eq!(p.st.fib.stage, fib::Stage::On);
    let a = p.all();
    p.run(3.0);
    assert_eq!(a, p.all(), "nada se mexe sozinho");
    let id = p.on_arm(18);
    p.click(p.at(id), 1);
    // A galáxia dá lugar à figura de quem foi escolhido.
    p.run(1.0);
    assert_eq!(p.st.sel, Some(id));
    p.drag(p.at(id), p.core());
    p.run(0.2);
    assert_eq!(p.st.swallowed, [id], "arrastar também vale com tudo parado");
    p.key(Key::O);
    p.run(0.2);
    assert!(!p.st.fib.showing());
}

/// Quem está em cena: o clique abre o aro na própria estrela, sem que ela saia do lugar; a ficha abre
/// dele, e a volta o encontra aberto. Desligado no menu, ninguém sai de estrela nenhuma.
#[test]
#[ignore]
fn palco_a_figura_vai_a_ficha_e_volta() {
    let mut p = Palco::new(1440.0, 900.0);
    let id = p.member(0).0;
    let wide = p.plot().width();
    // Com o mouse em cima a estrela ainda assenta (nome e retrato crescem): vale onde ela parou.
    p.mouse(p.at(id));
    p.run(1.0);
    let q = p.at(id);
    p.click(q, 1);
    p.run(0.2);
    assert_eq!((p.st.sel, p.st.cast.id()), (Some(id), Some(id)));
    // Aqui não há imagens: o aro se abre do mesmo jeito, com o retrato do mapa dentro.
    p.run(2.0);
    assert!(p.at(id).distance(q) < 6.0, "a estrela não sai do lugar: {:?}", p.at(id) - q);
    let port = p.st.cast.ports().next().expect("o aro aberto");
    assert!(port.r > 40.0 && port.room > 0.99, "{port:?}");
    let near = p.all().iter().filter(|x| x.0 != id).map(|x| x.1.distance(q)).fold(f32::INFINITY, f32::min);
    assert!(near > port.r, "as vizinhas saem de cima do aro: {near} de {}", port.r);
    p.key(Key::Enter);
    let opened = |p: &Palco| p.actions.iter().filter(|a| matches!(a, Action::Go(View::Resonator(x)) if *x == id)).count();
    assert_eq!(opened(&p), 1, "Enter abre a ficha de quem está em cena");
    // A volta: o ícone vem do avatar da página e pousa na estrela, sem deixar aro aberto.
    p.run(0.1);
    crate::figure::seat(&p.ctx, id, crate::figure::disc(pos2(300.0, 200.0), 56.0));
    p.came_from = Some(id);
    p.entered = p.now;
    p.run(0.1);
    assert!(p.st.cast.landing() && p.st.sel.is_none() && p.st.cast.id().is_none());
    p.run(1.5);
    assert!(!p.st.cast.landing() && p.st.sel.is_none() && p.st.cast.ports().next().is_none(), "o ícone pousou, e a estrela descansa");
    p.click(p.at(id), 1);
    p.run(1.5);
    assert_eq!((p.st.sel, p.st.cast.id()), (Some(id), Some(id)));
    // Os detalhes abrem ao lado, e ela continua na estrela.
    p.key(Key::M);
    p.run(1.0);
    assert!(p.st.details && p.st.cast.id() == Some(id));
    p.key(Key::Escape);
    p.run(1.0);
    assert!(!p.st.details && p.st.cast.id() == Some(id));
    p.key(Key::Escape);
    p.run(0.15);
    let closing = p.st.cast.ports().next().map_or(0.0, |x| x.r);
    assert!(p.st.sel.is_none() && p.st.cast.id().is_none() && closing > 20.0, "o aro se fecha aos poucos: {closing}");
    p.run(2.0);
    assert!(p.st.cast.ports().next().is_none());
    assert!((p.plot().width() - wide).abs() < 4.0, "o mapa é o mesmo com e sem alguém em cena");
    p.st.cast.on = false;
    p.click(p.at(id), 1);
    p.run(1.0);
    assert!(p.st.sel == Some(id) && p.st.cast.id().is_none(), "desligada, fica só o retrato");
}

/// As três alturas, só com a roda: o céu, a constelação com a figura ao lado, a pessoa no meio do
/// sistema dela; e a volta até o céu de antes.
#[test]
#[ignore]
fn palco_a_roda_desce_as_tres_alturas_e_volta() {
    for (w, h) in [(1440.0, 900.0), (390.0, 844.0)] {
        for g in [0, 2, 6] {
            let mut p = Palco::new(w, h);
            let screen = Rect::from_min_size(Pos2::ZERO, p.size);
            let (cam, wide) = ((p.st.zoom, p.st.pan), p.plot());
            let guide = p.member(g).0;
            let crew = p.st.graph.as_ref().unwrap().groups[g].1.clone();
            // O mouse acende a constelação, e ninguém está ao lado ainda.
            p.mouse(p.at(guide));
            p.run(0.8);
            assert!(p.st.alt.lit(g) > 0.95 && p.st.alt.w == 0.0 && p.st.cast.id().is_none(), "{w} {g}: {}", p.st.alt.lit(g));
            // Rolando devagar, a figura se forma devagar: para no meio e ela fica no meio.
            let down = |p: &mut Palco, done: &dyn Fn(&Palco) -> bool| {
                for _ in 0..90 {
                    if done(p) {
                        return;
                    }
                    p.wheel(1.0);
                    p.run(0.12);
                }
                panic!("{w} {g}: a roda não chegou lá: zoom {} cena {} sistema {}", p.st.zoom_t, p.st.alt.w, p.st.sys.w);
            };
            down(&mut p, &|p| p.st.alt.w > 0.5);
            p.run(1.5);
            let k = p.st.alt.dust();
            assert!(k > 0.2 && k < 0.98, "{w} {g}: parou em {k}");
            // A estrela-guia, ou quem a câmera trouxe para baixo do mouse no caminho.
            assert!(p.st.cast.id().is_some_and(|id| crew.contains(&id)), "{w} {g}: {:?}, a guia é {guide}", p.st.cast.id());
            down(&mut p, &|p| p.st.alt.w > 0.99);
            p.run(2.0);
            assert_eq!((p.st.alt.g, p.st.sel), (Some(g), None));
            let at: Vec<Pos2> = crew.iter().map(|id| p.at(*id)).collect();
            assert!(at.iter().all(|q| screen.shrink(16.0).contains(*q)), "{w} {g}: alguém fora da tela {at:?}");
            for (i, a) in at.iter().enumerate() {
                for b in &at[i + 1..] {
                    assert!(a.distance(*b) > 34.0, "{w} {g}: retratos em cima um do outro, a {} (quadro {:?})", a.distance(*b), p.plot());
                }
            }
            let mid = Rect::from_points(&at).center();
            // O quadro medido antes: com o aro aberto, as vizinhas que saem de cima dele enganam a medida.
            assert!(mid.distance(wide.center()) < 70.0, "{w} {g}: ela fica no meio do quadro: {:?}, com {at:?} em {wide:?}, zoom {} de {}, {:?}", mid - wide.center(), p.st.zoom, p.st.zoom_t, p.st.pan_t);
            // Atravessar não troca a figura; parar em alguém, sim. (Ao chegar, quem está ao lado é a guia,
            // ou quem ficou debaixo do mouse.)
            let first = p.st.cast.id().unwrap();
            let other = *crew.iter().filter(|id| **id != first && p.st.cast.over(p.at(**id)).is_none() && !p.st.blocked.iter().any(|b| b.contains(p.at(**id)))).max_by(|a, b| p.at(**a).distance(mid).total_cmp(&p.at(**b).distance(mid))).unwrap();
            p.mouse(p.at(other));
            p.run(0.05);
            assert_eq!(p.st.cast.id(), Some(first));
            p.run(1.2);
            assert_eq!(p.st.cast.id(), Some(other), "{w} {g}: {:?} entre {:?}, coberto por {:?}", p.at(other), p.plot(), p.st.blocked);
            // Mais perto, essa pessoa vira o sistema, no meio da tela.
            down(&mut p, &|p| p.st.sys.w >= 1.0);
            p.run(1.5);
            assert_eq!((p.st.sys.id, p.st.cast.id()), (Some(other), Some(other)), "{w} {g}");
            let face = crate::figure::seated(&p.ctx, other).expect("a pessoa está no meio");
            assert!((face.center().x - screen.center().x).abs() < 30.0 && face.center().y < screen.center().y && face.center().y > 90.0, "{w} {g}: o rosto em {face:?}");
            // Esc volta à constelação, e de novo ao céu inteiro, como estava.
            p.mouse(pos2(-1.0, -1.0));
            p.key(Key::Escape);
            p.run(3.0);
            assert!(p.st.sys.w == 0.0 && p.st.alt.scene(g) > 0.95, "{w} {g}: sistema {} cena {}", p.st.sys.w, p.st.alt.scene(g));
            p.key(Key::Escape);
            p.run(3.0);
            assert!(p.st.alt.w == 0.0 && p.st.cast.id().is_none());
            assert!((p.st.zoom - cam.0).abs() < 0.02 && (p.st.pan - cam.1).length() < 6.0, "{w} {g}: {:?} e era {cam:?}", (p.st.zoom, p.st.pan));
            assert!((p.plot().size() - wide.size()).length() < 6.0, "o mapa volta a ser inteiro");
        }
    }
}

/// Uma rolada forte em cima de alguém, do céu inteiro até o sistema: é essa pessoa que chega ao meio.
#[test]
#[ignore]
fn palco_uma_rolada_so_chega_em_quem_estava_sob_o_mouse() {
    let mut p = Palco::new(1440.0, 900.0);
    let gr = p.st.graph.clone().unwrap();
    for id in [gr.groups[0].1[3], gr.groups[1].1[2], gr.groups[2].1[1]] {
        let cam = (p.st.zoom, p.st.pan);
        p.mouse(p.at(id));
        p.run(0.5);
        while p.st.zoom_t < system::LAND {
            p.wheel(1.0);
            p.run(0.05);
        }
        p.run(2.0);
        assert_eq!((p.st.sys.id, p.st.sys.w > 0.9), (Some(id), true), "zoom {}", p.st.zoom);
        p.mouse(pos2(-1.0, -1.0));
        p.key(Key::Escape);
        p.run(2.0);
        p.key(Key::Escape);
        p.run(3.0);
        assert!((p.st.zoom - cam.0).abs() < 0.02 && (p.st.pan - cam.1).length() < 6.0, "{:?} e era {cam:?}", (p.st.zoom, p.st.pan));
    }
}

/// Chegando, o sistema se monta uma vez; a régua de nível se arrasta sem levar o céu junto, e o botão
/// põe a meta no plano de farm.
#[test]
#[ignore]
fn palco_a_regua_de_nivel_leva_a_meta_ao_plano() {
    for (w, h) in [(1440.0, 900.0), (390.0, 844.0)] {
        let mut p = Palco::new(w, h);
        let id = p.member(0).0;
        p.st.select(Some(id), p.now);
        p.st.zoom_t = 13.0;
        let mut seen = vec![];
        for _ in 0..240 {
            p.frame();
            seen.push(p.st.sys.born);
        }
        assert!(seen.windows(2).all(|x| x[1] >= x[0]) && p.st.sys.born == system::Arrival::DONE, "a montagem corre uma vez até o fim");
        assert_eq!(p.st.sys.id, Some(id));
        let (goal, pan) = (p.st.sys.goal, p.st.pan);
        assert!(goal.is_none() && p.farm.is_empty(), "olhar não muda nada");
        // ↓ anda de marco em marco; a alça segue a mão.
        p.key(Key::ArrowDown);
        assert_eq!(p.st.sys.goal, Some(80));
        let grip = |p: &Palco| p.ctx.read_response(egui::Id::unique("sky_level_grip")).expect("a alça").rect.center();
        let from = grip(&p);
        p.drag(from, pos2(w * 0.5, from.y.max(h * 0.6)));
        let goal = p.st.sys.goal.unwrap();
        assert!((35..=55).contains(&goal), "no meio da régua, o meio dos níveis: {goal}");
        assert!((p.st.pan - pan).length() < 2.0, "o céu fica parado");
        let plan = p.ctx.read_response(egui::Id::unique("sky_level_plan")).expect("o botão do plano").rect;
        assert!(Rect::from_min_size(Pos2::ZERO, p.size).contains_rect(plan), "{plan:?}");
        p.click(plan.center(), 1);
        p.run(0.2);
        let f = p.farm.get(&id).expect("entrou no plano");
        assert!(f.tracked && f.to >= goal && f.to - goal < 20 && f.skills.iter().all(|s| s.0 == s.1), "{f:?}");
        p.click(plan.center(), 1);
        p.run(0.1);
        assert!(p.actions.iter().any(|a| matches!(a, Action::Go(View::Farm))), "no plano, o botão abre o plano");
        // Sair desmonta, e a próxima chegada monta de novo.
        p.mouse(pos2(-1.0, -1.0));
        p.key(Key::Escape);
        p.run(2.5);
        assert!(p.st.sys.w == 0.0 && p.st.sys.born == 0.0, "{} {}", p.st.sys.w, p.st.sys.born);
    }
}

/// O toque no vazio de uma constelação a traz para perto; dois enquadram o céu; e, com uma em cena,
/// escolher alguém de outra leva até ela.
#[test]
#[ignore]
fn palco_o_toque_vai_ate_a_constelacao() {
    let mut p = Palco::new(1440.0, 900.0);
    let gr = p.st.graph.clone().unwrap();
    // Um ponto dentro da constelação `g`, longe das estrelas dela.
    let void = |p: &Palco, g: usize| {
        let at: Vec<Pos2> = gr.groups[g].1.iter().map(|id| p.at(*id)).collect();
        let c = Rect::from_points(&at).center();
        let near = |q: Pos2| p.all().iter().map(|(_, a)| a.distance(q)).fold(f32::INFINITY, f32::min);
        (0..60).map(|k| c + Vec2::angled(k as f32 * 2.4) * (k as f32 * 1.2)).find(|q| near(*q) > 34.0 && p.hole().distance(*q) > 90.0)
    };
    let (g, q) = (0..gr.groups.len()).filter(|g| *g != 1).find_map(|g| Some((g, void(&p, g)?))).expect("um vazio numa constelação");
    p.click(q, 2);
    p.run(1.5);
    assert_eq!(p.st.alt.w, 0.0, "dois toques enquadram o céu");
    p.click(q, 1);
    p.run(2.5);
    assert!(p.st.alt.scene(g) > 0.95 && p.st.sel.is_none(), "um toque em {q:?} vai até a {g}: {} {:?}", p.st.alt.scene(g), p.st.sel);
    // A busca (ou o clique) em alguém de outra constelação leva até ela, com a figura de quem foi pedido.
    let id = gr.groups[1].1[1];
    p.st.select(Some(id), p.now);
    p.st.fly = Some(id);
    p.run(3.0);
    assert!(p.st.alt.scene(1) > 0.95 && p.st.alt.scene(g) < 0.05 && p.st.cast.id() == Some(id));
    // Outro arranjo não é cena de ninguém, e a volta também não quebra.
    p.key(Key::Num2);
    p.run(2.0);
    assert!(p.st.alt.w == 0.0 && p.st.alt.g.is_none());
    p.key(Key::Num1);
    p.run(2.0);
}

#[test]
#[ignore]
fn palco_rolar_no_aro_entra_no_sistema_dessa_pessoa() {
    for (w, h) in [(1440.0, 900.0), (390.0, 844.0)] {
        let mut p = Palco::new(w, h);
        // Gente de constelações diferentes, e quem não está em nenhuma.
        let graph = p.st.graph.clone().unwrap();
        let alone = p.all().into_iter().map(|x| x.0).filter(|id| !graph.groups.iter().any(|g| g.1.contains(id))).take(2);
        let ids: Vec<u32> = graph.groups.iter().filter_map(|g| g.1.last().copied()).step_by(2).chain(alone).collect();
        let mut tried = 0;
        for id in ids {
            // Escolhida pela busca ou pelas setas: no celular, a estrela pode estar embaixo de um rótulo.
            p.st.select(Some(id), p.now);
            p.run(1.5);
            assert_eq!(p.st.cast.id(), Some(id), "{w}: o aro de {id}");
            // Fora do quadro ou embaixo de um painel, a roda não é do céu.
            let q = p.at(id);
            if !Rect::from_min_size(Pos2::ZERO, p.size).contains(q) || p.st.blocked.iter().any(|b| b.contains(q)) {
                continue;
            }
            tried += 1;
            // A mão rola em duas vezes, sem mexer o mouse.
            p.mouse(p.at(id));
            for _ in 0..2 {
                for _ in 0..30 {
                    p.wheel(3.0);
                    p.run(0.03);
                }
                p.run(1.2);
            }
            assert_eq!((p.st.sys.id, p.st.sys.w > 0.9), (Some(id), true), "{w}: o sistema de {id}, zoom {}, mouse {:?}", p.st.zoom, p.ptr);
            p.key(Key::Num0);
            p.run(2.0);
            p.key(Key::Escape);
            p.run(2.0);
            assert!(p.st.sys.w <= 0.0, "{w}: de volta ao céu, zoom {}", p.st.zoom);
        }
        assert!(tried >= 4, "{w}: só {tried}");
    }
}

/// Zoom até o sistema da estrela em foco, ir a outra de lá de dentro, abrir a ficha e voltar.
#[test]
#[ignore]
fn palco_galaxia_sistema_e_ficha() {
    let mut p = Palco::new(1440.0, 900.0);
    p.galaxy();
    let id = p.on_arm(10);
    p.click(p.at(id), 1);
    p.run(1.5);
    // Uma rolada sem fim pousa no sistema inteiro, sem passar para os planetas.
    for _ in 0..60 {
        p.mouse(p.at(id));
        p.wheel(3.0);
        p.run(0.05);
    }
    assert!((p.st.fib.zoom_target() - system::LAND).abs() < 0.05, "{}", p.st.fib.zoom_target());
    p.run(2.5);
    assert_eq!(p.st.sys.id, Some(id));
    assert!(p.st.sys.w > 0.9, "dentro do sistema: {}", p.st.sys.w);
    let mid = p.st.fib.view().at(p.st.fib.orbs[p.st.fib.index(id).unwrap()].p, 0.0).0;
    assert!(mid.x > 200.0 && mid.x < 1240.0 && mid.y > 100.0 && mid.y < 800.0, "no meio da tela: {mid:?}");
    p.key(Key::Escape);
    p.run(3.0);
    assert!(p.st.sys.w < 0.01 && p.st.sel.is_none(), "Esc sai do sistema e solta a pessoa: {} {:?} zoom {}", p.st.sys.w, p.st.sel, p.st.fib.zoom());
    p.click(p.at(id), 2);
    p.run(2.5);
    assert!(p.actions.iter().any(|a| matches!(a, Action::Go(View::Resonator(x)) if *x == id)), "duplo clique abre a ficha");
}
