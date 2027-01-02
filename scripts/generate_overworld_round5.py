#!/usr/bin/env python3
"""Generate the Round 5 overworld content pack.

Creates real assets and data files for six pets, twelve small ruins, twenty
readable books and notes, forty villager and guard voice lines, and twelve
ambience and music cues. Also writes the furniture manifest that matches the
thirty new furniture blocks added to the overworld block library generator.
"""

from __future__ import annotations

import json
import math
import struct
import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
CONTENT = ROOT / "assets/common/overworld_content"
PETS_DIR = ROOT / "assets/voxygen/voxel/overworld_pets"
PET_TEX_DIR = ROOT / "assets/voxygen/texture/overworld_pets"
PET_LOOT_DIR = ROOT / "assets/common/loot_tables/creature/overworld_pets"
VOICE_DIR = ROOT / "assets/voxygen/audio/sfx/utterance/overworld_round5"
AMBIENCE_DIR = ROOT / "assets/voxygen/audio/ambience"
MUSIC_DIR = ROOT / "assets/voxygen/audio/soundtrack/overworld"
ASSETS = ROOT / "assets"
SR = 44100


def ron_str(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def item_exists(item_id: str) -> bool:
    rel = item_id.removeprefix("common.items.").replace(".", "/")
    return (ROOT / "assets/common/items" / f"{rel}.ron").is_file()


PET_DEFS = [
    ("hearth_pup", "Hearth Pup", (170, 116, 76), "common.items.food.meat.beast_small_raw",
     [("common.items.food.meat.beast_small_raw", 1, 2), ("common.items.crafting_ing.animal_misc.bone", 1, 1)],
     4.4, 6.0, 2.4, "A warm hearth-born pup that guards the camp and follows its owner."),
    ("moss_cat", "Moss Cat", (92, 132, 86), "common.items.food.meat.fish_raw",
     [("common.items.food.meat.fish_raw", 1, 1), ("common.items.crafting_ing.animal_misc.bone", 1, 1)],
     4.8, 7.0, 2.2, "A quiet green cat found near forest stones and mossy ruins."),
    ("ember_finch", "Ember Finch", (202, 112, 62), "common.items.food.carrot",
     [("common.items.crafting_ing.animal_misc.feather", 1, 3)],
     6.2, 8.0, 3.2, "A bright finch that rides on the owner's shoulder and circles close."),
    ("tide_otter", "Tide Otter", (78, 132, 162), "common.items.food.meat.fish_raw",
     [("common.items.food.meat.fish_raw", 1, 2), ("common.items.crafting_ing.animal_misc.bone", 1, 1)],
     4.6, 6.5, 2.3, "A playful river otter that follows closely along shorelines."),
    ("cliff_kid", "Cliff Kid", (172, 154, 124), "common.items.food.onion",
     [("common.items.crafting_ing.animal_misc.bone", 1, 2), ("common.items.food.onion", 1, 1)],
     4.2, 6.0, 2.5, "A sure-footed young goat that keeps near its owner on high paths."),
    ("dusk_owl", "Dusk Owl", (110, 92, 138), "common.items.food.meat.bird_raw",
     [("common.items.crafting_ing.animal_misc.feather", 2, 3)],
     5.6, 9.0, 3.8, "A dusk owl that glides behind its owner and hoots at night."),
]

RUIN_DEFS = [
    ("broken_watchpost", "Broken Watchpost", "A fallen stone watchpost with one standing corner and a loot chest."),
    ("sunken_chapel", "Sunken Chapel", "A small chapel ruin with a cracked altar and mossy pillars."),
    ("mossy_shrine", "Mossy Shrine", "A roadside shrine overgrown with moss and wild flowers."),
    ("tumbled_arch", "Tumbled Arch", "A collapsed stone arch with scattered carved blocks."),
    ("old_mill", "Old Mill", "A ruined mill house with a broken wheel bed and grain sacks."),
    ("militia_barracks", "Militia Barracks", "A roofless barracks ruin with weapon pegs and a cache."),
    ("well_court", "Well Court", "A dry courtyard with a broken well and stone benches."),
    ("signal_tower", "Signal Tower", "A low signal tower stump with a rusted beacon frame."),
    ("hermit_hut", "Hermit Hut", "A crumbled stone hut with a hearth and a hidden note chest."),
    ("bridge_abutment", "Bridge Abutment", "The old stone footings of a lost bridge over a dry gully."),
    ("shepherd_wall", "Shepherd Wall", "A shepherd shelter behind a low winding stone wall."),
    ("fallen_gate", "Fallen Gate", "A village gate ruin with iron hinges and a mossy threshold."),
]

BOOKS = [
    ("book_roads_of_the_reach", "The Roads of the Reach", "Book", "Archivist Selka of the Green Road",
     "Every road in the overworld was first a footpath worn by shepherds and peddlers. The old surveyors followed those tracks with rope and brass compass, then set milestones at each day of walking. A traveller who reads the stones can cross from the western meadows to the eastern coast without once losing the way. When the signs are broken, look for the low stone cairns; they still mark the safe fords."),
    ("book_hearth_and_home", "Hearth and Home", "Book", "Mason Orrin Vale",
     "A house in the overworld is built from what the land gives nearby. Oak frames rise from valley timber, cobble footings from river stone, and thatch or slate closes the roof. The chimney sits at the heart of the plan so smoke keeps the rafters dry. Villagers judge a new home by its door and its hearth; both should face the morning sun and stand clear of flood water."),
    ("book_ruins_of_the_old_kingdom", "Ruins of the Old Kingdom", "Book", "Brother Anselm",
     "The small ruins scattered across the hills are the bones of an older kingdom. Its masons cut stone from local quarries and built watchposts, shrines and little chapels within sight of one another. Their beacon towers carried news in a single night. No written crown survives, only broken arches, mossy pillars and store rooms that still hold a few forgotten coins."),
    ("book_tide_and_harbour", "Tide and Harbour", "Book", "Harbourmaster Elia Crane",
     "The sea keeps its own calendar. A harbour wakes with the ebb and sleeps with the flood, and every dock board learns to read the weed line on the pilings. Fishermen watch the gulls before they watch the clouds. When the wind turns cold from the north, bring the small boats above the high-water mark and double the mooring ropes."),
    ("book_fields_and_seasons", "Fields and Seasons", "Book", "Yara Fields",
     "Good soil is darker than poor soil and holds together in the hand. Turn the earth after the last frost and mix in old straw or leaves. Water in the morning so the leaves dry before evening, and pull weeds while their roots are shallow. A ripe crop is ready when its colour deepens and the stalk loosens at the base. Save the strongest seeds for the next year."),
    ("book_beasts_of_meadow_and_wood", "Beasts of Meadow and Wood", "Book", "Ranger Maren Ash",
     "Most wild creatures want distance more than they want a fight. Give a herd a wide berth and it will move on without trouble. Foxes and cats hunt at dusk, while finches and small birds call at first light. Footprints in soft earth tell the careful reader what passed by and how long ago. A patient watcher sees more wildlife than a noisy hunter ever will."),
    ("note_bakery_order", "Bakery Order", "Note", "Baker Tilda",
     "Three sacks of flour and one basket of apples are needed before noon. The east oven is cracked along the back wall, so use the west oven only. Keep the dough covered while the market opens; the birds are bold this week. Leave the empty sacks folded by the back door for collection."),
    ("note_guard_roster", "Guard Roster", "Note", "Captain Brann",
     "Night watch is doubled at the south gate while the harvest carts arrive. Lanterns must be checked at dusk and again at midnight. The old watchpost on the ridge is unsafe, so patrols should stay on the main road and avoid the broken floor stones. Report any smoke beyond the ruins at once."),
    ("note_millers_receipt", "Miller's Receipt", "Note", "Miller Osmond",
     "Received from the village council two new millstones and six iron wedges. The axle was greased with one pot of tallow. The north wheel now turns cleanly, though it knocks when the water is low. Balance for this work is one copper coin and two sacks of barley paid at the harvest."),
    ("note_travellers_directions", "Traveller's Directions", "Note", "An unnamed merchant",
     "Follow the path east until the old shrine stands alone in a ring of stones. Turn south there and cross the low stone bridge; the village gate is visible from the far bank. Do not cut through the marsh reeds. If the weather turns, the shepherd wall offers the only dry shelter for a mile in any direction."),
    ("note_herbalist_recipe", "Herbalist's Recipe", "Note", "Herbalist Nessa",
     "Steep the green leaves in hot water for a short while, then add a spoon of honey. Drink it warm for a sore throat. Do not mix with the dark mushrooms that grow on old stumps. The blue flowers beside the stream are harmless and sweet, and the yellow ones should never be eaten."),
    ("note_bridge_engineers", "Bridge Engineer's Notes", "Note", "Engineer Halden",
     "The old footings still carry weight if the joints stay dry. Replace the missing stones with matching cut blocks and pack the gaps with gravel. Never set a pier in the river current itself; angle it against the bank instead. Inspect the arches after every flood and clear driftwood before it stacks against the stone."),
    ("note_shepherds_count", "Shepherd's Count", "Note", "Shepherd Col",
     "Sixty ewes, twelve lambs and one old ram. Two lambs are small and should stay near the hut at night. The north fence has a broken rail near the hawthorn tree. Clip the wool before the warm rains begin and store the fleeces in the dry loft above the sheep pen."),
    ("note_carpenters_tally", "Carpenter's Tally", "Note", "Master Joiner Hal",
     "Oak beams for the hall roof: twelve long, six short. Pine boards for the loft floor: forty widths. Four brass nails for the door hinges and one iron ring for the well rope. The dark wood is reserved for the wardrobe and dresser ordered by the innkeeper. Do not plane the cherry boards until they dry."),
    ("note_festival_plan", "Festival Plan", "Note", "Headwoman Mira",
     "Hang the coloured banners from the hall eaves to the market square. Set tables in a long line down the street and keep the centre clear for dancing. The cooks need four pots and two ovens from dawn. At dusk, light the lanterns and set one guard at each end of the square."),
    ("note_clinic_ledger", "Clinic Ledger", "Note", "Healer Rook",
     "Three patients treated for fever and sent home with willow tea. One broken wrist set and wrapped. Two minor cuts cleaned and bandaged. We are low on clean cloth and need more boiled water jars. The next wagon from the coast should bring new bandages and a jar of honey."),
    ("note_river_crossing", "River Crossing", "Note", "Boatman Edd",
     "The river is shallow at the gravel bar two hundred paces upstream of the old bridge. Cross there with a pole and keep to the left of the white water. After heavy rain the bar disappears, so wait for the water to fall. Never try to swim a loaded cart across at the bend."),
    ("note_library_donation", "Library Donation", "Note", "Keeper Orla",
     "This shelf was given by the families of Green Road in memory of the old surveyors. Please return every volume to its place and keep food away from the pages. A note found loose in a book should be handed to the keeper. The reading room is open from first light until the evening bell."),
    ("note_ruin_survey", "Ruin Survey", "Note", "Surveyor Pell",
     "The small ruins on the eastern ridge share the same stone and mortar. Each has one doorway facing west and a small niche opposite it. Many have a dry store room beneath the floor. Mark every foundation corner and do not disturb the covered stones; a full plan can be drawn from the measurements."),
    ("note_fishermans_almanac", "Fisherman's Almanac", "Note", "Old Tomas",
     "Fish rise early in calm weather and shelter under banks when the wind is strong. Use small bait for the river and a bright lure for deeper water. The lake fish are proud of the hook and fight hard near the reeds. Always return the smallest catches so the water stays rich for the next season."),
]

VILLAGER_LINES = [
    ("baker", "Fresh loaves are out of the oven. Mind the hot tray on the counter."),
    ("farmer", "The rain came just in time for the seedlings. The field should do well now."),
    ("blacksmith", "Bring me good ore and I will make a blade that lasts a lifetime."),
    ("fisherman", "The river was calm this morning. I brought back a fine basket of perch."),
    ("innkeeper", "Take a seat by the hearth. There is stew and warm bread until dusk."),
    ("merchant", "I carry cloth from the coast and tools from the hill towns. Have a look."),
    ("carpenter", "That beam needs another nail. Hold the ladder steady for me, will you?"),
    ("herbalist", "Mind the nettles by the path. A little dock leaf takes the sting away."),
    ("cook", "Keep the pot stirred while I fetch water, or the stew will catch on the bottom."),
    ("mason", "Good stone is honest work. Every wall we build will outlast us both."),
    ("weaver", "The loom is singing today. These wool blankets will keep the winter out."),
    ("shepherd", "The flock is quiet tonight. That usually means the wolves are far off."),
    ("storekeeper", "We have room for one more sack of grain if you can help me lift it."),
    ("healer", "Rest and clean water do more good than most people believe."),
    ("stablehand", "Your horse will need a rubdown after that long road from the valley."),
    ("priest", "The shrine is open to every traveller, whether they carry coin or not."),
    ("teacher", "The children learned their letters well this week. They will read the old signs soon."),
    ("baker", "The apple tarts are still warm. Take two if you are heading out past the gate."),
    ("farmer", "Watch the fence line near the wood. The goats found a gap there yesterday."),
    ("fisherman", "If you see the water turn dark before a storm, come in early and tie up your boat."),
]

GUARD_LINES = [
    ("gate", "Halt there. State your name and business before you pass this gate."),
    ("gate", "The road is open, but keep your weapons peace-tied inside the walls."),
    ("gate", "Mind the curfew bell. After dark, only lanterns on the wall will guide you."),
    ("gate", "We have had reports of trouble near the old ruin. Stay on the marked path."),
    ("night", "All is quiet on the wall tonight. Keep your lantern where I can see it."),
    ("night", "The watchpost on the ridge is abandoned. Do not camp inside those broken walls."),
    ("night", "I heard something moving in the brush. Stand clear while I take a look."),
    ("night", "The gates close at dusk. If you are outside then, wait at the roadside shelter."),
    ("rain", "The path turns to mud after rain. Keep to the stones or you will lose a boot."),
    ("rain", "The river is high this morning. The low crossing is not safe for carts."),
    ("rain", "Lightning struck the old mill last night. We are checking the roof for damage."),
    ("market", "Make way for the market carts. Keep the lane open for the wagons."),
    ("market", "Watch your purse in the crowd. The market draws quick fingers as well as honest ones."),
    ("market", "A quarrel broke out by the baker's stall. Move along and let the watch handle it."),
    ("patrol", "The west road is clear. The watchtower reported smoke from the far ridge."),
    ("patrol", "Report any broken signs or blocked paths to the captain at the gatehouse."),
    ("patrol", "A shepherd lost a lamb near the bridge. If you see it, send word to the watch."),
    ("patrol", "Keep your horse to a walk through the village. The children play in the street."),
    ("hunt", "Keep clear of the woods at night. Something large has been killing the lambs."),
    ("hunt", "We set snares along the fence line. Do not touch them; the trapper will collect them."),
]

AMBIENCE_CUES = [
    ("r5_morning_birds", "Dawn Meadow Birds", "voxygen.audio.ambience.r5_morning_birds", 7.0,
     "ForestBirds1", "A bright dawn layer of meadow birds and soft wingbeats."),
    ("r5_meadow_wind", "Meadow Wind", "voxygen.audio.ambience.r5_meadow_wind", 8.0,
     "ForestBirds2", "A slow open-field wind with grass rustle and distant leaves."),
    ("r5_village_hearth", "Village Hearth Murmur", "voxygen.audio.ambience.r5_village_hearth", 7.0,
     "VillageChatter", "Warm hearth crackle and quiet village talk from the square."),
    ("r5_river_rapids", "River Rapids", "voxygen.audio.ambience.r5_river_rapids", 8.0,
     "ForestBirds3", "A clear shallow river running over gravel and stones."),
    ("r5_ruin_dusk", "Ruin at Dusk", "voxygen.audio.ambience.r5_ruin_dusk", 7.0,
     "ForestBirds4", "A low evening wind through broken arches and dry ivy."),
    ("r5_highland_snow", "Highland Snow Wind", "voxygen.audio.ambience.r5_highland_snow", 8.0,
     "Crickets", "A thin cold wind over high snowy ground."),
]

MUSIC_CUES = [
    ("r5_hearth_road", "Hearth Road", "voxygen.audio.soundtrack.overworld.r5_hearth_road", 9.0,
     "Day", "Grassland", "A warm walking melody for a road between villages."),
    ("r5_emerald_canopy", "Emerald Canopy", "voxygen.audio.soundtrack.overworld.r5_emerald_canopy", 10.0,
     "Day", "Forest", "A gentle layered theme for deep green forest paths."),
    ("r5_silver_coast", "Silver Coast", "voxygen.audio.soundtrack.overworld.r5_silver_coast", 9.0,
     "Day", "Lake", "A bright water theme with rising and falling phrases."),
    ("r5_red_mesa", "Red Mesa", "voxygen.audio.soundtrack.overworld.r5_red_mesa", 10.0,
     "Day", "Desert", "A dry, steady rhythm for desert and savannah travel."),
    ("r5_frost_hollow", "Frost Hollow", "voxygen.audio.soundtrack.overworld.r5_frost_hollow", 9.0,
     "Night", "Snowland", "A quiet night theme for cold hills and snowfields."),
    ("r5_ruin_bells", "Ruin Bells", "voxygen.audio.soundtrack.overworld.r5_ruin_bells", 10.0,
     "Night", "Mountain", "A slow bell-like theme for old ruins under moonlight."),
]

FURNITURE = [
    ("bench_oak", "Oak Bench"), ("bench_pine", "Pine Bench"), ("bench_birch", "Birch Bench"),
    ("bench_dark", "Dark Bench"), ("bench_cherry", "Cherry Bench"),
    ("stool_oak", "Oak Stool"), ("stool_pine", "Pine Stool"),
    ("stool_dark", "Dark Stool"), ("stool_cherry", "Cherry Stool"),
    ("wardrobe_oak", "Oak Wardrobe"), ("wardrobe_pine", "Pine Wardrobe"),
    ("wardrobe_birch", "Birch Wardrobe"), ("wardrobe_dark", "Dark Wardrobe"),
    ("wardrobe_cherry", "Cherry Wardrobe"),
    ("dresser_oak", "Oak Dresser"), ("dresser_pine", "Pine Dresser"),
    ("dresser_birch", "Birch Dresser"), ("dresser_dark", "Dark Dresser"),
    ("dresser_cherry", "Cherry Dresser"),
    ("rug_red", "Red Woven Rug"), ("rug_blue", "Blue Woven Rug"),
    ("rug_green", "Green Woven Rug"), ("rug_gold", "Gold Woven Rug"),
    ("cot_oak", "Oak Camp Cot"), ("cot_pine", "Pine Camp Cot"),
    ("cot_birch", "Birch Camp Cot"),
    ("footstool_oak", "Oak Footstool"), ("footstool_dark", "Dark Footstool"),
    ("mirror_brass", "Brass Mirror"), ("mirror_oak", "Oak Mirror"),
]


def write_lf(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def write_vox(path: Path, seed: int) -> None:
    """Write a small, valid MagicaVoxel VOX model with a distinct creature shape."""
    size = 8
    voxels = []
    body_colour = 1 + (seed % 12)
    for x in range(2, 6):
        for y in range(3, 6):
            for z in range(1, 4):
                voxels.append((x, y, z, body_colour))
    for x in range(4, 7):
        for y in range(3, 5):
            for z in range(3, 5 + (seed % 2)):
                voxels.append((x, y, z, 1 + ((seed + 3) % 12)))
    for z in range(0, 2):
        voxels.append((2 + (seed % 2), 3, z, body_colour))
        voxels.append((5 - (seed % 2), 5, z, body_colour))
    if seed % 2 == 0:
        for y in range(1, 3):
            voxels.append((1, y, 2 + (seed % 2), body_colour))
    else:
        for z in range(4, 6):
            voxels.append((6, 4, z, 1 + ((seed + 6) % 12)))
    # Deduplicate identical voxel cells.
    voxels = sorted(set(voxels))[:256]

    def chunk(cid: bytes, content: bytes, children: bytes = b"") -> bytes:
        return cid + struct.pack("<I", len(content)) + struct.pack("<I", len(children)) + content + children

    size_chunk = chunk(b"SIZE", struct.pack("<III", size, size, size))
    xyzi_content = struct.pack("<I", len(voxels)) + b"".join(bytes(v) for v in voxels)
    xyzi_chunk = chunk(b"XYZI", xyzi_content)
    children = size_chunk + xyzi_chunk
    main = chunk(b"MAIN", b"", children)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"VOX " + struct.pack("<I", 150) + main)


def write_pet_texture(path: Path, rgb: tuple[int, int, int], seed: int) -> None:
    img = Image.new("RGBA", (64, 64), (rgb[0], rgb[1], rgb[2], 255))
    px = img.load()
    for y in range(64):
        for x in range(64):
            if (x + seed * 3) % 13 == 0 or (y + seed) % 11 == 0:
                px[x, y] = (min(255, rgb[0] + 30), min(255, rgb[1] + 24), min(255, rgb[2] + 18), 255)
            elif (x // 8 + y // 8 + seed) % 2 == 0:
                px[x, y] = (max(0, rgb[0] - 22), max(0, rgb[1] - 18), max(0, rgb[2] - 14), 255)
    # Two dark eyes so the texture reads as a creature face.
    for ex, ey in ((24, 26), (40, 26)):
        for dy in range(-3, 4):
            for dx in range(-3, 4):
                if dx * dx + dy * dy <= 8:
                    px[ex + dx, ey + dy] = (24, 20, 28, 255)
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path, format="PNG")


def write_ogg(path: Path, samples: np.ndarray) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    pcm = np.clip(samples * 32767.0, -32768, 32767).astype("<i2")
    with tempfile.TemporaryDirectory() as td:
        wav = Path(td) / "s.wav"
        with wave.open(str(wav), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(SR)
            w.writeframes(pcm.tobytes())
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-ac", "1",
             "-c:a", "libvorbis", "-q:a", "3", str(path)],
            check=True,
        )


