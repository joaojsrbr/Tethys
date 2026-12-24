//! Relações da estrela em foco, uma por par: equipe, quem leva, armas e farm do mesmo par viram
//! uma ligação só, com o rótulo somando os papéis.

use super::*;

#[derive(Default)]
pub(super) struct Rel {
    /// (titular, vaga, alternativas)
    pub(super) team: Vec<(u32, usize, Vec<u32>)>,
    /// Titulares do segundo time (outro guia, outros titulares).
    pub(super) team2: Vec<u32>,
    /// Curtidas do guia do time principal e do segundo.
    pub(super) likes: (u32, u32),
    pub(super) calls: Vec<Call>,
    /// Colega de vaga em cada outro time (quem leva → o outro titular do time dele).
    pub(super) mates: HashMap<u32, u32>,
    pub(super) farm: Vec<(u32, usize)>,
    pub(super) weapons: Vec<(u32, usize)>,
    /// Armas recomendadas (ids da biblioteca), na ordem da fonte.
    pub(super) rec_weapons: Vec<u32>,
    /// Quem usa o mesmo eco principal ou a mesma sonata de 5 peças na build do guia.
    pub(super) builds: Vec<Tie>,
    /// Eco principal e sonata de 5 peças da build do guia da estrela em foco.
    pub(super) build_main: (Option<u32>, Option<u32>),
}

pub(super) fn relations(store: &Store, lib: &Library, id: u32) -> Rel {
    let mut rel = Rel::default();
    let Some(d) = store.detail(id) else { return rel };
    let has = |x: u32| lib.resonator(x).is_some();
    if let Some(t) = &d.team {
        for (k, s) in t.slots.iter().enumerate().filter(|(_, s)| has(s.main) && s.main != id) {
            rel.team.push((s.main, k, s.alternatives.iter().copied().filter(|a| has(*a) && *a != id).collect()));
        }
        rel.team2 = t.second.iter().map(|s| s.main).filter(|m| has(*m) && *m != id).collect();
        rel.likes = (t.likes, t.second_likes);
    }
    rel.calls = store.calls().get(&id).map(|v| v.iter().filter(|c| has(c.by)).cloned().collect()).unwrap_or_default();
    // Colega de time: no time do guia mais curtido de quem leva, a outra vaga.
    for c in &rel.calls {
        let Some(t) = store.detail(c.by).and_then(|d| d.team.clone()) else { continue };
        let k = c.slot.or_else(|| c.alt.then(|| t.slots.iter().position(|s| s.alternatives.contains(&id))).flatten());
        if let Some(m) = k.and_then(|k| t.slots.get(1 - k.min(1))).map(|s| s.main).filter(|m| *m != id && has(*m)) {
            rel.mates.insert(c.by, m);
        }
    }
    let usage = store.usage();
    let total = lib.resonators.len().max(1);
    let mut mats: Vec<u32> = d.ascension.iter().flat_map(|a| &a.items).chain(d.skill_costs.iter().flat_map(|c| &c.items)).chain(d.stat_nodes.iter().flat_map(|n| &n.cost)).map(|i| i.id).collect();
    mats.sort_unstable();
    mats.dedup();
    let mut farm: HashMap<u32, usize> = HashMap::new();
    for m in mats {
        if let Some(u) = usage.get(&m).filter(|u| u.resonators.len() * 3 <= total) {
            for r in u.resonators.iter().filter(|r| **r != id && has(**r)) {
                *farm.entry(*r).or_default() += 1;
            }
        }
    }
    rel.farm = farm.into_iter().collect();
    rel.farm.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut weps: HashMap<u32, usize> = HashMap::new();
    for w in d.recommended_weapons.iter().filter(|w| lib.weapon(**w).is_some()) {
        rel.rec_weapons.push(*w);
        if let Some(u) = usage.get(w) {
            for r in u.recommended_by.iter().filter(|r| **r != id && has(**r)) {
                *weps.entry(*r).or_default() += 1;
            }
        }
    }
    rel.weapons = weps.into_iter().collect();
    rel.weapons.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    // Mesma build: a formação principal do guia de cada um (o primeiro bloco de ecos). Liga quem
    // usa o mesmo eco principal ou a mesma sonata com 5 peças.
    if let Some((echo, sonata)) = d.build.as_ref().and_then(|b| b.echoes.first()).map(main_of) {
        for r in lib.resonators.iter().filter(|r| r.id != id) {
            let Some((e, s)) = store.detail(r.id).and_then(|o| o.build.as_ref().and_then(|b| b.echoes.first()).map(main_of)) else { continue };
            let same_echo = echo.is_some() && e == echo;
            let same_sonata = sonata.is_some() && s == sonata;
            if same_echo || same_sonata {
                rel.builds.push(Tie { id: r.id, echo: same_echo, sonata: same_sonata });
            }
        }
        rel.builds.sort_by_key(|t| (!(t.echo && t.sonata), !t.echo, t.id));
        rel.build_main = (echo, sonata);
    }
    rel
}

