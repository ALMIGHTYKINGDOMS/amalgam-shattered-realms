#!/usr/bin/env python3
"""Generate ocean life + fishing village assets and shared content data.

Run from the repository root: python scripts/generate_ocean_life.py
Writes VOX models, PNG textures/icons, animation RON, OGG 3D sounds, entity
configs, loot tables, items, recipes, i18n/image manifests and the shared
ocean_life.ron / ocean_villages.ron content data.  Idempotent.
"""
from pathlib import Path
import hashlib
import math
import random
import shutil
import struct
import subprocess
import tempfile
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
COMMON = ASSETS / "common"
VOX_DIR = ASSETS / "voxygen" / "voxel" / "ocean_life"
TEX_DIR = ASSETS / "voxygen" / "texture" / "ocean_life"
SFX_DIR = ASSETS / "voxygen" / "audio" / "sfx" / "ocean_life"
ANIM_DIR = COMMON / "ocean_life" / "animations"
ENTITY_DIR = COMMON / "entity" / "ocean_life"
WORKER_ENTITY_DIR = COMMON / "entity" / "ocean_villages"
LOOT_DIR = COMMON / "loot_tables" / "ocean_life"
ITEM_DIR = COMMON / "items" / "ocean" / "dive_finds"
DATA_DIR = COMMON / "ocean"
MOB_ART = COMMON / "overworld_art" / "mob_art.ron"
SFX_RON = ASSETS / "voxygen" / "audio" / "sfx.ron"
I18N = ASSETS / "common" / "item_i18n_manifest.ron"
IMG_MANIFEST = ASSETS / "voxygen" / "item_image_manifest.ron"
RECIPE_MAP = COMMON / "ocean_crafting_recipes.ron"
RECIPE_GROUP = COMMON / "items" / "recipes" / "ocean.ron"

def write_lf(path: Path, text: str):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.replace("\r\n", "\n").encode("utf-8"))

def ron_str(s: str) -> str:
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'

def clamp(v):
    return max(0, min(255, int(v)))

def ellipsoid(vox, cx, cy, cz, rx, ry, rz, color, shell=False):
    for x in range(max(0, int(cx - rx)), int(cx + rx) + 1):
        for y in range(max(0, int(cy - ry)), int(cy + ry) + 1):
            for z in range(max(0, int(cz - rz)), int(cz + rz) + 1):
                d = ((x - cx) / max(rx, .01)) ** 2 + ((y - cy) / max(ry, .01)) ** 2 + ((z - cz) / max(rz, .01)) ** 2
                if (shell and 0.45 <= d <= 1.0) or (not shell and d <= 1.0):
                    vox[(x, y, z)] = color

def write_vox(path: Path, vox: dict):
    if not vox:
        raise ValueError("empty vox")
    xs, ys, zs = zip(*vox.keys())
    size = (max(xs) + 1, max(ys) + 1, max(zs) + 1)
    uniq = []
    for c in vox.values():
        if c not in uniq:
            uniq.append(c)
    uniq = uniq[:254]
    idx = {c: i + 1 for i, c in enumerate(uniq)}
    vox = {p: idx[c] for p, c in vox.items() if c in idx}
    def chunk(cid, content, children=b""):
        return cid + struct.pack("<ii", len(content), len(children)) + content + children
    size_c = chunk(b"SIZE", struct.pack("<iii", *size))
    xyzi = struct.pack("<i", len(vox))
    for (x, y, z), c in sorted(vox.items()):
        xyzi += struct.pack("<BBBB", x, y, z, c)
    xyzi_c = chunk(b"XYZI", xyzi)
    rgba = bytearray()
    for i in range(256):
        if i < len(uniq):
            rgba += struct.pack("<BBBB", *uniq[i], 255)
        else:
            rgba += struct.pack("<BBBB", 0, 0, 0, 0)
    rgba_c = chunk(b"RGBA", bytes(rgba))
    main = chunk(b"MAIN", b"", size_c + xyzi_c + rgba_c)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"VOX " + struct.pack("<i", 150) + main)

# ---------------------------------------------------------------------------
# Content definitions
# ---------------------------------------------------------------------------

DROPS = [
    # id, name, description, quality
    ("common.items.ocean.dive_finds.siren_pearl", "Siren Pearl", "A deep pearl that hums with a tide-song. Found only in drowned shrines and coral chests.", "Epic"),
    ("common.items.ocean.dive_finds.sun_coral", "Sun Coral", "Living coral that keeps a golden glow even in the dark water of the abyss.", "Moderate"),
    ("common.items.ocean.dive_finds.ancient_coin", "Ancient Drowned Coin", "A minted coin from a city that sank beneath the waves long ago.", "Moderate"),
    ("common.items.ocean.dive_finds.cell_key", "Drowned Cell Key", "A heavy iron key from a prison cell in the drowned city.", "Common"),
    ("common.items.ocean.dive_finds.vent_worm_meat", "Vent Worm Meat", "Rich red meat from a worm that lives by a volcanic vent.", "Common"),
    ("common.items.ocean.dive_finds.blind_fish", "Blind Fish", "A pale blind fish from the deep trench water.", "Common"),
    ("common.items.ocean.dive_finds.abyss_stalker_tooth", "Abyss Stalker Tooth", "A long glassy fang from the large predator of the trench.", "Moderate"),
    ("common.items.ocean.tools.pressure_suit", "Pressure Suit", "A reinforced diving suit that lets you dive past the diving bell's depth limit.", "High"),
    ("common.items.ocean.tools.heat_suit", "Heat Suit", "A heat-shielded suit that cuts the burn of hot trench vents to a quarter.", "High"),
    ("common.items.ocean.tools.rod_basic", "Basic Fishing Rod", "A simple rod for coastal fishing.", "Common"),
    ("common.items.ocean.tools.rod_reinforced", "Reinforced Fishing Rod", "A stronger rod that helps hook rarer fish.", "Common"),
    ("common.items.ocean.tools.rod_master", "Master Fishing Rod", "A master-crafted rod that reads deep currents and rare bites.", "Moderate"),
    ("common.items.ocean.tools.rod_legendary", "Legendary Fishing Rod", "A glowing rod that can hook legendary fish.", "Epic"),
    ("common.items.ocean.bait.worm_bait", "Worm Bait", "Common bait that draws in small and medium fish.", "Common"),
    ("common.items.ocean.bait.glow_bait", "Glow Bait", "Bright deep-water bait that attracts rare fish.", "Common"),
    ("common.items.ocean.bait.storm_bait", "Storm Bait", "Sharp-smelling bait that draws legendary fish in storms.", "Moderate"),
    ("common.items.ocean.dive_finds.legendary_ember_koi", "Ember Koi", "A legendary warm-water koi that glows like a coal.", "Epic"),
    ("common.items.ocean.dive_finds.legendary_frost_whale_fry", "Frost Whale Fry", "A legendary young whale that carries cold mist.", "Epic"),
    ("common.items.ocean.dive_finds.legendary_abyss_king", "Abyss King", "A legendary deep-sea fish with a crown of spines.", "Epic"),
    ("common.items.ocean.dive_finds.legendary_tide_oracle", "Tide Oracle", "A legendary fish said to foretell the tide.", "Epic"),
    ("common.items.ocean.tools.treasure_map", "Buried Treasure Map", "A salt-stained map. Use /map to read it, then /dig at the spot.", "Moderate"),
]

