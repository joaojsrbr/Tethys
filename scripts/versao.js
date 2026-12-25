#!/usr/bin/env node
// A versão do TETHYS num lugar só: ler, subir e conferir.
//
//   npm run versao                               confere e diz se o próximo merge publica
//   npm run versao -- subir patch "Título"       0.4.0 → 0.4.1 no Cargo.toml, Cargo.lock e
//                                                package.json, e fecha a seção do CHANGELOG
//                                                (patch, minor ou major)
//
// Fonte única: [workspace.package] version no Cargo.toml. "Publica" quer dizer que ainda não existe
// a tag vX.Y.Z no GitHub: o build.yml cria a tag e o Release quando o pull request entra no main.
// Sem dependências.
const { spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..');
const arq = f => path.join(ROOT, f);
const ler = f => fs.readFileSync(arq(f), 'utf8');

const VERSAO_RE = /(\[workspace\.package\][^[]*?\nversion\s*=\s*")(\d+\.\d+\.\d+)(")/;
const LOCK_RE = /(\nname = "tethys-[^"]+"\r?\nversion = ")([^"]+)(")/g;

/** Versão escrita num Cargo.toml (texto), ou null. */
const versaoDe = toml => toml.match(VERSAO_RE)?.[2] ?? null;

/** -1, 0 ou 1, comparando X.Y.Z como números. */
function compara(a, b) {
  const [x, y] = [a, b].map(v => v.split('.').map(Number));
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] < y[i] ? -1 : 1;
  return 0;
}

function proxima(v, tipo) {
  const [maj, min, pat] = v.split('.').map(Number);
  if (tipo === 'major') return `${maj + 1}.0.0`;
  if (tipo === 'minor') return `${maj}.${min + 1}.0`;
  if (tipo === 'patch') return `${maj}.${min}.${pat + 1}`;
  throw new Error(`espera patch, minor ou major (veio "${tipo}")`);
}

/** A seção `## [x.y.z · data]` existe no CHANGELOG? */
const temSecao = (md, v) => new RegExp(`^## \\[${v.replace(/\./g, '\\.')}[ ·\\]]`, 'm').test(md);

/** Fecha o que está em [Não lançado] como a versão `v`. */
function fechaSecao(md, v, data, titulo) {
  const marca = '## [Não lançado]';
  if (!md.includes(marca)) throw new Error(`o CHANGELOG não tem "${marca}"`);
  return md.replace(marca, () => `${marca}\n\n## [${v} · ${data}]${titulo ? ` — ${titulo}` : ''}`);
}

/** O que está errado nos textos das versões. `tags` = versões já publicadas, sem o "v". */
function problemas({ toml, lock, pkg, changelog, tags }) {
  const v = versaoDe(toml);
  if (!v) return ['versão não encontrada em [workspace.package] do Cargo.toml'];
  const erros = [];
  const p = JSON.parse(pkg).version;
  if (p !== v) erros.push(`package.json está em ${p}, e o Cargo.toml em ${v}`);
  const velhos = [...lock.matchAll(LOCK_RE)].filter(m => m[2] !== v);
  if (velhos.length) erros.push(`Cargo.lock ainda está em ${velhos[0][2]} (rode o cargo uma vez)`);
  if (!tags.includes(v)) {
    if (!temSecao(changelog, v)) erros.push(`falta a seção "## [${v} · data] — título" no docs/CHANGELOG.md`);
    const maior = [...tags].sort(compara).pop();
    if (maior && compara(v, maior) < 0) erros.push(`a versão ${v} é menor que a última publicada, ${maior}`);
  }
  return erros;
}

/** Versões com tag no GitHub. Falha de rede é erro: sem isso não dá para saber se publica. */
function tagsPublicadas() {
  const r = spawnSync('git', ['ls-remote', '--tags', '--refs', 'origin', 'v*'], { cwd: ROOT, encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`git ls-remote falhou: ${r.stderr.trim()}`);
  return [...r.stdout.matchAll(/refs\/tags\/v(\d+\.\d+\.\d+)$/gm)].map(m => m[1]);
}

/** Sobe a versão no Cargo.toml, no Cargo.lock e no package.json. Devolve a nova. */
function subir(tipo) {
  const toml = ler('Cargo.toml');
  const v = proxima(versaoDe(toml), tipo);
  fs.writeFileSync(arq('Cargo.toml'), toml.replace(VERSAO_RE, `$1${v}$3`));
  fs.writeFileSync(arq('Cargo.lock'), ler('Cargo.lock').replace(LOCK_RE, `$1${v}$3`));
  fs.writeFileSync(arq('package.json'), ler('package.json').replace(/("version":\s*")[^"]+(")/, `$1${v}$2`));
  return v;
}

module.exports = { versaoDe, compara, proxima, temSecao, fechaSecao, problemas, tagsPublicadas, subir, ler };

if (require.main === module) {
  const [acao, tipo, titulo] = process.argv.slice(2);
  try {
    if (acao === 'subir') {
      // O CHANGELOG primeiro, em memória: sem a seção [Não lançado], nada é gravado.
      const nova = proxima(versaoDe(ler('Cargo.toml')), tipo);
      const d = new Date();
      const data = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
      const md = fechaSecao(ler('docs/CHANGELOG.md'), nova, data, titulo);
      subir(tipo);
      fs.writeFileSync(arq('docs/CHANGELOG.md'), md);
      console.log(`versão ${nova}. Confira a seção dela no docs/CHANGELOG.md.`);
    } else if (acao) {
      throw new Error(`não conheço "${acao}". Use sem nada para conferir, ou: subir patch "Título"`);
    } else {
      const tags = tagsPublicadas();
      const v = versaoDe(ler('Cargo.toml'));
      const erros = problemas({ toml: ler('Cargo.toml'), lock: ler('Cargo.lock'), pkg: ler('package.json'), changelog: ler('docs/CHANGELOG.md'), tags });
      for (const e of erros) console.error(process.env.CI ? `::error::${e}` : `erro: ${e}`);
      if (erros.length) process.exit(1);
      const publica = !tags.includes(v);
      const frase = publica ? `Entrar no main publica a versão ${v}.` : `Entrar no main não publica versão: a ${v} já saiu.`;
      console.log(frase);
      if (process.env.GITHUB_OUTPUT) fs.appendFileSync(process.env.GITHUB_OUTPUT, `versao=${v}\npublica=${publica}\n`);
      if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${frase}\n`);
    }
  } catch (e) {
    console.error(process.env.CI ? `::error::${e.message}` : `erro: ${e.message}`);
    process.exit(1);
  }
}
