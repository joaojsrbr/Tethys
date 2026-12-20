"""Gera prototype/builds.data.js para o template da tela Builds, só com dado real.

Uso: python prototype/tools/extract-builds.py

- Biblioteca: data/app/tethys.db (só leitura): Resonators, elementos, armas, ecos, sonatas, fichas.
- Builds: o guia mais curtido de cada Resonator na plataforma oficial da Kuro
  (guide-server.aki-game.net, /introduction/info, com x-language: en). Cache em
  target/scratch/builds-cache, para não baixar de novo.
- Nomes em português: atributos pelo vocabulário oficial da Encore (os mesmos termos dos ecos);
  tipos de habilidade pareados EN↔PT pela Encore (mesmo SkillId nas duas línguas); o resto vem
  da biblioteca. O que não tem termo em português na fonte fica marcado (`pt: false`).
"""
import collections, glob, gzip, json, os, re, sqlite3, sys, time, urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
APP = os.path.join(ROOT, "data", "app")
CACHE = os.path.join(ROOT, "target", "scratch", "builds-cache")
GUIDES = "https://guide-server.aki-game.net"
ENCORE = "https://api-v2.encore.moe"
os.makedirs(CACHE, exist_ok=True)
sys.stdout.reconfigure(encoding="utf-8")


def get(url, cache_name, headers=None):
    """GET com cache em disco (gzip). Devolve o JSON."""
    path = os.path.join(CACHE, cache_name)
    if os.path.exists(path):
        return json.load(gzip.open(path))
    req = urllib.request.Request(url, headers={"User-Agent": "tethys-prototype", **(headers or {})})
    body = urllib.request.urlopen(req, timeout=30).read()
    open(path, "wb").write(gzip.compress(body))
    time.sleep(0.4)
    return json.loads(body)


db = sqlite3.connect(f"file:{os.path.join(APP, 'tethys.db')}?mode=ro", uri=True)


def table(name):
    return {r[0]: json.loads(r[1]) for r in db.execute(f"select id, data from {name}")}


elements = table("element")
weapons = table("weapon")
echoes = table("echo")
sonatas = table("sonata")
details = {r[0]: json.loads(r[1]) for r in db.execute("select id, data from resonator_detail")}
echo_details = {r[0]: json.loads(r[1]) for r in db.execute("select id, data from echo_detail")}
resonators = [json.loads(r[0]) for r in db.execute("select data from resonator order by ord")]
asset_url = dict(db.execute("select path, url from asset"))


def url(path):
    if not path:
        return None
    return asset_url.get(path) or f"{ENCORE}/resource/Data/{path.split('assets/encore/', 1)[-1]}"


def pt(name):
    return (name or {}).get("pt") or (name or {}).get("en")


# --- Atributos: vocabulário oficial em PT (termos que aparecem no texto PT da Encore). -----------
STATS = {
    "Crit. Rate": "Taxa de crít.",
    "Crit. DMG": "Dano crít.",
    "Energy Regen": "Regen. de Energia",
    "Healing Bonus": "Bônus de cura",
    "HP": "HP",
    "HP%": "HP%",
    "ATK": "ATQ",
    "ATK%": "ATQ%",
    "DEF": "DEF",
    "DEF%": "DEF%",
    "Resonance Skill DMG Bonus": "Bônus de Dano de Habilidade de Ressonância",
    "Resonance Liberation DMG Bonus": "Bônus de Dano de Liberação de Ressonância",
    "Basic Attack DMG Bonus": "Bônus de Dano de ATQ Básico",
    "Heavy Attack DMG Bonus": "Bônus de Dano de ATQ Pesado",
}
ELEMENT_EN = {e["name"]["en"]: e for e in elements.values()}
untranslated = set()


def stat_name(en):
    if en in STATS:
        return {"name": STATS[en], "pt": True}
    if en and en.endswith(" DMG Bonus") and en[: -len(" DMG Bonus")] in ELEMENT_EN:
        e = ELEMENT_EN[en[: -len(" DMG Bonus")]]
        return {"name": f"Bônus de Dano {e['name']['pt']}", "pt": True, "element": e["key"]}
    untranslated.add(en)
    return {"name": en, "pt": False}


