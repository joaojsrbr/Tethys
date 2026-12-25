//! Conferência contra valores de referência. Os arquivos são do jogo e ficam fora do repositório, por
//! isso o teste é ignorado: veja o topo de `lib.rs`.
//!
//! Uma pasta por cena com `s.skel`, `s.atlas` e `ref.bin`: por instante, o que é pintado (camada,
//! cor, vértices e lugar na folha) e a matriz de cada osso, em `f32`.

use crate::data::Shape;
use crate::mesh::world_point;
use crate::{Mesh, Pose, Scene};

#[test]
#[ignore = "precisa dos arquivos das cenas (TETHYS_SCENES)"]
fn bate_com_a_referencia() {
    let dir = std::env::var("TETHYS_SCENES").expect("TETHYS_SCENES");
    let mut bad = vec![];
    let mut dirs: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|d| d.path()).collect();
    dirs.sort();
    for d in dirs {
        let id = d.file_name().unwrap().to_string_lossy().into_owned();
        let read = |n: &str| std::fs::read(d.join(n)).unwrap();
        let t0 = std::time::Instant::now();
        let s = match Scene::parse(&read("s.skel"), &String::from_utf8(read("s.atlas")).unwrap()) {
            Ok(s) => s,
            Err(e) => {
                println!("{id} ERRO {e}");
                bad.push(id);
                continue;
            }
        };
        let load = t0.elapsed();
        let raw = read("ref.bin");
        let mut at = raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b));
        let mut next = || at.next().unwrap();
        let anim = s.animations.iter().position(|a| a.name == "idle1").unwrap_or_else(|| s.animation("idle"));
        let mut pose = Pose::default();
        let (mut worst, mut worst_uv, mut worst_bone, mut lost) = (0.0f32, 0.0f32, (0.0f32, 0), 0);
        for _ in 0..next() as usize {
            let t = next();
            pose.seek(&s, anim, t);
            let n = next() as usize;
            let mine: Vec<usize> = pose.order.iter().map(|i| *i as usize).filter(|i| pose.slots[*i].shown.is_some_and(|a| matches!(s.attachments[a].shape, Shape::Mesh { .. }))).collect();
            if mine.len() != n {
                lost += 1;
            }
            for k in 0..n {
                let (slot, pts) = (next() as usize, next() as usize);
                let color: [f32; 4] = std::array::from_fn(|_| next());
                let xy: Vec<[f32; 2]> = (0..pts).map(|_| [next(), next()]).collect();
                let uv: Vec<[f32; 2]> = (0..pts).map(|_| [next(), next()]).collect();
                let now = &pose.slots[slot];
                let Some(a) = now.shown.map(|a| &s.attachments[a]) else {
                    lost += 1;
                    continue;
                };
                let Shape::Mesh { uvs, color: own, first, .. } = &a.shape else {
                    lost += 1;
                    continue;
                };
                if mine.get(k) != Some(&slot) || a.points.len() != pts || (0..4).any(|c| (now.color[c] * own[c] - color[c]).abs() > 2e-3) {
                    println!("{id} t={t} camada {slot}: {:?} × {own:?} ≠ {color:?}, {} de {pts} pontos", now.color, a.points.len());
                    lost += 1;
                    continue;
                }
                let my_uv = &uvs[now.frame.unwrap_or(*first)];
                for i in 0..pts {
                    // Retângulos: só a parte da folha é guardada, os cantos podem diferir do original.
                    let p = world_point(&pose.rig.world, s.slots[slot].bone, &a.points, &now.deform, i);
                    worst = worst.max((p.0 - xy[i][0]).abs()).max((p.1 - xy[i][1]).abs());
                    worst_uv = worst_uv.max((my_uv[i][0] - uv[i][0]).abs()).max((my_uv[i][1] - uv[i][1]).abs());
                }
            }
            assert_eq!(next() as usize, pose.rig.world.len());
            for (b, m) in pose.rig.world.iter().enumerate() {
                let r: [f32; 6] = std::array::from_fn(|_| next());
                let e = [m.xx - r[0], m.yx - r[1], m.xy - r[2], m.yy - r[3]].into_iter().map(|d| d.abs() * 100.0).chain([(m.tx - r[4]).abs(), (m.ty - r[5]).abs()]).fold(0.0, f32::max);
                if e > worst_bone.0 {
                    worst_bone = (e, b);
                }
            }
        }
        // Custo de um quadro.
        let mut m = Mesh::default();
        let t0 = std::time::Instant::now();
        for i in 0..60 {
            pose.seek(&s, anim, i as f32 / 60.0);
            pose.mesh(&s, &mut m);
        }
        let ms = t0.elapsed().as_secs_f32() * 1000.0 / 60.0;
        println!("{id} vértice {worst:.3} folha {worst_uv:.6} osso {:.3} ({}) perdidas {lost} | lê em {load:.0?} | {ms:.2} ms/quadro, {} triângulos, {} trechos, limites {:.0?}", worst_bone.0, s.bone_names[worst_bone.1], m.indices.len() / 3, m.runs.len(), m.bounds());
        // Numa trajetória, a referência mede a curva em trechos mais grossos: a diferença é de até
        // 0,15% do tamanho da cena.
        let room = if s.path.is_empty() { 0.05 } else { 20.0 };
        if worst > room ||worst_uv > 1e-4 || lost > 0 {
            bad.push(id);
        }
    }
    assert!(bad.is_empty(), "fora do lugar: {bad:?}");
}
