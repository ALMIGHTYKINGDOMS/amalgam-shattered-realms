### This component hosts keys that are used in multiple places in UI
###
### Also, keys that don't fit into the existing files in the other UI
### components (such as those in the `hud` folder) can be placed here.
### This is part of an effort to minimize the creation of new localization
### files because:
### * New files have to be manually added as new components in weblate before
###   they can be translated.
### * Since the Weblate UI is used for translation, there is less need to limit
###   the size of files for making navigation easier.

## Buttons
common-singleplayer = Singleplayer
common-multiplayer = Multiplayer
common-servers = Servers
common-quit = Quit
common-settings = Settings
common-languages = Languages
common-interface = Interface
common-gameplay = Gameplay
common-controls = Controls
common-video = Graphics
common-sound = Sound
common-chat = Chat
common-networking = Networking
common-accessibility = Accessibility
common-resume = Resume
common-characters = Characters
common-close = Close
common-yes = Yes
common-no = No
common-back = Back
common-create = Create
common-okay = OK
common-add = Add
common-accept = Accept
common-decline = Decline
common-disclaimer = Disclaimer
common-cancel = Cancel
common-none = None
common-error = Error
common-automatic = Auto
common-empty = Empty
common-confirm = Confirm
common-delete_server = Delete Server
common-interface_settings = Interface Settings
common-gameplay_settings = Gameplay Settings
common-controls_settings = Controls Settings
common-video_settings = Graphics Settings
common-sound_settings = Sound Settings
common-language_settings = Language Settings
common-chat_settings = Chat Settings
common-networking_settings = Networking Settings
common-accessibility_settings = Accessibility Settings

## Messages
common-connection_lost =
    Connection lost!
    Did the server restart?
    Is the client up to date?

## Species
common-species-orc = Orc
common-species-human = Human
common-species-dwarf = Dwarf
common-species-elf = Elf
common-species-draugr = Draugr
common-species-danari = Danari

## Tools
common-weapons-axe = Axe
common-weapons-dagger = Dagger
common-weapons-greatsword = Greatsword
common-weapons-shortswords = Shortswords
common-weapons-sword = Sword
common-weapons-staff = Firestaff
common-weapons-bow = Bow
common-weapons-hammer = Hammer
common-weapons-general = General Combat
common-weapons-sceptre = Healing Sceptre
common-weapons-shield = Shield
common-weapons-spear = Spear
common-tool-debug = Debug
common-tool-farming = Farming Tool
common-tool-pick = Pickaxe
common-tool-shovel = Shovel
common-tool-mining = Mining
common-tool-instrument = Instrument
common-tool-throwable = Throwable

## Item Kinds
common-kind-modular_component = Modular Component
    .sword = Sword Component
    .axe = Axe Component
    .hammer = Hammer Component
    .bow = Bow Component
    .staff = Firestaff Component
    .sceptre = Sceptre Component

common-kind-glider = Glider
common-kind-consumable = Consumable
common-kind-utility = Utility
common-kind-ingredient = Ingredient
common-kind-block = Placeable Block
common-kind-recipegroup = Recipes
common-kind-quest = Quest
common-kind-lantern = Lantern
common-hands-one = One-Handed
common-hands-two = Two-Handed

## Character Generation
common-rand_appearance = Random appearance
common-rand_name = Random name

## Stats
common-stats-power = Power
common-stats-speed = Speed
common-stats-effect-power = Effect Power
common-stats-range = Range
common-stats-energy_efficiency = Energy Efficiency
common-stats-buff_strength = Buff/Debuff Strength
common-stats-armor = Armor
common-stats-poise_res = Stun Res
common-stats-energy_max = Max Energy
common-stats-energy_reward = Energy Reward
common-stats-precision_power = Crit Power
common-stats-stealth = Stealth
common-stats-slots = Slots
common-stats-durability = Durability

## Material names
common-material-metal = Metal
common-material-wood = Wood
common-material-stone = Stone
common-material-cloth = Cloth
common-material-hide = Hide

## Sprites
common-sprite-chest = Chest
common-sprite-mud = Mud
common-sprite-grave = Grave
common-sprite-crate = Crate

