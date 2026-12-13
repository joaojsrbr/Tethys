//! Atualização automática (desktop Windows, portátil e instalado). Plano: `docs/AUTO_UPDATE_PLAN.md`.
//!
//! - Uma thread verifica o `latest.json` do último release 10 s depois de abrir e a cada 6 h,
//!   baixa o pacote do mesmo tipo (portátil/instalado) e confere tamanho e sha256.
//! - Portátil: o zip é extraído em `<pasta do exe>\.update\<versão>`. Aplicar = renomear cada
//!   arquivo atual para `.old` (funciona com o exe rodando) e pôr o novo no lugar, depois relançar.
//!   A versão nova conta as aberturas em `.update\pending.json`; se uma abertura cair antes de 10 s,
//!   a seguinte volta os `.old` (rollback) e pula essa versão.
//! - Instalado: roda o setup novo em modo silencioso; o Inno Setup fecha, troca e reabre o app.
//! - A web e os builds de desenvolvimento (exe dentro de `target\`) não se atualizam.
//!
//! Depois de atualizar, a tela Novidades abre sozinha (`news_seen` no app.ron).

#[cfg(not(target_arch = "wasm32"))]
pub use desktop::*;

#[cfg(target_arch = "wasm32")]
pub use web::*;

/// O que a UI mostra (rodapé da barra lateral e Configurações → Atualizações).
/// Na web só existe `Off`; os outros estados são do desktop.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub enum Status {
    /// Updater desligado, com o motivo (web, build de desenvolvimento).
    Off(&'static str),
    /// Esperando a próxima verificação.
    Idle,
    Checking,
    /// Última verificação (unix) não achou versão nova.
    UpToDate(u64),
    /// Baixando a versão; fração 0–1.
    Downloading(String, f32),
    /// Pronta para aplicar.
    Ready(String),
    Failed(String),
}

/// Card do rodapé: só quando há o que mostrar (baixando ou pronta).
pub struct Footer {
    pub version: String,
    /// None = pronta para reiniciar.
    pub progress: Option<f32>,
}