def en_text(texts, key="name"):
    return next((t.get(key) for t in texts or [] if t.get("language") == "en"), None)


# --- Tipos de habilidade: EN↔PT pela Encore (mesmo SkillId). ------------------------------------
en_1205 = get(f"{ENCORE}/api/en/character/1205", "encore_en_1205.json.gz")
pt_1205 = json.load(gzip.open(os.path.join(APP, "raw", "encore", "character", "1205.pt.json.gz")))
pt_by_id = {s["SkillId"]: s["SkillType"] for s in pt_1205["Skills"]}
SKILL_TYPE = {s["SkillType"]: pt_by_id[s["SkillId"]] for s in en_1205["Skills"] if s["SkillId"] in pt_by_id}


# --- Ecos: custo, classe e região. --------------------------------------------------------------
# Custo pela classe do eco: nos 254 ecos que trazem `MainProp.RandGroupId` (501 = custo 4,
# 502 = 3, 503 = 1), classe e custo batem sempre; os outros 65 não trazem o campo.
COST_OF_CLASS = {0: 1, 1: 3, 2: 4, 3: 4}
CLASS_PT = {0: "Comum", 1: "Elite", 2: "Soberano", 3: "Calamidade"}  # "Classe …" do Handbook PT


_raw = {}


def raw_echo(eid):
    if eid not in _raw:
        path = os.path.join(APP, "raw", "encore", "echo", f"{eid}.pt.json.gz")
        _raw[eid] = json.load(gzip.open(path)) if os.path.exists(path) else {}
    return _raw[eid]


def place_of(eid):
    """Região do Handbook PT; só 47 dos 319 ecos trazem — o resto fica sem região."""
    return ((raw_echo(eid).get("Handbook") or {}).get("Place") or "").strip() or None


# Ecos que dá para equipar numa build 5★: PhantomType 1 (o eco normal; o 2 são cópias de evento
# e de modo especial, com o mesmo nome) e QualityId 5 (pode sair dourado). 319 → ~227, sem nomes
# repetidos.
PLAYABLE = {eid for eid in echoes if raw_echo(eid).get("PhantomType") == 1 and raw_echo(eid).get("QualityId") == 5}

stats_by_cost = {}  # custo → {nome: [atributo, quantas vezes os guias usam]}
fixed_by_cost = {}  # custo → atributo fixo que os guias trazem
by_sonata_cost = {}
for eid, e in ((k, v) for k, v in echoes.items() if k in PLAYABLE):
    for sid in e.get("sonatas", []):
        by_sonata_cost.setdefault((sid, COST_OF_CLASS.get(e["class"])), []).append(eid)
used_echoes, used_sonatas = set(), set()


def candidates(sid, cost, main_id=None):
    """Ecos dessa sonata com esse custo; o eco principal do guia primeiro, depois classe e nome.
    Nomes repetidos (variantes) entram uma vez só."""
    ids = sorted(by_sonata_cost.get((sid, cost), []), key=lambda i: (i != main_id, -echoes[i]["class"], pt(echoes[i]["name"])))
    seen, out = set(), []
    for i in ids:
        n = pt(echoes[i]["name"])
        if n not in seen:
            seen.add(n)
            out.append(i)
    used_echoes.update(out)
    return out


