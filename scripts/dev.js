#!/usr/bin/env node
// Modo dev do TETHYS: recompila a cada arquivo salvo e reinicia o app sozinho.
//
//   npm run dev                              abre o app em dev e fica observando crates/
//   npm run dev:local                        compila no perfil local (opt-level 3 + incremental, sem LTO)
//   npm run dev -- --view resonator:1512     argumentos depois de "--" vão para o app
//   npm run dev -- --local                   mesmo que npm run dev:local
//   npm run dev -- --release                 compila em release (LTO completo, mais lento)
//   npm run dev -- --profile <nome>          compila com um perfil customizado do Cargo.toml
//
// Como evita o "Acesso negado" do Windows: o app roda de uma CÓPIA do executável
// (target/dev-run/), então o cargo pode sobrescrever target/<perfil>/tethys.exe com o app
// aberto. O app antigo continua na tela durante a compilação; só é trocado se compilar.
//
// No terminal: "r" + Enter recompila e reabre; "q" + Enter (ou Ctrl+C) sai.
// Sem dependências: só Node.
const { spawn, spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const WIN = process.platform === 'win32';
const exeName = WIN ? 'tethys.exe' : 'tethys';

/** Interpreta flags de perfil do dev.js e separa os argumentos repassados ao app. */
function parseArgs(argv) {
  let profile = 'dev';
  const appArgs = [];
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--') {
      appArgs.push(...argv.slice(i + 1));
      break;
    }
    if (a === '--release') {
      profile = 'release';
    } else if (a === '--local') {
      profile = 'local';
    } else if (a === '--profile') {
      const next = argv[i + 1];
      if (!next || next.startsWith('-')) throw new Error('--profile espera o nome do perfil (ex.: --profile local)');
      profile = next;
      i++;
    } else if (a.startsWith('--profile=')) {
      const val = a.slice('--profile='.length);
      if (!val) throw new Error('--profile espera o nome do perfil (ex.: --profile=local)');
      profile = val;
    } else {
      appArgs.push(a);
    }
  }
  const targetDir = profile === 'dev' ? 'debug' : profile;
  const runDir = profile === 'dev' ? 'dev-run' : `dev-run-${profile}`;
  const cargoFlags = profile === 'dev' ? [] : profile === 'release' ? ['--release'] : ['--profile', profile];
  return { profile, targetDir, runDir, cargoFlags, appArgs };
}

module.exports = { parseArgs };

