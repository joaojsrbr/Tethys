// npm run test:pr   (roda no CI, no job "Versão")
const test = require('node:test');
const assert = require('node:assert/strict');
const { versaoDe, compara, proxima, fechaSecao, temSecao, problemas } = require('./versao');
const { dependencias, ordena, faltaNoTexto } = require('./fila');
const { parseArgs } = require('./dev');

const toml = v => `[workspace]\nmembers = []\n\n[workspace.package]\nedition = "2024"\nversion = "${v}"\n`;
const base = {
  toml: toml('0.5.0'),
  lock: '\nname = "tethys-app"\nversion = "0.5.0"\n\nname = "serde"\nversion = "1.0.0"\n',
  pkg: '{"version":"0.5.0"}',
  changelog: '## [Não lançado]\n\n## [0.5.0 · 2026-12-26] — Nome\n',
  tags: ['0.3.0', '0.4.0'],
};
const pr = (number, body = '', draft = false) => ({ number, body, draft });
const situacoes = prs => Object.fromEntries(ordena(prs).map(f => [f.numero, f.por ? `${f.situacao} #${f.por}` : f.situacao]));

test('lê, compara e sobe a versão como número', () => {
  assert.equal(versaoDe(toml('0.10.2')), '0.10.2');
  assert.equal(compara('0.10.0', '0.9.9'), 1);
  assert.deepEqual(['patch', 'minor', 'major'].map(t => proxima('0.4.9', t)), ['0.4.10', '0.5.0', '1.0.0']);
  assert.throws(() => proxima('0.4.0', 'grande'));
});

test('a versão nova precisa bater em todos os arquivos e ter seção', () => {
  assert.deepEqual(problemas(base), []);
  assert.match(problemas({ ...base, pkg: '{"version":"0.4.0"}' })[0], /package\.json/);
  assert.match(problemas({ ...base, lock: base.lock.replace('0.5.0', '0.4.0') })[0], /Cargo\.lock/);
  assert.match(problemas({ ...base, changelog: '## [Não lançado]\n' })[0], /CHANGELOG/);
  assert.match(problemas({ ...base, tags: ['0.10.0'] })[0], /menor que a última publicada, 0\.10\.0/);
});

test('versão que já saiu não cobra seção nova', () => {
  assert.deepEqual(problemas({ ...base, changelog: '', tags: ['0.5.0'] }), []);
});

test('fechar a seção deixa um [Não lançado] vazio em cima', () => {
  const md = fechaSecao('## [Não lançado]\n\n- item\n', '0.5.0', '2026-12-26', 'Nome');
  assert.equal(md, '## [Não lançado]\n\n## [0.5.0 · 2026-12-26] — Nome\n\n- item\n');
  assert.ok(temSecao(md, '0.5.0') && !temSecao(md, '0.5'));
});

test('um só PR tem a vez: o pronto mais antigo', () => {
  assert.deepEqual(situacoes([pr(9), pr(7), pr(5, '', true)]), { 5: 'rascunho', 7: 'vez', 9: 'espera #7' });
  assert.deepEqual(situacoes([]), {});
  assert.deepEqual(situacoes([pr(3, '', true)]), { 3: 'rascunho' });
});

test('quem depende de um PR aberto espera por ele', () => {
  assert.deepEqual(situacoes([pr(7, 'Depende de #9'), pr(9)]), { 7: 'espera #9', 9: 'vez' });
  // O #9 já entrou: a dependência não trava mais.
  assert.deepEqual(situacoes([pr(7, 'Depende de #9')]), { 7: 'vez' });
  // Um dependendo do outro não deixa a fila sem ninguém.
  assert.equal(situacoes([pr(7, 'depende do #9'), pr(9, 'depende do #7')])[7], 'vez');
});

test('dependências: vários números, e o exemplo do modelo não conta', () => {
  assert.deepEqual(dependencias('Depende de #12 e #13, e fecha #14'), [12, 13]);
  assert.deepEqual(dependencias('<!-- Depende de #12 -->'), []);
});

test('o texto do PR precisa das seções preenchidas', () => {
  const cheio = '## O que muda\r\n- x\r\n\r\n## Issues\r\nCloses #2\r\n\r\n## Como conferir\r\n1. y\r\n\r\n## Ao aceitar\r\nNão publica.\r\n';
  assert.deepEqual(faltaNoTexto(cheio), []);
  assert.deepEqual(faltaNoTexto(cheio.replace('1. y', '<!-- passos -->')), ['Como conferir']);
  assert.equal(faltaNoTexto(null).length, 4);
  // "Fecha #2" não fecha nada no GitHub; "Sem issue" precisa do motivo.
  for (const ruim of ['Fecha #2', '#2', 'Sem issue']) assert.match(faltaNoTexto(cheio.replace('Closes #2', ruim))[0], /^Issues, com/, ruim);
  for (const bom of ['- Fixes #2', 'Sem issue: erro de digitação.']) assert.deepEqual(faltaNoTexto(cheio.replace('Closes #2', bom)), [], bom);
});

test('dev.js escolhe o perfil do cargo e repassa os argumentos do app', () => {
  assert.deepEqual(parseArgs([]), { profile: 'dev', targetDir: 'debug', runDir: 'dev-run', cargoFlags: [], appArgs: [] });
  assert.deepEqual(parseArgs(['--local', '--view', 'sky']), {
    profile: 'local',
    targetDir: 'local',
    runDir: 'dev-run-local',
    cargoFlags: ['--profile', 'local'],
    appArgs: ['--view', 'sky'],
  });
  assert.deepEqual(parseArgs(['--profile', 'local']), {
    profile: 'local',
    targetDir: 'local',
    runDir: 'dev-run-local',
    cargoFlags: ['--profile', 'local'],
    appArgs: [],
  });
  assert.deepEqual(parseArgs(['--profile=dev', '--view', 'farm']), {
    profile: 'dev',
    targetDir: 'debug',
    runDir: 'dev-run',
    cargoFlags: [],
    appArgs: ['--view', 'farm'],
  });
  assert.deepEqual(parseArgs(['--release', '--', '--local']), {
    profile: 'release',
    targetDir: 'release',
    runDir: 'dev-run-release',
    cargoFlags: ['--release'],
    appArgs: ['--local'],
  });
  assert.throws(() => parseArgs(['--profile']), /--profile/);
  assert.throws(() => parseArgs(['--profile=']), /--profile/);
});
