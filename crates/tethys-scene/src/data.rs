//! Os dados da cena, como estão no arquivo: ossos, camadas, vínculos, malhas e animações.

use crate::affine::{Inherit, Local};
use crate::atlas::{Atlas, Region};
use crate::constraints::{Ik, Path, PathSpacing, Transform};
use crate::keys::{Keys, Times};
use crate::read::Reader;
use crate::{bad, Result};
use std::collections::HashMap;

pub struct Bone {
    pub parent: Option<usize>,
    pub setup: Local,
    pub length: f32,
    pub inherit: Inherit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotBlend {
    Normal,
    Add,
    Multiply,
    Screen,
}

/// Uma camada da pintura: presa a um osso, mostra uma malha por vez.
pub struct Slot {
    pub bone: usize,
    pub color: [f32; 4],
    pub shown: Option<usize>,
    pub blend: SlotBlend,
}

/// Vértices: presos ao osso da camada, ou divididos entre vários ossos com pesos.
pub enum Points {
    Fixed(Vec<[f32; 2]>),
    /// `ends[i]` = onde acabam as influências do vértice `i`; cada influência: osso, x, y, peso.
    Weighted { ends: Vec<u32>, by: Vec<(u32, f32, f32, f32)> },
}

impl Points {
    pub fn len(&self) -> usize {
        match self {
            Points::Fixed(p) => p.len(),
            Points::Weighted { ends, .. } => ends.len(),
        }
    }

    /// Pares (dx, dy) de uma deformação completa.
    pub fn offsets(&self) -> usize {
        match self {
            Points::Fixed(p) => p.len(),
            Points::Weighted { by, .. } => by.len(),
        }
    }
}

pub enum Shape {
    /// `uvs` por quadro da sequência (quase sempre um só).
    Mesh { uvs: Vec<Vec<[f32; 2]>>, tris: Vec<u16>, color: [f32; 4], first: usize },
    /// Recorta tudo o que vem depois, até a camada `until`.
    Clip { until: usize },
    Path { closed: bool, even: bool, lengths: Vec<f32> },
    /// Caixas e pontos de apoio do editor: nada a pintar.
    Nothing,
}

pub struct Attachment {
    pub points: Points,
    pub shape: Shape,
    /// De quem vem a deformação (malhas ligadas usam a da malha de origem).
    pub deform_of: usize,
}

/// Deformação de um quadro: diferenças a partir de `from`, zero no resto.
#[derive(Default)]
pub struct Deform {
    pub from: usize,
    pub d: Vec<f32>,
}

pub enum BoneTrack {
    Rotate(Keys<1>),
    Move(Keys<2>),
    MoveX(Keys<1>),
    MoveY(Keys<1>),
    Scale(Keys<2>),
    ScaleX(Keys<1>),
    ScaleY(Keys<1>),
    Shear(Keys<2>),
    ShearX(Keys<1>),
    ShearY(Keys<1>),
}

pub enum Track {
    Show { slot: usize, t: Vec<f32>, what: Vec<Option<usize>> },
    Rgba(usize, Keys<4>),
    Rgb(usize, Keys<3>),
    Alpha(usize, Keys<1>),
    Bone(usize, BoneTrack),
    /// Mistura e suavidade; por quadro: sentido da dobra, comprime, estica.
    Ik(usize, Keys<2>, Vec<(f32, bool, bool)>),
    Transform(usize, Keys<6>),
    PathAt(usize, Keys<1>),
    PathGap(usize, Keys<1>),
    PathMix(usize, Keys<3>),
    Deform { slot: usize, of: usize, times: Times, frames: Vec<Deform> },
    /// Sequência de imagens: por quadro, (modo, índice, segundos por imagem).
    Frames { slot: usize, of: usize, t: Vec<f32>, v: Vec<(u32, usize, f32)> },
    Order { t: Vec<f32>, v: Vec<Option<Vec<u16>>> },
}

pub struct Animation {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Bone(usize),
    Ik(usize),
    Transform(usize),
    Path(usize),
}

pub struct Scene {
    pub(crate) bones: Vec<Bone>,
    pub(crate) slots: Vec<Slot>,
    pub(crate) ik: Vec<Ik>,
    pub(crate) transform: Vec<Transform>,
    pub(crate) path: Vec<Path>,
    pub(crate) attachments: Vec<Attachment>,
    pub(crate) animations: Vec<Animation>,
    /// Ordem de cálculo de ossos e vínculos.
    pub(crate) steps: Vec<Step>,
    /// Nomes dos ossos (para achar o rosto).
    pub(crate) bone_names: Vec<String>,
}

const NAMES: &str = "nome vazio";

impl Scene {
    /// Lê o esqueleto e o recorte. A página do recorte é a declarada: a imagem publicada pode ser
    /// menor, na mesma proporção.
    pub fn parse(skel: &[u8], atlas: &str) -> Result<Scene> {
        let atlas = Atlas::parse(atlas)?;
        Loader { r: Reader::new(skel), atlas, scene: Scene::empty(), extra: false, skin: HashMap::new(), orders: vec![] }.load()
    }

