hud-show_tips = Show Tips
hud-quests = Quests
hud-you_died = You Died
hud-waypoint_saved = Waypoint Saved
hud-sp_arrow_txt = SP
hud-inventory_full = Inventory Full
hud-someone_else = someone else
hud-another_group = another group
hud-owned_by_for_secs = Owned by { $name } for { $secs } secs
hud-press_key_to_show_debug_info_fmt = Press { $key } to show debug info
hud-press_key_to_toggle_keybindings_fmt = Press { $key } to toggle key bindings
hud-press_key_to_toggle_debug_info_fmt = Press { $key } to toggle debug info
hud-items_lost_dur = Your equipped items have lost Durability.
hud-items_will_lose_dur = Your equipped items will lose Durability.
hud-hardcore_char_deleted = This hardcore character has been deleted.
hud-hardcore_will_char_deleted = This hardcore character will be deleted.
hud-press_key_to_respawn = Press { $key } to respawn at the last campfire you visited.
hud-press_key_to_give_up = Hold { $key } to give up and die.
hud-press_key_to_return_to_char_menu = Press { $key } to return to the character menu.
hud-downed_recieving_help = Recieving help.
hud-tutorial_btn = Tutorial
hud-tutorial_click_here = Press [ { $key } ] to free your cursor and click this button!
hud-tutorial_elements = Crafting
hud-temp_quest_headline = Greetings traveller!
hud-temp_quest_text =
    To begin your journey you could start looking through this village and gather some supplies.

    You are welcome to take whatever you need on your journey!

    Look at the bottom right of the screen to find various things like your bag, the crafting menu and the map.

    The crafting stations allow you to create armor, weapons, food and much more!

    The wild animals all around town are a great source of Animal Hide to create some protection against the dangers of the world.

    Whenever you feel ready, try to get even better equipment from the many challenges marked on your map!
hud-spell = Spells
hud-diary = Diary
hud-free_look_indicator =
{ $toggle ->
[0] Free look active. Press { $key } to disable.
*[other] Free look active. Stop holding { $key } to disable.
}
hud-camera_clamp_indicator = Camera vertical clamp active. Press { $key } to disable.
hud-auto_walk_indicator = Auto walk/swim active
hud-zoom_lock_indicator-remind = Zoom locked
hud-zoom_lock_indicator-enable = Camera zoom locked
hud-zoom_lock_indicator-disable = Camera zoom unlocked
hud-activate = Activate
hud-deactivate = Deactivate
hud-collect = Collect
hud-pick_up = Pick up
hud-open = Open
hud-steal = Steal
hud-use = Use
hud-read = Read
hud-unlock-requires = Open with { $item }
hud-steal-requires = Steal with { $item }
hud-unlock-consumes = Use { $item } to open
hud-steal-consumes = Use { $item } to steal
hud-mine = Mine
hud-dig = Dig
hud-mine-needs_pickaxe = Needs Pickaxe
hud-mine-needs_shovel = Needs Shovel
hud-mine-needs_unhandled_case = Needs ???
hud-talk = Talk
hud-help = Help
hud-pet = Pet
hud-trade = Trade
hud-mount = Mount
hud-follow = Follow Me
hud-stay = Stay Here
hud-sit = Sit
hud-waypoint_interact = Set Waypoint
hud-steer = Steer
hud-rest = Rest
hud-portal = Portal

-server = Server
-client = Client
hud-init-stage-singleplayer = Starting singleplayer server...
hud-init-stage-server-db-migrations = [{ -server }]: Applying database migrations...
hud-init-stage-server-db-vacuum = [{ -server }]: Cleaning up database...
hud-init-stage-server-worldsim-erosion = [{ -server }]: Erosion { $percentage } %
hud-init-stage-server-worldsim-erosion_time_left =
    .days = { $n ->
      [one] ~{ $n } day remaining
      *[other] ~{ $n } days remaining
    }
    .hours = { $n ->
      [one] ~{ $n } hour remaining
      *[other] ~{ $n } hours remaining
    }
    .minutes = { $n ->
      [one] ~{ $n } minute remaining
      *[other] ~{ $n } minutes remaining
    }
    .seconds = { $n ->
      [one] ~{ $n } second remaining
      *[other] ~{ $n } seconds remaining
    }
