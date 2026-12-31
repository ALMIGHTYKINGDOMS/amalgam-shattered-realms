# Seamcraft trait list

Source: `common/src/seamcraft.rs` (uncommitted work that adds 12 traits to the
6 traits already in HEAD).

## The 12 new traits

| Trait | Family | What it does | Tradeoff | Conflicts | Where it is used |
| --- | --- | --- | --- | --- | --- |
| Brutal | Martial | Heavy strikes: tool Power +16%. | −10% attack speed | Deft | `TRAIT_ROWS`, item `seam_traits`, locale, generic seam modifiers |
| Deft | Martial | Quick strikes: tool Speed +10%, armor PrecisionPower +10%. | −8% maximum health | Brutal | `TRAIT_ROWS`, starter sword/gladius/bow, boss definitions in `common/src/bosses.rs`, locale, generic seam modifiers |
| Vigilant | Martial | Buff strength: tool BuffStrength +14%, armor PoiseResilience +10%. | −6% movement speed | none | `TRAIT_ROWS`, starter greatsword, armor `seam_traits`, boss definitions, locale, generic seam modifiers |
| Duelist | Martial | Longer reach: tool Range +12%, armor EnergyReward +8%. | −8% maximum energy | none | `TRAIT_ROWS`, starter sword/gladius, boss definitions in `common/src/bosses.rs`, locale, generic seam modifiers |
| Frostbound | Elemental | Cold strikes: tool EffectPower +12%, armor Protection +10%. | −8% attack speed | Emberbound | `TRAIT_ROWS`, armor `seam_traits`, locale, generic seam modifiers |
| Venombound | Elemental | Poison power: tool EffectPower +16%, armor EnergyReward +8%. | −8% maximum health | Tidetouched | `TRAIT_ROWS`, armor `seam_traits`, locale, generic seam modifiers |
| Tempestbound | Elemental | Storm buffs: tool BuffStrength +12%, armor EnergyMax +8%. | −10% jump height | none | `TRAIT_ROWS`, starter bow, armor `seam_traits`, locale, generic seam modifiers |
| Verdant | Primal | Growth buffs: tool BuffStrength +16%, armor EnergyMax +12%. | +15% durability drain | Hollowbound | `TRAIT_ROWS`, armor `seam_traits`, locale, generic seam modifiers and durability drain |
| Wildheart | Primal | Wide strikes: tool Range +10%, armor EnergyMax +12%. | −8% movement speed | none | `TRAIT_ROWS`, armor `seam_traits`, locale, generic seam modifiers |
| Runebound | Arcane | Rune reach and energy: tool Range +16%, armor EnergyReward +10%. | −8% energy efficiency | none | `TRAIT_ROWS`, armor `seam_traits`, server seam tests, locale, generic seam modifiers |
| Hollowbound | Arcane | Raw power: tool Power +18%. | +20% durability drain | Verdant | `TRAIT_ROWS`, armor `seam_traits`, server persistence and seam tests, locale, generic seam modifiers and durability drain |
| Seamweaver | Arcane | Fine seam: tool EnergyEfficiency +12%, armor PrecisionPower +8%. | −8% recovery speed | none | `TRAIT_ROWS`, armor `seam_traits`, locale, generic seam modifiers |

The 6 older traits are Keen, Relentless, Emberbound, Tidetouched, Stonewrought
and Stormcalled. The file also adds the `Arcane` family and the
`ToolPayoffStat`, `ArmorPayoffStat`, `TraitPayoff`, `TraitRow`, `TradeoffStat`
and modifier structs that all 18 traits use.

## Shared code paths

- Rules and payoffs: `common/src/seamcraft.rs` (`TRAIT_ROWS`, `SeamState`).
- Gear stats: `common/src/comp/inventory/item/mod.rs` (`tool_stats`,
  `armor_stats`), `tool.rs` (`stats_with_seam`), `armor.rs`
  (`stats_with_seam`), and `common/src/combat.rs`.
- Character tradeoffs: `common/src/comp/inventory/seam.rs`
  (`equipped_seam_character_modifiers`) applied in `common/systems/src/buff.rs`.
- Durability drain: `Item::increment_damage` in
  `common/src/comp/inventory/item/mod.rs`, saved in server persistence.
- Client display: `voxygen/src/ui/widgets/seam_text.rs` uses the trait `id()`
  for locale keys; `item_tooltip.rs` shows seam trait lines; `seam_summary_lines`
  and `base_traits_lines` drive the tooltip.
- HUD: `voxygen/src/hud/crafting.rs` Seamcraft tab works at a Seamforge and
  lists the traits present on both items.
- Server checks: `server/src/events/inventory_manip.rs` validates
  `CraftEvent::SeamFuse` at a Seamforge with `fuse_inventory`.
- Locale: `assets/voxygen/i18n/en/hud/crafting.ftl` has names, descriptions and
  tradeoff strings for all traits.
- Starter items: `assets/common/items/weapons/*/starter*.ron` carry all 18
  traits so every trait is available in play.
