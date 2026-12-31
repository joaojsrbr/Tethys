"""Modela a Náia e grava o GLB que o app desenha (`crates/tethys-app/assets/naia/naia.glb`).

    blender --background --factory-startup --python scripts/naia.py -- saida.glb [previa.png]

Tudo sai daqui: não há arquivo .blend. As medidas são em metros, com z para cima e ela virada para -y.
O rosto (olhos, sobrancelha, boca) não está na malha: quem desenha é `src/naia/paint.rs`, a partir do UV
da cabeça (u = x / 0,1; v = altura do queixo ao topo).
"""

import math
import random
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

args = sys.argv[sys.argv.index("--") + 1:]
OUT = args[0]
PREVIEW = args[1] if len(args) > 1 else None
random.seed(7)


def rgb(h):
    return tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))


SKIN = rgb("F6D3BF")
HAIR = rgb("C4622F")
HAIR_IN = rgb("8A3F22")
COAT = rgb("1F4A40")
TRIM = rgb("D8B36A")
CREAM = rgb("EFE6D6")
DARK = rgb("232A33")
LEATHER = rgb("5B3A2A")
BRASS = rgb("D9AE5F")
AMBER = rgb("E08A3C")

# A cabeça é um pouco maior que a de gente: queixo, altura e o quanto ela cresce para os lados.
CHIN = 1.338
H = 0.232
W = 1.075

# Osso: (pai, onde gira).
BONES = {
    "raiz": (None, (0, 0, 0.90)),
    "saia": ("raiz", (0, 0, 1.02)),
    "tronco": ("raiz", (0, 0, 1.04)),
    "pescoco": ("tronco", (0, 0.012, 1.30)),
    "cabeca": ("pescoco", (0, 0.012, 1.358)),
    "franja": ("cabeca", (0, -0.06, CHIN + H)),
    "mechaD": ("cabeca", (-0.092, -0.03, CHIN + H * 0.75)),
    "mechaE": ("cabeca", (0.092, -0.03, CHIN + H * 0.75)),
    "nuca": ("cabeca", (0, 0.06, CHIN + H * 0.6)),
    "bracoD": ("tronco", (-0.135, 0.005, 1.245)),
    "antebracoD": ("bracoD", (-0.212, 0.0, 1.045)),
    "maoD": ("antebracoD", (-0.318, -0.128, 1.128)),
    "astro": ("tronco", (-0.372, -0.165, 1.262)),
    "regua": ("astro", (-0.372, -0.165, 1.262)),
    "bracoE": ("tronco", (0.135, 0.005, 1.245)),
    "antebracoE": ("bracoE", (0.206, 0.03, 1.03)),
}

parts = []


def add(name, mat, verts, faces, color, weight, uv=None):
    """`color` e `weight`: um valor só, ou uma função do índice e do ponto."""
    parts.append((name, mat, [tuple(v) for v in verts], faces, color, weight, uv))


def smooth(a, b, x):
    k = min(max((x - a) / (b - a), 0.0), 1.0)
    return k * k * (3 - 2 * k)


def stops(n, cuts=()):
    return np.array(sorted([*np.linspace(0, 1, n), *(c + d for c in cuts for d in (-0.002, 0.002))]))


def curve(rows, n, cuts=()):
    """Pontos de controle → n amostras, por Catmull-Rom em cada coluna. Cada corte (0 a 1) ganha duas amostras
    coladas, para a cor trocar ali sem borrar."""
    p = np.array(rows, float)
    if len(p) == 2:
        return np.array([p[0] + (p[1] - p[0]) * k for k in np.linspace(0, 1, n)])
    q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    out = []
    for u in stops(n, cuts) * (len(p) - 1):
        i = min(int(u), len(p) - 2)
        t = u - i
        a, b, c, d = q[i], q[i + 1], q[i + 2], q[i + 3]
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    return np.array(out)


def loft(rows, n, sides, power=2.0, arc=None, shape=None, cuts=()):
    """Anéis (z, meia-largura, frente, costas, centro y). `arc(z)` = meia-abertura na frente, em graus."""
    r, at = curve(rows, n, cuts), stops(n, cuts)
    n = len(at)
    verts, faces = [], []
    closed = arc is None
    for k, row in enumerate(r):
        z, w, f, b = row[:4]
        cy = row[4] if len(row) > 4 else 0.0
        w = max(w, 1e-4)
        gap = 0.0 if closed else math.radians(arc(z))
        for s in range(sides):
            # O ângulo 0 é a frente dela (-y), e cresce para a esquerda dela (+x).
            a = 2 * math.pi * s / sides if closed else gap + (2 * math.pi - 2 * gap) * s / (sides - 1)
            sx, cx = math.sin(a), math.cos(a)
            x = w * math.copysign(abs(sx) ** (2 / power), sx)
            d = f if cx > 0 else b
            y = -d * math.copysign(abs(cx) ** (2 / power), cx)
            p = Vector((x, y + cy, z))
            if shape:
                p = shape(p, a, at[k])
            verts.append(p)
    for k in range(n - 1):
        for s in range(sides if closed else sides - 1):
            a, b = k * sides + s, k * sides + (s + 1) % sides
            faces.append((a, b, b + sides, a + sides) if r[-1][0] > r[0][0] else (a, a + sides, b + sides, b))
    return verts, faces