/// Eco principal e sonata de 5 peças de uma formação do guia.
fn main_of(e: &tethys_sync::model::GuideEchoes) -> (Option<u32>, Option<u32>) {
    (e.main_echo, e.sets.iter().find(|(_, n)| *n >= 5).map(|(s, _)| *s))
}

/// Quem divide a build do guia com a estrela em foco.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tie {
    pub(super) id: u32,
    /// Mesmo eco principal.
    pub(super) echo: bool,
    /// Mesma sonata de 5 peças.
    pub(super) sonata: bool,
}

impl Tie {
    pub(super) fn label(&self) -> &'static str {
        match (self.echo, self.sonata) {
            (true, true) => "mesmo eco e sonata",
            (true, false) => "mesmo eco principal",
            _ => "mesma sonata (5 peças)",
        }
    }
}

/// Ligação da estrela em foco com um vizinho, juntando todas as camadas ligadas.
#[derive(Default, Clone)]
pub(super) struct Link {
    pub(super) id: u32,
    pub(super) slot: Option<usize>,
    /// Titular do segundo time.
    pub(super) second: bool,
    pub(super) call: Option<Call>,
    pub(super) weapons: usize,
    pub(super) farm: usize,
    pub(super) build: Option<Tie>,
}

impl Link {
    pub(super) fn color(&self) -> Color32 {
        if self.slot.is_some() {
            STAR
        } else if self.second {
            TEAM2
        } else if self.call.is_some() {
            SIGNAL
        } else if self.build.is_some() {
            BUILD
        } else if self.weapons > 0 {
            WEP
        } else {
            CALM
        }
    }
    pub(super) fn strength(&self) -> f32 {
        let mut s: f32 = 0.0;
        if self.slot.is_some() {
            s = s.max(1.0);
        }
        if self.second {
            s = s.max(0.8);
        }
        if let Some(c) = &self.call {
            s = s.max(0.35 + 0.65 * c.share());
        }
        if let Some(t) = self.build {
            s = s.max(if t.echo && t.sonata { 0.75 } else { 0.5 });
        }
        s.max((self.weapons as f32 * 0.25).min(0.7)).max((self.farm as f32 * 0.08).min(0.6))
    }
    /// Rótulo curto somando os papéis: "vaga 1 · leva 6/6".
    pub(super) fn tag(&self) -> String {
        let mut parts = vec![];
        if let Some(k) = self.slot {
            parts.push(format!("time 1 · vaga {}", k + 1));
        }
        if self.second {
            parts.push("time 2".to_string());
        }
        if let Some(c) = &self.call {
            // Com o time já dito, basta em quantos guias.
            let of = format!("{}/{} guias", c.seen, c.guides);
            parts.push(if parts.is_empty() { format!("time · {of}") } else { of });
        }
        if let Some(t) = self.build {
            parts.push(t.label().to_string());
        }
        if self.weapons > 0 {
            parts.push(format!("{} arma{}", self.weapons, if self.weapons == 1 { "" } else { "s" }));
        }
        if self.farm > 0 {
            parts.push(format!("{} mat.", self.farm));
        }
        parts.join(" · ")
    }
}

pub(super) fn links(rel: &Rel, st: &SkyState) -> Vec<Link> {
    fn get(m: &mut Vec<Link>, id: u32) -> &mut Link {
        let i = match m.iter().position(|l| l.id == id) {
            Some(i) => i,
            None => {
                m.push(Link { id, ..Default::default() });
                m.len() - 1
            }
        };
        &mut m[i]
    }
    let mut m: Vec<Link> = vec![];
    if st.on(Layer::Team) {
        for (main, slot, _) in &rel.team {
            get(&mut m, *main).slot = Some(*slot);
        }
        for main in &rel.team2 {
            get(&mut m, *main).second = true;
        }
    }
    if st.on(Layer::Calls) {
        for c in &rel.calls {
            get(&mut m, c.by).call = Some(c.clone());
        }
    }
    if st.on(Layer::Weapons) {
        for (id, k) in rel.weapons.iter().take(12) {
            get(&mut m, *id).weapons = *k;
        }
    }
    if st.on(Layer::Farm) {
        for (id, k) in rel.farm.iter().take(12) {
            get(&mut m, *id).farm = *k;
        }
    }
    if st.on(Layer::Builds) {
        for t in rel.builds.iter().take(12) {
            get(&mut m, t.id).build = Some(*t);
        }
    }
    m
}
