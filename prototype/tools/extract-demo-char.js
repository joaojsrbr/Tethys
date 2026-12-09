// Gera prototype/hero-collapse.data.js com UM personagem (só para testes da demo).
// Uso: node prototype/tools/extract-demo-char.js [id]   (padrão: 1312 Suoming)
const fs = require('fs');
const path = require('path');

const ROOT = path.resolve(__dirname, '..', '..');
const APP = path.join(ROOT, 'data', 'app');
const id = Number(process.argv[2] || 1312);

const lib = JSON.parse(fs.readFileSync(path.join(APP, 'library.json'), 'utf8'));
const det = JSON.parse(fs.readFileSync(path.join(APP, 'details', `${id}.json`), 'utf8'));
const res = lib.resonators.find(r => r.id === id);
if (!res) throw new Error(`Resonator ${id} não está em library.json`);

const el = lib.elements.find(e => e.id === res.element_id);
const wt = lib.weapon_types.find(w => w.id === res.weapon_type_id);
const asset = p => (p ? `../data/app/${p}` : null);
const pick = key => det.profile.find(p => p.key === key)?.value ?? null;

const out = {
  id,
  syncedAt: lib.meta.synced_at_unix,
  name: res.name.pt || res.name.en,
  rarity: res.rarity,
  element: { key: el.key, name: el.name.pt, icon: asset(el.icon) },
  weapon: { name: wt.name.pt, icon: asset(wt.icon) },
  art: { banner: asset(det.art.banner), portrait: asset(det.art.portrait), card: asset(det.art.card) },
  intro: det.intro,
  tags: det.tags.map(t => ({ name: t.name, description: t.description, color: `#${t.color}`, icon: asset(t.icon) })),
  ficha: [
    ['Elemento', el.name.pt],
    ['Arma', wt.name.pt],
    ['Raridade', `${res.rarity} estrelas`],
    ['Origem', pick('country')],
    ['Afiliação', pick('influence')],
    ['Poder', pick('talent')],
  ].filter(([, v]) => v),
  skills: det.skills.map(s => ({ kind: s.kind, name: s.name, description: s.description })),
  stories: det.stories.slice(0, 3),
};

const dest = path.join(ROOT, 'prototype', 'hero-collapse.data.js');
fs.writeFileSync(dest, `// gerado por tools/extract-demo-char.js — não editar\nwindow.DEMO_CHAR = ${JSON.stringify(out, null, 1)};\n`);
console.log(`ok: ${out.name} (#${id}) -> ${path.relative(ROOT, dest)}`);
