"""Generate original survival art: item icons, 4-stage crop sprites, storage
sprites, garden bed icon, per-realm shared-palette textures, and update the
related manifests. Run from the repository root:
    python scripts/generate_survival_art.py
"""

from __future__ import annotations

import hashlib
import math
import re
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VOXEL = ROOT / "assets" / "voxygen" / "voxel"
DATA_PATH = ROOT / "assets" / "common" / "survival" / "crops_food.ron"
ITEM_MANIFEST = ROOT / "assets" / "voxygen" / "item_image_manifest.ron"
SPRITE_MANIFEST = ROOT / "assets" / "voxygen" / "voxel" / "sprite_manifest.ron"
REALM_TEX = ROOT / "assets" / "voxygen" / "texture" / "realms"

FAMILIES = ["grain", "leafy", "root", "legume", "berry", "gourd", "spice"]
DISH_FAMILIES = ["soup_stew", "porridge", "bread", "pastry", "platter", "cure", "drink"]

REALMS = {
    "hearthwake_reach": {
        "base": (198, 146, 74), "light": (234, 198, 128), "dark": (110, 76, 40),
        "leaf": (82, 134, 62), "leaf2": (126, 174, 82), "accent": (54, 144, 142),
        "soil": (102, 70, 42), "wood": (132, 90, 54), "metal": (176, 182, 186),
        "cloth": (158, 132, 92), "liquid": (74, 158, 150),
    },
    "cinderfall_marches": {
        "base": (164, 68, 48), "light": (222, 116, 74), "dark": (84, 38, 34),
        "leaf": (108, 116, 62), "leaf2": (154, 146, 74), "accent": (238, 132, 44),
        "soil": (84, 52, 44), "wood": (104, 66, 50), "metal": (146, 140, 138),
        "cloth": (142, 104, 78), "liquid": (218, 116, 44),
    },
    "drowned_meridian": {
        "base": (62, 126, 162), "light": (144, 196, 218), "dark": (36, 72, 110),
        "leaf": (54, 142, 128), "leaf2": (104, 186, 164), "accent": (96, 96, 178),
        "soil": (56, 66, 84), "wood": (82, 92, 104), "metal": (164, 188, 202),
        "cloth": (118, 138, 156), "liquid": (58, 154, 188),
    },
    "stormfall_crags": {
        "base": (112, 122, 154), "light": (180, 192, 222), "dark": (62, 68, 98),
        "leaf": (92, 126, 112), "leaf2": (146, 170, 146), "accent": (232, 214, 92),
        "soil": (72, 70, 84), "wood": (94, 84, 92), "metal": (172, 178, 198),
        "cloth": (132, 128, 152), "liquid": (122, 152, 214),
    },
    "frostmere_expanse": {
        "base": (168, 196, 214), "light": (232, 244, 250), "dark": (96, 122, 148),
        "leaf": (108, 154, 150), "leaf2": (170, 206, 202), "accent": (92, 122, 202),
        "soil": (94, 104, 124), "wood": (118, 114, 124), "metal": (202, 216, 228),
        "cloth": (166, 178, 194), "liquid": (128, 190, 222),
    },
    "emberwaste_caldera": {
        "base": (96, 84, 88), "light": (162, 140, 132), "dark": (48, 42, 46),
        "leaf": (122, 104, 62), "leaf2": (176, 148, 84), "accent": (232, 96, 38),
        "soil": (68, 52, 48), "wood": (86, 66, 58), "metal": (154, 150, 152),
        "cloth": (128, 104, 96), "liquid": (226, 108, 42),
    },
}

REALM_ORES = {
    "hearthwake_reach": ["copper", "tin", "coal"],
    "cinderfall_marches": ["iron", "coal", "bloodstone"],
    "drowned_meridian": ["cobalt", "silver", "tin"],
    "stormfall_crags": ["gold", "iron", "velorite"],
    "frostmere_expanse": ["silver", "iron", "velorite"],
    "emberwaste_caldera": ["bloodstone", "gold", "coal"],
}
REALM_BLOCKS = {
    "hearthwake_reach": ["earth", "wood", "stone"],
    "cinderfall_marches": ["earth", "stone", "wood"],
    "drowned_meridian": ["stone", "wood", "earth"],
    "stormfall_crags": ["stone", "earth", "wood"],
    "frostmere_expanse": ["stone", "ice", "wood"],
    "emberwaste_caldera": ["earth", "stone", "wood"],
}

REALM_RE = re.compile(
    r'\n        \(\n            id: "([^"]+)",\n            name: "([^"]+)",\n'
    r'            theme: "([^"]+)",\n            hazard: "([^"]+)",'
)
ENTRY_RE = re.compile(
    r'\(\n\s+id: "([^"]+)",\n\s+name: "([^"]+)",.*?\n\s+\),', re.S
)


def clamp(v):
    return max(0, min(255, int(v)))