def cap(verts, faces, ring, sides, flip=False):
    """Fecha um anel com um ponto no meio."""
    c = sum((Vector(verts[ring * sides + s]) for s in range(sides)), Vector()) / sides
    verts.append(c)
    m = len(verts) - 1
    for s in range(sides):
        a, b = ring * sides + s, ring * sides + (s + 1) % sides
        faces.append((a, b, m) if flip else (b, a, m))


def sweep(path, size, n, sides, up, lens=2.0):
    """Tubo por `path`; `size` = (meia-largura, meia-espessura) ao longo dele. `up(p, k)` = para onde fica a
    espessura."""
    p = curve(path, n)
    s = curve(size, n)
    verts, faces = [], []
    for k in range(n):
        t = Vector(p[min(k + 1, n - 1)] - p[max(k - 1, 0)]).normalized()
        o = Vector(p[k])
        u = Vector(up(o, k / (n - 1)))
        side = t.cross(u).normalized()
        u = side.cross(t).normalized()
        w, h = max(s[k][0], 2e-4), max(s[k][1], 2e-4)
        for j in range(sides):
            a = 2 * math.pi * j / sides
            c, q = math.cos(a), math.sin(a)
            verts.append(o + side * (w * c) + u * (h * math.copysign(abs(q) ** (2 / lens), q)))
    for k in range(n - 1):
        for j in range(sides):
            a, b = k * sides + j, k * sides + (j + 1) % sides
            faces.append((a, b, b + sides, a + sides))
    cap(verts, faces, 0, sides)
    cap(verts, faces, n - 1, sides, True)
    return verts, faces


def solid(verts, faces, thick):
    """Folha aberta → casca com espessura para dentro."""
    m = bpy.data.meshes.new("s")
    m.from_pydata([tuple(v) for v in verts], [], faces)
    o = bpy.data.objects.new("s", m)
    bpy.context.collection.objects.link(o)
    mod = o.modifiers.new("s", "SOLIDIFY")
    mod.thickness = thick
    mod.offset = -1
    mod.use_even_offset = True
    dg = bpy.context.evaluated_depsgraph_get()
    e = o.evaluated_get(dg).to_mesh()
    v, f = [Vector(x.co) for x in e.vertices], [tuple(x.vertices) for x in e.polygons]
    bpy.data.objects.remove(o)
    return v, f


def ball(c, r, n=12, m=18):
    verts, faces = [], []
    for i in range(1, n):
        a = math.pi * i / n
        for j in range(m):
            b = 2 * math.pi * j / m
            verts.append(Vector(c) + Vector((r[0] * math.sin(a) * math.cos(b), r[1] * math.sin(a) * math.sin(b), r[2] * math.cos(a))))
    for i in range(n - 2):
        for j in range(m):
            a, b = i * m + j, i * m + (j + 1) % m
            faces.append((a, a + m, b + m, b))
    cap(verts, faces, 0, m, True)
    cap(verts, faces, n - 2, m)
    return verts, faces


def ring(c, r, tube, x, y, n=48, m=8, flat=1.0):
    """Aro no plano de `x` e `y`."""
    x, y = Vector(x).normalized(), Vector(y).normalized()
    z = x.cross(y)
    verts, faces = [], []
    for i in range(n):
        a = 2 * math.pi * i / n
        d = x * math.cos(a) + y * math.sin(a)
        for j in range(m):
            b = 2 * math.pi * j / m
            verts.append(Vector(c) + d * (r + tube * math.cos(b)) + z * (tube * flat * math.sin(b)))
    for i in range(n):
        for j in range(m):
            a, b = i * m + j, i * m + (j + 1) % m
            c2, d2 = ((i + 1) % n) * m + j, ((i + 1) % n) * m + (j + 1) % m
            faces.append((a, c2, d2, b))
    return verts, faces


# ---------------------------------------------------------------------------
# Cabeça
# ---------------------------------------------------------------------------

HEAD = [  # altura (0 = queixo, 1 = topo), meia-largura, frente, costas
    (0.000, 0.0060, 0.0780, -0.0600),
    (0.018, 0.0190, 0.0845, -0.0430),
    (0.060, 0.0335, 0.0885, -0.0100),
    (0.120, 0.0478, 0.0890, 0.0280),
    (0.200, 0.0602, 0.0880, 0.0590),
    (0.300, 0.0690, 0.0875, 0.0780),
    (0.400, 0.0765, 0.0880, 0.0900),
    (0.500, 0.0805, 0.0895, 0.0970),
    (0.620, 0.0820, 0.0915, 0.1000),
    (0.740, 0.0785, 0.0890, 0.0970),
    (0.850, 0.0680, 0.0770, 0.0850),
    (0.930, 0.0500, 0.0560, 0.0640),
    (0.980, 0.0270, 0.0300, 0.0360),
    (1.000, 0.0010, 0.0010, 0.0020),
]