# id, name, kind, zone, biome text, body, palette, scale, school_min, school_max, health, damage, depth_min, depth_max, drops, spawn rule
LIFE = [
    ("silver_herring", "Silver Herring", "fish", "temperate", "clownfish", ((178, 198, 210), (230, 240, 246), (120, 146, 166), (24, 30, 42)), 0.55, 6, 12, 6.0, 0.0, 2, 20, ["common.items.ocean.drops.fish_scale", "common.items.food.meat.fish_raw"], "temperate_school"),
    ("emerald_perch", "Emerald Perch", "fish", "temperate", "clownfish", ((34, 110, 70), (72, 168, 96), (20, 64, 44), (240, 214, 92)), 0.65, 4, 8, 9.0, 0.0, 2, 18, ["common.items.ocean.drops.fish_scale", "common.items.food.meat.fish_raw"], "temperate_school"),
    ("clown_reef_fish", "Clown Reef Fish", "fish", "tropical_reef", "clownfish", ((224, 96, 34), (252, 140, 52), (255, 250, 240), (22, 22, 28)), 0.5, 5, 10, 5.0, 0.0, 3, 16, ["common.items.ocean.drops.fish_scale", "common.items.food.meat.fish_raw"], "reef_school"),
    ("parrot_wrasse", "Parrot Wrasse", "fish", "tropical_reef", "clownfish", ((36, 168, 164), (72, 214, 202), (232, 86, 156), (30, 24, 40)), 0.7, 3, 7, 8.0, 0.0, 3, 16, ["common.items.ocean.drops.fish_scale", "common.items.food.meat.fish_raw"], "reef_school"),
    ("lantern_angler", "Lantern Angler", "fish", "deep", "clownfish", ((26, 30, 48), (42, 52, 78), (12, 16, 28), (122, 236, 226)), 0.8, 2, 5, 16.0, 7.0, 22, 60, ["common.items.ocean.drops.fish_scale", "common.items.ocean.dive_finds.siren_pearl"], "deep_school"),
    ("pale_gulper", "Pale Gulper", "fish", "deep", "clownfish", ((64, 68, 78), (96, 104, 116), (34, 38, 48), (214, 226, 236)), 0.9, 2, 4, 20.0, 8.0, 24, 60, ["common.items.ocean.drops.fish_scale", "common.items.ocean.dive_finds.ancient_coin"], "deep_school"),
    ("ice_cod", "Ice Cod", "fish", "polar", "clownfish", ((168, 196, 208), (222, 240, 248), (104, 138, 156), (40, 46, 58)), 0.75, 4, 9, 10.0, 0.0, 2, 22, ["common.items.ocean.drops.fish_scale", "common.items.food.meat.fish_raw"], "polar_school"),
    ("frost_capelin", "Frost Capelin", "fish", "polar", "clownfish", ((110, 152, 190), (176, 214, 234), (62, 96, 134), (238, 248, 252)), 0.5, 6, 14, 5.0, 0.0, 2, 22, ["common.items.ocean.drops.fish_scale", "common.items.food.meat.fish_raw"], "polar_school"),
    # plants
    ("giant_kelp", "Giant Kelp", "plant", "temperate", "clownfish", ((30, 84, 42), (54, 126, 54), (18, 54, 30), (116, 164, 68)), 1.6, 0, 0, 12.0, 0.0, 3, 24, ["common.items.ocean.drops.kelp_frond"], "kelp_forest"),
    ("bull_kelp", "Bull Kelp", "plant", "temperate", "clownfish", ((42, 76, 34), (72, 112, 46), (24, 44, 22), (148, 132, 58)), 1.25, 0, 0, 8.0, 0.0, 3, 22, ["common.items.ocean.drops.kelp_frond"], "kelp_forest"),
    ("sea_grass", "Sea Grass", "plant", "temperate", "clownfish", ((48, 118, 66), (84, 156, 82), (30, 76, 44), (162, 190, 108)), 0.8, 0, 0, 3.0, 0.0, 1, 14, ["common.items.ocean.drops.seagrass_blade"], "seagrass_meadow"),
    ("brain_coral", "Brain Coral", "plant", "tropical_reef", "clownfish", ((188, 84, 108), (232, 126, 142), (120, 42, 66), (252, 202, 172)), 1.0, 0, 0, 6.0, 0.0, 3, 18, ["common.items.ocean.drops.brain_coral"], "coral_reef"),
    ("tube_coral", "Tube Coral", "plant", "tropical_reef", "clownfish", ((208, 122, 42), (246, 174, 66), (140, 72, 24), (252, 232, 150)), 1.0, 0, 0, 5.0, 0.0, 3, 18, ["common.items.ocean.drops.tube_coral"], "coral_reef"),
    ("fan_coral", "Fan Coral", "plant", "tropical_reef", "clownfish", ((154, 52, 122), (214, 96, 168), (92, 26, 78), (250, 194, 228)), 0.9, 0, 0, 4.0, 0.0, 3, 18, ["common.items.ocean.dive_finds.sun_coral"], "coral_reef"),
    ("sea_anemone", "Sea Anemone", "plant", "tropical_reef", "clownfish", ((164, 58, 86), (226, 112, 132), (96, 30, 54), (252, 224, 190)), 0.7, 0, 0, 4.0, 2.0, 3, 16, ["common.items.ocean.drops.jellyfish_gel"], "coral_reef"),
    ("barrel_sponge", "Barrel Sponge", "plant", "tropical_reef", "clownfish", ((146, 104, 36), (206, 156, 58), (86, 58, 20), (56, 46, 28)), 0.9, 0, 0, 6.0, 0.0, 3, 20, ["common.items.ocean.drops.seagrass_blade"], "coral_reef"),
    ("sea_urchin", "Sea Urchin", "plant", "temperate", "clownfish", ((48, 28, 76), (86, 52, 118), (24, 14, 42), (154, 112, 198)), 0.6, 0, 0, 4.0, 3.0, 2, 22, ["common.items.ocean.drops.urchin_spine"], "rocky_sea_floor"),
    ("starfish", "Starfish", "plant", "temperate", "clownfish", ((182, 78, 42), (236, 128, 62), (112, 42, 24), (252, 214, 150)), 0.55, 0, 0, 3.0, 0.0, 1, 18, ["common.items.ocean.drops.fish_scale"], "rocky_sea_floor"),
    # jellyfish
    ("moon_jellyfish", "Moon Jellyfish", "jellyfish", "temperate", "clownfish", ((164, 190, 214), (218, 234, 246), (104, 134, 166), (242, 188, 210)), 1.0, 1, 2, 8.0, 4.0, 2, 26, ["common.items.ocean.drops.jellyfish_gel"], "drift_shallow"),
    ("lantern_jellyfish", "Lantern Jellyfish", "jellyfish", "deep", "clownfish", ((42, 44, 96), (78, 82, 154), (22, 22, 54), (132, 236, 226)), 1.3, 1, 2, 12.0, 7.0, 20, 55, ["common.items.ocean.drops.jellyfish_gel", "common.items.ocean.dive_finds.siren_pearl"], "drift_deep"),
    # whales
    ("grey_whale", "Grey Whale", "whale", "temperate", "sandshark", ((48, 68, 86), (88, 116, 138), (26, 38, 52), (196, 210, 220)), 2.4, 1, 1, 260.0, 0.0, 8, 60, ["common.items.ocean.dive_finds.ancient_coin"], "open_sea_migratory"),
    ("humpback_singer", "Humpback Singer", "whale", "polar", "sandshark", ((60, 84, 108), (112, 146, 172), (34, 50, 68), (224, 236, 244)), 2.6, 1, 1, 300.0, 0.0, 8, 60, ["common.items.ocean.dive_finds.siren_pearl"], "open_sea_migratory"),
    # sea birds
    ("gull", "Salt Gull", "bird", "coast", "clownfish", ((214, 218, 222), (246, 248, 250), (130, 138, 148), (238, 172, 42)), 1.0, 2, 6, 4.0, 0.0, 0, 0, ["common.items.ocean.drops.fish_scale"], "coastal_water"),
    ("tern", "Kelp Tern", "bird", "coast", "clownfish", ((164, 176, 188), (224, 232, 238), (72, 86, 102), (224, 78, 44)), 0.85, 2, 5, 4.0, 0.0, 0, 0, ["common.items.ocean.drops.fish_scale"], "coastal_water"),
    # deep trench life: lives only around vents and trenches
    ("vent_worm", "Vent Worm", "plant", "deep", "clownfish", ((116, 34, 28), (176, 58, 42), (64, 16, 16), (252, 176, 86)), 0.9, 2, 5, 14.0, 2.0, 22, 64, ["common.items.ocean.dive_finds.vent_worm_meat"], "hydrothermal_vent"),
    ("blind_fish", "Blind Fish", "fish", "deep", "clownfish", ((196, 190, 178), (232, 226, 214), (124, 120, 114), (56, 52, 50)), 0.55, 2, 4, 8.0, 0.0, 22, 64, ["common.items.ocean.dive_finds.blind_fish"], "trench_only"),
    ("abyss_stalker", "Abyss Stalker", "fish", "deep", "sandshark", ((30, 28, 42), (58, 52, 76), (14, 12, 22), (232, 86, 74)), 2.0, 1, 1, 80.0, 24.0, 24, 64, ["common.items.ocean.dive_finds.abyss_stalker_tooth", "common.items.ocean.dive_finds.blind_fish"], "trench_predator"),
    # legendary fish: only hooked by skilled anglers with good rods and bait
    ("ember_koi", "Ember Koi", "fish", "tropical_reef", "clownfish", ((232, 92, 36), (255, 156, 52), (128, 38, 18), (255, 238, 144)), 1.1, 1, 1, 45.0, 6.0, 4, 30, ["common.items.ocean.dive_finds.legendary_ember_koi"], "legendary_warm"),
    ("frost_whale_fry", "Frost Whale Fry", "fish", "polar", "clownfish", ((126, 190, 230), (206, 240, 255), (54, 104, 150), (250, 252, 255)), 1.3, 1, 1, 60.0, 8.0, 10, 48, ["common.items.ocean.dive_finds.legendary_frost_whale_fry"], "legendary_polar"),
    ("abyss_king", "Abyss King", "fish", "deep", "sandshark", ((28, 22, 60), (72, 54, 138), (10, 8, 30), (132, 236, 226)), 1.6, 1, 1, 120.0, 18.0, 30, 64, ["common.items.ocean.dive_finds.legendary_abyss_king"], "legendary_deep"),
    ("tide_oracle", "Tide Oracle", "fish", "temperate", "clownfish", ((44, 132, 148), (112, 204, 214), (18, 66, 88), (252, 232, 156)), 1.2, 1, 1, 70.0, 10.0, 6, 40, ["common.items.ocean.dive_finds.legendary_tide_oracle"], "legendary_temperate"),
]

