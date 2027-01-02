//! O vídeo de uma luta: qual é e em que instante ele começou, para os dois tocarem juntos.
//!
//! - A luta guarda a hora do primeiro comando ([`Run::at`]). O log do OBS guarda a hora e o arquivo
//!   de cada gravação, com milésimos: é de lá que vem o começo do vídeo, e também qual vídeo é.
//! - Sem o log (outro gravador, ou um vídeo antigo), vale a data do arquivo menos a duração: erra
//!   uns décimos, e a pessoa acerta na tela.
//! - O caminho do vídeo é deste PC: fica em `overlay/videos.json`, nunca no `.tethysrun`.
//! - Só lê: nem o vídeo nem nada do OBS é mexido.

use crate::overlay::{read_json, write_json};
use crate::run::Run;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "videos.json";
/// O que o Windows costuma abrir.
pub const EXTS: [&str; 7] = ["mp4", "mkv", "mov", "m4v", "avi", "wmv", "webm"];
/// O OBS guarda dez logs; cada um passa pouco de 1 MB mesmo num dia inteiro.
const LOGS: usize = 12;
const MAX_LOG: u64 = 16 << 20;
/// O arquivo e o "começou a gravar" saem juntos no log (ms).
const TOGETHER: i64 = 5_000;
/// Até quanto (ms) a data do arquivo pode errar e ainda ser a mesma gravação do log.
const NEAR: i64 = 2_000;
const DAY: i64 = 86_400_000;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Film {
    pub path: PathBuf,
    /// O instante do primeiro quadro, no relógio da luta (Unix ms).
    pub start: i64,
    /// Duração (0 = ainda não abriu).
    #[serde(default)]
    pub ms: i64,
}

impl Film {
    /// Onde o vídeo está quando a luta está em `t` (ms). Fora do vídeo, passa das pontas.
    pub fn at(&self, r: &Run, t: f64) -> f64 {
        t + (r.at - self.start) as f64
    }

    /// Onde a luta está quando o vídeo está em `v` (ms).
    pub fn run_t(&self, r: &Run, v: f64) -> f64 {
        v - (r.at - self.start) as f64
    }
}

/// Os vídeos já escolhidos, pela identidade da luta. `None`: a pessoa tirou.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(transparent)]
pub struct Films(BTreeMap<String, Option<Film>>);

