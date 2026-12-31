"""Generate original realm art for all 200 realm mobs and every realm item.

Creates per-mob VOX models and palette PNG textures (10 realm look families,
20 dressed/recoloured variants each), idle/walk/attack/death animation sets
per family, unique item icons, held models for every weapon and tool, damage
type hit/death effects and a node pickup effect, realm item definitions,
image/i18n/held manifests, and English stopgap text in all 43 locales.

Run from the repository root:
    python scripts/generate_realm_art.py
"""

from __future__ import annotations

import hashlib
import math
import re
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPO = ROOT
ASSETS = ROOT / "assets"
VOXEL = ASSETS / "voxygen" / "voxel"
TEXTURE = ASSETS / "voxygen" / "texture" / "realm_mobs"
I18N = ASSETS / "voxygen" / "i18n"
ITEMS = ASSETS / "common" / "items" / "realm"
ART = ASSETS / "common" / "realm_art"
ITEM_MANIFEST = ASSETS / "voxygen" / "item_image_manifest.ron"
I18N_MANIFEST = ASSETS / "common" / "item_i18n_manifest.ron"
HELD_MANIFEST = ASSETS / "voxygen" / "voxel" / "biped_weapon_manifest.ron"
REALM_CONTENT = ROOT / "common" / "src" / "realm_content.rs"
BOSSES = ROOT / "common" / "src" / "bosses.rs"

# Realm id -> (display name, look family, palette colours)
# base, light, dark, accent, glow, cloth, metal, extra
REALMS = {
    "hearthwake_reach": (
        "Hearthwake Reach", "hearthbound",
        [(178, 122, 58), (236, 196, 120), (96, 62, 34), (72, 154, 86),
         (255, 190, 84), (156, 122, 78), (190, 186, 172), (214, 148, 70)],
    ),
    "cinderfall_marches": (
        "Cinderfall Marches", "ashclad",
        [(124, 54, 42), (220, 106, 64), (54, 36, 36), (242, 132, 40),
         (255, 92, 32), (118, 78, 64), (148, 138, 136), (186, 76, 48)],
    ),
    "broken_throne": (
        "The Broken Throne", "crownless",
        [(76, 92, 118), (154, 178, 208), (38, 46, 66), (132, 150, 198),
         (146, 224, 255), (102, 114, 142), (176, 188, 206), (80, 124, 170)],
    ),
    "new_dawn": (
        "The New Dawn", "sunforged",
        [(210, 168, 82), (255, 236, 162), (126, 84, 52), (238, 196, 96),
         (255, 242, 174), (228, 206, 156), (232, 202, 120), (246, 170, 86)],
    ),
    "drowned_meridian": (
        "Drowned Meridian", "tideborn",
        [(44, 108, 146), (122, 190, 214), (22, 54, 86), (74, 166, 150),
         (96, 214, 222), (70, 120, 146), (156, 190, 204), (220, 116, 104)],
    ),
    "stormfall_crags": (
        "Stormfall Crags", "stormtouched",
        [(92, 102, 132), (178, 188, 218), (42, 48, 72), (236, 214, 84),
         (250, 238, 120), (112, 108, 138), (174, 180, 198), (96, 150, 224)],
    ),
    "frostmere_expanse": (
        "Frostmere Expanse", "frozenkin",
        [(134, 178, 204), (224, 244, 252), (62, 94, 128), (102, 148, 212),
         (174, 232, 255), (156, 180, 198), (204, 222, 236), (116, 198, 230)],
    ),
    "emberwaste_caldera": (
        "Emberwaste Caldera", "magmaforged",
        [(76, 60, 62), (148, 118, 108), (34, 28, 32), (236, 88, 34),
         (255, 138, 46), (106, 78, 70), (142, 136, 138), (198, 64, 38)],
    ),
    "starfall_steppe": (
        "Starfall Steppe", "starforged",
        [(94, 66, 142), (186, 142, 236), (44, 30, 76), (236, 98, 184),
         (196, 166, 255), (118, 88, 156), (172, 160, 204), (250, 220, 112)],
    ),
    "the_unmade": (
        "The Unmade", "voidbound",
        [(48, 44, 62), (128, 112, 164), (16, 14, 24), (118, 226, 126),
         (146, 255, 150), (76, 64, 96), (116, 110, 134), (172, 78, 214)],
    ),
}

REALM_ORDER = list(REALMS.keys())

FAMILY_ARCHETYPE = {
    "hearthbound": "biped",
    "ashclad": "brute",
    "crownless": "knight",
    "sunforged": "winged",
    "tideborn": "finned",
    "stormtouched": "quadruped",
    "frozenkin": "crystal",
    "magmaforged": "golem",
    "starforged": "insect",
    "voidbound": "horror",
}

DRESSES = [
    "antler_crown", "war_mantle", "blade_arm", "great_shield",
    "spine_ridge", "gilded_crest", "tattered_cloak", "twin_horns",
    "spell_focus", "war_banner", "crystal_growth", "ember_core",
    "bone_mask", "storm_fins", "root_armour", "star_shards",
    "void_tendrils", "royal_harness", "hunter_totem", "ancient_plate",
]

TOOL_KINDS = {
    "Axe", "Bow", "Dagger", "Farming", "Hammer", "Pick", "Sceptre",
    "Shield", "Shovel", "Spear", "Staff", "Sword",
}
TOOLS = {"Farming", "Pick", "Shovel"}

ARMOR_PIECES = [
    ("Head", "Helm", "head"),
    ("Chest", "Cuirass", "chest"),
    ("Shoulder", "Pauldrons", "shoulders"),
    ("Hand", "Gauntlets", "hands"),
    ("Pants", "Greaves", "pants"),
    ("Foot", "Sabatons", "feet"),
]
TRINKETS = [("Ring", "Band", "ring"), ("Neck", "Amulet", "neck"), ("Back", "Cloak", "back")]

DAMAGE_COLOURS = {
    "physical": (210, 202, 188),
    "fire": (255, 108, 40),
    "frost": (126, 218, 255),
    "poison": (112, 214, 92),
    "arcane": (186, 112, 255),
}


def clamp(v):
    return max(0, min(255, int(v)))


def vary(rgb, seed_text, amount=20):
    h = hashlib.md5(seed_text.encode()).digest()
    return tuple(clamp(c + (h[i] - 128) * amount // 128) for i, c in enumerate(rgb))


def mix(a, b, t):
    return tuple(clamp(a[i] + (b[i] - a[i]) * t) for i in range(3))


def seed_int(text, mod=1000):
    return int.from_bytes(hashlib.md5(text.encode()).digest()[:4], "little") % mod


class Vox:
    def __init__(self, sx, sy, sz):
        self.size = (sx, sy, sz)
        self.voxels = {}

    def put(self, x, y, z, rgb):
        sx, sy, sz = self.size
        if 0 <= x < sx and 0 <= y < sy and 0 <= z < sz:
            self.voxels[(x, y, z)] = tuple(clamp(c) for c in rgb)

    def box(self, x0, x1, y0, y1, z0, z1, rgb):
        for z in range(z0, z1):
            for y in range(y0, y1):
                for x in range(x0, x1):
                    self.put(x, y, z, rgb)

    def ellipsoid(self, cx, cy, cz, rx, ry, rz, rgb, pred=None):
        sx, sy, sz = self.size
        for z in range(max(0, int(cz - rz)), min(sz, int(cz + rz) + 1)):
            for y in range(max(0, int(cy - ry)), min(sy, int(cy + ry) + 1)):
                for x in range(max(0, int(cx - rx)), min(sx, int(cx + rx) + 1)):
                    if ((x - cx) / max(rx, 0.01)) ** 2 + ((y - cy) / max(ry, 0.01)) ** 2 + (
                        (z - cz) / max(rz, 0.01)
                    ) ** 2 <= 1.0:
                        if pred is None or pred(x, y, z):
                            self.put(x, y, z, rgb(x, y, z) if callable(rgb) else rgb)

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

        main = chunk(
            b"MAIN",
            children=chunk(b"SIZE", struct.pack("<iii", *self.size))
            + chunk(b"XYZI", struct.pack("<I", len(self.voxels)) + bytes(payload))
            + chunk(b"RGBA", b"".join(bytes(c) for c in palette)),
        )
        path.write_bytes(b"VOX " + struct.pack("<I", 150) + main)


def indexed_png(w, h, palette, pixels):
    def chunk(name, data):
        return name + struct.pack(">I", len(data)) + data + struct.pack(
            ">I", zlib.crc32(name + data) & 0xFFFFFFFF
        )

    raw = b"".join(
        b"\x00" + bytes(pixels[y * w:(y + 1) * w]) for y in range(h)
    )
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 3, 0, 0, 0))
        + chunk(b"PLTE", b"".join(bytes(c) for c in palette))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