## Diary section titles
hud-diary-sections-skill_trees-title = Skill-Trees
hud-diary-sections-abilities-title = Abilities
hud-diary-sections-character-title = Character
hud-diary-sections-recipes-title = Recipes
hud-diary-sections-bestiary-title = Bestiary
hud-battle-mode = Battle Mode
hud-waypoint = Waypoint

## Game modes
main-singleplayer-mode = Mode
main-singleplayer-mode_settings = Mode Settings
main-singleplayer-mode_survival = Survival
main-singleplayer-mode_creative = Creative
main-singleplayer-mode_hardcore = Hardcore
main-singleplayer-mode_dead = DEAD
main-singleplayer-mode_dead_desc = This Hardcore world ended. It can be viewed but not entered.
main-singleplayer-goals_title = Early goals
main-singleplayer-goals_survival = Gather wood, craft tools, eat and drink, build a shelter, set a waypoint.
main-singleplayer-goals_creative = Fly with jump and sneak, build freely, pick items from the Creative palette.
main-singleplayer-goals_hardcore = One life. Survive, eat, drink and stay out of danger at night.
main-singleplayer-hardcore_warning = Hardcore gives you one life. Death ends the world and it can never be entered again.
main-singleplayer-mode_locked = Hardcore worlds cannot change mode.
main-singleplayer-mode_switch_survival = Switch to Survival
main-singleplayer-mode_switch_creative = Switch to Creative
main-singleplayer-mode_settings_hint = Mode can be changed here for Survival and Creative worlds only.
esc_menu-switch_survival = Switch to Survival
hud-creative-palette = Creative Palette
hud-creative-search = Search
hud-creative-give = Give
hud-creative-time_day = Day
hud-creative-time_night = Night
hud-creative-weather_clear = Clear
hud-creative-weather_rain = Rain
hud-creative-weather_storm = Storm
hud-creative-spawn = Spawn
hud-creative-clone = Clone
hud-creative-delete = Delete
hud-needs = Hunger { $hunger } / Thirst { $thirst }
hud-survival-goals = Early goals: gather wood, craft tools, eat and drink, build a shelter, set a waypoint.

## Round 2 overworld features
main-singleplayer-difficulty = Difficulty
main-singleplayer-difficulty_hint = Peaceful has no hostile spawns. Hard raises damage and spawn rate.
main-singleplayer-difficulty_hardcore = Hardcore ignores the difficulty setting and always plays at Hard.
main-singleplayer-difficulty_peaceful = Peaceful
main-singleplayer-difficulty_normal = Normal
main-singleplayer-difficulty_hard = Hard
hud-starter-guide = Starter goal { $step }/{ $total }: { $goal }
hud-starter-goal-wood = Get wood (pick up or chop a log)
hud-starter-goal-tool = Make a tool (craft or hold a tool)
hud-starter-goal-town = Find a town
hud-compass-guide = Nearest delve/nest: { $name }, { $distance } m { $direction }
hud-map-spawn-distance = Spawn: { $distance } m { $direction}
hud-map-delve-guide = Nearest delve/nest: { $name}, { $distance } m { $direction }
hud-trader-title = Starter Trader
hud-trader-sell = Sell junk for coins
hud-trader-buy = Buy
hud-trader-coins = coins
hud-trader-locked = Locked
hud-trader-level = Level
hud-trader-sell_list = Trader buys
hud-trader-repair = Repair worn tool (6 coins)
hud-trader-coins_note = shown in chat after each trade

## Round 3 overworld story and journal
hud-journal-title = Journal
hud-journal-active = Active quests
hud-journal-done = Done
hud-journal-failed = Failed
hud-journal-track = Track
hud-journal-tracked = Tracked
hud-journal-empty = No active quests. Walk near a town giver to accept one.
hud-journal-level = Level
hud-journal-xp = XP
hud-journal-max_level = max level
hud-journal-day = Day
hud-journal-tab_quests = Quests
hud-journal-tab_chapters = Chapters
hud-journal-open = Open
hud-journal-back = Back
hud-journal-prev = Prev
hud-journal-next = Next
hud-journal-page = Page
hud-journal-locked = Locked
hud-journal-open_state = Open
hud-journal-in_progress = In progress
hud-journal-done_state = Done
hud-journal-daily = Daily
hud-journal-daily_day = Daily quest day
hud-compass-quest = Quest: { $name } - { $step } ({ $distance } m { $direction })