impl Status {
    pub fn footer(&self) -> Option<Footer> {
        match self {
            Status::Downloading(v, f) => Some(Footer { version: v.clone(), progress: Some(*f) }),
            Status::Ready(v) => Some(Footer { version: v.clone(), progress: None }),
            _ => None,
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::Status;

    /// Na web o GitHub Pages já serve a última versão.
    #[derive(Default)]
    pub struct Updater;

    impl Updater {
        pub fn start(_ctx: &egui::Context, _auto: bool, _data_dir: std::path::PathBuf) -> Self {
            Updater
        }
        pub fn status(&self) -> Status {
            Status::Off("A versão web abre sempre na última versão publicada.")
        }
        pub fn kind_label(&self) -> &'static str {
            "web"
        }
        pub fn check_now(&self) {}
        pub fn set_auto(&self, _on: bool) {}
        pub fn set_data_dir(&self, _dir: std::path::PathBuf) {}
        pub fn tick(&mut self, _ctx: &egui::Context) {}
        pub fn apply(&mut self, _ctx: &egui::Context) -> anyhow::Result<()> {
            Ok(())
        }
        pub fn on_exit(&mut self) {}
        pub fn notice(&self) -> Option<&str> {
            None
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use super::Status;
    use anyhow::{bail, Context as _, Result};
    use serde::{Deserialize, Serialize};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc::{self, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use tethys_sync::update::{self as up, Kind, Offer};

    const TARGET: &str = "windows-x64";
    const CHANNEL: &str = "stable";
    const FIRST_CHECK: Duration = Duration::from_secs(10);
    const EVERY: Duration = Duration::from_secs(6 * 3600);
    /// Tempo rodando até a versão nova ser considerada boa.
    const HEALTHY_AFTER: Duration = Duration::from_secs(10);

    /// Pasta de trabalho do portátil, ao lado do exe (mesmo disco: a troca é um rename).
    const UPDATE_DIR: &str = ".update";
    const PENDING: &str = "pending.json";
    /// Versão que deu rollback: não é oferecida de novo.
    const SKIP: &str = "skip";
    /// Aviso para a próxima abertura (ex.: "voltamos para a 0.1.4").
    const NOTICE: &str = "notice.txt";

    /// Troca em andamento no portátil.
    #[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
    struct Pending {
        from: String,
        to: String,
        /// Aberturas da versão nova que ainda não chegaram aos 10 s.
        attempts: u32,
    }

    /// Pacote baixado (e, no portátil, extraído), pronto para aplicar.
    #[derive(Clone)]
    struct Prepared {
        offer: Offer,
        /// Instalado: o setup.exe. Portátil: a pasta extraída.
        path: PathBuf,
    }

    enum Phase {
        Idle,
        Checking,
        UpToDate(u64),
        Downloading(String, u64),
        Ready(Box<Prepared>),
        Failed(String),
    }

    struct Shared {
        phase: Mutex<Phase>,
        done: AtomicU64,
        cancel: AtomicBool,
        auto: AtomicBool,
        data_dir: Mutex<PathBuf>,
    }

    enum Cmd {
        Check,
    }

    pub struct Updater {
        off: Option<&'static str>,
        kind: Kind,
        exe_dir: PathBuf,
        shared: Arc<Shared>,
        tx: Option<Sender<Cmd>>,
        started: Instant,
        /// Esta abertura é a primeira da versão nova (portátil) e ainda não passou dos 10 s.
        probation: bool,
        notice: Option<String>,
        applied: bool,
    }

    /// Resultado de `boot` (em observação, aviso), lido pelo `Updater::start`.
    static BOOT: std::sync::OnceLock<(bool, Option<String>)> = std::sync::OnceLock::new();

    /// Chamado no `main`, antes de abrir a janela: conta a abertura de uma versão recém-trocada
    /// e, se a anterior caiu, faz o rollback e relança a versão antiga (sem piscar uma janela).
    pub fn boot() {
        let Some(dir) = exe_dir() else { return };
        if dev_build(&dir) {
            return;
        }
        let _ = BOOT.set(startup(&dir));
    }

    fn now_unix() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
    }

    fn exe_dir() -> Option<PathBuf> {
        std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
    }

    /// Exe de desenvolvimento: dentro de uma pasta `target` (cargo). `TETHYS_UPDATER=check` liga
    /// a verificação e o download mesmo assim, para testar; aplicar continua bloqueado.
    fn dev_build(dir: &Path) -> bool {
        cfg!(debug_assertions) || dir.components().any(|c| c.as_os_str().eq_ignore_ascii_case("target"))
    }

    fn dev_check_forced() -> bool {
        std::env::var("TETHYS_UPDATER").is_ok_and(|v| v == "check")
    }

    impl Updater {
        pub fn start(ctx: &egui::Context, auto: bool, data_dir: PathBuf) -> Self {
            let shared = Arc::new(Shared {
                phase: Mutex::new(Phase::Idle),
                done: AtomicU64::new(0),
                cancel: AtomicBool::new(false),
                auto: AtomicBool::new(auto),
                data_dir: Mutex::new(data_dir),
            });
            let dir = exe_dir().unwrap_or_default();
            let kind = Kind::of_exe_dir(&dir);
            let dev = dev_build(&dir);
            let off = if !cfg!(windows) {
                Some("A atualização automática é só para Windows.")
            } else if dev && !dev_check_forced() {
                Some("Build de desenvolvimento: atualize pelo repositório.")
            } else {
                None
            };
            let (probation, notice) = BOOT.get().cloned().unwrap_or_default();
            let tx = off.is_none().then(|| {
                let (tx, rx) = mpsc::channel::<Cmd>();
                let (sh, ctx, d) = (shared.clone(), ctx.clone(), dir.clone());
                let _ = std::thread::Builder::new().name("tethys-updater".into()).spawn(move || {
                    let mut next = Instant::now() + FIRST_CHECK;
                    loop {
                        let wait = next.saturating_duration_since(Instant::now());
                        match rx.recv_timeout(wait) {
                            Ok(Cmd::Check) => {}
                            Err(RecvTimeoutError::Timeout) => {
                                if !sh.auto.load(Ordering::Relaxed) {
                                    next = Instant::now() + EVERY;
                                    continue;
                                }
                            }
                            Err(RecvTimeoutError::Disconnected) => return,
                        }
                        check(&sh, &ctx, &d, kind);
                        next = Instant::now() + EVERY;
                    }
                });
                tx
            });
            Updater { off, kind, exe_dir: dir, shared, tx, started: Instant::now(), probation, notice, applied: false }
        }

        pub fn status(&self) -> Status {
            if let Some(why) = self.off {
                return Status::Off(why);
            }
            match &*self.shared.phase.lock().unwrap() {
                Phase::Idle => Status::Idle,
                Phase::Checking => Status::Checking,
                Phase::UpToDate(t) => Status::UpToDate(*t),
                Phase::Downloading(v, total) => {
                    let f = if *total > 0 { self.shared.done.load(Ordering::Relaxed) as f32 / *total as f32 } else { 0.0 };
                    Status::Downloading(v.clone(), f.clamp(0.0, 1.0))
                }
                Phase::Ready(p) => Status::Ready(p.offer.version.to_string()),
                Phase::Failed(e) => Status::Failed(e.clone()),
            }
        }

        pub fn kind_label(&self) -> &'static str {
            self.kind.label()
        }

        /// Aviso desta abertura (rollback), mostrado em Configurações.
        pub fn notice(&self) -> Option<&str> {
            self.notice.as_deref()
        }

        pub fn check_now(&self) {
            if let Some(tx) = &self.tx {
                let _ = tx.send(Cmd::Check);
            }
        }

        pub fn set_auto(&self, on: bool) {
            self.shared.auto.store(on, Ordering::Relaxed);
        }

        pub fn set_data_dir(&self, dir: PathBuf) {
            *self.shared.data_dir.lock().unwrap() = dir;
        }

        /// A cada quadro: marca a versão nova como boa depois de 10 s e pede repaint durante o
        /// download (a barra anda).
        pub fn tick(&mut self, ctx: &egui::Context) {
            if self.probation && self.started.elapsed() >= HEALTHY_AFTER {
                self.probation = false;
                healthy(&self.exe_dir);
            } else if self.probation {
                ctx.request_repaint_after(HEALTHY_AFTER.saturating_sub(self.started.elapsed()));
            }
            if matches!(&*self.shared.phase.lock().unwrap(), Phase::Downloading(..)) {
                ctx.request_repaint_after(Duration::from_millis(250));
            }
        }

        fn prepared(&self) -> Option<Prepared> {
            match &*self.shared.phase.lock().unwrap() {
                Phase::Ready(p) => Some((**p).clone()),
                _ => None,
            }
        }

        /// Aplica a versão pronta e reinicia o app.
        pub fn apply(&mut self, ctx: &egui::Context) -> Result<()> {
            let Some(p) = self.prepared() else { bail!("nenhuma atualização pronta") };
            if dev_build(&self.exe_dir) {
                bail!("build de desenvolvimento: aplicar está desligado (só verifica e baixa)");
            }
            self.backup_account()?;
            match self.kind {
                Kind::Portable => {
                    swap_in(&self.exe_dir, &p.path, env!("CARGO_PKG_VERSION"), &p.offer.version.to_string())?;
                    relaunch(&self.exe_dir.join(exe_name()))?;
                }
                Kind::Installer => run_setup(&p.path, true)?,
            }
            self.applied = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            Ok(())
        }

        /// Ao fechar: fechamento limpo conta como "a versão está boa"; com uma atualização pronta,
        /// aplica sem reabrir.
        pub fn on_exit(&mut self) {
            if self.probation {
                healthy(&self.exe_dir);
            }
            self.shared.cancel.store(true, Ordering::Relaxed);
            if self.applied || self.off.is_some() || dev_build(&self.exe_dir) {
                return;
            }
            let Some(p) = self.prepared() else { return };
            if self.backup_account().is_err() {
                return;
            }
            let _ = match self.kind {
                Kind::Portable => swap_in(&self.exe_dir, &p.path, env!("CARGO_PKG_VERSION"), &p.offer.version.to_string()),
                Kind::Installer => run_setup(&p.path, false),
            };
        }

        /// Cópia do `conta.db` (a conta é o que não se baixa de novo) em `<dados>\backups`.
        fn backup_account(&self) -> Result<()> {
            let dir = self.shared.data_dir.lock().unwrap().clone();
            let src = dir.join("conta.db");
            if !src.is_file() {
                return Ok(());
            }
            let dst_dir = dir.join("backups");
            std::fs::create_dir_all(&dst_dir)?;
            std::fs::copy(&src, dst_dir.join(format!("conta-{}.db", env!("CARGO_PKG_VERSION")))).context("backup do conta.db")?;
            Ok(())
        }
    }

    fn exe_name() -> &'static str {
        if cfg!(windows) {
            "tethys.exe"
        } else {
            "tethys"
        }
    }

    fn set(sh: &Shared, ctx: &egui::Context, p: Phase) {
        *sh.phase.lock().unwrap() = p;
        ctx.request_repaint();
    }

    /// Uma verificação completa: manifesto → oferta → download → (portátil) extração.
    fn check(sh: &Shared, ctx: &egui::Context, exe_dir: &Path, kind: Kind) {
        if matches!(&*sh.phase.lock().unwrap(), Phase::Ready(_) | Phase::Downloading(..)) {
            return;
        }
        set(sh, ctx, Phase::Checking);
        let r = (|| -> Result<Option<Prepared>> {
            let m = up::net::fetch_manifest().context("sem acesso ao GitHub")?;
            let Some(offer) = up::offer(&m, env!("CARGO_PKG_VERSION"), CHANNEL, TARGET, kind)? else { return Ok(None) };
            let skip = std::fs::read_to_string(exe_dir.join(UPDATE_DIR).join(SKIP)).unwrap_or_default();
            if skip.trim() == offer.version.to_string() {
                return Ok(None);
            }
            set(sh, ctx, Phase::Downloading(offer.version.to_string(), offer.artifact.size));
            let dl = std::env::temp_dir().join("tethys-update").join(offer.version.to_string());
            sh.cancel.store(false, Ordering::Relaxed);
            // Hash errado apaga o .part; uma segunda tentativa baixa do zero.
            let file = up::net::download(&offer, &dl, &sh.done, &sh.cancel).or_else(|_| up::net::download(&offer, &dl, &sh.done, &sh.cancel))?;
            let path = match kind {
                Kind::Installer => file,
                Kind::Portable => extract(&file, &exe_dir.join(UPDATE_DIR).join(offer.version.to_string()))?,
            };
            Ok(Some(Prepared { offer, path }))
        })();
        match r {
            Ok(Some(p)) => set(sh, ctx, Phase::Ready(Box::new(p))),
            Ok(None) => set(sh, ctx, Phase::UpToDate(now_unix())),
            Err(e) => {
                eprintln!("[updater] {e:#}");
                set(sh, ctx, Phase::Failed(format!("{e:#}")));
            }
        }
    }

    /// Extrai o zip com o tar do sistema (bsdtar, Windows 10+) numa pasta limpa.
    fn extract(zip: &Path, to: &Path) -> Result<PathBuf> {
        if to.exists() {
            std::fs::remove_dir_all(to).with_context(|| format!("limpar {}", to.display()))?;
        }
        std::fs::create_dir_all(to)?;
        let tar = if cfg!(windows) { PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join("tar.exe") } else { PathBuf::from("tar") };
        let mut cmd = std::process::Command::new(tar);
        cmd.arg("-x").arg("-f").arg(zip).arg("-C").arg(to);
        no_window(&mut cmd);
        let st = cmd.status().context("rodar o tar do sistema")?;
        if !st.success() || !to.join(exe_name()).is_file() {
            bail!("o pacote não extraiu como esperado");
        }
        Ok(to.to_path_buf())
    }

    #[cfg(windows)]
    fn no_window(cmd: &mut std::process::Command) {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    fn no_window(_cmd: &mut std::process::Command) {}

    fn relaunch(exe: &Path) -> Result<()> {
        let mut cmd = std::process::Command::new(exe);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            cmd.creation_flags(DETACHED_PROCESS);
        }
        cmd.spawn().with_context(|| format!("abrir {}", exe.display()))?;
        Ok(())
    }

    /// Instalado: setup silencioso. `reopen = false` (ao fechar o app) pede ao setup para não
    /// reabrir (`/NORELAUNCH=1`, lido pelo `installer/tethys.iss`).
    fn run_setup(setup: &Path, reopen: bool) -> Result<()> {
        let log = setup.with_file_name("setup.log");
        let mut cmd = std::process::Command::new(setup);
        cmd.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"]).arg(format!("/LOG={}", log.display()));
        if !reopen {
            cmd.arg("/NORELAUNCH=1");
        }
        cmd.spawn().context("rodar o instalador")?;
        Ok(())
    }

    /// Portátil: troca os arquivos da pasta do exe pelos de `staged`. Cada atual vira `.old`
    /// (renomear funciona com o exe em uso); qualquer falha desfaz o que já foi trocado.
    pub(super) fn swap_in(dir: &Path, staged: &Path, from: &str, to: &str) -> Result<()> {
        let mut names: Vec<std::ffi::OsString> = std::fs::read_dir(staged)?.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).map(|e| e.file_name()).collect();
        names.sort();
        if names.is_empty() {
            bail!("pacote vazio");
        }
        let mut done: Vec<(PathBuf, Option<PathBuf>)> = vec![];
        let r = (|| -> Result<()> {
            for n in &names {
                let cur = dir.join(n);
                let old = old_of(&cur);
                let _ = std::fs::remove_file(&old);
                let had = cur.exists();
                if had {
                    std::fs::rename(&cur, &old).with_context(|| format!("renomear {}", cur.display()))?;
                }
                done.push((cur.clone(), had.then_some(old)));
                std::fs::rename(staged.join(n), &cur).with_context(|| format!("mover {}", cur.display()))?;
            }
            Ok(())
        })();
        if let Err(e) = r {
            for (cur, old) in done.into_iter().rev() {
                if let Some(old) = old {
                    let _ = std::fs::remove_file(&cur);
                    let _ = std::fs::rename(&old, &cur);
                } else {
                    let _ = std::fs::remove_file(&cur);
                }
            }
            return Err(e);
        }
        write_pending(dir, &Pending { from: from.into(), to: to.into(), attempts: 0 })
    }