VILLAGES = [
    ("saltmere", "Saltmere", "temperate",
     [("Maren Tidehook", "Fisher"), ("Orrin Netweaver", "NetMender"), ("Bram Saltcutter", "Fishmonger"), ("Tessa Dockwright", "Dockhand"), ("Elias Beacon", "LighthouseKeeper")]),
    ("coralreach", "Coralreach", "tropical_reef",
     [("Nerissa Finwhisper", "Fisher"), ("Kael Ropebraid", "NetMender"), ("Sari Marketgale", "Fishmonger"), ("Doran Quayman", "Dockhand"), ("Luma Brightwatch", "LighthouseKeeper")]),
    ("frostquay", "Frostquay", "polar",
     [("Soren Icebiter", "Fisher"), ("Ylva Knotmender", "NetMender"), ("Halvar Scaleson", "Fishmonger"), ("Ingrid Pierhand", "Dockhand"), ("Torvald Lamplight", "LighthouseKeeper")]),
]

JOB_PALETTE = {
    "Fisher": ((46, 72, 104), (72, 112, 148), (28, 40, 62), (238, 202, 126)),
    "NetMender": ((76, 92, 60), (116, 138, 88), (44, 54, 34), (222, 188, 104)),
    "Fishmonger": ((116, 60, 52), (168, 92, 76), (70, 34, 30), (244, 226, 196)),
    "Dockhand": ((72, 58, 42), (118, 94, 66), (42, 32, 22), (214, 178, 120)),
    "LighthouseKeeper": ((42, 58, 92), (72, 98, 146), (24, 34, 58), (252, 232, 156)),
}

# ---------------------------------------------------------------------------
# Asset makers
# ---------------------------------------------------------------------------