    fn empty() -> Scene {
        Scene { bones: vec![], slots: vec![], ik: vec![], transform: vec![], path: vec![], attachments: vec![], animations: vec![], steps: vec![], bone_names: vec![] }
    }

    /// Animação pelo nome, ou a primeira.
    pub fn animation(&self, name: &str) -> usize {
        self.animation_named(name).unwrap_or(0)
    }

    pub fn animation_named(&self, name: &str) -> Option<usize> {
        self.animations.iter().position(|a| a.name == name)
    }

    /// Duração do laço (s).
    pub fn duration(&self, animation: usize) -> f32 {
        self.animations.get(animation).map_or(0.0, |a| a.duration)
    }

    pub fn bones(&self) -> usize {
        self.bones.len()
    }

    /// Índice do primeiro osso cujo nome satisfaz `f`.
    pub fn find_bone(&self, f: impl Fn(&str) -> bool) -> Option<usize> {
        self.bone_names.iter().position(|n| f(n))
    }
}

struct Loader<'a> {
    r: Reader<'a>,
    atlas: Atlas,
    scene: Scene,
    /// O arquivo traz os dados do editor (cores, bordas, tamanhos)? Eles mudam o tamanho dos registros.
    extra: bool,
    /// (camada, nome) → malha.
    skin: HashMap<(usize, String), usize>,
    /// Ordem de aplicação dos vínculos.
    orders: Vec<(usize, Step)>,
}

