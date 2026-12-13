//! Histórico de Convene (convocações) da conta.
//!
//! Acha a URL do histórico no log do jogo, busca os registros na API oficial e guarda tudo no
//! `conta.db` (o banco da conta, separado do cache da biblioteca; veja `account.rs`), **somando**
//! ao que já existe e com uma cópia em `backups/` antes de cada importação. Porta para Rust a lógica do Sonalith
//! (`internal/sources/convene`, `internal/usecase/convene_history.go`). A leitura do log segue o
//! `import.ps1` do wuwatracker (GPL-3.0) só como referência; o código não é copiado.
//!
//! ```text
//! convene_profile   conta (player_id) → servidor, região, idioma, datas de importação
//! convene_pool      banners da conta (tipo → nome oficial, pity máximo, ordem)
//! convene_pull      um tiro por linha; impressão digital UNIQUE (reimportar não duplica)
//! convene_import    cada importação (origem, novos, repetidos, banners com registros)
//! ```
//!
//! **O histórico só cresce.** A API devolve só o período recente; o que já foi importado fica
//! para a pessoa consultar depois. Por isso estas tabelas ficam em outro arquivo, fora do
//! esquema versionado de `db.rs` (que recria a biblioteca quando o esquema muda): são criadas com
//! `IF NOT EXISTS`, o sync da biblioteca nunca as toca e nada neste módulo apaga tiros. A URL (com o token
//! `record_id`) nunca é guardada.

#[cfg(test)]
use crate::db;
use anyhow::{anyhow, bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use crate::http::Http;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use web_time::{SystemTime, UNIX_EPOCH};

/// Só o fim do log é lido: a URL mais recente está lá, e o log pode ter centenas de MB.
pub const MAX_LOG_TAIL: u64 = 16 << 20;
const MAX_RESPONSE: u64 = 16 << 20;
const MAX_CATALOG: u64 = 1 << 20;
/// Banners consultados ao mesmo tempo.
const CONCURRENCY: usize = 4;
/// Pity máximo da 4★ em todos os banners.
pub const PITY4: u32 = 10;

/// 5★ do banner permanente de Ressonantes, pelo id da biblioteca: Lingyang, Encore, Calcharo,
/// Jianxin e Verina. Vir uma delas num banner com 50/50 = 50/50 perdido.
/// Conferido no primeiro import real (2026-12-09): o `resourceId` da API é o id da biblioteca, e
/// Lingyang, Jianxin e Verina vieram como perdas seguidas de garantidas. O nome também vale (é
/// igual em PT e EN), caso um id mude.
pub const STANDARD_FIVE_STARS: [(&str, &str); 5] =
    [("1104", "lingyang"), ("1203", "encore"), ("1301", "calcharo"), ("1405", "jianxin"), ("1503", "verina")];

/// Banners com 50/50 contra as 5★ padrão: destaque de Ressonantes (1) e Colaboração de
/// Ressonantes (10, onde a Verina saiu no import real). A garantia conta por banner.
/// Reverberação (12) e Nova Viagem (8) ficam de fora até haver um caso real.
pub const FIFTY_FIFTY_POOLS: [u32; 2] = [1, 10];

// ---------------------------------------------------------------------------
// URL do histórico
// ---------------------------------------------------------------------------

/// Hosts aceitos para a URL do histórico. Qualquer outro é recusado, para o token nunca ir a
/// outro lugar.
const HISTORY_HOSTS: [&str; 4] =
    ["aki-gm-resources.aki-game.net", "aki-gm-resources-oversea.aki-game.net", "aki-gm-resources.aki-game.com", "aki-gm-resources-oversea.aki-game.com"];

/// Parâmetros da URL do histórico. O `record_id` é um token: só vive durante a importação.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    pub player_id: String,
    pub server_id: String,
    pub resource_id: String,
    record_id: String,
    pub lang: String,
    /// `global` (host `.net`) ou `cn` (host `.com`).
    pub region: &'static str,
    endpoint: String,
    locale_base: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("player_id", &mask_id(&self.player_id))
            .field("server_id", &self.server_id)
            .field("lang", &self.lang)
            .field("region", &self.region)
            .field("record_id", &"<token>")
            .finish()
    }
}

/// Lê e valida a URL do histórico (colada ou achada no log).
pub fn parse_history_url(raw: &str) -> Result<Credentials> {
    let raw = raw.trim();
    let rest = raw
        .get(..8)
        .filter(|s| s.eq_ignore_ascii_case("https://"))
        .map(|_| &raw[8..])
        .ok_or_else(|| anyhow!("a URL precisa começar com https:// e ser do histórico oficial de Wuthering Waves"))?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..host_end].to_ascii_lowercase();
    ensure!(HISTORY_HOSTS.contains(&host.as_str()), "a URL precisa ser do histórico oficial de Wuthering Waves");
    let tail = &rest[host_end..];
    // Os parâmetros ficam no fragmento (`#/record?…`); URLs antigas os trazem na query.
    let query = match tail.split_once('#') {
        Some((_, frag)) if frag.contains('?') => frag.split_once('?').map_or("", |(_, q)| q),
        Some((before, _)) => before.split_once('?').map_or("", |(_, q)| q),
        None => tail.split_once('?').map_or("", |(_, q)| q),
    };
    let mut params = BTreeMap::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        // Como `url.ParseQuery` do Go: vale a primeira ocorrência.
        params.entry(percent_decode(k)?).or_insert(percent_decode(v)?.trim().to_string());
    }
    let get = |k: &str| params.get(k).cloned().unwrap_or_default();
    let (player_id, server_id, resource_id, record_id) = (get("player_id"), get("svr_id"), get("resources_id"), get("record_id"));
    let lang = Some(get("lang")).filter(|l| !l.is_empty()).unwrap_or_else(|| "pt".into());
    ensure!(
        !player_id.is_empty() && !server_id.is_empty() && !resource_id.is_empty() && !record_id.is_empty(),
        "a URL não contém player_id, svr_id, resources_id e record_id"
    );
    ensure!(
        player_id.len() <= 64 && server_id.len() <= 64 && resource_id.len() <= 128 && record_id.len() <= 1024 && lang.len() <= 16,
        "a URL do histórico tem parâmetros fora do limite"
    );
    let cn = host.ends_with(".com");
    Ok(Credentials {
        player_id,
        server_id,
        resource_id,
        record_id,
        lang,
        region: if cn { "cn" } else { "global" },
        endpoint: format!("https://gmserver-api.aki-game2.{}/gacha/record/query", if cn { "com" } else { "net" }),
        locale_base: format!("https://{host}/aki/gacha/locales/"),
    })
}

fn percent_decode(s: &str) -> Result<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).map_err(|_| anyhow!("parâmetros da URL do histórico inválidos"))
}

/// Conta mascarada para mostrar: `712345612` → `7••••12`.
pub fn mask_id(id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if chars.len() <= 3 {
        return "•".repeat(chars.len());
    }
    format!("{}••••{}", chars[0], chars[chars.len() - 2..].iter().collect::<String>())
}

// ---------------------------------------------------------------------------
// Log do jogo
// ---------------------------------------------------------------------------

/// O `Client.log` vem embaralhado byte a byte: bit 0 ligado → `^ 0xA5`, senão `^ 0xEF`.
pub fn decode_client_log(raw: &[u8]) -> Vec<u8> {
    raw.iter().map(|&b| b ^ if b & 1 != 0 { 0xA5 } else { 0xEF }).collect()
}

/// A última URL do histórico no texto (a mais recente que o jogo abriu).
pub fn last_history_url(content: &[u8]) -> Option<String> {
    const NEEDLE: &[u8] = b"https://aki-gm-resources";
    const PATH: &str = "/aki/gacha/index.html#/record";
    let lower = content.to_ascii_lowercase();
    let mut found = None;
    let mut from = 0;
    while let Some(off) = lower[from..].windows(NEEDLE.len()).position(|w| w == NEEDLE) {
        let start = from + off;
        let end = content[start..]
            .iter()
            .position(|&b| !(0x21..0x7f).contains(&b) || b"\"'<>)".contains(&b))
            .map_or(content.len(), |p| start + p);
        // Só ASCII visível chegou até aqui.
        let cand = String::from_utf8_lossy(&content[start..end]).into_owned();
        let after_scheme = &cand[8..];
        let host_end = after_scheme.find('/').unwrap_or(after_scheme.len());
        let host = after_scheme[..host_end].to_ascii_lowercase();
        if HISTORY_HOSTS.contains(&host.as_str()) && after_scheme[host_end..].to_ascii_lowercase().starts_with(PATH) {
            found = Some(cand);
        }
        from = start + NEEDLE.len();
    }
    found
}

/// Lê o fim do arquivo sem travar o jogo, que pode estar com o log aberto.
fn read_tail(path: &Path) -> Result<Vec<u8>> {
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        opts.share_mode(0x1 | 0x2 | 0x4);
    }
    let mut f = opts.open(path).with_context(|| format!("abrir {}", path.display()))?;
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(MAX_LOG_TAIL)))?;
    let mut buf = Vec::new();
    f.take(MAX_LOG_TAIL).read_to_end(&mut buf).with_context(|| format!("ler {}", path.display()))?;
    Ok(buf)
}