def normalized(x: np.ndarray, peak: float = 0.5) -> np.ndarray:
    m = float(np.max(np.abs(x))) or 1.0
    return (x / m * peak).astype(np.float32)


def tone_sequence(notes, seconds: float, seed: int) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(SR * seconds)
    t = np.arange(n, dtype=np.float32) / SR
    out = np.zeros(n, dtype=np.float32)
    note_len = seconds / max(1, len(notes))
    for i, freq in enumerate(notes):
        i0 = int(i * note_len * SR)
        i1 = min(n, int((i + 1) * note_len * SR))
        tt = np.arange(i1 - i0, dtype=np.float32) / SR
        env = np.sin(np.pi * np.clip(tt / max(note_len, 1e-3), 0, 1)) ** 1.2
        out[i0:i1] += (np.sin(2 * np.pi * freq * tt) * 0.6 + np.sin(4 * np.pi * freq * tt) * 0.12) * env
    # Soft breath noise and a smooth fade at each end.
    noise = rng.standard_normal(n).astype(np.float32) * 0.012
    out = out + noise
    fade = np.minimum(1.0, np.minimum(t / 0.4, (seconds - t) / 0.4).clip(0, 1))
    return normalized(out * fade, 0.48)


def ambience_samples(seed: int, seconds: float) -> np.ndarray:
    rng = np.random.default_rng(seed)
    n = int(SR * seconds)
    t = np.arange(n, dtype=np.float32) / SR
    base = np.cumsum(rng.standard_normal(n).astype(np.float32))
    base = base - np.linspace(base[0], base[-1], n, dtype=np.float32)
    base = base / (np.max(np.abs(base)) or 1.0)
    # Low-pass style smoothing by mixing short moving averages.
    kernel = np.ones(64, dtype=np.float32) / 64.0
    smooth = np.convolve(base, kernel, mode="same")
    swell = 0.65 + 0.35 * np.sin(2 * np.pi * (0.08 + seed * 0.01) * t + seed)
    if seed % 2 == 0:
        chirp_f = 900.0 + (seed * 170) % 1200
        calls = np.zeros(n, dtype=np.float32)
        for start in np.arange(0.4, seconds - 0.5, 0.9):
            i0 = int(start * SR)
            ln = int(0.16 * SR)
            tt = np.arange(ln, dtype=np.float32) / SR
            calls[i0:i0 + ln] += np.sin(2 * np.pi * chirp_f * tt) * np.sin(np.pi * tt / 0.16) ** 2 * 0.25
        x = smooth * 0.6 * swell + calls
    else:
        x = smooth * 0.8 * swell + rng.standard_normal(n).astype(np.float32) * 0.03
    fade = np.minimum(1.0, np.minimum(t / 0.5, (seconds - t) / 0.5).clip(0, 1))
    return normalized(x * fade, 0.42)


