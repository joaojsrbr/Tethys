//! Lutas gravadas pelo overlay (Rotação ao vivo) e o arquivo delas, o `.tethysrun`.
//!
//! - O arquivo é um JSON compactado (gzip) com uma **lista** de lutas: exportar uma e fazer backup
//!   de todas usam o mesmo formato, e importar aceita os dois.
//! - Guarda os apertos (quando desceu, quanto durou e qual comando), não o desenho: o histórico
//!   toca tudo de novo no mesmo desenho do overlay. Comandos e botões vão pelo nome, então um
//!   arquivo de outra versão continua valendo e o que ela não conhece é ignorado.
//! - Nada pessoal: só os comandos do jogo, o time e as teclas escolhidas. Sem conta, sem UID.
//! - Arquivo de fora não é confiável: [`decode`] limita o tamanho, recalcula tudo o que dá para
//!   recalcular (duração, identidade) e nunca usa um caminho ou nome de arquivo vindo dele.
//! - No disco, uma luta por arquivo em `overlay/lutas/`. O nome vem do conteúdo
//!   ([`Run::id`]): importar a mesma luta duas vezes não duplica.

use crate::overlay::{Binds, Cmd, PadBinds, PAD_BUTTONS};
use crate::series::{self, Tap};
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// A extensão, sem o ponto.
pub const EXT: &str = "tethysrun";
const FORMAT: &str = "tethys-run";
const VERSION: u32 = 1;
const DIR: &str = "lutas";
/// A luta em andamento, gravada de tempos em tempos: se o jogo ou o PC cair, ela não se perde.
const PARTIAL: &str = ".gravando";

/// Limites de uma luta: ao gravar, ela fecha e começa outra; ao importar, o excesso sai.
pub const MAX_MS: i64 = 15 * 60_000;
pub const MAX_PRESSES: usize = 20_000;
/// Limites do arquivo: compactado e aberto.
const MAX_FILE: u64 = 64 << 20;
const MAX_OPEN: u64 = 256 << 20;
/// Letras de um nome ou de uma nota, e notas de uma luta.
pub const MAX_NAME: usize = 60;
const MAX_NOTES: usize = 200;

/// De onde veio o aperto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Src {
    /// Teclado ou mouse, já como comando.
    Key(Cmd),
    /// Botão do controle (índice em [`PAD_BUTTONS`]).
    Pad(u8),
}

impl Src {
    fn text(self) -> String {
        match self {
            Src::Key(c) => c.key().to_owned(),
            Src::Pad(b) => format!("pad:{}", PAD_BUTTONS[b as usize].0),
        }
    }

    fn parse(s: &str) -> Option<Src> {
        match s.strip_prefix("pad:") {
            Some(b) => PAD_BUTTONS.iter().position(|p| p.0 == b).map(|i| Src::Pad(i as u8)),
            None => Cmd::ALL.into_iter().find(|c| c.key() == s).map(Src::Key),
        }
    }
}

/// Um aperto: quando desceu (ms desde o começo da luta) e quanto durou.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Press {
    pub t: u32,
    pub ms: u32,
    pub src: Src,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Run {
    /// Identidade pelo conteúdo (o nome não conta): preenchida por [`Run::seal`].
    pub id: String,
    /// O nome dado no histórico (vazio = a data).
    pub name: String,
    /// Quando começou (Unix ms).
    pub at: i64,
    pub ms: u32,
    /// Quem estava em campo no começo.
    pub slot: Option<u8>,
    /// As vagas 1, 2 e 3 (0 = vazia) e os nomes, para quando a biblioteca não tiver alguém.
    pub team: [u32; 3],
    pub names: [String; 3],
    pub binds: Binds,
    pub pad: PadBinds,
    pub presses: Vec<Press>,
    /// Anotações da pessoa, em ordem: (ms, texto).
    pub notes: Vec<(u32, String)>,
}

/// Como a luta vai no arquivo.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Raw {
    name: String,
    at: i64,
    slot: Option<u8>,
    team: [u32; 3],
    names: [String; 3],
    binds: Option<Binds>,
    pad: Option<PadBinds>,
    /// (início, duração, comando)
    presses: Vec<(i64, i64, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    notes: Vec<(i64, String)>,
}