def bump(x, z, cx, cz, sx, sz):
    return math.exp(-((x - cx) / sx) ** 2 - ((z - cz) / sz) ** 2)


def face(p, a, k):
    v = (p.z - CHIN) / H
    if p.y < 0:
        x = p.x
        # Nariz curto e empinado, ponte rasa, órbitas de leve e um lábio só insinuado.
        p.y -= 0.0125 * bump(x, v, 0, 0.300, 0.0070, 0.040)
        p.y -= 0.0050 * bump(x, v, 0, 0.375, 0.0075, 0.070)
        for s in (-1, 1):
            p.y += 0.0050 * bump(x, v, s * 0.034, 0.445, 0.021, 0.085)
            p.y -= 0.0022 * bump(x, v, s * 0.047, 0.270, 0.020, 0.080)
        p.y -= 0.0022 * bump(x, v, 0, 0.150, 0.014, 0.022)
        p.y += 0.0016 * bump(x, v, 0, 0.100, 0.018, 0.020)
    return p


rows = [(CHIN + r[0] * H, r[1] * W, r[2] * W, r[3] * W) for r in HEAD]
v, f = loft(rows, 60, 64, 2.15, shape=face)
cap(v, f, 0, 64)
cap(v, f, 59, 64, True)
add("cabeca", "rosto", v, f, SKIN, {"cabeca": 1.0}, uv=lambda p: (p.x / 0.1 / W, 1 - (p.z - CHIN) / H) if p.y < 0 else (9.0, 9.0))

v, f = loft([(1.27, 0.044, 0.040, 0.044, 0.012), (1.31, 0.036, 0.034, 0.037, 0.010), (1.35, 0.034, 0.034, 0.036, 0.004), (1.40, 0.036, 0.036, 0.040, 0.002)], 14, 28)
cap(v, f, 0, 28)
cap(v, f, 13, 28, True)
add("pescoco", "pele", v, f, SKIN, lambda i, p: {"pescoco": 1 - smooth(1.34, 1.38, p.z), "cabeca": smooth(1.34, 1.38, p.z)})

# ---------------------------------------------------------------------------
# Cabelo: curto, na altura do queixo, repartido de lado
# ---------------------------------------------------------------------------

VOLUME = np.array([  # altura, meia-largura, frente, costas
    (1.150, 0.003, 0.003, 0.003),
    (1.140, 0.022, 0.022, 0.026),
    (1.110, 0.041, 0.041, 0.048),
    (1.055, 0.060, 0.061, 0.070),
    (0.960, 0.081, 0.084, 0.093),
    (0.830, 0.097, 0.103, 0.112),
    (0.680, 0.104, 0.1100, 0.120),
    (0.520, 0.109, 0.1125, 0.125),
    (0.360, 0.113, 0.110, 0.125),
    (0.200, 0.114, 0.102, 0.120),
    (0.050, 0.108, 0.092, 0.109),
    (-0.100, 0.092, 0.078, 0.091),
    (-0.200, 0.076, 0.064, 0.074),
]) * (1, W, W, W)


def volume(a, t, out=0.0):
    """Ponto do cabelo no ângulo `a` (0 = frente) e na altura `t`."""
    k = [np.interp(-t, -VOLUME[:, 0], VOLUME[:, c]) for c in (1, 2, 3)]
    d = k[1] if math.cos(a) > 0 else k[2]
    return Vector(((k[0] + out) * math.sin(a), -(d + out) * math.cos(a), CHIN + t * H))


def lock(a0, a1, end, width, thick=0.0085, out=0.0, flip=0.0, start=1.135, bones=None, color=HAIR, n=16, late=1.4):
    """Uma mecha: sai do alto em `a0`, desce até `end` em `a1` e afina. `flip` abre ou fecha a ponta."""
    pts, size = [], []
    for i in range(9):
        k = i / 8
        a = math.radians(a0 + (a1 - a0) * k ** late)
        t = start + (end - start) * k
        lift = out + 0.004 * math.sin(math.pi * k) + flip * max(k - 0.65, 0) ** 2 * 8
        pts.append(volume(a, t, lift))
        w = width * W * (0.36 + 0.64 * smooth(0.0, 0.40, k)) * (1 - max((k - 0.60) / 0.40, 0) ** 1.9)
        size.append((max(w, 0.0004), max(thick * (0.7 + 0.3 * math.sin(math.pi * k)) * (1 - smooth(0.7, 1.0, k)), 0.0004)))
    up = lambda p, k: (p.x, p.y, 0.10 * (1 - k))
    v, f = sweep(pts, size, n, 10, up, 1.7)
    bones = bones or "cabeca"
    piv = CHIN + H * 0.86
    w = lambda i, p: {"cabeca": 1 - smooth(0.0, 0.17, piv - p.z), bones: smooth(0.0, 0.17, piv - p.z)} if bones != "cabeca" else {"cabeca": 1.0}
    tint = 0.94 + 0.10 * random.random()
    add("mecha", "cabelo", v, f, tuple(min(c * tint, 1) for c in color), w)


