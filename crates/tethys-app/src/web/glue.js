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

export function page_ready() {
  document.getElementById('loading')?.remove();
}

export function page_error(msg) {
  const el = document.getElementById('loading');
  if (el) el.textContent = msg;
}
