#!/usr/bin/env node
// A fila de pull requests: diz qual aceitar agora. Quem roda é o .github/workflows/fila.yml.
//
//   node scripts/fila.js            calcula e só mostra (lê o repositório público, sem senha)
//   node scripts/fila.js --aplicar  também marca as etiquetas e o status "Vez" (precisa de GITHUB_TOKEN)
//   node scripts/fila.js --texto N  confere se o texto do PR N está preenchido
//
// Regra: um PR por vez. Rascunho não conta. Entre os prontos, vai primeiro o mais antigo, a não ser
// que o texto diga "Depende de #N" e o N ainda esteja aberto. Sem dependências: só Node.
const { versaoDe } = require('./versao');

const ETIQUETAS = {
  vez: { name: 'aceitar agora', color: '2da44e', description: 'É a vez deste pull request' },
  espera: { name: 'esperar', color: 'bf8700', description: 'Outro pull request vem antes' },
  publica: { name: 'publica versão', color: '0969da', description: 'Aceitar cria a tag e o Release' },
};

/** Números citados como "Depende de #12" (também "depende do #12 e #13"). */
const dependencias = texto =>
  [...(texto || '').replace(/<!--[\s\S]*?-->/g, '').matchAll(/depende d[eo]s?:?\s+((?:#\d+(?:\s*(?:,|e)\s*)?)+)/gi)]
    .flatMap(m => [...m[1].matchAll(/#(\d+)/g)].map(n => Number(n[1])));

/** Põe os PRs em ordem. Devolve [{ numero, situacao: 'vez' | 'espera' | 'rascunho', por }]. */
function ordena(prs) {
  const abertos = new Map(prs.map(p => [p.number, p]));
  const prontos = prs.filter(p => !p.draft).sort((a, b) => a.number - b.number);
  const trava = p => dependencias(p.body).find(n => n !== p.number && abertos.has(n));
  // Dois que dependem um do outro travariam a fila: aí vale o mais antigo.
  const primeiro = prontos.find(p => trava(p) === undefined) || prontos[0];
  return prs.map(p => {
    if (p.draft) return { numero: p.number, situacao: 'rascunho' };
    if (p === primeiro) return { numero: p.number, situacao: 'vez' };
    return { numero: p.number, situacao: 'espera', por: trava(p) ?? primeiro.number };
  });
}

/** O GitHub só fecha a issue no merge com a palavra em inglês e uma por número. */
const fechaIssue = texto => /\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?\s+#\d+/i.test(texto);

/** Seções do modelo em branco (comentários do modelo não contam) ou com a issue sem ligação. */
function faltaNoTexto(corpo) {
  const limpo = (corpo || '').replace(/\r\n/g, '\n').replace(/<!--[\s\S]*?-->/g, '');
  const secao = titulo => (limpo.split(new RegExp(`^## ${titulo}[ \\t]*$`, 'm'))[1] ?? '').split(/^## /m)[0].trim();
  const falta = ['O que muda', 'Issues', 'Como conferir', 'Ao aceitar'].filter(t => !secao(t));
  const issues = secao('Issues');
  if (issues && !fechaIssue(issues) && !/^sem issue\W+\w/im.test(issues)) falta.push('Issues, com "Closes #12" ou "Sem issue, e o motivo"');
  return falta;
}

module.exports = { dependencias, ordena, faltaNoTexto };

if (require.main === module) principal().catch(e => {
  console.error(process.env.CI ? `::error::${e.message}` : `erro: ${e.message}`);
  process.exitCode = 1;
});

async function principal() {
  const repo = process.env.GITHUB_REPOSITORY || 'joaojsrbr/Tethys';
  const token = process.env.GITHUB_TOKEN;
  const api = async (caminho, metodo = 'GET', corpo) => {
    const r = await fetch(`https://api.github.com/repos/${repo}${caminho}`, {
      method: metodo,
      headers: {
        accept: 'application/vnd.github+json',
        'user-agent': 'tethys-fila',
        ...(token ? { authorization: `Bearer ${token}` } : {}),
      },
      body: corpo && JSON.stringify(corpo),
    });
    if (r.status === 404) return null;
    if (!r.ok) throw new Error(`GitHub respondeu ${r.status} em ${metodo} ${caminho}`);
    return r.status === 204 ? true : r.json();
  };

  const args = process.argv.slice(2);
  if (args[0] === '--texto') {
    const pr = await api(`/pulls/${Number(args[1])}`);
    if (!pr) throw new Error(`não achei o PR ${args[1]}`);
    const falta = faltaNoTexto(pr.body);
    if (falta.length && !pr.draft) throw new Error(`Preencha no texto do PR: ${falta.join(', ')}`);
    console.log(falta.length ? `Rascunho: ainda falta ${falta.join(', ')}.` : 'Texto completo.');
    return;
  }

  const prs = await api('/pulls?state=open&per_page=100');
  const fila = ordena(prs);
  const aplicar = args.includes('--aplicar');
  if (aplicar) {
    if (!token) throw new Error('--aplicar precisa de GITHUB_TOKEN');
    for (const e of Object.values(ETIQUETAS)) {
      if (!(await api(`/labels/${encodeURIComponent(e.name)}`))) await api('/labels', 'POST', e);
    }
  }
  if (!prs.length) console.log('Nenhum pull request aberto.');
  for (const { numero, situacao, por } of fila) {
    const pr = prs.find(p => p.number === numero);
    // Versão nova: a do Cargo.toml do PR ainda não tem tag.
    const arquivo = await api(`/contents/Cargo.toml?ref=${pr.head.sha}`);
    const versao = arquivo && versaoDe(Buffer.from(arquivo.content, 'base64').toString('utf8'));
    const publica = !!versao && !(await api(`/git/ref/tags/v${versao}`));
    const frase = {
      vez: `É a vez deste. Com tudo verde, aceite: ${publica ? `publica a versão ${versao}` : 'não publica versão'}`,
      espera: `Espere o #${por}`,
      rascunho: 'Rascunho, ainda não está pronto',
    }[situacao];
    console.log(`#${numero} ${pr.title}\n   ${frase}`);
    if (!aplicar) continue;

    const quer = new Set([ETIQUETAS[situacao]?.name, publica && ETIQUETAS.publica.name].filter(Boolean));
    const tem = new Set(pr.labels.map(l => l.name));
    for (const { name } of Object.values(ETIQUETAS)) {
      if (tem.has(name) && !quer.has(name)) await api(`/issues/${numero}/labels/${encodeURIComponent(name)}`, 'DELETE');
    }
    const novas = [...quer].filter(n => !tem.has(n));
    if (novas.length) await api(`/issues/${numero}/labels`, 'POST', { labels: novas });
    await api(`/statuses/${pr.head.sha}`, 'POST', { state: situacao === 'vez' ? 'success' : 'pending', context: 'Vez', description: frase });
  }
}