#[derive(Serialize, Deserialize)]
struct File<T> {
    format: String,
    version: u32,
    runs: Vec<T>,
}

/// Comando que conta como ação (o movimento, a mira e a ferramenta, não).
pub fn acts(c: Cmd) -> bool {
    combat(c) || matches!(c, Cmd::Evade | Cmd::Evade2 | Cmd::Jump)
}

/// Comando de luta: é o que começa uma gravação e a mantém aberta.
pub fn combat(c: Cmd) -> bool {
    c == Cmd::Attack || ability(c)
}

/// Comando que não se usa em menu nem clicando à toa.
fn ability(c: Cmd) -> bool {
    matches!(c, Cmd::Slot1 | Cmd::Slot2 | Cmd::Slot3 | Cmd::Echo | Cmd::Resonance | Cmd::Liberation | Cmd::Break)
}

/// Troca para a vaga (0–2).
pub fn slot_of(c: Cmd) -> Option<u8> {
    match c {
        Cmd::Slot1 => Some(0),
        Cmd::Slot2 => Some(1),
        Cmd::Slot3 => Some(2),
        _ => None,
    }
}

/// Texto de fora: uma linha, sem caracteres de controle, de tamanho limitado.
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect::<String>().trim().to_owned()
}

impl Run {
    /// O comando de um aperto (`None`: botão do controle sem comando escolhido).
    pub fn cmd(&self, s: Src) -> Option<Cmd> {
        match s {
            Src::Key(c) => Some(c),
            Src::Pad(b) => self.pad.cmd(b as usize),
        }
    }

    /// Aperto de luta. Sem nenhum botão do controle conhecido, todos contam.
    pub fn is_combat(&self, s: Src) -> bool {
        match self.cmd(s) {
            Some(c) => combat(c),
            None => self.pad == PadBinds::default(),
        }
    }

    /// Põe em ordem, corta o que veio depois do último golpe e calcula a duração e a identidade.
    /// `None` se não sobrou nenhum golpe.
    pub fn seal(mut self) -> Option<Run> {
        self.name = clean(&self.name);
        for n in &mut self.names {
            *n = clean(n);
        }
        self.slot = self.slot.filter(|s| *s < 3);
        self.presses.sort_by_key(|p| p.t);
        self.presses.truncate(MAX_PRESSES);
        let zero = self.presses.first()?.t;
        for p in &mut self.presses {
            p.t -= zero;
        }
        self.presses.retain(|p| (p.t as i64) < MAX_MS);
        let end = self.presses.iter().filter(|p| self.is_combat(p.src)).map(|p| (p.t as i64 + p.ms.max(1) as i64).min(MAX_MS) as u32).max()?;
        self.presses.retain(|p| p.t < end);
        for p in &mut self.presses {
            p.ms = p.ms.clamp(1, end - p.t);
        }
        self.notes = self.notes.iter().filter(|n| n.0 >= zero && n.0 - zero <= end).map(|n| (n.0 - zero, clean(&n.1))).filter(|n| !n.1.is_empty()).take(MAX_NOTES).collect();
        self.notes.sort_by_key(|n| n.0);
        self.ms = end;
        self.id = self.hash();
        Some(self)
    }

    /// Só o trecho de `from` a `to` (ms), como uma luta nova. `None` se não há golpe nele.
    pub fn cut(&self, from: u32, to: u32) -> Option<Run> {
        let slot = self.presses.iter().take_while(|p| p.t < from).filter_map(|p| slot_of(self.cmd(p.src)?)).last().or(self.slot);
        let first = self.presses.iter().find(|p| p.t >= from)?.t;
        let mut r = Run { slot, at: if self.at > 0 { self.at + first as i64 } else { 0 }, ..self.clone() };
        r.presses.retain(|p| p.t >= from && p.t < to);
        for p in &mut r.presses {
            p.ms = p.ms.min(to - p.t);
        }
        // Uma nota logo antes do primeiro golpe fica nele.
        r.notes.retain(|n| n.0 >= from && n.0 <= to);
        for n in &mut r.notes {
            n.0 = n.0.max(first);
        }
        r.seal()
    }

