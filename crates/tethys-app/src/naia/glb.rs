//! Lê o GLB da Náia: malhas com ossos, sem textura nem animação. É o que `scripts/naia.py` grava.

use serde_json::Value;

/// Rotação e deslocamento: três linhas de quatro.
pub type Mat = [[f32; 4]; 3];
pub const ONE: Mat = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];

pub fn mul(a: &Mat, b: &Mat) -> Mat {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum::<f32>() + if j == 3 { a[i][3] } else { 0.0 }))
}

pub fn apply(m: &Mat, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}

/// Bytes de cada ponto na placa: lugar (3 f32), normal (4 i8), cor (4 u8), UV (2 f32), ossos (4 u8), pesos (4 u8).
pub const STRIDE: usize = 36;

/// De que é feito um pedaço: escolhe a luz no shader.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Face,
    Skin,
    Hair,
    Cloth,
    Metal,
}

pub struct Bone {
    pub name: String,
    /// Sempre antes dele na lista.
    pub parent: Option<usize>,
    /// Onde gira, com o corpo parado.
    pub at: [f32; 3],
}

pub struct Model {
    pub vertices: Vec<u8>,
    pub indices: Vec<u32>,
    /// Uma chamada de desenho para cada material.
    pub parts: Vec<(Kind, std::ops::Range<u32>)>,
    pub bones: Vec<Bone>,
}

pub fn read(file: &[u8]) -> Result<Model, String> {
    let (json, bin) = split(file).ok_or("não é um GLB")?;
    let g: Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    build(&g, bin).ok_or_else(|| "o GLB não tem o que o app espera".into())
}

fn split(file: &[u8]) -> Option<(&[u8], &[u8])> {
    let word = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?) as usize);
    if file.get(..4)? != b"glTF" || word(4)? != 2 {
        return None;
    }
    let n = word(12)?;
    let json = file.get(20..20 + n)?;
    let m = word(20 + n)?;
    Some((json, file.get(28 + n..28 + n + m)?))
}

fn num(v: &Value, key: &str) -> usize {
    v[key].as_u64().unwrap_or(0) as usize
}

fn floats<const N: usize>(v: &Value, or: [f32; N]) -> [f32; N] {
    std::array::from_fn(|i| v[i].as_f64().map_or(or[i], |x| x as f32))
}

/// Uma lista do arquivo, com os números já em f32 (os normalizados, de 0 a 1).
fn list(g: &Value, bin: &[u8], at: &Value) -> Option<Vec<f32>> {
    let a = &g["accessors"][at.as_u64()? as usize];
    let view = &g["bufferViews"][a["bufferView"].as_u64()? as usize];
    let n = match a["type"].as_str()? {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => return None,
    };
    let (size, top) = match a["componentType"].as_u64()? {
        5121 => (1, 255.0),
        5123 => (2, 65535.0),
        5125 => (4, 1.0),
        5126 => (4, 1.0),
        _ => return None,
    };
    let float = a["componentType"] == 5126;
    let k = if a["normalized"] == true { 1.0 / top } else { 1.0 };
    let step = if num(view, "byteStride") > 0 { num(view, "byteStride") } else { n * size };
    let from = num(view, "byteOffset") + num(a, "byteOffset");
    let mut out = Vec::with_capacity(num(a, "count") * n);
    for i in 0..num(a, "count") {
        for j in 0..n {
            let b = bin.get(from + i * step + j * size..)?.get(..size)?;
            out.push(match size {
                1 => b[0] as f32 * k,
                2 => u16::from_le_bytes([b[0], b[1]]) as f32 * k,
                _ if float => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                _ => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
            });
        }
    }
    Some(out)
}

fn srgb(x: f32) -> f32 {
    if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

fn build(g: &Value, bin: &[u8]) -> Option<Model> {
    let nodes = g["nodes"].as_array()?;
    let joints: Vec<usize> = g["skins"][0]["joints"].as_array()?.iter().filter_map(|j| Some(j.as_u64()? as usize)).collect();
    let parent = |n: usize| nodes.iter().position(|p| p["children"].as_array().is_some_and(|c| c.iter().any(|x| x.as_u64() == Some(n as u64))));
    let mut bones: Vec<Bone> = vec![];
    let mut world: Vec<Mat> = vec![];
    for &j in &joints {
        let up = parent(j).and_then(|p| joints.iter().position(|x| *x == p));
        if up.is_some_and(|p| p >= bones.len()) {
            return None;
        }
        let ([x, y, z, w], t) = (floats(&nodes[j]["rotation"], [0.0, 0.0, 0.0, 1.0]), floats(&nodes[j]["translation"], [0.0; 3]));
        let own = [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w), t[0]],
            [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w), t[1]],
            [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y), t[2]],
        ];
        let m = up.map_or(own, |p| mul(&world[p], &own));
        bones.push(Bone { name: nodes[j]["name"].as_str()?.to_owned(), parent: up, at: [m[0][3], m[1][3], m[2][3]] });
        world.push(m);
    }
    let (mut vertices, mut indices, mut parts) = (vec![], vec![], vec![]);
    for p in g["meshes"].as_array()?.iter().flat_map(|m| m["primitives"].as_array()).flatten() {
        let kind = match g["materials"][num(p, "material")]["name"].as_str()? {
            "rosto" => Kind::Face,
            "pele" => Kind::Skin,
            "cabelo" => Kind::Hair,
            "metal" => Kind::Metal,
            _ => Kind::Cloth,
        };
        let a = &p["attributes"];
        let get = |k: &str| list(g, bin, &a[k]);
        let (pos, normal, color, joint, weight) = (get("POSITION")?, get("NORMAL")?, get("COLOR_0")?, get("JOINTS_0")?, get("WEIGHTS_0")?);
        let uv = get("TEXCOORD_0");
        let n = pos.len() / 3;
        let c = color.len() / n;
        let base = (vertices.len() / STRIDE) as u32;
        for i in 0..n {
            pos[i * 3..i * 3 + 3].iter().for_each(|x| vertices.extend(x.to_ne_bytes()));
            normal[i * 3..i * 3 + 3].iter().for_each(|x| vertices.push((x * 127.0).round() as i8 as u8));
            vertices.push(0);
            color[i * c..i * c + 3].iter().for_each(|x| vertices.push((srgb(*x) * 255.0).round() as u8));
            vertices.push(if c == 4 { (color[i * 4 + 3] * 255.0).round() as u8 } else { 255 });
            for k in 0..2 {
                vertices.extend(uv.as_ref().map_or(9.0, |u| u[i * 2 + k]).to_ne_bytes());
            }
            joint.get(i * 4..i * 4 + 4)?.iter().for_each(|x| vertices.push(*x as u8));
            weight.get(i * 4..i * 4 + 4)?.iter().for_each(|x| vertices.push((x * 255.0).round() as u8));
        }
        let from = indices.len() as u32;
        indices.extend(list(g, bin, &p["indices"])?.into_iter().map(|x| x as u32 + base));
        parts.push((kind, from..indices.len() as u32));
    }
    Some(Model { vertices, indices, parts, bones })
}