def assign(sets, main, slots):
    """Distribui os sets pelos encaixes. O guia diz quantas peças de cada set e qual o eco
    principal, mas não diz qual eco vai em qual encaixe: o eco principal fica no encaixe do seu
    custo e conta para o set dele; os outros encaixes recebem o set que ainda falta, desde que
    exista eco daquele set naquele custo. É um arranjo válido, não o do autor do guia."""
    need = {s["id"]: s["pieces"] for s in sets}
    order = [s["id"] for s in sets]
    out = [{"set": None, "cands": [], "main": False} for _ in slots]
    mi = None
    if main:
        mi = next((i for i, s in enumerate(slots) if s["cost"] == main["cost"]), None)
    if mi is not None:
        e = echoes[main["id"]]
        own = [sid for sid in e.get("sonatas", []) if sid in need]
        sid = own[0] if own else (e.get("sonatas") or [None])[0]
        if own:
            need[sid] -= 1
        out[mi] = {"set": sid, "cands": candidates(sid, slots[mi]["cost"], main["id"]) if sid else [main["id"]], "main": True, "off": not own}
        used_echoes.add(main["id"])
        if sid:
            used_sonatas.add(sid)
    for i, s in enumerate(slots):
        if i == mi:
            continue
        opts = [sid for sid in order if need[sid] > 0 and by_sonata_cost.get((sid, s["cost"]))]
        if not opts:
            continue
        sid = max(opts, key=lambda x: (need[x], -order.index(x)))
        need[sid] -= 1
        out[i] = {"set": sid, "cands": candidates(sid, s["cost"]), "main": False}
    short = {str(k): v for k, v in need.items() if v > 0}
    return out, short


def amount(s):
    """'65.0%' → '65%'; '7.5%' → '7,5%'."""
    s = (s or "").strip()
    if s.endswith(".0%"):
        s = s[:-3] + "%"
    return s.replace(".", ",")


def build_of(block):
    """Um bloco de eco do guia (main / spare) → sets, eco principal e atributo por custo."""
    if not block:
        return None
    sets = {}
    for s in block.get("echoSetEffects") or []:
        gid = int(s.get("echoSetGroupGameBusinessId") or 0)
        sets[gid] = max(sets.get(gid, 0), s.get("echoSet") or 0)
    out_sets = []
    for gid, pieces in sets.items():
        so = sonatas.get(gid)
        if not so:
            continue
        used_sonatas.add(gid)
        out_sets.append({
            "id": gid,
            "name": pt(so["name"]),
            "icon": url(so.get("icon")),
            "pieces": pieces,
            "effects": [e for e in so.get("effects", []) if e["pieces"] <= pieces],
        })
    props = block.get("echoProps") or {}
    mt = int(props.get("monsterTypeGameBusinessId") or 0)
    main = None
    if mt in echoes:
        e, det = echoes[mt], echo_details.get(mt, {})
        main = {
            "id": mt,
            "name": pt(e["name"]),
            "icon": url(e.get("icon")),
            "art": url(det.get("art")),
            "skill": det.get("skill_short") or det.get("skill"),
            "cost": props.get("cost") or COST_OF_CLASS.get(e["class"]),
            "class": CLASS_PT.get(e["class"]),
            "sonatas": [pt(sonatas[s]["name"]) for s in e.get("sonatas", []) if s in sonatas],
        }
    slots = []
    for a in block.get("echoAttributes") or []:
        main_stat = en_text((a.get("attribute") or {}).get("texts"))
        sub = en_text((a.get("attribute2") or {}).get("texts"))
        slots.append({"cost": a.get("cost"), "stat": stat_name(main_stat) if main_stat else None, "fixed": stat_name(sub) if sub else None})
        if main_stat and a.get("cost") in (1, 3, 4):
            st = stat_name(main_stat)
            stats_by_cost.setdefault(a["cost"], {}).setdefault(st["name"], [st, 0])[1] += 1
            if sub:
                fixed_by_cost.setdefault(a["cost"], collections.Counter())[json.dumps(stat_name(sub), ensure_ascii=False)] += 1
    if not out_sets and not main and not slots:
        return None
    placed, short = assign(out_sets, main, slots)
    for s, p in zip(slots, placed):
        s.update(p)
    return {"sets": out_sets, "main": main, "slots": slots, "short": short}


