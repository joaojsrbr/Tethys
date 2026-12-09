#!/usr/bin/env node
// Build de release do TETHYS: checa, testa, compila, empacota e gera os metadados de atualização.
//
//   npm run release                    versão atual do Cargo.toml
//   npm run release -- --bump patch    sobe 0.1.0 → 0.1.1 (minor, major também) antes de compilar
//   npm run release -- --skip-checks   pula clippy e testes (só para testar o empacotamento)
//   npm run release -- --channel beta  canal gravado no manifesto (padrão: stable)
//
// Saída em dist/<versão>/:
//   tethys-<versão>-<plataforma>.zip   tethys(.exe) + tethys-sync(.exe) + tethys.ico + README + LICENSE + VERSION
//   SHA256SUMS                         hash de cada artefato (formato do sha256sum)
//   latest.json                        manifesto que o auto-update vai ler (ver docs/BUILD.md)
// e dist/latest.json aponta sempre para a última versão gerada.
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
run(CARGO, ['build', '--release', '-p', 'tethys-app', '-p', 'tethys-cli'], 'compilando em release');

const out = path.join(ROOT, 'dist', version);
const stage = path.join(out, 'stage');
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(stage, { recursive: true });
const bins = [`tethys${EXE}`, `tethys-sync${EXE}`];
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

const name = `tethys-${version}-${target}.zip`;
const archive = path.join(out, name);
zip(stage, archive);
fs.rmSync(stage, { recursive: true, force: true });

const hash = sha256(archive);
const size = fs.statSync(archive).size;
fs.writeFileSync(path.join(out, 'SHA256SUMS'), `${hash}  ${name}\n`);

// Manifesto do auto-update. `url` fica relativo: quem publicar (ex.: GitHub Releases) troca a
// base sem recompilar o app. O app compara `version` (semver) com a dele, baixa `url`, confere
// `sha256` e só então troca o executável.
const manifest = {
  schema: 1,
  app: 'tethys',
  version,
  channel,
  published_at: new Date().toISOString(),
  commit: git(['rev-parse', '--short', 'HEAD']) || null,
  notes: 'docs/CHANGELOG.md',
  artifacts: [{ target, file: name, url: name, size, sha256: hash }],
};
fs.writeFileSync(path.join(out, 'latest.json'), JSON.stringify(manifest, null, 2) + '\n');
fs.writeFileSync(path.join(ROOT, 'dist', 'latest.json'), JSON.stringify({ ...manifest, artifacts: manifest.artifacts.map(a => ({ ...a, url: `${version}/${a.url}` })) }, null, 2) + '\n');

log(c('32', `pronto: dist/${version}/${name} (${(size / 1048576).toFixed(1)} MB)`));
log(`sha256 ${hash}`);
