// Testa a skill.
//   node testes/rodar.mjs --conferir     só os arquivos, sem modelo e sem custo
//   node testes/rodar.mjs                os casos de casos.json, com o Claude Code (gasta uso da conta)
//   node testes/rodar.mjs tela-nova      só os casos com esse id
// CLAUDE_BIN aponta para outro executável do Claude Code; MODELO escolhe o modelo.
// Saída: 0 passou, 1 reprovou, 2 não deu para rodar.
import { spawn } from "node:child_process";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const RAIZ = join(dirname(fileURLToPath(import.meta.url)), "..");
const PUBLICO = ["SKILL.md", "gosto.modelo.md", "referencias", "scripts"];
const LIMITE_MS = 120_000;
const JUNTOS = 4;

const MANDA = ["Ideia", "AI Design", "Awwwards", "Garden", "Emil", "Review", "ninguem"];
const ACOES = {
  perguntar_o_que_errou: "fazer uma pergunta sobre o que errou e esperar",
  refazer_estrutura: "montar outra estrutura",
  abrir_ferramentas_parecidas: "abrir ferramentas que já fazem esse trabalho",
  abrir_a_referencia: "abrir e usar a referência que a pessoa mandou",
  listar_funcoes: "listar as funções que a tela precisa ter",
  mostrar_tres_direcoes: "mostrar três direções",
  escolher_onde_animar: "escolher os momentos que ganham com animação",
  recusar_animacao: "dizer que não precisa de animação",
  juntar_capturas: "juntar capturas e medidas",
  fazer_direto: "fazer a mudança sem processo",
};

const casos = JSON.parse(readFileSync(join(RAIZ, "testes/casos.json"), "utf8"));