def skills_of(d, rd):
    rs = d.get("roleSkill") or {}
    by_kind = {}
    for s in (rd or {}).get("skills", []):
        by_kind.setdefault(s["kind"], s)
    out = []
    for s in rs.get("addPointSequence") or []:
        t_en = en_text((s.get("skillType") or {}).get("texts"))
        t_pt = SKILL_TYPE.get(t_en)
        out.append({
            "type": t_pt or t_en,
            "pt": t_pt is not None,
            "name": (by_kind.get(t_pt) or {}).get("name"),
            "icon": url((by_kind.get(t_pt) or {}).get("icon")),
            "level": s.get("recommendLevel"),
            "next": {4: "›", 0: ""}.get(s.get("linkNextType"), "·"),
        })
    return out


weapon_details = {r[0]: json.loads(r[1]) for r in db.execute("select id, data from weapon_detail")}


def clean_rich(t):
    """Texto da passiva: '{Cus:Sap,S=acúmulo P=acúmulos ...}' vira o plural; '**' fica (negrito)."""
    return re.sub(r"\{Cus:[^}]*?P=(\S+)[^}]*\}", r"\1", t or "").strip() or None


def weapon_entry(w):
    det = weapon_details.get(w["id"]) or {}
    stats = []
    for s in det.get("stats", []):
        last = (s.get("levels") or [{}])[-1]
        value = last.get("display") or (f"{last['value']:g}" if last.get("value") is not None else None)
        stats.append({"name": s.get("name"), "value": value, "level": last.get("level")})
    return {
        "id": w["id"],
        "name": pt(w["name"]),
        "rarity": w.get("rarity"),
        "type": w.get("weapon_type_id"),
        "icon": url(w.get("icon")),
        "art": url(det.get("art")),
        "stats": stats,
        "passive_name": det.get("passive_name"),
        "passive": clean_rich(det.get("passive")),
    }


entries = []
fetched = 0
for r in resonators:
    el = elements.get(r.get("element_id"), {})
    rd = details.get(r["id"])
    entry = {
        "id": r["id"],
        "name": pt(r["name"]),
        "rarity": r.get("rarity"),
        "element": {"key": el.get("key"), "name": pt(el.get("name")), "icon": url(el.get("icon"))},
        "portrait": url(r.get("icon")),
        "card": url(((rd or {}).get("art") or {}).get("card")),
        "banner": url(((rd or {}).get("art") or {}).get("banner")),
        "weapon_type": r.get("weapon_type_id"),
        "guide": None,
    }
    lst = os.path.join(APP, "raw", "kuro_guides", f"{r['id']}.json.gz")
    guides = (json.load(gzip.open(lst)).get("data") or []) if os.path.exists(lst) else []
    if guides:
        best = max(guides, key=lambda g: g.get("likeCount") or 0)
        try:
            info = get(f"{GUIDES}/introduction/info?id={best['id']}", f"info_{best['id']}.json.gz", {"x-language": "en"})
        except Exception as e:  # noqa: BLE001 — protótipo: segue sem a build desse Resonator
            print(f"{r['id']}: falhou ({e})")
            info = {}
        fetched += 1
        d = info.get("data") or {}
        base = next((t for t in d.get("baseTexts") or [] if t.get("language") == "en"), {})
        echo = d.get("echo") or {}
        builds = [b for b in [build_of(echo.get("main")), build_of(echo.get("spare"))] if b]
        if len(builds) == 2 and json.dumps(builds[0], sort_keys=True) == json.dumps(builds[1], sort_keys=True):
            builds = builds[:1]
        wps = []
        for w in (d.get("weapon") or {}).get("items") or []:
            wp = weapons.get(int(w.get("gbId") or 0))
            if wp:
                wps.append({"id": wp["id"], "name": pt(wp["name"]), "rarity": wp.get("rarity"), "icon": url(wp.get("icon"))})
        targets = []
        for a in (d.get("roleAttribute") or {}).get("items") or []:
            targets.append({**stat_name(en_text(a.get("texts"))), "amount": amount(a.get("recommendAmount"))})
        entry["guide"] = {
            "id": best["id"],
            "author": base.get("introductionSource") or None,
            "likes": best.get("likeCount") or 0,
            "count": len(guides),
            "modified": best.get("modifiedAt"),
            "builds": builds,
            "weapons": wps,
            "targets": targets,
            "skills": skills_of(d, rd),
        }
    entries.append(entry)

