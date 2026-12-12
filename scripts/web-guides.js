#!/usr/bin/env node
// Cópia dos guias oficiais da Kuro para a versão web.
//
//   node scripts/web-guides.js target/web/guides
//
// Por quê: o servidor dos guias não aceita pedidos de outro site (sem CORS), então o navegador
// não consegue consultá-lo. O build da página roda este script e publica a cópia junto; o Web
// Worker troca os pedidos ao servidor por esses arquivos (`mirror` em crates/tethys-worker).
//
// Fica só o que o app usa para montar as equipes (ids, curtidas, titulares e reservas, autor);
// o texto dos guias não é copiado. Falhas não quebram o build: sem a cópia, o sync web segue
// sem as equipes, como antes.
const fs = require('fs');
const path = require('path');

const BASE = 'https://guide-server.aki-game.net';
const OUT = path.resolve(process.argv[2] || 'target/web/guides');
const LANES = 6;
const HEADERS = { 'x-language': 'en', 'user-agent': 'TETHYS-web-build' };

async function get(p) {
  let last;
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const r = await fetch(BASE + p, { headers: HEADERS, signal: AbortSignal.timeout(30000) });
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      const j = await r.json();
      if (j.code !== 200) throw new Error(`code ${j.code}`);
      return j.data;
    } catch (e) {
      last = e;
      await new Promise(res => setTimeout(res, 500 * (attempt + 1)));
    }
  }
  throw new Error(`${p}: ${last && last.message}`);
}

const pick = (o, keys) => Object.fromEntries(keys.filter(k => o && o[k] !== undefined).map(k => [k, o[k]]));
const slim = {
  role: r => pick(r, ['roleGbId', 'mayRoleGbId']),
  slot: s => ({ main: pick(s.main, ['roleGbId']), spares: (s.spares || []).map(x => pick(x, ['roleGbId'])) }),
  guide: g => ({
    ...pick(g, ['id', 'likeCount']),
    texts: (g.texts || []).map(t => pick(t, ['introductionSource'])),
    teammateRecommends: (g.teammateRecommends || []).map(slim.slot),
  }),
};

const write = (name, data) => fs.writeFileSync(path.join(OUT, name), JSON.stringify({ code: 200, data }));

async function main() {
  fs.mkdirSync(OUT, { recursive: true });
  let roles;
  try {
    roles = await get('/role/avatar/list');
  } catch (e) {
    console.warn(`guias: lista de personagens indisponível (${e.message}); a web segue sem equipes.`);
    return;
  }
  write('roles.json', roles.map(slim.role));
  const ids = [...new Set(roles.map(r => Number(r.roleGbId)).filter(Number.isFinite))];
  let ok = 0;
  const failed = [];
  const queue = [...ids];
  await Promise.all(
    Array.from({ length: LANES }, async () => {
      for (let id; (id = queue.shift()) !== undefined; ) {
        try {
          const guides = await get(`/introduction/list?roleGbId=${id}`);
          write(`intro-${id}.json`, (guides || []).map(slim.guide));
          ok++;
        } catch (e) {
          failed.push(`${id} (${e.message})`);
        }
      }
    }),
  );
  console.log(`guias: ${ok} de ${ids.length} personagens copiados em ${OUT}`);
  if (failed.length) console.warn(`guias: falharam ${failed.join(', ')}`);
}

main().catch(e => {
  console.warn(`guias: ${e.message}`);
});