if (require.main === module) {
const { profile, targetDir, runDir, cargoFlags, appArgs } = parseArgs(process.argv.slice(2));
const BUILT = path.join(ROOT, 'target', targetDir, exeName);
const RUN_DIR = path.join(ROOT, 'target', runDir);
const RUN_EXE = path.join(RUN_DIR, exeName);
// Caminho absoluto do cargo (não depende do PATH do cmd; ver scripts/cargo.js).
const CARGO = require('./cargo').findCargo() || 'cargo';

// Dados: por padrão a pasta do repositório (data/app), como nos testes; TETHYS_DATA_DIR vence.
const env = { ...process.env };
if (!env.TETHYS_DATA_DIR) {
  env.TETHYS_DATA_DIR = path.join(ROOT, 'data', 'app');
}

const c = (code, s) => (process.stdout.isTTY ? `\x1b[${code}m${s}\x1b[0m` : s);
const log = msg => console.log(`${c('36', '[dev]')} ${msg}`);
const time = () => new Date().toLocaleTimeString('pt-BR');

let app = null;        // processo do app
let building = false;  // compilação em andamento
let pending = false;   // mudança chegou durante a compilação
let quitting = false;

function build() {
  return new Promise(resolve => {
    const t0 = Date.now();
    log(`compilando (${profile})…`);
    const args = ['build', ...cargoFlags, '-p', 'tethys-app', '-p', 'tethys-input'];
    const p = spawn(CARGO, args, { cwd: ROOT, stdio: 'inherit' });
    p.on('exit', code => {
      const s = ((Date.now() - t0) / 1000).toFixed(1);
      if (code === 0) log(c('32', `ok em ${s}s · ${time()}`));
      else log(c('31', `falhou em ${s}s — o app aberto continua o anterior`));
      resolve(code === 0);
    });
    p.on('error', err => {
      log(c('31', `não deu para rodar o cargo: ${err.message}`));
      resolve(false);
    });
  });
}

// Fecha o app pedindo com educação (o eframe salva o estado ao fechar); força após 3 s.
function stop() {
  return new Promise(resolve => {
    if (!app || app.exitCode !== null) return resolve();
    const proc = app;
    app = null; // reinício intencional: não avisar "app fechado"
    const timer = setTimeout(() => {
      if (WIN) spawnSync('taskkill', ['/PID', String(proc.pid), '/T', '/F'], { stdio: 'ignore' });
      else proc.kill('SIGKILL');
    }, 3000);
    proc.once('exit', () => {
      clearTimeout(timer);
      resolve();
    });
    if (WIN) spawnSync('taskkill', ['/PID', String(proc.pid)], { stdio: 'ignore' });
    else proc.kill('SIGTERM');
  });
}

function start() {
  fs.mkdirSync(RUN_DIR, { recursive: true });
  fs.copyFileSync(BUILT, RUN_EXE);
  // O overlay de botões (aba Rotação ao vivo) mora ao lado do app. Aberto, o arquivo está em
  // uso: fica o anterior até fechar.
  const overlay = path.join(path.dirname(BUILT), WIN ? 'tethys-input.exe' : 'tethys-input');
  if (fs.existsSync(overlay)) {
    try {
      fs.copyFileSync(overlay, path.join(RUN_DIR, path.basename(overlay)));
    } catch {
      log('overlay aberto: fica a versão anterior até fechar');
    }
  }
  const proc = spawn(RUN_EXE, appArgs, { cwd: ROOT, env, stdio: 'inherit' });
  app = proc;
  log(`app aberto${appArgs.length ? ` (${appArgs.join(' ')})` : ''}`);
  proc.on('exit', code => {
    if (app === proc && !quitting) {
      app = null;
      log(`app fechado (código ${code}). Salve um arquivo ou digite "r" + Enter para abrir de novo.`);
    }
  });
}

async function cycle() {
  if (building) {
    pending = true;
    return;
  }
  building = true;
  do {
    pending = false;
    const ok = await build();
    if (ok && !pending) {
      await stop();
      start();
    }
  } while (pending);
  building = false;
}

// Observa o código e os assets embutidos; ignora target/ e arquivos temporários de editor.
let debounce = null;
function changed(file) {
  if (!file || /(^|[\\/])target[\\/]/.test(file)) return;
  if (!/\.(rs|toml|ttf|otf|png|svg|webp|json)$/i.test(file)) return;
  clearTimeout(debounce);
  debounce = setTimeout(() => {
    log(`mudou: ${file}`);
    cycle();
  }, 250);
}
fs.watch(path.join(ROOT, 'crates'), { recursive: true }, (_, f) => changed(f && path.join('crates', f)));
fs.watch(path.join(ROOT, 'Cargo.toml'), () => changed('Cargo.toml'));

async function quit() {
  if (quitting) return;
  quitting = true;
  log('saindo…');
  await stop();
  process.exit(0);
}
process.on('SIGINT', quit);
process.on('SIGTERM', quit);
if (process.stdin.isTTY) {
  process.stdin.setEncoding('utf8');
  process.stdin.on('data', s => {
    const cmd = s.trim().toLowerCase();
    if (cmd === 'r') cycle();
    if (cmd === 'q') quit();
  });
}

log(`observando crates/ (${profile}) — salve um arquivo para recompilar · "r" recompila · "q" sai`);
cycle();
}