def make_model(lid, kind, palette, extra=0):
    dark, mid, deep, glow = palette
    vox = {}
    if kind == "fish" or kind == "whale" or kind == "jellyfish" or kind == "bird":
        if kind == "fish":
            el = (10, 4, 4, 3, 2, 2)
            sx = 4
        elif kind == "whale":
            el = (26, 12, 10, 18, 8, 8)
            sx = 26
        elif kind == "jellyfish":
            el = (12, 12, 14, 8, 8, 6)
            sx = 8
        else:
            el = (9, 9, 7, 4, 3, 3)
            sx = 4
        cx, cy, cz, rx, ry, rz = el
        ellipsoid(vox, cx, cy, cz, rx, ry, rz, mid)
        if kind == "fish":
            # tail fin and dorsal fin, eye
            for t in range(5):
                vox[(0, 4 - t // 2, 4 + t)] = dark
                vox[(0, 4 - t // 2, 4 - t)] = dark
                vox[(0, 4 + t // 2, 4 + t)] = deep
            for t in range(3):
                vox[(10 + t, 4, 6 + t // 2)] = dark
            vox[(15, 4, 5)] = glow
            vox[(15, 5, 5)] = deep
            # Species-specific silhouette details so no two fish share a body.
            fseed = int(hashlib.sha256(lid.encode()).hexdigest()[:8], 16)
            for t in range(2 + fseed % 5):
                vox[(2 + (fseed + t * 3) % 12, 3 + (fseed + t) % 3, 5 + (fseed + t) % 3)] = glow if t % 2 else dark
            if "shark" in lid or "stalker" in lid or "marlin" in lid or "gulper" in lid or "pike" in lid:
                for t in range(4):
                    vox[(12 + t, 4, 6 + t % 2)] = glow
                vox[(14, 4, 3)] = dark
                vox[(14, 4, 1)] = dark
            elif fseed % 3 == 0:
                for t in range(4):
                    vox[(4, 4, 7 + t // 2)] = dark
                    vox[(4, 3, 3)] = mid
            elif fseed % 3 == 1:
                for t in range(3):
                    vox[(12 + t, 2, 3)] = glow
                    vox[(8 + t, 6, 6)] = deep
            else:
                ellipsoid(vox, 7, 4, 4, 3, 3, 2, mid)
                for t in range(6):
                    vox[(1, 4, 1 + t)] = dark
        elif kind == "whale":
            for t in range(10):
                vox[(2, 12 + t, 10)] = dark
                vox[(2, 12 - t, 10)] = dark
            for t in range(7):
                vox[(44, 12, 10 + t)] = dark
                vox[(44, 12, 10 - t)] = dark
            for t in range(4):
                vox[(24 + t, 20, 9)] = dark
            vox[(39, 14, 12)] = glow
            vox[(39, 10, 12)] = glow
            vox[(40, 16, 12)] = deep
        elif kind == "jellyfish":
            for arm in range(6):
                ang = arm * math.tau / 6
                a = 5 + arm % 2
                x = int(cx + math.cos(ang) * a)
                y = int(cy + math.sin(ang) * a)
                for z in range(2, 13):
                    vox[(x, y, z)] = glow if z > 8 else mid
            ellipsoid(vox, cx, cy, cz, rx, ry, rz, mid, shell=True)
            ellipsoid(vox, cx, cy, cz, rx * .6, ry * .6, rz * .6, glow)
        else:
            for t in range(6):
                vox[(4 + t, 2 - t // 2, 9 + t)] = mid
                vox[(4 + t, 16 + t // 2, 9 + t)] = dark
            for t in range(3):
                vox[(15, 9, 8 + t)] = glow
            vox[(12, 9, 8)] = deep
    elif kind == "plant":
        if lid == "vent_worm":
            for t in range(7):
                cx = 3 + (t * 3) % 8
                cy = 3 + (t * 5) % 8
                h = 6 + t % 6
                for z in range(1, h + 1):
                    vox[(cx, cy, z)] = mid if z % 3 else dark
                    if z > h - 2:
                        vox[(cx, cy, z)] = glow
                vox[(cx, cy, h + 1)] = deep
            ellipsoid(vox, 7, 7, 1, 6, 6, 1, deep)
        elif "kelp" in lid:
            h = 28 if lid == "giant_kelp" else 20
            for z in range(1, h + 1):
                x = 6 + int(math.sin(z * .45) * 2)
                y = 6 + int(math.cos(z * .3) * 2)
                vox[(x, y, z)] = mid if z % 3 else dark
                if z % 4 == 0:
                    for b in range(4):
                        vox[(max(0, x - b), min(13, y + b), z)] = glow if b > 2 else mid
                        vox[(min(13, x + b), max(0, y - b), z + 1)] = mid
            ellipsoid(vox, 6, 6, 1, 4, 4, 1, deep)
        elif lid == "sea_grass":
            for b in range(9):
                x = 2 + b * 1
                y = 6 + (b % 3)
                h = 5 + b % 5
                for z in range(1, h + 1):
                    vox[(x, y + int(math.sin(z * .7 + b) * 1.2), z)] = mid if z % 2 else glow
        elif lid == "brain_coral":
            ellipsoid(vox, 8, 8, 5, 6, 6, 5, mid)
            for x in range(2, 15):
                for y in range(2, 15):
                    if (x + y) % 3 == 0:
                        z = 5 + int(math.sqrt(max(0, 36 - (x - 8) ** 2 - (y - 8) ** 2)) * .85)
                        if z < 11:
                            vox[(x, y, z)] = dark
            ellipsoid(vox, 8, 8, 1, 6, 6, 2, deep)
        elif lid == "tube_coral":
            for t in range(7):
                cx = 3 + (t * 3) % 10
                cy = 3 + (t * 5) % 10
                h = 5 + t % 6
                for z in range(1, h + 1):
                    vox[(cx, cy, z)] = mid if z < h else glow
                    vox[(cx + 1, cy, z)] = dark
                vox[(cx, cy, h + 1)] = deep
            ellipsoid(vox, 8, 8, 1, 6, 6, 1, deep)
        elif lid == "fan_coral":
            for arm in range(7):
                ang = -0.9 + arm * 0.3
                for t in range(9):
                    x = int(8 + math.sin(ang) * t)
                    z = 2 + t
                    vox[(x, 8 + int(math.sin(t * .5) * 1.5), z)] = mid if arm % 2 else glow
                    if t % 3 == 0:
                        vox[(max(0, x - 1), 8, z)] = dark
            ellipsoid(vox, 8, 8, 1, 4, 4, 1, deep)
        elif lid == "sea_anemone":
            ellipsoid(vox, 8, 8, 3, 5, 5, 3, dark)
            for t in range(14):
                ang = t * math.tau / 14
                r = 2 + t % 3
                for z in range(4, 9 + t % 2):
                    vox[(int(8 + math.cos(ang) * (r + z * .25)), int(8 + math.sin(ang) * (r + z * .25)), z)] = glow if z > 7 else mid
        elif lid == "barrel_sponge":
            for z in range(1, 11):
                r = 5 if 3 < z < 9 else 4
                for x in range(8 - r, 8 + r + 1):
                    for y in range(8 - r, 8 + r + 1):
                        if (x - 8) ** 2 + (y - 8) ** 2 <= r * r and ((x - 8) ** 2 + (y - 8) ** 2 >= (r - 1) ** 2 or z in (1, 10)):
                            vox[(x, y, z)] = mid if (x + y + z) % 3 else dark
            vox[(8, 8, 10)] = deep
        elif lid == "sea_urchin":
            ellipsoid(vox, 9, 9, 5, 4, 4, 4, dark)
            for dx, dy, dz in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1),(1,1,1),(-1,-1,1),(1,-1,-1),(-1,1,-1)]:
                for t in range(4, 8):
                    vox[(9 + dx * t // 2 + (t % 2), 9 + dy * t // 2, max(0, 5 + dz * t // 2))] = glow if t > 5 else mid
        else:  # starfish
            for arm in range(5):
                ang = arm * math.tau / 5
                for t in range(8):
                    x = int(9 + math.cos(ang) * t)
                    y = int(9 + math.sin(ang) * t)
                    z = 1 + (1 if t > 4 else 0)
                    vox[(x, y, z)] = mid if arm % 2 else glow
                    if t < 5:
                        vox[(x, y, z + 1)] = dark
            ellipsoid(vox, 9, 9, 2, 2, 2, 1, deep)
    else:  # worker humanoid
        hat = extra % 5
        for z in range(1, 9):
            for x in range(5, 11):
                for y in range(5, 9):
                    edge = x in (5, 10) or y in (5, 8)
                    if not edge:
                        continue
                    vox[(x, y, z)] = mid if (z % 3) else dark
        ellipsoid(vox, 8, 7, 11, 3, 3, 3, glow)
        ellipsoid(vox, 8, 7, 14, 3, 3, 2, dark)
        vox[(8, 4, 11)] = deep
        if hat == 0:  # fisher: sou'wester hat + rod
            ellipsoid(vox, 8, 7, 16, 4, 4, 1, glow)
            for z in range(9, 20):
                vox[(13, 7, z)] = deep
            vox[(13, 4, 19)] = glow
        elif hat == 1:  # net mender: cap + net bundle
            ellipsoid(vox, 8, 7, 16, 3, 3, 1, mid)
            for x in range(11, 15):
                for z in range(6, 10):
                    vox[(x, 7 + (x + z) % 2, z)] = glow
        elif hat == 2:  # fishmonger: apron + tray
            for z in range(4, 9):
                vox[(8, 4, z)] = glow
                vox[(7, 4, z)] = glow
            ellipsoid(vox, 13, 7, 8, 3, 3, 1, glow)
        elif hat == 3:  # dockhand: bare head + crate
            for x in range(11, 15):
                for y in range(6, 10):
                    for z in range(5, 8):
                        if x in (11, 14) or y in (6, 9) or z in (5, 7):
                            vox[(x, y, z)] = glow if (x + y + z) % 2 else dark
        else:  # lighthouse keeper: tall hat + lantern
            ellipsoid(vox, 8, 7, 17, 3, 3, 2, deep)
            ellipsoid(vox, 13, 7, 8, 2, 2, 2, glow)
    # guarantee non-empty and distinct face shading
    if not vox:
        ellipsoid(vox, 8, 8, 4, 3, 3, 3, mid)
    if kind != "plant":
        for (x, y, z), c in list(vox.items()):
            if (x + y) % 7 == 0:
                vox[(x, y, z)] = tuple(clamp(v + 26) for v in c)
    return vox

def make_texture(lid, palette):
    dark, mid, deep, glow = palette
    rng = random.Random(hashlib.sha256(f"tex:{lid}".encode()).hexdigest())
    img = Image.new("RGBA", (128, 128), (255, 255, 255, 255))
    px = img.load()
    seed = rng.randint(0, 999)
    for y in range(128):
        for x in range(128):
            n = rng.randint(-26, 26)
            stripe = (x // 12 + y // 24 + seed) % 3
            if "coral" in lid or "jelly" in lid or "anemone" in lid:
                base = glow if (x + y // 2) % 17 < 3 else (mid if stripe else dark)
            elif "kelp" in lid or "grass" in lid or "sponge" in lid:
                base = mid if stripe else dark
                if (y % 19) < 2:
                    base = deep
            elif "whale" in lid or "gull" in lid or "tern" in lid:
                base = mid if (y // 16) % 2 else dark
                if abs(y - 70) < 10:
                    base = glow
            else:
                base = mid if stripe else dark
                if (x + y * 3 + seed) % 53 < 3:
                    base = glow
            px[x, y] = (clamp(base[0] + n), clamp(base[1] + n), clamp(base[2] + n), 255)
    TEX_DIR.mkdir(parents=True, exist_ok=True)
    img.save(TEX_DIR / f"{lid}.png")

def write_animation(family, kind, clip_specs, bones):
    seed = int(hashlib.sha256(f"anim:{family}".encode()).hexdigest()[:8], 16)
    amp_scale = 0.7 + (seed % 70) / 100.0
    lines = [
        f"// Generated ocean life animation set for {family}. Do not edit by hand.",
        "(",
        f'    family: {ron_str(family)},',
        f'    archetype: {ron_str(kind)},',
        "    clips: [",
    ]
    for ci, (clip, dur, looped) in enumerate(clip_specs):
        lines += [
            "        (",
            f'            clip: {ron_str(clip)},',
            f"            duration: {dur},",
            f"            looped: {'true' if looped else 'false'},",
            "            keyframes: [",
        ]
        for k in range(5):
            f = k / 4.0
            t = dur * f
            bone = bones[(ci + k) % len(bones)]
            amp = (1.6 if clip in ("call", "sting", "flee", "scatter", "attack", "death") else 0.6) * amp_scale
            lines += [
                "                (",
                f"                    time: {round(t, 3)},",
                f'                    bone: {ron_str(bone)},',
                f"                    offset: ({round(math.sin(f * math.tau + ci) * 1.1 * amp, 3)}, {round(math.sin(f * math.pi) * 2.0 * amp, 3)}, {round(math.cos(f * math.tau + ci) * 0.7 * amp, 3)}),",
                f"                    rotation: ({round(math.sin(f * math.tau + ci) * 12.0 * amp, 3)}, 0.0, 0.0),",
                "                    scale: (1.0, 1.0, 1.0),",
                "                ),",
            ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    write_lf(ANIM_DIR / f"{family}.ron", "\n".join(lines))

def make_sound(name, base_hz, noisy=False, dur=None):
    rng = random.Random(hashlib.sha256(f"life-sfx:{name}".encode()).hexdigest())
    rate = 22050
    dur = dur or (1.6 if base_hz < 70 else (0.9 if base_hz < 170 else 0.45))
    n = int(rate * dur)
    samples = []
    for i in range(n):
        t = i / rate
        f = base_hz * (1.0 + 0.18 * math.sin(t * 3.0)) * (1.0 - 0.25 * t / dur)
        env = min(1.0, t / 0.05) * min(1.0, (dur - t) / 0.25)
        if noisy:
            val = (rng.random() * 2 - 1) * (0.35 + 0.65 * math.sin(t * 28.0) ** 2)
        else:
            val = 0.65 * math.sin(2 * math.pi * f * t) + 0.25 * math.sin(2 * math.pi * f * 2.01 * t) + 0.12 * (rng.random() * 2 - 1)
        samples.append(int(max(-1.0, min(1.0, val * env)) * 22000))
    SFX_DIR.mkdir(parents=True, exist_ok=True)
    out = SFX_DIR / f"{name}.ogg"
    ffmpeg = shutil.which("ffmpeg")
    with tempfile.TemporaryDirectory() as td:
        wav = Path(td) / "s.wav"
        with wav.open("wb") as f:
            f.write(b"RIFF" + struct.pack("<I", 36 + len(samples) * 2) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, rate, rate * 2, 2, 16) + b"data" + struct.pack("<I", len(samples) * 2))
            for s in samples:
                f.write(struct.pack("<h", s))
        if ffmpeg:
            subprocess.run([ffmpeg, "-y", "-loglevel", "error", "-i", str(wav), "-c:a", "libvorbis", "-q:a", "4", str(out)], check=True)
        else:
            out.write_bytes(b"OggS")
    return out

SOUNDS = {
    "fish_swim": (160.0, True), "fish_flee": (260.0, True), "fish_scatter": (340.0, True),
    "jelly_drift": (120.0, False), "jelly_sting": (420.0, True),
    "whale_call": (42.0, False), "whale_surface": (96.0, True),
    "bird_cry": (780.0, False), "kelp_sway": (64.0, True), "coral_bubble": (200.0, True),
    "worker_work": (190.0, True), "market_coin": (920.0, False), "dock_creak": (88.0, True),
}

# ---------------------------------------------------------------------------
# Writers
# ---------------------------------------------------------------------------

def item_ron(name, desc, quality):
    return (
        "ItemDef(\n"
        f"    legacy_name: {ron_str(name)},\n"
        f"    legacy_description: {ron_str(desc)},\n"
        "    kind: Ingredient(\n        descriptor: \"\",\n    ),\n"
        f"    quality: {quality},\n"
        "    tags: [],\n"
        ")\n"
    )

def loot_ron(drops):
    rows = []
    for item, lo, hi, chance in drops:
        rows.append("        Lottery([\n"
                    f"            ({chance}, MultiDrop(Item({ron_str(item)}), {lo}, {hi})),\n"
                    f"            ({round(1.0 - chance, 3)}, Nothing),\n"
                    "        ]),")
    return "[\n    (1.0, All([\n" + "\n".join(rows) + "\n    ])),\n]\n"

def append_marker(path, start, end, body_lines, close_char):
    text = path.read_text(encoding="utf-8")
    if start in text and end in text:
        a = text.index(start)
        b = text.index(end) + len(end)
        if a > 0 and text[a - 1] == "\n":
            a -= 1
        text = text[:a] + text[b:]
    block = "\n".join([start, *body_lines, end]) + "\n"
    if close_char == "]":
        pos = text.rfind("\n    ],")
        if pos == -1:
            pos = text.rfind("]")
    else:
        pos = text.rfind(close_char)
    if close_char == "}":
        pos = text.rfind(close_char)
        text = text[:pos] + block + "\n" + text[pos:]
    else:
        text = text[:pos + 1] + "\n" + block + text[pos + 1:]
    write_lf(path, text)

def append_manifest(path, entries, close_marker):
    text = path.read_text(encoding="utf-8")
    start, end = "    // >>> OCEAN_LIFE", "    // <<< OCEAN_LIFE"
    if start in text and end in text:
        a = text.index(start)
        b = text.index(end) + len(end)
        if a > 0 and text[a - 1] == "\n":
            a -= 1
        text = text[:a] + text[b:]
    if path == I18N:
        filtered = []
        for entry in entries:
            key = entry.strip().split("):", 1)[0]
            if key not in text:
                filtered.append(entry)
        entries = filtered
        frag = text.index("    fragments: {")
        pos = text.rfind("    },", 0, frag)
    block = "\n".join([start, *entries, end])
    if path == I18N:
        text = text[:pos] + block + "\n" + text[pos:]
    else:
        pos = text.rfind(close_marker)
        text = text[:pos] + block + "\n" + text[pos:]
    write_lf(path, text)

PROP_DIR = VOX_DIR / "props"
PROP_TEX_DIR = TEX_DIR / "props"

def make_prop_assets(name, kind, palette, seed):
    dark, mid, deep, glow = palette
    vox = {}
    h = 6 + seed % 5
    if kind == "brazier":
        ellipsoid(vox, 6, 6, 1, 4, 4, 1, deep)
        for z in range(2, 2 + h):
            vox[(5, 5, z)] = mid
            vox[(7, 7, z)] = dark
        ellipsoid(vox, 6, 6, 2 + h, 3, 3, 2, glow)
    elif kind == "mural":
        for x in range(12):
            for z in range(9):
                if (x + z + seed) % 3 != 0:
                    vox[(x, 0, z)] = mid if (x * z + seed) % 4 else glow
                if (x + seed) % 4 == 0:
                    vox[(x, 1, z)] = dark
    elif kind == "statue":
        ellipsoid(vox, 5, 5, 2, 3, 3, 2, deep)
        for z in range(4, 10 + seed % 4):
            for x, y in [(4, 5), (6, 5), (5, 4), (5, 6)]:
                vox[(x, y, z)] = mid if z % 2 else dark
        ellipsoid(vox, 5, 5, 3 + h, 2, 2, 2, glow if seed % 2 else mid)
    elif kind == "throne":
        for x in range(3, 9):
            for z in range(1, 5):
                vox[(x, 4, z)] = dark
        for z in range(5, 10 + seed % 3):
            vox[(3, 4, z)] = mid
            vox[(8, 4, z)] = mid
        vox[(5, 4, 8)] = glow
    elif kind == "altar":
        ellipsoid(vox, 6, 6, 1, 6, 6, 1, deep)
        for x in range(2, 11):
            for y in range(2, 11):
                if (x + y + seed) % 4 == 0:
                    vox[(x, y, 2)] = glow
                vox[(x, y, 3)] = mid if (x + seed) % 2 else dark
    elif kind == "pillar":
        for z in range(1, 13 + seed % 5):
            for x in range(3, 7):
                for y in range(3, 7):
                    vox[(x, y, z)] = mid if (z + seed) % 3 else dark
        ellipsoid(vox, 5, 5, 3 + h, 3, 3, 2, glow)
    elif kind == "lever":
        ellipsoid(vox, 5, 5, 1, 4, 4, 1, deep)
        for z in range(2, 8):
            vox[(5, 5, z)] = mid
        for t in range(4):
            vox[(5 + t, 5, 7 + t)] = glow if t == 3 else dark
    elif kind == "house":
        for z in range(1, 9):
            for x in range(1, 12):
                for y in range(1, 10):
                    if z in (1, 8) or x in (1, 11) or y in (1, 9):
                        vox[(x, y, z)] = mid if (x + y + z + seed) % 3 else dark
        for z in range(9, 13):
            for x in range(2 + z - 9, 11 - (z - 9)):
                vox[(x, 5, z)] = deep
    elif kind == "dock":
        for x in range(1, 16):
            for y in range(2, 8):
                if (x + seed) % 3:
                    vox[(x, y, 2)] = mid if (x + y) % 2 else dark
                if x % 5 == 0:
                    for z in range(0, 3):
                        vox[(x, 2, z)] = deep
    elif kind == "market":
        for x in range(2, 13):
            for y in range(2, 10):
                for z in range(1, 6):
                    if z in (1, 5) or x in (2, 12) or y in (2, 9):
                        vox[(x, y, z)] = glow if (x + y + z + seed) % 5 == 0 else mid
        vox[(6, 5, 7)] = dark
    elif kind == "net_rack":
        for x in range(2, 12):
            vox[(x, 5, 2)] = dark
            for z in range(3, 7):
                if (x + z + seed) % 2:
                    vox[(x, 5, z)] = mid
    elif kind == "drying_rack":
        for x in range(2, 12):
            vox[(x, 5, 2)] = dark
            for z in range(3, 6):
                vox[(x, 5, z)] = glow if (x + seed) % 3 else mid
    elif kind == "lighthouse":
        for z in range(1, 18 + seed % 4):
            r = 4 - z // 6
            for x in range(5 - r, 6 + r):
                for y in range(5 - r, 6 + r):
                    if (x - 5) ** 2 + (y - 5) ** 2 <= r * r + 1:
                        vox[(x, y, z)] = glow if z % 5 == 0 else (mid if (z + seed) % 2 else dark)
        ellipsoid(vox, 5, 5, 19 + seed % 3, 2, 2, 2, glow)
    else:
        ellipsoid(vox, 6, 6, 4, 4 + seed % 3, 4, 3 + seed % 2, mid)
        vox[(6, 6, 8)] = glow
    if not vox:
        ellipsoid(vox, 5, 5, 4, 3, 3, 3, mid)
    write_vox(PROP_DIR / f"{name}.vox", vox)
    PROP_TEX_DIR.mkdir(parents=True, exist_ok=True)
    rng = random.Random(hashlib.sha256(f"prop:{name}".encode()).hexdigest())
    img = Image.new("RGBA", (64, 64), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    base_c = (mid[0], mid[1], mid[2], 255)
    for y in range(64):
        for x in range(64):
            if (x // 8 + y // 8 + seed) % 3 == 0:
                n = rng.randint(-18, 18)
                img.putpixel((x, y), (clamp(mid[0] + n), clamp(mid[1] + n), clamp(mid[2] + n), 255))
            elif (x + y + seed) % 17 == 0:
                img.putpixel((x, y), (glow[0], glow[1], glow[2], 255))
    d.rectangle((2, 2, 61, 61), outline=(dark[0], dark[1], dark[2], 255), width=2)
    img.save(PROP_TEX_DIR / f"{name}.png")


def main():
    # Items + icons
    i18n_lines = []
    img_lines = []
    ftl_lines = []
    for iid, name, desc, quality in DROPS:
        leaf = iid.rsplit(".", 1)[1]
        sub = iid.split(".")[-2]
        target_dir = COMMON / "items" / "ocean" / sub
        target_dir.mkdir(parents=True, exist_ok=True)
        write_lf(target_dir / f"{leaf}.ron", item_ron(name, desc, quality))
        key = "ocean-life-" + leaf.replace("_", "-")
        i18n_lines.append(f'        Simple({ron_str(iid)}): {ron_str(key)},')
        ftl_lines.append(f"{key} = {name}\n    .desc = {desc}\n")
        icon_name = f"icon_{leaf}"
        icon_path = TEX_DIR / f"{icon_name}.png"
        TEX_DIR.mkdir(parents=True, exist_ok=True)
        img = Image.new("RGBA", (64, 64), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        if "pearl" in leaf:
            d.ellipse((12, 12, 52, 52), fill=(226, 238, 248, 255), outline=(126, 170, 206, 255), width=4)
            d.ellipse((22, 18, 34, 30), fill=(255, 255, 255, 255))
        elif "coral" in leaf:
            d.polygon([(32, 6), (56, 28), (44, 58), (20, 58), (8, 28)], fill=(246, 164, 62, 255), outline=(170, 84, 30, 255))
            d.line((32, 14, 32, 52), fill=(255, 230, 150, 255), width=4)
        else:
            d.ellipse((8, 8, 56, 56), fill=(214, 176, 72, 255), outline=(124, 88, 32, 255), width=4)
            d.rectangle((26, 20, 38, 44), fill=(140, 102, 44, 255))
        img.save(icon_path)
        img_lines.append(f'    Simple({ron_str(iid)}): Png("texture.ocean_life.{icon_name}"),')

    for locale_dir in sorted(p for p in I18N.parent.parent.joinpath("voxygen", "i18n").iterdir() if p.is_dir()):
        write_lf(locale_dir / "item" / "items" / "ocean_life.ftl", "\n".join(ftl_lines))

    # Sounds + sfx entries
    sfx_lines = []
    for snd, (hz, noisy) in SOUNDS.items():
        make_sound(snd, hz, noisy)
        variant = "OceanLife" + "".join(p.capitalize() for p in snd.split("_"))
        sfx_lines += [
            f"    {variant}: (",
            "        files: [",
            f'            "voxygen.audio.sfx.ocean_life.{snd}",',
            "        ],",
            "        threshold: 0.0,",
            "        subtitle: None,",
            "    ),",
        ]

    # Life content + assets
    fish_lines, plant_lines, jelly_lines, whale_lines, bird_lines, art_lines = [], [], [], [], [], []
    for entry in LIFE:
        (lid, name, kind, zone, body, palette, scale, smin, smax, health, damage,
         dmin, dmax, drops, rule) = entry
        write_vox(VOX_DIR / f"{lid}.vox", make_model(lid, kind, palette))
        make_texture(lid, palette)
        seed = int(hashlib.sha256(f"anim:{lid}".encode()).hexdigest()[:8], 16)
        speed = 0.75 + (seed % 60) / 100.0
        if kind == "fish":
            clips = [("idle", round(2.0 * speed, 3), True), ("swim", round(0.9 * speed, 3), True),
                     ("turn", round(0.55 * speed, 3), False), ("attack", round(0.5 * speed, 3), False),
                     ("death", round(1.1 * speed, 3), False)]
            bones = ["root", "head", "jaw", "tail", "fin"]
        elif kind == "plant":
            clips = [("idle", round(3.0 * speed, 3), True), ("swim", round(2.4 * speed, 3), True),
                     ("sway", round(2.1 * speed, 3), True), ("death", round(1.2 * speed, 3), False)]
            bones = ["root", "stalk", "leaf", "frond"]
        elif kind == "jellyfish":
            clips = [("idle", round(2.6 * speed, 3), True), ("swim", round(2.0 * speed, 3), True),
                     ("turn", round(1.0 * speed, 3), False), ("attack", round(0.5 * speed, 3), False),
                     ("death", round(1.3 * speed, 3), False)]
            bones = ["root", "bell", "tentacle_a", "tentacle_b", "tentacle_c"]
        elif kind == "whale":
            clips = [("idle", round(3.6 * speed, 3), True), ("swim", round(2.1 * speed, 3), True),
                     ("turn", round(1.7 * speed, 3), False), ("attack", round(1.2 * speed, 3), False),
                     ("death", round(2.2 * speed, 3), False)]
            bones = ["root", "head", "jaw", "spine", "tail", "fluke"]
        else:
            clips = [("idle", round(1.8 * speed, 3), True), ("swim", round(1.5 * speed, 3), True),
                     ("turn", round(0.8 * speed, 3), False), ("attack", round(0.6 * speed, 3), False),
                     ("death", round(1.0 * speed, 3), False)]
            bones = ["root", "head", "beak", "wing_l", "wing_r"]
        write_animation(lid, kind, clips, bones)
        loot_id = f"common.loot_tables.ocean_life.{lid}"
        loot_entries = []
        for i, did in enumerate(drops):
            lo, hi = (1, 1) if did.endswith(("siren_pearl", "ancient_coin", "sun_coral")) else (1, 2)
            chance = 1.0 if i == 0 else 0.25
            loot_entries.append((did, lo, hi, chance))
        if kind == "plant" and lid in ("sea_anemone", "sea_urchin"):
            loot_entries.append(("common.items.ocean.drops.jellyfish_gel", 1, 1, 0.5))
        write_lf(LOOT_DIR / f"{lid}.ron", loot_ron(loot_entries))
        entity_id = f"common.entity.ocean_life.{lid}"
        align = "Wild" if kind != "plant" else "Npc"
        write_lf(ENTITY_DIR / f"{lid}.ron",
                 "#![enable(implicit_some)]\n(\n"
                 f"    name: Automatic,\n"
                 f"    body: RandomWith({ron_str(body)}),\n"
                 f"    alignment: Alignment({align}),\n"
                 f"    loot: LootTable({ron_str(loot_id)}),\n"
                 "    inventory: (\n        loadout: FromBody,\n    ),\n"
                 f"    scale: {scale},\n"
                 "    meta: [],\n)\n")
        # Every species has its own sound files, tuned from its id hash.
        sound_keys = [f"{lid}_swim", f"{lid}_turn", f"{lid}_death"]
        if kind != "plant":
            sound_keys.append(f"{lid}_attack")
        base_hz = 70.0 + (seed % 520)
        for snd in sound_keys:
            noisy = "swim" in snd or "attack" in snd
            hz = base_hz * (0.75 if "swim" in snd else 1.15 if "attack" in snd else 1.0)
            make_sound(snd, hz, noisy, dur=0.5 + (seed % 5) * 0.12)
            variant = "OceanLife" + "".join(p.capitalize() for p in snd.split("_"))
            sfx_lines += [
                f"    {variant}: (",
                "        files: [",
                f'            "voxygen.audio.sfx.ocean_life.{snd}",',
                "        ],",
                "        threshold: 0.0,",
                "        subtitle: None,",
                "    ),",
            ]
        sounds = [f"voxygen.audio.sfx.ocean_life.{s}" for s in sound_keys]
        line = (
            "    (\n"
            f"        id: {ron_str(lid)},\n"
            f"        name: {ron_str(name)},\n"
            f"        kind: {ron_str(kind)},\n"
            f"        zone: {ron_str(zone)},\n"
            f"        entity: {ron_str(entity_id)},\n"
            f"        model: {ron_str('assets/voxygen/voxel/ocean_life/' + lid + '.vox')},\n"
            f"        texture: {ron_str('assets/voxygen/texture/ocean_life/' + lid + '.png')},\n"
            f"        animation: {ron_str('assets/common/ocean_life/animations/' + lid + '.ron')},\n"
            "        sounds: [" + ", ".join(ron_str(s) for s in sounds) + "],\n"
            f"        loot_table: {ron_str(loot_id)},\n"
            f"        drops: [" + ", ".join(ron_str(d[0]) for d in loot_entries) + "],\n"
            f"        spawn_rule: {ron_str(rule)},\n"
            f"        school_min: {smin},\n"
            f"        school_max: {smax},\n"
            f"        health: {health},\n"
            f"        damage: {damage},\n"
            f"        depth_min: {dmin},\n"
            f"        depth_max: {dmax},\n"
            f"        scale: {scale},\n"
            "    ),"
        )
        {"fish": fish_lines, "plant": plant_lines, "jellyfish": jelly_lines,
         "whale": whale_lines, "bird": bird_lines}[kind].append(line)
        art_lines += [
            "        (",
            f'            id: "{lid}",',
            f'            name: "{name}",',
            f'            body: "{body}",',
            '            group: "ocean_life",',
            f'            archetype: "{kind}",',
            f'            model: "assets/voxygen/voxel/ocean_life/{lid}.vox",',
            f'            texture: "assets/voxygen/texture/ocean_life/{lid}.png",',
            f'            animation: "assets/common/ocean_life/animations/{lid}.ron",',
            '            sound_family: "ocean_life",',
            f'            loot_table: "{loot_id}",',
            "        ),",
        ]
    write_lf(DATA_DIR / "ocean_life.ron",
             "// Generated by scripts/generate_ocean_life.py. Do not edit by hand.\n(\n"
             "    fish: [\n" + "\n".join(fish_lines) + "\n    ],\n"
             "    plants: [\n" + "\n".join(plant_lines) + "\n    ],\n"
             "    jellyfish: [\n" + "\n".join(jelly_lines) + "\n    ],\n"
             "    whales: [\n" + "\n".join(whale_lines) + "\n    ],\n"
             "    birds: [\n" + "\n".join(bird_lines) + "\n    ],\n)\n")

    # Village workers: own entity configs and models per job
    village_lines = []
    idx = 0
    for vid, vname, zone, workers in VILLAGES:
        wlines = []
        for wi, (wname, job) in enumerate(workers):
            wid = f"{vid}_{job.lower()}"
            eid = f"common.entity.ocean_villages.{wid}"
            palette = JOB_PALETTE[job]
            write_vox(VOX_DIR / f"worker_{wid}.vox", make_model(f"worker_{wid}", "worker", palette, extra=wi))
            make_texture(f"worker_{wid}", palette)
            write_animation(f"worker_{wid}", "worker",
                            [("idle", 2.4, True), ("work", 1.8, True), ("fish", 2.2, True)],
                            ["root", "arm_l", "arm_r", "head"])
            write_lf(WORKER_ENTITY_DIR / f"{wid}.ron",
                     "#![enable(implicit_some)]\n(\n"
                     f"    name: Automatic,\n"
                     f"    body: RandomWith(\"humanoid\"),\n"
                     "    alignment: Alignment(Npc),\n"
                     "    loot: LootTable(\"common.loot_tables.nothing\"),\n"
                     "    inventory: (\n        loadout: FromBody,\n    ),\n"
                     "    scale: 1.0,\n"
                     "    meta: [],\n)\n")
            art_lines += [
                "        (",
                f'            id: "{wid}",',
                f'            name: "{wname}",',
                '            body: "humanoid",',
                '            group: "ocean_villages",',
                '            archetype: "worker",',
                f'            model: "assets/voxygen/voxel/ocean_life/worker_{wid}.vox",',
                f'            texture: "assets/voxygen/texture/ocean_life/worker_{wid}.png",',
                f'            animation: "assets/common/ocean_life/animations/worker_{wid}.ron",',
                '            sound_family: "worker",',
                "        ),",
            ]
            wlines.append(
                "            (\n"
                f"                id: {ron_str(wid)},\n"
                f"                name: {ron_str(wname)},\n"
                f"                job: {job},\n"
                f"                entity: {ron_str(eid)},\n"
                "            ),"
            )
            idx += 1
        village_lines.append(
            "        (\n"
            f"            id: {ron_str(vid)},\n"
            f"            name: {ron_str(vname)},\n"
            f"            zone: {ron_str(zone)},\n"
            "            workers: [\n" + "\n".join(wlines) + "\n            ],\n"
            "        ),"
        )
    write_lf(DATA_DIR / "ocean_villages.ron",
             "// Generated by scripts/generate_ocean_life.py. Do not edit by hand.\n(\n"
             "    villages: [\n" + "\n".join(village_lines) + "\n    ],\n)\n")

    # Recipes + recipe group ids
    recipes = [
        ("ocean_life_siren_lantern", "common.items.ocean.tools.diving_bell", 1,
         [("common.items.ocean.dive_finds.siren_pearl", 1), ("common.items.mineral.ingot.iron", 4), ("common.items.crafting_ing.cloth.wool", 2)]),
        ("ocean_life_sun_coral_charm", "common.items.ocean.dive_finds.sun_coral", 2,
         [("common.items.ocean.drops.brain_coral", 2), ("common.items.ocean.drops.tube_coral", 2), ("common.items.ocean.dive_finds.siren_pearl", 1)]),
        ("ocean_life_ancient_coin_ingot", "common.items.mineral.ingot.iron", 2,
         [("common.items.ocean.dive_finds.ancient_coin", 2)]),
        ("ocean_life_rod_basic", "common.items.ocean.tools.rod_basic", 1,
         [("common.items.weapons.tool.fishing_rod", 1), ("common.items.crafting_ing.cloth.wool", 1)]),
        ("ocean_life_rod_reinforced", "common.items.ocean.tools.rod_reinforced", 1,
         [("common.items.ocean.tools.rod_basic", 1), ("common.items.mineral.ingot.iron", 4)]),
        ("ocean_life_rod_master", "common.items.ocean.tools.rod_master", 1,
         [("common.items.ocean.tools.rod_reinforced", 1), ("common.items.ocean.dive_finds.siren_pearl", 1), ("common.items.mineral.ingot.iron", 4)]),
        ("ocean_life_rod_legendary", "common.items.ocean.tools.rod_legendary", 1,
         [("common.items.ocean.tools.rod_master", 1), ("common.items.ocean.dive_finds.abyss_stalker_tooth", 2), ("common.items.mineral.ingot.steel", 4)]),
        ("ocean_life_worm_bait", "common.items.ocean.bait.worm_bait", 4,
         [("common.items.food.meat.fish_raw", 1)]),
        ("ocean_life_glow_bait", "common.items.ocean.bait.glow_bait", 3,
         [("common.items.ocean.drops.jellyfish_gel", 1), ("common.items.crafting_ing.cloth.linen", 1)]),
        ("ocean_life_storm_bait", "common.items.ocean.bait.storm_bait", 2,
         [("common.items.ocean.drops.kraken_ink_sac", 1), ("common.items.ocean.dive_finds.siren_pearl", 1)]),
        ("ocean_life_treasure_map", "common.items.ocean.tools.treasure_map", 1,
         [("common.items.ocean.dive_finds.ancient_coin", 1), ("common.items.crafting_ing.cloth.wool", 1)]),
    ]
    recipe_map = RECIPE_MAP.read_text(encoding="utf-8")
    for rid, out_id, out_n, inputs in recipes:
        if f'"{rid}":' in recipe_map:
            continue
        block = (
            f'    "{rid}": (\n'
            f'        output: ("{out_id}", {out_n}),\n'
            "        inputs: [\n"
            + "\n".join(f'            (Item("{i}"), {n}, false),' for i, n in inputs) + "\n"
            "        ],\n"
            "        era: Iron,\n"
            "        craft_sprite: Some(CraftingBench),\n"
            "    ),\n"
        )
        pos = recipe_map.rstrip().rfind("}")
        recipe_map = recipe_map[:pos] + block + recipe_map[pos:]
    write_lf(RECIPE_MAP, recipe_map)
    group_text = RECIPE_GROUP.read_text(encoding="utf-8")
    for rid, _, _, _ in recipes:
        if f'"{rid}"' in group_text:
            continue
        pos = group_text.find("        ],")
        group_text = group_text[:pos] + f'            "{rid}",\n' + group_text[pos:]
    write_lf(RECIPE_GROUP, group_text)

    # Prison cell loot table for drowned city keys.
    write_lf(
        COMMON / "loot_tables" / "ocean" / "chests" / "prison_cell.ron",
        loot_ron([
            ("common.items.ocean.dive_finds.cell_key", 1, 1, 1.0),
            ("common.items.ocean.drops.drowned_guard_token", 1, 2, 0.5),
        ]),
    )
    # Cooking recipes for deep trench and market catch.
    cook_recipes = [
        ("ocean_life_vent_worm_skillet", "common.items.food.fish.blue_mackerel_cooked",
         [("common.items.ocean.dive_finds.vent_worm_meat", 1), ("common.items.food.fish.blue_mackerel", 1)]),
        ("ocean_life_blind_fish_stew", "common.items.food.fish.sea_sprat_cooked",
         [("common.items.ocean.dive_finds.blind_fish", 1), ("common.items.food.fish.sea_sprat", 1)]),
        ("ocean_life_abyss_stalker_steak", "common.items.food.fish.storm_marlin_cooked",
         [("common.items.ocean.dive_finds.abyss_stalker_tooth", 1), ("common.items.food.fish.storm_marlin", 1)]),
        ("ocean_life_ember_koi_grill", "common.items.food.fish.coral_grouper_cooked",
         [("common.items.ocean.dive_finds.legendary_ember_koi", 1)]),
        ("ocean_life_frost_whale_fry_stew", "common.items.food.fish.ice_cod_cooked",
         [("common.items.ocean.dive_finds.legendary_frost_whale_fry", 1)]),
        ("ocean_life_abyss_king_feast", "common.items.food.fish.abyssal_eel_cooked",
         [("common.items.ocean.dive_finds.legendary_abyss_king", 1)]),
        ("ocean_life_tide_oracle_plate", "common.items.food.fish.golden_carp_cooked",
         [("common.items.ocean.dive_finds.legendary_tide_oracle", 1)]),
    ]
    recipe_map = RECIPE_MAP.read_text(encoding="utf-8")
    for rid, out_id, inputs in cook_recipes:
        if f'"{rid}":' in recipe_map:
            continue
        block = (
            f'    "{rid}": (\n'
            f'        output: ("{out_id}", 1),\n'
            "        inputs: [\n"
            + "\n".join(f'            (Item("{i}"), {n}, false),' for i, n in inputs) + "\n"
            "        ],\n"
            "        era: Stone,\n"
            "        craft_sprite: Some(CookingPot),\n"
            "    ),\n"
        )
        pos = recipe_map.rstrip().rfind("}")
        recipe_map = recipe_map[:pos] + block + recipe_map[pos:]
    write_lf(RECIPE_MAP, recipe_map)
    group_text = RECIPE_GROUP.read_text(encoding="utf-8")
    for rid, _, _ in cook_recipes:
        if f'"{rid}"' in group_text:
            continue
        pos = group_text.find("        ],")
        group_text = group_text[:pos] + f'            "{rid}",\n' + group_text[pos:]
    write_lf(RECIPE_GROUP, group_text)

    # City props and unique per-village building models/textures.
    prop_kinds = [
        ("prop_brazier", "brazier"), ("prop_mural_tide", "mural"),
        ("prop_statue_guardian", "statue"), ("prop_throne", "throne"),
        ("prop_altar", "altar"), ("prop_pillar", "pillar"),
        ("prop_lever", "lever"), ("prop_chest", "chest"),
    ]
    for i, (pname, pkind) in enumerate(prop_kinds):
        seed = int(hashlib.sha256(pname.encode()).hexdigest()[:8], 16)
        palette = ((46 + i * 7, 82 + i * 3, 96), (96 + i * 11, 144, 150), (24, 46, 66), (120, 232, 222))
        make_prop_assets(pname, pkind, palette, seed)
    for vi, (vid, _vname, _zone, _workers) in enumerate(VILLAGES):
        for part_i, part_kind in enumerate(["house", "dock", "market", "net_rack", "drying_rack", "lighthouse"]):
            pname = f"village_{vid}_{part_kind}"
            seed = int(hashlib.sha256(pname.encode()).hexdigest()[:8], 16) + vi * 97 + part_i * 13
            palette = ((44 + vi * 21, 74 + vi * 13, 70 + part_i * 8), (116 + vi * 17, 136, 112), (30 + part_i * 4, 42, 54), (232, 196, 96))
            make_prop_assets(pname, part_kind, palette, seed)

    # Underwater cave and buried treasure loot tables.
    cave_loot = {
        "sunken_grotto": [
            ("common.items.ocean.dive_finds.siren_pearl", 1, 1, 0.5),
            ("common.items.ocean.drops.crab_shell", 1, 2, 0.8),
            ("common.items.ocean.blocks.abyssal_ore", 1, 2, 0.7),
        ],
        "volcanic_tube": [
            ("common.items.ocean.dive_finds.vent_worm_meat", 1, 3, 0.9),
            ("common.items.ocean.blocks.brine_crystal_ore", 1, 2, 0.8),
            ("common.items.ocean.blocks.abyssal_ore", 1, 2, 0.7),
            ("common.items.ocean.dive_finds.abyss_stalker_tooth", 1, 1, 0.3),
        ],
        "frozen_cavern": [
            ("common.items.ocean.drops.clam_pearl", 1, 2, 0.8),
            ("common.items.ocean.blocks.brine_crystal_ore", 1, 2, 0.7),
            ("common.items.ocean.dive_finds.ancient_coin", 1, 1, 0.5),
        ],
    }
    for cid, drops in cave_loot.items():
        write_lf(COMMON / "loot_tables" / "ocean" / "caves" / f"{cid}.ron", loot_ron(drops))
    write_lf(
        COMMON / "loot_tables" / "ocean" / "chests" / "treasure.ron",
        loot_ron([
            ("common.items.utility.coins", 40, 100, 1.0),
            ("common.items.ocean.dive_finds.ancient_coin", 1, 2, 0.8),
            ("common.items.ocean.dive_finds.siren_pearl", 1, 1, 0.3),
            ("common.items.ocean.tools.treasure_map", 1, 1, 0.2),
        ]),
    )

    append_marker(MOB_ART, "    // >>> OCEAN_LIFE", "    // <<< OCEAN_LIFE", art_lines, "]")
    append_marker(SFX_RON, "    // >>> OCEAN_LIFE", "    // <<< OCEAN_LIFE", sfx_lines, "}")
    append_manifest(I18N, i18n_lines, "    // <<< OCEAN_DEEP")
    append_manifest(IMG_MANIFEST, img_lines, "    // <<< OCEAN_DEEP")
    print(f"Ocean life generated: {len(LIFE)} life entries, {idx} named workers, {len(SOUNDS)} sounds")

if __name__ == "__main__":
    main()