hud-init-stage-server-worldciv-civcreate = [{ -server }]: Generated { $generated } out of { $total } civilizations
hud-init-stage-server-worldciv-site = [{ -server }]: Generating sites...
hud-init-stage-server-economysim = [{ -server }]: Simulating economy...
hud-init-stage-server-spotgen = [{ -server }]: Generating spots...
hud-init-stage-server-starting = [{ -server }]: Starting server...
hud-init-stage-multiplayer = Starting multiplayer
hud-init-stage-client-connection-establish = [{ -client }]: Establishing connection to server...
hud-init-stage-client-request-server-version = [{ -client }]: Waiting for server version...
hud-init-stage-client-authentication = [{ -client }]: Authenticating...
hud-init-stage-client-load-init-data = [{ -client }]: Loading initialization data from server...
hud-init-stage-client-starting-client = [{ -client }]: Preparing Client...
hud-init-stage-client-requesting-plugins = [{ -client }]: Requesting Plugins...
hud-init-stage-render-pipeline = Creating render pipeline ({ $done }/{ $total })

hud-tutorial-disable = Permanently disable tutorial hints

hud-edit-refused-no_permission = You do not have permission to edit terrain here.
hud-edit-refused-protected_region = This area is protected. You can only edit inside your build areas.
hud-edit-refused-insufficient_items = You do not have the item needed to place that block.
hud-edit-refused-invalid_item = The selected item is not a placeable block.
hud-edit-refused-invalid_target = That block cannot be placed or mined there.
hud-edit-refused-out_of_reach = That block is too far away.
hud-edit-refused-duplicate_request = That edit request was already handled.
hud-edit-refused-storage_unavailable = Terrain storage is unavailable. The edit was not saved.
hud-edit-refused-rate_limited = You are editing too quickly. Wait a moment.
hud-edit-refused-edit_limit = The stored edit limit was reached. An admin must clear old edits.
hud-edit-refused-claim_denied = This land is claimed by a kingdom. Only its owner and officers can build here.
hud-edit-refused-claim_required = Farm plots must be placed inside your kingdom's claim.
hud-edit-refused-claim_limit = Your kingdom has reached its claim or farm limit.
hud-edit-refused-claim_too_close = Too close to another kingdom's claim.
hud-edit-refused-already_in_kingdom = You already belong to a kingdom. One claim per player is allowed by default.
hud-kingdom-title = Kingdom: { $name }
hud-kingdom-title-none = Kingdom
hud-kingdom-owner = Owner: { $owner }
hud-kingdom-role-label = Your role
hud-kingdom-role-owner = Owner
hud-kingdom-role-officer = Officer
hud-kingdom-role-member = Member
hud-kingdom-role-none = Visitor
hud-kingdom-stats = Level { $level } | Treasury { $treasury } coins
hud-kingdom-status-ok = Status: all supplied
hud-kingdom-status-short = Status: short of { $short }
hud-kingdom-shortage-villagers = villagers
hud-kingdom-shortage-treasury = treasury
hud-kingdom-shortage-upkeep = upkeep
hud-kingdom-shortage-villagers-reason = Villagers: { $villagers } alive of { $capacity } capacity. Build more farms or a Town Hall, or recruit villagers. A town needs { $town } villagers.
hud-kingdom-shortage-treasury-reason = Treasury: { $treasury } coins, but the cheapest unit costs { $cost }.
hud-kingdom-shortage-upkeep-reason = Upkeep: { $upkeep } coins/day, but the treasury has { $treasury } coins. Units desert when upkeep cannot be paid.
hud-kingdom-claim = Claim: { $size } blocks across, center ({ $x }, { $y })
hud-kingdom-farms = Farms: { $farms }/{ $max_farms } | Villagers: { $villagers }/{ $capacity } (cap { $max_villagers })
hud-kingdom-jobs = Jobs: { $farms } farm, { $water } water, { $haulers } storehouse
hud-kingdom-units = Units: { $count }/{ $max } | Upkeep { $upkeep } coins/day | Town needs { $town } villagers
hud-kingdom-unit-stats = { $name }: cost { $cost } coins, upkeep { $upkeep }/day | ATK { $attack } DEF { $defense } HP { $health }
hud-kingdom-buildings = Capital: { $capital } | Barracks: { $barracks } | Storehouse upgrade: { $storehouse }
hud-kingdom-built = built
hud-kingdom-not-built = not built
hud-kingdom-members = Members ({ $count })
hud-kingdom-storehouse = Storehouse: { $items }
hud-kingdom-storehouse-empty = Storehouse: empty
hud-kingdom-storage = Storage: { $used }/{ $total } used | Storehouse Upgrade adds { $bonus }
hud-kingdom-yield = Daily yield per worked farm: { $coins } coins, { $amount } { $item }
hud-kingdom-hint = /kingdom invite <player> | /kingdom unit <militia|archer|knight> | /kingdom resize <half> | /kingdom host <realm> | /kingdom realms | Place a Town Hall to set your capital; grow villagers to become a town.
hud-kingdom-log-founded = Day { $day }: Founded as { $detail }
hud-kingdom-log-capital_set = Day { $day }: Capital set at { $detail }
hud-kingdom-log-level_up = Day { $day }: Reached level { $detail }
hud-kingdom-log-unit_recruited = Day { $day }: Recruited { $unit }
hud-kingdom-log-claim_attacked = Day { $day }: Claim attacked by { $detail }
hud-kingdom-no-kingdom = No kingdom. Place a Kingdom Banner to found one.
hud-kingdom-banner-hint = Craft a Kingdom Banner at a crafting bench, then place it on the ground.
hud-kingdom-banner-open = Open Kingdom
hud-kingdom-recruit = Recruit Villager
hud-kingdom-close = Close
hud-kingdom-war = War with { $enemy } ({ $side }) | Siege score { $score }/{ $capture } | Ends day { $deadline }
hud-kingdom-war-none = At peace. No active war.
hud-kingdom-war-side-attacker = attacking
hud-kingdom-war-side-defender = defending
hud-kingdom-war-target = Enemy claim: { $name } at ({ $x }, { $y }), { $gap } blocks away
hud-kingdom-war-targets-none = No other claims in sight.
hud-kingdom-war-declare = Declare war on { $name } ({ $cost } coins)
hud-kingdom-make-peace = Make Peace
hud-kingdom-rally = Rally Army
hud-kingdom-army-rallying = Army rallying at the town hall ({ $count }/{ $max })
hud-kingdom-army-marching = Army marching on { $target }
hud-kingdom-army-idle = Army waiting for orders
hud-kingdom-log-war_declared = Day { $day }: War declared with { $detail }
hud-kingdom-log-peace_made = Day { $day }: Peace made with { $detail }
hud-kingdom-log-claim_captured = Day { $day }: Claim captured { $detail }
hud-kingdom-log-war_ended = Day { $day }: War ended with { $detail }; defender keeps the land
hud-kingdom-log-capital_moved = Day { $day }: Capital moved to ({ $detail })
hud-kingdom-foreign = Viewing another kingdom.
hud-kingdom-trade-offer-btn = Offer Trade Pact
hud-kingdom-ruler = Ruler: { $ruler } | Dynasty: { $dynasty }
hud-kingdom-heir = Heir: { $heir } | Ruler absent for { $days } days
hud-kingdom-heir-none = none
hud-kingdom-tax = Tax rate: { $rate }% (max { $max }%) | Happiness { $happiness } | Growth needs { $threshold } | Growth: { $growth }
hud-kingdom-growth-allowed = allowed
hud-kingdom-growth-blocked = blocked
hud-kingdom-trade-none = Trade: no pacts or offers.
hud-kingdom-trade-pact = Trade pact with { $partner } | Next caravan day { $next } | { $goods } x{ $amount } | { $coins } coins to each treasury
hud-kingdom-trade-outgoing = Trade offer sent to { $name } on day { $day }
hud-kingdom-trade-incoming = Incoming trade offer from { $name }
hud-kingdom-trade-offer = Trade with { $name }
hud-kingdom-trade-accept = Accept trade: { $name }
hud-kingdom-contracts-none = Contract board: build a Town Hall to unlock 3 jobs.
hud-kingdom-contracts = Contract board ({ $count } jobs)
hud-kingdom-contract-row = - { $kind }: { $target } ({ $progress }/{ $required }) | { $reward } coins
hud-kingdom-contract-deliver_goods = Deliver goods
hud-kingdom-contract-kill_mob = Kill a realm mob
hud-kingdom-contract-mine_node = Mine a node
hud-kingdom-contract-deliver = Deliver { $target } ({ $progress }/{ $required }) for { $reward } coins
hud-kingdom-set-heir = Set heir: { $name }
hud-kingdom-abdicate-btn = Abdicate to { $name }
hud-kingdom-log-trade_pact_signed = Day { $day }: Trade pact signed with { $detail }
hud-kingdom-log-caravan_arrived = Day { $day }: Caravan arrived from { $detail }
hud-kingdom-log-caravan_raided = Day { $day }: Caravan raided by { $detail }
hud-kingdom-log-heir_set = Day { $day }: Heir set to { $detail }
hud-kingdom-log-abdicated = Day { $day }: Abdicated to { $detail }
hud-kingdom-log-succession = Day { $day }: Heir { $detail } took the throne after ruler absence
hud-kingdom-log-contract_completed = Day { $day }: Contract complete { $detail }
hud-kingdom-log-tax_changed = Day { $day }: Tax rate set to { $detail }
hud-kingdom-building-farm = Farm
hud-kingdom-building-mine = Mine
hud-kingdom-building-storehouse = Storehouse
hud-kingdom-building-barracks = Barracks
hud-kingdom-building-town_hall = Town Hall
hud-kingdom-happiness-sources = Happiness sources: base { $base } | tax { $tax } | tavern { $tavern } | full storehouse { $full }
hud-kingdom-building-levels = Building levels: Farm L{ $farm } | Mine L{ $mine } | Storehouse L{ $storehouse } | Barracks L{ $barracks } | Town Hall L{ $town_hall } | Job time { $job_time }%
hud-kingdom-new-buildings = Buildings: Mine { $mine } | Sawmill { $sawmill } | Quarry { $quarry } | Tavern { $tavern } | Walls { $walls }/{ $max_walls } | Gates { $gates }/{ $max_gates }
hud-kingdom-worker-jobs = Workers: farm { $farm }, mine { $mine }, sawmill { $sawmill }, quarry { $quarry }, tavern { $tavern }, water { $water }, storehouse { $haulers }
hud-kingdom-upgrade-btn = { $building } L{ $level }->{ $next } ({ $coins }c, { $goods }g)
hud-kingdom-found-btn = Found Kingdom ({ $coins } coins, { $goods } goods)
hud-kingdom-found-hint = Enter a name for your kingdom, then press Found Kingdom.
hud-kingdom-job-build = Building plan
hud-kingdom-job-upgrade = Building upgrade
hud-kingdom-job-expand = Expand claim to { $size } blocks
hud-kingdom-builders = Builders: { $builders } | Build speed { $speed }%
hud-kingdom-cancel-job-btn = Cancel job ({ $coins }c, { $goods }g back)
hud-kingdom-expand-btn = Expand claim to { $size } ({ $coins }c, { $goods }g)
hud-kingdom-town-building = { $name } L{ $level } at ({ $x }, { $y }) | price { $price } | stock { $stock } | { $staff }
hud-kingdom-shop-staffed = staffed
hud-kingdom-shop-unstaffed = needs a villager
hud-kingdom-upgrade-town-btn = Upgrade { $name } to L{ $level } ({ $coins }c, { $goods }g)
hud-kingdom-school = School L{ $level }: { $students } students | jobs { $jobs } | spell { $spell }
hud-kingdom-drama = Drama: boost { $boost } until day { $until } | event { $event }
hud-kingdom-festival = Festival: boost { $boost } until day { $until }
hud-kingdom-play-btn = Put on a play
hud-kingdom-festival-btn = Hold festival ({ $coins } coins)
hud-kingdom-enchant-btn = Enchant Rare+ gear ({ $coins } coins + rare material)
hud-kingdom-enchanted = Enchanted gear: { $abilities }
hud-kingdom-need-food = Town need: food is low. Build a Grain Farm, Orchard or Fishing Dock.
hud-kingdom-need-happiness = Town need: happiness is low. Build a Tavern, Well, Bathhouse or Festival Grounds.
hud-kingdom-need-defence = Town need: no defence. Build a Barracks, walls or gates.
hud-kingdom-need-crime = Town need: crime is high. Build a School or Bathhouse and train guards.
hud-kingdom-log-build_plan_placed = Day { $day }: Build plan placed: { $detail }
hud-kingdom-log-build_completed = Day { $day }: Building complete: { $detail }
hud-kingdom-log-building_upgraded = Day { $day }: Building upgraded: { $detail }
hud-kingdom-log-claim_expanded = Day { $day }: Claim expanded to half-extent { $detail }
hud-kingdom-log-drama_played = Day { $day }: Drama played about { $detail }
hud-kingdom-log-festival_held = Day { $day }: Festival held, new settlers { $detail }
hud-kingdom-log-enchanted = Day { $day }: Enchanted { $detail }
hud-kingdom-job-scholar = Scholar
hud-kingdom-job-healer = Healer
hud-kingdom-job-mage = Mage
hud-kingdom-job-officer = Officer
hud-kingdom-roles = Town jobs: { $scholars } scholars, { $healers } healers, { $mages } mages, { $officers } officers
hud-kingdom-ledger = Coin ledger: { $entries }
hud-kingdom-ledger-entry = Day { $day }: +{ $coins_in } in, -{ $coins_out } out ({ $label })
hud-kingdom-offices = Kingdom roles:
hud-kingdom-office = { $name }: { $holder } | { $unlock }
hud-kingdom-office-vacant = vacant
hud-kingdom-office-steward = Steward
hud-kingdom-office-captain = Captain
hud-kingdom-office-scholar = Scholar
hud-kingdom-office-steward-unlock = Unlocks +10% tax income and the daily coin ledger bonus
hud-kingdom-office-captain-unlock = Unlocks +1 army unit cap and +2 town guard
hud-kingdom-office-scholar-unlock = Unlocks +5% build speed and better school lessons
hud-kingdom-diplomacy = Diplomacy:
hud-kingdom-diplomacy-line = { $name }: { $state }
hud-kingdom-diplomacy-peace = peace
hud-kingdom-diplomacy-trade = trade
hud-kingdom-diplomacy-war = war
hud-kingdom-need-target = Need: { $need } -> build { $name } at ({ $x }, { $y }, { $z })
hud-kingdom-need-selected = Selected need: build { $name } at ({ $x }, { $y }, { $z })
hud-kingdom-need-focus-btn = Select need spot
hud-kingdom-enchant-item = Item enchantment: { $ability }
hud-kingdom-role-btn = Make { $name } ({ $holder })
hud-kingdom-role-remove-btn = Remove { $name }
hud-kingdom-log-war_host_raised = Day { $day }: War host raised for { $detail }
hud-kingdom-log-realm_conquered = Day { $day }: Conquered realm { $detail }
hud-kingdom-log-realm_lost = Day { $day }: Realm lost to { $detail }
hud-kingdom-log-realm_tribute = Day { $day }: Realm tribute { $detail }
hud-kingdom-war-host-marching = marching
hud-kingdom-war-host-in_realm = fighting in the realm
hud-kingdom-war-host-garrisoned = defending the realm
hud-kingdom-war-host-defeated = defeated