    fn old_of(p: &Path) -> PathBuf {
        let mut s = p.as_os_str().to_owned();
        s.push(".old");
        PathBuf::from(s)
    }

    fn write_pending(dir: &Path, p: &Pending) -> Result<()> {
        let u = dir.join(UPDATE_DIR);
        std::fs::create_dir_all(&u)?;
        std::fs::write(u.join(PENDING), serde_json::to_vec(p)?)?;
        Ok(())
    }

    fn read_pending(dir: &Path) -> Option<Pending> {
        serde_json::from_slice(&std::fs::read(dir.join(UPDATE_DIR).join(PENDING)).ok()?).ok()
    }

    /// Ao abrir (portátil). Devolve (em observação, aviso):
    /// - abertura da versão nova: conta a tentativa; a segunda sem chegar aos 10 s faz rollback;
    /// - versão antiga com troca pendente (rollback feito): limpa e avisa.
    pub(super) fn startup(dir: &Path) -> (bool, Option<String>) {
        let notice_file = dir.join(UPDATE_DIR).join(NOTICE);
        let notice = std::fs::read_to_string(&notice_file).ok();
        let _ = std::fs::remove_file(&notice_file);
        let Some(mut p) = read_pending(dir) else { return (false, notice) };
        let me = env!("CARGO_PKG_VERSION");
        if p.to == me {
            p.attempts += 1;
            if p.attempts >= 2 && rollback(dir, &p).is_ok() {
                let _ = relaunch(&dir.join(exe_name()));
                std::process::exit(0);
            }
            let _ = write_pending(dir, &p);
            return (true, notice);
        }
        // Outra versão rodando com a troca pendente: a troca não valeu; arruma a pasta.
        healthy(dir);
        (false, notice)
    }

