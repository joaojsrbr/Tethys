#!/usr/bin/env node
// Cópia dos guias oficiais da Kuro para a versão web.
//
//   node scripts/web-guides.js target/web/guides
//
// Por quê: o servidor dos guias não aceita pedidos de outro site (sem CORS), então o navegador
// não consegue consultá-lo. O build da página roda este script e publica a cópia junto; o Web
// Worker troca os pedidos ao servidor por esses arquivos (`mirror` em crates/tethys-worker).
//
// Fica só o que o app usa de cada guia: título, autor, idioma, curtidas, titulares e reservas, e a
// build (ids, custos, peças, níveis, nomes de atributo em inglês, sequência de golpes). O texto dos guias não é
// copiado. Falhas não quebram o build: guia sem a cópia da build segue só com o time, e sem cópia
// nenhuma o sync web segue sem os guias.
const fs = require('fs');
const path = require('path');

const BASE = 'https://guide-server.aki-game.net';
const OUT = path.resolve(process.argv[2] || 'target/web/guides');
const LANES = 6;

// O servidor só entrega a build no idioma em que o guia foi escrito (`data: null` nos outros).
async function get(p, lang = 'en') {
  const headers = { 'x-language': lang, 'user-agent': 'TETHYS-web-build' };
  let last;
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      const r = await fetch(BASE + p, { headers, signal: AbortSignal.timeout(30000) });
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
    ...pick(g, ['id', 'likeCount', 'modifiedAt']),
    texts: (g.texts || []).map(t => pick(t, ['language', 'introductionName', 'introductionSource'])),
    teammateRecommends: (g.teammateRecommends || []).map(slim.slot),
  }),
  // Build do guia (`/introduction/info`): só ids, custos, peças, níveis e os nomes de atributo e
  // de tipo de habilidade (o que `kuro_guides::guide_from` lê). Os nomes vêm no idioma do guia;
  // o `gbId` é o mesmo em todos.
  named: a => ({ ...pick(a, ['gbId']), texts: ((a && a.texts) || []).map(x => pick(x, ['language', 'name'])) }),
  block: b => b && {
    echoProps: pick(b.echoProps, ['monsterTypeGameBusinessId', 'cost']),
    echoSetEffects: (b.echoSetEffects || []).map(s => pick(s, ['echoSetGroupGameBusinessId', 'echoSet'])),
    echoAttributes: (b.echoAttributes || []).map(a => ({
      cost: a.cost,
      attribute: slim.named(a.attribute),
      attribute2: slim.named(a.attribute2),
    })),
  },
  combo: s => String(s || '').split('\n').map(l => l.trim()).filter(l => l.includes('→')).join('\n'),
  // Guia sem build (o servidor responde `data: null`): a cópia responde igual.
  info: d => d && ({
    id: d.id,
    likeCount: d.likeCount,
    baseTexts: (d.baseTexts || []).map(t => pick(t, ['language', 'introductionSource'])),
    // Da sequência de golpes ficam só as linhas dela ("Intro → Liberação → …"); o texto em volta, não.
    role: { texts: ((d.role && d.role.texts) || []).map(t => ({ skillDisplay: slim.combo(t.skillDisplay) })).filter(t => t.skillDisplay) },
    echo: { main: slim.block(d.echo && d.echo.main), spare: slim.block(d.echo && d.echo.spare) },
    weapon: { items: ((d.weapon && d.weapon.items) || []).map(w => pick(w, ['gbId'])) },
    roleAttribute: { items: ((d.roleAttribute && d.roleAttribute.items) || []).map(a => ({ ...slim.named(a), recommendAmount: a.recommendAmount })) },
    roleSkill: {
      addPointSequence: ((d.roleSkill && d.roleSkill.addPointSequence) || []).map(s => ({
        skillType: slim.named(s.skillType),
        recommendLevel: s.recommendLevel,
        linkNextType: s.linkNextType,
      })),
    },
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
  const failed = [];
  // Roda `work` em cada item, com até LANES pedidos ao mesmo tempo. O que falha fica anotado.
  const each = async (items, name, work) => {
    const queue = [...items];
    let ok = 0;
    await Promise.all(
      Array.from({ length: LANES }, async () => {
        for (let x; (x = queue.shift()) !== undefined; ) {
          try {
            await work(x);
            ok++;
          } catch (e) {
            failed.push(`${name} ${x} (${e.message})`);
          }
        }
      }),
    );
    return ok;
  };
  const guides = new Map(); // guia → idioma em que foi escrito
  const lists = await each(ids, 'lista', async id => {
    const list = (await get(`/introduction/list?roleGbId=${id}`)) || [];
    write(`intro-${id}.json`, list.map(slim.guide));
    for (const g of list) {
      const text = (g.texts || []).find(t => (t.introductionName || '').trim());
      if (Number.isFinite(Number(g.id))) guides.set(Number(g.id), (text && text.language) || 'en');
    }
  });
  const builds = await each(guides.keys(), 'build', async g =>
    write(`info-${g}.json`, slim.info(await get(`/introduction/info?id=${g}`, guides.get(g)))),
  );
  console.log(`guias: ${lists} de ${ids.length} personagens e ${builds} de ${guides.size} builds copiados em ${OUT}`);
  if (failed.length) console.warn(`guias: falharam ${failed.join(', ')}`);
}

main().catch(e => {
  console.warn(`guias: ${e.message}`);
});