impl Loader<'_> {
    fn load(mut self) -> Result<Scene> {
        self.header()?;
        self.bones()?;
        let shown = self.slots()?;
        self.constraints()?;
        self.skins()?;
        for (i, name) in shown.into_iter().enumerate() {
            self.scene.slots[i].shown = name.and_then(|n| self.skin.get(&(i, n)).copied());
        }
        let events = self.events()?;
        let n = self.r.count(2)?;
        for _ in 0..n {
            let a = self.animation(&events)?;
            self.scene.animations.push(a);
        }
        if self.scene.animations.is_empty() {
            return bad("cena sem animação");
        }
        self.orders.sort_by_key(|(o, _)| *o);
        let order: Vec<Step> = self.orders.iter().map(|(_, s)| *s).collect();
        self.scene.steps = crate::constraints::steps(&self.scene, &order);
        Ok(self.scene)
    }

    fn header(&mut self) -> Result<()> {
        let r = &mut self.r;
        r.skip(8)?;
        let version = r.string()?.unwrap_or_default();
        if !version.starts_with("4.1") {
            return bad(format!("versão {version:?}: só a 4.1 é lida"));
        }
        r.skip(16)?;
        self.extra = r.bool()?;
        if self.extra {
            r.skip(4)?;
            r.string()?;
            r.string()?;
        }
        let n = r.count(1)?;
        for _ in 0..n {
            let s = r.string()?.unwrap_or_default();
            r.strings.push(s);
        }
        Ok(())
    }

    fn bones(&mut self) -> Result<()> {
        let r = &mut self.r;
        let n = r.count(34)?;
        for i in 0..n {
            let name = r.string()?.ok_or_else(|| crate::Error(NAMES.into()))?;
            let parent = if i == 0 { None } else { Some(r.index(i, "osso pai")?) };
            let [rot, x, y, sx, sy, kx, ky, length] = r.floats()?;
            let inherit = match r.var()? {
                0 => Inherit::All,
                1 => Inherit::Translation,
                2 => Inherit::NoRotation,
                3 => Inherit::NoScale,
                4 => Inherit::NoScaleOrReflection,
                k => return bad(format!("herança {k}")),
            };
            r.bool()?;
            if self.extra {
                r.skip(4)?;
            }
            self.scene.bones.push(Bone { parent, setup: Local { x, y, rot, sx, sy, kx, ky }, length, inherit });
            self.scene.bone_names.push(name);
        }
        if self.scene.bones.is_empty() {
            return bad("cena sem ossos");
        }
        Ok(())
    }

    fn slots(&mut self) -> Result<Vec<Option<String>>> {
        let bones = self.scene.bones.len();
        let r = &mut self.r;
        let n = r.count(11)?;
        let mut shown = Vec::with_capacity(n);
        for _ in 0..n {
            r.string()?;
            let bone = r.index(bones, "osso")?;
            let color = r.color()?;
            // Segunda cor (sombra): duas ou três camadas em todas as cenas usam; não é aplicada.
            r.int()?;
            shown.push(r.string_ref()?);
            let blend = match r.var()? {
                0 => SlotBlend::Normal,
                1 => SlotBlend::Add,
                2 => SlotBlend::Multiply,
                3 => SlotBlend::Screen,
                k => return bad(format!("mistura {k}")),
            };
            self.scene.slots.push(Slot { bone, color, shown: None, blend });
        }
        Ok(shown)
    }

    /// Lista de ossos de um vínculo.
    fn bone_list(&mut self) -> Result<Vec<usize>> {
        let n = self.r.count(1)?;
        (0..n).map(|_| self.r.index(self.scene.bones.len(), "osso")).collect()
    }

    fn constraints(&mut self) -> Result<()> {
        let bones = self.scene.bones.len();
        let slots = self.scene.slots.len();
        let n = self.r.count(1)?;
        for i in 0..n {
            self.r.string()?;
            let order = self.r.var()?;
            self.r.bool()?;
            let chain = self.bone_list()?;
            if chain.is_empty() || chain.len() > 2 {
                return bad("cinemática com número de ossos estranho");
            }
            let r = &mut self.r;
            let target = r.index(bones, "osso")?;
            let [mix, soft] = r.floats()?;
            let bend = r.byte()? as i8 as f32;
            let (compress, stretch, uniform) = (r.bool()?, r.bool()?, r.bool()?);
            self.scene.ik.push(Ik { bones: chain, target, mix, soft, bend, compress, stretch, uniform });
            self.orders.push((order, Step::Ik(i)));
        }
        let n = self.r.count(1)?;
        for i in 0..n {
            self.r.string()?;
            let order = self.r.var()?;
            self.r.bool()?;
            let bs = self.bone_list()?;
            let r = &mut self.r;
            let target = r.index(bones, "osso")?;
            let (local, relative) = (r.bool()?, r.bool()?);
            let (offset, mix) = (r.floats()?, r.floats()?);
            self.scene.transform.push(Transform { bones: bs, target, local, relative, offset, mix });
            self.orders.push((order, Step::Transform(i)));
        }
        let n = self.r.count(1)?;
        for i in 0..n {
            self.r.string()?;
            let order = self.r.var()?;
            self.r.bool()?;
            let bs = self.bone_list()?;
            let r = &mut self.r;
            let slot = r.index(slots, "camada")?;
            let percent_at = r.var()? == 1;
            let gap_mode = match r.var()? {
                0 => PathSpacing::Length,
                1 => PathSpacing::Fixed,
                2 => PathSpacing::Percent,
                _ => PathSpacing::Proportional,
            };
            let rotate = r.var()?;
            let [turn, at, gap] = r.floats()?;
            let mix = r.floats()?;
            self.scene.path.push(Path { bones: bs, slot, percent_at, gap_mode, chain: rotate >= 1, chain_scale: rotate == 2, turn, at, gap, mix });
            self.orders.push((order, Step::Path(i)));
        }
        Ok(())
    }

    fn skins(&mut self) -> Result<()> {
        let n = self.r.var()?;
        self.skin_slots(n)?;
        // Outras roupas no mesmo arquivo: a cena do convene só tem a padrão. São lidas (para o
        // arquivo seguir no lugar) e entram só onde a padrão não tem nada.
        let n = self.r.count(1)?;
        for _ in 0..n {
            self.r.string_ref()?;
            for _ in 0..4 {
                let k = self.r.count(1)?;
                for _ in 0..k {
                    self.r.var()?;
                }
            }
            let s = self.r.var()?;
            self.skin_slots(s)?;
        }
        Ok(())
    }

    fn skin_slots(&mut self, n: usize) -> Result<()> {
        for _ in 0..n {
            let slot = self.r.index(self.scene.slots.len(), "camada")?;
            let k = self.r.count(2)?;
            for _ in 0..k {
                let name = self.r.string_ref()?.unwrap_or_default();
                let i = self.attachment(&name)?;
                self.skin.entry((slot, name)).or_insert(i);
            }
        }
        Ok(())
    }

    fn points(&mut self, n: usize) -> Result<Points> {
        let bones = self.scene.bones.len();
        let r = &mut self.r;
        if !r.bool()? {
            return Ok(Points::Fixed((0..n).map(|_| r.floats()).collect::<Result<_>>()?));
        }
        let (mut ends, mut by) = (Vec::with_capacity(n), vec![]);
        for _ in 0..n {
            let k = r.count(13)?;
            for _ in 0..k {
                let b = r.index(bones, "osso")? as u32;
                let [x, y, w] = r.floats()?;
                by.push((b, x, y, w));
            }
            ends.push(by.len() as u32);
        }
        Ok(Points::Weighted { ends, by })
    }

    /// Sequência de imagens: (quantas, primeiro número, casas, qual aparece parada).
    fn sequence(&mut self) -> Result<Option<(usize, usize, usize, usize)>> {
        if !self.r.bool()? {
            return Ok(None);
        }
        let r = &mut self.r;
        Ok(Some((r.var()?.min(512), r.var()?, r.var()?.min(8), r.var()?)))
    }

    fn regions(&self, path: &str, seq: Option<(usize, usize, usize, usize)>) -> Result<(Vec<Region>, usize)> {
        let get = |n: &str| self.atlas.regions.get(n).copied().ok_or_else(|| crate::Error(format!("pedaço {n:?} não está no recorte")));
        match seq {
            None => Ok((vec![get(path)?], 0)),
            Some((n, start, digits, setup)) => {
                let all = (0..n).map(|i| get(&format!("{path}{:0digits$}", start + i))).collect::<Result<Vec<_>>>()?;
                if all.is_empty() { bad("sequência vazia") } else { Ok((all, setup.min(n - 1))) }
            }
        }
    }

    fn mapped(&self, regions: &[Region], uvs: &[[f32; 2]]) -> Vec<Vec<[f32; 2]>> {
        regions.iter().map(|g| uvs.iter().map(|uv| g.map(self.atlas.page, uv[0], uv[1]).into()).collect()).collect()
    }

    fn attachment(&mut self, key: &str) -> Result<usize> {
        let extra = self.extra;
        let me = self.scene.attachments.len();
        let name = self.r.string_ref()?.unwrap_or_else(|| key.to_owned());
        let kind = self.r.byte()?;
        let (points, shape) = match kind {
            // Retângulo.
            0 => {
                let path = self.r.string_ref()?.unwrap_or(name);
                let [rot, x, y, sx, sy, w, h] = self.r.floats()?;
                let color = self.r.color()?;
                let seq = self.sequence()?;
                let (regions, first) = self.regions(&path, seq)?;
                let g = regions[first];
                // Só a parte que está na folha (a margem cortada é transparente).
                let (u0, u1) = (g.ox / g.ow, (g.ox + g.w) / g.ow);
                let (v0, v1) = ((g.oh - g.oy - g.h) / g.oh, (g.oh - g.oy) / g.oh);
                let (s, c) = rot.to_radians().sin_cos();
                let corners = [[u0, v1], [u0, v0], [u1, v0], [u1, v1]];
                let p = corners.map(|[u, v]| {
                    let (px, py) = ((u - 0.5) * w * sx, (0.5 - v) * h * sy);
                    [px * c - py * s + x, px * s + py * c + y]
                });
                let uvs = self.mapped(&regions, &corners);
                (Points::Fixed(p.to_vec()), Shape::Mesh { uvs, tris: vec![0, 1, 2, 2, 3, 0], color, first })
            }
            // Caixa de colisão.
            1 => {
                let n = self.r.count(1)?;
                self.points(n)?;
                if extra {
                    self.r.skip(4)?;
                }
                (Points::Fixed(vec![]), Shape::Nothing)
            }
            2 => {
                let path = self.r.string_ref()?.unwrap_or(name);
                let color = self.r.color()?;
                let n = self.r.count(8)?;
                let uvs = (0..n).map(|_| self.r.floats()).collect::<Result<Vec<[f32; 2]>>>()?;
                let k = self.r.count(2)?;
                let tris = (0..k).map(|_| self.r.short()).collect::<Result<Vec<u16>>>()?;
                if k % 3 != 0 || tris.iter().any(|i| *i as usize >= n) {
                    return bad("malha com triângulo fora dos vértices");
                }
                let points = self.points(n)?;
                self.r.var()?;
                let seq = self.sequence()?;
                if extra {
                    let k = self.r.count(2)?;
                    self.r.skip(k * 2 + 8)?;
                }
                let (regions, first) = self.regions(&path, seq)?;
                let uvs = self.mapped(&regions, &uvs);
                (points, Shape::Mesh { uvs, tris, color, first })
            }
            // Malha que reaproveita a geometria de outra: nenhuma cena do convene usa.
            3 => return bad("malha ligada não é lida"),
            4 => {
                let (closed, even) = (self.r.bool()?, self.r.bool()?);
                let n = self.r.count(1)?;
                let points = self.points(n)?;
                let lengths = (0..n / 3).map(|_| self.r.float()).collect::<Result<Vec<_>>>()?;
                if extra {
                    self.r.skip(4)?;
                }
                (points, Shape::Path { closed, even, lengths })
            }
            // Ponto de apoio.
            5 => {
                self.r.skip(if extra { 16 } else { 12 })?;
                (Points::Fixed(vec![]), Shape::Nothing)
            }
            6 => {
                let until = self.r.index(self.scene.slots.len(), "camada")?;
                let n = self.r.count(1)?;
                let points = self.points(n)?;
                if extra {
                    self.r.skip(4)?;
                }
                (points, Shape::Clip { until })
            }
            k => return bad(format!("tipo de malha {k}")),
        };
        self.scene.attachments.push(Attachment { points, shape, deform_of: me });
        Ok(me)
    }

    /// Para cada evento: se tem som (muda o tamanho do registro na animação).
    fn events(&mut self) -> Result<Vec<bool>> {
        let r = &mut self.r;
        let n = r.count(8)?;
        (0..n)
            .map(|_| {
                r.string_ref()?;
                r.var()?;
                r.float()?;
                r.string()?;
                let audio = r.string()?.is_some();
                if audio {
                    r.skip(8)?;
                }
                Ok(audio)
            })
            .collect()
    }

    fn animation(&mut self, events: &[bool]) -> Result<Animation> {
        let name = self.r.string()?.unwrap_or_default();
        self.r.var()?;
        let (bones, slots) = (self.scene.bones.len(), self.scene.slots.len());
        let mut tracks = vec![];

        let n = self.r.count(2)?;
        for _ in 0..n {
            let slot = self.r.index(slots, "camada")?;
            let k = self.r.count(2)?;
            for _ in 0..k {
                let kind = self.r.byte()?;
                let frames = self.r.count(4)?;
                if kind == 0 {
                    let (mut t, mut what) = (vec![], vec![]);
                    for _ in 0..frames {
                        t.push(self.r.float()?);
                        what.push(self.r.string_ref()?.and_then(|n| self.skin.get(&(slot, n)).copied()));
                    }
                    tracks.push(Track::Show { slot, t, what });
                    continue;
                }
                self.r.var()?;
                let r = &mut self.r;
                let none = |_: &mut Reader| Ok(());
                tracks.push(match kind {
                    1 => Track::Rgba(slot, Keys::read(r, frames, units, none)?),
                    2 => Track::Rgb(slot, Keys::read(r, frames, units, none)?),
                    // Com a segunda cor: os canais dela são lidos e deixados de lado.
                    3 => {
                        let k = Keys::<7>::read(r, frames, units, none)?;
                        Track::Rgba(slot, Keys { times: k.times, v:k.v.iter().map(|v| [v[0], v[1], v[2], v[3]]).collect() })
                    }
                    4 => {
                        let k = Keys::<6>::read(r, frames, units, none)?;
                        Track::Rgb(slot, Keys { times: k.times, v:k.v.iter().map(|v| [v[0], v[1], v[2]]).collect() })
                    }
                    5 => Track::Alpha(slot, Keys::read(r, frames, units, none)?),
                    k => return bad(format!("trilha de camada {k}")),
                });
            }
        }

        let n = self.r.count(2)?;
        for _ in 0..n {
            let bone = self.r.index(bones, "osso")?;
            let k = self.r.count(3)?;
            for _ in 0..k {
                let kind = self.r.byte()?;
                let frames = self.r.count(8)?;
                self.r.var()?;
                let r = &mut self.r;
                use BoneTrack::*;
                tracks.push(Track::Bone(
                    bone,
                    match kind {
                        0 => Rotate(plain(r, frames)?),
                        1 => Move(plain(r, frames)?),
                        2 => MoveX(plain(r, frames)?),
                        3 => MoveY(plain(r, frames)?),
                        4 => Scale(plain(r, frames)?),
                        5 => ScaleX(plain(r, frames)?),
                        6 => ScaleY(plain(r, frames)?),
                        7 => Shear(plain(r, frames)?),
                        8 => ShearX(plain(r, frames)?),
                        9 => ShearY(plain(r, frames)?),
                        k => return bad(format!("trilha de osso {k}")),
                    },
                ));
            }
        }

        let n = self.r.count(2)?;
        for _ in 0..n {
            let i = self.r.index(self.scene.ik.len(), "cinemática")?;
            let frames = self.r.count(8)?;
            self.r.var()?;
            let mut flags = vec![];
            let keys = Keys::read(&mut self.r, frames, |r| r.floats(), |r| {
                flags.push((r.byte()? as i8 as f32, r.bool()?, r.bool()?));
                Ok(())
            })?;
            tracks.push(Track::Ik(i, keys, flags));
        }

        let n = self.r.count(2)?;
        for _ in 0..n {
            let i = self.r.index(self.scene.transform.len(), "vínculo")?;
            let frames = self.r.count(8)?;
            self.r.var()?;
            tracks.push(Track::Transform(i, plain(&mut self.r, frames)?));
        }

        let n = self.r.count(2)?;
        for _ in 0..n {
            let i = self.r.index(self.scene.path.len(), "trajetória")?;
            let k = self.r.count(3)?;
            for _ in 0..k {
                let kind = self.r.byte()?;
                let frames = self.r.count(8)?;
                self.r.var()?;
                tracks.push(match kind {
                    0 => Track::PathAt(i, plain(&mut self.r, frames)?),
                    1 => Track::PathGap(i, plain(&mut self.r, frames)?),
                    2 => Track::PathMix(i, plain(&mut self.r, frames)?),
                    k => return bad(format!("trilha de trajetória {k}")),
                });
            }
        }

        let n = self.r.count(2)?;
        for _ in 0..n {
            self.r.var()?;
            let k = self.r.count(2)?;
            for _ in 0..k {
                let slot = self.r.index(slots, "camada")?;
                let m = self.r.count(3)?;
                for _ in 0..m {
                    let name = self.r.string_ref()?.unwrap_or_default();
                    let Some(&of) = self.skin.get(&(slot, name)) else { return bad("deformação de uma malha que não existe") };
                    let kind = self.r.byte()?;
                    let frames = self.r.count(1)?;
                    tracks.push(if kind == 0 { self.deform(slot, of, frames)? } else { self.frames(slot, of, frames)? });
                }
            }
        }

        let n = self.r.count(5)?;
        if n > 0 {
            let (mut t, mut v) = (vec![], vec![]);
            for _ in 0..n {
                t.push(self.r.float()?);
                v.push(self.order(slots)?);
            }
            tracks.push(Track::Order { t, v });
        }

        let n = self.r.count(9)?;
        for _ in 0..n {
            self.r.skip(4)?;
            let e = self.r.index(events.len(), "evento")?;
            self.r.var()?;
            self.r.skip(4)?;
            if self.r.bool()? {
                self.r.string()?;
            }
            if events[e] {
                self.r.skip(8)?;
            }
        }

        let duration = tracks.iter().map(Track::end).fold(0.0, f32::max);
        Ok(Animation { name, duration, tracks })
    }

    fn deform(&mut self, slot: usize, of: usize, frames: usize) -> Result<Track> {
        let room = self.scene.attachments[of].points.offsets() * 2;
        let r = &mut self.r;
        r.var()?;
        let mut times = Times::default();
        let mut out = Vec::with_capacity(frames);
        times.push(r)?;
        for i in 0..frames {
            let n = r.count(4)?;
            let mut d = Deform::default();
            if n > 0 {
                d.from = r.var()?;
                if d.from.saturating_add(n) > room {
                    return bad("deformação maior que a malha");
                }
                d.d = (0..n).map(|_| r.float()).collect::<Result<_>>()?;
            }
            out.push(d);
            if i + 1 < frames {
                times.push(r)?;
                times.read_curve(r, 1)?;
            }
        }
        times.curve.push(crate::keys::Curve::Linear);
        Ok(Track::Deform { slot, of, times, frames: out })
    }

    fn frames(&mut self, slot: usize, of: usize, frames: usize) -> Result<Track> {
        let (mut t, mut v) = (vec![], vec![]);
        for _ in 0..frames {
            t.push(self.r.float()?);
            let k = self.r.int()?;
            v.push((k & 0xf, (k >> 4) as usize, self.r.float()?));
        }
        Ok(Track::Frames { slot, of, t, v })
    }

    /// Ordem de pintura de um quadro: a de base com alguns deslocamentos.
    fn order(&mut self, slots: usize) -> Result<Option<Vec<u16>>> {
        let n = self.r.count(2)?;
        if n == 0 {
            return Ok(None);
        }
        let mut out: Vec<Option<u16>> = vec![None; slots];
        let mut moved = vec![false; slots];
        for _ in 0..n {
            let s = self.r.index(slots, "camada")?;
            // O deslocamento é gravado como inteiro sem sinal que dá a volta em 32 bits.
            let to = (s as u32).wrapping_add(self.r.var()? as u32) as usize;
            if to >= slots || out[to].is_some() || moved[s] {
                return bad("ordem de pintura inválida");
            }
            out[to] = Some(s as u16);
            moved[s] = true;
        }
        let mut rest = (0..slots as u16).filter(|s| !moved[*s as usize]);
        Ok(Some(out.into_iter().map(|o| o.or_else(|| rest.next()).unwrap_or(0)).collect()))
    }
}

