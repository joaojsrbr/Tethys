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
import glob, gzip, json, os, sqlite3, sys, time, urllib.request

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
            "cost": props.get("cost"),
            "sonatas": [pt(sonatas[s]["name"]) for s in e.get("sonatas", []) if s in sonatas],
        }
    slots = []
    for a in block.get("echoAttributes") or []:
        main_stat = en_text((a.get("attribute") or {}).get("texts"))
        sub = en_text((a.get("attribute2") or {}).get("texts"))
        slots.append({"cost": a.get("cost"), "stat": stat_name(main_stat) if main_stat else None, "fixed": stat_name(sub) if sub else None})
    if not out_sets and not main and not slots:
        return None
    return {"sets": out_sets, "main": main, "slots": slots}


def skills_of(d, rd):
    rs = d.get("roleSkill") or {}
    by_kind = {}
    for s in (rd or {}).get("skills", []):
        by_kind.setdefault(s["kind"], s["name"])
    out = []
    for s in rs.get("addPointSequence") or []:
        t_en = en_text((s.get("skillType") or {}).get("texts"))
        t_pt = SKILL_TYPE.get(t_en)
        out.append({
            "type": t_pt or t_en,
            "pt": t_pt is not None,
            "name": by_kind.get(t_pt),
            "level": s.get("recommendLevel"),
            "next": {4: "›", 0: ""}.get(s.get("linkNextType"), "·"),
        })
    return out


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

out = {
    "generated": int(time.time()),
    "source": "Guias da plataforma oficial da Kuro (o mais curtido de cada Resonator) + biblioteca do TETHYS",
    "untranslated": sorted(untranslated),
    "resonators": entries,
}
dest = os.path.join(ROOT, "prototype", "builds.data.js")
with open(dest, "w", encoding="utf-8") as f:
    f.write("// gerado por tools/extract-builds.py — não editar\nwindow.BUILDS = ")
    json.dump(out, f, ensure_ascii=False, separators=(",", ":"))
    f.write(";\n")
with_build = sum(1 for e in entries if e["guide"] and e["guide"]["builds"])
print(f"{dest}: {len(entries)} Resonators, {fetched} guias, {with_build} com build; sem termo PT: {sorted(untranslated)}")