/// A URL do histórico num arquivo de log (`Client.log` embaralhado ou `debug.log` em texto).
pub fn url_from_log(path: &Path) -> Result<String> {
    let raw = read_tail(path)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    url_from_log_bytes(&name, &raw).ok_or_else(|| anyhow!("a URL do histórico não está em {}", path.display()))
}

/// Como [`url_from_log`], com o conteúdo já lido (o fim do arquivo) e o nome dele. Na web vem
/// do seletor de arquivo do navegador.
pub fn url_from_log_bytes(name: &str, raw: &[u8]) -> Option<String> {
    let raw = &raw[raw.len().saturating_sub(MAX_LOG_TAIL as usize)..];
    if name.eq_ignore_ascii_case("Client.log") {
        if let Some(u) = last_history_url(&decode_client_log(raw)) {
            return Some(u);
        }
    }
    last_history_url(raw)
}

const LOG_TAILS: [&str; 2] =
    [r"Client\Saved\Logs\Client.log", r"Client\Binaries\Win64\ThirdParty\KrPcSdk_Global\KRSDKRes\KRSDKWebView\debug.log"];

/// Pastas comuns de instalação, relativas à raiz de cada unidade (as mesmas do Sonalith).
const COMMON_BASES: [&str; 15] = [
    r"Wuthering Waves",
    r"Wuthering Waves\Wuthering Waves Game",
    r"Wuthering Waves Game",
    r"Games\Wuthering Waves",
    r"Games\Wuthering Waves\Wuthering Waves Game",
    r"Games\Steam\steamapps\common\Wuthering Waves",
    r"Games\Steam\steamapps\common\Wuthering Waves\Wuthering Waves Game",
    r"Games\Wuthering Waves Game",
    r"SteamLibrary\steamapps\common\Wuthering Waves",
    r"Steam\steamapps\common\Wuthering Waves",
    r"Program Files (x86)\Steam\steamapps\common\Wuthering Waves",
    r"Program Files\Steam\steamapps\common\Wuthering Waves",
    r"Program Files\Wuthering Waves",
    r"Program Files (x86)\Wuthering Waves",
    r"XboxGames\Wuthering Waves\Content",
];

/// Logs que podem ter a URL: primeiro as pastas do jogo que o registro conhece, depois as
/// pastas comuns em cada unidade. Inclui caminhos que não existem; veja [`find_logs`].
pub fn log_candidates() -> Vec<PathBuf> {
    let mut bases = registry_game_dirs();
    if cfg!(windows) {
        for letter in b'C'..=b'Z' {
            let root = PathBuf::from(format!("{}:\\", letter as char));
            if !root.is_dir() {
                continue;
            }
            bases.extend(COMMON_BASES.iter().map(|b| root.join(b)));
            for pf in ["Program Files", "Program Files (x86)"] {
                let Ok(rd) = std::fs::read_dir(root.join(pf).join("Epic Games")) else { continue };
                for e in rd.flatten() {
                    if e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("wutheringwaves") {
                        bases.push(e.path());
                    }
                }
            }
        }
    }
    let mut out = vec![];
    for base in bases {
        for prefix in [None, Some("Wuthering Waves Game")] {
            for tail in LOG_TAILS {
                let b = prefix.map_or_else(|| base.clone(), |p| base.join(p));
                out.push(b.join(tail));
            }
        }
    }
    out
}

/// Logs que existem, do modificado mais recentemente para o mais antigo, sem repetir.
pub fn find_logs() -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    // Datas do sistema de arquivos: sempre o `SystemTime` do `std` (não há logs no navegador).
    let mut logs: Vec<(std::time::SystemTime, PathBuf)> = log_candidates()
        .into_iter()
        .filter(|p| seen.insert(p.to_string_lossy().to_lowercase()))
        .filter_map(|p| {
            let m = std::fs::metadata(&p).ok().filter(|m| m.is_file())?;
            Some((m.modified().unwrap_or(std::time::UNIX_EPOCH), p))
        })
        .collect();
    logs.sort_by_key(|a| std::cmp::Reverse(a.0));
    logs.into_iter().map(|(_, p)| p).collect()
}