    /// Volta os `.old` e marca a versão nova para não ser oferecida de novo.
    fn rollback(dir: &Path, p: &Pending) -> Result<()> {
        for e in std::fs::read_dir(dir)?.filter_map(|e| e.ok()) {
            let path = e.path();
            if path.extension().is_some_and(|x| x == "old") {
                let cur = path.with_extension("");
                let _ = std::fs::remove_file(&cur);
                std::fs::rename(&path, &cur)?;
            }
        }
        let u = dir.join(UPDATE_DIR);
        let _ = std::fs::remove_file(u.join(PENDING));
        let _ = std::fs::write(u.join(SKIP), &p.to);
        let _ = std::fs::write(u.join(NOTICE), format!("A {} não abriu direito e o app voltou para a {}. Ela não será oferecida de novo.", p.to, p.from));
        Ok(())
    }

    /// Versão nova está boa: apaga `.old`, os pacotes extraídos e a troca pendente.
    pub(super) fn healthy(dir: &Path) {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.filter_map(|e| e.ok()) {
                if e.path().extension().is_some_and(|x| x == "old") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let u = dir.join(UPDATE_DIR);
        let _ = std::fs::remove_file(u.join(PENDING));
        if let Ok(rd) = std::fs::read_dir(&u) {
            for e in rd.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn tmp(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("tethys-upd-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        fn put(p: &Path, s: &str) {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        }

        fn read(p: &Path) -> String {
            std::fs::read_to_string(p).unwrap()
        }

        #[test]
        fn troca_guarda_os_antigos_e_a_abertura_saudavel_limpa() {
            let d = tmp("swap");
            put(&d.join("tethys.exe"), "v1");
            put(&d.join("VERSION"), "1");
            put(&d.join("data/conta.db"), "conta");
            let st = d.join(UPDATE_DIR).join("2.0.0");
            put(&st.join("tethys.exe"), "v2");
            put(&st.join("VERSION"), "2");
            put(&st.join("NOVO.md"), "novo");
            swap_in(&d, &st, "1.0.0", "2.0.0").unwrap();
            assert_eq!(read(&d.join("tethys.exe")), "v2");
            assert_eq!(read(&d.join("tethys.exe.old")), "v1");
            assert_eq!(read(&d.join("NOVO.md")), "novo");
            assert_eq!(read_pending(&d).unwrap(), Pending { from: "1.0.0".into(), to: "2.0.0".into(), attempts: 0 });
            healthy(&d);
            assert!(!d.join("tethys.exe.old").exists());
            assert!(!st.exists());
            assert!(read_pending(&d).is_none());
            assert_eq!(read(&d.join("data/conta.db")), "conta");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn rollback_devolve_os_antigos_e_pula_a_versao() {
            let d = tmp("rollback");
            put(&d.join("tethys.exe"), "v1");
            let st = d.join(UPDATE_DIR).join("2.0.0");
            put(&st.join("tethys.exe"), "v2");
            swap_in(&d, &st, "1.0.0", "2.0.0").unwrap();
            rollback(&d, &read_pending(&d).unwrap()).unwrap();
            assert_eq!(read(&d.join("tethys.exe")), "v1");
            assert!(!d.join("tethys.exe.old").exists());
            assert_eq!(read(&d.join(UPDATE_DIR).join(SKIP)), "2.0.0");
            assert!(read(&d.join(UPDATE_DIR).join(NOTICE)).contains("voltou para a 1.0.0"));
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn troca_que_falha_no_meio_desfaz_tudo() {
            let d = tmp("undo");
            put(&d.join("a.txt"), "a1");
            put(&d.join("b.txt"), "b1");
            let st = d.join(UPDATE_DIR).join("2.0.0");
            put(&st.join("a.txt"), "a2");
            put(&st.join("b.txt"), "b2");
            // Uma pasta cheia com o nome `b.txt.old` impede guardar o `b.txt` atual: falha no
            // segundo arquivo, depois de o primeiro já ter sido trocado.
            std::fs::create_dir_all(d.join("b.txt.old").join("x")).unwrap();
            assert!(swap_in(&d, &st, "1.0.0", "2.0.0").is_err());
            assert_eq!(read(&d.join("a.txt")), "a1");
            assert_eq!(read(&d.join("b.txt")), "b1");
            assert!(!d.join("a.txt.old").exists());
            assert!(read_pending(&d).is_none());
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}
