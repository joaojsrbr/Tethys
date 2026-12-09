#!/usr/bin/env node
// Roda o cargo sem passar pelo cmd.exe.
//
//   node scripts/cargo.js clippy --workspace --all-targets
//
// Por quê: o npm executa os scripts pelo cmd.exe no Windows, e uma entrada malformada
// no PATH (ex.: `C:\Program Files\Tailscale"` com aspas sobrando) faz o cmd parar de
// achar o cargo. Aqui o Node procura o executável sozinho e cai para ~/.cargo/bin.
const { spawn } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');

function findCargo() {
  const exe = process.platform === 'win32' ? 'cargo.exe' : 'cargo';
  const dirs = (process.env.PATH || '')
    .split(path.delimiter)
    .map(d => d.trim().replace(/^"+|"+$/g, ''))
    .filter(Boolean);
  const cargoHome = process.env.CARGO_HOME || path.join(os.homedir(), '.cargo');
  dirs.push(path.join(cargoHome, 'bin'));
  for (const d of dirs) {
    const p = path.join(d, exe);
    if (fs.existsSync(p)) return p;
  }
  return null;
}

module.exports = { findCargo };

if (require.main === module) {
  const cargo = findCargo();
  if (!cargo) {
    console.error('[cargo] cargo não encontrado no PATH nem em ~/.cargo/bin — instale via rustup.');
    process.exit(1);
  }
  const p = spawn(cargo, process.argv.slice(2), { cwd: ROOT, stdio: 'inherit' });
  p.on('exit', code => process.exit(code ?? 1));
  p.on('error', err => {
    console.error(`[cargo] não deu para rodar ${cargo}: ${err.message}`);
    process.exit(1);
  });
}