    fn hash(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(format!("{}|{:?}|{:?}", self.at, self.slot, self.team));
        for p in &self.presses {
            h.update(format!("|{},{},{}", p.t, p.ms, p.src.text()));
        }
        h.finalize().iter().take(10).map(|b| format!("{b:02x}")).collect()
    }

    /// Vale guardar: cliques no menu e dois golpes soltos no mapa não são uma luta.
    pub fn worth(&self) -> bool {
        let known = |p: &&Press| self.cmd(p.src).is_none_or(acts);
        let real = |p: &Press| self.cmd(p.src).map_or(self.is_combat(p.src), ability);
        self.ms >= 5_000 && self.presses.iter().filter(known).count() >= 8 && self.presses.iter().any(real)
    }

    fn raw(&self) -> Raw {
        Raw {
            name: self.name.clone(),
            at: self.at,
            slot: self.slot,
            team: self.team,
            names: self.names.clone(),
            binds: Some(self.binds),
            pad: Some(self.pad),
            presses: self.presses.iter().map(|p| (p.t as i64, p.ms as i64, p.src.text())).collect(),
            notes: self.notes.iter().map(|n| (n.0 as i64, n.1.clone())).collect(),
        }
    }

    fn from_raw(r: Raw) -> Option<Run> {
        let ms = |v: i64| v.clamp(0, MAX_MS) as u32;
        Run {
            name: r.name,
            // Data impossível (arquivo mexido) vira "sem data".
            at: if (0..=4_102_444_800_000).contains(&r.at) { r.at } else { 0 },
            slot: r.slot,
            team: r.team,
            names: r.names,
            binds: r.binds.unwrap_or_default(),
            pad: r.pad.unwrap_or_default(),
            presses: r.presses.iter().filter(|p| (0..MAX_MS).contains(&p.0)).filter_map(|(t, d, s)| Some(Press { t: ms(*t), ms: ms(*d), src: Src::parse(s)? })).collect(),
            notes: r.notes.into_iter().map(|(t, s)| (ms(t), s)).collect(),
            ..Run::default()
        }
        .seal()
    }

    /// A luta como receita: uma linha por entrada em campo, com os comandos na ordem em que
    /// começaram. Andar, mirar e a própria tecla da troca ficam de fora.
    pub fn recipe(&self) -> Vec<Entry> {
        let mut out = vec![Entry { from: 0, to: self.ms, slot: self.slot, moves: Vec::new() }];
        let (mut taps, mut cmds, mut entry) = (Vec::new(), Vec::new(), Vec::new());
        for p in &self.presses {
            let Some(c) = self.cmd(p.src).filter(|c| acts(*c)) else { continue };
            if let Some(to) = slot_of(c) {
                let now = out.last_mut().expect("nunca vazia");
                if Some(to) != now.slot {
                    now.to = p.t;
                    out.push(Entry { from: p.t, to: self.ms, slot: Some(to), moves: Vec::new() });
                }
                continue;
            }
            // As duas teclas de esquiva são o mesmo comando.
            let c = if c == Cmd::Evade2 { Cmd::Evade } else { c };
            taps.push(Tap { key: c as usize, window: series::window(Some(c)), slot: out.last().and_then(|e| e.slot), t: p.t as i64, end: (p.t + p.ms) as i64 });
            cmds.push(c);
            entry.push(out.len() - 1);
        }
        for s in series::group(taps) {
            let c = cmds[s.first];
            let hold = if s.hold { (s.end - s.t0()) as u32 } else { 0 };
            let n = if matches!(c, Cmd::Attack | Cmd::Evade | Cmd::Jump) { s.n() } else { 1 };
            let moves = &mut out[entry[s.first]].moves;
            match moves.last_mut() {
                // Um fôlego no meio do combo não começa outro.
                Some(m) if m.cmd == c && c == Cmd::Attack && m.hold == 0 && hold == 0 => m.n += n,
                _ => moves.push(Move { cmd: c, n, hold, t: s.t0() as u32 }),
            }
        }
        out.retain(|e| e.to > e.from);
        out
    }

