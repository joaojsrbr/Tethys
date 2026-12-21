#!/usr/bin/env node
// Build de release do TETHYS: checa, testa, compila, empacota e gera os metadados de atualização.
//
//   npm run release                    versão atual do Cargo.toml
//   npm run release -- --bump patch    sobe 0.1.0 → 0.1.1 (minor, major também) antes de compilar
//   npm run release -- --skip-checks   pula clippy e testes (só para testar o empacotamento)
//   npm run release -- --channel beta  canal gravado no manifesto (padrão: stable)
//
// Saída em dist/<versão>/:
//   tethys-<versão>-<plataforma>-portable.zip   tethys(.exe) + tethys-sync(.exe) + tethys-input(.exe) + tethys.ico + README + LICENSE + VERSION
//   tethys-<versão>-<plataforma>-setup.exe      instalador (Inno Setup; só no Windows e se o ISCC existir)
//   SHA256SUMS                                  hash de cada artefato (formato do sha256sum)
//   latest.json                                 manifesto que o auto-update vai ler (ver docs/BUILD.md)
//   RELEASE_NOTES.md                            texto do Release, tirado da seção da versão no CHANGELOG
// e dist/latest.json e dist/RELEASE_NOTES.md apontam sempre para a última versão gerada.
//
// O instalador precisa do Inno Setup 6 (ISCC.exe): variável ISCC, a pasta padrão ou o PATH. Sem
// ele, o release sai só com o portátil (no CI, com a variável CI definida, falta dele é erro).
//
// Fonte única da versão: [workspace.package] version no Cargo.toml (o app lê com
// env!("CARGO_PKG_VERSION")). Sem dependências: só Node + cargo.
const { spawnSync } = require('child_process');
const crypto = require('crypto');
const fs = require('fs');
const os = require('os');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const CARGO = require('./cargo').findCargo();
const argv = process.argv.slice(2);
const opt = name => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : undefined;
};
const flag = name => argv.includes(name);
const WIN = process.platform === 'win32';
const EXE = WIN ? '.exe' : '';

const c = (code, s) => (process.stdout.isTTY ? `\x1b[${code}m${s}\x1b[0m` : s);
const log = msg => console.log(`${c('36', '[release]')} ${msg}`);
const die = msg => {
  console.error(`${c('31', '[release]')} ${msg}`);
  process.exit(1);
};

function run(cmd, args, label) {
  log(label);
  const r = spawnSync(cmd, args, { cwd: ROOT, stdio: 'inherit' });
  if (r.status !== 0) die(`${label}: falhou (código ${r.status})`);
}

