"""Update Hearthwake mob/boss manifest entries for own animations, sounds and models."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
REALM = ROOT / "assets" / "common" / "realm_art" / "mob_art.ron"
OVERWORLD = ROOT / "assets" / "common" / "overworld_art" / "mob_art.ron"

text = REALM.read_text(encoding="utf-8", newline="\n")


def patch_block(match: re.Match) -> str:
    block = match.group(0)
    if 'realm: "hearthwake_reach"' not in block:
        return block
    block = block.replace(
        "assets/common/realm_art/animations/hearthbound.ron",
        "assets/common/realm_art/animations/hearthbound_hearthwake.ron",
    )
    if "sound_family:" not in block:
        block = re.sub(
            r'(\n        animation: "[^"]+",)',
            r'\1\n        sound_family: "hearthwake",',
            block,
        )
    return block


text = re.sub(r"    \(\n.*?\n    \),", patch_block, text, flags=re.S)

if 'id: "kiln_wraith"' not in text:
    bosses = '''    (
        id: "kiln_wraith",
        realm: "hearthwake_reach",
        family: "hearthbound",
        dress: "hearthwake_boss",
        model: "assets/voxygen/voxel/realm_mobs/kiln_wraith.vox",
        texture: "assets/voxygen/texture/realm_mobs/hearthwake_reach/kiln_wraith.png",
        animation: "assets/common/realm_art/animations/hearthwake_boss.ron",
        sound_family: "hearthwake_boss",
    ),
    (
        id: "forge_heart_warden",
        realm: "hearthwake_reach",
        family: "hearthbound",
        dress: "hearthwake_boss",
        model: "assets/voxygen/voxel/realm_mobs/forge_heart_warden.vox",
        texture: "assets/voxygen/texture/realm_mobs/hearthwake_reach/forge_heart_warden.png",
        animation: "assets/common/realm_art/animations/hearthwake_boss.ron",
        sound_family: "hearthwake_boss",
    ),
'''
    idx = text.rstrip().rfind(")")
    text = text[:idx] + bosses + text[idx:]
REALM.write_text(text, encoding="utf-8", newline="\n")

ow = OVERWORLD.read_text(encoding="utf-8", newline="\n")
old = '''            id: "ashen_warden",
            name: "Ashen Warden",
            body: "haniwa_general",
            group: "bosses",
            archetype: "biped_large",
            model: "assets/voxygen/voxel/overworld_mobs/ashen_warden.vox",
            texture: "assets/voxygen/texture/overworld_mobs/ashen_warden.png",
            animation: "assets/common/overworld_art/animations/biped_large.ron",
            sound_family: "giant",'''
new = '''            id: "ashen_warden",
            name: "Ashen Warden",
            body: "haniwa_general",
            group: "bosses",
            archetype: "biped_large",
            model: "assets/voxygen/voxel/overworld_mobs/ashen_warden.vox",
            texture: "assets/voxygen/texture/overworld_mobs/ashen_warden.png",
            animation: "assets/common/realm_art/animations/hearthwake_boss.ron",
            sound_family: "hearthwake_boss",'''
if old in ow:
    ow = ow.replace(old, new)
    OVERWORLD.write_text(ow, encoding="utf-8", newline="\n")
print("manifest updated")