    pub fn stats(&self) -> Stats {
        let mut s = Stats::default();
        let mut slot = self.slot;
        let mut from = 0;
        // (início, fim) da ação anterior.
        let mut last: Option<(u32, u32)> = None;
        let (mut taps, mut cmds) = (Vec::new(), Vec::new());
        for p in &self.presses {
            let cmd = self.cmd(p.src);
            if let Some(to) = cmd.and_then(slot_of).filter(|to| Some(*to) != slot) {
                s.spans.push((from, p.t, slot));
                (from, slot) = (p.t, Some(to));
                s.switches += 1;
            }
            if !cmd.map_or(self.is_combat(p.src), acts) {
                continue;
            }
            let key = match (cmd, p.src) {
                (Some(c), _) | (None, Src::Key(c)) => c as usize,
                (None, Src::Pad(b)) => Cmd::N + b as usize,
            };
            taps.push(Tap { key, window: series::window(cmd), slot, t: p.t as i64, end: (p.t + p.ms) as i64 });
            cmds.push(cmd);
            if let Some((_, t1)) = last {
                let pause = p.t.saturating_sub(t1);
                if pause > s.pause.map_or(0, |x| x.1) {
                    s.pause = Some((t1, pause));
                }
            }
            last = Some((p.t, (p.t + p.ms).max(last.map_or(0, |l| l.1))));
        }
        s.spans.push((from, self.ms, slot));
        s.spans.retain(|x| x.1 > x.0);
        for (a, b, n) in &s.spans {
            if let Some(n) = n {
                s.field[*n as usize] += b - a;
            }
        }
        s.taps = taps.len() as u32;
        let all = series::group(taps);
        s.commands = all.len() as u32;
        for x in &all {
            let (Some(c), Some(n)) = (cmds[x.first], x.slot) else { continue };
            if let Some(k) = Stats::COUNTED.iter().position(|y| *y == c) {
                s.uses[n as usize][k] += 1;
                s.tapped[n as usize][k] += x.n();
                s.held[n as usize][k] += x.hold as u32;
            }
        }
        if let [first, .., last] = all.as_slice() {
            s.gap = Some(((last.t0() - first.t0()) / (all.len() as i64 - 1)) as u32);
        }
        s.laps = laps(&s.spans, self.ms);
        s
    }
}

/// Um comando da receita.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move {
    pub cmd: Cmd,
    /// Golpes ou esquivas seguidas. Nos comandos com recarga, sempre 1: o resto é insistência.
    pub n: u32,
    /// Quanto ficou segurado (ms; 0 = só um toque).
    pub hold: u32,
    pub t: u32,
}

/// Uma entrada em campo, com o que a pessoa fez nela.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub from: u32,
    pub to: u32,
    pub slot: Option<u8>,
    pub moves: Vec<Move>,
}

/// Uma volta fecha quando quem abriu a rotação volta a campo depois de todos terem jogado. Entradas
/// rápidas no meio (dar um golpe e sair) não fecham volta.
fn laps(spans: &[(u32, u32, Option<u8>)], end: u32) -> Vec<Lap> {
    let mut all = [false; 3];
    for s in spans.iter().filter_map(|s| s.2) {
        all[s as usize] = true;
    }
    let Some((from, _, Some(lead))) = spans.iter().find(|s| s.2.is_some()) else { return Vec::new() };
    let mut out = Vec::new();
    let (mut from, mut seen) = (*from, [false; 3]);
    for (t, _, slot) in spans {
        let Some(slot) = slot else { continue };
        if slot == lead && seen == all && all.iter().filter(|x| **x).count() > 1 {
            out.push(Lap { from, to: *t, whole: true });
            (from, seen) = (*t, [false; 3]);
        }
        seen[*slot as usize] = true;
    }
    if out.is_empty() {
        return out;
    }
    out.push(Lap { from, to: end, whole: false });
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lap {
    pub from: u32,
    pub to: u32,
    /// A última fica aberta: a luta acabou antes de ela fechar.
    pub whole: bool,
}

/// Os números de uma luta.
#[derive(Clone, Default, Debug)]
pub struct Stats {
    /// Comandos dados: toques seguidos do mesmo são um só ([`crate::series`]).
    pub commands: u32,
    /// Cada vez que uma tecla de ação desceu.
    pub taps: u32,
    pub switches: u32,
    /// Do começo de um comando ao do próximo, em média (ms).
    pub gap: Option<u32>,
    /// O maior tempo sem nenhuma ação: (quando começou, quanto durou).
    pub pause: Option<(u32, u32)>,
    /// Tempo em campo de cada vaga (ms).
    pub field: [u32; 3],
    /// Quantas vezes cada vaga deu cada comando de [`Stats::COUNTED`], quantas delas segurando, e
    /// em quantos toques.
    pub uses: [[u32; 5]; 3],
    pub held: [[u32; 5]; 3],
    pub tapped: [[u32; 5]; 3],
    /// Quem estava em campo: (de, até, vaga).
    pub spans: Vec<(u32, u32, Option<u8>)>,
    /// As voltas da rotação (vazio: nenhuma chegou a fechar).
    pub laps: Vec<Lap>,
}

impl Stats {
    pub const COUNTED: [Cmd; 5] = [Cmd::Attack, Cmd::Resonance, Cmd::Liberation, Cmd::Echo, Cmd::Break];
}

// ---------------------------------------------------------------------------
// O arquivo
// ---------------------------------------------------------------------------

pub fn encode<'a>(runs: impl IntoIterator<Item = &'a Run>) -> Result<Vec<u8>> {
    let file = File { format: FORMAT.into(), version: VERSION, runs: runs.into_iter().map(Run::raw).collect() };
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&serde_json::to_vec(&file)?)?;
    let out = gz.finish()?;
    ensure!(out.len() as u64 <= MAX_FILE, "lutas demais para um arquivo só");
    Ok(out)
}