# --- Sistema de ecos do jogo: tabelas do cliente (dump público Arikatsu/WutheringWaves_Data). ---
# Atributo principal por custo (eco 5★: grupos 501/502/503), atributo fixo do custo, crescimento
# por nível, pool de sub-atributos, níveis que liberam sub-atributo e o custo total da formação.
# As faixas de sorteio dos sub-atributos NÃO estão no cliente: o valor fica para quem edita.
WW = "https://raw.githubusercontent.com/Arikatsu/WutheringWaves_Data/master/BinData"


def ww(path):
    return get(f"{WW}/{path}.json", "ww_" + path.replace("/", "_") + ".json.gz")


ww_main = ww("phantom/phantommainproperty")
ww_items = {p["Id"]: p for p in ww("phantom/phantommainpropitem")}
ww_sub = ww("phantom/phantomsubproperty")
ww_growth = {g["Level"]: g["Value"] for g in ww("phantom/phantomgrowth") if g["GrowthId"] == 1}
ww_quality = {q["Quality"]: q for q in ww("phantom/phantomquality")}
ww_param = {p["KeyName"]: p.get("Value") for p in ww("common_param/commonparam")}
ww_props = {p["Id"]: p for p in ww("property/propertyindex")}
# Nome EN de cada propriedade: o textmap EN segue a ordem da propertyindex (Name e Dec de cada
# linha, nessa ordem); conferido linha a linha (14 = Habilidade, 17 = Básico, 18 = Pesado,
# 19 = Liberação, 22..27 = elementos 1..6 da biblioteca).
PROP_EN = {
    8: "Crit. Rate", 9: "Crit. DMG", 11: "Energy Regen", 35: "Healing Bonus",
    14: "Resonance Skill DMG Bonus", 17: "Basic Attack DMG Bonus", 18: "Heavy Attack DMG Bonus",
    19: "Resonance Liberation DMG Bonus",
}
GREEN = {10002: "HP", 10007: "ATK", 10010: "DEF"}  # atributo "verde": AddType 2 = %, 1 = valor fixo


def ww_stat(prop, add_type):
    if prop in GREEN:
        pct = add_type == 2
        en = GREEN[prop] + ("%" if pct else "")
    elif 22 <= prop <= 27:
        pct, en = True, f"{elements[prop - 21]['name']['en']} DMG Bonus"
    else:
        pct, en = bool(ww_props[prop]["IsPercent"]), PROP_EN[prop]
    s = stat_name(en)
    return {"key": f"{prop}{'%' if pct else ''}", "name": s["name"], "pct": pct, **({"element": s["element"]} if "element" in s else {})}


def ww_value(item):
    """Valor no nível 0, na unidade da tela: % (base 10000 → /100) ou valor fixo inteiro."""
    v = item["StandardProperty"]
    return v / 100 if ww_stat(item["PropId"], item["AddType"])["pct"] else v


COST_GROUP = {4: 501, 3: 502, 1: 503}
echo_main, echo_fixed = {}, {}
for cost, group in COST_GROUP.items():
    for m in (m for m in ww_main if m["RandGroupId"] == group):
        a, b = (ww_items[x] for x in m["PropGroup"])
        echo_main.setdefault(str(cost), []).append({**ww_stat(a["PropId"], a["AddType"]), "base": ww_value(a)})
        echo_fixed[str(cost)] = {**ww_stat(b["PropId"], b["AddType"]), "base": ww_value(b)}
seen_sub = set()
echo_subs = []
for s in ww_sub:
    st = ww_stat(s["PropId"], s["AddType"])
    if st["key"] not in seen_sub:
        seen_sub.add(st["key"])
        echo_subs.append(st)