def vary(rgb, seed_text, amount=18):
    h = hashlib.md5(seed_text.encode()).digest()
    return tuple(clamp(c + (h[i] - 128) * amount // 128) for i, c in enumerate(rgb))


def mix(a, b, t):
    return tuple(clamp(a[i] + (b[i] - a[i]) * t) for i in range(3))


class Vox:
    def __init__(self, sx, sy, sz):
        self.size = (sx, sy, sz)
        self.voxels: dict[tuple[int, int, int], tuple[int, int, int]] = {}

    def put(self, x, y, z, rgb):
        sx, sy, sz = self.size
        if 0 <= x < sx and 0 <= y < sy and 0 <= z < sz:
            self.voxels[(x, y, z)] = tuple(clamp(c) for c in rgb)

    def box(self, x0, x1, y0, y1, z0, z1, rgb):
        for z in range(z0, z1):
            for y in range(y0, y1):
                for x in range(x0, x1):
                    self.put(x, y, z, rgb)

    def ellipse(self, cx, cy, cz, rx, ry, rz, rgb, pred=None):
        sx, sy, sz = self.size
        for z in range(max(0, int(cz - rz)), min(sz, int(cz + rz) + 1)):
            for y in range(max(0, int(cy - ry)), min(sy, int(cy + ry) + 1)):
                for x in range(max(0, int(cx - rx)), min(sx, int(cx + rx) + 1)):
                    if ((x - cx) / max(rx, 0.01)) ** 2 + ((y - cy) / max(ry, 0.01)) ** 2 + (
                        (z - cz) / max(rz, 0.01)
                    ) ** 2 <= 1.0:
                        if pred is None or pred(x, y, z):
                            self.put(x, y, z, rgb if not callable(rgb) else rgb(x, y, z))

    def save(self, path: Path):
        path.parent.mkdir(parents=True, exist_ok=True)
        colors = sorted(set(self.voxels.values()))
        if len(colors) > 254:
            raise ValueError(f"too many colors in {path}: {len(colors)}")
        index = {c: i + 1 for i, c in enumerate(colors)}
        payload = bytearray()
        for (x, y, z), c in sorted(self.voxels.items()):
            payload.extend((x, y, z, index[c]))
        palette = [(0, 0, 0, 0)] + [c + (255,) for c in colors]
        palette += [(0, 0, 0, 0)] * (256 - len(palette))

        def chunk(name, content=b"", children=b""):
            return name + struct.pack("<II", len(content), len(children)) + content + children

        size = chunk(b"SIZE", struct.pack("<iii", *self.size))
        xyzi = chunk(b"XYZI", struct.pack("<I", len(self.voxels)) + bytes(payload))
        rgba = chunk(b"RGBA", b"".join(bytes(c) for c in palette))
        main = chunk(b"MAIN", children=size + xyzi + rgba)
        path.write_bytes(b"VOX " + struct.pack("<I", 150) + main)


# ---------------------------------------------------------------------------
# Data parsing / updating
# ---------------------------------------------------------------------------


def parse_data():
    text = DATA_PATH.read_text(encoding="utf-8")
    matches = list(REALM_RE.finditer(text))
    realms = []
    for i, m in enumerate(matches):
        start = m.start()
        end = matches[i + 1].start() if i + 1 < len(matches) else len(text)
        chunk = text[start:end]
        crops_part = chunk.split("crops: [", 1)[1].split("foods: [", 1)[0]
        foods_part = chunk.split("foods: [", 1)[1].split("cures_drinks: [", 1)[0]
        cures_part = chunk.split("cures_drinks: [", 1)[1]
        realm = {
            "id": m.group(1),
            "name": m.group(2),
            "theme": m.group(3),
            "hazard": m.group(4),
            "crops": [],
            "foods": [],
            "cures": [],
        }
        for em in ENTRY_RE.finditer(crops_part):
            block = em.group(0)
            realm["crops"].append({
                "id": em.group(1),
                "name": em.group(2),
                "block": block,
            })
        for em in ENTRY_RE.finditer(foods_part):
            realm["foods"].append({"id": em.group(1), "name": em.group(2), "block": em.group(0)})
        for em in ENTRY_RE.finditer(cures_part):
            block = em.group(0)
            kind_m = re.search(r"kind:\s*(\w+)", block)
            realm["cures"].append({
                "id": em.group(1),
                "name": em.group(2),
                "kind": kind_m.group(1) if kind_m else "Drink",
                "block": block,
            })
        realms.append(realm)
    return text, realms


def update_data_icons(realms):
    text = DATA_PATH.read_text(encoding="utf-8")
    matches = list(REALM_RE.finditer(text))
    out = []
    cursor = 0
    for i, m in enumerate(matches):
        chunk_start = m.start()
        chunk_end = matches[i + 1].start() if i + 1 < len(matches) else len(text)
        chunk = text[chunk_start:chunk_end]
        realm = realms[i]
        rid = realm["id"]

        def rewrite(part, fn):
            res = []
            last = 0
            for em in ENTRY_RE.finditer(part):
                res.append(part[last:em.start()])
                res.append(fn(em.group(0), em.group(1)))
                last = em.end()
            res.append(part[last:])
            return "".join(res)

        pre = chunk.split("crops: [", 1)[0]
        crops_part = "crops: [" + chunk.split("crops: [", 1)[1].split("foods: [", 1)[0]
        foods_tail = chunk.split("foods: [", 1)[1]
        foods_part = "foods: [" + foods_tail.split("cures_drinks: [", 1)[0]
        cures_part = "cures_drinks: [" + foods_tail.split("cures_drinks: [", 1)[1]

        def crop_fn(block, cid):
            item_id = f"common.items.survival.{rid}.{cid}"
            seed_id = f"common.items.survival.{rid}.{cid}_seed"
            block = re.sub(r'(icon: ")[^"]+(")', lambda mo: mo.group(1) + item_id + mo.group(2), block, count=1)
            block = re.sub(r'(seed_icon: ")[^"]+(")', lambda mo: mo.group(1) + seed_id + mo.group(2), block, count=1)
            return block

        def food_fn(block, fid):
            item_id = f"common.items.survival.{rid}.{fid}"
            return re.sub(r'(icon: ")[^"]+(")', lambda mo: mo.group(1) + item_id + mo.group(2), block, count=1)

        chunk = pre + rewrite(crops_part, crop_fn) + rewrite(foods_part, food_fn) + rewrite(cures_part, food_fn)
        out.append(text[cursor:chunk_start])
        out.append(chunk)
        cursor = chunk_end
    out.append(text[cursor:])
    DATA_PATH.write_text("".join(out), encoding="utf-8", newline="\n")


# ---------------------------------------------------------------------------
# Classification helpers (must match common/src/crops_food.rs)
# ---------------------------------------------------------------------------


def crop_family(crop_id: str) -> str:
    if "berry" in crop_id:
        return "berry"
    if any(k in crop_id for k in ("pea", "bean", "lentil", "soy")):
        return "legume"
    if any(k in crop_id for k in ("cabbage", "cress", "leek", "kale", "lettuce")):
        return "leafy"
    if any(k in crop_id for k in ("beet", "onion", "radish", "turnip", "potato", "carrot", "root", "yam")):
        return "root"
    if any(k in crop_id for k in ("pumpkin", "melon", "squash")):
        return "gourd"
    if "pepper" in crop_id:
        return "spice"
    if any(k in crop_id for k in ("barley", "oats", "wheat", "rye", "rice", "corn", "millet", "grain")):
        return "grain"
    raise ValueError(f"unknown crop family for {crop_id}")


def dish_family(item_id: str, kind: str | None) -> str:
    if any(k in item_id for k in ("pie", "tart")):
        return "pastry"
    if any(k in item_id for k in ("porridge", "gruel", "pudding")):
        return "porridge"
    if any(k in item_id for k in ("bread", "roll", "cake", "flatbread", "fishcake", "bake")):
        return "bread"
    if any(k in item_id for k in ("soup", "stew", "chowder", "broth", "pot", "bowl")):
        return "soup_stew"
    if kind == "Cure":
        return "cure"
    if kind == "Drink":
        return "drink"
    return "platter"


# ---------------------------------------------------------------------------
# Voxel icon / sprite generators
# ---------------------------------------------------------------------------


def seed_icon(rid: str, crop: dict) -> Vox:
    p = REALMS[rid]
    crop_color = vary(mix(p["base"], p["accent"], 0.35), f"{rid}:{crop['id']}", 34)
    v = Vox(16, 16, 16)
    cloth = vary(p["cloth"], f"{rid}:bag:{crop['id']}", 10)
    # Plump cloth bag.
    v.ellipse(8, 8, 4.0, 4.2, 4.2, 3.8, cloth)
    v.ellipse(8, 8, 4.4, 3.2, 3.2, 3.0, mix(cloth, (255, 255, 255), 0.15))
    # Tied neck band in the crop color.
    v.box(5, 11, 5, 11, 7, 9, crop_color)
    v.box(6, 10, 6, 10, 9, 10, mix(cloth, (255, 255, 255), 0.25))
    # Spilled seeds on the ground and a small sprout.
    for x, y, z in ((3, 8, 1), (4, 8, 1), (3, 9, 1), (11, 9, 1), (12, 9, 1), (12, 10, 1), (8, 12, 1), (9, 12, 1)):
        v.put(x, y, z, crop_color)
    v.put(5, 4, 10, p["leaf2"])
    v.put(6, 4, 11, p["leaf2"])
    v.put(5, 5, 11, p["leaf"])
    return v


def grain_icon(rid: str, crop: dict) -> Vox:
    p = REALMS[rid]
    grain = vary(mix(p["base"], (240, 204, 96), 0.55), f"{rid}:{crop['id']}", 28)
    v = Vox(16, 16, 16)
    positions = [(4, 8), (6, 6), (8, 8), (10, 6), (11, 9)]
    for idx, (x, y) in enumerate(positions):
        top = 12 + (idx % 2)
        for z in range(2, top):
            v.put(x, y, z, mix(p["leaf"], grain, z / 16.0))
        for z in range(top, top + 3):
            v.box(x - 1, x + 2, y - 1, y + 2, z, z + 1, grain if z < top + 2 else mix(grain, (255, 240, 180), 0.4))
    v.box(4, 12, 6, 10, 6, 8, vary(p["accent"], crop["id"], 18))
    return v


def leafy_icon(rid: str, crop: dict) -> Vox:
    p = REALMS[rid]
    leaf = vary(p["leaf"], f"{rid}:{crop['id']}", 26)
    light = mix(leaf, p["leaf2"], 0.55)
    v = Vox(16, 16, 16)
    v.ellipse(8, 8, 6.0, 5.6, 5.6, 4.6, leaf)
    v.ellipse(8, 8, 7.0, 4.0, 4.0, 3.2, light)
    # Outer leaves
    for x, y in ((3, 8), (12, 7), (8, 3), (9, 12)):
        v.ellipse(x, y, 4.0, 2.2, 2.2, 2.4, mix(leaf, (255, 255, 255), 0.12))
    v.put(8, 8, 12, p["leaf2"])
    v.put(9, 8, 12, p["leaf"])
    return v


def root_icon(rid: str, crop: dict) -> Vox:
    p = REALMS[rid]
    root = vary(mix(p["base"], p["accent"], 0.45), f"{rid}:{crop['id']}", 34)
    if "carrot" in crop["id"]:
        root = mix(root, (228, 124, 38), 0.7)
    elif "beet" in crop["id"]:
        root = mix(root, (150, 42, 66), 0.7)
    elif "turnip" in crop["id"]:
        root = mix(root, (196, 182, 214), 0.6)
    v = Vox(16, 16, 16)
    for z in range(2, 9):
        r = 0.7 + (z - 2) * 0.48
        v.ellipse(8, 8, z, r, r, 0.8, root)
    for x, y in ((5, 8), (6, 7), (10, 8), (9, 10), (8, 5)):
        for z in range(9, 14):
            v.put(x, y, z, p["leaf"] if z < 12 else p["leaf2"])
            if z > 10:
                v.put(x + (1 if x < 8 else -1), y, z, p["leaf2"])
    v.put(4, 8, 11, p["leaf2"])
    v.put(11, 8, 11, p["leaf2"])
    return v


def legume_icon(rid: str, crop: dict) -> Vox:
    p = REALMS[rid]
    pod = vary(p["leaf"], crop["id"], 20)
    pea = vary(mix(p["leaf2"], p["light"], 0.4), f"{rid}:{crop['id']}", 30)
    v = Vox(16, 16, 16)
    # Curved open pod running left to right.
    for x in range(2, 14):
        t = (x - 2) / 11.0
        z = 5 + int(round(math.sin(t * math.pi) * 2.2))
        for y in range(6, 10):
            v.put(x, y, z, pod if y in (6, 9) else mix(pod, pea, 0.25))
    for i, x in enumerate((4, 7, 10, 12)):
        v.ellipse(x, 7.5, 7.0 + (1 if i in (1, 2) else 0), 1.2, 1.4, 1.2, pea)
        v.put(x, 7, 9, mix(pea, (255, 255, 255), 0.35))
    v.put(1, 7, 6, p["leaf2"])
    v.put(14, 7, 6, p["leaf"])
    return v


def berry_icon(rid: str, crop: dict) -> Vox:
    p = REALMS[rid]
    berry = vary(mix(p["accent"], p["base"], 0.45), f"{rid}:{crop['id']}", 42)
    if "ice_berry" in crop["id"]:
        berry = (112, 166, 220)
    highlight = mix(berry, (255, 255, 255), 0.4)
    v = Vox(16, 16, 16)
    centers = [(6, 7, 5), (9, 7, 5), (5, 9, 7), (9, 9, 7), (7, 8, 9)]
    for cx, cy, cz in centers:
        v.ellipse(cx, cy, cz, 2.4, 2.4, 2.4, berry)
        v.put(cx - 1, cy - 1, cz + 2, highlight)
    # Leaves and stem
    v.box(7, 9, 7, 9, 11, 13, p["leaf"])
    v.box(5, 8, 7, 9, 11, 12, p["leaf2"])
    v.box(8, 11, 7, 9, 11, 12, p["leaf2"])
    return v


def gourd_icon(rid: str, crop: dict) -> Vox:
    p = REALMS[rid]
    body = vary(mix(p["base"], p["accent"], 0.6), f"{rid}:{crop['id']}", 38)
    if "melon" in crop["id"]:
        body = mix((68, 140, 88), p["accent"], 0.25)
    v = Vox(16, 16, 16)
    for z in range(2, 10):
        t = (z - 2) / 7.0
        r = math.sin(t * math.pi) ** 0.45 * 5.6 + 0.5
        def pred(x, y, zz):
            return ((x - 8) ** 2 + (y - 8) ** 2) ** 0.5 <= r
        v.ellipse(8, 8, z, r, r, 0.8, lambda x, y, zz: body if ((x - 8) % 2 == 0) else mix(body, (0, 0, 0), 0.16), pred)
    v.box(7, 10, 7, 10, 10, 13, p["leaf"])
    v.box(5, 8, 6, 8, 9, 11, p["leaf2"])
    return v


def spice_icon(rid: str, crop: dict) -> Vox:
    p = REALMS[rid]
    pepper = vary((212, 58, 48), f"{rid}:{crop['id']}", 30)
    v = Vox(16, 16, 16)
    # Three curved chili peppers hanging from green stems.
    for ox, oy, length in ((4, 5, 8), (8, 8, 10), (11, 5, 7)):
        for z in range(3, 3 + length):
            x = ox + (1 if z > 3 + length - 4 else 0)
            y = oy
            v.box(x, x + 2, y, y + 2, z, z + 1, pepper if z > 5 else mix(pepper, (180, 40, 40), 0.3))
        v.put(ox, oy, 3 + length, p["leaf2"])
        v.put(ox + 1, oy, 4 + length, p["leaf"])
    v.box(3, 12, 5, 8, 12, 14, p["leaf"])
    return v


def dish_icon(rid: str, dish: dict, family: str, kind: str | None) -> Vox:
    p = REALMS[rid]
    color = vary(mix(p["accent"], p["base"], 0.4), f"{rid}:{dish['id']}", 32)
    v = Vox(16, 16, 16)
    ceramic = vary(p["cloth"], f"{rid}:ceramic", 12)
    wood = p["wood"]
    metal = p["metal"]
    if family == "soup_stew":
        # Wide handled bowl with visible chunks.
        v.ellipse(8, 8, 3.0, 5.6, 5.6, 2.2, ceramic)
        v.ellipse(8, 8, 5.2, 6.0, 6.0, 0.9, mix(ceramic, (255, 255, 255), 0.22))
        v.ellipse(8, 8, 5.3, 4.8, 4.8, 0.9, color)
        v.box(1, 3, 7, 9, 4, 6, ceramic)
        v.box(13, 15, 7, 9, 4, 6, ceramic)
        for x, y, c in ((6, 7, p["leaf2"]), (9, 8, p["base"]), (8, 6, p["light"]), (7, 10, p["accent"])):
            v.box(x, x + 1, y, y + 1, 6, 7, c)
    elif family == "porridge":
        deep = mix(ceramic, p["base"], 0.2)
        v.ellipse(8, 8, 3.4, 5.0, 5.0, 3.0, deep)
        v.ellipse(8, 8, 6.2, 5.3, 5.3, 0.8, mix(deep, (255, 255, 255), 0.28))
        creamy = vary(mix(p["light"], p["base"], 0.35), f"{rid}:{dish['id']}:cream", 20)
        v.ellipse(8, 8, 6.3, 4.4, 4.4, 0.8, creamy)
        for x, y in ((6, 7), (9, 6), (8, 9)):
            v.put(x, y, 7, mix(color, creamy, 0.5))
        # Spoon handle.
        for i in range(4):
            v.put(10 + i, 4 + i // 2, 8 + i, wood)
    elif family == "bread":
        crust = vary(mix((176, 112, 56), p["base"], 0.25), f"{rid}:{dish['id']}", 24)
        inner = mix(crust, (245, 214, 150), 0.35)
        if "cake" in dish["id"] or "roll" in dish["id"]:
            v.ellipse(8, 8, 4.0, 5.5, 5.0, 2.8, crust)
            v.ellipse(8, 8, 6.2, 4.8, 4.3, 1.1, mix(p["light"], color, 0.3))
            v.ellipse(8, 8, 7.0, 2.0, 2.0, 0.6, color)
        else:
            v.ellipse(8, 8, 4.0, 6.2, 4.4, 3.0, crust)
            for x in range(4, 12):
                v.put(x, 7, 7, inner)
                if x % 3 != 0:
                    v.put(x, 8, 7, inner)
            v.box(2, 14, 6, 10, 3, 5, mix(crust, (0, 0, 0), 0.12))
    elif family == "pastry":
        crust = vary((196, 142, 74), f"{rid}:{dish['id']}", 20)
        v.ellipse(8, 8, 3.0, 6.4, 6.4, 2.0, crust)
        v.ellipse(8, 8, 4.2, 5.0, 5.0, 0.8, color)
        for i in range(4, 12, 3):
            v.box(3, 13, i, i + 1, 4, 5, mix(crust, (255, 230, 170), 0.35))
            v.box(i, i + 1, 3, 13, 4, 5, mix(crust, (255, 230, 170), 0.35))
        v.ellipse(8, 8, 5.2, 1.2, 1.2, 0.5, mix(color, (255, 255, 255), 0.3))
    elif family == "cure":
        glass = mix(color, (255, 255, 255), 0.2)
        v.ellipse(8, 8, 4.0, 3.6, 3.6, 4.0, glass)
        v.ellipse(8, 8, 2.6, 2.8, 2.8, 2.4, color)
        v.box(7, 10, 7, 10, 8, 11, mix(glass, (255, 255, 255), 0.35))
        v.box(8, 9, 8, 9, 11, 13, wood)
        v.box(6, 11, 7, 10, 4, 6, (238, 236, 226))
        v.box(8, 9, 7, 10, 4, 6, (196, 56, 56))
        v.box(6, 11, 7, 10, 5, 6, (196, 56, 56))
    elif family == "drink":
        mug = vary(wood, f"{rid}:{dish['id']}", 22)
        v.box(4, 11, 6, 10, 2, 9, mug)
        v.box(4, 11, 6, 10, 2, 3, mix(mug, (0, 0, 0), 0.25))
        v.box(11, 14, 7, 9, 4, 7, mug)
        v.box(4, 11, 6, 10, 8, 9, mix(p["light"], color, 0.4))
        v.box(5, 10, 7, 9, 5, 6, metal)
        v.put(7, 7, 9, color)
        v.put(9, 8, 9, color)
    else:  # platter
        if "skillet" in dish["id"]:
            v.ellipse(8, 7, 2.6, 5.4, 5.0, 1.4, metal)
            v.box(12, 16, 6, 8, 2, 4, mix(metal, (0, 0, 0), 0.3))
            v.ellipse(8, 7, 3.8, 4.2, 3.8, 0.7, color)
            v.box(6, 8, 6, 8, 4, 6, p["leaf2"])
            v.box(9, 11, 7, 9, 4, 6, p["base"])
        else:
            v.ellipse(8, 8, 2.2, 6.5, 6.5, 1.2, mix(metal, (255, 255, 255), 0.25))
            v.ellipse(8, 8, 3.0, 5.2, 5.2, 0.9, mix(metal, p["cloth"], 0.25))
            # Arranged pieces, shaped by dish name.
            if any(k in dish["id"] for k in ("salad", "wrap", "pickles", "cress")):
                for x, y in ((5, 6), (8, 5), (10, 7), (6, 9), (9, 10)):
                    v.ellipse(x, y, 5.0, 1.8, 1.8, 1.3, p["leaf"] if (x + y) % 2 else p["leaf2"])
            elif "sorbet" in dish["id"] or "compote" in dish["id"]:
                v.ellipse(8, 8, 5.0, 3.4, 3.4, 2.2, mix(color, (255, 255, 255), 0.3))
                v.put(7, 7, 7, p["accent"])
            else:
                for i, (x, y, c) in enumerate(((5, 6, p["base"]), (8, 6, color), (10, 8, p["accent"]), (6, 9, p["light"]))):
                    v.ellipse(x, y, 5.0, 2.0, 1.8, 1.6, c)
    return v


def garden_bed_icon() -> Vox:
    p = REALMS["hearthwake_reach"]
    v = Vox(16, 16, 16)
    wood = p["wood"]
    soil = p["soil"]
    v.box(1, 15, 1, 15, 0, 3, soil)
    v.box(1, 15, 1, 3, 3, 5, wood)
    v.box(1, 15, 13, 15, 3, 5, wood)
    v.box(1, 3, 1, 15, 3, 5, wood)
    v.box(13, 15, 1, 15, 3, 5, wood)
    for x in range(3, 13, 3):
        for y in range(4, 12, 3):
            v.box(x, x + 2, y, y + 2, 3, 4, mix(soil, (0, 0, 0), 0.18))
            v.put(x, y, 4, p["leaf2"])
            v.put(x + 1, y, 4, p["leaf"])
            v.put(x, y + 1, 4, p["leaf"])
    return v


def plant_sprite(family: str, stage: int) -> Vox:
    p = REALMS["hearthwake_reach"]
    v = Vox(12, 12, 16)
    leaf = p["leaf"]
    leaf2 = p["leaf2"]
    h = [2, 6, 10, 14][stage]
    # Shared stem / base sprout. Each family adds its own shape and colors.
    if family == "grain":
        grain = (226, 190, 86)
        for sx, sy in ((4, 4), (7, 5), (5, 8), (8, 8), (6, 6)):
            top = min(15, h + (sx + sy) % 2)
            for z in range(1, top):
                v.put(sx, sy, z, leaf if z < top - 2 else mix(leaf, grain, 0.5))
            if stage >= 2:
                v.box(max(0, sx - 1), min(12, sx + 2), max(0, sy - 1), min(12, sy + 2), max(0, top - 2), min(16, top + 1), grain)
        if stage >= 1:
            v.box(3, 9, 5, 8, max(1, h // 2), max(2, h // 2 + 1), p["accent"])
    elif family == "leafy":
        r = [1.6, 2.8, 4.0, 5.0][stage]
        if stage == 0:
            v.box(5, 7, 5, 7, 1, 3, leaf2)
        else:
            v.ellipse(6, 6, 1.0 + r, r, r, r * 0.8, leaf)
            v.ellipse(6, 6, 1.5 + r, r * 0.7, r * 0.7, r * 0.65, leaf2)
            if stage >= 2:
                for x, y in ((2, 6), (9, 5), (6, 2), (7, 9)):
                    v.ellipse(x, y, r, r * 0.45, r * 0.45, r * 0.5, mix(leaf, leaf2, 0.4))
    elif family == "root":
        root = (206, 124, 54)
        if stage == 0:
            v.box(5, 7, 5, 7, 1, 3, leaf2)
        else:
            for z in range(1, 3 + stage):
                v.put(5, 5, z, leaf)
                v.put(6, 6, z, leaf2)
                if stage >= 2:
                    v.put(4, 4, z, leaf)
                    v.put(7, 7, z, leaf2)
            top = min(15, 3 + stage * 3)
            for x, y in ((4, 6), (7, 5), (5, 3), (8, 7)):
                for z in range(max(1, top - 4), top):
                    v.put(x, y, z, leaf if z % 2 else leaf2)
            if stage == 3:
                v.ellipse(6, 6, 3.0, 2.4, 2.4, 2.0, root)
    elif family == "legume":
        pod = mix(leaf, leaf2, 0.45)
        pea = (176, 206, 116)
        if stage == 0:
            v.box(5, 7, 5, 7, 1, 3, leaf2)
        else:
            v.box(5, 5, 6, 7, 1, 3 + stage * 2, leaf)
            v.box(6, 7, 5, 6, 1, 2 + stage * 2, leaf2)
            if stage >= 2:
                for zp, xp in ((2 + stage * 2, 4), (3 + stage * 2, 8)):
                    v.box(xp, xp + 3, 5, 7, zp, zp + 2, pod)
                    if stage == 3:
                        v.put(xp + 1, 6, zp + 1, pea)
                v.box(2, 5, 5, 7, 5, 7, leaf2)
    elif family == "berry":
        berry = (196, 54, 72)
        if stage == 0:
            v.box(5, 7, 5, 7, 1, 3, leaf2)
        else:
            v.box(5, 8, 5, 8, 1, 2 + stage * 2, leaf)
            for x, y, z in ((3, 5, 3), (8, 4, 4), (4, 8, 5), (8, 8, 6)):
                v.box(x, x + 2, y, y + 2, z, z + 2 + max(0, stage - 1), leaf2 if (x + y) % 2 else leaf)
            if stage >= 2:
                for x, y, z in ((3, 4, 4 + stage), (8, 6, 3 + stage), (5, 8, 5 + stage)):
                    v.ellipse(x, y, z, 1.3, 1.3, 1.3, berry)
    elif family == "gourd":
        gourd = (204, 112, 48)
        if stage == 0:
            v.box(5, 7, 5, 7, 1, 3, leaf2)
        else:
            for z in range(1, min(15, 2 + stage * 2)):
                v.put(5, 5, z, leaf)
            for x in range(2, 10, 2):
                v.put(x, 6, min(14, 2 + stage * 2), leaf2)
                v.put(x, 9, max(2, minute := stage), leaf)
                v.put(x + 1, 8, stage + 1, leaf2)
            if stage >= 2:
                v.ellipse(6, 6, 4.0, 2.2 + stage * 0.3, 2.2 + stage * 0.3, 2.2, gourd)
            if stage == 3:
                v.box(5, 8, 5, 8, 8, 10, leaf)
    else:  # spice
        pepper = (214, 58, 44)
        if stage == 0:
            v.box(5, 7, 5, 7, 1, 3, leaf2)
        else:
            v.box(5, 6, 6, 7, 1, 3 + stage * 2, leaf)
            for x, y in ((3, 4), (8, 5), (4, 8)):
                v.box(x, x + 2, y, y + 2, 2, 3 + stage * 2, leaf2 if (x + y) % 2 else leaf)
            if stage >= 2:
                for x, y, z in ((3, 5, 4 + stage), (8, 7, 5 + stage)):
                    v.box(x, x + 1, y, y + 2, z, z + 2, pepper)
    return v


def storage_sprite(kind: str) -> tuple[Vox, tuple[float, float, float]]:
    if kind == "small_crate":
        v = Vox(12, 12, 12)
        wood = (146, 100, 58)
        dark = (96, 64, 38)
        metal = (124, 128, 132)
        v.box(1, 11, 1, 11, 0, 10, wood)
        v.box(1, 11, 1, 11, 9, 10, mix(wood, (255, 255, 255), 0.18))
        v.box(1, 11, 1, 11, 0, 1, dark)
        for x in (2, 8):
            v.box(x, x + 2, 1, 2, 0, 10, dark)
            v.box(x, x + 2, 10, 11, 0, 10, dark)
        v.box(1, 2, 1, 11, 3, 5, metal)
        v.box(10, 11, 1, 11, 3, 5, metal)
        v.box(5, 7, 0, 1, 4, 6, metal)
        return v, (-5.5, -5.5, 0.0)
    if kind == "locker":
        v = Vox(12, 12, 18)
        body = (78, 88, 102)
        light = (116, 128, 144)
        dark = (46, 52, 64)
        metal = (166, 174, 184)
        v.box(1, 11, 2, 10, 0, 17, body)
        v.box(1, 11, 2, 10, 16, 17, light)
        v.box(1, 11, 2, 10, 0, 2, dark)
        v.box(1, 2, 2, 10, 0, 17, dark)
        v.box(10, 11, 2, 10, 0, 17, dark)
        v.box(2, 10, 1, 2, 2, 16, light)
        v.box(5, 7, 1, 2, 2, 16, dark)  # door seam
        for z in range(12, 15, 2):
            v.box(3, 5, 1, 2, z, z + 1, dark)
        v.box(8, 9, 1, 2, 7, 10, metal)
        v.box(2, 3, 2, 4, 0, 2, metal)
        v.box(9, 10, 2, 4, 0, 2, metal)
        return v, (-5.5, -5.5, 0.0)
    # vault
    v = Vox(14, 12, 12)
    body = (66, 70, 82)
    dark = (38, 42, 52)
    gold = (222, 176, 72)
    steel = (156, 164, 178)
    v.box(1, 13, 1, 11, 0, 11, body)
    v.box(1, 13, 1, 11, 10, 11, steel)
    v.box(1, 13, 1, 11, 0, 2, dark)
    for x in (1, 11):
        v.box(x, x + 2, 1, 11, 0, 11, dark)
    v.box(1, 13, 1, 2, 4, 6, gold)
    v.box(1, 13, 10, 11, 4, 6, gold)
    v.box(4, 10, 0, 1, 3, 9, dark)
    v.box(5, 9, 0, 1, 5, 8, steel)
    v.ellipse(7, 1, 6, 1.8, 0.8, 1.8, gold)
    v.put(7, 0, 6, dark)
    for x in (3, 10):
        for z in (3, 8):
            v.put(x, 0, z, steel)
    return v, (-6.5, -5.5, 0.0)


# ---------------------------------------------------------------------------
# Realm textures (indexed PNG, 16x16, shared 8-color palette per realm)
# ---------------------------------------------------------------------------


def png_chunk(tag: bytes, data: bytes) -> bytes:
    c = struct.pack(">I", len(data)) + tag + data
    return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)


def indexed_png(width: int, height: int, palette: list[tuple[int, int, int]], pixels: list[int]) -> bytes:
    raw = b"".join(
        b"\x00" + bytes(pixels[y * width:(y + 1) * width]) for y in range(height)
    )
    plte = b"".join(bytes(c) for c in palette)
    return (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 3, 0, 0, 0))
        + png_chunk(b"PLTE", plte)
        + png_chunk(b"IDAT", zlib.compress(raw, 9))
        + png_chunk(b"IEND", b"")
    )


def realm_palette(p: dict) -> list[tuple[int, int, int]]:
    return [
        p["soil"], p["dark"], p["base"], p["light"],
        p["leaf"], p["leaf2"], p["accent"], p["liquid"],
    ]


def gen_realm_textures(realms):
    REALM_TEX.mkdir(parents=True, exist_ok=True)
    manifest_lines = [
        "// Shared-palette realm texture sets: 16x16 indexed PNGs, 8 colours per realm.",
        "(",
        "    realms: [",
    ]
    for realm in realms:
        rid = realm["id"]
        p = REALMS[rid]
        palette = realm_palette(p)
        # 0 soil, 1 dark, 2 base, 3 light, 4 leaf, 5 leaf2, 6 accent, 7 liquid
        crops = []
        ores = []
        blocks = []
        for y in range(16):
            for x in range(16):
                n = (x * 13 + y * 7 + x * y) % 11
                if y % 4 == 0:
                    crops.append(0 if n < 8 else 1)
                elif (x + (y // 4) * 3) % 5 == 0:
                    crops.append(5 if n % 2 else 4)
                elif n == 0:
                    crops.append(6)
                else:
                    crops.append(0 if n % 3 else 1)
                # Ore seam on dark stone.
                d = (x + y * 2) % 13
                if d == 0:
                    ores.append(6)
                elif d in (1, 2) and (x * 3 + y) % 4 == 0:
                    ores.append(3)
                elif n == 0:
                    ores.append(2)
                else:
                    ores.append(1 if n % 3 else 2)
                # Brick/block mortar pattern.
                row = y // 4
                off = 4 if row % 2 else 0
                if y % 4 == 3 or (x + off) % 8 == 7:
                    blocks.append(1)
                elif n == 0:
                    blocks.append(3)
                elif n in (1, 2):
                    blocks.append(2)
                else:
                    blocks.append(2 if (x + y + row) % 3 else 3)
        for category, pixels in (("crops", crops), ("ores", ores), ("blocks", blocks)):
            out = REALM_TEX / f"{rid}_{category}.png"
            out.write_bytes(indexed_png(16, 16, palette, pixels))
        pal_str = ", ".join(f"({r}, {g}, {b})" for r, g, b in palette)
        crops_names = ", ".join(f'"{c["id"]}"' for c in realm["crops"])
        ores_names = ", ".join(f'"{o}"' for o in REALM_ORES[rid])
        blocks_names = ", ".join(f'"{b}"' for b in REALM_BLOCKS[rid])
        manifest_lines += [
            "        (",
            f'            id: "{rid}",',
            f"            palette: [{pal_str}],",
            f'            crops: "voxygen.texture.realms.{rid}_crops",',
            f'            ores: "voxygen.texture.realms.{rid}_ores",',
            f'            blocks: "voxygen.texture.realms.{rid}_blocks",',
            f"            crop_names: [{crops_names}],",
            f"            ore_names: [{ores_names}],",
            f"            block_names: [{blocks_names}],",
            "        ),",
        ]
    manifest_lines += ["    ],", ")", ""]
    (REALM_TEX / "manifest.ron").write_text("\n".join(manifest_lines), encoding="utf-8", newline="\n")


# ---------------------------------------------------------------------------
# Manifest updates
# ---------------------------------------------------------------------------


def update_item_manifest(realms, generated):
    text = ITEM_MANIFEST.read_text(encoding="utf-8")
    # Replace survival block between markers.
    marker_start = text.index("    // >>> SURVIVAL_CROPS_FOOD")
    marker_end = text.index("    // <<< SURVIVAL_CROPS_FOOD", marker_start) + len("    // <<< SURVIVAL_CROPS_FOOD")
    lines = ["    // >>> SURVIVAL_CROPS_FOOD"]
    for realm in realms:
        rid = realm["id"]
        for crop in realm["crops"]:
            cid = crop["id"]
            seed_id = f"common.items.survival.{rid}.{cid}_seed"
            spec = f"voxel.item.survival.{rid}.{cid}_seed"
            lines += [
                f"    // Survival seed icon: {crop['name']} ({rid})",
                f'    Simple("{seed_id}"): VoxTrans(',
                f'        "{spec}",',
                "        (0.0, 0.0, 0.0), (-50.0, 30.0, 20.0), 0.85,",
                "    ),",
            ]
            item_id = f"common.items.survival.{rid}.{cid}"
            spec = f"voxel.item.survival.{rid}.{cid}"
            lines += [
                f"    // Survival crop icon: {crop['name']} ({rid})",
                f'    Simple("{item_id}"): VoxTrans(',
                f'        "{spec}",',
                "        (0.0, 0.0, 0.0), (-50.0, 30.0, 20.0), 0.85,",
                "    ),",
            ]
        for dish in realm["foods"] + realm["cures"]:
            did = dish["id"]
            kind = dish.get("kind")
            family = dish_family(did, kind)
            item_id = f"common.items.survival.{rid}.{did}"
            spec = f"voxel.item.survival.dishes.{family}.{rid}.{did}"
            lines += [
                f"    // Survival dish icon [{family}]: {dish['name']} ({rid})",
                f'    Simple("{item_id}"): VoxTrans(',
                f'        "{spec}",',
                "        (0.0, 0.0, 0.0), (-50.0, 30.0, 20.0), 0.85,",
                "    ),",
            ]
    lines.append("    // <<< SURVIVAL_CROPS_FOOD")
    text = text[:marker_start] + "\n".join(lines) + text[marker_end:]

    # Replace garden bed entry.
    text = re.sub(
        r'    // Personal garden bed icon.*?\n    Simple\("common\.items\.survival\.garden_bed"\): VoxTrans\(.*?\n    \),',
        '    // Personal garden bed icon (original garden bed model)\n'
        '    Simple("common.items.survival.garden_bed"): VoxTrans(\n'
        '        "voxel.item.blocks.garden_bed",\n'
        '        (0.0, 0.0, 0.0), (-50.0, 30.0, 20.0), 0.9,\n'
        '    ),',
        text,
        count=1,
        flags=re.S,
    )
    # Insert storage block icon entries if missing.
    storage_entries = ""
    for item, model in (
        ("common.items.blocks.small_crate", "voxel.sprite.storage.small_crate"),
        ("common.items.blocks.locker", "voxel.sprite.storage.locker"),
        ("common.items.blocks.vault", "voxel.sprite.storage.vault"),
    ):
        if f'Simple("{item}")' not in text:
            storage_entries += (
                f'    // Storage block icon: {item.split(".")[-1]}\n'
                f'    Simple("{item}"): VoxTrans(\n'
                f'        "{model}",\n'
                '        (0.5, 0.5, 0.0), (-50.0, 30.0, 20.0), 0.8,\n'
                '    ),\n'
            )
    if storage_entries:
        anchor = "    // Personal garden bed icon"
        text = text.replace(anchor, storage_entries + anchor, 1)
    ITEM_MANIFEST.write_text(text, encoding="utf-8", newline="\n")


def update_sprite_manifest():
    text = SPRITE_MANIFEST.read_text(encoding="utf-8")
    replacements = {
        "SmallCrate": ("voxygen.voxel.sprite.storage.small_crate", -5.5, -5.5),
        "Locker": ("voxygen.voxel.sprite.storage.locker", -5.5, -5.5),
        "Vault": ("voxygen.voxel.sprite.storage.vault", -6.5, -5.5),
    }
    for name, (model, ox, oy) in replacements.items():
        pattern = (
            rf"{name}: \[\(\n    variations: \[\n        \(\n"
            r'            model: "[^"]+",\n            offset: \([^)]+\),\n'
            r"            lod_axes: \([^)]+\),\n        \),\n    \],\n    wind_sway: 0\.0,\n\)\],"
        )
        replacement = (
            f"{name}: [(\n    variations: [\n        (\n"
            f'            model: "{model}",\n'
            f"            offset: ({ox}, {oy}, 0.0),\n"
            "            lod_axes: (1.0, 1.0, 1.0),\n"
            "        ),\n    ],\n    wind_sway: 0.0,\n)],"
        )
        text, n = re.subn(pattern, replacement, text, count=1)
        if n != 1:
            raise RuntimeError(f"could not update sprite manifest entry {name}")

    start_marker = "// >>> SURVIVAL_CROP_SPRITES"
    end_marker = "// <<< SURVIVAL_CROP_SPRITES"
    if start_marker in text:
        text = text[:text.index(start_marker)] + text[text.index(end_marker) + len(end_marker):]
    lines = [start_marker]
    for family in FAMILIES:
        for stage in range(4):
            key = f"Survival{family.title()}Stage{stage}"
            lines += [
                f"{key}: [(",
                "    variations: [",
                "        (",
                f'            model: "voxygen.voxel.sprite.survival_crops.{family}_stage{stage}",',
                "            offset: (-6.0, -6.0, 0.0),",
                "            lod_axes: (0.0, 0.0, 0.7),",
                "        ),",
                "    ],",
                "    wind_sway: 0.08,",
                ")],",
            ]
    lines.append(end_marker)
    block = "\n".join(lines)
    # Insert before the final closing brace of the manifest.
    idx = text.rstrip().rfind("\n}")
    text = text[:idx] + "\n\n" + block + text[idx:]
    SPRITE_MANIFEST.write_text(text, encoding="utf-8", newline="\n")


def main():
    text, realms = parse_data()
    print(f"Parsed {len(realms)} realms: {sum(len(r['crops']) for r in realms)} crops, "
          f"{sum(len(r['foods']) for r in realms)} foods, "
          f"{sum(len(r['cures']) for r in realms)} cures/drinks")
    update_data_icons(realms)

    generated = {"items": 0, "plants": 0, "textures": 0}
    for realm in realms:
        rid = realm["id"]
        for crop in realm["crops"]:
            cid = crop["id"]
            family = crop_family(cid)
            farmers = {
                "grain": grain_icon, "leafy": leafy_icon, "root": root_icon,
                "legume": legume_icon, "berry": berry_icon, "gourd": gourd_icon,
                "spice": spice_icon,
            }
            seed_icon(rid, crop).save(VOXEL / "item" / "survival" / rid / f"{cid}_seed.vox")
            farmers[family](rid, crop).save(VOXEL / "item" / "survival" / rid / f"{cid}.vox")
            generated["items"] += 2
        for dish in realm["foods"] + realm["cures"]:
            family = dish_family(dish["id"], dish.get("kind"))
            dish_icon(rid, dish, family, dish.get("kind")).save(
                VOXEL / "item" / "survival" / "dishes" / family / rid / f"{dish['id']}.vox"
            )
            generated["items"] += 1

    garden_bed_icon().save(VOXEL / "item" / "blocks" / "garden_bed.vox")
    generated["items"] += 1

    for family in FAMILIES:
        for stage in range(4):
            plant_sprite(family, stage).save(
                VOXEL / "sprite" / "survival_crops" / f"{family}_stage{stage}.vox"
            )
            generated["plants"] += 1

    for kind in ("small_crate", "locker", "vault"):
        v, _ = storage_sprite(kind)
        v.save(VOXEL / "sprite" / "storage" / f"{kind}.vox")

    gen_realm_textures(realms)
    generated["textures"] = len(realms) * 3
    update_item_manifest(realms, generated)
    update_sprite_manifest()
    print("Generated:", generated)


if __name__ == "__main__":
    main()