# ---------------------------------------------------------------------------
# Parsing realm tables
# ---------------------------------------------------------------------------


def parse_realm_content():
    text = REALM_CONTENT.read_text(encoding="utf-8")
    bosses = BOSSES.read_text(encoding="utf-8")

    # Realm order and mob const mapping from bosses.rs REALMS.
    realms_region = bosses[bosses.index("pub const REALMS"):]
    realm_pairs = re.findall(
        r'id: "([^"]+)",\s*\n\s*name: [^,]+,\s*\n\s*tier: ([^,]+),.*?'
        r'mobs: &crate::realm_content::(\w+)_MOBS',
        realms_region,
        re.S,
    )
    const_to_realm = {const: rid for rid, _tier, const in realm_pairs}
    realm_order = [rid for rid, _tier, _const in realm_pairs]
    assert set(realm_order) == set(REALMS), (realm_order, list(REALMS))
    REALM_ORDER[:] = realm_order

    mobs = []
    for const, rid in const_to_realm.items():
        m = re.search(
            rf"pub const {const}_MOBS: \[RealmMobDef; 20\] = \[(.*?)\n\];", text, re.S
        )
        assert m, f"missing {const}_MOBS"
        rows = re.findall(
            r'id: "([^"]+)",\s*\n\s*name: "([^"]+)",\s*\n\s*entity_config: "([^"]+)",\s*\n\s*'
            r"level: ([^,]+),\s*\n\s*roam_radius: ([^,]+),\s*\n\s*aggro_radius: ([^,]+),\s*\n\s*"
            r"scale: ([^,]+),",
            m.group(1),
        )
        assert len(rows) == 20, (const, len(rows))
        for i, row in enumerate(rows):
            mobs.append({
                "id": row[0], "name": row[1], "entity_config": row[2],
                "level": float(row[3]), "scale": float(row[6]),
                "realm": rid, "index": i,
            })
    assert len(mobs) == 200, len(mobs)

    ores = []
    for m in re.finditer(
        r"RealmOreDef \{\s*\n\s*id: \"([^\"]+)\",\s*\n\s*name: \"([^\"]+)\",\s*\n\s*"
        r"description: \"([^\"]*)\",\s*\n\s*realm: \"([^\"]+)\",\s*\n\s*tier: ([^,]+),\s*\n\s*"
        r"base_item: \"([^\"]+)\",\s*\n\s*colour: \[([^\]]+)\],",
        text,
    ):
        ores.append({
            "id": m.group(1), "name": m.group(2), "description": m.group(3),
            "realm": m.group(4), "tier": int(m.group(5)), "base_item": m.group(6),
            "colour": tuple(int(x.strip()) for x in m.group(7).split(",")),
        })
    assert len(ores) == 80, len(ores)

    # Map display realm names to realm ids.
    display_to_id = {}
    for rid in realm_order:
        display_to_id[REALMS[rid][0]] = rid
    for o in ores:
        assert o["realm"] in display_to_id, o["realm"]
        o["realm_id"] = display_to_id[o["realm"]]

    weapons = []
    for m in re.finditer(
        r"RealmWeaponDef \{\s*\n\s*id: \"([^\"]+)\",\s*\n\s*name: \"([^\"]+)\",\s*\n\s*"
        r"description: \"([^\"]*)\",\s*\n\s*realm: \"([^\"]+)\",\s*\n\s*kind: ToolKind::([^,]+),\s*\n\s*"
        r"quality: \"([^\"]+)\",",
        text,
    ):
        weapons.append({
            "id": m.group(1), "name": m.group(2), "description": m.group(3),
            "realm": m.group(4), "realm_id": display_to_id[m.group(4)],
            "kind": m.group(5), "quality": m.group(6),
        })
    assert len(weapons) == 200, len(weapons)
    return mobs, ores, weapons


# ---------------------------------------------------------------------------
# Mob models and textures
# ---------------------------------------------------------------------------


def mob_palette(rid, mob_id, index):
    base, light, dark, accent, glow, cloth, metal, extra = REALMS[rid][2]
    amount = 26
    return {
        "base": vary(base, mob_id, amount),
        "light": vary(light, mob_id + "l", amount),
        "dark": vary(dark, mob_id + "d", amount),
        "accent": vary(accent, mob_id + "a", amount),
        "glow": vary(glow, mob_id + "g", 16),
        "cloth": vary(cloth, mob_id + "c", amount),
        "metal": vary(metal, mob_id + "m", amount),
        "extra": vary(extra, mob_id + "e", amount),
        "seed": index,
    }