# Valores possíveis de cada sub-atributo (o sorteio é de uma lista fixa; o cliente não traz a
# lista). Fonte: tabela da comunidade em wuwa.uk/articles/echo-substat-math, conferida com
# wutheringwaves.party (mínimos, máximos e degraus fixos) e a wiki da comunidade (12/2026).
DMG_ROLLS = [6.4, 7.1, 7.9, 8.6, 9.4, 10.1, 10.9, 11.6]
SUB_ROLLS = {
    "8%": [6.3, 6.9, 7.5, 8.1, 8.7, 9.3, 9.9, 10.5],
    "9%": [12.6, 13.8, 15.0, 16.2, 17.4, 18.6, 19.8, 21.0],
    "10007%": DMG_ROLLS, "10002%": DMG_ROLLS,
    "10010%": [8.1, 9.0, 10.0, 10.9, 11.8, 12.8, 13.8, 14.7],
    "11%": [6.8, 7.6, 8.4, 9.2, 10.0, 10.8, 11.6, 12.4],
    "14%": DMG_ROLLS, "17%": DMG_ROLLS, "18%": DMG_ROLLS, "19%": DMG_ROLLS,
    "10007": [30, 40, 50, 60],
    "10010": [40, 50, 60, 70],
    "10002": [320, 360, 390, 430, 470, 510, 540, 580],
}
for st in echo_subs:
    st["rolls"] = SUB_ROLLS[st["key"]]
gold = ww_quality[5]
echo_system = {
    "total_cost": ww_param["PhantomTotalCost"],
    "max_level": gold["LevelLimit"],
    "sub_unlock": gold["SlotUnlockLevel"],
    "growth": [ww_growth[l] / 10000 for l in range(gold["LevelLimit"] + 1)],
    "main": echo_main,
    "fixed": echo_fixed,
    "subs": echo_subs,
    "rolls_source": "wuwa.uk, conferida com wutheringwaves.party",
}

out = {
    "generated": int(time.time()),
    "source": "Guias da plataforma oficial da Kuro (o mais curtido de cada Resonator) + biblioteca do TETHYS",
    "untranslated": sorted(untranslated),
    "resonators": entries,
    # Catálogo para editar a build: todos os ecos, sonatas e armas da biblioteca.
    "echoes": {
        str(i): {
            "name": pt(echoes[i]["name"]),
            "icon": url(echoes[i].get("icon")),
            "cost": COST_OF_CLASS.get(echoes[i]["class"]),
            "class": CLASS_PT.get(echoes[i]["class"]),
            "place": place_of(i),
            "sonatas": [s for s in echoes[i].get("sonatas", []) if s in sonatas],
            "skill": (echo_details.get(i) or {}).get("skill_short"),
        }
        for i in sorted(echoes) if i in PLAYABLE or i in used_echoes
    },
    "sonatas": {
        str(i): {"name": pt(sonatas[i]["name"]), "icon": url(sonatas[i].get("icon")), "effects": sonatas[i].get("effects", [])}
        for i in sorted(sonatas)
    },
    "weapons": [weapon_entry(w) for w in sorted(weapons.values(), key=lambda w: (-(w.get("rarity") or 0), w.get("source_order") or 0))],
    # Atributo principal por custo: os que os guias usam, do mais usado ao menos. Não é a lista
    # completa do jogo (a fonte não traz uma confiável); é o que dá para escolher sem inventar.
    "main_stats": {str(c): [v[0] for v in sorted(d.values(), key=lambda v: -v[1])] for c, d in sorted(stats_by_cost.items())},
    "fixed_stats": {str(c): json.loads(cnt.most_common(1)[0][0]) for c, cnt in fixed_by_cost.items()},
    "echo_system": echo_system,
}
dest = os.path.join(ROOT, "prototype", "builds.data.js")
with open(dest, "w", encoding="utf-8") as f:
    f.write("// gerado por tools/extract-builds.py — não editar\nwindow.BUILDS = ")
    json.dump(out, f, ensure_ascii=False, separators=(",", ":"))
    f.write(";\n")
with_build = sum(1 for e in entries if e["guide"] and e["guide"]["builds"])
print(f"{dest}: {len(entries)} Resonators, {fetched} guias, {with_build} com build; sem termo PT: {sorted(untranslated)}")