/// As lutas do arquivo e quantas não deu para ler.
pub fn decode(bytes: &[u8]) -> Result<(Vec<Run>, usize)> {
    let gz = flate2::read::GzDecoder::new(bytes).take(MAX_OPEN);
    let file: File<serde_json::Value> = serde_json::from_reader(std::io::BufReader::new(gz)).map_err(|_| anyhow!("não é um arquivo .{EXT} ou está incompleto"))?;
    ensure!(file.format == FORMAT, "não é um arquivo .{EXT}");
    if file.version > VERSION {
        bail!("foi feito numa versão mais nova do TETHYS: atualize o app");
    }
    let total = file.runs.len();
    let runs: Vec<Run> = file.runs.into_iter().filter_map(|v| Run::from_raw(serde_json::from_value(v).ok()?)).collect();
    let bad = total - runs.len();
    Ok((runs, bad))
}

fn read_file(path: &Path) -> Result<(Vec<Run>, usize)> {
    let size = std::fs::metadata(path)?.len();
    ensure!(size <= MAX_FILE, "é grande demais para ser um .{EXT}");
    decode(&std::fs::read(path)?)
}

/// Grava inteiro de uma vez: um arquivo pela metade nunca toma o lugar do bom.
fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

pub fn export(path: &Path, runs: &[&Run]) -> Result<()> {
    write_file(path, &encode(runs.iter().copied())?).with_context(|| format!("gravando {}", path.display()))
}

// ---------------------------------------------------------------------------
// O histórico no disco
// ---------------------------------------------------------------------------

pub fn dir(data_dir: &Path) -> PathBuf {
    crate::overlay::dir(data_dir).join(DIR)
}

fn path_of(data_dir: &Path, id: &str) -> PathBuf {
    dir(data_dir).join(format!("{id}.{EXT}"))
}

/// Guarda (ou regrava, com o nome novo).
pub fn save(data_dir: &Path, r: &Run) -> Result<()> {
    write_file(&path_of(data_dir, &r.id), &encode([r])?)
}

pub fn remove(data_dir: &Path, id: &str) -> Result<()> {
    Ok(std::fs::remove_file(path_of(data_dir, id))?)
}

/// Os arquivos do histórico, com a data de cada um: serve para reler só o que mudou.
pub fn files(data_dir: &Path) -> Vec<(PathBuf, std::time::SystemTime)> {
    let Ok(list) = std::fs::read_dir(dir(data_dir)) else { return Vec::new() };
    let mut out: Vec<_> = list
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == EXT))
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.modified().ok()?)))
        .collect();
    out.sort();
    out
}

/// Uma luta do histórico (`None`: arquivo estragado).
pub fn load(path: &Path) -> Option<Run> {
    read_file(path).ok()?.0.into_iter().next()
}