# O forro: fecha os vãos entre as mechas. Aberto no rosto.
rows = [(CHIN + r[0] * H, r[1] - 0.009, r[2] - 0.009, r[3] - 0.009) for r in VOLUME[1:-1]]
def opening(z):
    t = (z - CHIN) / H
    return 4 + 70 * (1 - smooth(0.60, 0.86, t))
v, f = loft(rows, 30, 48, arc=opening)
v, f = solid(v, f, 0.005)
add("forro", "cabelo", v, f, HAIR_IN, lambda i, p: {"cabeca": 1 - 0.7 * smooth(CHIN + 0.09, CHIN - 0.02, p.z), "nuca": 0.7 * smooth(CHIN + 0.09, CHIN - 0.02, p.z)})
v, f = ball((0, 0.004, CHIN + H * 0.985), (0.062 * W, 0.066 * W, 0.0340), 8, 24)
add("topo", "cabelo", v, f, HAIR_IN, {"cabeca": 1.0})

# De trás para a frente: a camada longa, a de cima, e as laterais que emolduram o rosto.
for i in range(12):
    a = 84 + (276 - 84) * i / 11
    lock(a, a + random.uniform(-4, 4), -0.09 + random.uniform(-0.04, 0.05), 0.0330, flip=random.choice((-0.010, 0.010, 0.016)), bones="nuca")
for i in range(10):
    a = 82 + (278 - 82) * i / 9 + 5
    lock(a, a + random.uniform(-7, 7), 0.12 + random.uniform(-0.05, 0.06), 0.0350, thick=0.0095, out=0.0065, flip=0.008, bones="nuca")
for s, b in ((-1, "mechaD"), (1, "mechaE")):
    lock(s * 60, s * 68, -0.03, 0.0230, out=0.002, flip=-0.022, bones=b)
    lock(s * 74, s * 84, -0.10, 0.0290, out=0.005, flip=-0.010, bones=b)
    lock(s * 50, s * 61, 0.22, 0.0150, out=0.006, flip=-0.012, bones=b)
# A franja, repartida à esquerda dela: varre para a direita, com pontas em alturas diferentes.
for a0, a1, end, w, o in (
    (14, -8, 0.545, 0.0245, 0.003), (4, -25, 0.520, 0.0245, 0.007), (-12, -43, 0.480, 0.0235, 0.004), (-30, -58, 0.400, 0.0210, 0.008),
    (22, 16, 0.565, 0.0205, 0.008), (30, 36, 0.520, 0.0225, 0.004), (42, 54, 0.420, 0.0210, 0.008),
):
    lock(a0, a1, end, w, thick=0.0080, out=o, bones="franja", late=1.2)
# As mechas do alto, que escondem o encontro das outras.
for a, end in ((-68, 0.42), (-98, 0.36), (68, 0.40), (100, 0.34), (138, 0.40), (180, 0.34), (222, 0.40)):
    lock(a, a + 8, end, 0.0310, out=0.0085, start=1.142)
v, f = sweep([(0.004, 0.0, CHIN + H * 1.13), (0.016, -0.012, CHIN + H * 1.21), (0.040, -0.026, CHIN + H * 1.23), (0.058, -0.034, CHIN + H * 1.17)],
             [(0.004, 0.003), (0.0055, 0.0035), (0.0035, 0.0025), (0.0004, 0.0004)], 14, 8, lambda p, k: (0, 0, 1))
add("fio", "cabelo", v, f, HAIR, {"franja": 1.0})


def star(c, out, up, r, thin, depth):
    """A rosa dos ventos do prendedor e do broche."""
    out, up = Vector(out).normalized(), Vector(up).normalized()
    side = up.cross(out).normalized()
    up = out.cross(side).normalized()
    pts = []
    for i in range(16):
        a = math.pi * i / 8
        k = r if i % 4 == 0 else r * 0.56 if i % 4 == 2 else thin
        pts.append(Vector(c) + side * (k * math.sin(a)) + up * (k * math.cos(a)))
    verts = pts + [Vector(c) + out * depth, Vector(c) - out * depth * 0.4]
    faces = [(i, 16, (i + 1) % 16) for i in range(16)] + [((i + 1) % 16, 17, i) for i in range(16)]
    return verts, faces


p = volume(math.radians(46), 0.690, 0.021)
v, f = star(p, (p.x, p.y, 0.012), (0.25, 0, 1), 0.0280, 0.0070, 0.0050)
add("prendedor", "metal", v, f, BRASS, {"franja": 0.5, "cabeca": 0.5})

# ---------------------------------------------------------------------------
# Roupa
# ---------------------------------------------------------------------------


def trunk(i, p):
    k = smooth(0.98, 1.10, p.z)
    return {"raiz": 1 - k, "tronco": k}