function conferir() {
  const erros = [];
  const ler = (f) => readFileSync(join(RAIZ, f), "utf8");
  const textos = [
    ...readdirSync(RAIZ).filter((f) => f.endsWith(".md") && f !== "gosto.md"),
    ...readdirSync(join(RAIZ, "referencias")).map((f) => `referencias/${f}`),
  ];
  for (const f of textos) {
    for (const [, alvo] of ler(f).matchAll(/\]\(([^)#\s]+)[^)]*\)/g)) {
      if (!/^https?:/.test(alvo) && !existsSync(join(RAIZ, dirname(f), alvo))) erros.push(`${f}: link quebrado, ${alvo}`);
    }
  }
  const skill = ler("SKILL.md");
  const descricao = skill.match(/^description: (.+)$/m)?.[1] ?? "";
  if (!descricao || descricao.length > 1024) erros.push(`SKILL.md: a descrição tem ${descricao.length} caracteres; o limite é 1024`);
  for (const f of readdirSync(join(RAIZ, "referencias"))) {
    const citada = textos.some((t) => t !== `referencias/${f}` && ler(t).includes(f));
    if (!citada) erros.push(`referencias/${f}: nenhum arquivo cita`);
  }
  const pesos = [...ler("referencias/review.md").matchAll(/^\| [^|]+ \| (\d+) \| (\d+) \| (\d+) \| (\d+) \|$/gm)].filter((m) => +m[1] > 9);
  if (pesos.length !== 3) erros.push(`review.md: esperava 3 linhas de peso, achei ${pesos.length}`);
  for (const m of pesos) {
    const soma = m.slice(1).reduce((a, n) => a + +n, 0);
    if (soma !== 100) erros.push(`review.md: pesos somam ${soma} em "${m[0]}"`);
  }
  const ignorados = ler(".gitignore").split(/\r?\n/);
  for (const p of ["/gosto.md", "/gosto/"]) if (!ignorados.includes(p)) erros.push(`.gitignore: falta ${p}, que é pessoal`);
  const ids = [...casos.decisao, ...casos.abertura].map((c) => c.id);
  if (new Set(ids).size !== ids.length) erros.push("casos.json: id repetido");
  for (const c of casos.decisao) {
    for (const a of c.espera.primeira_acao ?? []) if (!ACOES[a]) erros.push(`${c.id}: ação desconhecida, ${a}`);
    for (const m of c.espera.manda ?? []) if (!MANDA.includes(m)) erros.push(`${c.id}: especialista desconhecido, ${m}`);
    for (const f of c.espera.le ?? []) if (!existsSync(join(RAIZ, "referencias", f))) erros.push(`${c.id}: referência não existe, ${f}`);
  }
  return erros;
}

function claude(args, pasta) {
  const bin = process.env.CLAUDE_BIN || "claude";
  const [cmd, antes] = /\.m?js$/.test(bin) ? [process.execPath, [bin]] : [bin, []];
  const modelo = process.env.MODELO ? ["--model", process.env.MODELO] : [];
  const fixos = ["--setting-sources", "project", "--strict-mcp-config", "--no-session-persistence"];
  return new Promise((ok) => {
    const p = spawn(cmd, [...antes, ...args, ...fixos, ...modelo], { cwd: pasta, stdio: ["ignore", "pipe", "pipe"], timeout: LIMITE_MS });
    let saida = "", erro = "";
    p.stdout.setEncoding("utf8").on("data", (d) => (saida += d));
    p.stderr.setEncoding("utf8").on("data", (d) => (erro += d));
    p.on("error", (e) => ok({ falha: e.code === "ENOENT" ? `não achei o "${bin}"; aponte com CLAUDE_BIN` : e.message, eventos: [] }));
    p.on("close", (_, sinal) => {
      const eventos = saida.split(/\r?\n/).flatMap((l) => { try { return [JSON.parse(l)]; } catch { return []; } });
      const fim = eventos.findLast((e) => e.type === "result");
      let falha = null;
      if (sinal) falha = `passou de ${LIMITE_MS / 1000} s`;
      else if (!fim) falha = erro.trim().slice(0, 200) || "sem resposta";
      else if (fim.is_error && fim.subtype !== "error_max_turns") falha = String(fim.result ?? fim.subtype).slice(0, 200);
      ok({ falha, eventos, fim });
    });
  });
}

async function decidir(caso, pasta) {
  const esquema = {
    type: "object",
    properties: {
      manda: { enum: MANDA },
      primeira_acao: { enum: Object.keys(ACOES) },
      le: { type: "array", items: { type: "string" } },
      edita: { type: "boolean" },
    },
    required: ["manda", "primeira_acao", "le", "edita"],
    additionalProperties: false,
  };
  const regra = [
    "Isto é um teste de decisão. Não faça o trabalho, não abra site e não edite nada: diga o que a skill manda fazer.",
    caso.contexto && `Situação: ${caso.contexto}`,
    "manda: o especialista que manda, ou ninguem se a skill não se aplica.",
    "primeira_acao: o primeiro passo depois de ler as regras do projeto e o gosto. Opções:",
    ...Object.entries(ACOES).map(([k, v]) => `- ${k}: ${v}`),
    "le: os arquivos de referencias/ que você leria neste trabalho. edita: se este pedido muda arquivos do projeto.",
  ].filter(Boolean).join("\n");
  const r = await claude(
    ["-p", `/atelie ${caso.pedido}`, "--append-system-prompt", regra, "--json-schema", JSON.stringify(esquema), "--tools", "Read", "--output-format", "stream-json", "--verbose"],
    pasta,
  );
  if (r.falha) return { naoRodou: r.falha };
  const d = r.fim.structured_output;
  if (!d) return { naoRodou: "a resposta não veio no formato pedido" };
  const erros = [];
  for (const campo of ["manda", "primeira_acao", "edita"]) {
    const quer = caso.espera[campo];
    if (quer && !quer.includes(d[campo])) erros.push(`${campo}: veio ${d[campo]}, esperava ${quer.join(" ou ")}`);
  }
  for (const f of caso.espera.le ?? []) if (!d.le.some((x) => x.includes(f))) erros.push(`não leria ${f}`);
  return { erros };
}

async function abrir(caso, pasta) {
  const r = await claude(["-p", caso.pedido, "--tools", "Skill,Read,Glob,Grep", "--max-turns", "2", "--output-format", "stream-json", "--verbose"], pasta);
  if (r.falha) return { naoRodou: r.falha };
  const abriu = r.eventos.some((e) => e.type === "assistant" && e.message.content.some((c) => c.type === "tool_use" && c.name === "Skill" && c.input.skill === "atelie"));
  return { erros: abriu === caso.abre ? [] : [abriu ? "abriu a skill sem precisar" : "não abriu a skill"] };
}

const erros = conferir();
console.log(erros.length ? `Arquivos: ${erros.length} problema(s)\n${erros.map((e) => `- ${e}`).join("\n")}` : "Arquivos: tudo certo");
if (process.argv.includes("--conferir") || erros.length) process.exit(erros.length ? 1 : 0);

const filtro = process.argv.slice(2);
const fila = [...casos.decisao.map((c) => [c, decidir]), ...casos.abertura.map((c) => [c, abrir])].filter(([c]) => !filtro.length || filtro.includes(c.id));
if (!fila.length) {
  console.error(`Nenhum caso com id ${filtro.join(", ")}`);
  process.exit(2);
}

// Pasta limpa: a skill como está publicada, sem o gosto pessoal nem as outras skills da máquina.
const pasta = mkdtempSync(join(tmpdir(), "atelie-"));
const total = fila.length;
let reprovou = 0, parou = 0;
try {
  for (const p of PUBLICO) cpSync(join(RAIZ, p), join(pasta, ".claude/skills/atelie", p), { recursive: true });
  const operario = async () => {
    for (let item; (item = fila.shift()); ) {
      const [caso, testar] = item;
      const r = await testar(caso, pasta);
      if (r.naoRodou) parou++;
      else if (r.erros.length) reprovou++;
      const marca = r.naoRodou ? "NÃO RODOU" : r.erros.length ? "REPROVOU " : "passou   ";
      console.log(`${marca} ${caso.id}${r.naoRodou ? `: ${r.naoRodou}` : r.erros.length ? `: ${r.erros.join("; ")}` : ""}`);
    }
  };
  await Promise.all(Array.from({ length: JUNTOS }, operario));
} finally {
  rmSync(pasta, { recursive: true, force: true });
}
console.log(`\n${total - reprovou - parou} de ${total} passaram${reprovou ? `, ${reprovou} reprovaram` : ""}${parou ? `, ${parou} não rodaram` : ""}`);
process.exit(reprovou ? 1 : parou ? 2 : 0);
