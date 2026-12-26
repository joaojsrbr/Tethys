// Ponte do TETHYS (WebAssembly) com o navegador: armazenamento privado (OPFS) dos bancos, fetch
// das imagens e a tela de carregamento da página.

async function root() {
  return await navigator.storage.getDirectory();
}

// [[nome, Uint8Array], ...] de todos os bancos guardados.
export async function opfs_load_all() {
  if (!navigator.storage?.getDirectory) return [];
  // Pede para o navegador não apagar os dados quando faltar espaço (pode ser negado: tudo bem).
  try { await navigator.storage.persist?.(); } catch (_) {}
  const out = [];
  for await (const [name, h] of (await root()).entries()) {
    if (h.kind === 'file' && name.endsWith('.db')) {
      const f = await h.getFile();
      out.push([name, new Uint8Array(await f.arrayBuffer())]);
    }
  }
  return out;
}

export async function opfs_save(name, bytes) {
  // Cópia antes de qualquer await: a memória do WebAssembly pode crescer e invalidar a vista.
  const copy = bytes.slice();
  const h = await (await root()).getFileHandle(name, { create: true });
  const w = await h.createWritable();
  await w.write(copy);
  await w.close();
}

export async function fetch_bytes(url) {
  const r = await fetch(url, { mode: 'cors' });
  if (!r.ok) throw new Error('HTTP ' + r.status);
  return new Uint8Array(await r.arrayBuffer());
}

// Biblioteca pronta publicada com a página (`library/tethys.db.gz`, feita no build): baixa,
// descomprime e devolve os bytes do tethys.db, mostrando o progresso na tela de abertura. null se
// não houver (ex.: build local sem ela) ou se falhar: aí o app abre vazio e sincroniza como antes.
export async function fetch_library(url) {
  const el = document.getElementById('loading');
  try {
    const r = await fetch(url);
    if (!r.ok || !r.body || typeof DecompressionStream === 'undefined') return null;
    const total = Number(r.headers.get('content-length')) || 0;
    const mb = (n) => (n / 1048576).toFixed(0).replace('.', ',');
    let got = 0;
    const count = new TransformStream({
      transform(chunk, ctl) {
        got += chunk.byteLength;
        if (el) el.textContent = total ? `Baixando a biblioteca… ${mb(got)} de ${mb(total)} MB` : `Baixando a biblioteca… ${mb(got)} MB`;
        ctl.enqueue(chunk);
      },
    });
    const plain = r.body.pipeThrough(count).pipeThrough(new DecompressionStream('gzip'));
    const bytes = new Uint8Array(await new Response(plain).arrayBuffer());
    if (el) el.textContent = 'Abrindo a biblioteca…';
    return bytes;
  } catch (e) {
    console.warn('TETHYS: biblioteca pronta indisponível', e);
    if (el) el.textContent = 'Abrindo o TETHYS…';
    return null;
  }
}

// Uma cena do convene: [esqueleto, mapa do recorte, folha de imagem]. Os três arquivos de `base` ficam no
// cache do navegador (as últimas KEEP cenas), então cada cena é baixada uma vez. Com a economia de dados
// do navegador ligada, não baixa: a página usa o fundo de sempre.
export async function scene_load(base, maxSide) {
  const KEEP = 14;
  const cache = await globalThis.caches?.open('tethys-cenas').catch(() => null);
  const get = async (ext, from = base) => {
    const url = `${from}.${ext}`;
    const saved = await cache?.match(url);
    if (saved) return saved;
    if (navigator.connection?.saveData) throw new Error('economia de dados ligada');
    const r = await fetch(url, { mode: 'cors' });
    if (!r.ok) throw new Error('HTTP ' + r.status);
    await cache?.put(url, r.clone()).catch(() => {});
    return r;
  };
  let [skel, atlas, image] = await Promise.all([
    get('skel').then((r) => r.arrayBuffer()),
    get('atlas').then((r) => r.text()),
    get('webp').then((r) => r.blob()),
  ]);
  // Mais de uma folha (separadas por linha vazia no mapa): viram uma só, empilhadas na ordem do mapa.
  const more = atlas.trim().split(/\r?\n[ \t]*\r?\n/).slice(1).map((b) => b.trim().split('\n')[0].trim().replace(/\.\w+$/, ''));
  if (more.length) {
    if (!more.every((n) => /^[\w-]+$/.test(n))) throw new Error('nome de folha inesperado');
    const dir = base.slice(0, base.lastIndexOf('/') + 1);
    const rest = await Promise.all(more.map((n) => get('webp', dir + n).then((r) => r.blob())));
    const parts = await Promise.all([image, ...rest].map((b) => createImageBitmap(b)));
    if (parts.some((b) => b.width !== parts[0].width)) throw new Error('folhas de larguras diferentes');
    const stack = new OffscreenCanvas(parts[0].width, parts.reduce((h, b) => h + b.height, 0));
    let y = 0;
    for (const b of parts) {
      stack.getContext('2d').drawImage(b, 0, y);
      y += b.height;
      b.close();
    }
    image = stack;
  }
  const opts = { premultiplyAlpha: 'premultiply', colorSpaceConversion: 'none' };
  let bitmap = await createImageBitmap(image, opts);
  if (Math.max(bitmap.width, bitmap.height) > maxSide) {
    const k = maxSide / Math.max(bitmap.width, bitmap.height);
    const size = { resizeWidth: Math.round(bitmap.width * k), resizeHeight: Math.round(bitmap.height * k), resizeQuality: 'high' };
    bitmap.close();
    bitmap = await createImageBitmap(image, { ...opts, ...size });
  }
  // As chaves saem na ordem em que entraram: as mais antigas primeiro.
  cache?.keys().then((all) => all.slice(0, Math.max(0, all.length - KEEP * 3)).forEach((k) => cache.delete(k))).catch(() => {});
  return [new Uint8Array(skel), atlas, bitmap];
}

// Abre o seletor de arquivo e devolve [nome, Uint8Array] com até `max` bytes do fim do arquivo
// (logs são grandes e a URL mais recente fica no fim), ou null se a pessoa cancelar.
export function pick_file_tail(max, accept) {
  return new Promise((resolve, reject) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = accept;
    input.addEventListener('cancel', () => resolve(null));
    input.addEventListener('change', async () => {
      const f = input.files?.[0];
      if (!f) return resolve(null);
      try {
        const part = f.slice(Math.max(0, f.size - max));
        resolve([f.name, new Uint8Array(await part.arrayBuffer())]);
      } catch (e) {
        reject(e);
      }
    });
    input.click();
  });
}

// Baixa `bytes` como um arquivo chamado `name` (a pasta de downloads do navegador).
export function download_bytes(name, bytes) {
  const url = URL.createObjectURL(new Blob([bytes.slice()], { type: 'application/octet-stream' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10000);
}

export function page_ready() {
  document.getElementById('loading')?.remove();
}

export function page_error(msg) {
  const el = document.getElementById('loading');
  if (el) el.textContent = msg;
}