#[derive(Default, Clone, Debug)]
pub struct Imported {
    /// As que entraram agora.
    pub added: Vec<String>,
    /// As que já estavam no histórico (ficam como estão, com o nome dado aqui).
    pub known: Vec<String>,
    pub bad: usize,
}

pub fn import(data_dir: &Path, path: &Path) -> Result<Imported> {
    let (runs, bad) = read_file(path)?;
    let mut out = Imported { bad, ..Imported::default() };
    for r in runs {
        if path_of(data_dir, &r.id).exists() {
            out.known.push(r.id);
        } else {
            save(data_dir, &r)?;
            out.added.push(r.id);
        }
    }
    Ok(out)
}

pub fn save_partial(data_dir: &Path, r: &Run) -> Result<()> {
    write_file(&dir(data_dir).join(PARTIAL), &encode([r])?)
}

pub fn clear_partial(data_dir: &Path) {
    let _ = std::fs::remove_file(dir(data_dir).join(PARTIAL));
}

/// Uma gravação que não chegou a fechar (o PC ou o overlay caiu) entra no histórico, se está parada
/// há `idle`. Só com o overlay fechado: com ele aberto, o arquivo é da luta em andamento.
pub fn recover(data_dir: &Path, idle: std::time::Duration) {
    let path = dir(data_dir).join(PARTIAL);
    let Ok(saved) = std::fs::metadata(&path).and_then(|m| m.modified()) else { return };
    if !idle.is_zero() && saved.elapsed().is_ok_and(|e| e < idle) {
        return;
    }
    if let Some(r) = load(&path).filter(Run::worth) {
        if save(data_dir, &r).is_err() {
            return;
        }
    }
    clear_partial(data_dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fight() -> Run {
        let keys = [Cmd::Attack, Cmd::Resonance, Cmd::Slot2, Cmd::Attack, Cmd::Liberation, Cmd::Slot2, Cmd::Echo, Cmd::Attack];
        let mut presses: Vec<Press> = keys.iter().enumerate().map(|(i, c)| Press { t: 100 + i as u32 * 1_000, ms: 80, src: Src::Key(*c) }).collect();
        presses.push(Press { t: 90_000, ms: 500, src: Src::Key(Cmd::Up) });
        Run { at: 1_700_000_000_000, slot: Some(0), team: [1, 2, 3], presses, ..Run::default() }.seal().unwrap()
    }

    #[test]
    fn a_receita_tem_uma_linha_por_entrada_em_campo() {
        let k = |t, ms, c| Press { t, ms, src: Src::Key(c) };
        let r = Run {
            slot: Some(0),
            presses: vec![
                k(0, 80, Cmd::Attack),
                k(200, 80, Cmd::Attack),
                // Insistiu na habilidade enquanto atacava.
                k(300, 80, Cmd::Resonance),
                k(400, 80, Cmd::Attack),
                k(500, 80, Cmd::Resonance),
                // Respirou e continuou batendo; depois segurou.
                k(1_200, 80, Cmd::Attack),
                k(1_600, 700, Cmd::Attack),
                k(2_000, 80, Cmd::Up),
                // A tecla de quem já está em campo não é uma entrada.
                k(2_500, 80, Cmd::Slot1),
                k(3_000, 80, Cmd::Slot2),
                k(3_200, 80, Cmd::Evade),
                k(3_400, 80, Cmd::Evade2),
                k(4_000, 80, Cmd::Slot1),
                k(4_100, 80, Cmd::Liberation),
            ],
            ..Run::default()
        }
        .seal()
        .unwrap();
        let m = |cmd, n, hold, t| Move { cmd, n, hold, t };
        let want = [
            (0, 3_000, Some(0), vec![m(Cmd::Attack, 3, 0, 0), m(Cmd::Resonance, 1, 0, 300), m(Cmd::Attack, 1, 0, 1_200), m(Cmd::Attack, 1, 700, 1_600)]),
            (3_000, 4_000, Some(1), vec![m(Cmd::Evade, 2, 0, 3_200)]),
            (4_000, 4_180, Some(0), vec![m(Cmd::Liberation, 1, 0, 4_100)]),
        ];
        let got: Vec<_> = r.recipe().into_iter().map(|e| (e.from, e.to, e.slot, e.moves)).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn vai_e_volta_igual_e_sem_a_sobra() {
        let r = fight();
        assert_eq!((r.presses[0].t, r.ms, r.presses.len()), (0, 7_080, 8));
        assert!(r.worth());
        let (back, bad) = decode(&encode([&r]).unwrap()).unwrap();
        assert_eq!((back, bad), (vec![r], 0));
    }

    #[test]
    fn numeros_da_luta() {
        let s = fight().stats();
        assert_eq!((s.commands, s.switches, s.gap), (8, 1, Some(1_000)));
        assert_eq!(s.field, [2_000, 5_080, 0]);
        assert_eq!(s.uses[1], [2, 0, 1, 1, 0]);
        assert_eq!(s.pause, Some((80, 920)));
    }

    /// Quem joga rápido: a Liberação insistida no meio do ataque é uma Liberação.
    #[test]
    fn insistir_na_tecla_nao_e_usar_de_novo() {
        let hit = |t: u32, c: Cmd| Press { t, ms: 80, src: Src::Key(c) };
        let mut presses: Vec<Press> = (0..30).map(|i| hit(i * 170, Cmd::Attack)).collect();
        presses.extend((0..8).map(|i| hit(1_000 + i * 200, Cmd::Liberation)));
        presses.push(hit(9_000, Cmd::Liberation));
        let s = Run { slot: Some(0), presses, ..Run::default() }.seal().unwrap().stats();
        assert_eq!((s.commands, s.taps), (3, 39));
        assert_eq!((s.uses[0], s.tapped[0]), ([1, 0, 2, 0, 0], [30, 0, 9, 0, 0]));
    }

    #[test]
    fn voltas_corte_e_notas() {
        let keys = [(0, Cmd::Attack), (2_000, Cmd::Slot2), (4_000, Cmd::Slot3), (5_000, Cmd::Slot2), (6_000, Cmd::Slot1), (8_000, Cmd::Slot2), (9_000, Cmd::Slot1), (10_000, Cmd::Slot3), (12_000, Cmd::Slot1), (13_000, Cmd::Attack)];
        let presses = keys.iter().map(|(t, c)| Press { t: *t, ms: 80, src: Src::Key(*c) }).collect();
        let r = Run { at: 1_000, slot: Some(0), presses, notes: vec![(9_500, "aqui".into()), (99_000, "fora".into())], ..Run::default() }.seal().unwrap();
        // A volta rápida do 1 aos 9 s não fecha: o 3 ainda não tinha jogado.
        let l: Vec<_> = r.stats().laps.iter().map(|l| (l.from, l.to, l.whole)).collect();
        assert_eq!(l, vec![(0, 6_000, true), (6_000, 12_000, true), (12_000, 13_080, false)]);
        let c = r.cut(7_000, 12_000).unwrap();
        assert_eq!((c.slot, c.at, c.presses.len(), c.presses[0].t), (Some(0), 9_000, 3, 0));
        assert_eq!(c.notes, vec![(1_500, "aqui".to_owned())]);
        assert_ne!(c.id, r.id);
        assert_eq!(decode(&encode([&r]).unwrap()).unwrap().0, vec![r]);
    }

    #[test]
    fn arquivo_estranho_nao_derruba() {
        assert!(decode(b"oi").is_err());
        let pack = |s: &str| {
            let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            gz.write_all(s.as_bytes()).unwrap();
            gz.finish().unwrap()
        };
        assert!(decode(&pack(r#"{"format":"tethys-run","version":99,"runs":[]}"#)).is_err());
        assert!(decode(&pack(r#"{"format":"outro","version":1,"runs":[]}"#)).is_err());
        // Tempos absurdos, comando desconhecido e uma luta que não é luta.
        let (runs, bad) = decode(&pack(r#"{"format":"tethys-run","version":1,"runs":[3,{"slot":9,"at":-5,"presses":[[-4,1,"attack"],[10,99999999999,"attack"],[20,5,"pulo-duplo"]]}]}"#)).unwrap();
        assert_eq!((runs.len(), bad), (1, 1));
        assert_eq!((runs[0].slot, runs[0].at, runs[0].presses.len()), (None, 0, 1));
        assert_eq!(runs[0].ms as i64, MAX_MS);
    }
}