BODY = [
    (0.985, 0.104, 0.075, 0.068), (1.03, 0.094, 0.069, 0.060), (1.06, 0.096, 0.072, 0.060), (1.11, 0.110, 0.087, 0.064),
    (1.155, 0.122, 0.101, 0.070), (1.20, 0.129, 0.092, 0.073), (1.245, 0.130, 0.070, 0.070), (1.275, 0.104, 0.055, 0.062), (1.30, 0.062, 0.045, 0.052),
]
v, f = loft(BODY, 34, 56, 2.2)
add("casaco", "pano", v, f, COAT, trunk)


def pleats(p, a, k):
    # As pregas nascem na cintura e abrem até a barra.
    g = 0.020 * k ** 1.3 * math.cos(a * 9)
    c = Vector((p.x, p.y, 0)).normalized()
    return p + c * g


SKIRT = [(1.035, 0.098, 0.074, 0.066), (1.00, 0.106, 0.082, 0.075), (0.93, 0.135, 0.101, 0.103), (0.82, 0.172, 0.127, 0.134), (0.68, 0.205, 0.150, 0.162), (0.52, 0.232, 0.170, 0.186)]
v, f = loft(SKIRT, 24, 84, 2.1, arc=lambda z: 1 + 26 * smooth(0.99, 0.52, z), shape=pleats, cuts=(0.90, 0.94))
v, f = solid(v, f, 0.007)
barra = stops(24, (0.90, 0.94))
hem = lambda i, p, base=len(barra) * 84: TRIM if i < base * 2 and 0.90 < barra[i % base // 84] < 0.94 else COAT
add("abas", "pano", v, f, hem, lambda i, p: {"raiz": 1 - 0.85 * smooth(0.98, 0.70, p.z), "saia": 0.85 * smooth(0.98, 0.70, p.z)})
v, f = loft([(1.03, 0.088, 0.064, 0.056), (0.93, 0.118, 0.084, 0.085), (0.80, 0.140, 0.100, 0.105), (0.60, 0.160, 0.112, 0.122)], 24, 72, shape=lambda p, a, k: p + Vector((p.x, p.y, 0)).normalized() * 0.006 * k * math.cos(a * 18))
add("saia", "pano", v, f, DARK, lambda i, p: {"raiz": 1.0})

# Cinto e fivela.
v, f = loft([(1.018, 0.1025, 0.0795, 0.0705), (1.024, 0.1045, 0.0815, 0.0725), (1.044, 0.1025, 0.0800, 0.0705), (1.050, 0.1000, 0.0775, 0.0680)], 8, 56, 2.2)
add("cinto", "pano", v, f, LEATHER, {"raiz": 0.5, "tronco": 0.5})
v, f = ring((0, -0.0835, 1.034), 0.0165, 0.0035, (1, 0, 0), (0, 0, 1), 28, 8)
add("fivela", "metal", v, f, BRASS, {"raiz": 0.5, "tronco": 0.5})


def front(x, z, out=0.0):
    """Ponto da frente do casaco."""
    b = np.array(BODY)
    w, d = np.interp(z, b[:, 0], b[:, 1]), np.interp(z, b[:, 0], b[:, 2])
    k = max(1 - abs(x / w) ** 2.2, 0) ** (1 / 2.2)
    return Vector((x, -d * k - out, z))


# Os botões, em duas filas, e a beirada do trespasse.
for z in (1.175, 1.130, 1.085):
    for s in (-1, 1):
        x = s * (0.030 + (z - 1.085) * 0.10)
        v, f = ball(front(x, z, 0.001), (0.0068, 0.0042, 0.0068), 8, 14)
        add("botao", "metal", v, f, BRASS, {"tronco": 1.0})
edge = [front(-0.052, 1.215, 0.0015), front(-0.050, 1.17, 0.0015), front(-0.044, 1.12, 0.0015), front(-0.036, 1.06, 0.0015)]
v, f = sweep(edge, [(0.0022, 0.0022)] * 4, 20, 6, lambda p, k: (0, -1, 0))
add("debrum", "pano", v, f, TRIM, {"tronco": 1.0})

# A capa curta: cobre os ombros.
CAPE = [(1.302, 0.060, 0.050, 0.056), (1.285, 0.096, 0.064, 0.070), (1.262, 0.146, 0.082, 0.086), (1.225, 0.182, 0.101, 0.100), (1.175, 0.205, 0.116, 0.112), (1.120, 0.219, 0.127, 0.123)]


def drape(p, a, k):
    c = Vector((p.x, p.y, 0)).normalized()
    p = p + c * (0.0070 * k ** 1.5 * math.cos(a * 11))
    # Mais curta na frente e no braço erguido.
    p.z += 0.030 * k * max(math.cos(a), 0)
    return p


v, f = loft(CAPE, 26, 96, 2.05, arc=lambda z: 5 + 21 * smooth(1.30, 1.12, z), shape=drape, cuts=(0.86, 0.93))
base = len(v)
low = [k for k in stops(26, (0.86, 0.93)) for _ in range(96)]
v2, f2 = solid(v, f, 0.006)
band = lambda i, p: TRIM if 0.86 < (low[i % base] if i < base * 2 else 1) < 0.93 else COAT
def shoulders(i, p):
    k = smooth(0.10, 0.19, abs(p.x)) * smooth(1.29, 1.20, p.z) * 0.55
    return {"tronco": 1 - k, "bracoD" if p.x < 0 else "bracoE": k}
add("capa", "pano", v2, f2, band, shoulders)

# Gola em pé, aberta na frente.
v, f = loft([(1.285, 0.063, 0.052, 0.060, 0.006), (1.305, 0.058, 0.050, 0.055, 0.008), (1.322, 0.062, 0.055, 0.059, 0.010), (1.338, 0.070, 0.062, 0.068, 0.012)], 14, 60, arc=lambda z: 24 + 16 * smooth(1.30, 1.338, z), shape=lambda p, a, k: p + Vector((0, 0, 0.012 * k * -math.cos(a))), cuts=(0.80,))
v, f = solid(v, f, 0.005)
add("gola", "pano", v, f, lambda i, p, at=[k for k in stops(14, (0.80,)) for _ in range(60)]: TRIM if i >= len(at) * 2 or at[i % len(at)] > 0.80 else COAT, {"tronco": 0.7, "pescoco": 0.3})

# O lenço claro e o broche.
for s in (-1, 1):
    path = [(s * 0.006, -0.060, 1.292), (s * 0.018, -0.083, 1.268), (s * 0.022, -0.103, 1.225), (s * 0.026, -0.113, 1.180)]
    v, f = sweep(path, [(0.012, 0.006), (0.021, 0.008), (0.025, 0.006), (0.019, 0.003)], 18, 12, lambda p, k: (0, -1, 0.2))
    add("lenco", "pano", v, f, CREAM, {"tronco": 1.0})
v, f = loft([(1.272, 0.050, 0.053, 0.048, 0.008), (1.292, 0.046, 0.051, 0.044, 0.008), (1.312, 0.041, 0.043, 0.042, 0.008)], 10, 40, shape=lambda p, a, k: p + Vector((p.x, p.y, 0)).normalized() * 0.0018 * math.cos(a * 14))
add("lenco", "pano", v, f, CREAM, {"tronco": 0.7, "pescoco": 0.3})
v, f = star((0, -0.088, 1.272), (0, -1, 0.35), (0, 0, 1), 0.0200, 0.0065, 0.0050)
add("broche", "metal", v, f, BRASS, {"tronco": 1.0})
v, f = ball((0, -0.0915, 1.2735), (0.0062, 0.0050, 0.0062), 8, 14)
add("pedra", "metal", v, f, AMBER, {"tronco": 1.0})

# ---------------------------------------------------------------------------
# Braços e mão
# ---------------------------------------------------------------------------


def arm(side, pts, size, hand):
    up, fore = "braco" + side, "antebraco" + side
    piv = Vector(BONES[fore][1])
    sh = Vector(BONES[up][1])
    axis = (Vector(pts[-1]) - piv).normalized()
    top = (sh - piv).normalized()

    def w(i, p):
        k = smooth(-0.03, 0.03, (p - piv).dot((axis - top).normalized()))
        t = smooth(0.03, -0.05, (p - sh).dot(-top))
        return {"tronco": t * 0.5, up: (1 - t * 0.5) * (1 - k), fore: (1 - t * 0.5) * k}

    v, f = sweep(pts, size, 34, 22, lambda p, k: (0.0, 1.0, 0.25))
    add("manga", "pano", v, f, COAT, w)
    a, b = Vector(pts[-2]), Vector(pts[-1])
    d = (b - a).normalized()
    if hand:
        r = size[-1][0]
        v, f = sweep([b - d * 0.030, b - d * 0.022, b - d * 0.004, b + d * 0.004], [(r + 0.001, r + 0.001), (r + 0.0062, r + 0.0062), (r + 0.0085, r + 0.0085), (r + 0.004, r + 0.004)], 12, 28, lambda p, k: (0.0, 1.0, 0.25))
        add("punho", "pano", v, f, TRIM, {fore: 1.0})
        v, f = sweep([b - d * 0.010, b + d * 0.008], [(r - 0.004, r - 0.004), (r - 0.007, r - 0.007)], 5, 24, lambda p, k: (0.0, 1.0, 0.25))
        add("camisa", "pano", v, f, CREAM, {fore: 1.0})
    return b, d


b, d = arm("D", [(-0.118, 0.006, 1.236), (-0.166, 0.012, 1.165), (-0.204, 0.012, 1.092), (-0.236, -0.016, 1.048), (-0.278, -0.078, 1.082), (-0.312, -0.122, 1.122)],
           [(0.036, 0.036), (0.043, 0.043), (0.041, 0.041), (0.038, 0.038), (0.036, 0.036), (0.034, 0.034)], True)
arm("E", [(0.118, 0.006, 1.236), (0.164, 0.018, 1.165), (0.200, 0.030, 1.060), (0.203, 0.014, 1.000), (0.186, -0.040, 0.945), (0.158, -0.082, 0.905)],
    [(0.036, 0.036), (0.043, 0.043), (0.043, 0.043), (0.042, 0.042), (0.040, 0.040), (0.038, 0.036)], False)
# A aba do bolso, por cima do punho: a mão esquerda fica dentro.
v, f = sweep([(0.094, -0.108, 0.926), (0.138, -0.112, 0.914), (0.182, -0.090, 0.900)], [(0.018, 0.008), (0.020, 0.014), (0.018, 0.010)], 14, 14, lambda p, k: (0.45, -1, 0.1), 3.0)
add("bolso", "pano", v, f, COAT, {"raiz": 1.0})

# A mão direita, com a palma para cima. `d` segue o antebraço; `u` é para onde a palma olha.
d = Vector((-0.80, -0.56, 0.16)).normalized()
u = (Vector((0.10, -0.10, 1.0)) - d * Vector((0.10, -0.10, 1.0)).dot(d)).normalized()
s = d.cross(u).normalized()
o = b + d * 0.004
HAND = {"maoD": 1.0}
v, f = sweep([o, o + d * 0.014 - u * 0.001, o + d * 0.036 - u * 0.003, o + d * 0.058 + u * 0.001], [(0.0150, 0.0125), (0.0175, 0.0120), (0.0235, 0.0110), (0.0215, 0.0085)], 14, 18, lambda p, k: u, 2.3)
add("palma", "pele", v, f, SKIN, HAND)
for k, (off, long, curl) in enumerate(((-0.0165, 0.046, 0.016), (-0.0055, 0.051, 0.013), (0.0055, 0.048, 0.016), (0.0160, 0.039, 0.021))):
    a = o + d * 0.052 + s * off
    sp = s * off * 0.55
    v, f = sweep([a, a + d * long * 0.38 + sp * 0.4 + u * 0.001, a + d * long * 0.74 + sp * 0.8 + u * curl * 0.45, a + d * long + sp + u * curl], [(0.0066, 0.0066), (0.0064, 0.0064), (0.0056, 0.0056), (0.0034, 0.0034)], 14, 10, lambda p, k: u)
    add("dedo", "pele", v, f, SKIN, HAND)
t = -1
a = o + d * 0.014 + s * t * 0.014
v, f = sweep([a, a + d * 0.018 + s * t * 0.014 + u * 0.006, a + d * 0.034 + s * t * 0.020 + u * 0.016, a + d * 0.043 + s * t * 0.019 + u * 0.025], [(0.0082, 0.0080), (0.0074, 0.0072), (0.0062, 0.0060), (0.0036, 0.0034)], 14, 10, lambda p, k: u)
add("polegar", "pele", v, f, SKIN, HAND)

# ---------------------------------------------------------------------------
# O astrolábio, solto sobre a palma
# ---------------------------------------------------------------------------

c = Vector(BONES["astro"][1])
fx, fz = Vector((0.93, -0.30, 0.0)).normalized(), Vector((0.10, 0.12, 1.0)).normalized()
fn = fx.cross(fz)
R = 0.066
v, f = ring(c, R, 0.0050, fx, fz, 64, 10)
add("aro", "metal", v, f, BRASS, {"astro": 1.0})
v, f = ring(c, R * 0.84, 0.0020, fx, fz, 56, 6)
add("aro", "metal", v, f, BRASS, {"astro": 1.0})
v, f = ring(c + fz * R * 0.26, R * 0.56, 0.0026, fx, fz, 44, 6)
add("rede", "metal", v, f, BRASS, {"regua": 1.0})
v, f = ring(c + fz * (R + 0.011), 0.0075, 0.0022, fx, fz, 24, 6)
add("argola", "metal", v, f, BRASS, {"astro": 1.0})
for i in range(24):
    q = 2 * math.pi * i / 24
    e = fx * math.cos(q) + fz * math.sin(q)
    long = 0.011 if i % 6 == 0 else 0.006
    v, f = sweep([c + e * (R - 0.003), c + e * (R - 0.003 - long)], [(0.0011, 0.0011)] * 2, 2, 5, lambda p, k: fn)
    add("grau", "metal", v, f, BRASS, {"astro": 1.0})
v, f = sweep([c - fz * R * 0.80, c - fz * R * 0.45, c, c + fz * R * 0.55, c + fz * R * 0.93], [(0.0006, 0.0010), (0.0042, 0.0016), (0.0062, 0.0020), (0.0038, 0.0016), (0.0004, 0.0008)], 20, 8, lambda p, k: fn)
add("regua", "metal", v, f, AMBER, {"regua": 1.0})
v, f = ball(c, (0.0068, 0.0068, 0.0068), 8, 14)
add("eixo", "metal", v, f, BRASS, {"astro": 1.0})

# ---------------------------------------------------------------------------
# Junta tudo: normais, sombra de contato, ossos e arquivo
# ---------------------------------------------------------------------------

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

arm_data = bpy.data.armatures.new("ossos")
rig = bpy.data.objects.new("naia", arm_data)
scene.collection.objects.link(rig)
bpy.context.view_layer.objects.active = rig
bpy.ops.object.mode_set(mode="EDIT")
for name, (up, at) in BONES.items():
    e = arm_data.edit_bones.new(name)
    e.head = at
    e.tail = Vector(at) + Vector((0, 0, 0.05))
    if up:
        e.parent = arm_data.edit_bones[up]
bpy.ops.object.mode_set(mode="OBJECT")

meshes = {}
objects = []
for name, mat, verts, faces, color, weight, uv in parts:
    m = bpy.data.meshes.new(name)
    m.from_pydata(verts, [], faces)
    m.validate()
    bm = bmesh.new()
    bm.from_mesh(m)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(m)
    bm.free()
    m.polygons.foreach_set("use_smooth", [True] * len(m.polygons))
    if mat not in bpy.data.materials:
        bpy.data.materials.new(mat)
    m.materials.append(bpy.data.materials[mat])
    o = bpy.data.objects.new(name, m)
    scene.collection.objects.link(o)
    objects.append((o, color, weight, uv))

# A sombra de contato: quanto do céu cada ponto vê, de perto.
allv, allf = [], []
for o, *_ in objects:
    if o.name.split(".")[0] in ("aro", "rede", "argola", "grau", "regua", "eixo"):
        continue
    n0 = len(allv)
    allv += [x.co[:] for x in o.data.vertices]
    allf += [tuple(n0 + i for i in p.vertices) for p in o.data.polygons]
tree = BVHTree.FromPolygons(allv, allf)
RAYS = []
for i in range(40):
    z = 1 - (i + 0.5) / 40
    a = i * math.pi * (3 - math.sqrt(5))
    r = math.sqrt(1 - z * z)
    RAYS.append(Vector((r * math.cos(a), r * math.sin(a), z)))


def seen(p, n):
    q = Vector((0, 0, 1)).rotation_difference(n)
    lost = 0.0
    for r in RAYS:
        hit = tree.ray_cast(p + n * 0.0025, q @ r, 0.07)
        if hit[0] is not None:
            lost += r.z * (1 - hit[3] / 0.07)
    return max(1 - 1.5 * lost / sum(r.z for r in RAYS), 0.0)


total = 0
for o, color, weight, uv in objects:
    m = o.data
    name = o.name.split(".")[0]
    at = m.color_attributes.new("Col", "BYTE_COLOR", "POINT")
    m.color_attributes.active_color = at
    if uv:
        lay = m.uv_layers.new(name="UV")
        for l in m.loops:
            lay.data[l.index].uv = uv(m.vertices[l.vertex_index].co)
    for x in m.vertices:
        c = color(x.index, x.co) if callable(color) else color
        light = seen(x.co, x.normal)
        if name == "pescoco":
            # O queixo faz sombra no pescoço.
            light *= 1 - smooth(CHIN - 0.034, CHIN - 0.026, x.co.z)
        at.data[x.index].color_srgb = (*c, light)
        w = weight(x.index, x.co) if callable(weight) else weight
        for b, k in w.items():
            if k > 0.002:
                g = o.vertex_groups.get(b) or o.vertex_groups.new(name=b)
                g.add([x.index], k, "REPLACE")
    total += len(m.vertices)
    o.parent = rig
    o.modifiers.new("a", "ARMATURE").object = rig

# Uma malha por material: é uma chamada de desenho para cada.
bpy.ops.object.select_all(action="DESELECT")
groups = [(mat.name, [o for o, *_ in objects if o.data.materials[0] == mat]) for mat in bpy.data.materials]
for mat, group in groups:
    bpy.ops.object.select_all(action="DESELECT")
    for o in group:
        o.select_set(True)
    bpy.context.view_layer.objects.active = group[0]
    if len(group) > 1:
        bpy.ops.object.join()
    group[0].name = mat
print("PONTOS", total)

bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_yup=True, export_animations=False, export_morph=False, export_vertex_color="ACTIVE", export_all_vertex_colors=False, export_materials="EXPORT", export_skins=True, export_def_bones=False)

if PREVIEW:
    cam = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    scene.render.engine = "BLENDER_WORKBENCH"
    sh = scene.display.shading
    sh.color_type = "VERTEX"
    sh.light = "STUDIO"
    sh.show_cavity = True
    sh.show_object_outline = True
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x, scene.render.resolution_y = 640, 900
    for tag, ang, z, size in (("frente", 0, 1.10, 1.12), ("lado", 40, 1.10, 1.12), ("rosto", 0, 1.45, 0.42), ("perfil", 90, 1.45, 0.42), ("costas", 180, 1.45, 0.42)):
        a = math.radians(ang)
        cam.location = (math.sin(a) * 4, -math.cos(a) * 4, z)
        cam.rotation_euler = (math.pi / 2, 0, a)
        cam.data.ortho_scale = size
        scene.render.filepath = PREVIEW.replace(".png", f"-{tag}.png")
        bpy.ops.render.render(write_still=True)
