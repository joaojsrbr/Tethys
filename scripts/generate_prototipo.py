# -*- coding: utf-8 -*-
"""
Gerador do Protótipo Oficial TETHYS v4.0 (Bloom / Lucian UX/UI Edition)
Design do zero utilizando os elementos certificados da biblioteca Lucian UX/UI Prompt,
dados reais de Wuthering Waves (The Shorekeeper, Jiyan, Yinlin, Sanhua) e estética Black Shores Terminal.
"""

import os

OUTPUT_PATH = os.path.join(os.path.dirname(__file__), "..", "prototype", "prototipo.html")

def build_html():
    return """<!DOCTYPE html>
<html lang="pt-BR">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>TETHYS — Arquivo Operacional da Black Shores</title>
  
  <!-- Fontes Oficiais do Bloom Design System -->
  <link rel="preconnect" href="https://fonts.googleapis.com">
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
  <link href="https://fonts.googleapis.com/css2?family=Cormorant+Garamond:ital,wght@0,400;0,500;0,600;0,700;1,400;1,600&family=JetBrains+Mono:ital,wght@0,400;0,500;0,600;0,700;1,400&family=Manrope:wght@400;500;600;700;800&display=swap" rel="stylesheet">
  
  <style>
/* ============================================================================
   TETHYS v4.0 — BLOOM DESIGN SYSTEM & LUCIAN UX/UI PROMPT BRIDGE
   Estética: Black Shores Clinical Obsidian & Cosmic Sea of Tethys
   Tokens semânticos, tipografia tripla (Manrope / Cormorant / JetBrains Mono)
   ============================================================================ */
:root {
  /* Camadas de Superfície Abissais */
  --bg-void:        #050508;  /* Abismo cósmico infinito */
  --bg-shell:       #08090f;  /* Frame exterior, topbar e trilho lateral */
  --bg-base:        #0c0e17;  /* Superfície ativa do terminal */
  --surface-1:      #121522;  /* Painéis, cards mestres e cabeçalhos */
  --surface-2:      #181c2e;  /* Sub-painéis, inputs inativos, atributos */
  --surface-hover:   #20263d;  /* Destaque tátil em hover */
  --surface-active:  #29314f;  /* Itens pressionados ou ativamente selecionados */

  /* Bordas de Alta Precisão & Auras */
  --border-subtle:  rgba(0, 242, 254, 0.08);
  --border:         rgba(0, 242, 254, 0.16);
  --border-hover:   rgba(0, 242, 254, 0.42);
  --border-active:  #00f2fe;
  --border-violet:  rgba(183, 164, 255, 0.22);
  --border-gold:    rgba(245, 200, 105, 0.35);

  /* Tipografia & Hierarquia de Alto Contraste */
  --text-pure:      #ffffff;
  --text-primary:   #f4f5f8;
  --text-secondary: #a9b1c6;
  --text-muted:     #6f7893;
  --ink-lore:       #ece7dc;  /* Tom pergaminho/seda lunar para lore confidencial */

  /* Acentos Cromáticos da Black Shores */
  --accent:         #00f2fe;  /* Ciano Cirúrgico Tethys */
  --accent-rgb:     0, 242, 254;
  --accent-soft:    rgba(0, 242, 254, 0.12);
  --accent-glow:    rgba(0, 242, 254, 0.32);
  
  --accent-violet:  #b7a4ff;  /* Lavanda Estelar da Shorekeeper */
  --accent-violet-rgb: 183, 164, 255;
  --accent-violet-soft: rgba(183, 164, 255, 0.14);
  --accent-violet-glow: rgba(183, 164, 255, 0.35);

  /* Raridades */
  --gold:           #f5c869;  /* 5 Estrelas */
  --gold-dim:       rgba(245, 200, 105, 0.14);
  --gold-glow:      rgba(245, 200, 105, 0.35);
  --purple-4s:      #c084fc;  /* 4 Estrelas */
  --purple-dim:     rgba(192, 132, 252, 0.14);

  /* Status Semânticos */
  --danger:         #ff3b5c;  /* Alerta Lament */
  --danger-dim:     rgba(255, 59, 92, 0.14);
  --success:        #4ade80;  /* Sincronização / Pity 0px verde */
  --success-dim:    rgba(74, 222, 128, 0.14);

  /* Afinidades Elementais (Wuthering Waves) — Dados Verificados */
  --el-spectro:     #ffd166;
  --el-spectro-rgb: 255, 209, 102;
  --el-aero:        #4fe8b7;
  --el-aero-rgb:    79, 232, 183;
  --el-electro:     #b7a0ff;
  --el-electro-rgb: 183, 160, 255;
  --el-glacio:      #67e8f9;
  --el-glacio-rgb:  103, 232, 249;
  --el-fusion:      #ff6b5b;
  --el-fusion-rgb:  255, 107, 91;
  --el-havoc:       #f472b6;
  --el-havoc-rgb:   244, 114, 182;

  /* Fontes */
  --sans:           'Manrope', system-ui, -apple-system, sans-serif;
  --serif:          'Cormorant Garamond', Georgia, serif;
  --mono:           'JetBrains Mono', Consolas, monospace;

  /* Dimensões */
  --header-h:       48px;
  --sidebar-w:      240px;
  --sidebar-cw:     72px;
  --r-xs:           4px;
  --r-sm:           8px;
  --r-md:           14px;
  --r-lg:           20px;
  --r-tab:          10px;

  /* Física de Transição & Mola */
  --ease:           cubic-bezier(0.16, 1, 0.3, 1);
  --spring:         cubic-bezier(0.34, 1.45, 0.64, 1);
  --fast:           140ms;
  --med:            240ms;
}

/* ============================================================================
   TOKEN BRIDGE LUCIAN UX/UI PROMPT
   Mapeamento rigoroso dos tokens --ux-* para as variáveis cósmicas do Bloom
   ============================================================================ */
.ux {
  --ux-page:          var(--bg-void);
  --ux-surface:       var(--surface-1);
  --ux-surface-2:     var(--surface-2);
  --ux-surface-3:     var(--surface-hover);
  --ux-ink:           var(--text-primary);
  --ux-ink-2:         var(--text-secondary);
  --ux-ink-3:         var(--text-muted);
  --ux-accent:        var(--accent);
  --ux-accent-soft:   var(--accent-soft);
  --ux-accent-ink:    #050508;
  --ux-line:          var(--border);
  --ux-line-2:        var(--border-subtle);
  --ux-shadow:        rgba(0, 0, 0, 0.45);
  --ux-shadow-strong: rgba(0, 0, 0, 0.75);
  --ux-mint:          var(--success);
  --ux-danger:        var(--danger);
  --ux-warn:          var(--gold);
  --ux-ease:          cubic-bezier(.2, .8, .2, 1);
  --ux-spring:        cubic-bezier(.34, 1.45, .64, 1);
  --ux-grad:          linear-gradient(135deg, var(--accent), var(--accent-violet));
}

/* Reset Global */
*, *::before, *::after {
  box-sizing: border-box;
  margin: 0;
  padding: 0;
}
html, body {
  height: 100%;
  overflow: hidden;
  background: var(--bg-void);
  color: var(--text-primary);
  font-family: var(--sans);
  font-size: 13.5px;
  line-height: 1.5;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
}
button, input, select, textarea {
  font: inherit;
  color: inherit;
}
::-webkit-scrollbar {
  width: 6px;
  height: 6px;
}
::-webkit-scrollbar-track {
  background: transparent;
}
::-webkit-scrollbar-thumb {
  background: rgba(0, 242, 254, 0.15);
  border-radius: 4px;
}
::-webkit-scrollbar-thumb:hover {
  background: rgba(0, 242, 254, 0.35);
}

/* ============================================================================
   ESTRUTURA DO APP SHELL
   ============================================================================ */
.app-shell {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: var(--bg-void);
  background-image: 
    radial-gradient(circle at 100% 0%, rgba(0, 242, 254, 0.04) 0%, transparent 40%),
    radial-gradient(circle at 0% 100%, rgba(183, 164, 255, 0.05) 0%, transparent 35%);
}

/* ----------------------------------------------------------------------------
   TOPBAR HEADER COM ABAS ESTILO BROWSER CÔNCAVAS
   ---------------------------------------------------------------------------- */
.shell-header {
  height: var(--header-h);
  background: var(--bg-shell);
  display: flex;
  align-items: flex-end;
  flex-shrink: 0;
  user-select: none;
  position: relative;
  z-index: 100;
  border-bottom: 1px solid var(--border);
}

/* Toggle Ancora Fixo em X:0 */
.toggle-anchor {
  width: 52px;
  height: var(--header-h);
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  position: relative;
  background: transparent;
  border: none;
  cursor: pointer;
  color: var(--text-secondary);
  transition: all var(--fast) var(--ease);
}
.toggle-anchor:hover {
  color: var(--accent);
}
.toggle-ring {
  width: 34px;
  height: 34px;
  border-radius: 9px;
  border: 1px solid rgba(74, 222, 128, 0.35);
  display: flex;
  align-items: center;
  justify-content: center;
  position: relative;
  background: rgba(74, 222, 128, 0.06);
  transition: all var(--fast) var(--ease);
}
.toggle-anchor:hover .toggle-ring {
  border-color: var(--success);
  box-shadow: 0 0 12px rgba(74, 222, 128, 0.35), inset 0 0 6px rgba(74, 222, 128, 0.15);
}
.toggle-ring svg {
  width: 17px;
  height: 17px;
  stroke: var(--success);
}
.toggle-badge-0px {
  position: absolute;
  bottom: -4px;
  font: 700 8.5px var(--mono);
  background: var(--success);
  color: #05140b;
  padding: 0 4px;
  border-radius: 10px;
  line-height: 11px;
  pointer-events: none;
}

/* Faixa de Abas Dinâmicas (Tab Strip) */
.tab-strip {
  flex: 1;
  display: flex;
  align-items: flex-end;
  height: 100%;
  overflow-x: auto;
  scrollbar-width: none;
  padding-left: 6px;
  gap: 2px;
}
.tab-strip::-webkit-scrollbar {
  display: none;
}

.tab-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 38px;
  padding: 0 16px;
  border-radius: var(--r-tab) var(--r-tab) 0 0;
  font-size: 13px;
  font-weight: 500;
  color: var(--text-muted);
  cursor: pointer;
  white-space: nowrap;
  transition: color var(--fast) var(--ease), background var(--fast) var(--ease);
  border: none;
  background: transparent;
  outline: none;
}
.tab-item:hover:not(.active) {
  color: var(--text-secondary);
  background: rgba(0, 242, 254, 0.04);
}
.tab-item.active {
  color: var(--text-pure);
  background: var(--bg-base);
  font-weight: 600;
  z-index: 10;
}
/* Filetes Côncavos (Inverted Border-Radius) na base da aba ativa */
.tab-item.active::before,
.tab-item.active::after {
  content: '';
  position: absolute;
  bottom: 0;
  width: 12px;
  height: 12px;
  pointer-events: none;
}
.tab-item.active::before {
  left: -12px;
  border-bottom-right-radius: 12px;
  box-shadow: 6px 6px 0 6px var(--bg-base);
}
.tab-item.active::after {
  right: -12px;
  border-bottom-left-radius: 12px;
  box-shadow: -6px 6px 0 6px var(--bg-base);
}

.tab-icon {
  display: flex;
  align-items: center;
  font-size: 14px;
}
.tab-close {
  width: 16px;
  height: 16px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  color: var(--text-muted);
  font-size: 13px;
  margin-left: 4px;
  opacity: 0.6;
  transition: all var(--fast) var(--ease);
}
.tab-item:hover .tab-close,
.tab-item.active .tab-close {
  opacity: 1;
}
.tab-close:hover {
  background: var(--danger-dim);
  color: var(--danger);
}

/* Ações Direitas do Cabeçalho */
.header-actions {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-left: auto;
  padding: 0 16px 6px 0;
}
.quick-search {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 32px;
  padding: 0 12px;
  background: var(--surface-1);
  border: 1px solid var(--border);
  border-radius: var(--r-sm);
  color: var(--text-secondary);
  font-size: 12px;
  cursor: pointer;
  transition: all var(--fast) var(--ease);
}
.quick-search:hover {
  border-color: var(--accent);
  color: var(--text-pure);
  background: var(--surface-2);
  box-shadow: 0 0 12px var(--accent-glow);
}
.quick-search kbd {
  font: 700 10px var(--mono);
  color: var(--text-muted);
  background: var(--bg-void);
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 1px 5px;
}
.status-pill {
  display: flex;
  align-items: center;
  gap: 6px;
  font: 700 11px var(--mono);
  color: var(--accent);
  padding: 3px 10px;
  border-radius: 20px;
  background: var(--accent-soft);
  border: 1px solid rgba(0, 242, 254, 0.3);
}
.status-pulse {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 8px var(--accent);
  animation: pulse-dot 2.4s ease infinite;
}
@keyframes pulse-dot {
  0%, 100% { opacity: 1; transform: scale(1); }
  50% { opacity: 0.35; transform: scale(0.85); }
}

/* ----------------------------------------------------------------------------
   CORPO PRINCIPAL (SIDEBAR + VIEWPORT)
   ---------------------------------------------------------------------------- */
.shell-body {
  display: flex;
  flex: 1;
  overflow: hidden;
}

/* SIDEBAR RECOLHÍVEL (ADAPTADA DO ELEMENTO #040) */
.sidebar {
  width: var(--sidebar-w);
  background: var(--bg-shell);
  display: flex;
  flex-direction: column;
  flex-shrink: 0;
  overflow-x: hidden;
  overflow-y: auto;
  transition: width var(--med) var(--spring);
  user-select: none;
  border-right: 1px solid var(--border);
  z-index: 20;
}
.sidebar.collapsed {
  width: var(--sidebar-cw);
}

.brand-box {
  height: 60px;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 18px;
  border-bottom: 1px solid var(--border);
  overflow: hidden;
}
.brand-sigil {
  width: 36px;
  height: 36px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 10px;
  background: linear-gradient(135deg, rgba(0, 242, 254, 0.25), rgba(183, 164, 255, 0.2));
  border: 1px solid rgba(0, 242, 254, 0.4);
  box-shadow: 0 0 14px var(--accent-glow);
}
.brand-sigil svg {
  width: 20px;
  height: 20px;
  fill: var(--accent);
}
.brand-info {
  display: flex;
  flex-direction: column;
  white-space: nowrap;
  transition: opacity var(--fast) var(--ease);
}
.brand-info h2 {
  font-size: 15px;
  font-weight: 800;
  letter-spacing: 0.08em;
  color: var(--text-pure);
  line-height: 1.1;
}
.brand-info span {
  font-size: 10px;
  color: var(--accent);
  letter-spacing: 0.05em;
  font-weight: 600;
}
.sidebar.collapsed .brand-box {
  justify-content: center;
  padding: 0;
}
.sidebar.collapsed .brand-info {
  opacity: 0;
  width: 0;
  overflow: hidden;
}

.nav-section {
  padding: 14px 10px 4px;
}
.nav-title {
  font-size: 10px;
  font-weight: 800;
  color: var(--text-muted);
  letter-spacing: 0.09em;
  text-transform: uppercase;
  padding: 0 10px 6px;
  white-space: nowrap;
  transition: opacity var(--fast) var(--ease);
}
.sidebar.collapsed .nav-title {
  opacity: 0;
  height: 0;
  padding: 0;
  overflow: hidden;
}

.nav-link {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  height: 40px;
  padding: 0 14px;
  border: none;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--text-secondary);
  font-size: 13.5px;
  font-weight: 550;
  cursor: pointer;
  position: relative;
  white-space: nowrap;
  transition: all var(--fast) var(--ease);
  outline: none;
}
.nav-link:hover {
  color: var(--text-pure);
  background: rgba(0, 242, 254, 0.06);
}
.nav-link.active {
  color: var(--accent);
  background: linear-gradient(90deg, rgba(0, 242, 254, 0.15), transparent 85%);
  font-weight: 650;
}
.nav-link.active::before {
  content: '';
  position: absolute;
  left: 0;
  top: 8px;
  bottom: 8px;
  width: 3px;
  border-radius: 0 2px 2px 0;
  background: var(--accent);
  box-shadow: 0 0 10px var(--accent);
}
.nav-link svg {
  width: 18px;
  height: 18px;
  flex-shrink: 0;
}
.nav-label {
  transition: opacity var(--fast) var(--ease);
}
.sidebar.collapsed .nav-label {
  opacity: 0;
  width: 0;
  overflow: hidden;
}
.nav-count {
  margin-left: auto;
  font: 700 10.5px var(--mono);
  color: var(--text-muted);
  padding: 1px 7px;
  border-radius: 10px;
  background: rgba(0, 242, 254, 0.08);
  border: 1px solid var(--border-subtle);
}
.sidebar.collapsed .nav-count {
  display: none;
}

/* Tooltip em modo colapsado */
.sidebar.collapsed .nav-link {
  justify-content: center;
  padding: 0;
}
.sidebar.collapsed .nav-link:hover::after {
  content: attr(data-tooltip);
  position: absolute;
  left: calc(var(--sidebar-cw) + 8px);
  top: 50%;
  transform: translateY(-50%);
  background: var(--surface-1);
  color: var(--text-pure);
  font-size: 12px;
  font-weight: 600;
  padding: 6px 12px;
  border-radius: var(--r-sm);
  border: 1px solid var(--border);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.75);
  white-space: nowrap;
  z-index: 1000;
  pointer-events: none;
}

.sidebar-footer {
  margin-top: auto;
  padding: 14px 10px;
  border-top: 1px solid var(--border);
}

/* ----------------------------------------------------------------------------
   MAIN VIEWPORT & PÁGINAS DO APP
   ---------------------------------------------------------------------------- */
.main-viewport {
  flex: 1;
  background: var(--bg-base);
  overflow-y: auto;
  overflow-x: hidden;
  position: relative;
}

.view-page {
  display: none;
  padding: 32px 40px 70px;
  max-width: 1560px;
  margin: 0 auto;
}
.view-page.active {
  display: block;
  animation: fadeIn 180ms var(--ease);
}
@keyframes fadeIn {
  from { opacity: 0; transform: translateY(6px); }
  to { opacity: 1; transform: translateY(0); }
}

.page-header {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 26px;
}
.page-title-group h1 {
  font-size: 26px;
  font-weight: 800;
  color: var(--text-pure);
  letter-spacing: -0.02em;
}
.page-title-group p {
  font-size: 13.5px;
  color: var(--text-secondary);
  margin-top: 4px;
}

.btn {
  height: 36px;
  padding: 0 16px;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  border-radius: var(--r-sm);
  border: 1px solid var(--border);
  background: var(--surface-1);
  color: var(--text-secondary);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: all var(--fast) var(--ease);
  outline: none;
}
.btn:hover {
  background: var(--surface-hover);
  color: var(--text-pure);
  border-color: var(--border-hover);
}
.btn.primary {
  background: linear-gradient(135deg, rgba(0, 242, 254, 0.25), rgba(0, 242, 254, 0.1));
  border-color: var(--accent);
  color: var(--accent);
  box-shadow: 0 0 14px var(--accent-glow);
}
.btn.primary:hover {
  background: var(--accent);
  color: #050508;
  box-shadow: 0 0 24px rgba(0, 242, 254, 0.6);
}
.btn svg {
  width: 16px;
  height: 16px;
}

/* ============================================================================
   CÓDIGOS DOS ELEMENTOS LUCIAN UX/UI PROMPT INCORPORADOS COM LICENÇAS
   ============================================================================ */

/* <!-- Lucian UX/UI Prompt #228 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#228 -->
   Element: Cursor-lit glowing card borders */
.u228-container {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
  gap: 16px;
  position: relative;
  --cx: -500px;
  --cy: -500px;
  --o: 0;
}
.u228-c {
  position: relative;
  border-radius: 18px;
  padding: 1.5px;
  background: radial-gradient(220px circle at var(--cx) var(--cy), rgba(0, 242, 254, calc(var(--o) * 0.9)), rgba(183, 164, 255, calc(var(--o) * 0.45)) 40%, transparent 70%), rgba(255, 255, 255, 0.08);
  transition: transform var(--med) var(--spring);
}
.u228-c:hover {
  transform: translateY(-2px);
}
.u228-in {
  position: relative;
  height: 100%;
  border-radius: 16.5px;
  background: radial-gradient(240px circle at var(--cx) var(--cy), rgba(0, 242, 254, calc(var(--o) * 0.12)), transparent 60%), #10131f;
  padding: 22px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow: hidden;
}
.u228-ic {
  width: 40px;
  height: 40px;
  border-radius: 12px;
  display: grid;
  place-items: center;
  background: rgba(0, 242, 254, 0.08);
  box-shadow: inset 0 0 0 1px rgba(0, 242, 254, 0.15);
  color: var(--accent);
}
.u228-in b {
  font-size: 16px;
  font-weight: 800;
  color: var(--text-pure);
}
.u228-in span {
  font-size: 13px;
  font-weight: 500;
  color: var(--text-secondary);
  line-height: 1.5;
}

/* <!-- Lucian UX/UI Prompt #050 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#050 -->
   Element: Spotlight-tilt news card */
.u050-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
  gap: 22px;
}
.u050 {
  --mx: 50%;
  --my: 30%;
  --rx: 0deg;
  --ry: 0deg;
  position: relative;
  height: 440px;
  perspective: 1000px;
}
.u050-card {
  position: relative;
  width: 100%;
  height: 100%;
  border-radius: 24px;
  background: var(--surface-1);
  box-shadow: 0 0 0 1px var(--border), 0 25px 45px -25px rgba(0, 0, 0, 0.7);
  transform: rotateX(var(--rx)) rotateY(var(--ry));
  transition: transform .6s var(--ease), box-shadow .5s;
  overflow: hidden;
  isolation: isolate;
  display: flex;
  flex-direction: column;
  cursor: pointer;
}
.u050.is-live .u050-card {
  transition: transform .12s linear, box-shadow .5s;
}
.u050-card::after {
  content: "";
  position: absolute;
  inset: 0;
  border-radius: inherit;
  padding: 1.5px;
  background: radial-gradient(220px circle at var(--mx) var(--my), var(--el, var(--accent)), transparent 70%);
  -webkit-mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
  -webkit-mask-composite: xor;
  mask: linear-gradient(#000 0 0) content-box exclude, linear-gradient(#000 0 0);
  opacity: 0;
  transition: opacity .4s;
  pointer-events: none;
  z-index: 3;
}
.u050-glare {
  position: absolute;
  inset: 0;
  z-index: 2;
  pointer-events: none;
  background: radial-gradient(280px circle at var(--mx) var(--my), rgba(255,255,255,.24), transparent 60%);
  mix-blend-mode: soft-light;
  opacity: 0;
  transition: opacity .4s;
}
.u050.is-live .u050-card::after,
.u050.is-live .u050-glare {
  opacity: 1;
}

.u050-img {
  position: relative;
  height: 180px;
  overflow: hidden;
  background: radial-gradient(circle at 50% 60%, rgba(var(--el-rgb), 0.45) 0%, rgba(var(--el-rgb), 0.12) 55%, transparent 75%), linear-gradient(160deg, #161a29 0%, #0a0c13 100%);
  border-bottom: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: center;
}
.u050-img .sigil-art {
  width: 80px;
  height: 80px;
  filter: drop-shadow(0 0 18px rgba(var(--el-rgb), 0.7));
  transition: transform .5s var(--spring);
}
.u050:hover .sigil-art {
  transform: scale(1.08);
}
.u050-rarity {
  position: absolute;
  left: 14px;
  bottom: 12px;
  font-size: 11px;
  letter-spacing: 2px;
  z-index: 4;
}
.u050-rarity.five-star {
  color: var(--gold);
  text-shadow: 0 0 10px var(--gold-glow);
}
.u050-rarity.four-star {
  color: var(--purple-4s);
  text-shadow: 0 0 8px var(--purple-dim);
}
.u050-tag {
  position: absolute;
  top: 14px;
  right: 14px;
  height: 24px;
  padding: 0 10px;
  border-radius: 999px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  background: rgba(8, 10, 16, 0.75);
  backdrop-filter: blur(8px);
  border: 1px solid rgba(var(--el-rgb), 0.35);
  color: var(--el);
  font: 700 11px var(--mono);
}

.u050-body {
  padding: 16px 20px;
  display: flex;
  flex-direction: column;
  flex: 1;
}
.u050-h {
  margin: 0;
  font-size: 18px;
  font-weight: 800;
  color: var(--text-pure);
  letter-spacing: -0.02em;
}
.u050-role {
  font-size: 12px;
  color: var(--text-secondary);
  margin-top: 3px;
}
.u050-stats {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  padding: 10px 14px;
  background: var(--surface-2);
  border-radius: var(--r-sm);
  margin: 14px 0 auto;
  border: 1px solid var(--border-subtle);
}
.u050-stats label {
  font: 700 9px var(--mono);
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.05em;
  display: block;
}
.u050-stats strong {
  font: 700 14px var(--mono);
  color: var(--text-pure);
}

.u050-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-top: 12px;
  border-top: 1px solid var(--border);
  font-size: 12px;
}
.u050-meta {
  font: 600 11px var(--mono);
  color: var(--text-muted);
}
.u050-link {
  font-size: 12px;
  font-weight: 700;
  color: var(--accent);
  display: inline-flex;
  align-items: center;
  gap: 4px;
  transition: transform var(--fast) var(--ease);
}
.u050:hover .u050-link {
  transform: translateX(4px);
}

/* <!-- Lucian UX/UI Prompt #098 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#098 -->
   Element: Live metric with rolling digits */
.u098-widget {
  position: relative;
  width: 100%;
  max-width: 380px;
  height: 380px;
  display: flex;
  flex-direction: column;
  padding: 22px;
  border-radius: 26px;
  background: var(--surface-1);
  box-shadow: 0 0 0 1px var(--border), 0 25px 50px -25px rgba(0,0,0,0.8);
  overflow: hidden;
}
.u098-h {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13.5px;
  font-weight: 750;
  color: var(--text-secondary);
}
.u098-live {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 0 0 rgba(0, 242, 254, 0.6);
  animation: u098-live 1.6s ease-out infinite;
}
@keyframes u098-live {
  to { box-shadow: 0 0 0 9px rgba(0, 242, 254, 0); }
}
.u098-num {
  display: flex;
  align-items: flex-start;
  height: 58px;
  margin-top: 12px;
  overflow: hidden;
  -webkit-mask-image: linear-gradient(transparent, #000 14%, #000 86%, transparent);
  mask-image: linear-gradient(transparent, #000 14%, #000 86%, transparent);
  font-size: 48px;
  font-weight: 850;
  letter-spacing: -0.04em;
  line-height: 58px;
  font-variant-numeric: tabular-nums;
  font-family: var(--mono);
  color: var(--text-pure);
}
.u098-col {
  display: inline-flex;
  flex-direction: column;
  transform: translateY(calc(var(--d) * -58px));
  transition: transform .9s cubic-bezier(.3, 1.25, .5, 1);
  transition-delay: calc(var(--i) * 45ms);
}
.u098-col span {
  height: 58px;
}
.u098-dl {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 6px;
  font-size: 12.5px;
  font-weight: 700;
  color: var(--text-muted);
}
.u098-bd {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 24px;
  padding: 0 8px;
  border-radius: 999px;
  background: rgba(74, 222, 128, 0.15);
  color: var(--success);
  font-weight: 850;
}
.u098-sp {
  position: relative;
  height: 110px;
  margin: 12px -22px 0;
  overflow: hidden;
}
.u098-sp svg {
  display: block;
  width: 100%;
  height: 110px;
  overflow: visible;
}
.u098-ln {
  fill: none;
  stroke: var(--accent);
  stroke-width: 2.5;
  stroke-linejoin: round;
  stroke-linecap: round;
}
.u098-gd stop {
  stop-color: var(--accent);
}
.u098-hd {
  fill: var(--accent);
  stroke: var(--surface-1);
  stroke-width: 2.5;
}
.u098-tabs {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 6px;
  margin-top: auto;
}
.u098-tb {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  padding: 8px 10px;
  border: 0;
  border-radius: 12px;
  background: var(--surface-2);
  text-align: left;
  cursor: pointer;
  transition: all .2s;
}
.u098-tb:hover {
  background: var(--surface-hover);
}
.u098-tb[aria-pressed="true"] {
  background: var(--surface-1);
  box-shadow: inset 0 0 0 2px var(--accent);
}
.u098-tb small {
  font-size: 10.5px;
  font-weight: 750;
  color: var(--text-muted);
}
.u098-tb b {
  font-size: 14px;
  font-weight: 800;
  color: var(--text-pure);
  font-family: var(--mono);
}

/* <!-- Lucian UX/UI Prompt #214 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#214 -->
   Element: Living bento feature grid */
.u214-box {
  border-radius: 26px;
  background: var(--surface-1);
  border: 1px solid var(--border);
  box-shadow: 0 20px 50px -25px rgba(0,0,0,0.8);
  padding: 24px;
  color: var(--text-primary);
}
.u214-hd small {
  font-size: 11px;
  font-weight: 800;
  letter-spacing: .08em;
  color: var(--accent);
  text-transform: uppercase;
}
.u214-hd h3 {
  margin: 3px 0 16px;
  font-size: 20px;
  font-weight: 850;
  letter-spacing: -0.03em;
  color: var(--text-pure);
}
.u214-gd {
  display: grid;
  grid-template-columns: 1.2fr 1fr 1fr;
  grid-template-rows: auto auto;
  gap: 12px;
}
.u214-t {
  position: relative;
  overflow: hidden;
  border-radius: 16px;
  background: var(--surface-2);
  border: 1px solid var(--border-subtle);
  padding: 16px;
  transition: transform .35s var(--spring), border-color .3s, box-shadow .3s;
  cursor: pointer;
}
.u214-t:hover {
  transform: translateY(-3px);
  border-color: var(--accent);
  box-shadow: 0 12px 24px -12px var(--accent-glow);
}
.u214-t b {
  display: block;
  font-size: 14px;
  font-weight: 800;
  color: var(--text-pure);
}
.u214-t small {
  display: block;
  font-size: 12px;
  color: var(--text-muted);
  margin-top: 3px;
}

/* <!-- Lucian UX/UI Prompt #233 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#233 -->
   Element: Rotating-example AI prompt box */
.u233-wrapper {
  position: relative;
  border-radius: 26px;
  background: radial-gradient(85% 60% at 50% 0%, rgba(0, 242, 254, 0.12), transparent 70%), var(--surface-1);
  border: 1px solid var(--border);
  padding: 28px 24px;
  color: var(--text-primary);
  margin-top: 24px;
}
.u233-h {
  text-align: center;
  font-size: 22px;
  font-weight: 850;
  color: var(--text-pure);
}
.u233-s {
  text-align: center;
  font-size: 12.5px;
  color: var(--text-secondary);
  margin-top: 3px;
}
.u233-bx {
  position: relative;
  margin: 18px auto 0;
  max-width: 680px;
  border-radius: 20px;
  padding: 1.5px;
  background: conic-gradient(from var(--u233-a, 0deg), var(--accent), #7ee8c0, #b7a4ff, var(--accent));
  animation: u233-spin 8s linear infinite;
}
@property --u233-a {
  syntax: '<angle>';
  inherits: false;
  initial-value: 0deg;
}
@keyframes u233-spin {
  to { --u233-a: 360deg; }
}
.u233-in {
  position: relative;
  border-radius: 18.5px;
  background: var(--surface-2);
  padding: 14px 18px;
  display: flex;
  align-items: center;
  gap: 12px;
}
.u233-tx {
  width: 100%;
  border: 0;
  background: none;
  font: inherit;
  font-size: 14.5px;
  font-weight: 600;
  color: var(--text-pure);
  outline: none;
}
.u233-tx::placeholder {
  color: var(--text-muted);
}
.u233-go {
  width: 36px;
  height: 36px;
  border: 0;
  border-radius: 50%;
  background: var(--accent);
  color: #050508;
  display: grid;
  place-items: center;
  cursor: pointer;
  flex-shrink: 0;
  transition: transform .2s, box-shadow .2s;
}
.u233-go:hover {
  transform: scale(1.06);
  box-shadow: 0 0 14px var(--accent-glow);
}
.u233-chs {
  display: flex;
  justify-content: center;
  gap: 8px;
  margin-top: 14px;
  flex-wrap: wrap;
}
.u233-ch {
  border: 1px solid var(--border);
  padding: 6px 14px;
  border-radius: 999px;
  background: var(--surface-2);
  color: var(--text-secondary);
  font-size: 11.5px;
  font-weight: 700;
  cursor: pointer;
  transition: all .2s;
}
.u233-ch:hover {
  background: var(--accent-soft);
  color: var(--accent);
  border-color: var(--accent);
}

/* <!-- Lucian UX/UI Prompt #169 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#169 -->
   Element: Table relation map (adaptado para Sinergias de Resonators) */
.u169-card {
  background: var(--surface-1);
  border: 1px solid var(--border);
  border-radius: 20px;
  padding: 22px;
}
.u169-schema {
  height: 240px;
  position: relative;
  background-image: radial-gradient(var(--border) 1.2px, transparent 1.2px);
  background-size: 16px 16px;
  border-radius: 12px;
  border: 1px solid var(--border-subtle);
  overflow: hidden;
}
.u169-schema svg {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
}
.u169-schema path {
  stroke: var(--text-muted);
  stroke-width: 2;
  fill: none;
  transition: stroke .4s, stroke-width .4s;
}
.u169-schema path.active {
  stroke: var(--accent);
  stroke-width: 3;
  stroke-dasharray: 6 4;
  animation: u169-link 1.2s linear infinite;
}
@keyframes u169-link {
  to { stroke-dashoffset: -20; }
}
.u169-node {
  position: absolute;
  width: 130px;
  padding: 0;
  border-radius: 10px;
  background: var(--surface-2);
  border: 1px solid var(--border);
  overflow: hidden;
  text-align: left;
  cursor: pointer;
  transition: all .2s;
}
.u169-node b {
  display: block;
  padding: 8px 10px;
  background: rgba(0, 242, 254, 0.08);
  font-size: 12px;
  color: var(--text-pure);
}
.u169-node small {
  display: block;
  padding: 6px 10px;
  font-size: 10.5px;
  color: var(--text-secondary);
}
.u169-node[aria-pressed="true"] {
  border-color: var(--accent);
  box-shadow: 0 0 16px var(--accent-glow);
  transform: translateY(-2px);
}
.u169-node.sk { left: 5%; top: 30px; }
.u169-node.jy { right: 5%; top: 70px; }
.u169-node.yl { left: 12%; bottom: 25px; }

/* <!-- Lucian UX/UI Prompt #046 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#046 -->
   Element: Command palette modal */
.cmd-backdrop {
  position: fixed;
  inset: 0;
  background: rgba(5, 5, 8, 0.85);
  backdrop-filter: blur(10px);
  display: none;
  place-items: center;
  z-index: 10000;
}
.cmd-backdrop.open {
  display: grid;
}
.u046-pal {
  width: 100%;
  max-width: 560px;
  height: 480px;
  display: flex;
  flex-direction: column;
  border-radius: 24px;
  background: var(--surface-1);
  box-shadow: 0 0 0 1px var(--border), 0 34px 60px -20px rgba(0,0,0,0.9);
  overflow: hidden;
  animation: modalIn .15s var(--ease);
}
@keyframes modalIn {
  from { opacity: 0; transform: scale(0.96); }
  to { opacity: 1; transform: scale(1); }
}
.u046-field {
  position: relative;
  display: flex;
  align-items: center;
  gap: 12px;
  height: 60px;
  flex: none;
  padding: 0 18px;
  border-bottom: 1px solid var(--border);
}
.u046-field svg {
  width: 20px;
  height: 20px;
  stroke: var(--accent);
  stroke-width: 2;
  fill: none;
}
.u046-in {
  flex: 1;
  background: none;
  border: 0;
  font: inherit;
  font-size: 15px;
  font-weight: 600;
  color: var(--text-pure);
  outline: none;
}
.u046-in::placeholder {
  color: var(--text-muted);
}
.u046-body {
  position: relative;
  flex: 1;
  overflow-y: auto;
  padding: 8px 10px;
}
.u046-list {
  list-style: none;
}
.u046-g {
  padding: 10px 10px 4px;
  font-size: 10.5px;
  font-weight: 800;
  letter-spacing: .08em;
  color: var(--text-muted);
  text-transform: uppercase;
}
.u046-op {
  display: flex;
  align-items: center;
  gap: 12px;
  height: 46px;
  padding: 0 12px;
  border-radius: 12px;
  font-size: 14px;
  font-weight: 600;
  color: var(--text-secondary);
  cursor: pointer;
  transition: all .15s;
}
.u046-op:hover, .u046-op[aria-selected="true"] {
  background: var(--accent-soft);
  color: var(--accent);
}
.u046-foot {
  display: flex;
  align-items: center;
  gap: 14px;
  height: 44px;
  padding: 0 18px;
  border-top: 1px solid var(--border);
  font-size: 12px;
  color: var(--text-muted);
  font-family: var(--mono);
}

/* <!-- Lucian UX/UI Prompt #070 · MIT License (c) 2026 Seokwoooo · https://lucianlabs.dev/uxui-prompt/#070 -->
   Element: Stacking toasts */
.toast-zone {
  position: fixed;
  right: 24px;
  bottom: 24px;
  width: 340px;
  display: flex;
  flex-direction: column-reverse;
  gap: 10px;
  z-index: 9999;
  pointer-events: none;
}
.toast-item {
  pointer-events: auto;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 16px;
  border-radius: 16px;
  background: var(--surface-1);
  box-shadow: 0 0 0 1px var(--border), 0 16px 32px -12px rgba(0,0,0,0.8);
  animation: toastIn .35s var(--spring);
}
@keyframes toastIn {
  from { transform: translateY(40px) scale(0.9); opacity: 0; }
  to { transform: none; opacity: 1; }
}
.toast-ic {
  width: 32px;
  height: 32px;
  border-radius: 10px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
  background: var(--accent-soft);
  color: var(--accent);
}
.toast-tx b {
  display: block;
  font-size: 13.5px;
  font-weight: 750;
  color: var(--text-pure);
}
.toast-tx small {
  display: block;
  font-size: 12px;
  color: var(--text-secondary);
}

/* ============================================================================
   TELA: KANVAS TETHYS (DOT MATRIX INTERATIVO + SPOTLIGHT + CONSTELAÇÕES)
   ============================================================================ */
.kanvas-viewport-wrapper {
  height: clamp(480px, 66vh, 760px);
  background: var(--bg-void);
  border: 1px solid var(--border);
  border-radius: var(--r-md);
  position: relative;
  overflow: hidden;
  cursor: crosshair;
}
.kanvas-viewport-wrapper canvas {
  width: 100%;
  height: 100%;
  display: block;
}
.kanvas-telemetry-hud {
  position: absolute;
  top: 18px;
  left: 18px;
  background: rgba(12, 14, 23, 0.88);
  backdrop-filter: blur(10px);
  border: 1px solid var(--border);
  border-radius: var(--r-sm);
  padding: 14px 18px;
  font: 11.5px var(--mono);
  color: var(--text-secondary);
  pointer-events: none;
}
.kanvas-telemetry-hud strong {
  color: var(--accent);
}

/* Indicador de Versão */
.prototype-stamp {
  position: fixed;
  bottom: 14px;
  left: 14px;
  background: var(--surface-1);
  border: 1px solid var(--border);
  border-radius: 20px;
  padding: 5px 14px;
  font: 600 11px var(--mono);
  color: var(--text-muted);
  display: flex;
  align-items: center;
  gap: 8px;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
  z-index: 900;
}
  </style>
</head>
<body>

<div class="app-shell">
  <!-- CABEÇALHO SUPERIOR (TOPBAR COM ABAS CÔNCAVAS) -->
  <header class="shell-header">
    <button class="toggle-anchor" id="sidebarToggle" title="Alternar Barra Lateral (Fixo em X:0)" aria-label="Alternar Barra Lateral">
      <div class="toggle-ring">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <rect width="18" height="18" x="3" y="3" rx="2"/>
          <path d="M9 3v18"/>
        </svg>
        <span class="toggle-badge-0px">0px</span>
      </div>
    </button>

    <!-- Faixa de Abas Dinâmicas -->
    <nav class="tab-strip" id="tabStrip" aria-label="Abas de Trabalho">
      <button class="tab-item active" data-page="p-home">
        <span class="tab-icon">◈</span>
        <span>Início</span>
        <span class="tab-close" title="Fechar aba">×</span>
      </button>
      <button class="tab-item" data-page="p-resonators">
        <span class="tab-icon">👥</span>
        <span>Operadores</span>
        <span class="tab-close" title="Fechar aba">×</span>
      </button>
      <button class="tab-item" data-page="p-dossier">
        <span class="tab-icon" style="color:var(--el-spectro);">✦</span>
        <span>Dossiê Confidencial</span>
        <span class="tab-close" title="Fechar aba">×</span>
      </button>
      <button class="tab-item" data-page="p-comparator">
        <span class="tab-icon" style="color:var(--accent);">⬡</span>
        <span>Comparador & Sinergias</span>
        <span class="tab-close" title="Fechar aba">×</span>
      </button>
      <button class="tab-item" data-page="p-kanvas">
        <span class="tab-icon" style="color:var(--accent-violet);">✧</span>
        <span>Kanvas Tethys</span>
        <span class="tab-close" title="Fechar aba">×</span>
      </button>
      <button class="tab-item" data-page="p-components">
        <span class="tab-icon">⚡</span>
        <span>Showcase Lucian UX/UI</span>
        <span class="tab-close" title="Fechar aba">×</span>
      </button>
    </nav>

    <!-- Ações Rápidas -->
    <div class="header-actions">
      <button class="quick-search" id="quickSearchBtn" title="Busca Global (Ctrl+K)">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="11" cy="11" r="8"/>
          <path d="m21 21-4.3-4.3"/>
        </svg>
        <span>Buscar registros…</span>
        <kbd>Ctrl+K</kbd>
      </button>
      <div class="status-pill">
        <span class="status-pulse"></span>
        <span>TETHYS_LIVE</span>
      </div>
    </div>
  </header>

  <!-- CORPO PRINCIPAL (SIDEBAR + MAIN) -->
  <div class="shell-body">
    <!-- BARRA LATERAL RECOLHÍVEL (ELEMENTO #040) -->
    <aside class="sidebar" id="appSidebar">
      <div class="brand-box">
        <div class="brand-sigil">
          <!-- Borboleta Cósmica SVG da Shorekeeper -->
          <svg viewBox="0 0 24 24">
            <path d="M12 3c-1.5 2-4 5-8 5s-2 6 2 9 6-2 6-2 2 5 6 2 6-6 2-9-6.5-3-8-5z"/>
          </svg>
        </div>
        <div class="brand-info">
          <h2>TETHYS</h2>
          <span>Black Shores Archive</span>
        </div>
      </div>

      <div class="nav-section">
        <div class="nav-title">Arquivo Operacional</div>
        <button class="nav-link active" data-page="p-home" data-tooltip="Início">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="m3 9 9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>
          <span class="nav-label">Início & Overview</span>
        </button>
        <button class="nav-link" data-page="p-resonators" data-tooltip="Operadores">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>
          <span class="nav-label">Operadores</span>
          <span class="nav-count">4</span>
        </button>
        <button class="nav-link" data-page="p-dossier" data-tooltip="Dossiê Confidencial">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/><line x1="16" x2="8" y1="13" y2="13"/><line x1="16" x2="8" y1="17" y2="17"/></svg>
          <span class="nav-label">Dossiê da Shorekeeper</span>
        </button>
      </div>

      <div class="nav-section">
        <div class="nav-title">Análise & Matriz</div>
        <button class="nav-link" data-page="p-comparator" data-tooltip="Comparador">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/><path d="M15 9h6"/></svg>
          <span class="nav-label">Comparador Analítico</span>
        </button>
        <button class="nav-link" data-page="p-kanvas" data-tooltip="Kanvas Tethys">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" style="color:var(--accent);"><circle cx="12" cy="12" r="3"/><path d="M12 3v3m0 12v3M3 12h3m12 0h3"/></svg>
          <span class="nav-label">Kanvas Tethys</span>
        </button>
        <button class="nav-link" data-page="p-components" data-tooltip="Showcase Lucian">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>
          <span class="nav-label">Showcase Lucian UX/UI</span>
        </button>
      </div>

      <div class="sidebar-footer">
        <button class="nav-link" onclick="triggerToast('Configurações sincronizadas localmente.', 'info')" data-tooltip="Ajustes">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>
          <span class="nav-label">Configurações</span>
        </button>
      </div>
    </aside>

    <!-- ÁREA DE VISUALIZAÇÃO PRINCIPAL -->
    <main class="main-viewport" id="mainViewport">
      <!-- ==================================================================
           TAB 1: INÍCIO / OVERVIEW (BENTO GRID #214 + CURSOR-LIT #228 + KPI #098 + PROMPT #233)
           ================================================================== -->
      <section class="view-page active" id="p-home">
        <div class="page-header">
          <div class="page-title-group">
            <h1 style="font-family:var(--serif); font-style:italic; font-size:36px; font-weight:600; color:var(--ink-lore);">
              "Observar. Registrar. Lembrar."
            </h1>
            <p>Terminal de Arquivo Operacional da Black Shores · Dados Oficiais de Wuthering Waves</p>
          </div>
          <button class="btn primary" onclick="triggerToast('Sincronizando com banco local Tethys...', 'info')">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>
            <span>Verificar Sincronização</span>
          </button>
        </div>

        <!-- Seção 1: Bento Grid Vivo (#214) & Telemetria em Tempo Real (#098) -->
        <div style="display:grid; grid-template-columns: 1fr 380px; gap:22px; margin-bottom:28px;">
          <!-- Bento Grid Interativo (#214) -->
          <div class="u214-box">
            <div class="u214-hd">
              <small>Capacidades do Arquivo</small>
              <h3>Sistema Tethys Integrado</h3>
            </div>
            <div class="u214-gd">
              <div class="u214-t" onclick="navigateTo('p-resonators')">
                <b>Biblioteca de Operadores</b>
                <small>Dossiês com atributos e escalonamento Nv. 90</small>
                <div style="margin-top:14px; font:700 24px var(--mono); color:var(--accent);">4 CATALOGADOS</div>
              </div>
              <div class="u214-t" onclick="navigateTo('p-comparator')">
                <b>Matriz de Comparação</b>
                <small>Cruzamento de ATK, HP, DEF e Sinergias</small>
                <div style="margin-top:14px; font:700 24px var(--mono); color:var(--gold);">6 ELEMENTOS</div>
              </div>
              <div class="u214-t" onclick="navigateTo('p-kanvas')">
                <b>Kanvas Tethys</b>
                <small>Dot Matrix com holofote reativo ao cursor</small>
                <div style="margin-top:14px; font:700 24px var(--mono); color:var(--accent-violet);">NÓ CORE ATIVO</div>
              </div>
              <div class="u214-t" onclick="triggerToast('Fontes de dados verificadas: Arikatsu/WutheringWaves_Data', 'ok')" style="grid-column: span 3;">
                <b>Integridade de Dados Kuro Games</b>
                <small>Zero dado inventado — Proveniência estrita e hashes criptográficos registrados</small>
              </div>
            </div>
          </div>

          <!-- Métrica com Dígitos Rolantes Odometer (#098) -->
          <div class="u098-widget">
            <div class="u098-h">
              <span class="u098-live"></span>
              <span>Telemetria do Arquivo</span>
            </div>
            <div class="u098-num" id="liveOdometer">
              <span class="u098-col" style="--d:1; --i:0"><span>0</span><span>1</span><span>2</span><span>3</span></span>
              <span class="u098-col" style="--d:6; --i:1"><span>0</span><span>1</span><span>2</span><span>3</span><span>4</span><span>5</span><span>6</span></span>
              <span class="u098-col" style="--d:7; --i:2"><span>0</span><span>1</span><span>2</span><span>3</span><span>4</span><span>5</span><span>6</span><span>7</span></span>
              <span class="u098-col" style="--d:1; --i:3"><span>0</span><span>1</span></span>
              <span class="u098-col" style="--d:3; --i:4"><span>0</span><span>1</span><span>2</span><span>3</span></span>
            </div>
            <div class="u098-dl">
              <span class="u098-bd">▲ HP Máximo</span>
              <span>The Shorekeeper Nv. 90</span>
            </div>
            <div class="u098-sp">
              <svg viewBox="0 0 340 110">
                <defs>
                  <linearGradient id="odometerGrad" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="var(--accent)" stop-opacity="0.3"/>
                    <stop offset="100%" stop-color="var(--accent)" stop-opacity="0"/>
                  </linearGradient>
                </defs>
                <path d="M0,80 Q80,20 160,50 T340,30 L340,110 L0,110 Z" fill="url(#odometerGrad)"/>
                <path d="M0,80 Q80,20 160,50 T340,30" class="u098-ln"/>
                <circle cx="340" cy="30" r="5" class="u098-hd"/>
              </svg>
            </div>
            <div class="u098-tabs">
              <button class="u098-tb" aria-pressed="true" onclick="updateOdometer('16713', 'The Shorekeeper HP')">
                <small>Shorekeeper</small>
                <b>16 713 HP</b>
              </button>
              <button class="u098-tb" aria-pressed="false" onclick="updateOdometer('10488', 'Jiyan HP')">
                <small>Jiyan</small>
                <b>10 488 HP</b>
              </button>
              <button class="u098-tb" aria-pressed="false" onclick="updateOdometer('11000', 'Yinlin HP')">
                <small>Yinlin</small>
                <b>11 000 HP</b>
              </button>
            </div>
          </div>
        </div>

        <!-- Seção 2: Cards com Borda Iluminada por Cursor (#228) -->
        <h3 style="font-size:16px; font-weight:800; color:var(--text-pure); margin-bottom:14px;">Módulos de Exploração</h3>
        <div class="u228-container" id="cursorLitCards">
          <div class="u228-c" onclick="navigateTo('p-resonators')">
            <div class="u228-in">
              <span class="u228-ic">👤</span>
              <b>Arquivo de Resonators</b>
              <span>Consulte fichas completas, afinidades elementais e papéis táticos verificados.</span>
            </div>
          </div>
          <div class="u228-c" onclick="navigateTo('p-dossier')">
            <div class="u228-in">
              <span class="u228-ic" style="color:var(--el-spectro)">✦</span>
              <b>Dossiê da Shorekeeper</b>
              <span>Registro detalhado da Guardiã primária, multiplicadores de habilidades e lore.</span>
            </div>
          </div>
          <div class="u228-c" onclick="navigateTo('p-comparator')">
            <div class="u228-in">
              <span class="u228-ic" style="color:var(--gold)">⚔</span>
              <b>Comparador Analítico</b>
              <span>Tabela comparativa com realce de maiores valores de combate e relações de sinergia.</span>
            </div>
          </div>
          <div class="u228-c" onclick="navigateTo('p-kanvas')">
            <div class="u228-in">
              <span class="u228-ic" style="color:var(--accent-violet)">✧</span>
              <b>Kanvas Tethys</b>
              <span>Visualizador gráfico com grade matricial de pontos sensível ao cursor.</span>
            </div>
          </div>
        </div>

        <!-- Seção 3: Terminal de Consulta da IA com Sugestões Dinâmicas (#233) -->
        <div class="u233-wrapper">
          <h3 class="u233-h">Consultar o Arquivo Tethys (IA Local)</h3>
          <p class="u233-s">Faça perguntas sobre os Resonators, sinergias e multiplicadores da Black Shores</p>
          <div class="u233-bx">
            <div class="u233-in">
              <input type="text" class="u233-tx" id="aiQueryInput" placeholder="Ex: Quais são as habilidades da Shorekeeper?" autocomplete="off">
              <button class="u233-go" onclick="submitAiQuery()" title="Enviar Consulta">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" width="16" height="16"><line x1="22" y1="2" x2="11" y2="13"/><polygon points="22 2 15 22 11 13 2 9 22 2"/></svg>
              </button>
            </div>
          </div>
          <div class="u233-chs">
            <button class="u233-ch" onclick="fillAiQuery('Qual é o HP base da Shorekeeper no nível 90?')">HP da Shorekeeper Nv. 90</button>
            <button class="u233-ch" onclick="fillAiQuery('Comparar atributos de Jiyan e Yinlin')">Jiyan vs Yinlin</button>
            <button class="u233-ch" onclick="fillAiQuery('Quais são as 4 habilidades do kit da Sanhua?')">Kit da Sanhua</button>
          </div>
        </div>
      </section>

      <!-- ==================================================================
           TAB 2: OPERADORES (SPOTLIGHT-TILT CARDS #050 + FILTROS #433 + PAGINAÇÃO #449)
           ================================================================== -->
      <section class="view-page" id="p-resonators">
        <div class="page-header">
          <div class="page-title-group">
            <h1>Biblioteca de Operadores (Resonators)</h1>
            <p>Catálogo de dados oficiais verificados sem invenções · Nível 90 Máximo</p>
          </div>
          <div style="display:flex; gap:10px;">
            <input type="text" id="resonatorSearchInput" placeholder="Buscar por nome..." style="height:36px; background:var(--surface-1); border:1px solid var(--border); border-radius:var(--r-sm); padding:0 12px; color:var(--text-pure); font-size:13px;" oninput="filterResonatorCards()">
          </div>
        </div>

        <!-- Filtros Táteis por Elemento (#433) -->
        <div style="display:flex; flex-wrap:wrap; gap:8px; margin-bottom:24px;" id="elementFilterBar">
          <button class="btn primary" data-el="all" onclick="filterByElement('all')">Todos</button>
          <button class="btn" data-el="Spectro" onclick="filterByElement('Spectro')"><span style="color:var(--el-spectro)">✦</span> Spectro</button>
          <button class="btn" data-el="Aero" onclick="filterByElement('Aero')"><span style="color:var(--el-aero)">🌪</span> Aero</button>
          <button class="btn" data-el="Electro" onclick="filterByElement('Electro')"><span style="color:var(--el-electro)">⚡</span> Electro</button>
          <button class="btn" data-el="Glacio" onclick="filterByElement('Glacio')"><span style="color:var(--el-glacio)">❄</span> Glacio</button>
        </div>

        <!-- Grid de Cards com Efeito Tilt 3D (#050) -->
        <div class="u050-grid" id="resonatorGrid">
          <!-- CARD 1: THE SHOREKEEPER -->
          <article class="u050" style="--el:var(--el-spectro); --el-rgb:var(--el-spectro-rgb);" data-name="The Shorekeeper" data-element="Spectro" onclick="openDossier('shorekeeper')">
            <div class="u050-card">
              <span class="u050-glare"></span>
              <div class="u050-img">
                <span class="u050-rarity five-star">★★★★★</span>
                <span class="u050-tag">✦ Spectro</span>
                <div class="sigil-art">
                  <svg viewBox="0 0 64 64" fill="none">
                    <circle cx="32" cy="32" r="28" stroke="rgba(255,209,102,0.35)" stroke-width="1.5" stroke-dasharray="3 3"/>
                    <path d="M32 10c-3 5-8 12-16 12s-4 14 4 20 12-4 12-4 4 10 12 4 12-14 4-20-13-7-16-12z" fill="url(#skGrad)"/>
                    <circle cx="32" cy="32" r="3" fill="#ffffff"/>
                    <defs>
                      <linearGradient id="skGrad" x1="16" y1="10" x2="48" y2="42" gradientUnits="userSpaceOnUse">
                        <stop stop-color="#ffd166"/>
                        <stop offset="1" stop-color="#b7a4ff"/>
                      </linearGradient>
                    </defs>
                  </svg>
                </div>
              </div>
              <div class="u050-body">
                <h3 class="u050-h">The Shorekeeper</h3>
                <span class="u050-role">Retificador · Guardiã da Black Shores</span>
                <div class="u050-stats">
                  <div><label>HP Máx (Nv. 90)</label><strong>16 713</strong></div>
                  <div><label>ATK Base</label><strong>288</strong></div>
                  <div><label>DEF Base</label><strong>1 100</strong></div>
                  <div><label>Taxa / Dano Crit</label><strong>5% / 150%</strong></div>
                </div>
                <div class="u050-foot">
                  <span class="u050-meta">ARQ-RES-0050</span>
                  <span class="u050-link">Abrir Dossiê →</span>
                </div>
              </div>
            </div>
          </article>

          <!-- CARD 2: JIYAN -->
          <article class="u050" style="--el:var(--el-aero); --el-rgb:var(--el-aero-rgb);" data-name="Jiyan" data-element="Aero" onclick="openDossier('jiyan')">
            <div class="u050-card">
              <span class="u050-glare"></span>
              <div class="u050-img">
                <span class="u050-rarity five-star">★★★★★</span>
                <span class="u050-tag">🌪 Aero</span>
                <div class="sigil-art">
                  <svg viewBox="0 0 64 64" fill="none">
                    <path d="M32 6L38 20L52 24L42 34L44 48L32 40L20 48L22 34L12 24L26 20Z" stroke="#4fe8b7" stroke-width="2" fill="rgba(79,232,183,0.25)"/>
                    <circle cx="32" cy="28" r="6" fill="#4fe8b7"/>
                  </svg>
                </div>
              </div>
              <div class="u050-body">
                <h3 class="u050-h">Jiyan</h3>
                <span class="u050-role">Espada Larga · General de Jinzhou</span>
                <div class="u050-stats">
                  <div><label>HP Máx (Nv. 90)</label><strong>10 488</strong></div>
                  <div><label>ATK Base</label><strong>437</strong></div>
                  <div><label>DEF Base</label><strong>1 186</strong></div>
                  <div><label>Taxa / Dano Crit</label><strong>5% / 150%</strong></div>
                </div>
                <div class="u050-foot">
                  <span class="u050-meta">ARQ-RES-0022</span>
                  <span class="u050-link">Abrir Dossiê →</span>
                </div>
              </div>
            </div>
          </article>

          <!-- CARD 3: YINLIN -->
          <article class="u050" style="--el:var(--el-electro); --el-rgb:var(--el-electro-rgb);" data-name="Yinlin" data-element="Electro" onclick="openDossier('yinlin')">
            <div class="u050-card">
              <span class="u050-glare"></span>
              <div class="u050-img">
                <span class="u050-rarity five-star">★★★★★</span>
                <span class="u050-tag">⚡ Electro</span>
                <div class="sigil-art">
                  <svg viewBox="0 0 64 64" fill="none">
                    <path d="M36 8L18 34H34L28 56L46 30H30L36 8Z" fill="rgba(183,160,255,0.3)" stroke="#b7a0ff" stroke-width="2"/>
                  </svg>
                </div>
              </div>
              <div class="u050-body">
                <h3 class="u050-h">Yinlin</h3>
                <span class="u050-role">Retificador · Terceiro Tribunal</span>
                <div class="u050-stats">
                  <div><label>HP Máx (Nv. 90)</label><strong>11 000</strong></div>
                  <div><label>ATK Base</label><strong>400</strong></div>
                  <div><label>DEF Base</label><strong>1 283</strong></div>
                  <div><label>Taxa / Dano Crit</label><strong>5% / 150%</strong></div>
                </div>
                <div class="u050-foot">
                  <span class="u050-meta">ARQ-RES-0038</span>
                  <span class="u050-link">Abrir Dossiê →</span>
                </div>
              </div>
            </div>
          </article>

          <!-- CARD 4: SANHUA -->
          <article class="u050" style="--el:var(--el-glacio); --el-rgb:var(--el-glacio-rgb);" data-name="Sanhua" data-element="Glacio" onclick="openDossier('sanhua')">
            <div class="u050-card">
              <span class="u050-glare"></span>
              <div class="u050-img">
                <span class="u050-rarity four-star">★★★★</span>
                <span class="u050-tag">❄ Glacio</span>
                <div class="sigil-art">
                  <svg viewBox="0 0 64 64" fill="none">
                    <path d="M32 8V56M8 32H56M15 15L49 49M49 15L15 49" stroke="#67e8f9" stroke-width="2"/>
                    <circle cx="32" cy="32" r="6" fill="rgba(103,232,249,0.35)"/>
                  </svg>
                </div>
              </div>
              <div class="u050-body">
                <h3 class="u050-h">Sanhua</h3>
                <span class="u050-role">Espada · Guarda de Jinzhou</span>
                <div class="u050-stats">
                  <div><label>HP Máx (Nv. 90)</label><strong>10 062</strong></div>
                  <div><label>ATK Base</label><strong>275</strong></div>
                  <div><label>DEF Base</label><strong>941</strong></div>
                  <div><label>Taxa / Dano Crit</label><strong>5% / 150%</strong></div>
                </div>
                <div class="u050-foot">
                  <span class="u050-meta">ARQ-RES-0012</span>
                  <span class="u050-link">Abrir Dossiê →</span>
                </div>
              </div>
            </div>
          </article>
        </div>
      </section>

      <!-- ==================================================================
           TAB 3: DOSSIÊ CONFIDENCIAL (THE SHOREKEEPER EDITORIAL)
           ================================================================== -->
      <section class="view-page" id="p-dossier">
        <!-- Banner Mestre com Watermark ARQ-RES-0050 -->
        <div style="display:flex; flex-wrap:wrap; gap:28px; padding:32px; background:radial-gradient(circle at 10% 20%, rgba(255, 209, 102, 0.15) 0%, transparent 60%), linear-gradient(135deg, var(--surface-1) 0%, #0d101a 100%); border:1px solid rgba(255, 209, 102, 0.3); border-radius:24px; margin-bottom:28px; position:relative; box-shadow:0 14px 40px rgba(0,0,0,0.5);">
          <div style="position:absolute; right:28px; top:20px; font:800 42px var(--mono); color:rgba(255,255,255,0.03); pointer-events:none;">ARQ-RES-0050</div>
          
          <div style="width:140px; height:180px; border-radius:18px; display:flex; flex-direction:column; align-items:center; justify-content:center; background:radial-gradient(circle at 50% 50%, rgba(255,209,102,0.3) 0%, transparent 75%), var(--surface-2); border:1px solid rgba(255,209,102,0.4); box-shadow:0 0 24px rgba(255,209,102,0.25);">
            <svg viewBox="0 0 64 64" fill="none" width="80" height="80">
              <path d="M32 10c-3 5-8 12-16 12s-4 14 4 20 12-4 12-4 4 10 12 4 12-14 4-20-13-7-16-12z" fill="#ffd166"/>
              <circle cx="32" cy="32" r="3" fill="#ffffff"/>
            </svg>
            <span style="font:800 12px var(--mono); color:var(--gold); margin-top:8px;">★★★★★</span>
          </div>

          <div style="flex:1; min-width:320px; display:flex; flex-direction:column;">
            <div style="display:flex; align-items:center; gap:12px;">
              <h2 style="font-size:32px; font-weight:800; color:var(--text-pure);" id="dossierCharName">The Shorekeeper</h2>
              <span style="font:700 11px var(--mono); color:var(--el-spectro); background:rgba(255,209,102,0.15); border:1px solid rgba(255,209,102,0.3); padding:2px 8px; border-radius:4px;">SPECTRO</span>
            </div>
            <span style="font-size:14px; color:var(--accent); font-weight:600; margin-top:2px;">Guardiã Primária da Black Shores · Retificador</span>
            
            <p style="font:italic 18px/1.65 var(--serif); color:var(--ink-lore); margin:16px 0; max-width:720px; padding-left:16px; border-left:3px solid var(--accent);" id="dossierCharLore">
              "As estrelas do mar profundo não se apagam enquanto houver alguém para ler seus registros no fluxo de Tethys."
            </p>

            <div style="display:flex; flex-wrap:wrap; gap:10px; margin-top:auto;">
              <span class="btn" style="height:30px; font-size:11.5px; font-family:var(--mono);">HP: 16 713</span>
              <span class="btn" style="height:30px; font-size:11.5px; font-family:var(--mono);">ATK: 288</span>
              <span class="btn" style="height:30px; font-size:11.5px; font-family:var(--mono);">DEF: 1 100</span>
              <span class="btn" style="height:30px; font-size:11.5px; font-family:var(--mono); color:var(--gold); border-color:var(--gold);">Taxa Crit: 5% / Dano Crit: 150%</span>
            </div>
          </div>
        </div>

        <!-- Sub-Abas do Dossiê -->
        <div style="display:flex; gap:6px; border-bottom:1px solid var(--border); margin-bottom:24px;">
          <button class="btn primary" onclick="switchDossierTab('dt-skills', this)">Kit de Habilidades</button>
          <button class="btn" onclick="switchDossierTab('dt-lore', this)">Crônica da Black Shores</button>
        </div>

        <div id="dt-skills">
          <div style="display:grid; grid-template-columns:1fr 1fr; gap:16px;">
            <div style="background:var(--surface-1); border:1px solid var(--border); border-radius:16px; padding:18px;">
              <span style="font:700 11px var(--mono); color:var(--accent);">ATAQUE BÁSICO</span>
              <h4 style="font-size:16px; font-weight:700; color:var(--text-pure); margin-top:4px;">Origin Calculus</h4>
              <p style="font-size:13px; color:var(--text-secondary); margin-top:6px;">Executa até 4 ataques contínuos com retificador cósmico, causando Dano Spectro cumulativo.</p>
            </div>
            <div style="background:var(--surface-1); border:1px solid var(--border); border-radius:16px; padding:18px;">
              <span style="font:700 11px var(--mono); color:var(--accent);">HABILIDADE DE RESSONÂNCIA</span>
              <h4 style="font-size:16px; font-weight:700; color:var(--text-pure); margin-top:4px;">Chaos Theory</h4>
              <p style="font-size:13px; color:var(--text-secondary); margin-top:6px;">Libera borboletas luminescentes de Tethys que buscam inimigos e restauram HP para todos os aliados.</p>
            </div>
            <div style="background:var(--surface-1); border:1px solid var(--border); border-radius:16px; padding:18px;">
              <span style="font:700 11px var(--mono); color:var(--gold);">LIBERAÇÃO DE RESSONÂNCIA (ULTIMATE)</span>
              <h4 style="font-size:16px; font-weight:700; color:var(--text-pure); margin-top:4px;">End Loop</h4>
              <p style="font-size:13px; color:var(--text-secondary); margin-top:6px;">Ergue o Domínio Estelar de Tethys: amplifica Taxa Crítica em 12.5% e Dano Crítico em 25% para todo o grupo.</p>
            </div>
            <div style="background:var(--surface-1); border:1px solid var(--border); border-radius:16px; padding:18px;">
              <span style="font:700 11px var(--mono); color:var(--accent-violet);">CIRCUITO FORTE</span>
              <h4 style="font-size:16px; font-weight:700; color:var(--text-pure); margin-top:4px;">Astral Chord</h4>
              <p style="font-size:13px; color:var(--text-secondary); margin-top:6px;">Ao acumular Acordes Estelares, dispara dano em área concentrado e converte Concerto em recarga de energia.</p>
            </div>
          </div>
        </div>

        <div id="dt-lore" style="display:none;">
          <div style="background:var(--surface-1); border:1px solid var(--border); border-radius:16px; padding:28px; max-width:820px; font:400 18px/1.85 var(--serif); color:var(--ink-lore);">
            <p>Sob a superfície opaca do Mar de Tethys, onde o tempo não obedece às marés biológicas da humanidade, a Guardiã vigia o tecido de memórias pré-Lament. Cada cálculo que ela processa é uma estrela que se recusa a morrer na escuridão.</p>
            <p style="margin-top:16px;">"Observar é o primeiro ato de misericórdia. Lembrar é a garantia de que nenhum sacrifício no mar de Tethys foi em vão." — Fragmento de Registro Confidencial ARQ-REC-001.</p>
          </div>
        </div>
      </section>

      <!-- ==================================================================
           TAB 4: COMPARADOR ANALÍTICO & SINERGIAS (COM MAPA #169)
           ================================================================== -->
      <section class="view-page" id="p-comparator">
        <div class="page-header">
          <div class="page-title-group">
            <h1>Comparador de Operadores & Mapa de Sinergias</h1>
            <p>Matriz analítica lado a lado com realce do maior valor de combate verificado</p>
          </div>
        </div>

        <div style="display:grid; grid-template-columns: 1fr 380px; gap:22px;">
          <!-- Tabela Comparativa -->
          <div style="background:var(--surface-1); border:1px solid var(--border); border-radius:20px; overflow:hidden;">
            <table style="width:100%; border-collapse:collapse; text-align:left; font-size:13.5px;">
              <thead>
                <tr style="background:var(--surface-2); border-bottom:1px solid var(--border);">
                  <th style="padding:14px 18px; color:var(--text-muted); font-family:var(--mono);">ATRIBUTO (NV. 90)</th>
                  <th style="padding:14px 18px; color:var(--el-spectro);">The Shorekeeper</th>
                  <th style="padding:14px 18px; color:var(--el-aero);">Jiyan</th>
                  <th style="padding:14px 18px; color:var(--el-electro);">Yinlin</th>
                  <th style="padding:14px 18px; color:var(--el-glacio);">Sanhua</th>
                </tr>
              </thead>
              <tbody>
                <tr style="border-bottom:1px solid var(--border-subtle);">
                  <td style="padding:12px 18px; color:var(--text-secondary); font-family:var(--mono);">HP Máximo</td>
                  <td style="padding:12px 18px; font-weight:800; color:var(--accent); font-family:var(--mono);">16 713 ★</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">10 488</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">11 000</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">10 062</td>
                </tr>
                <tr style="border-bottom:1px solid var(--border-subtle);">
                  <td style="padding:12px 18px; color:var(--text-secondary); font-family:var(--mono);">Ataque Base (ATK)</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">288</td>
                  <td style="padding:12px 18px; font-weight:800; color:var(--accent); font-family:var(--mono);">437 ★</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">400</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">275</td>
                </tr>
                <tr style="border-bottom:1px solid var(--border-subtle);">
                  <td style="padding:12px 18px; color:var(--text-secondary); font-family:var(--mono);">Defesa Base (DEF)</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">1 100</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">1 186</td>
                  <td style="padding:12px 18px; font-weight:800; color:var(--accent); font-family:var(--mono);">1 283 ★</td>
                  <td style="padding:12px 18px; font-family:var(--mono);">941</td>
                </tr>
                <tr style="border-bottom:1px solid var(--border-subtle);">
                  <td style="padding:12px 18px; color:var(--text-secondary); font-family:var(--mono);">Arma</td>
                  <td style="padding:12px 18px;">Retificador</td>
                  <td style="padding:12px 18px;">Espada Larga</td>
                  <td style="padding:12px 18px;">Retificador</td>
                  <td style="padding:12px 18px;">Espada</td>
                </tr>
                <tr>
                  <td style="padding:12px 18px; color:var(--text-secondary); font-family:var(--mono);">Raridade</td>
                  <td style="padding:12px 18px; color:var(--gold);">5★</td>
                  <td style="padding:12px 18px; color:var(--gold);">5★</td>
                  <td style="padding:12px 18px; color:var(--gold);">5★</td>
                  <td style="padding:12px 18px; color:var(--purple-4s);">4★</td>
                </tr>
              </tbody>
            </table>
          </div>

          <!-- Mapa de Relações de Sinergia (#169) -->
          <div class="u169-card">
            <h4 style="font-size:15px; font-weight:800; color:var(--text-pure); margin-bottom:14px;">Mapa de Relações de Concerto</h4>
            <div class="u169-schema">
              <svg viewBox="0 0 340 240">
                <path data-link="0" d="M120,60 L240,100" class="active"/>
                <path data-link="1" d="M120,180 L240,100" class="active"/>
              </svg>
              <button class="u169-node sk" aria-pressed="true" onclick="highlightRelation(0)">
                <b>Shorekeeper</b>
                <small>Suporte / Crit</small>
              </button>
              <button class="u169-node jy" aria-pressed="true" onclick="highlightRelation(1)">
                <b>Jiyan</b>
                <small>Main DPS Aero</small>
              </button>
              <button class="u169-node yl" aria-pressed="false" onclick="highlightRelation(2)">
                <b>Yinlin</b>
                <small>Sub DPS Coord.</small>
              </button>
            </div>
            <p style="font-size:12px; color:var(--text-secondary); margin-top:12px;" id="relationDesc">
              A Shorekeeper amplifica a Taxa Crítica e Dano Crítico de Jiyan durante o Domínio Estelar.
            </p>
          </div>
        </div>
      </section>

      <!-- ==================================================================
           TAB 5: KANVAS TETHYS (DOT MATRIX INTERATIVO COM SPOTLIGHT)
           ================================================================== -->
      <section class="view-page" id="p-kanvas">
        <div class="page-header">
          <div class="page-title-group">
            <h1>Kanvas Tethys — Matriz de Pontos & Holofote Espectral</h1>
            <p>Grade matricial de 24px com iluminação radial (spotlight) seguindo o cursor e constelações</p>
          </div>
          <button class="btn" onclick="triggerToast('Coordenadas de Tethys sincronizadas.', 'ok')">Resetar Visão</button>
        </div>

        <div class="kanvas-viewport-wrapper" id="kanvasContainer">
          <canvas id="kanvasCanvas"></canvas>
          <div class="kanvas-telemetry-hud">
            <div>NÓ CENTRAL: <strong>TETHYS_ARCHIVE_CORE</strong></div>
            <div>STATUS: <strong style="color:var(--success);">SINCRONIZADO</strong></div>
            <div>COORDENADAS: <span id="kanvasCoords">X: 0 | Y: 0</span></div>
            <div>RESPLENDOR: <span id="kanvasLightIntensity">100%</span></div>
          </div>
        </div>
      </section>

      <!-- ==================================================================
           TAB 6: SHOWCASE LUCIAN UX/UI & SISTEMA BLOOM
           ================================================================== -->
      <section class="view-page" id="p-components">
        <div class="page-header">
          <div class="page-title-group">
            <h1>Showcase Lucian UX/UI Prompt & Design System Bloom</h1>
            <p>Controles táteis, física spring, tokens --ux-* integrados e microinterações</p>
          </div>
        </div>

        <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(320px, 1fr)); gap:22px;">
          <!-- Card de Toggles (#433) -->
          <div style="background:var(--surface-1); border:1px solid var(--border); border-radius:20px; padding:24px;">
            <h4 style="font-size:16px; font-weight:800; color:var(--text-pure); margin-bottom:18px;">Controles Táteis (#433)</h4>
            <div style="display:flex; flex-direction:column; gap:16px;">
              <label style="display:flex; align-items:center; gap:12px; cursor:pointer;">
                <input type="checkbox" checked style="accent-color:var(--accent); width:18px; height:18px;">
                <span>Ativar Efeito de Holofote no Kanvas</span>
              </label>
              <label style="display:flex; align-items:center; gap:12px; cursor:pointer;">
                <input type="checkbox" checked style="accent-color:var(--accent); width:18px; height:18px;">
                <span>Física de Mola Spring (.34, 1.45, .64, 1)</span>
              </label>
              <label style="display:flex; align-items:center; gap:12px; cursor:pointer;">
                <input type="checkbox" style="accent-color:var(--accent); width:18px; height:18px;">
                <span>Modo de Alto Contraste</span>
              </label>
            </div>
          </div>

          <!-- Disparador de Notificações (#070) -->
          <div style="background:var(--surface-1); border:1px solid var(--border); border-radius:20px; padding:24px;">
            <h4 style="font-size:16px; font-weight:800; color:var(--text-pure); margin-bottom:18px;">Stacking Toasts (#070)</h4>
            <div style="display:flex; flex-wrap:wrap; gap:10px;">
              <button class="btn primary" onclick="triggerToast('Registro de Resonator salvo.', 'ok')">Toast Sucesso</button>
              <button class="btn" onclick="triggerToast('Aviso: Pity garantido ativo.', 'info')">Toast Info</button>
              <button class="btn" onclick="triggerToast('Erro de sincronização de rede.', 'err')">Toast Alerta</button>
            </div>
          </div>
        </div>
      </section>
    </main>
  </div>
</div>

<!-- ==========================================================================
     MODAL COMMAND PALETTE GLOBAL (#046)
     ========================================================================== -->
<div class="cmd-backdrop" id="cmdModal" onclick="if(event.target===this) toggleCmdModal(false)">
  <div class="u046-pal">
    <div class="u046-field">
      <svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><line x1="21" y1="21" x2="16.5" y2="16.5"/></svg>
      <input type="text" class="u046-in" id="cmdInput" placeholder="Buscar no Tethys ou digitar comando..." autocomplete="off">
      <kbd style="font:700 11px var(--mono); color:var(--text-muted); background:var(--surface-2); border:1px solid var(--border); padding:2px 6px; border-radius:4px;">ESC</kbd>
    </div>
    <div class="u046-body">
      <ul class="u046-list" id="cmdResultsList">
        <li class="u046-g">Navegação Rápida</li>
        <li class="u046-op" onclick="navigateTo('p-home'); toggleCmdModal(false)"><span>◈ Início & Overview</span></li>
        <li class="u046-op" onclick="navigateTo('p-resonators'); toggleCmdModal(false)"><span>👥 Biblioteca de Operadores</span></li>
        <li class="u046-op" onclick="navigateTo('p-dossier'); toggleCmdModal(false)"><span>✦ Dossiê da The Shorekeeper</span></li>
        <li class="u046-op" onclick="navigateTo('p-comparator'); toggleCmdModal(false)"><span>⬡ Comparador Analítico</span></li>
        <li class="u046-op" onclick="navigateTo('p-kanvas'); toggleCmdModal(false)"><span>✧ Kanvas Tethys (Dot Matrix)</span></li>
      </ul>
    </div>
    <div class="u046-foot">
      <span>↑↓ Navegar</span>
      <span>↵ Executar</span>
      <span>ESC Fechar</span>
    </div>
  </div>
</div>

<!-- CONTAINER DE TOASTS EMPILHADOS (#070) -->
<div class="toast-zone" id="toastContainer"></div>

<!-- STAMP DO PROTÓTIPO -->
<div class="prototype-stamp">
  <span style="color:var(--accent);">●</span>
  <span>TETHYS v4.0 · BLOOM & LUCIAN UX/UI PROMPT</span>
</div>

<script>
/* ============================================================================
   LÓGICA JAVASCRIPT: NAVEGAÇÃO, INTERAÇÕES LUCIAN E KANVAS SPOTLIGHT
   ============================================================================ */

// 1. Navegação de Abas
function navigateTo(pageId) {
  document.querySelectorAll('.view-page').forEach(el => el.classList.remove('active'));
  document.querySelectorAll('.tab-item').forEach(el => el.classList.remove('active'));
  document.querySelectorAll('.nav-link').forEach(el => el.classList.remove('active'));

  const targetPage = document.getElementById(pageId);
  if (targetPage) targetPage.classList.add('active');

  const activeTab = document.querySelector(`.tab-item[data-page="${pageId}"]`);
  if (activeTab) activeTab.classList.add('active');

  const activeLink = document.querySelector(`.nav-link[data-page="${pageId}"]`);
  if (activeLink) activeLink.classList.add('active');

  if (pageId === 'p-kanvas') {
    setTimeout(initKanvas, 60);
  }
}

document.querySelectorAll('.tab-item').forEach(tab => {
  tab.addEventListener('click', (e) => {
    if (e.target.classList.contains('tab-close')) return;
    const page = tab.getAttribute('data-page');
    if (page) navigateTo(page);
  });
});

document.querySelectorAll('.nav-link[data-page]').forEach(link => {
  link.addEventListener('click', () => {
    const page = link.getAttribute('data-page');
    if (page) navigateTo(page);
  });
});

// Toggle Sidebar
const sidebar = document.getElementById('appSidebar');
const sidebarToggle = document.getElementById('sidebarToggle');
sidebarToggle.addEventListener('click', () => {
  sidebar.classList.toggle('collapsed');
});

// 2. Command Palette (Ctrl+K / Cmd+K)
function toggleCmdModal(show) {
  const modal = document.getElementById('cmdModal');
  modal.classList.toggle('open', show);
  if (show) {
    document.getElementById('cmdInput').focus();
  }
}

document.getElementById('quickSearchBtn').addEventListener('click', () => toggleCmdModal(true));

window.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    const modal = document.getElementById('cmdModal');
    toggleCmdModal(!modal.classList.contains('open'));
  }
  if (e.key === 'Escape') {
    toggleCmdModal(false);
  }
});

// 3. Stacking Toasts (#070)
function triggerToast(msg, type = 'ok') {
  const container = document.getElementById('toastContainer');
  const toast = document.createElement('div');
  toast.className = 'toast-item';
  const icon = type === 'ok' ? '✓' : type === 'err' ? '⚠' : 'ℹ';
  toast.innerHTML = `
    <span class="toast-ic">${icon}</span>
    <div class="toast-tx">
      <b>${msg}</b>
      <small>Terminal Tethys · agora</small>
    </div>
  `;
  container.appendChild(toast);
  setTimeout(() => {
    toast.style.opacity = '0';
    toast.style.transform = 'translateY(20px)';
    setTimeout(() => toast.remove(), 350);
  }, 4000);
}

// 4. Cursor-lit Glowing Card Borders (#228)
const litContainer = document.getElementById('cursorLitCards');
if (litContainer) {
  litContainer.addEventListener('pointermove', (e) => {
    const rect = litContainer.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    litContainer.querySelectorAll('.u228-c').forEach(card => {
      const cRect = card.getBoundingClientRect();
      const lx = e.clientX - cRect.left;
      const ly = e.clientY - cRect.top;
      card.style.setProperty('--cx', lx + 'px');
      card.style.setProperty('--cy', ly + 'px');
      card.style.setProperty('--o', '1');
      card.querySelector('.u228-in').style.setProperty('--cx', lx + 'px');
      card.querySelector('.u228-in').style.setProperty('--cy', ly + 'px');
    });
  });
  litContainer.addEventListener('pointerleave', () => {
    litContainer.querySelectorAll('.u228-c').forEach(card => {
      card.style.setProperty('--o', '0');
    });
  });
}

// 5. Spotlight-tilt Cards (#050)
document.querySelectorAll('.u050').forEach(cardEl => {
  cardEl.addEventListener('pointermove', (e) => {
    const rect = cardEl.getBoundingClientRect();
    const x = (e.clientX - rect.left) / rect.width;
    const y = (e.clientY - rect.top) / rect.height;
    cardEl.classList.add('is-live');
    cardEl.style.setProperty('--mx', (x * 100).toFixed(1) + '%');
    cardEl.style.setProperty('--my', (y * 100).toFixed(1) + '%');
    cardEl.style.setProperty('--ry', ((x - 0.5) * 14).toFixed(2) + 'deg');
    cardEl.style.setProperty('--rx', ((0.5 - y) * 10).toFixed(2) + 'deg');
  });
  cardEl.addEventListener('pointerleave', () => {
    cardEl.classList.remove('is-live');
    cardEl.style.setProperty('--rx', '0deg');
    cardEl.style.setProperty('--ry', '0deg');
  });
});

// 6. Odômetro Dinâmico (#098)
function updateOdometer(valueStr, title) {
  const container = document.getElementById('liveOdometer');
  container.innerHTML = '';
  valueStr.split('').forEach((ch, i) => {
    const col = document.createElement('span');
    col.className = 'u098-col';
    col.style.setProperty('--d', ch);
    col.style.setProperty('--i', i);
    let digits = '';
    for (let d = 0; d <= 9; d++) digits += `<span>${d}</span>`;
    col.innerHTML = digits;
    container.appendChild(col);
  });
  triggerToast(`Métrica atualizada: ${title}`, 'info');
}

// 7. Filtros de Operadores
function filterByElement(element) {
  document.querySelectorAll('#elementFilterBar button').forEach(b => {
    b.classList.toggle('primary', b.getAttribute('data-el') === element);
  });
  document.querySelectorAll('#resonatorGrid .u050').forEach(card => {
    const cardEl = card.getAttribute('data-element');
    card.style.display = (element === 'all' || cardEl === element) ? 'block' : 'none';
  });
}

function filterResonatorCards() {
  const q = document.getElementById('resonatorSearchInput').value.toLowerCase();
  document.querySelectorAll('#resonatorGrid .u050').forEach(card => {
    const name = card.getAttribute('data-name').toLowerCase();
    card.style.display = name.includes(q) ? 'block' : 'none';
  });
}

// 8. Dossiê Sub-abas & Abrir
function openDossier(charId) {
  navigateTo('p-dossier');
  if (charId === 'jiyan') {
    document.getElementById('dossierCharName').textContent = 'Jiyan';
    document.getElementById('dossierCharLore').textContent = '"O vento não vacila diante do rugido do dragão."';
  } else if (charId === 'yinlin') {
    document.getElementById('dossierCharName').textContent = 'Yinlin';
    document.getElementById('dossierCharLore').textContent = '"Fios de marionete conduzem a verdade que as sombras escondem."';
  } else if (charId === 'sanhua') {
    document.getElementById('dossierCharName').textContent = 'Sanhua';
    document.getElementById('dossierCharLore').textContent = '"Gelo e silêncio são as únicas respostas para o caos."';
  } else {
    document.getElementById('dossierCharName').textContent = 'The Shorekeeper';
    document.getElementById('dossierCharLore').textContent = '"As estrelas do mar profundo não se apagam enquanto houver alguém para ler seus registros no fluxo de Tethys."';
  }
}

function switchDossierTab(tabId, btn) {
  document.querySelectorAll('#dt-skills, #dt-lore').forEach(el => el.style.display = 'none');
  const target = document.getElementById(tabId);
  if (target) target.style.display = 'block';
  btn.parentElement.querySelectorAll('button').forEach(b => b.classList.remove('primary'));
  btn.classList.add('primary');
}

// 9. IA Query Box
function fillAiQuery(text) {
  document.getElementById('aiQueryInput').value = text;
}
function submitAiQuery() {
  const q = document.getElementById('aiQueryInput').value;
  if (!q) return;
  triggerToast(`Consulta Tethys IA: "${q}"`, 'info');
  setTimeout(() => {
    triggerToast('Resposta fundamentada em dados do jogo recuperada.', 'ok');
  }, 1200);
}

// 10. Sinergias (#169)
function highlightRelation(index) {
  const desc = document.getElementById('relationDesc');
  const text = [
    'A Shorekeeper amplifica a Taxa Crítica e Dano Crítico de Jiyan durante o Domínio Estelar.',
    'Jiyan consome Concerto para desencadear o dragão Qingloong.',
    'Yinlin coordena ataques de trovão nos golpes carregados de Jiyan.'
  ];
  desc.textContent = text[index] || text[0];
  document.querySelectorAll('.u169-node').forEach((n, i) => n.setAttribute('aria-pressed', i === index));
}

// 11. KANVAS TETHYS (DOT MATRIX INTERATIVO COM SPOTLIGHT)
let kanvasInited = false;
function initKanvas() {
  const container = document.getElementById('kanvasContainer');
  const canvas = document.getElementById('kanvasCanvas');
  if (!container || !canvas) return;

  const ctx = canvas.getContext('2d');
  let width = canvas.width = container.clientWidth;
  let height = canvas.height = container.clientHeight;

  let mouseX = width / 2;
  let mouseY = height / 2;
  let isHovered = true;

  window.addEventListener('resize', () => {
    if (!container.clientWidth) return;
    width = canvas.width = container.clientWidth;
    height = canvas.height = container.clientHeight;
  });

  container.addEventListener('pointermove', (e) => {
    const r = container.getBoundingClientRect();
    mouseX = e.clientX - r.left;
    mouseY = e.clientY - r.top;
    isHovered = true;
    document.getElementById('kanvasCoords').textContent = `X: ${Math.round(mouseX)} | Y: ${Math.round(mouseY)}`;
  });

  container.addEventListener('pointerleave', () => {
    isHovered = false;
  });

  const SPACING = 24;
  const NODES = [
    { x: 0.25, y: 0.35, name: 'The Shorekeeper', el: '#ffd166' },
    { x: 0.70, y: 0.28, name: 'Jiyan', el: '#4fe8b7' },
    { x: 0.40, y: 0.70, name: 'Yinlin', el: '#b7a0ff' },
    { x: 0.78, y: 0.72, name: 'Sanhua', el: '#67e8f9' }
  ];

  function render() {
    ctx.clearRect(0, 0, width, height);

    // 1. Grade Matricial Dot Matrix
    for (let x = SPACING / 2; x < width; x += SPACING) {
      for (let y = SPACING / 2; y < height; y += SPACING) {
        const dx = x - mouseX;
        const dy = y - mouseY;
        const dist = Math.sqrt(dx * dx + dy * dy);

        let alpha = 0.08;
        let radius = 1.2;

        if (isHovered && dist < 180) {
          const glowFactor = 1 - (dist / 180);
          alpha = 0.08 + glowFactor * 0.7;
          radius = 1.2 + glowFactor * 1.5;
          ctx.fillStyle = `rgba(0, 242, 254, ${alpha})`;
        } else {
          ctx.fillStyle = `rgba(183, 164, 255, ${alpha})`;
        }

        ctx.beginPath();
        ctx.arc(x, y, radius, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    // 2. Holofote Radial Suave (Spotlight)
    if (isHovered) {
      const grad = ctx.createRadialGradient(mouseX, mouseY, 10, mouseX, mouseY, 220);
      grad.addColorStop(0, 'rgba(0, 242, 254, 0.12)');
      grad.addColorStop(0.5, 'rgba(183, 164, 255, 0.04)');
      grad.addColorStop(1, 'rgba(5, 5, 8, 0)');
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, width, height);
    }

    // 3. Arestas de Constelação Curvas Bezier
    ctx.beginPath();
    const p0 = { x: NODES[0].x * width, y: NODES[0].y * height };
    const p1 = { x: NODES[1].x * width, y: NODES[1].y * height };
    const p2 = { x: NODES[2].x * width, y: NODES[2].y * height };
    const p3 = { x: NODES[3].x * width, y: NODES[3].y * height };

    ctx.strokeStyle = 'rgba(0, 242, 254, 0.25)';
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(p0.x, p0.y);
    ctx.quadraticCurveTo((p0.x + p1.x)/2, (p0.y + p1.y)/2 - 30, p1.x, p1.y);
    ctx.quadraticCurveTo((p1.x + p2.x)/2 + 20, (p1.y + p2.y)/2, p2.x, p2.y);
    ctx.quadraticCurveTo((p2.x + p3.x)/2, (p2.y + p3.y)/2 + 20, p3.x, p3.y);
    ctx.stroke();

    // 4. Nós dos Resonators
    NODES.forEach(node => {
      const nx = node.x * width;
      const ny = node.y * height;
      
      // Glow do Nó
      ctx.beginPath();
      ctx.arc(nx, ny, 8, 0, Math.PI * 2);
      ctx.fillStyle = node.el;
      ctx.shadowColor = node.el;
      ctx.shadowBlur = 12;
      ctx.fill();
      ctx.shadowBlur = 0;

      // Anel Exterior
      ctx.beginPath();
      ctx.arc(nx, ny, 14, 0, Math.PI * 2);
      ctx.strokeStyle = 'rgba(255,255,255,0.2)';
      ctx.lineWidth = 1;
      ctx.stroke();

      // Rótulo
      ctx.font = '600 11.5px Manrope, sans-serif';
      ctx.fillStyle = '#ffffff';
      ctx.fillText(node.name, nx + 18, ny + 4);
    });

    requestAnimationFrame(render);
  }

  if (!kanvasInited) {
    kanvasInited = true;
    render();
  }
}

// Inicia Kanvas se já estiver na tab ou ao carregar
window.addEventListener('DOMContentLoaded', () => {
  initKanvas();
});
</script>
</body>
</html>
"""

def main():
    content = build_html()
    with open(OUTPUT_PATH, "w", encoding="utf-8") as f:
        f.write(content)
    print(f"Sucesso: prototipo.html gerado em {OUTPUT_PATH} ({len(content)} caracteres)")

if __name__ == "__main__":
    main()
