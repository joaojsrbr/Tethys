// Sorteia as lentes de referencias/ideia.md (passo 2) a partir de referencias/lentes.md.
// Uso: node sortear.mjs [semente]   (a mesma semente repete o sorteio)
import { randomInt } from "node:crypto";
import { readFileSync } from "node:fs";

const QUANTAS = { Pessoas: 3, Restrições: 4, Domínios: 2 };

const semente = Number.parseInt(process.argv[2] ?? "", 10) || randomInt(1, 1_000_000);
let estado = semente >>> 0;
// mulberry32: basta para sortear e repete com a mesma semente.
const acaso = () => {
  estado = (estado + 0x6d2b79f5) >>> 0;
  let t = Math.imul(estado ^ (estado >>> 15), 1 | estado);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};

const texto = readFileSync(new URL("../referencias/lentes.md", import.meta.url), "utf8");
const listas = {};
let secao = null;
for (const linha of texto.split(/\r?\n/)) {
  if (linha.startsWith("## ")) secao = linha.slice(3).trim();
  else if (secao && linha.startsWith("- ")) (listas[secao] ??= []).push(linha.slice(2).trim());
}

console.log(`Semente ${semente}`);
for (const [nome, n] of Object.entries(QUANTAS)) {
  const itens = [...(listas[nome] ?? [])];
  if (itens.length < n) {
    console.error(`lentes.md: a seção "${nome}" tem ${itens.length} itens e precisa de ${n}`);
    process.exit(1);
  }
  console.log(`\n${nome}`);
  for (let i = 0; i < n; i++) console.log(`- ${itens.splice(Math.floor(acaso() * itens.length), 1)[0]}`);
}