def voice_samples(seed: int) -> np.ndarray:
    rng = np.random.default_rng(1000 + seed)
    seconds = 0.5 + (seed % 5) * 0.07
    n = int(SR * seconds)
    t = np.arange(n, dtype=np.float32) / SR
    base = 135.0 + (seed % 9) * 12.0
    vibrato = 1.0 + 0.025 * np.sin(2 * np.pi * (5.0 + seed % 3) * t)
    phase = 2 * np.pi * np.cumsum(base * vibrato) / SR
    sig = np.sin(phase) * 0.55 + np.sin(phase * 2.0) * 0.22 + np.sin(phase * 3.0) * 0.1
    # Syllable-like amplitude bumps.
    syl = 0.55 + 0.45 * np.sin(2 * np.pi * (2.5 + (seed % 4) * 0.6) * t + seed) ** 2
    env = np.minimum(1.0, np.minimum(t / 0.05, (seconds - t) / 0.08).clip(0, 1))
    sig = sig * syl * env + rng.standard_normal(n).astype(np.float32) * 0.015
    return normalized(sig, 0.4)


def write_data_files() -> None:
    # Pets, models, textures and drop tables.
    pet_entries = []
    for i, (pid, name, rgb, tame, drops, speed, max_d, stay_d, desc) in enumerate(PET_DEFS):
        assert item_exists(tame), tame
        for item, _, _ in drops:
            assert item_exists(item), item
        write_vox(PETS_DIR / f"{pid}.vox", i + 1)
        write_pet_texture(PET_TEX_DIR / f"{pid}.png", rgb, i + 1)
        lines = ["[", "    (1.0, All(["]
        for item, lo, hi in drops:
            lines.append(f'        MultiDrop(Item("{item}"), {lo}, {hi}),')
        lines.extend(["    ])),", "]", ""])
        write_lf(PET_LOOT_DIR / f"{pid}.ron", "\n".join(lines))
        pet_entries.append(
            "    (\n"
            f"        id: {ron_str(pid)},\n"
            f"        name: {ron_str(name)},\n"
            f"        description: {ron_str(desc)},\n"
            f"        model: {ron_str(f'assets/voxygen/voxel/overworld_pets/{pid}.vox')},\n"
            f"        texture: {ron_str(f'assets/voxygen/texture/overworld_pets/{pid}.png')},\n"
            f"        drop_table: {ron_str(f'common.loot_tables.creature.overworld_pets.{pid}')},\n"
            f"        drop_file: {ron_str(f'assets/common/loot_tables/creature/overworld_pets/{pid}.ron')},\n"
            f"        spawn_rule: {ron_str(f'overworld_round5:pets:{pid}')},\n"
            f"        taming_item: {ron_str(tame)},\n"
            f"        follow_mode: {ron_str('Follow')},\n"
            f"        max_follow_distance: {max_d:.1f},\n"
            f"        stay_distance: {stay_d:.1f},\n"
            f"        follow_speed: {speed:.1f},\n"
            "    ),"
        )
    write_lf(CONTENT / "pets.ron", "[\n" + "\n".join(pet_entries) + "\n]\n")

    # Ruins that spawn in the overworld places plan.
    ruin_entries = [
        "    (\n"
        f"        id: {ron_str(rid)},\n"
        f"        name: {ron_str(name)},\n"
        f"        description: {ron_str(desc)},\n"
        "        spawn_rule: \"overworld_places:ruin_small\",\n"
        f"        layout: {i},\n"
        "    ),"
        for i, (rid, name, desc) in enumerate(RUIN_DEFS)
    ]
    write_lf(CONTENT / "ruins.ron", "[\n" + "\n".join(ruin_entries) + "\n]\n")

    # Readable books and notes.
    book_entries = [
        "    (\n"
        f"        id: {ron_str(bid)},\n"
        f"        title: {ron_str(title)},\n"
        f"        kind: {ron_str(kind)},\n"
        f"        author: {ron_str(author)},\n"
        f"        body: {ron_str(body)},\n"
        "    ),"
        for bid, title, kind, author, body in BOOKS
    ]
    write_lf(CONTENT / "books.ron", "[\n" + "\n".join(book_entries) + "\n]\n")

    # Voice lines and real audio files.
    voice_entries = []
    for i, (role, line) in enumerate(VILLAGER_LINES + GUARD_LINES):
        speaker = "Villager" if i < len(VILLAGER_LINES) else "Guard"
        prefix = "villager" if speaker == "Villager" else "guard"
        vid = f"{prefix}_{role}_{i + 1:02d}"
        rel = f"assets/voxygen/audio/sfx/utterance/overworld_round5/{vid}.ogg"
        write_ogg(ROOT / rel, voice_samples(i + 1))
        voice_entries.append(
            "    (\n"
            f"        id: {ron_str(vid)},\n"
            f"        speaker: {ron_str(speaker)},\n"
            f"        role: {ron_str(role)},\n"
            f"        line: {ron_str(line)},\n"
            f"        file: {ron_str(rel)},\n"
            "    ),"
        )
    write_lf(CONTENT / "voice_lines.ron", "[\n" + "\n".join(voice_entries) + "\n]\n")

    # Ambience and music cues with real files.
    amb_entries = []
    amb_manifest_entries = []
    for i, (cid, name, path, secs, tag, desc) in enumerate(AMBIENCE_CUES):
        rel = f"assets/voxygen/audio/ambience/{cid}.ogg"
        write_ogg(ROOT / rel, ambience_samples(i + 1, secs))
        amb_entries.append(
            "    (\n"
            f"        id: {ron_str(cid)},\n"
            f"        name: {ron_str(name)},\n"
            f"        path: {ron_str(path)},\n"
            f"        file: {ron_str(rel)},\n"
            f"        seconds: {secs:.1f},\n"
            f"        tag: {ron_str(tag)},\n"
            f"        description: {ron_str(desc)},\n"
            "    ),"
        )
        amb_manifest_entries.append(
            "        (\n"
            f"            path: {ron_str(path)},\n"
            f"            tag: {tag},\n"
            "            looping: true,\n"
            "            start: 0,\n"
            f"            end: {int(secs * SR)},\n"
            "        ),"
        )
    write_lf(CONTENT / "ambience_cues.ron", "[\n" + "\n".join(amb_entries) + "\n]\n")

    music_entries = []
    music_manifest_entries = []
    for i, (cid, title, path, secs, timing, biome, desc) in enumerate(MUSIC_CUES):
        rel = f"assets/voxygen/audio/soundtrack/overworld/{cid}.ogg"
        notes = [220.0 + i * 18.0, 277.2 + i * 16.0, 329.6 + i * 14.0, 440.0 + i * 12.0,
                 329.6 + i * 14.0, 277.2 + i * 16.0, 246.9 + i * 15.0, 220.0 + i * 18.0]
        write_ogg(ROOT / rel, tone_sequence(notes, secs, i + 31))
        music_entries.append(
            "    (\n"
            f"        id: {ron_str(cid)},\n"
            f"        title: {ron_str(title)},\n"
            f"        path: {ron_str(path)},\n"
            f"        file: {ron_str(rel)},\n"
            f"        length: {secs:.1f},\n"
            f"        timing: {ron_str(timing)},\n"
            f"        biome: {ron_str(biome)},\n"
            f"        description: {ron_str(desc)},\n"
            "    ),"
        )
        music_manifest_entries.append(
            "        Individual((\n"
            f"            title: {ron_str(title)},\n"
            f"            path: {ron_str(path)},\n"
            f"            length: {secs:.1f},\n"
            f"            timing: {timing},\n"
            "            weather: None,\n"
            f"            biomes: [({biome}, 1)],\n"
            "            sites: [Void],\n"
            "            music_state: Activity(Explore),\n"
            "            artist: (\"Amalgam Overworld\", None),\n"
            "        )),"
        )
    write_lf(CONTENT / "music_cues.ron", "[\n" + "\n".join(music_entries) + "\n]\n")

    furn_entries = [
        "    (\n"
        f"        id: {ron_str(fid)},\n"
        f"        name: {ron_str(name)},\n"
        f"        item_id: {ron_str('common.items.overworld_library.' + fid)},\n"
        f"        recipe_key: {ron_str('overworld_library_' + fid)},\n"
        "    ),"
        for fid, name in FURNITURE
    ]
    write_lf(CONTENT / "furniture.ron", "[\n" + "\n".join(furn_entries) + "\n]\n")

    # Register the new cues in the shipped audio manifests. Read and write
    # bytes so the mixed line endings of these files stay intact.
    amb_path = ROOT / "assets/voxygen/audio/ambience.ron"
    amb_raw = amb_path.read_bytes()
    if b"voxygen.audio.ambience.r5_morning_birds" not in amb_raw:
        marker = b"    tracks: [\r\n"
        if marker not in amb_raw:
            marker = b"    tracks: [\n"
        nl = b"\r\n" if marker.endswith(b"\r\n") else b"\n"
        insert = marker + nl.join(e.encode("utf-8") for e in amb_manifest_entries) + nl
        amb_raw = amb_raw.replace(marker, insert, 1)
        amb_path.write_bytes(amb_raw)

    music_path = ROOT / "assets/voxygen/audio/soundtrack.ron"
    music_raw = music_path.read_bytes()
    if b"voxygen.audio.soundtrack.overworld.r5_hearth_road" not in music_raw:
        marker = b"\n    ]\r\n)\r\n"
        if not music_raw.endswith(marker):
            marker = b"\n    ]\n)\n"
        assert music_raw.endswith(marker)
        nl = b"\n"
        insert = nl.join(e.encode("utf-8") for e in music_manifest_entries)
        music_raw = music_raw[:-len(marker)] + nl + insert + marker
        music_path.write_bytes(music_raw)

    print(f"pets: {len(pet_entries)}, ruins: {len(ruin_entries)}, books: {len(book_entries)}, "
          f"voice: {len(voice_entries)}, ambience: {len(amb_entries)}, music: {len(music_entries)}, "
          f"furniture: {len(furn_entries)}")


def main() -> None:
    write_data_files()


if __name__ == "__main__":
    main()