impl Films {
    pub fn load(data_dir: &Path) -> Films {
        read_json(&crate::overlay::dir(data_dir).join(FILE)).unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> Result<()> {
        write_json(&crate::overlay::dir(data_dir).join(FILE), self)
    }

    pub fn set(&mut self, id: &str, f: Option<Film>) {
        self.0.insert(id.to_owned(), f);
    }

    /// O vídeo da luta. O mesmo arquivo serve a todas as que caem dentro dele, inclusive a que
    /// acabou de ser cortada de outra.
    pub fn of(&self, r: &Run) -> Option<&Film> {
        if let Some(f) = self.0.get(&r.id) {
            return f.as_ref();
        }
        self.0.values().flatten().find(|f| r.at > 0 && f.start <= r.at && r.at < f.start + f.ms)
    }
}

/// Uma gravação que o log do OBS conta.
#[derive(Clone, PartialEq, Debug)]
pub struct Take {
    pub path: PathBuf,
    /// Unix ms.
    pub start: i64,
    /// `None`: o log acabou antes (o OBS ainda grava, ou caiu).
    pub end: Option<i64>,
}

/// Dias desde 1970 de uma data.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Data e hora do relógio da parede, em ms, sem fuso.
pub fn civil(y: i64, m: i64, d: i64, h: i64, min: i64, s: i64) -> i64 {
    days(y, m, d) * DAY + ((h * 60 + min) * 60 + s) * 1_000
}

/// A primeira data com hora num nome ("2026-12-27 12-03-24", "2026.12.27 - 12.03.24.05"), sem fuso.
fn named(name: &str) -> Option<i64> {
    let b = name.as_bytes();
    (0..b.len().saturating_sub(18)).find_map(|i| {
        if i > 0 && b[i - 1].is_ascii_digit() {
            return None;
        }
        let mut n = Vec::with_capacity(6);
        let mut k = i;
        for len in [4, 2, 2, 2, 2, 2] {
            // Um separador de até três sinais entre os números.
            let from = k;
            while !n.is_empty() && k < b.len() && k - from < 3 && !b[k].is_ascii_digit() {
                k += 1;
            }
            if !n.is_empty() && k == from {
                return None;
            }
            let d = b.get(k..k + len).filter(|d| d.iter().all(u8::is_ascii_digit))?;
            n.push(d.iter().fold(0i64, |a, c| a * 10 + (c - b'0') as i64));
            k += len;
        }
        let ok = (2000..2100).contains(&n[0]) && (1..=12).contains(&n[1]) && (1..=31).contains(&n[2]) && n[3] < 24 && n[4] < 60 && n[5] < 60;
        ok.then(|| civil(n[0], n[1], n[2], n[3], n[4], n[5]))
    })
}

/// As gravações de um log do OBS. Ele só traz a hora: o dia vem do nome do arquivo (`first`, sem
/// fuso) e vira quando a hora volta para trás. Os instantes saem sem fuso.
fn takes(log: &str, first: i64) -> Vec<Take> {
    let mut out: Vec<Take> = Vec::new();
    let (mut day, mut last) = (first.div_euclid(DAY) * DAY, first.rem_euclid(DAY));
    let mut open = false;
    // O que já apareceu de uma gravação cujo par ainda não veio.
    let (mut path, mut start): (Option<(PathBuf, i64)>, Option<i64>) = (None, None);
    for l in log.lines() {
        let n = |r: std::ops::Range<usize>| l.get(r)?.parse::<i64>().ok();
        let (Some(h), Some(m), Some(s), Some(ms)) = (n(0..2), n(3..5), n(6..8), n(9..12)) else { continue };
        let of_day = ((h * 60 + m) * 60 + s) * 1_000 + ms;
        // O relógio pode ser acertado alguns segundos para trás; meia-noite volta o dia quase todo.
        if of_day < last - DAY / 2 {
            day += DAY;
        }
        last = of_day;
        let t = day + of_day;
        if l.contains("==== Recording Start") {
            (start, open) = (Some(t), true);
        } else if l.contains("==== Recording Stop") {
            if let Some(x) = out.last_mut().filter(|x| x.end.is_none()) {
                x.end = Some(t);
            }
            (path, start, open) = (None, None, false);
            continue;
        } else if let Some(p) = written(l) {
            if open && start.is_none() {
                // Já gravando e abriu outro arquivo: o OBS dividiu a gravação.
                if let Some(x) = out.last_mut() {
                    x.end = Some(t);
                }
                out.push(Take { path: p, start: t, end: None });
                continue;
            }
            path = Some((p, t));
        } else {
            continue;
        }
        if let (Some((p, a)), Some(b)) = (&path, start) {
            if (a - b).abs() < TOGETHER {
                out.push(Take { path: p.clone(), start: b, end: None });
                (path, start) = (None, None);
            }
        }
    }
    out
}

/// "Writing file 'C:/…/x.mkv'..." ou "Writing Hybrid MP4/MOV file '…'...".
fn written(l: &str) -> Option<PathBuf> {
    let rest = &l[l.find("Writing ")?..];
    let rest = &rest[rest.find("file '")? + 6..];
    Some(PathBuf::from(&rest[..rest.rfind('\'')?])).filter(|p| p.is_absolute())
}

/// As gravações dos logs do OBS, da mais nova para a mais antiga. `offset`: quanto o relógio da
/// parede está à frente do UTC (ms) num instante.
pub fn obs_takes(logs: &Path, offset: impl Fn(i64) -> i64) -> Vec<Take> {
    let Ok(list) = std::fs::read_dir(logs) else { return Vec::new() };
    let mut files: Vec<_> = list
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let small = e.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX_LOG);
            (small && name.ends_with(".txt")).then(|| Some((named(&name)?, e.path())))?
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    let mut out: Vec<Take> = Vec::new();
    for (first, p) in files.into_iter().take(LOGS) {
        let Ok(bytes) = std::fs::read(&p) else { continue };
        for mut t in takes(&String::from_utf8_lossy(&bytes), first).into_iter().rev() {
            let by = offset(t.start);
            t.start -= by;
            t.end = t.end.map(|e| e - by);
            out.push(t);
        }
    }
    out
}

/// O vídeo que o OBS gravava durante a luta, se ainda está no lugar. Convertido para MP4 (o "remux"
/// do OBS) também vale.
pub fn covering(takes: &[Take], r: &Run) -> Option<Film> {
    let end = r.at + r.ms as i64;
    takes.iter().filter(|t| r.at > 0 && t.start < end && t.end.is_none_or(|e| e > r.at)).find_map(|t| {
        let path = [t.path.clone(), t.path.with_extension("mp4")].into_iter().find(|p| p.is_file())?;
        Some(Film { path, start: t.start, ms: 0 })
    })
}

/// De onde veio o começo do vídeo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    /// Do log do OBS.
    Obs,
    /// Da data do arquivo ou do nome dele: pode errar alguns décimos.
    File,
    /// Nada bate com a luta: os dois começam juntos, e a pessoa acerta.
    Nothing,
}