/// Valores de 0 a 1 gravados em um byte cada.
fn units<const N: usize>(r: &mut Reader) -> Result<[f32; N]> {
    let mut v = [0.0; N];
    for c in &mut v {
        *c = r.unit()?;
    }
    Ok(v)
}

fn plain<const N: usize>(r: &mut Reader, frames: usize) -> Result<Keys<N>> {
    Keys::read(r, frames, |r| r.floats(), |_| Ok(()))
}

impl Track {
    fn end(&self) -> f32 {
        use BoneTrack::*;
        match self {
            Track::Show { t, .. } | Track::Order { t, .. } => t.last().copied().unwrap_or(0.0),
            Track::Frames { t, .. } => t.last().copied().unwrap_or(0.0),
            Track::Rgba(_, k) => k.times.end(),
            Track::Rgb(_, k) | Track::PathMix(_, k) => k.times.end(),
            Track::Alpha(_, k) | Track::PathAt(_, k) | Track::PathGap(_, k) => k.times.end(),
            Track::Ik(_, k, _) => k.times.end(),
            Track::Transform(_, k) => k.times.end(),
            Track::Deform { times, .. } => times.end(),
            Track::Bone(_, b) => match b {
                Rotate(k) | MoveX(k) | MoveY(k) | ScaleX(k) | ScaleY(k) | ShearX(k) | ShearY(k) => k.times.end(),
                Move(k) | Scale(k) | Shear(k) => k.times.end(),
            },
        }
    }
}