// --- Versão ---------------------------------------------------------------------------------
const cargoToml = path.join(ROOT, 'Cargo.toml');
const VERSION_RE = /(\[workspace\.package\][^[]*?\nversion\s*=\s*")(\d+)\.(\d+)\.(\d+)(")/;

function readVersion() {
  const m = fs.readFileSync(cargoToml, 'utf8').match(VERSION_RE);
  if (!m) die('versão não encontrada em [workspace.package] do Cargo.toml');
  return [Number(m[2]), Number(m[3]), Number(m[4])];
}

function bump(kind) {
  let [maj, min, pat] = readVersion();
  if (kind === 'major') [maj, min, pat] = [maj + 1, 0, 0];
  else if (kind === 'minor') [min, pat] = [min + 1, 0];
  else if (kind === 'patch') pat += 1;
  else die(`--bump espera patch, minor ou major (veio "${kind}")`);
  const next = `${maj}.${min}.${pat}`;
  const src = fs.readFileSync(cargoToml, 'utf8').replace(VERSION_RE, `$1${next}$5`);
  fs.writeFileSync(cargoToml, src);
  // package.json acompanha (só informativo; o npm aqui é só atalho).
  const pj = path.join(ROOT, 'package.json');
  const pkg = JSON.parse(fs.readFileSync(pj, 'utf8'));
  pkg.version = next;
  fs.writeFileSync(pj, JSON.stringify(pkg, null, 2) + '\n');
  log(`versão: ${c('33', next)}`);
  return next;
}

function git(args) {
  const r = spawnSync('git', args, { cwd: ROOT, encoding: 'utf8' });
  return r.status === 0 ? r.stdout.trim() : '';
}

function sha256(file) {
  return crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

function zip(srcDir, out) {
  fs.rmSync(out, { force: true });
  // Windows 10+ e macOS têm bsdtar; `-a` escolhe o formato pela extensão (.zip). No Windows usa o
  // tar.exe do sistema: o do Git Bash (GNU) vem antes no PATH e não entende `-a` nem `D:\…`.
  const tar = WIN ? path.join(process.env.SystemRoot || 'C:\\Windows', 'System32', 'tar.exe') : 'tar';
  const r = spawnSync(tar, ['-a', '-c', '-f', out, '-C', srcDir, '.'], { stdio: 'inherit' });
  if (r.status !== 0) die('falha ao gerar o .zip (precisa do tar do sistema)');
}

// --- Fluxo ----------------------------------------------------------------------------------
if (!CARGO) die('cargo não encontrado — instale via rustup.');
const version = opt('--bump') ? bump(opt('--bump')) : readVersion().join('.');
const channel = opt('--channel') || 'stable';
const target = `${process.platform === 'win32' ? 'windows' : process.platform}-${os.arch()}`;
log(`TETHYS ${c('33', version)} · ${target} · canal ${channel}`);

if (!flag('--skip-checks')) {
  run(CARGO, ['clippy', '--workspace', '--all-targets', '--', '-D', 'warnings'], 'clippy (avisos viram erro)');
  run(CARGO, ['test', '--workspace'], 'testes');
}
run(CARGO, ['build', '--release', '-p', 'tethys-app', '-p', 'tethys-cli', '-p', 'tethys-input'], 'compilando em release');

const out = path.join(ROOT, 'dist', version);
const stage = path.join(out, 'stage');
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(stage, { recursive: true });
const bins = [`tethys${EXE}`, `tethys-sync${EXE}`, `tethys-input${EXE}`];
for (const b of bins) {
  const from = path.join(ROOT, 'target', 'release', b);
  if (!fs.existsSync(from)) die(`não achei ${from}`);
  fs.copyFileSync(from, path.join(stage, b));
}
// Ícone do app (gerado pelo próprio binário, sem abrir janela) para atalhos e instaladores.
{
  const r = spawnSync(path.join(stage, `tethys${EXE}`), ['--export-icon', path.join(out, 'icon')], { stdio: 'inherit' });
  if (r.status !== 0) die('falha ao exportar o ícone');
  fs.copyFileSync(path.join(out, 'icon', 'tethys.ico'), path.join(stage, 'tethys.ico'));
  fs.rmSync(path.join(out, 'icon'), { recursive: true, force: true });
}
for (const f of ['README.md', 'LICENSE']) {
  if (fs.existsSync(path.join(ROOT, f))) fs.copyFileSync(path.join(ROOT, f), path.join(stage, f));
}
fs.writeFileSync(path.join(stage, 'VERSION'), `${version}\n`);

// --- Portátil: o zip, roda de qualquer pasta e guarda os dados em <pasta>\data ---------------
const artifacts = [];
const add = (kind, file) => {
  const p = path.join(out, file);
  artifacts.push({ kind, target, file, url: file, size: fs.statSync(p).size, sha256: sha256(p) });
};
const portable = `tethys-${version}-${target}-portable.zip`;
zip(stage, path.join(out, portable));
add('portable', portable);

// --- Instalador: o mesmo conteúdo + o marcador que manda os dados para %LOCALAPPDATA%\Tethys ---
function findIscc() {
  const cands = [process.env.ISCC, path.join(process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', 'Inno Setup 6', 'ISCC.exe'), path.join(process.env.LOCALAPPDATA || '', 'Programs', 'Inno Setup 6', 'ISCC.exe')];
  for (const c of cands) if (c && fs.existsSync(c)) return c;
  const r = spawnSync(WIN ? 'where' : 'which', ['iscc'], { encoding: 'utf8' });
  return r.status === 0 ? r.stdout.split(/\r?\n/)[0].trim() : null;
}
if (WIN) {
  const iscc = findIscc();
  if (iscc) {
    fs.writeFileSync(path.join(stage, 'tethys.installed'), 'Instalado pelo setup: os dados ficam em %LOCALAPPDATA%\\Tethys.\n');
    const setup = `tethys-${version}-${target}-setup`;
    run(iscc, ['/Q', `/DAppVersion=${version}`, `/DStage=${stage}`, `/DOutDir=${out}`, `/DOutName=${setup}`, path.join(ROOT, 'installer', 'tethys.iss')], 'instalador (Inno Setup)');
    add('installer', `${setup}.exe`);
  } else if (process.env.CI) {
    die('Inno Setup (ISCC.exe) não encontrado: o CI precisa gerar o instalador');
  } else {
    log(c('33', 'Inno Setup não encontrado: saindo só com o portátil (defina ISCC ou instale o Inno Setup 6)'));
  }
}
fs.rmSync(stage, { recursive: true, force: true });

fs.writeFileSync(path.join(out, 'SHA256SUMS'), artifacts.map(a => `${a.sha256}  ${a.file}\n`).join(''));

// --- Notas do Release: a seção desta versão no CHANGELOG, com o que baixar no topo ------------
function changelogSection(v) {
  const md = fs.readFileSync(path.join(ROOT, 'docs', 'CHANGELOG.md'), 'utf8');
  const start = md.search(new RegExp(`^## \\[${v.replace(/\./g, '\\.')}[ ·\\]]`, 'm'));
  if (start < 0) return null;
  const rest = md.slice(start);
  const next = rest.slice(3).search(/^## \[/m);
  const sec = next < 0 ? rest : rest.slice(0, next + 3);
  const [head, ...body] = sec.trimEnd().split('\n');
  return { title: head.replace(/^## \[[^\]]*\]\s*(—\s*)?/, '').trim(), body: body.join('\n').trim() };
}
const prevTag = git(['describe', '--tags', '--abbrev=0', `v${version}^`]) || git(['describe', '--tags', '--abbrev=0']);
const sec = changelogSection(version);
const repo = 'https://github.com/joaojsrbr/Tethys';
const setupFile = artifacts.find(a => a.kind === 'installer');
const dl = [
  '## Qual baixar',
  '',
  '| | Arquivo | Para quem |',
  '|---|---|---|',
  ...(setupFile ? [`| **Instalador** | \`${setupFile.file}\` | Instala no seu usuário (sem administrador), cria o atalho no Iniciar e guarda os dados em \`%LOCALAPPDATA%\\Tethys\`. |`] : []),
  `| **Portátil** | \`${portable}\` | Extraia em qualquer pasta e abra o \`tethys.exe\`. Os dados ficam em \`data\\\` ao lado dele: dá para levar num pendrive. |`,
  '',
  'Confira o download com o `SHA256SUMS`. O `latest.json` é o manifesto do auto-update.',
];
const notes = [
  sec ? `# ${sec.title || `TETHYS ${version}`}` : `# TETHYS ${version}`,
  '',
  ...dl,
  '',
  sec ? sec.body : '_Esta versão ainda não tem seção no CHANGELOG._',
  '',
  ...(prevTag && prevTag !== `v${version}` ? [`**Comparação completa:** [${prevTag}...v${version}](${repo}/compare/${prevTag}...v${version})`] : []),
  '',
].join('\n');
fs.writeFileSync(path.join(out, 'RELEASE_NOTES.md'), notes);
fs.writeFileSync(path.join(ROOT, 'dist', 'RELEASE_NOTES.md'), notes);

// Manifesto do auto-update. `url` fica relativo: quem publicar (ex.: GitHub Releases) troca a
// base sem recompilar o app. O app compara `version` (semver) com a dele, escolhe o artefato do
// mesmo `kind` que ele é (portátil ou instalado), baixa `url`, confere `sha256` e só então troca.
const manifest = {
  schema: 1,
  app: 'tethys',
  version,
  channel,
  published_at: new Date().toISOString(),
  commit: git(['rev-parse', '--short', 'HEAD']) || null,
  notes: 'docs/CHANGELOG.md',
  artifacts,
};
fs.writeFileSync(path.join(out, 'latest.json'), JSON.stringify(manifest, null, 2) + '\n');
fs.writeFileSync(path.join(ROOT, 'dist', 'latest.json'), JSON.stringify({ ...manifest, artifacts: artifacts.map(a => ({ ...a, url: `${version}/${a.url}` })) }, null, 2) + '\n');

for (const a of artifacts) log(c('32', `pronto: dist/${version}/${a.file} (${(a.size / 1048576).toFixed(1)} MB)`));