/// Quando o vídeo começou. `modified`: a data do arquivo (Unix ms); `ms`: a duração.
pub fn start_of(path: &Path, modified: Option<i64>, ms: i64, r: &Run, takes: &[Take], offset: impl Fn(i64) -> i64) -> (i64, Origin) {
    let stem = path.file_stem().unwrap_or_default();
    let by_date = modified.map(|m| m - ms);
    let by_name = named(&stem.to_string_lossy()).map(|c| c - offset(c));
    // O nome trunca os segundos, e a gravação demora um pouco para engatar.
    let near = |t: &&Take| by_date.is_some_and(|d| (d - t.start).abs() < NEAR) || by_name.is_some_and(|n| (-500..NEAR).contains(&(t.start - n)));
    if let Some(t) = takes.iter().find(|t| t.path.file_stem() == Some(stem) || near(t)) {
        return (t.start, Origin::Obs);
    }
    let meets = |s: &i64| r.at > 0 && *s < r.at + r.ms as i64 && s + ms > r.at;
    let guess = match (by_date, by_name) {
        // Convertido ou baixado depois: a data já não é a da gravação.
        (Some(d), Some(n)) if (d - n).abs() > 2 * NEAR => Some(n),
        (d, n) => d.or(n),
    };
    match guess.filter(meets) {
        Some(s) => (s, Origin::File),
        None => (r.at, Origin::Nothing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
23:58:10.000: Command Line Arguments: \n\
23:59:58.934: ==== Recording Start ===============================================\n\
23:59:58.935: [mp4 output: 'simple_file_output'] Writing Hybrid MP4/MOV file 'C:/v/que tal.mp4'...\n\
00:03:01.397: Output 'simple_file_output': stopping\n\
00:03:01.399: ==== Recording Stop ================================================\n\
00:10:00.100: [ffmpeg muxer: 'adv_file_output'] Writing file 'C:/v/b.mkv'...\n\
00:10:00.300: ==== Recording Start ===============================================\n\
00:20:00.300: [ffmpeg muxer: 'adv_file_output'] Writing file 'C:/v/b (2).mkv'...\n";

    fn run(at: i64, ms: u32) -> Run {
        Run { id: format!("{at}"), at, ms, ..Run::default() }
    }

    #[test]
    #[cfg(windows)]
    fn o_log_diz_qual_video_e_quando_mesmo_virando_o_dia() {
        let d = civil(2026, 12, 27, 0, 0, 0);
        let t = takes(LOG, named("2026-12-27 23-58-10.txt").unwrap());
        let short: Vec<_> = t.iter().map(|t| (t.path.to_str().unwrap(), t.start - d, t.end.map(|e| e - d))).collect();
        assert_eq!(short, [("C:/v/que tal.mp4", DAY - 1_066, Some(DAY + 181_399)), ("C:/v/b.mkv", DAY + 600_300, Some(DAY + 1_200_300)), ("C:/v/b (2).mkv", DAY + 1_200_300, None)]);
    }

    #[test]
    fn a_data_sai_do_nome() {
        let want = civil(2026, 12, 27, 12, 3, 24);
        for n in ["2026-12-27 12-03-24", "Jogo 2026.12.27 - 12.03.24.05.DVR", "Replay_2026-12-27_12-03-24"] {
            assert_eq!(named(n), Some(want), "{n}");
        }
        for n in ["luta boa", "2026-12-27", "12345678901234567890", "2026-13-27 12-03-24", ""] {
            assert_eq!(named(n), None, "{n}");
        }
        assert_eq!(civil(1970, 1, 2, 0, 0, 1), DAY + 1_000);
        assert_eq!(civil(2024, 3, 1, 0, 0, 0) - civil(2024, 2, 28, 0, 0, 0), 2 * DAY);
    }

    #[test]
    fn o_comeco_vem_do_log_depois_do_arquivo_e_so_se_bate_com_a_luta() {
        let utc = |_| 0;
        let t0 = civil(2026, 12, 27, 12, 3, 24);
        let r = run(t0 + 23_000, 60_000);
        let file = Path::new("2026-12-27 12-03-24.mp4");
        let log = [Take { path: "outro nome.mkv".into(), start: t0 + 934, end: None }];
        // A data do arquivo erra 0,2 s; o log, não. E vale com o vídeo renomeado.
        assert_eq!(start_of(file, Some(t0 + 101_115), 100_000, &r, &log, utc), (t0 + 934, Origin::Obs));
        assert_eq!(start_of(Path::new("boa.mp4"), Some(t0 + 101_115), 100_000, &r, &log, utc), (t0 + 934, Origin::Obs));
        assert_eq!(start_of(file, Some(t0 + 101_115), 100_000, &r, &[], utc), (t0 + 1_115, Origin::File));
        // Convertido horas depois: vale o nome.
        assert_eq!(start_of(file, Some(t0 + 9_000_000), 100_000, &r, &[], utc), (t0, Origin::File));
        // De outro dia, ou uma luta sem data: começam juntos.
        assert_eq!(start_of(Path::new("x.mp4"), Some(t0 - DAY), 100_000, &r, &[], utc), (r.at, Origin::Nothing));
        assert_eq!(start_of(file, None, 100_000, &run(0, 9), &[], utc), (0, Origin::Nothing));
    }

    #[test]
    fn o_video_serve_ao_corte_e_o_que_a_pessoa_tirou_nao_volta() {
        let mut f = Films::default();
        f.set("1000", Some(Film { path: "a.mp4".into(), start: 500, ms: 10_000 }));
        assert!(f.of(&run(4_000, 100)).is_some());
        assert!(f.of(&run(20_000, 100)).is_none());
        let r = run(4_000, 100);
        f.set(&r.id, None);
        assert!(f.of(&r).is_none());
        let film = Film { path: "a.mp4".into(), start: 500, ms: 0 };
        assert_eq!((film.at(&r, 250.0), film.run_t(&r, 3_750.0)), (3_750.0, 250.0));
    }
}