def add_dress(v: Vox, dress: str, p: dict, cx: int, top: int, front: int):
    c = p["accent"]
    g = p["glow"]
    m = p["metal"]
    cl = p["cloth"]
    if dress == "antler_crown":
        v.box(cx - 5, cx - 3, top - 4, top - 2, front + 1, front + 3, c)
        v.box(cx + 3, cx + 5, top - 4, top - 2, front + 1, front + 3, c)
        v.box(cx - 4, cx - 3, top - 6, top - 4, front + 1, front + 2, g)
        v.box(cx + 3, cx + 4, top - 6, top - 4, front + 1, front + 2, g)
    elif dress == "war_mantle":
        v.box(cx - 6, cx + 6, top + 2, top + 5, front - 1, front + 3, cl)
        v.box(cx - 4, cx + 4, top + 1, top + 2, front, front + 4, c)
        v.box(cx - 2, cx + 2, top, top + 1, front + 1, front + 3, m)
    elif dress == "blade_arm":
        v.box(cx + 5, cx + 7, top + 3, top + 12, front + 1, front + 3, m)
        v.box(cx + 6, cx + 7, top + 10, top + 14, front + 1, front + 2, g)
        v.box(cx + 5, cx + 8, top + 5, top + 6, front, front + 4, c)
    elif dress == "great_shield":
        v.box(cx - 8, cx - 4, top + 4, top + 12, front + 1, front + 3, m)
        v.box(cx - 7, cx - 5, top + 6, top + 10, front + 2, front + 4, c)
        v.box(cx - 6, cx - 5, top + 7, top + 9, front + 3, front + 5, g)
    elif dress == "spine_ridge":
        for i in range(4):
            v.box(cx - 1, cx + 1, top + 2 + i * 2, top + 4 + i * 2, front - 3 - i // 2,
                  front - 1 - i // 2, c)
            v.put(cx, top + 4 + i * 2, front - 4 - i // 2, g)
    elif dress == "gilded_crest":
        v.box(cx - 3, cx + 3, top - 3, top - 1, front + 1, front + 3, g)
        v.box(cx - 1, cx + 2, top - 5, top - 3, front + 2, front + 3, m)
        v.box(cx - 8, cx - 5, top + 4, top + 8, front + 1, front + 3, g)
        v.box(cx + 5, cx + 8, top + 4, top + 8, front + 1, front + 3, g)
    elif dress == "tattered_cloak":
        v.box(cx - 6, cx + 6, top + 2, top + 14, front - 4, front - 2, cl)
        for x in range(cx - 6, cx + 6, 2):
            v.put(x, top + 12, front - 4, p["dark"])
            v.put(x + 1, top + 13, front - 4, p["dark"])
    elif dress == "twin_horns":
        v.box(cx - 5, cx - 3, top - 3, top - 1, front + 1, front + 3, c)
        v.box(cx + 3, cx + 5, top - 3, top - 1, front + 1, front + 3, c)
        v.box(cx - 6, cx - 4, top - 5, top - 3, front + 2, front + 3, g)
        v.box(cx + 4, cx + 6, top - 5, top - 3, front + 2, front + 3, g)
    elif dress == "spell_focus":
        v.box(cx + 6, cx + 7, top + 2, top + 14, front + 2, front + 3, cl)
        v.ellipsoid(cx + 6.5, top + 15, front + 2.5, 2.2, 2.2, 2.2, g)
        v.put(cx + 6, top + 15, front + 2, p["light"])
    elif dress == "war_banner":
        v.box(cx - 8, cx - 7, top - 2, top + 14, front - 3, front - 2, m)
        v.box(cx - 14, cx - 8, top, top + 8, front - 3, front - 2, c)
        v.box(cx - 12, cx - 10, top + 3, top + 5, front - 3, front - 2, g)
    elif dress == "crystal_growth":
        for dx, dz, h in ((-6, 2, 5), (5, 2, 6), (-3, -2, 4), (3, -2, 5)):
            v.box(cx + dx, cx + dx + 2, top + 2, top + 2 + h, front + dz, front + dz + 2, c)
            v.put(cx + dx, top + 2 + h, front + dz, g)
    elif dress == "ember_core":
        v.box(cx - 2, cx + 2, top + 6, top + 10, front + 2, front + 4, g)
        v.box(cx - 3, cx + 3, top + 7, top + 9, front + 3, front + 4, c)
        v.put(cx, top + 8, front + 4, (255, 240, 180))
    elif dress == "bone_mask":
        v.box(cx - 3, cx + 3, top + 1, top + 5, front + 2, front + 4, p["light"])
        v.put(cx - 2, top + 3, front + 4, p["dark"])
        v.put(cx + 2, top + 3, front + 4, p["dark"])
        v.put(cx, top + 2, front + 4, p["dark"])
    elif dress == "storm_fins":
        v.box(cx - 9, cx - 5, top + 4, top + 8, front - 1, front + 1, c)
        v.box(cx + 4, cx + 8, top + 4, top + 8, front - 1, front + 1, c)
        v.box(cx - 1, cx + 1, top - 6, top - 1, front - 1, front + 1, g)
    elif dress == "root_armour":
        for x in (cx - 5, cx - 2, cx + 2, cx + 5):
            v.box(x, x + 1, top + 2, top + 10, front + 1, front + 3, p["dark"])
            v.put(x, top + 10, front + 1, c)
        v.box(cx - 6, cx + 6, top + 11, top + 13, front + 1, front + 3, c)
    elif dress == "star_shards":
        for dx, dy, dz in ((-7, 4, 2), (6, 3, 2), (-4, 8, 1), (4, 8, 1), (0, 12, 2)):
            v.box(cx + dx, cx + dx + 1, top + 2 + dy, top + 6 + dy, front + dz, front + dz + 1, g)
    elif dress == "void_tendrils":
        for dx in (-5, -2, 2, 5):
            for k in range(4):
                v.put(cx + dx + (k % 2), top + 3 + k * 2, front + 2 + k // 2, g if k % 2 else p["dark"])
    elif dress == "royal_harness":
        v.box(cx - 5, cx + 5, top + 5, top + 7, front + 1, front + 3, g)
        v.box(cx - 1, cx + 1, top + 4, top + 7, front + 2, front + 4, c)
        v.box(cx - 5, cx + 5, top + 10, top + 12, front + 1, front + 3, m)
    elif dress == "hunter_totem":
        v.box(cx - 7, cx - 6, top + 3, top + 13, front - 2, front - 1, cl)
        v.box(cx - 9, cx - 4, top + 11, top + 14, front - 2, front - 1, c)
        v.put(cx - 8, top + 13, front - 2, g)
    elif dress == "ancient_plate":
        v.box(cx - 5, cx + 5, top + 3, top + 9, front + 1, front + 3, m)
        v.box(cx - 4, cx + 4, top + 4, top + 5, front + 2, front + 4, g)
        v.box(cx - 4, cx + 4, top + 7, top + 8, front + 2, front + 4, c)


def mob_model(mob):
    rid = mob["realm"]
    fam = REALMS[rid][1]
    arch = FAMILY_ARCHETYPE[fam]
    p = mob_palette(rid, mob["id"], mob["index"])
    base, light, dark, accent = p["base"], p["light"], p["dark"], p["accent"]
    cloth, metal, glow, extra = p["cloth"], p["metal"], p["glow"], p["extra"]
    dress = DRESSES[(mob["index"] + seed_int(mob["id"], 20)) % 20]
    v = Vox(28, 22, 30)
    cx, cy = 14, 12

    if arch in ("biped", "brute", "knight", "winged", "finned", "horror"):
        leg_h = {"brute": 5, "knight": 7, "horror": 4}.get(arch, 6)
        body_w = {"brute": 10, "knight": 8, "horror": 9}.get(arch, 7)
        body_h = {"brute": 10, "knight": 11, "horror": 9}.get(arch, 9)
        # Legs
        for lx in (cx - body_w // 2, cx + body_w // 2 - 2):
            v.box(lx, lx + 2, 1, 1 + leg_h, cy - 2, cy + 2, dark)
            v.box(lx, lx + 3, 1, 2, cy - 3, cy + 3, metal)
        # Torso
        torso0 = 1 + leg_h
        v.box(cx - body_w // 2, cx + body_w // 2, torso0, torso0 + body_h, cy - 3, cy + 3, base)
        v.box(cx - body_w // 2 + 1, cx + body_w // 2 - 1, torso0 + 2, torso0 + 5,
              cy + 3, cy + 4, accent)
        # Arms
        arm_y0 = torso0 + body_h - 6
        arm_y1 = torso0 + body_h - 1
        v.box(cx - body_w // 2 - 3, cx - body_w // 2, arm_y0, arm_y1 + 1, cy - 1, cy + 2, base)
        v.box(cx + body_w // 2, cx + body_w // 2 + 3, arm_y0, arm_y1 + 1, cy - 1, cy + 2, base)
        v.box(cx - body_w // 2 - 3, cx - body_w // 2, arm_y0 - 2, arm_y0, cy - 1, cy + 2, extra)
        v.box(cx + body_w // 2, cx + body_w // 2 + 3, arm_y0 - 2, arm_y0, cy - 1, cy + 2, extra)
        # Head / neck
        head_y = torso0 + body_h
        v.box(cx - 2, cx + 2, head_y, head_y + 2, cy - 1, cy + 2, dark)
        v.ellipsoid(cx, head_y + 4, cy, 3.4, 3.2, 3.2, base)
        # Eyes glowing.
        v.put(cx - 2, head_y + 5, cy + 3, glow)
        v.put(cx + 2, head_y + 5, cy + 3, glow)
        top = head_y + 2
        front = cy + 3
        if arch == "winged":
            for side in (-1, 1):
                x0 = cx + side * 4
                x1 = cx + side * 10
                xa, xb = min(x0, x1), max(x0, x1)
                v.box(xa, xb, torso0 + 3, torso0 + 9, cy - 5, cy - 3, extra)
                v.box(xa, xb, torso0 + 1, torso0 + 3, cy - 4, cy - 3, light)
        if arch == "finned":
            v.box(cx - 1, cx + 1, torso0 + 2, torso0 + body_h, cy - 6, cy - 3, accent)
            v.box(cx - 6, cx + 6, torso0 + body_h - 2, torso0 + body_h, cy - 4, cy - 3, light)
        if arch == "horror":
            v.box(cx - body_w // 2, cx + body_w // 2, torso0, torso0 + 3, cy - 5, cy - 3, dark)
            v.box(cx - 4, cx + 4, torso0 + body_h, torso0 + body_h + 2, cy - 2, cy + 2, dark)
        if arch == "knight":
            v.box(cx - 4, cx + 4, torso0 + 1, torso0 + body_h, cy + 3, cy + 5, metal)
            v.box(cx - 2, cx + 2, torso0 + 4, torso0 + 6, cy + 4, cy + 5, glow)
        add_dress(v, dress, p, cx, top, front)
    elif arch in ("quadruped", "crystal"):
        body_y = 7 if arch == "quadruped" else 8
        body_len = 14
        v.ellipsoid(cx, body_y + 4, cy, body_len / 2, 4.5, 4.0, base)
        # Legs
        for lx in (cx - 5, cx - 2, cx + 2, cx + 5):
            v.box(lx, lx + 2, 1, body_y + 2, cy - 3, cy - 1, dark)
            v.box(lx, lx + 2, 1, body_y + 2, cy + 1, cy + 3, dark)
            v.box(lx, lx + 2, 1, 2, cy - 3, cy + 3, metal)
        # Neck/head
        v.box(cx + 5, cx + 8, body_y + 3, body_y + 9, cy - 2, cy + 2, base)
        v.ellipsoid(cx + 10, body_y + 9, cy, 3.6, 3.0, 3.2, base)
        v.put(cx + 12, body_y + 10, cy + 2, glow)
        v.put(cx + 12, body_y + 10, cy - 2, glow)
        # Tail
        v.box(cx - 9, cx - 5, body_y + 2, body_y + 5, cy - 1, cy + 1, extra)
        v.box(cx - 12, cx - 9, body_y + 4, body_y + 7, cy - 1, cy + 1, accent)
        top = body_y + 9
        front = cy + 3
        if arch == "crystal":
            for dx, dz, h in ((-4, 0, 5), (0, 0, 7), (4, 0, 5), (-2, 2, 4), (2, -2, 4)):
                v.box(cx + dx, cx + dx + 2, body_y + 7, body_y + 7 + h, cy + dz - 1, cy + dz + 1,
                      light if h < 6 else glow)
            v.box(cx + 8, cx + 10, body_y + 11, body_y + 14, cy - 1, cy + 1, glow)
        add_dress(v, dress, p, cx, top, front)
    elif arch == "golem":
        # Blocky stone body with magma core.
        v.box(cx - 6, cx + 6, 1, 8, cy - 4, cy + 4, dark)
        v.box(cx - 5, cx + 5, 8, 17, cy - 5, cy + 5, base)
        v.box(cx - 8, cx - 5, 9, 18, cy - 3, cy + 3, base)
        v.box(cx + 5, cx + 8, 9, 18, cy - 3, cy + 3, base)
        v.box(cx - 2, cx + 2, 10, 15, cy + 5, cy + 7, glow)
        v.box(cx - 3, cx + 3, 17, 21, cy - 3, cy + 3, base)
        v.put(cx - 2, 19, cy + 3, glow)
        v.put(cx + 2, 19, cy + 3, glow)
        for dx, dz in ((-4, 2), (3, -3), (1, 3)):
            v.box(cx + dx, cx + dx + 2, 12, 16, cy + dz, cy + dz + 1, extra)
        top = 17
        front = cy + 5
        add_dress(v, dress, p, cx, top, front)
    else:  # insect
        v.ellipsoid(cx - 2, 8, cy, 6.5, 4.0, 4.5, base)
        v.ellipsoid(cx - 7, 9, cy, 4.0, 3.5, 3.8, extra)
        v.ellipsoid(cx + 5, 10, cy, 3.2, 3.0, 3.0, dark)
        for i, lx in enumerate((-8, -4, 0, 4)):
            for side in (-1, 1):
                v.box(lx, lx + 1, 1, 6, cy + side * 4, cy + side * 6, dark)
        # Mandibles and antennae
        for side in (-1, 1):
            v.box(cx + 8, cx + 10, 8, 10, cy + side * 2, cy + side * 3, light)
            v.box(cx + 5, cx + 6, 13, 18, cy + side * 2, cy + side * 3, glow)
        for dx in (-2, 2, 5):
            v.box(cx + dx, cx + dx + 1, 11, 15, cy - 1, cy + 1, accent)
        top = 12
        front = cy + 3
        add_dress(v, dress, p, cx, top, front)

    # Guarantee a unique silhouette marker per mob.
    marker = (seed_int(mob["id"] + "m", 7), seed_int(mob["id"] + "n", 5))
    v.put(1 + marker[0], 1, 1 + marker[1], accent)
    v.put(2 + marker[0], 2, 2 + marker[1], glow)
    return v, dress, p


def make_mob_texture(mob, dress, palette):
    rid = mob["realm"]
    base, light, dark, accent, glow, cloth, metal, extra = REALMS[rid][2]
    colors = [
        palette["base"], palette["dark"], palette["light"], palette["accent"],
        palette["glow"], palette["cloth"], palette["metal"], palette["extra"],
    ]
    # 16x16 indexed palette pattern, biased by mob/dress hash.
    h = hashlib.md5((mob["id"] + dress).encode()).digest()
    pixels = []
    for y in range(16):
        for x in range(16):
            n = (x * 7 + y * 11 + h[(x + y) % 16]) % 16
            idx = 0 if n < 6 else 1 if n < 9 else 2 if n < 11 else 3 if n < 13 else 4 if n < 14 else 5 if n < 15 else 6
            if (x + y) % 8 == 0:
                idx = 7
            pixels.append(idx)
    return indexed_png(16, 16, colors, pixels)


# ---------------------------------------------------------------------------
# Item icon and held models
# ---------------------------------------------------------------------------


def item_palette(realm_id, item_id, category):
    p = REALMS[realm_id][2]
    base, light, dark, accent, glow, cloth, metal, extra = p
    return {
        "base": vary(base, item_id + "b", 30),
        "light": vary(light, item_id + "l", 26),
        "dark": vary(dark, item_id + "d", 26),
        "accent": vary(accent, item_id + "a", 30),
        "glow": vary(glow, item_id + "g", 20),
        "cloth": vary(cloth, item_id + "c", 28),
        "metal": vary(metal, item_id + "m", 24),
        "extra": vary(extra, item_id + "e", 30),
        "cat": category,
        "hash": seed_int(item_id + category, 10000),
    }


def ensure_unique(v: Vox, item_id: str):
    h = hashlib.md5(item_id.encode()).digest()
    v.put(0, 0, 0, (max(1, h[0]), max(1, h[1]), max(1, h[2])))
    v.put(1, 0, 0, (max(1, h[3]), max(1, h[4]), max(1, h[5])))


def weapon_vox(kind: str, p: dict, held=False):
    scale = 1 if held else 1
    W, H, D = (10, 24, 8) if held else (14, 20, 10)
    v = Vox(W, H, D)
    cx, cy = W // 2, D // 2
    metal, light, base, dark = p["metal"], p["light"], p["base"], p["dark"]
    accent, glow, cloth = p["accent"], p["glow"], p["cloth"]
    if kind in ("Sword", "Dagger", "Spear"):
        h = 14 if kind != "Dagger" else 8
        if kind == "Dagger":
            h = 10
        # grip
        v.box(cx - 1, cx + 1, 1, 5, cy - 1, cy + 1, cloth)
        v.box(cx - 3, cx + 3, 5, 6, cy - 1, cy + 1, glow)
        if kind == "Spear":
            v.box(cx - 1, cx + 1, 5, H - 4, cy - 1, cy + 1, p["extra"])
            v.box(cx - 2, cx + 2, H - 5, H - 1, cy - 1, cy + 1, metal)
            v.box(cx - 1, cx + 1, H - 2, H, cy - 1, cy + 1, light)
        else:
            v.box(cx - 2, cx + 2, 6, 7 + h, cy - 1, cy + 1, metal)
            v.box(cx - 1, cx + 1, 7, 7 + h, cy, cy + 1, light)
            v.box(cx - 3, cx + 3, 6, 7, cy - 1, cy + 1, accent)
            for yy in range(8, 7 + h, 3):
                v.put(cx - 2, yy, cy, glow)
                v.put(cx + 1, yy, cy, glow)
    elif kind in ("Axe", "Hammer"):
        v.box(cx - 1, cx + 1, 1, H - 3, cy - 1, cy + 1, p["extra"])
        v.box(cx - 1, cx + 1, 1, 4, cy - 1, cy + 1, cloth)
        if kind == "Axe":
            v.box(cx - 6, cx + 4, H - 8, H - 3, cy - 1, cy + 1, metal)
            v.box(cx - 6, cx - 3, H - 9, H - 2, cy - 1, cy + 1, light)
            v.box(cx + 2, cx + 5, H - 8, H - 4, cy - 1, cy + 1, accent)
        else:
            v.box(cx - 4, cx + 4, H - 8, H - 3, cy - 2, cy + 2, metal)
            v.box(cx - 3, cx + 3, H - 7, H - 4, cy - 2, cy + 1, light)
            v.box(cx - 1, cx + 1, H - 6, H - 5, cy - 2, cy + 2, glow)
    elif kind == "Bow":
        for y in range(2, H - 2):
            x = cx - 1 + int(2 * math.sin((y - 2) / (H - 4) * math.pi))
            v.box(x, x + 2, y, y + 1, cy - 1, cy + 1, p["extra"])
        v.box(cx, cx + 1, 2, H - 2, cy, cy + 1, light)
        v.box(cx - 2, cx + 2, 5, 6, cy - 1, cy + 1, accent)
        v.box(cx - 2, cx + 2, H - 7, H - 6, cy - 1, cy + 1, accent)
        v.put(cx, H - 3, cy, glow)
        v.put(cx, 2, cy, glow)
    elif kind in ("Staff", "Sceptre", "Farming"):
        v.box(cx - 1, cx + 1, 1, H - 4, cy - 1, cy + 1, p["extra"])
        v.box(cx - 1, cx + 1, 1, 4, cy - 1, cy + 1, cloth)
        if kind == "Farming":
            # Hoe / rake style head.
            v.box(cx - 1, cx + 5, H - 5, H - 3, cy - 1, cy + 1, metal)
            v.box(cx + 4, cx + 6, H - 6, H - 2, cy - 1, cy + 1, light)
            v.put(cx + 5, H - 4, cy, glow)
        elif kind == "Sceptre":
            v.box(cx - 2, cx + 2, H - 6, H - 2, cy - 1, cy + 1, metal)
            v.box(cx - 1, cx + 1, H - 7, H - 3, cy - 1, cy + 1, glow)
            v.box(cx - 3, cx + 3, H - 5, H - 4, cy - 1, cy + 1, accent)
        else:
            v.ellipsoid(cx, H - 4, cy, 2.8, 2.8, 2.4, glow)
            v.box(cx - 3, cx + 3, H - 6, H - 5, cy - 1, cy + 1, accent)
            v.put(cx, H - 2, cy, light)
    elif kind == "Shield":
        v.box(cx - 5, cx + 5, 3, H - 3, cy - 1, cy + 2, metal)
        v.box(cx - 4, cx + 4, 4, H - 4, cy, cy + 2, base)
        v.box(cx - 2, cx + 2, 7, H - 7, cy, cy + 3, accent)
        v.box(cx - 6, cx - 4, 6, H - 6, cy - 1, cy + 1, light)
        v.box(cx + 4, cx + 6, 6, H - 6, cy - 1, cy + 1, light)
        v.put(cx, 10, cy + 2, glow)
    elif kind in ("Pick", "Shovel"):
        v.box(cx - 1, cx + 1, 1, H - 4, cy - 1, cy + 1, p["extra"])
        v.box(cx - 1, cx + 1, 1, 4, cy - 1, cy + 1, cloth)
        if kind == "Pick":
            v.box(cx - 6, cx + 6, H - 6, H - 4, cy - 1, cy + 1, metal)
            v.box(cx - 7, cx - 4, H - 7, H - 3, cy - 1, cy + 1, light)
            v.box(cx + 4, cx + 7, H - 7, H - 3, cy - 1, cy + 1, light)
            v.put(cx, H - 5, cy, glow)
        else:
            v.box(cx - 4, cx + 4, 2, 8, cy - 1, cy + 1, metal)
            v.box(cx - 3, cx + 3, 3, 7, cy, cy + 1, light)
            v.box(cx - 1, cx + 1, 8, H - 2, cy - 1, cy + 1, p["extra"])
            v.put(cx, 5, cy + 1, glow)
    else:
        v.box(cx - 2, cx + 2, 2, H - 2, cy - 1, cy + 1, metal)
        v.box(cx - 1, cx + 1, 4, H - 4, cy, cy + 1, accent)
    ensure_unique(v, p.get("id", "weapon") + kind)
    return v


def icon_vox(category: str, id: str, realm_id: str, kind: str | None = None):
    p = item_palette(realm_id, id, category)
    p["id"] = id
    base, light, dark, accent, glow = p["base"], p["light"], p["dark"], p["accent"], p["glow"]
    cloth, metal, extra = p["cloth"], p["metal"], p["extra"]
    if category == "weapon" or category == "tool":
        v = weapon_vox(kind or "Sword", p, held=False)
        ensure_unique(v, id)
        return v
    if category == "ore":
        v = Vox(16, 14, 14)
        v.ellipsoid(8, 6, 7, 6.0, 4.8, 5.2, dark)
        v.ellipsoid(7, 8, 7, 5.0, 3.8, 4.4, base)
        for dx, dz, s in ((-3, 2, 2), (2, 1, 3), (0, -3, 2)):
            v.box(8 + dx, 9 + dx, 8, 11, 7 + dz, 8 + dz, accent)
            v.box(8 + dx, 9 + dx, 10, 11, 7 + dz, 8 + dz, glow)
        for i in range(4):
            v.put(4 + i * 2, 4 + (i % 2), 4 + i, light)
    elif category == "bar":
        v = Vox(18, 10, 12)
        for i in range(3):
            z = 2 + i * 3
            v.box(3, 15, 2, 7, z, z + 3, metal)
            v.box(4, 14, 7, 8, z + 1, z + 2, light)
            v.box(5, 12, 3, 4, z + 1, z + 2, accent)
        v.box(6, 11, 7, 9, 5, 7, glow)
    elif category == "armor":
        v = Vox(16, 18, 12)
        if kind in ("Head",):
            v.ellipsoid(8, 9, 6, 5.5, 5.0, 5.0, metal)
            v.box(5, 11, 7, 10, 9, 11, dark)
            v.box(5, 11, 10, 12, 8, 10, accent)
            v.box(8, 9, 12, 16, 8, 10, glow)
        elif kind in ("Chest",):
            v.box(3, 13, 3, 14, 3, 9, metal)
            v.box(5, 11, 5, 12, 6, 10, base)
            v.box(7, 9, 7, 10, 8, 11, glow)
            v.box(2, 14, 12, 15, 4, 9, accent)
        elif kind in ("Shoulder",):
            for sx in (1, 9):
                v.ellipsoid(sx + 3, 9, 6, 4.0, 3.5, 4.5, metal)
                v.box(sx + 1, sx + 5, 11, 13, 5, 8, accent)
            v.box(5, 11, 4, 11, 4, 8, base)
            v.box(7, 9, 8, 10, 7, 9, glow)
        elif kind in ("Hand",):
            v.box(4, 12, 4, 13, 4, 9, metal)
            for x in (5, 7, 9):
                v.box(x, x + 1, 12, 15, 4, 8, light)
            v.box(4, 12, 8, 10, 5, 10, accent)
        elif kind in ("Pants",):
            v.box(4, 12, 8, 15, 4, 9, base)
            v.box(3, 7, 2, 9, 4, 8, metal)
            v.box(9, 13, 2, 9, 4, 8, metal)
            v.box(7, 9, 9, 14, 7, 10, accent)
        else:  # Foot
            v.box(3, 13, 2, 7, 2, 10, metal)
            v.box(4, 12, 7, 10, 2, 7, base)
            v.box(4, 12, 3, 5, 8, 11, accent)
            v.box(7, 9, 8, 11, 5, 8, glow)
    elif category == "trinket":
        v = Vox(16, 16, 10)
        if kind == "Ring":
            for a in range(0, 360, 20):
                x = 8 + int(4.5 * math.cos(math.radians(a)))
                y = 8 + int(4.5 * math.sin(math.radians(a)))
                v.box(x, x + 2, y, y + 2, 4, 6, metal)
            v.box(7, 9, 11, 14, 4, 7, accent)
            v.put(8, 13, 7, glow)
        elif kind == "Neck":
            for i in range(-5, 6):
                y = 10 - int((25 - i * i) / 6)
                v.box(8 + i, 9 + i, max(2, y), max(4, y + 2), 4, 6, metal)
            v.ellipsoid(8, 4, 5, 2.2, 2.6, 2.0, accent)
            v.put(8, 4, 7, glow)
        else:  # Cloak
            v.box(3, 13, 9, 15, 4, 7, cloth)
            v.box(4, 12, 3, 10, 4, 7, cloth)
            v.box(7, 9, 3, 15, 5, 8, accent)
            v.box(5, 11, 11, 13, 4, 8, metal)
            v.put(8, 12, 8, glow)
    else:  # node
        v = Vox(16, 16, 16)
        v.ellipsoid(8, 4, 8, 6.0, 3.2, 5.5, dark)
        v.ellipsoid(7, 5, 8, 4.5, 2.5, 4.2, base)
        for dx, dz, h in ((-4, 0, 5), (2, 2, 8), (0, -2, 6), (4, -1, 4)):
            v.box(8 + dx, 10 + dx, 5, 6 + h, 8 + dz, 10 + dz, accent)
            v.box(8 + dx, 9 + dx, 5 + h, 7 + h, 8 + dz, 9 + dz, glow)
            v.put(8 + dx, 6 + h, 8 + dz, light)
    ensure_unique(v, id)
    return v


def held_vox(kind: str, id: str, realm_id: str):
    p = item_palette(realm_id, id, "weapon")
    p["id"] = id
    v = weapon_vox(kind, p, held=True)
    ensure_unique(v, id + "held")
    return v


# ---------------------------------------------------------------------------
# Effects, animations, manifests, localization
# ---------------------------------------------------------------------------


def make_effect_vox(kind: str, damage: str | None):
    if kind == "pickup":
        c = (250, 222, 112)
        v = Vox(16, 16, 16)
        for a in range(0, 360, 45):
            x = 8 + int(5 * math.cos(math.radians(a)))
            y = 8 + int(5 * math.sin(math.radians(a)))
            v.put(x, y, 8, c)
            v.put(8, 8, 5 + (a // 45) % 6, c)
        v.ellipsoid(8, 8, 8, 2.5, 2.5, 2.5, (255, 246, 196))
        v.put(8, 8, 8, (255, 255, 255))
        v.put(4, 4, 10, (190, 255, 190))
        v.put(12, 12, 13, (190, 230, 255))
        return v
    c = DAMAGE_COLOURS[damage]
    light = mix(c, (255, 255, 255), 0.55)
    dark = mix(c, (20, 16, 24), 0.55)
    v = Vox(16, 16, 16)
    if kind == "hit":
        v.ellipsoid(8, 8, 8, 4.0, 2.4, 2.4, c)
        for a in range(0, 360, 45):
            x = 8 + int(6 * math.cos(math.radians(a)))
            y = 8 + int(6 * math.sin(math.radians(a)))
            v.put(x, y, 8, light)
            v.put(8, 8, max(1, min(14, 8 + (a // 45) - 4)), dark)
        v.ellipsoid(8, 8, 8, 2.0, 2.0, 2.0, light)
    else:  # death
        v.ellipsoid(8, 4, 8, 5.5, 2.0, 5.5, dark)
        v.ellipsoid(8, 9, 8, 4.0, 2.4, 4.0, c)
        for i in range(6):
            x = 2 + i * 2
            v.box(x, x + 2, 11 + (i % 2), 13 + (i % 2), 5 + (i % 3), 7 + (i % 3), light)
            v.put(8, 14 - (i % 2), 3 + i, c)
        v.put(8, 8, 8, light)
    return v


def animation_set(family: str, archetype: str, index: int):
    base = index * 0.1
    motions = {
        "idle": (2.4, True, [
            (0.0, 0.0, 0.0, 0.0), (0.6, 0.5, 1.5, 1.0), (1.2, -0.3, 0.0, -0.5),
            (1.8, 0.5, -1.5, 1.0), (2.4, 0.0, 0.0, 0.0),
        ]),
        "walk": (0.9, True, [
            (0.0, 0.0, 0.0, 0.0), (0.225, 1.2, 4.0, 2.0), (0.45, 0.0, 0.0, 0.0),
            (0.675, -1.2, -4.0, -2.0), (0.9, 0.0, 0.0, 0.0),
        ]),
        "attack": (0.65, False, [
            (0.0, 0.0, 0.0, 0.0), (0.18, 0.8, -18.0 - base, 4.0),
            (0.34, -1.4, 26.0 + base, -6.0), (0.52, 0.4, 8.0, 2.0), (0.65, 0.0, 0.0, 0.0),
        ]),
        "death": (1.3, False, [
            (0.0, 0.0, 0.0, 0.0), (0.35, -0.4, -8.0, -4.0),
            (0.8, -1.2, -34.0 - base, 10.0), (1.1, -2.0, -72.0 - base, 18.0),
            (1.3, -2.4, -88.0 - base, 20.0),
        ]),
    }
    lines = [
        f"// Generated realm mob animation set for family: {family} ({archetype})",
        "(",
        f'    family: "{family}",',
        f'    archetype: "{archetype}",',
        "    clips: [",
    ]
    bone = {"quadruped": "root", "insect": "thorax", "golem": "core"}.get(archetype, "root")
    for clip, (duration, looped, keys) in motions.items():
        lines += [
            "        (",
            f'            clip: "{clip}",',
            f"            duration: {duration},",
            f"            looped: {'true' if looped else 'false'},",
            "            keyframes: [",
        ]
        for t, forward, tilt, bounce in keys:
            lines += [
                "                (",
                f"                    time: {t},",
                f'                    bone: "{bone}",',
                f"                    offset: ({round(forward, 3)}, {round(bounce, 3)}, {round(tilt * 0.02, 3)}),",
                f"                    rotation: ({round(tilt, 2)}, 0.0, 0.0),",
                "                    scale: (1.0, 1.0, 1.0),",
                "                ),",
            ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    return "\n".join(lines)


def insert_block(text: str, start_marker: str, end_marker: str, lines: list[str], anchor_close: str):
    # Remove all earlier copies of our own marker block (handles concurrent edits
    # from other chats that may have re-indented or duplicated the block).
    start_re = re.compile(r"(?m)^\s*" + re.escape(start_marker.strip()) + r"\s*$")
    end_re = re.compile(r"(?m)^\s*" + re.escape(end_marker.strip()) + r"\s*$")
    while True:
        m = start_re.search(text)
        if not m:
            break
        e = end_re.search(text, m.end())
        if not e:
            break
        text = text[:m.start()] + text[e.end():]
        text = text.replace("\n\n\n", "\n\n")
    idx = text.rstrip().rfind(anchor_close)
    assert idx >= 0, f"closing anchor {anchor_close!r} not found"
    # Keep the requested indentation from the marker strings.
    block = "\n".join([start_marker] + lines + [end_marker])
    return text[:idx] + "\n" + block + text[idx:]

def ron_str(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"')


def main():
    mobs, ores, weapons = parse_realm_content()
    print(f"Parsed {len(mobs)} mobs, {len(ores)} ores, {len(weapons)} weapons/tools")

    ART.mkdir(parents=True, exist_ok=True)
    (ART / "animations").mkdir(parents=True, exist_ok=True)
    ITEMS.mkdir(parents=True, exist_ok=True)

    # ---- animated look families
    for rid in REALM_ORDER:
        fam = REALMS[rid][1]
        arch = FAMILY_ARCHETYPE[fam]
        (ART / "animations" / f"{fam}.ron").write_text(
            animation_set(fam, arch, REALM_ORDER.index(rid)), encoding="utf-8", newline="\n"
        )

    # ---- mobs: model, texture, manifest
    mob_entries = []
    for mob in mobs:
        rid = mob["realm"]
        fam = REALMS[rid][1]
        v, dress, palette = mob_model(mob)
        model_rel = f"assets/voxygen/voxel/realm_mobs/{mob['id']}.vox"
        tex_rel = f"assets/voxygen/texture/realm_mobs/{rid}/{mob['id']}.png"
        v.save(ROOT / model_rel)
        (ROOT / tex_rel).parent.mkdir(parents=True, exist_ok=True)
        (ROOT / tex_rel).write_bytes(make_mob_texture(mob, dress, palette))
        mob_entries += [
            "    (",
            f'        id: "{mob["id"]}",',
            f'        realm: "{rid}",',
            f'        family: "{fam}",',
            f'        dress: "{dress}",',
            f'        model: "{model_rel}",',
            f'        texture: "{tex_rel}",',
            f'        animation: "assets/common/realm_art/animations/{fam}.ron",',
            "    ),",
        ]
    (ART / "mob_art.ron").write_text(
        "// Realm mob art manifest: 200 mobs across 10 look families.\n(\n"
        + "\n".join(mob_entries) + "\n)\n",
        encoding="utf-8", newline="\n",
    )
    print(f"Generated {len(mobs)} mob models, {len(mobs)} textures and 10 animation sets")

    # ---- items
    item_entries = []
    item_manifest_entries = []
    i18n_entries = []
    held_entries = []
    ftl_lines = ["# Realm mob family and item names (English stopgap)"]
    counts = {}

    def add_item(category, plural, local_id, item_id, file_rel, name, desc,
                 icon_rel, held_rel=None, item_ron=None, image_spec=None):
        nonlocal item_entries, item_manifest_entries
        key = f"common-items-realm-{category}-{local_id}"
        item_entries += [
            "    (",
            f'        id: "{item_id}",',
            f'        category: "{category}",',
            f'        icon: "{icon_rel}",',
            f'        held: {f"Some(\"{held_rel}\")" if held_rel else "None"},',
            f'        name: "{ron_str(name)}",',
            f'        desc: "{ron_str(desc)}",',
            "    ),",
        ]
        spec = image_spec or f"voxel.realm_items.{category}.{local_id}"
        item_manifest_entries += [
            f"    // Realm {category} icon: {name}",
            f'    Simple("{item_id}"): VoxTrans(',
            f'        "{spec}",',
            "        (0.0, 0.0, 0.0), (-50.0, 30.0, 20.0), 0.85,",
            "    ),",
        ]
        i18n_entries.append(f'        Simple("{item_id}"): "{key}",')
        ftl_lines.extend([f"{key} = {name}", f"    .desc = {desc}", ""])
        counts[category] = counts.get(category, 0) + 1

    CONNECTORS = ["of", "from", "for"]

    # Ores and bars.
    for i, ore in enumerate(ores):
        rid = ore["realm_id"]
        q = ["Common", "Moderate", "High", "Epic", "Legendary"][min(i // 16, 4)]
        local = ore["id"]
        item_id = f"common.items.realm.ores.{local}"
        file_rel = f"assets/common/items/realm/ores/{local}.ron"
        icon_rel = f"assets/voxygen/voxel/realm_items/ore/{local}.vox"
        icon_vox("ore", local, rid).save(ROOT / icon_rel)
        ron = f'''ItemDef(
    legacy_name: "{ron_str(ore["name"])}",
    legacy_description: "{ron_str(ore["description"])}",
    kind: Ingredient(
        descriptor: "",
    ),
    quality: {q},
    tags: [],
)
'''
        (ROOT / file_rel).parent.mkdir(parents=True, exist_ok=True)
        (ROOT / file_rel).write_text(ron, encoding="utf-8", newline="\n")
        add_item("ore", "ores", local, item_id, file_rel, ore["name"], ore["description"], icon_rel)

        bar_local = f"{local}_bar"
        bar_id = f"common.items.realm.bars.{bar_local}"
        bar_name = f"{ore['name']} Bar"
        bar_desc = f"A refined bar of {ore['name']}."
        bar_file = f"assets/common/items/realm/bars/{bar_local}.ron"
        bar_icon = f"assets/voxygen/voxel/realm_items/bar/{bar_local}.vox"
        icon_vox("bar", bar_local, rid).save(ROOT / bar_icon)
        bar_ron = f'''ItemDef(
    legacy_name: "{ron_str(bar_name)}",
    legacy_description: "{ron_str(bar_desc)}",
    kind: Ingredient(
        descriptor: "",
    ),
    quality: {q},
    tags: [],
)
'''
        (ROOT / bar_file).parent.mkdir(parents=True, exist_ok=True)
        (ROOT / bar_file).write_text(bar_ron, encoding="utf-8", newline="\n")
        add_item("bar", "bars", bar_local, bar_id, bar_file, bar_name, bar_desc, bar_icon)

    # Weapons and tools.
    for w in weapons:
        rid = w["realm_id"]
        kind = w["kind"]
        is_tool = kind in TOOLS
        category, folder, plural = ("tool", "tools", "tools") if is_tool else ("weapon", "weapons", "weapons")
        local = w["id"]
        item_id = f"common.items.realm.{folder}.{local}"
        file_rel = f"assets/common/items/realm/{folder}/{local}.ron"
        icon_rel = f"assets/voxygen/voxel/realm_items/{category}/{local}.vox"
        held_rel = f"assets/voxygen/voxel/realm_held/{local}.vox"
        icon_vox(category, local, rid, kind).save(ROOT / icon_rel)
        held_vox(kind, local, rid).save(ROOT / held_rel)
        hands = "One" if kind in ("Dagger", "Sceptre", "Shield") else "Two"
        ron = f'''ItemDef(
    legacy_name: "{ron_str(w["name"])}",
    legacy_description: "{ron_str(w["description"])}",
    kind: Tool((
        kind: {kind},
        hands: {hands},
        stats: (
            equip_time_secs: 0.3,
            power: 1.0,
            effect_power: 1.0,
            speed: 1.0,
            range: 1.0,
            energy_efficiency: 1.0,
            buff_strength: 1.0,
        ),
    )),
    quality: {w["quality"]},
    tags: [],
    ability_spec: None,
    seam_traits: [],
)
'''
        (ROOT / file_rel).parent.mkdir(parents=True, exist_ok=True)
        (ROOT / file_rel).write_text(ron, encoding="utf-8", newline="\n")
        add_item(category, plural, local, item_id, file_rel, w["name"], w["description"],
                 icon_rel, held_rel)
        held_entries += [
            f"    // Realm held {category}: {w['name']}",
            f'    Tool("{item_id}"): (',
            f'        vox_spec: ("realm_held.{local}", (-2.0, -4.0, 0.0)),',
            "        color: None",
            "    ),",
        ]

    # Armour, trinkets and node items per realm.
    for rid in REALM_ORDER:
        display = REALMS[rid][0]
        q = ["Common", "Moderate", "High", "Epic", "Legendary", "Legendary",
             "Legendary", "Legendary", "Legendary", "Legendary"][REALM_ORDER.index(rid)]
        for kind, label, suffix in ARMOR_PIECES:
            local = f"{rid}_{suffix}"
            item_id = f"common.items.realm.armor.{local}"
            file_rel = f"assets/common/items/realm/armor/{local}.ron"
            name = f"{display} {label}"
            desc = f"{name} forged for the defenders of {display}."
            icon_rel = f"assets/voxygen/voxel/realm_items/armor/{local}.vox"
            icon_vox("armor", local, rid, kind).save(ROOT / icon_rel)
            ron = f'''ItemDef(
    legacy_name: "{ron_str(name)}",
    legacy_description: "{ron_str(desc)}",
    kind: Armor((
        kind: {kind},
        stats: Direct((
            protection: Some(Normal(4.0)),
            poise_resilience: Some(Normal(2.0)),
        )),
    )),
    quality: {q},
    tags: [],
    seam_traits: [],
)
'''
            (ROOT / file_rel).parent.mkdir(parents=True, exist_ok=True)
            (ROOT / file_rel).write_text(ron, encoding="utf-8", newline="\n")
            add_item("armor", "armor", local, item_id, file_rel, name, desc, icon_rel)
        for kind, label, suffix in TRINKETS:
            local = f"{rid}_{suffix}"
            item_id = f"common.items.realm.trinkets.{local}"
            file_rel = f"assets/common/items/realm/trinkets/{local}.ron"
            name = f"{display} {label}"
            desc = f"{name} carrying the old power of {display}."
            icon_rel = f"assets/voxygen/voxel/realm_items/trinket/{local}.vox"
            icon_vox("trinket", local, rid, kind).save(ROOT / icon_rel)
            ron = f'''ItemDef(
    legacy_name: "{ron_str(name)}",
    legacy_description: "{ron_str(desc)}",
    kind: Armor((
        kind: {kind},
        stats: Direct((
            protection: Some(Normal(2.0)),
            poise_resilience: Some(Normal(1.0)),
        )),
    )),
    quality: {q},
    tags: [],
    seam_traits: [],
)
'''
            (ROOT / file_rel).parent.mkdir(parents=True, exist_ok=True)
            (ROOT / file_rel).write_text(ron, encoding="utf-8", newline="\n")
            add_item("trinket", "trinkets", local, item_id, file_rel, name, desc, icon_rel)
        local = f"{rid}_node"
        item_id = f"common.items.realm.nodes.{local}"
        file_rel = f"assets/common/items/realm/nodes/{local}.ron"
        name = f"{display} Crystal Node"
        desc = f"A glowing crystal node of {display}. Mine it with a pick."
        icon_rel = f"assets/voxygen/voxel/realm_items/node/{local}.vox"
        icon_vox("node", local, rid).save(ROOT / icon_rel)
        ron = f'''ItemDef(
    legacy_name: "{ron_str(name)}",
    legacy_description: "{ron_str(desc)}",
    kind: Ingredient(
        descriptor: "",
    ),
    quality: {q},
    tags: [],
)
'''
        (ROOT / file_rel).parent.mkdir(parents=True, exist_ok=True)
        (ROOT / file_rel).write_text(ron, encoding="utf-8", newline="\n")
        add_item("node", "nodes", local, item_id, file_rel, name, desc, icon_rel)

    # Effects manifest + models.
    (VOXEL / "realm_effects").mkdir(parents=True, exist_ok=True)
    effect_lines = ["// Realm damage-type effects and node pickup effect.", "("]
    for damage in ["physical", "fire", "frost", "poison", "arcane"]:
        for kind in ["hit", "death"]:
            key = f"{kind}.{damage}"
            model_rel = f"assets/voxygen/voxel/realm_effects/{kind}_{damage}.vox"
            make_effect_vox(kind, damage).save(ROOT / model_rel)
            c = DAMAGE_COLOURS[damage]
            effect_lines += [
                f'    "{key}": (',
                f'        kind: "{kind}",',
                f'        damage_type: "{damage}",',
                f'        model: "{model_rel}",',
                f"        frames: {6 if kind == 'hit' else 10},",
                f"        particles: {14 if kind == 'hit' else 24},",
                f"        colour: [{c[0]}, {c[1]}, {c[2]}],",
                "    ),",
            ]
            ftl_lines.extend([
                f"realm-effect-{kind}-{damage} = {damage.title()} {kind.title()} Effect",
                f"    .desc = A {damage} {kind} visual effect with {6 if kind == 'hit' else 10} frames.",
                "",
            ])
    model_rel = "assets/voxygen/voxel/realm_effects/pickup_node.vox"
    make_effect_vox("pickup", None).save(ROOT / model_rel)
    effect_lines += [
        '    "pickup.node": (',
        '        kind: "pickup",',
        '        damage_type: "none",',
        f'        model: "{model_rel}",',
        "        frames: 8,",
        "        particles: 16,",
        "        colour: [250, 222, 112],",
        "    ),",
        ")",
        "",
    ]
    ftl_lines.extend([
        "realm-effect-pickup-node = Node Pickup Effect",
        "    .desc = A sparkling pickup effect for realm crystal node items.",
        "",
    ])
    (ART / "effects.ron").write_text("\n".join(effect_lines), encoding="utf-8", newline="\n")

    # Item art manifest.
    (ART / "item_art.ron").write_text(
        "// Realm item art manifest: unique icons, held models, tooltips.\n(\n"
        + "\n".join(item_entries) + "\n)\n",
        encoding="utf-8", newline="\n",
    )

    # ---- English stopgap text in all 43 locales.
    ftl_text = "\n".join(ftl_lines) + "\n"
    locale_dirs = sorted(p for p in I18N.iterdir() if p.is_dir())
    assert len(locale_dirs) == 43, len(locale_dirs)
    for locale_dir in locale_dirs:
        out = locale_dir / "item" / "items" / "realm_art.ftl"
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(ftl_text, encoding="utf-8", newline="\n")

    # ---- Update shared manifests (own marker blocks only).
    text = ITEM_MANIFEST.read_text(encoding="utf-8")
    text = insert_block(text, "    // >>> REALM_ART_ITEMS", "    // <<< REALM_ART_ITEMS",
                        item_manifest_entries, "\n}")
    ITEM_MANIFEST.write_text(text, encoding="utf-8", newline="\n")

    text = I18N_MANIFEST.read_text(encoding="utf-8")
    text = insert_block(text, "        // >>> REALM_ART_ITEMS", "        // <<< REALM_ART_ITEMS",
                        i18n_entries, "\n    },\n    // Templating support")
    I18N_MANIFEST.write_text(text, encoding="utf-8", newline="\n")

    text = HELD_MANIFEST.read_text(encoding="utf-8")
    text = insert_block(text, "    // >>> REALM_ART_HELD", "    // <<< REALM_ART_HELD",
                        held_entries, "\n})")
    HELD_MANIFEST.write_text(text, encoding="utf-8", newline="\n")

    print("Item categories generated:", counts)
    print("Total realm items:", sum(counts.values()))


if __name__ == "__main__":
    main()