/// Pastas do jogo que o Windows conhece: `InstallPath` dos desinstaladores, o MuiCache e as
/// regras do firewall que citam o executável do jogo.
#[cfg(windows)]
fn registry_game_dirs() -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const QUERIES: [(&str, Option<&str>); 5] = [
        (r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", Some("InstallPath")),
        (r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall", Some("InstallPath")),
        (r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall", Some("InstallPath")),
        (r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache", None),
        (r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules", None),
    ];
    let mut out = vec![];
    for (key, value) in QUERIES {
        let mut cmd = std::process::Command::new("reg");
        cmd.arg("query").arg(key);
        if let Some(v) = value {
            cmd.args(["/s", "/v", v]);
        }
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Ok(o) = cmd.output() {
            out.extend(game_dirs_from_reg(&String::from_utf8_lossy(&o.stdout)));
        }
    }
    out
}

#[cfg(not(windows))]
fn registry_game_dirs() -> Vec<PathBuf> {
    vec![]
}

/// Extrai pastas do jogo da saída do `reg query`.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn game_dirs_from_reg(text: &str) -> Vec<PathBuf> {
    const EXE: &str = "client-win64-shipping.exe";
    let mut out = vec![];
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(i) = lower.find(EXE) {
            // `D:\…\Client\Binaries\Win64\Client-Win64-Shipping.exe` → `D:\…`
            let Some(start) = lower[..i].rfind(":\\").and_then(|p| p.checked_sub(1)) else { continue };
            let Some(exe_path) = line.get(start..i) else { continue };
            if let Some(j) = exe_path.to_ascii_lowercase().find("\\client\\binaries") {
                out.push(PathBuf::from(&exe_path[..j]));
            }
        } else if lower.contains("installpath") && lower.contains("wuthering") {
            if let Some(v) = line.split("REG_SZ").nth(1).map(str::trim).filter(|v| !v.is_empty()) {
                out.push(PathBuf::from(v));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Banners
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pool {
    /// `cardPoolType` da API.
    pub pool_type: u32,
    /// Chave do `selectList` oficial (`characterEvent`…).
    pub locale_key: String,
    /// Nome oficial no idioma da conta.
    pub name: String,
    /// Rótulo curto do TETHYS.
    pub short_name: String,
    pub kind: String,
    pub hard_pity: u32,
    pub sort_order: u32,
}

/// Banners conhecidos: tipo, chave oficial, nome (caso a lista oficial falhe), rótulo e tipo.
const KNOWN_POOLS: [(u32, &str, &str, &str, &str); 12] = [
    (1, "characterEvent", "Invocação de Ressonantes em Destaque", "Destaque", "featured_character"),
    (2, "weaponEvent", "Invocação de Armas em Destaque", "Arma", "featured_weapon"),
    (3, "characterPermanent", "Invocação Permanente de Ressonantes", "Permanente", "standard_character"),
    (4, "weaponPermanent", "Invocação Permanente de Armas", "Arma padrão", "standard_weapon"),
    (5, "beginner", "Invocação de Novato", "Novato", "novice"),
    (6, "beginnerSelect", "Invocação de Seleção de Novato", "Seleção de Novato", "beginner_choice"),
    (8, "characterNovice", "Invocação de Ressonantes de Nova Viagem", "Nova Viagem", "new_voyage_character"),
    (9, "weaponNovice", "Invocação de Armas de Nova Viagem", "Nova Viagem · Arma", "new_voyage_weapon"),
    (10, "characterCollaboration", "Convocação de Ressonador Colab", "Colaboração", "collab_character"),
    (11, "weaponCollaboration", "Convocação de Arma Colab", "Colaboração · Arma", "collab_weapon"),
    (12, "characterMemory", "Invocação de Ressonante de Reverberação", "Reverberação", "reverb_character"),
    (13, "weaponMemory", "Invocação de Arma de Reverberação", "Reverberação · Arma", "reverb_weapon"),
];
/// Primeiro tipo dado a um banner que o TETHYS ainda não conhece.
const FIRST_DYNAMIC_TYPE: u32 = 14;

fn hard_pity(locale_key: &str) -> u32 {
    if locale_key == "beginner" {
        50
    } else {
        80
    }
}

/// Os banners conhecidos, para quando a lista oficial não responde.
pub fn known_pools() -> Vec<Pool> {
    KNOWN_POOLS
        .iter()
        .enumerate()
        .map(|(i, &(t, key, name, short, kind))| Pool {
            pool_type: t,
            locale_key: key.into(),
            name: name.into(),
            short_name: short.into(),
            kind: kind.into(),
            hard_pity: hard_pity(key),
            sort_order: i as u32,
        })
        .collect()
}

/// Banners a partir do `selectList` oficial (chave → nome). Chave nova vira um tipo a partir
/// de 14, e um tipo já guardado para a mesma chave é reaproveitado (o tipo entra na impressão
/// digital, então não pode mudar entre importações).
pub fn pools_from_select_list(select: &BTreeMap<String, String>, stored: &[Pool]) -> Vec<Pool> {
    let known = |k: &str| KNOWN_POOLS.iter().position(|p| p.1 == k);
    let mut keys: Vec<&String> = select.keys().collect();
    keys.sort_by(|a, b| match (known(a), known(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.cmp(b),
    });
    let mut used: HashSet<u32> = stored.iter().map(|p| p.pool_type).collect();
    used.extend(KNOWN_POOLS.iter().map(|p| p.0));
    let mut next = FIRST_DYNAMIC_TYPE;
    keys.iter()
        .enumerate()
        .map(|(i, key)| {
            let name = select[*key].trim().to_string();
            let (pool_type, short, kind) = match known(key) {
                Some(k) => (KNOWN_POOLS[k].0, KNOWN_POOLS[k].3.to_string(), KNOWN_POOLS[k].4.to_string()),
                None => {
                    let t = stored.iter().find(|p| &p.locale_key == *key).map(|p| p.pool_type).unwrap_or_else(|| {
                        while used.contains(&next) {
                            next += 1;
                        }
                        used.insert(next);
                        next
                    });
                    let kind = if key.to_ascii_lowercase().contains("weapon") { "dynamic_weapon" } else { "dynamic_character" };
                    (t, short_pool_name(&name), kind.to_string())
                }
            };
            Pool { pool_type, locale_key: key.to_string(), name, short_name: short, kind, hard_pity: hard_pity(key), sort_order: i as u32 }
        })
        .collect()
}

fn short_pool_name(name: &str) -> String {
    let mut s = name.to_string();
    for p in ["Invocação de ", "Invocação ", "Convocação de ", "Convene "] {
        s = s.replace(p, "");
    }
    let s = s.trim();
    if s.chars().count() > 24 {
        format!("{}…", s.chars().take(23).collect::<String>())
    } else {
        s.to_string()
    }
}

// ---------------------------------------------------------------------------
// Registros
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pull {
    pub pool_type: u32,
    /// Id do item no jogo (texto: a API manda texto ou número).
    pub resource_id: String,
    /// `character` ou `weapon` (ou o texto original, se não reconhecido).
    pub resource_type: String,
    pub name: String,
    pub rarity: u8,
    pub quantity: u32,
    /// `AAAA-MM-DD hh:mm:ss`, hora do servidor, como a API manda.
    pub obtained_at: String,
    /// Posição na resposta (0 = mais novo). Desempata os 10 tiros de um multi.
    pub source_index: u32,
    pub fingerprint: String,
}

#[derive(Deserialize)]
struct ApiResponse {
    #[serde(default)]
    code: serde_json::Value,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    data: Option<Vec<ApiItem>>,
}

#[derive(Deserialize)]
struct ApiItem {
    #[serde(rename = "resourceId", default)]
    resource_id: serde_json::Value,
    #[serde(rename = "resourceType", default)]
    resource_type: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(rename = "qualityLevel", default)]
    quality: i64,
    #[serde(default)]
    count: i64,
    #[serde(default)]
    time: Option<String>,
}

fn normalize_resource_type(v: &str) -> String {
    let n = v.trim().to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| n.contains(w));
    if has(&["resonator", "resonante", "ressonante", "ressonador", "character", "personagem"]) {
        "character".into()
    } else if has(&["weapon", "arma"]) {
        "weapon".into()
    } else {
        n
    }
}

/// Impressão digital de um tiro: `sha256(player␟banner␟id␟★␟tipo␟nome␟hora␟ocorrência)`, igual à
/// do Sonalith. `item` já vem como `id␟★␟tipo␟nome␟hora`; `occurrence` separa tiros idênticos no
/// mesmo segundo (multi).
fn fingerprint(player: &str, pool_type: u32, item: &str, occurrence: u32) -> String {
    let base = [player, &pool_type.to_string(), item, &occurrence.to_string()].join("\u{1f}");
    format!("{:x}", Sha256::digest(base.as_bytes()))
}

/// Lê a resposta de um banner. Fica só 3–5★ com nome.
fn parse_records(player: &str, pool_type: u32, body: &[u8]) -> Result<Vec<Pull>> {
    let r: ApiResponse = serde_json::from_slice(body).context("resposta do histórico em formato inesperado")?;
    let code = match &r.code {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.trim().to_string(),
        v => v.to_string(),
    };
    if !code.is_empty() && code != "0" {
        let msg = r.message.map(|m| m.trim().to_string()).filter(|m| !m.is_empty());
        bail!("{}", msg.unwrap_or_else(|| "o token do histórico pode ter expirado: abra o Histórico no jogo de novo".into()));
    }
    let mut occurrences: BTreeMap<String, u32> = BTreeMap::new();
    let mut out = vec![];
    for (i, it) in r.data.unwrap_or_default().into_iter().enumerate() {
        let name = it.name.unwrap_or_default().trim().to_string();
        if !(3..=5).contains(&it.quality) || name.is_empty() {
            continue;
        }
        let rarity = it.quality as u8;
        let resource_id = match it.resource_id {
            serde_json::Value::String(s) => s.trim().to_string(),
            serde_json::Value::Null => String::new(),
            v => v.to_string(),
        };
        let kind = normalize_resource_type(it.resource_type.as_deref().unwrap_or(""));
        let time = it.time.unwrap_or_default().trim().to_string();
        let key = [resource_id.as_str(), &rarity.to_string(), &kind, &name, &time].join("\u{1f}");
        let fp = fingerprint(player, pool_type, &key, *occurrences.get(&key).unwrap_or(&0));
        let occ = occurrences.entry(key).or_insert(0);
        *occ += 1;
        out.push(Pull {
            pool_type,
            resource_id,
            resource_type: kind,
            name,
            rarity,
            quantity: it.count.max(1) as u32,
            obtained_at: time,
            source_index: i as u32,
            fingerprint: fp,
        });
    }
    Ok(out)
}

fn limited(buf: Vec<u8>, max: u64) -> Result<Vec<u8>> {
    ensure!(buf.len() as u64 <= max, "resposta maior que o limite seguro");
    Ok(buf)
}

/// Lista oficial de banners (`selectList`: chave → nome no idioma da conta).
fn fetch_catalog(http: &dyn Http, c: &Credentials) -> Result<BTreeMap<String, String>> {
    let mut lang = c.lang.to_ascii_lowercase();
    if let Some(i) = lang.find(['-', '_']) {
        lang.truncate(i);
    }
    if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_lowercase()) {
        lang = "pt".into();
    }
    let body = http.get(&format!("{}{lang}.json", c.locale_base), &[("Accept", "application/json")]).context("lista oficial de banners")?;
    #[derive(Deserialize)]
    struct Locale {
        #[serde(rename = "selectList", default)]
        select_list: BTreeMap<String, String>,
    }
    let l: Locale = serde_json::from_slice(&limited(body, MAX_CATALOG)?)?;
    ensure!(!l.select_list.is_empty(), "a lista oficial de banners veio vazia");
    Ok(l.select_list)
}

fn fetch_pool(http: &dyn Http, c: &Credentials, pool: &Pool) -> Result<Vec<Pull>> {
    let body = serde_json::json!({
        "playerId": c.player_id,
        "serverId": c.server_id,
        "cardPoolId": c.resource_id,
        "cardPoolType": pool.pool_type.to_string(),
        "languageCode": c.lang,
        "recordId": c.record_id,
    });
    let resp = http.post_json(&c.endpoint, &serde_json::to_vec(&body)?).with_context(|| format!("consultar {}", pool.name))?;
    let raw = limited(resp, MAX_RESPONSE).with_context(|| format!("consultar {}", pool.name))?;
    parse_records(&c.player_id, pool.pool_type, &raw).with_context(|| format!("consultar {}", pool.name))
}

/// Progresso da importação.
#[derive(Debug, Clone)]
pub enum ConveneEvent {
    /// Procurando a URL nos logs do jogo.
    SearchingLogs,
    /// URL achada neste log.
    FoundLog(PathBuf),
    /// Baixando a lista oficial de banners.
    Catalog,
    /// Um banner terminou.
    Pool { done: usize, total: usize, name: String, records: usize },
    /// Gravando no `tethys.db`.
    Saving,
}

/// Resultado de uma importação.
#[derive(Debug, Clone, Serialize)]
pub struct ImportSummary {
    pub player_id: String,
    pub region: String,
    /// Tiros que ainda não estavam guardados.
    pub new_pulls: usize,
    /// Tiros que já estavam guardados.
    pub duplicates: usize,
    /// Banners com pelo menos um registro na resposta.
    pub pools_with_records: usize,
    pub pools_total: usize,
    /// A lista oficial de banners falhou e valeu a lista conhecida.
    pub catalog_fallback: bool,
}

/// O que a API devolveu numa importação, antes de gravar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fetched {
    pub pools: Vec<Pool>,
    pub pulls: Vec<Pull>,
    pub pools_with_records: usize,
    pub catalog_fallback: bool,
}

/// Parte de rede da importação: a lista de banners e os tiros de cada um. `stored` são os banners
/// já guardados desse perfil (nomes de antes, quando a lista oficial não traz o banner).
pub fn fetch_history(http: &dyn Http, cred: &Credentials, stored: &[Pool], on_event: &(dyn Fn(ConveneEvent) + Sync)) -> Result<Fetched> {
    on_event(ConveneEvent::Catalog);
    let (pools, catalog_fallback) = match fetch_catalog(http, cred) {
        Ok(sel) => (pools_from_select_list(&sel, stored), false),
        Err(_) => (known_pools(), true),
    };
    let done = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<Result<Vec<Pull>>>>> = pools.iter().map(|_| Mutex::new(None)).collect();
    crate::http::par_for_each((0..pools.len()).collect(), CONCURRENCY, |i| {
        let pool = &pools[i];
        let r = fetch_pool(http, cred, pool);
        let records = r.as_ref().map_or(0, Vec::len);
        *slots[i].lock().unwrap() = Some(r);
        let d = done.fetch_add(1, Ordering::Relaxed) + 1;
        on_event(ConveneEvent::Pool { done: d, total: pools.len(), name: pool.name.clone(), records });
    });
    let mut pulls = vec![];
    let mut pools_with_records = 0;
    for slot in slots {
        let got = slot.into_inner().unwrap().unwrap_or_else(|| Ok(vec![]))?;
        pools_with_records += usize::from(!got.is_empty());
        pulls.extend(got);
    }
    ensure!(!pulls.is_empty(), "nenhum tiro veio na resposta: abra Convocar → Histórico no jogo e importe de novo");
    Ok(Fetched { pools, pulls, pools_with_records, catalog_fallback })
}

/// Banners já guardados do perfil dessa conta (vazio se é a primeira importação).
pub fn stored_pools(conn: &Connection, player_id: &str) -> Result<Vec<Pool>> {
    Ok(match profile_id(conn, player_id)? {
        Some(id) => load_pools(conn, id)?,
        None => vec![],
    })
}

/// Parte de gravação da importação.
pub fn save_fetched(conn: &mut Connection, cred: &Credentials, f: &Fetched, source: &str, on_event: &(dyn Fn(ConveneEvent) + Sync)) -> Result<ImportSummary> {
    on_event(ConveneEvent::Saving);
    let (new_pulls, duplicates) = save(conn, cred, &f.pools, &f.pulls, source)?;
    Ok(ImportSummary {
        player_id: cred.player_id.clone(),
        region: cred.region.into(),
        new_pulls,
        duplicates,
        pools_with_records: f.pools_with_records,
        pools_total: f.pools.len(),
        catalog_fallback: f.catalog_fallback,
    })
}

/// Importa a partir de uma URL do histórico (colada, de um log escolhido ou achada no jogo).
#[cfg(not(target_arch = "wasm32"))]
pub fn import_url(data_dir: &Path, raw_url: &str, source: &str, on_event: &(dyn Fn(ConveneEvent) + Sync)) -> Result<ImportSummary> {
    let cred = parse_history_url(raw_url)?;
    let http = crate::http::native::Reqwest::new()?;
    let mut conn = open(data_dir)?;
    // Cópia antes de gravar (o histórico não volta da API). Sem histórico ainda, não há o que guardar.
    let has_pulls: i64 = conn.query_row("SELECT count(*) FROM convene_pull", [], |r| r.get(0))?;
    if has_pulls > 0 {
        crate::account::backup(data_dir).context("copiar conta.db antes de importar")?;
    }
    let stored = stored_pools(&conn, &cred.player_id)?;
    let fetched = fetch_history(&http, &cred, &stored, on_event)?;
    save_fetched(&mut conn, &cred, &fetched, source, on_event)
}

/// Importa usando a URL de um arquivo de log escolhido pela pessoa.
#[cfg(not(target_arch = "wasm32"))]
pub fn import_log(data_dir: &Path, log: &Path, on_event: &(dyn Fn(ConveneEvent) + Sync)) -> Result<ImportSummary> {
    let url = url_from_log(log)?;
    import_url(data_dir, &url, "log_file", on_event)
}

/// Acha a URL nos logs do jogo (o mais recente primeiro) e importa.
#[cfg(not(target_arch = "wasm32"))]
pub fn import_from_game(data_dir: &Path, on_event: &(dyn Fn(ConveneEvent) + Sync)) -> Result<ImportSummary> {
    on_event(ConveneEvent::SearchingLogs);
    let logs = find_logs();
    for log in &logs {
        if let Ok(url) = url_from_log(log) {
            on_event(ConveneEvent::FoundLog(log.clone()));
            return import_url(data_dir, &url, "game_log", on_event);
        }
    }
    if logs.is_empty() {
        bail!("não achei os logs do jogo: escolha o arquivo de log ou cole a URL do histórico");
    }
    bail!("achei os logs, mas sem URL do histórico: abra Convocar → Histórico no jogo e tente de novo")
}

// ---------------------------------------------------------------------------
// Banco
// ---------------------------------------------------------------------------

/// Abre o banco da conta (`conta.db`, veja [`crate::account`]): o histórico não fica mais no
/// `tethys.db`, que é cache e pode ser apagado. Na primeira abertura, o histórico antigo é trazido
/// de lá.
pub fn open(data_dir: &Path) -> Result<Connection> {
    crate::account::open(data_dir)
}

/// Cria as tabelas do histórico, se faltarem. Nunca derruba nem recria nada.
pub fn ensure_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS convene_profile (
            id INTEGER PRIMARY KEY,
            player_id TEXT NOT NULL UNIQUE,
            server_id TEXT NOT NULL,
            region TEXT NOT NULL,
            language_code TEXT NOT NULL,
            first_imported_at INTEGER NOT NULL,
            last_imported_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS convene_pool (
            profile_id INTEGER NOT NULL REFERENCES convene_profile(id),
            pool_type INTEGER NOT NULL,
            locale_key TEXT NOT NULL,
            name TEXT NOT NULL,
            short_name TEXT NOT NULL,
            kind TEXT NOT NULL,
            hard_pity INTEGER NOT NULL,
            sort_order INTEGER NOT NULL,
            PRIMARY KEY (profile_id, pool_type)
        );
        CREATE TABLE IF NOT EXISTS convene_pull (
            id INTEGER PRIMARY KEY,
            profile_id INTEGER NOT NULL REFERENCES convene_profile(id),
            pool_type INTEGER NOT NULL,
            resource_id TEXT NOT NULL,
            resource_type TEXT NOT NULL,
            name TEXT NOT NULL,
            rarity INTEGER NOT NULL,
            quantity INTEGER NOT NULL,
            obtained_at TEXT NOT NULL,
            source_index INTEGER NOT NULL,
            imported_at INTEGER NOT NULL,
            fingerprint TEXT NOT NULL UNIQUE
        );
        CREATE INDEX IF NOT EXISTS convene_pull_pool ON convene_pull (profile_id, pool_type, obtained_at, source_index);
        CREATE INDEX IF NOT EXISTS convene_pull_rarity ON convene_pull (profile_id, rarity, obtained_at);
        CREATE TABLE IF NOT EXISTS convene_import (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            profile_id INTEGER NOT NULL REFERENCES convene_profile(id),
            imported_at INTEGER NOT NULL,
            source TEXT NOT NULL,
            new_pulls INTEGER NOT NULL,
            duplicates INTEGER NOT NULL,
            pools_with_records INTEGER NOT NULL
        );",
    )
    .context("criar tabelas do histórico de Convene")?;
    Ok(())
}

fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn profile_id(conn: &Connection, player_id: &str) -> Result<Option<i64>> {
    Ok(conn.query_row("SELECT id FROM convene_profile WHERE player_id = ?1", [player_id], |r| r.get(0)).optional()?)
}

/// Grava uma importação numa transação: conta, banners e os tiros novos. Devolve
/// (novos, repetidos). Tiros já guardados nunca são alterados nem apagados.
pub fn save(conn: &mut Connection, c: &Credentials, pools: &[Pool], pulls: &[Pull], source: &str) -> Result<(usize, usize)> {
    let now = now_unix();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO convene_profile (player_id, server_id, region, language_code, first_imported_at, last_imported_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)
         ON CONFLICT (player_id) DO UPDATE SET server_id = excluded.server_id, region = excluded.region,
             language_code = excluded.language_code, last_imported_at = excluded.last_imported_at",
        params![c.player_id, c.server_id, c.region, c.lang, now],
    )?;
    let pid: i64 = tx.query_row("SELECT id FROM convene_profile WHERE player_id = ?1", [&c.player_id], |r| r.get(0))?;
    let mut new = 0;
    {
        let mut st = tx.prepare(
            "INSERT INTO convene_pool (profile_id, pool_type, locale_key, name, short_name, kind, hard_pity, sort_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (profile_id, pool_type) DO UPDATE SET locale_key = excluded.locale_key, name = excluded.name,
                 short_name = excluded.short_name, kind = excluded.kind, hard_pity = excluded.hard_pity, sort_order = excluded.sort_order",
        )?;
        for p in pools {
            st.execute(params![pid, p.pool_type, p.locale_key, p.name, p.short_name, p.kind, p.hard_pity, p.sort_order])?;
        }
        let mut st = tx.prepare(
            "INSERT OR IGNORE INTO convene_pull
             (profile_id, pool_type, resource_id, resource_type, name, rarity, quantity, obtained_at, source_index, imported_at, fingerprint)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?;
        for p in pulls {
            new += st.execute(params![
                pid,
                p.pool_type,
                p.resource_id,
                p.resource_type,
                p.name,
                p.rarity,
                p.quantity,
                p.obtained_at,
                p.source_index,
                now,
                p.fingerprint
            ])?;
        }
    }
    let with_records = pulls.iter().map(|p| p.pool_type).collect::<HashSet<_>>().len();
    tx.execute(
        "INSERT INTO convene_import (profile_id, imported_at, source, new_pulls, duplicates, pools_with_records) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![pid, now, source, new as i64, (pulls.len() - new) as i64, with_records as i64],
    )?;
    tx.commit()?;
    Ok((new, pulls.len() - new))
}

#[derive(Debug, Clone, Serialize)]
pub struct Profile {
    pub id: i64,
    pub player_id: String,
    pub server_id: String,
    pub region: String,
    pub language_code: String,
    pub first_imported_at: i64,
    pub last_imported_at: i64,
    pub pulls: i64,
}

/// Contas guardadas, a importada mais recentemente primeiro.
pub fn profiles(conn: &Connection) -> Result<Vec<Profile>> {
    let mut st = conn.prepare(
        "SELECT p.id, p.player_id, p.server_id, p.region, p.language_code, p.first_imported_at, p.last_imported_at,
                (SELECT count(*) FROM convene_pull u WHERE u.profile_id = p.id)
         FROM convene_profile p ORDER BY p.last_imported_at DESC, p.id",
    )?;
    let rows = st.query_map([], |r| {
        Ok(Profile {
            id: r.get(0)?,
            player_id: r.get(1)?,
            server_id: r.get(2)?,
            region: r.get(3)?,
            language_code: r.get(4)?,
            first_imported_at: r.get(5)?,
            last_imported_at: r.get(6)?,
            pulls: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Uma importação registrada.
#[derive(Debug, Clone, Serialize)]
pub struct ImportRecord {
    pub imported_at: i64,
    /// `game_log`, `log_file` ou `url`.
    pub source: String,
    pub new_pulls: i64,
    pub duplicates: i64,
    pub pools_with_records: i64,
}

/// Tiros novos de cada banner na importação mais recente (os tiros e a importação gravam o
/// mesmo `imported_at`).
pub fn new_in_last_import(conn: &Connection, profile_id: i64) -> Result<BTreeMap<u32, u32>> {
    let mut st = conn.prepare(
        "SELECT pool_type, COUNT(*) FROM convene_pull WHERE profile_id = ?1
           AND imported_at = (SELECT MAX(imported_at) FROM convene_import WHERE profile_id = ?1)
         GROUP BY pool_type",
    )?;
    let rows = st.query_map([profile_id], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, u32>(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// A importação mais recente da conta.
pub fn last_import(conn: &Connection, profile_id: i64) -> Result<Option<ImportRecord>> {
    Ok(conn
        .query_row(
            "SELECT imported_at, source, new_pulls, duplicates, pools_with_records FROM convene_import
             WHERE profile_id = ?1 ORDER BY id DESC LIMIT 1",
            [profile_id],
            |r| Ok(ImportRecord { imported_at: r.get(0)?, source: r.get(1)?, new_pulls: r.get(2)?, duplicates: r.get(3)?, pools_with_records: r.get(4)? }),
        )
        .optional()?)
}

/// Banners da conta, na ordem oficial.
pub fn load_pools(conn: &Connection, profile_id: i64) -> Result<Vec<Pool>> {
    let mut st = conn.prepare(
        "SELECT pool_type, locale_key, name, short_name, kind, hard_pity, sort_order FROM convene_pool
         WHERE profile_id = ?1 ORDER BY sort_order, pool_type",
    )?;
    let rows = st.query_map([profile_id], |r| {
        Ok(Pool {
            pool_type: r.get(0)?,
            locale_key: r.get(1)?,
            name: r.get(2)?,
            short_name: r.get(3)?,
            kind: r.get(4)?,
            hard_pity: r.get(5)?,
            sort_order: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Todos os tiros guardados da conta, do mais novo para o mais antigo em cada banner.
pub fn load_pulls(conn: &Connection, profile_id: i64) -> Result<Vec<Pull>> {
    let mut st = conn.prepare(
        "SELECT pool_type, resource_id, resource_type, name, rarity, quantity, obtained_at, source_index, fingerprint
         FROM convene_pull WHERE profile_id = ?1 ORDER BY pool_type, obtained_at DESC, source_index",
    )?;
    let rows = st.query_map([profile_id], |r| {
        Ok(Pull {
            pool_type: r.get(0)?,
            resource_id: r.get(1)?,
            resource_type: r.get(2)?,
            name: r.get(3)?,
            rarity: r.get(4)?,
            quantity: r.get(5)?,
            obtained_at: r.get(6)?,
            source_index: r.get(7)?,
            fingerprint: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Personagens que apareceram no histórico de convocações (qualquer conta guardada), pelo id do
/// jogo (o mesmo da biblioteca). É só o que o histórico prova: quem veio de evento, missão ou
/// antes do período que a API devolve não está aqui.
pub fn owned_characters(conn: &Connection) -> Result<std::collections::BTreeSet<u32>> {
    let mut st = conn.prepare("SELECT DISTINCT resource_id FROM convene_pull WHERE resource_type = 'character'")?;
    let ids = st.query_map([], |r| r.get::<_, String>(0))?;
    let mut out = std::collections::BTreeSet::new();
    for id in ids {
        if let Ok(n) = id?.trim().parse::<u32>() {
            out.insert(n);
        }
    }
    Ok(out)
}

/// Cópias tiradas de cada item no histórico, por tipo (`character` / `weapon`) e id. Só o que a
/// API devolveu: cópias de evento, missão ou loja não estão aqui.
pub fn pulled_copies(conn: &Connection) -> Result<std::collections::BTreeMap<(String, u32), u32>> {
    let mut st = conn.prepare("SELECT resource_type, resource_id, COUNT(*) FROM convene_pull GROUP BY resource_type, resource_id")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
    let mut out = std::collections::BTreeMap::new();
    for row in rows {
        let (kind, id, n) = row?;
        if let Ok(id) = id.trim().parse::<u32>() {
            *out.entry((kind, id)).or_insert(0) += n.max(0) as u32;
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Pity (calculado, nunca guardado)
// ---------------------------------------------------------------------------

/// Como veio uma 5★ do banner de destaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FiftyFifty {
    /// Destaque, sem garantia.
    Won,
    /// Uma 5★ padrão.
    Lost,
    /// Veio depois de um 50/50 perdido.
    Guaranteed,
    /// A primeira do histórico: não dá para saber se era garantida.
    Unknown,
}

/// A próxima 5★ do banner de destaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NextFive {
    Guaranteed,
    FiftyFifty,
    /// Nenhuma 5★ no histórico ainda.
    Unknown,
    /// Banner sem 50/50.
    NotApplicable,
}

#[derive(Debug, Clone, Serialize)]
pub struct FiveStar {
    pub pull: Pull,
    /// Tiros que ela custou (com ela). `None` na primeira do histórico: o começo é desconhecido.
    pub cost: Option<u32>,
    /// Só nos banners com 50/50 ([`FIFTY_FIFTY_POOLS`]).
    pub fifty_fifty: Option<FiftyFifty>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PoolStats {
    pub pool: Pool,
    pub total: u32,
    pub count5: u32,
    pub count4: u32,
    pub count3: u32,
    /// Tiros desde a última 5★.
    pub pity5: u32,
    /// Tiros desde a última 4★ ou 5★.
    pub pity4: u32,
    /// Nenhuma 5★ no histórico: o pity real é ≥ `pity5`.
    pub partial: bool,
    /// Média de tiros por 5★, só entre duas 5★ conhecidas.
    pub avg5: Option<f64>,
    pub next: NextFive,
    /// Da mais nova para a mais antiga.
    pub fives: Vec<FiveStar>,
}

pub fn is_standard_five(p: &Pull) -> bool {
    let name = p.name.to_lowercase();
    STANDARD_FIVE_STARS.iter().any(|(id, n)| p.resource_id == *id || name == *n)
}

/// Pity e marcos de um banner. Ordem cronológica; no mesmo segundo vale a ordem do jogo
/// (`source_index` maior = mais antigo).
pub fn pool_stats(pool: &Pool, pulls: &[Pull]) -> PoolStats {
    let mut chrono: Vec<&Pull> = pulls.iter().filter(|p| p.pool_type == pool.pool_type).collect();
    chrono.sort_by(|a, b| a.obtained_at.cmp(&b.obtained_at).then(b.source_index.cmp(&a.source_index)));
    let has_5050 = FIFTY_FIFTY_POOLS.contains(&pool.pool_type);
    let (mut pity5, mut pity4) = (0u32, 0u32);
    let (mut count5, mut count4, mut count3) = (0, 0, 0);
    let mut seen5 = false;
    let mut prev_standard: Option<bool> = None;
    let mut intervals = vec![];
    let mut fives = vec![];
    for p in &chrono {
        pity5 += 1;
        pity4 += 1;
        match p.rarity {
            5 => {
                count5 += 1;
                let cost = seen5.then_some(pity5);
                intervals.extend(cost);
                let standard = is_standard_five(p);
                let ff = has_5050.then_some(match (prev_standard, standard) {
                    (Some(true), _) => FiftyFifty::Guaranteed,
                    (_, true) => FiftyFifty::Lost,
                    (Some(false), false) => FiftyFifty::Won,
                    (None, false) => FiftyFifty::Unknown,
                });
                prev_standard = Some(standard);
                fives.push(FiveStar { pull: (*p).clone(), cost, fifty_fifty: ff });
                seen5 = true;
                pity5 = 0;
                pity4 = 0;
            }
            4 => {
                count4 += 1;
                pity4 = 0;
            }
            _ => count3 += 1,
        }
    }
    fives.reverse();
    let next = match (has_5050, prev_standard) {
        (false, _) => NextFive::NotApplicable,
        (true, Some(true)) => NextFive::Guaranteed,
        (true, Some(false)) => NextFive::FiftyFifty,
        (true, None) => NextFive::Unknown,
    };
    PoolStats {
        pool: pool.clone(),
        total: chrono.len() as u32,
        count5,
        count4,
        count3,
        pity5,
        pity4,
        partial: !seen5,
        avg5: (!intervals.is_empty()).then(|| intervals.iter().sum::<u32>() as f64 / intervals.len() as f64),
        next,
        fives,
    }
}

// --- Banners do calendário ---------------------------------------------------
//
// O jogo não publica a agenda de banners numa API aberta. A fonte é o `schedule.json` do
// projeto tide-tracker-data, refeito todo dia a partir das páginas de Convene da Wuthering
// Waves Wiki (CC BY-SA 3.0). Só entram as entradas `CONFIRMED`: as `LEAKED`/`PREDICTED` são
// palpite da comunidade e ficam de fora. Os nomes vêm em inglês; o app casa pelo nome em
// inglês da biblioteca.

/// Endereço do calendário (JSON, ~300 KB).
pub const SCHEDULE_URL: &str = "https://raw.githubusercontent.com/ethanxiang6/tide-tracker-data/main/schedule.json";
/// Página da fonte, para o crédito na tela.
pub const SCHEDULE_SOURCE: &str = "https://github.com/ethanxiang6/tide-tracker-data";
/// Cópia local: o app abre com a última agenda baixada, sem esperar a rede.
const SCHEDULE_FILE: &str = "banners.json";
/// Baixa de novo quando a cópia tem mais que isto.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
const SCHEDULE_MAX_AGE: Duration = Duration::from_secs(6 * 3600);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BannerKind {
    Resonator,
    Weapon,
}

/// Um banner com data: o item em destaque (nome em inglês) e quando abre e fecha.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduledBanner {
    pub kind: BannerKind,
    /// Nome oficial do banner (em inglês).
    pub title: String,
    /// O 5★ em destaque, como a wiki escreve (inglês).
    pub featured: String,
    pub rarity: u8,
    /// Unix (s). Datas da fonte em horário do servidor da Ásia (UTC+8).
    pub start: i64,
    pub end: Option<i64>,
    pub version: String,
    pub phase: u32,
    pub rerun: bool,
}

/// A agenda e quando foi baixada.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Schedule {
    pub fetched_at: u64,
    /// `lastUpdated` da fonte.
    pub source_updated: String,
    pub banners: Vec<ScheduledBanner>,
}

impl Schedule {
    /// Banners abertos em `now` (unix, s).
    pub fn current(&self, now: i64) -> Vec<&ScheduledBanner> {
        self.banners.iter().filter(|b| b.start <= now && b.end.is_some_and(|e| now < e)).collect()
    }
    /// O próximo grupo confirmado que ainda não abriu (todos com a mesma data de início).
    pub fn upcoming(&self, now: i64) -> Vec<&ScheduledBanner> {
        let Some(first) = self.banners.iter().filter(|b| b.start > now).map(|b| b.start).min() else { return vec![] };
        self.banners.iter().filter(|b| b.start == first).collect()
    }
    /// Quando o Resonator `name_en` (nome em inglês, como a agenda escreve) pode ser tirado.
    pub fn when(&self, name_en: &str, now: i64) -> When<'_> {
        let of = |b: &&ScheduledBanner| b.kind == BannerKind::Resonator && b.featured.eq_ignore_ascii_case(name_en.trim());
        if let Some(b) = self.current(now).into_iter().find(of) {
            return When::Open(b);
        }
        // O próximo banner dele ainda não aberto (não só o próximo grupo: pode estar mais adiante).
        if let Some(b) = self.banners.iter().filter(|b| b.start > now).find(of) {
            return When::Next(b);
        }
        match self.banners.iter().filter(|b| b.end.is_some_and(|e| e <= now)).rfind(of) {
            Some(b) => When::Rerun(b),
            None => When::Unknown,
        }
    }
}

/// Onde um Resonator está na agenda de banners ([`Schedule::when`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When<'a> {
    /// Em destaque num banner aberto agora.
    Open(&'a ScheduledBanner),
    /// Em destaque num banner confirmado que ainda vai abrir.
    Next(&'a ScheduledBanner),
    /// Já teve banner (este é o último); ainda sem reprise confirmada.
    Rerun(&'a ScheduledBanner),
    /// Nunca em destaque na agenda (4★, padrão, ou fora do período que ela cobre).
    Unknown,
}

/// "2026-12-03T10:00:00+08:00" ou "2026-12-03" → unix (s). Sem fuso = UTC+8 (o da fonte).
fn parse_when(s: &str) -> Option<i64> {
    let num = |a: usize, b: usize| s.get(a..b).and_then(|v| v.parse::<i64>().ok());
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = if s.len() >= 19 { (num(11, 13)?, num(14, 16)?, num(17, 19)?) } else { (0, 0, 0) };
    let off = match s.get(19..) {
        Some(z) if z.starts_with('Z') => 0,
        Some(z) if z.len() >= 6 && (z.starts_with('+') || z.starts_with('-')) => {
            let sign = if z.starts_with('-') { -1 } else { 1 };
            sign * (z.get(1..3)?.parse::<i64>().ok()? * 3600 + z.get(4..6)?.parse::<i64>().ok()? * 60)
        }
        _ => 8 * 3600,
    };
    // Dias desde 1970-01-01 (algoritmo de Howard Hinnant).
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hh * 3600 + mm * 60 + ss - off)
}

/// Lê o `schedule.json` da fonte (só as entradas confirmadas, em ordem de início).
pub fn parse_schedule(body: &[u8], fetched_at: u64) -> Result<Schedule> {
    let v: serde_json::Value = serde_json::from_slice(body).context("calendário de banners em formato inesperado")?;
    let list = v["banners"].as_array().context("calendário de banners sem a lista \"banners\"")?;
    let mut banners: Vec<ScheduledBanner> = list
        .iter()
        .filter(|b| b["status"].as_str() == Some("CONFIRMED"))
        .filter_map(|b| {
            let kind = match b["type"].as_str()? {
                "CHARACTER" => BannerKind::Resonator,
                "WEAPON" => BannerKind::Weapon,
                _ => return None,
            };
            Some(ScheduledBanner {
                kind,
                title: b["name"].as_str().unwrap_or_default().to_string(),
                featured: b["featured"].as_str().filter(|f| !f.is_empty())?.to_string(),
                rarity: b["rarity"].as_u64().unwrap_or(5) as u8,
                start: parse_when(b["start"].as_str()?)?,
                end: b["end"].as_str().and_then(parse_when),
                version: b["version"].as_str().unwrap_or_default().to_string(),
                phase: b["phase"].as_u64().unwrap_or(0) as u32,
                rerun: b["isRerun"].as_bool().unwrap_or(false),
            })
        })
        .collect();
    ensure!(!banners.is_empty(), "calendário de banners sem entradas confirmadas");
    banners.sort_by_key(|b| b.start);
    Ok(Schedule { fetched_at, source_updated: v["lastUpdated"].as_str().unwrap_or_default().to_string(), banners })
}

/// A agenda guardada na pasta de dados (pode estar velha).
pub fn cached_schedule(data_dir: &Path) -> Option<Schedule> {
    let body = std::fs::read(data_dir.join(SCHEDULE_FILE)).ok()?;
    serde_json::from_slice(&body).ok()
}

/// Agenda atualizada: a cópia local se for recente; senão baixa, guarda e devolve. Se a rede
/// falhar, devolve a cópia velha (quando houver) em vez de erro.
#[cfg(not(target_arch = "wasm32"))]
pub fn refresh_schedule(data_dir: &Path, force: bool) -> Result<Schedule> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let cached = cached_schedule(data_dir);
    if let Some(c) = &cached {
        if !force && now.saturating_sub(c.fetched_at) < SCHEDULE_MAX_AGE.as_secs() {
            return Ok(c.clone());
        }
    }
    let fetched = (|| -> Result<Schedule> {
        let body = crate::http::native::Reqwest::new()?.get(SCHEDULE_URL, &[]).context("baixar o calendário de banners")?;
        parse_schedule(&limited(body, 8 << 20)?, now)
    })();
    match (fetched, cached) {
        (Ok(s), _) => {
            std::fs::create_dir_all(data_dir).ok();
            std::fs::write(data_dir.join(SCHEDULE_FILE), serde_json::to_vec(&s)?).context("guardar o calendário de banners")?;
            Ok(s)
        }
        (Err(_), Some(c)) => Ok(c),
        (Err(e), None) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendario_so_confirmados_e_horario_do_servidor() {
        let body = br#"{"lastUpdated":"2026-12-03T06:59:34Z","banners":[
            {"type":"CHARACTER","name":"Voices on Azure Feathers","featured":"Yangyang: Xuanling","rarity":5,"start":"2026-12-03T10:00:00+08:00","end":"2026-12-21T03:59:00+08:00","version":"3.8","phase":2,"isRerun":true,"status":"CONFIRMED"},
            {"type":"WEAPON","name":"Absolute Pulsation: Frostburn","featured":"Frostburn","rarity":5,"start":"2026-12-03T10:00:00+08:00","end":"2026-12-21T03:59:00+08:00","version":"3.8","phase":2,"isRerun":true,"status":"CONFIRMED"},
            {"type":"CHARACTER","name":"","featured":"Anna","rarity":5,"start":"2026-12-22","end":null,"version":"4.0","phase":1,"isRerun":false,"status":"PREDICTED"}
        ]}"#;
        let s = parse_schedule(body, 0).unwrap();
        assert_eq!(s.banners.len(), 2);
        // 2026-12-03 10:00 em UTC+8 = 02:00 UTC.
        assert_eq!(s.banners[0].start, parse_when("2026-12-03T02:00:00Z").unwrap());
        assert_eq!(parse_when("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_when("1970-01-02"), Some(86400 - 8 * 3600));
        let now = parse_when("2026-12-09T12:00:00Z").unwrap();
        assert_eq!(s.current(now).len(), 2);
        assert!(s.upcoming(now).is_empty());
        assert_eq!(s.current(parse_when("2026-12-22T00:00:00Z").unwrap()).len(), 0);
    }

    #[test]
    fn quando_cada_resonator_pode_ser_tirado() {
        let b = |featured: &str, kind: BannerKind, start: i64, end: i64| ScheduledBanner {
            kind,
            title: String::new(),
            featured: featured.into(),
            rarity: 5,
            start,
            end: Some(end),
            version: "3.8".into(),
            phase: 1,
            rerun: false,
        };
        let s = Schedule {
            fetched_at: 0,
            source_updated: String::new(),
            banners: vec![b("Lily", BannerKind::Resonator, 0, 10), b("Hiyuki", BannerKind::Resonator, 20, 30), b("Lily", BannerKind::Resonator, 40, 50), b("Frostburn", BannerKind::Weapon, 20, 30)],
        };
        assert!(matches!(s.when("Hiyuki", 25), When::Open(_)));
        assert!(matches!(s.when("lily", 25), When::Next(x) if x.start == 40));
        assert!(matches!(s.when("Hiyuki", 35), When::Rerun(x) if x.start == 20));
        // Arma com o mesmo nome não conta; quem nunca teve banner fica sem data.
        assert_eq!(s.when("Frostburn", 25), When::Unknown);
        assert_eq!(s.when("Sanhua", 25), When::Unknown);
    }

    #[test]
    fn personagens_do_historico() {
        let conn = Connection::open_in_memory().unwrap();
        ensure_tables(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO convene_profile VALUES (1, 'p', 's', 'r', 'pt', 1, 2);
             INSERT INTO convene_pull VALUES (1, 1, 1, '1102', 'character', 'Sanhua', 4, 1, 't', 0, 1, 'a');
             INSERT INTO convene_pull VALUES (2, 1, 1, '1102', 'character', 'Sanhua', 4, 1, 't', 1, 1, 'b');
             INSERT INTO convene_pull VALUES (3, 1, 1, '21010', 'weapon', 'x', 3, 1, 't', 2, 1, 'c');
             INSERT INTO convene_pull VALUES (4, 1, 1, '1506', 'character', 'Phoebe', 5, 1, 't', 3, 1, 'd');",
        )
        .unwrap();
        assert_eq!(owned_characters(&conn).unwrap().into_iter().collect::<Vec<_>>(), vec![1102, 1506]);
    }

    const URL: &str = "https://aki-gm-resources-oversea.aki-game.net/aki/gacha/index.html#/record?svr_id=abc123&player_id=712345612&lang=pt&gacha_id=100001&gacha_type=1&svr_area=global&record_id=tok%2Ben&resources_id=res9";

    fn encode(plain: &[u8]) -> Vec<u8> {
        // Inverso do XOR do Client.log: 0xA5 e 0xEF têm o bit 0 ligado, então o bit 0 do byte
        // embaralhado é o contrário do original.
        plain.iter().map(|&d| d ^ if d & 1 == 0 { 0xA5 } else { 0xEF }).collect()
    }

    #[test]
    fn xor_do_client_log() {
        let plain = b"[2025.03.12] LogTemp: abrindo https://x/ \x00\xff tudo";
        assert_eq!(decode_client_log(&encode(plain)), plain);
    }

    #[test]
    fn url_do_log_ja_lido_client_e_debug() {
        let plain = format!("[log] abrindo {URL} fim\n");
        // Client.log embaralhado (nome sem diferenciar maiúsculas) e debug.log em texto.
        assert_eq!(url_from_log_bytes("client.LOG", &encode(plain.as_bytes())).as_deref(), Some(URL));
        assert_eq!(url_from_log_bytes("debug.log", plain.as_bytes()).as_deref(), Some(URL));
        assert_eq!(url_from_log_bytes("debug.log", b"nada aqui"), None);
    }

    #[test]
    fn url_le_parametros_e_regiao() {
        let c = parse_history_url(URL).unwrap();
        assert_eq!((c.player_id.as_str(), c.server_id.as_str(), c.resource_id.as_str(), c.lang.as_str()), ("712345612", "abc123", "res9", "pt"));
        assert_eq!(c.record_id, "tok+en");
        assert_eq!(c.region, "global");
        assert_eq!(c.endpoint, "https://gmserver-api.aki-game2.net/gacha/record/query");
        assert_eq!(c.locale_base, "https://aki-gm-resources-oversea.aki-game.net/aki/gacha/locales/");
        let dbg = format!("{c:?}");
        assert!(!dbg.contains("tok+en") && !dbg.contains("712345612"), "nem o token nem a conta inteira aparecem no Debug: {dbg}");

        let cn = parse_history_url(&URL.replace("-oversea.aki-game.net", ".aki-game.com").replace("&lang=pt", "")).unwrap();
        assert_eq!((cn.region, cn.lang.as_str()), ("cn", "pt"));
        assert_eq!(cn.endpoint, "https://gmserver-api.aki-game2.com/gacha/record/query");
    }

    #[test]
    fn url_recusa_outros_hosts_e_parametros_ruins() {
        for bad in [
            URL.replace("https://", "http://"),
            URL.replace("aki-game.net", "aki-game.net.evil.com"),
            URL.replace("aki-gm-resources-oversea.aki-game.net", "aki-gm-resources-oversea.aki-game.net@evil.com"),
            URL.replace("record_id=tok%2Ben&", ""),
            URL.replace("player_id=712345612", &format!("player_id={}", "9".repeat(65))),
            "bobagem".into(),
        ] {
            assert!(parse_history_url(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ultima_url_valida_do_log() {
        let old = URL.replace("record_id=tok%2Ben", "record_id=velho");
        let text = format!("x {old} y\n\"{}\" z https://aki-gm-resources.evil.com/aki/gacha/index.html#/record?a=1 fim", URL);
        assert_eq!(last_history_url(text.as_bytes()).as_deref(), Some(URL));
        assert_eq!(last_history_url(b"nada aqui"), None);
        // Embaralhado, como no Client.log.
        assert_eq!(last_history_url(&decode_client_log(&encode(text.as_bytes()))).as_deref(), Some(URL));
    }

    #[test]
    fn pastas_do_jogo_no_registro() {
        let out = "\r\nHKEY_CURRENT_USER\\...\\MuiCache\r\n    D:\\Jogos\\Wuthering Waves\\Wuthering Waves Game\\Client\\Binaries\\Win64\\Client-Win64-Shipping.exe.FriendlyAppName    REG_SZ    Client\r\n    {X}    REG_SZ    v2.30|Action=Allow|App=E:\\WW\\Client\\Binaries\\Win64\\client-win64-shipping.exe|Name=jogo|\r\n    InstallPath    REG_SZ    F:\\Wuthering Waves\r\n    InstallPath    REG_SZ    C:\\Outro Jogo\r\n";
        assert_eq!(
            game_dirs_from_reg(out),
            vec![PathBuf::from(r"D:\Jogos\Wuthering Waves\Wuthering Waves Game"), PathBuf::from(r"E:\WW"), PathBuf::from(r"F:\Wuthering Waves")]
        );
    }

    #[test]
    fn banners_da_lista_oficial() {
        let sel: BTreeMap<String, String> = [
            ("weaponEvent", "Armas em Destaque"),
            ("zNovo", "Invocação de Algo Novo"),
            ("characterEvent", "Ressonantes em Destaque"),
            ("beginner", "Novato"),
            ("aNovaArma", "Convocação de weapon nova"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let pools = pools_from_select_list(&sel, &[]);
        let view: Vec<_> = pools.iter().map(|p| (p.locale_key.as_str(), p.pool_type, p.hard_pity, p.sort_order)).collect();
        assert_eq!(view, vec![("characterEvent", 1, 80, 0), ("weaponEvent", 2, 80, 1), ("beginner", 5, 50, 2), ("aNovaArma", 14, 80, 3), ("zNovo", 15, 80, 4)]);
        assert_eq!(pools[4].short_name, "Algo Novo");
        // Tipo já guardado para a chave nova é mantido, mesmo com outra ordem.
        let stored = vec![Pool { pool_type: 14, ..pools[4].clone() }];
        let again = pools_from_select_list(&sel, &stored);
        assert_eq!(again.iter().find(|p| p.locale_key == "zNovo").unwrap().pool_type, 14);
        assert_eq!(again.iter().find(|p| p.locale_key == "aNovaArma").unwrap().pool_type, 15);
    }

    fn api(items: &str) -> Vec<u8> {
        format!(r#"{{"code":0,"message":"ok","data":[{items}]}}"#).into_bytes()
    }

    #[test]
    fn registros_da_api() {
        let body = api(
            r#"{"resourceId":1603,"resourceType":"Ressonante","name":"Camellya","qualityLevel":5,"count":1,"time":"2025-03-12 21:04:00"},
               {"resourceId":"21010015","resourceType":"Arma","name":"Lâmina","qualityLevel":3,"count":1,"time":"2025-03-12 21:04:00"},
               {"resourceId":"21010015","resourceType":"Arma","name":"Lâmina","qualityLevel":3,"count":0,"time":"2025-03-12 21:04:00"},
               {"resourceId":1,"resourceType":"x","name":"Lixo","qualityLevel":2,"count":1,"time":"2025-03-12 21:04:00"},
               {"resourceId":2,"resourceType":null,"name":"","qualityLevel":4,"count":1,"time":"t"}"#,
        );
        let pulls = parse_records("p", 1, &body).unwrap();
        assert_eq!(pulls.len(), 3);
        assert_eq!((pulls[0].resource_id.as_str(), pulls[0].resource_type.as_str(), pulls[0].rarity), ("1603", "character", 5));
        assert_eq!((pulls[1].resource_type.as_str(), pulls[2].quantity, pulls[2].source_index), ("weapon", 1, 2));
        // Dois iguais no mesmo segundo: impressões diferentes.
        assert_ne!(pulls[1].fingerprint, pulls[2].fingerprint);
        // Mesma entrada → mesmas impressões.
        assert_eq!(parse_records("p", 1, &body).unwrap(), pulls);
        let err = parse_records("p", 1, br#"{"code":-1,"message":"record id expirado"}"#).unwrap_err();
        assert!(format!("{err:#}").contains("expirado"));
        assert!(parse_records("p", 1, br#"{"code":"5"}"#).is_err());
    }

    fn pull(t: u32, time: &str, idx: u32, rarity: u8, id: &str, name: &str) -> Pull {
        Pull {
            pool_type: t,
            resource_id: id.into(),
            resource_type: "character".into(),
            name: name.into(),
            rarity,
            quantity: 1,
            obtained_at: time.into(),
            source_index: idx,
            fingerprint: format!("{t}-{time}-{idx}-{name}"),
        }
    }

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tethys-convene-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn reimportar_nao_duplica_e_migracao_nao_apaga() {
        let dir = tmp_dir("save");
        let c = parse_history_url(URL).unwrap();
        let pools = known_pools();
        let first = vec![pull(1, "2025-01-01 10:00:00", 1, 3, "1", "a"), pull(1, "2025-01-01 10:00:00", 0, 4, "2", "b")];
        let mut conn = open(&dir).unwrap();
        assert_eq!(save(&mut conn, &c, &pools, &first, "url").unwrap(), (2, 0));
        // A API "esqueceu" os antigos e trouxe um novo: soma, não substitui.
        let second = vec![pull(1, "2025-02-01 10:00:00", 0, 5, "1603", "Camellya"), first[1].clone()];
        assert_eq!(save(&mut conn, &c, &pools, &second, "url").unwrap(), (1, 1));
        drop(conn);

        // O sync da biblioteca com esquema diferente recria só as tabelas dele.
        db::open(&dir).unwrap().execute_batch("PRAGMA user_version = 0;").unwrap();
        drop(db::open(&dir).unwrap());

        let conn = open(&dir).unwrap();
        let profs = profiles(&conn).unwrap();
        assert_eq!((profs.len(), profs[0].pulls, profs[0].player_id.as_str()), (1, 3, "712345612"));
        let pulls = load_pulls(&conn, profs[0].id).unwrap();
        assert_eq!(pulls.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["Camellya", "b", "a"]);
        assert_eq!(load_pools(&conn, profs[0].id).unwrap(), pools);
        let imports: i64 = conn.query_row("SELECT count(*) FROM convene_import", [], |r| r.get(0)).unwrap();
        assert_eq!(imports, 2);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pity_e_50_50() {
        let pool = known_pools().remove(0);
        // Em ordem: 5×3★ e uma 5★ de destaque (a primeira: custo desconhecido), a Verina 79 tiros
        // depois (perdeu), a garantida 10 depois e mais 47 tiros com uma 4★ no 44º.
        let mut v = vec![];
        let mut day = 0;
        let mut push = |rarity: u8, id: &str, name: &str| {
            day += 1;
            v.push(pull(1, &format!("2024-01-01 {:02}:{:02}:00", day / 60, day % 60), 0, rarity, id, name));
        };
        for _ in 0..5 {
            push(3, "x", "tres");
        }
        push(5, "1603", "Camellya");
        for _ in 0..78 {
            push(3, "x", "tres");
        }
        push(5, "1503", "Verina");
        for _ in 0..9 {
            push(3, "x", "tres");
        }
        push(5, "1107", "Carlotta");
        for i in 1..=47 {
            if i == 44 {
                push(4, "y", "quatro");
            } else {
                push(3, "x", "tres");
            }
        }
        let s = pool_stats(&pool, &v);
        assert_eq!((s.total, s.count5, s.count4, s.pity5, s.pity4, s.partial), (142, 3, 1, 47, 3, false));
        assert_eq!(s.avg5, Some(44.5));
        assert_eq!(s.next, NextFive::FiftyFifty);
        let ff: Vec<_> = s.fives.iter().map(|f| (f.pull.name.as_str(), f.cost, f.fifty_fifty)).collect();
        assert_eq!(
            ff,
            vec![
                ("Carlotta", Some(10), Some(FiftyFifty::Guaranteed)),
                ("Verina", Some(79), Some(FiftyFifty::Lost)),
                ("Camellya", None, Some(FiftyFifty::Unknown)),
            ]
        );

        // Colaboração também tem 50/50: uma padrão depois de uma de destaque = perdeu, e a
        // próxima é garantida.
        let collab = known_pools().into_iter().find(|p| p.pool_type == 10).unwrap();
        let cv = vec![pull(10, "2024-01-01 00:00:01", 0, 5, "1511", "Lucy"), pull(10, "2024-01-01 00:00:02", 0, 5, "1503", "Verina")];
        let s = pool_stats(&collab, &cv);
        assert_eq!((s.next, s.fives[0].fifty_fifty), (NextFive::Guaranteed, Some(FiftyFifty::Lost)));

        // Banner sem 5★: parcial. Banner sem 50/50.
        let perm = known_pools().remove(2);
        let only3 = vec![pull(3, "2024-01-01 00:00:01", 0, 3, "x", "t"), pull(3, "2024-01-01 00:00:02", 0, 3, "x", "t")];
        let s = pool_stats(&perm, &only3);
        assert_eq!((s.pity5, s.partial, s.next, s.avg5), (2, true, NextFive::NotApplicable, None));
    }

    #[test]
    fn multi_no_mesmo_segundo_segue_a_ordem_do_jogo() {
        let pool = known_pools().remove(0);
        // Resposta da API: índice 0 = mais novo. A 5★ é o índice 7 (3º tiro do multi).
        let v: Vec<Pull> = (0..10).map(|i| pull(1, "2025-03-12 21:04:00", i, if i == 7 { 5 } else { 3 }, "1603", "Camellya")).collect();
        let s = pool_stats(&pool, &v);
        assert_eq!(s.pity5, 7);
    }

    #[test]
    fn conta_mascarada() {
        assert_eq!(mask_id("712345612"), "7••••12");
        assert_eq!(mask_id("12"), "••");
    }
}
