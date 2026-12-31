// Ponte do TETHYS (WebAssembly) com o navegador: armazenamento privado (OPFS) dos bancos, fetch
// das imagens e a tela de carregamento da página.

async function root() {
  return await navigator.storage.getDirectory();
}

// [[nome, File], ...] dos bancos e dos pacotes de imagens guardados. Só o endereço: o conteúdo vem por `read_piece`.
export async function opfs_files() {
  if (!navigator.storage?.getDirectory) return [];
  // Pede para o navegador não apagar os dados quando faltar espaço (pode ser negado: tudo bem).
  try { await navigator.storage.persist?.(); } catch (_) {}
  const out = [];
  for await (const [name, h] of (await root()).entries()) {
    if (h.kind === 'file' && /\.(db|pack)$/.test(name)) {
      out.push([name, await h.getFile()]);
    }
  }
  return out;
}

// `n` bytes de `file` (File ou Blob) a partir de `from`.
export async function read_piece(file, from, n) {
  return new Uint8Array(await file.slice(from, from + n).arrayBuffer());
}

// Devolve já a memória de `bytes`. Sem isto, os pedaços de um banco se acumulam até o navegador
// resolver limpar, e a página fica com o dobro do tamanho enquanto isso.
export function release(bytes) {
  bytes.buffer.transfer?.(0);
}

// Pedaço da memória do app guardado fora dela, no navegador. Copia na hora, sem passar pelo JavaScript.
export function to_blob(bytes) {
  return new Blob([bytes]);
}

// Guarda os `parts` (Blobs, em ordem) no arquivo `name` e o devolve. Só vale quando fecha: interrompido, fica o de antes.
export async function opfs_save(name, parts) {
  const h = await (await root()).getFileHandle(name, { create: true });
  const w = await h.createWritable();
  await w.write(new Blob(parts));
  await w.close();
  return await h.getFile();
}

export async function opfs_remove(name) {
  await (await root()).removeEntry(name);
}

// Recarrega a página, no máximo uma vez por aba. false se já recarregou.
export function reload_once() {
  try {
    if (sessionStorage.getItem('tethys-recarregou')) return false;
    sessionStorage.setItem('tethys-recarregou', '1');
  } catch (_) {
    return false;
  }
  location.reload();
  return true;
}

export async function fetch_bytes(url) {
  const r = await fetch(url, { mode: 'cors' });
  if (!r.ok) throw new Error('HTTP ' + r.status);
  return new Uint8Array(await r.arrayBuffer());
}

// Um arquivo da biblioteca pronta, publicada com a página (pasta `library`, feita no build): baixa direto
// para o arquivo `name` do armazenamento (descomprimindo, se for `.gz`), mostra `what` e o progresso na
// tela de abertura, e devolve o arquivo. Sem armazenamento (ou sem espaço nele), devolve um Blob que vale
// até fechar a página. null se o arquivo não existe (ex.: build local sem biblioteca) ou se falhar.
export async function fetch_file(url, name, what) {
  const el = document.getElementById('loading');
  if (url.endsWith('.gz') && typeof DecompressionStream === 'undefined') return null;
  let made = false;
  try {
    const plain = await open_url(url, what, el);
    if (!plain) return null;
    const h = await (await root()).getFileHandle(name, { create: true });
    made = true;
    // Interrompido no meio, o `pipeTo` descarta o que gravou.
    await plain.pipeTo(await h.createWritable());
    return await h.getFile();
  } catch (e) {
    console.warn('TETHYS: não deu para guardar ' + name, e);
    if (made) await root().then((r) => r.removeEntry(name)).catch(() => {});
  }
  try {
    const plain = await open_url(url, what, el);
    return plain && (await new Response(plain).blob());
  } catch (e) {
    console.warn('TETHYS: não deu para baixar ' + url, e);
    if (el) el.textContent = 'Abrindo o TETHYS…';
    return null;
  }
}

// O conteúdo de `url` (descomprimido, se for `.gz`), à medida que chega. null se o arquivo não existe.
async function open_url(url, what, el) {
  const r = await fetch(url);
  if (!r.ok || !r.body) return null;
  const total = Number(r.headers.get('content-length')) || 0;
  const mb = (n) => (n / 1048576).toFixed(0).replace('.', ',');
  let got = 0;
  const count = new TransformStream({
    transform(chunk, ctl) {
      got += chunk.byteLength;
      if (el) el.textContent = total ? `${what}… ${mb(got)} de ${mb(total)} MB` : `${what}… ${mb(got)} MB`;
      ctl.enqueue(chunk);
    },
  });
  const body = r.body.pipeThrough(count);
  return url.endsWith('.gz') ? body.pipeThrough(new DecompressionStream('gzip')) : body;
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
