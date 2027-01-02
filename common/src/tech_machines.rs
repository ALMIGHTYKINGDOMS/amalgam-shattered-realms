//! Create-style tech and automation machine rules for the overworld library.
//!
//! The block library adds power, processing, logistics and automation blocks.
//! This module gives every machine block a working rule in `common` and a small
//! deterministic grid simulation to prove that it does something real:
//!
//! * water wheels turn in flowing water, windmill sails turn in open air with a
//!   windmill bearing, hand cranks turn when cranked, and steam engines need a
//!   heated boiler next to a working furnace heater.
//! * shafts, cogwheels, gearboxes, clutches, gearshifts, belts, chain drives,
//!   bearings and flywheels carry or store rotation.
//! * processing machines (press, mixer, millstone, saw, crafter, crusher) run
//!   recipes when they receive rotation; drill, deployer, fan, funnel and chute
//!   move or change blocks and items.
//! * conveyors, vaults, tanks, pipes, pumps, depots and signal blocks move
//!   items and fluids or carry signals.
//! * the mechanical arm places and breaks blocks, and the blueprint table
//!   copies a built structure and places it again.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::overworld_blocks;

pub type Pos = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    North,
    East,
    South,
    West,
    Up,
    Down,
}

impl Direction {
    pub fn delta(self) -> Pos {
        match self {
            Direction::North => (0, -1),
            Direction::East => (1, 0),
            Direction::South => (0, 1),
            Direction::West => (-1, 0),
            Direction::Up => (0, -1),
            Direction::Down => (0, 1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineRole {
    Shaft,
    Cogwheel,
    Gearbox,
    Clutch,
    Gearshift,
    Belt,
    ChainDrive,
    Bearing,
    WindmillBearing,
    Casing,
    Structure,
    Tunnel,
    WaterWheel,
    WindmillSail,
    HandCrank,
    SteamEngine,
    Boiler,
    FurnaceHeater,
    Flywheel,
    Press,
    Mixer,
    Millstone,
    Saw,
    Drill,
    Crafter,
    Deployer,
    Crusher,
    Fan,
    Funnel,
    Chute,
    Conveyor,
    ItemVault,
    FluidTank,
    FluidPipe,
    ItemPipe,
    Pump,
    Depot,
    SignalButton,
    SignalLever,
    SignalPressurePlate,
    SignalWire,
    SignalLamp,
    SignalTimer,
    SignalGate,
    MechanicalArm,
    BlueprintTable,
}

fn strip_material_prefix(id: &str) -> &str {
    const PREFIXES: [&str; 8] = [
        "andesite_alloy_",
        "brass_",
        "copper_",
        "zinc_",
        "steel_",
        "iron_",
        "bronze_",
        "charge_crystal_",
    ];
    for prefix in PREFIXES {
        if let Some(rest) = id.strip_prefix(prefix) {
            return rest;
        }
    }
    id
}

/// Machine or part role for a library block id. Returns `None` for blocks that
/// are not tech machines or parts, such as natural stone or furniture.
pub fn role_for_id(id: &str) -> Option<MachineRole> {
    // Exact base blocks.
    let exact = match id {
        "andesite_alloy" => Some(MachineRole::Structure),
        "brass_block" => Some(MachineRole::Structure),
        "copper_block" | "zinc_block" | "steel_block" | "iron_block" | "bronze_block" => {
            Some(MachineRole::Structure)
        }
        "charge_crystal_block" => Some(MachineRole::Structure),
        "fluid_pipe" => Some(MachineRole::FluidPipe),
        "item_pipe" => Some(MachineRole::ItemPipe),
        "shaft" => Some(MachineRole::Shaft),
        "small_cogwheel" | "large_cogwheel" => Some(MachineRole::Cogwheel),
        "cogwheel_casing" => Some(MachineRole::Casing),
        "gearbox" => Some(MachineRole::Gearbox),
        "clutch" => Some(MachineRole::Clutch),
        "gearshift" => Some(MachineRole::Gearshift),
        "belt" => Some(MachineRole::Belt),
        "chain_drive" => Some(MachineRole::ChainDrive),
        "bearing" => Some(MachineRole::Bearing),
        "water_wheel" | "large_water_wheel" | "dark_water_wheel" => {
            Some(MachineRole::WaterWheel)
        }
        "windmill_sail" | "windmill_sail_white" | "windmill_sail_red" => {
            Some(MachineRole::WindmillSail)
        }
        "windmill_bearing" => Some(MachineRole::WindmillBearing),
        "hand_crank" => Some(MachineRole::HandCrank),
        "steam_engine" | "steam_engine_brass" => Some(MachineRole::SteamEngine),
        "boiler" | "boiler_copper" | "boiler_brass" | "boiler_steel" => {
            Some(MachineRole::Boiler)
        }
        "furnace_heater" => Some(MachineRole::FurnaceHeater),
        "flywheel" => Some(MachineRole::Flywheel),
        "mechanical_press" | "steel_mechanical_press" => Some(MachineRole::Press),
        "mechanical_mixer" => Some(MachineRole::Mixer),
        "millstone" => Some(MachineRole::Millstone),
        "mechanical_saw" => Some(MachineRole::Saw),
        "mechanical_drill" => Some(MachineRole::Drill),
        "mechanical_crafter" => Some(MachineRole::Crafter),
        "deployer" => Some(MachineRole::Deployer),
        "crusher" | "steel_crusher" => Some(MachineRole::Crusher),
        "fan" => Some(MachineRole::Fan),
        "funnel" => Some(MachineRole::Funnel),
        "chute" => Some(MachineRole::Chute),
        "conveyor_belt" | "conveyor_belt_brass" | "conveyor_belt_steel" => {
            Some(MachineRole::Conveyor)
        }
        "item_vault" => Some(MachineRole::ItemVault),
        "fluid_tank" => Some(MachineRole::FluidTank),
        "pump" => Some(MachineRole::Pump),
        "depot" => Some(MachineRole::Depot),
        "signal_button" => Some(MachineRole::SignalButton),
        "signal_lever" => Some(MachineRole::SignalLever),
        "signal_pressure_plate" => Some(MachineRole::SignalPressurePlate),
        "signal_wire" => Some(MachineRole::SignalWire),
        "signal_lamp" => Some(MachineRole::SignalLamp),
        "signal_timer" => Some(MachineRole::SignalTimer),
        "signal_receiver" | "signal_transmitter" | "signal_repeater" | "signal_comparator" => {
            Some(MachineRole::SignalGate)
        }
        "mechanical_arm" => Some(MachineRole::MechanicalArm),
        "blueprint_table" => Some(MachineRole::BlueprintTable),
        _ => None,
    };
    if exact.is_some() {
        return exact;
    }
    if let Some(rest) = id.strip_suffix("_casing") {
        let _ = rest;
        return Some(MachineRole::Casing);
    }
    if id.ends_with("_fluid_pipe") {
        return Some(MachineRole::FluidPipe);
    }
    if id.ends_with("_item_pipe") {
        return Some(MachineRole::ItemPipe);
    }
    if id == "charge_crystal_pillar" {
        return Some(MachineRole::Structure);
    }
    if id.ends_with("_tunnel") {
        return Some(MachineRole::Tunnel);
    }
    if id.ends_with("_slab") || id.ends_with("_stair") || id.ends_with("_wall") {
        return Some(MachineRole::Structure);
    }
    if matches!(
        strip_material_prefix(id),
        "shaft" | "small_cogwheel" | "large_cogwheel"
    ) {
        return Some(if strip_material_prefix(id) == "shaft" {
            MachineRole::Shaft
        } else {
            MachineRole::Cogwheel
        });
    }
    if id.ends_with("_shaft") {
        return Some(MachineRole::Shaft);
    }
    if id.ends_with("_small_cogwheel") || id.ends_with("_large_cogwheel") {
        return Some(MachineRole::Cogwheel);
    }
    if id.ends_with("_fluid_tank") {
        return Some(MachineRole::FluidTank);
    }
    if id.ends_with("_item_vault") {
        return Some(MachineRole::ItemVault);
    }
    if id.ends_with("_pump") {
        return Some(MachineRole::Pump);
    }
    if id.ends_with("_depot") {
        return Some(MachineRole::Depot);
    }
    if id.starts_with("signal_lamp_") {
        return Some(MachineRole::SignalLamp);
    }
    if id.ends_with("_mechanical_arm") {
        return Some(MachineRole::MechanicalArm);
    }
    if id.starts_with("blueprint_table_") {
        return Some(MachineRole::BlueprintTable);
    }
    let stripped = strip_material_prefix(id);
    let role = match stripped {
        "mechanical_press" => MachineRole::Press,
        "mechanical_mixer" => MachineRole::Mixer,
        "millstone" => MachineRole::Millstone,
        "mechanical_saw" => MachineRole::Saw,
        "mechanical_drill" => MachineRole::Drill,
        "mechanical_crafter" => MachineRole::Crafter,
        "deployer" => MachineRole::Deployer,
        "crusher" => MachineRole::Crusher,
        "fan" => MachineRole::Fan,
        "funnel" => MachineRole::Funnel,
        "chute" => MachineRole::Chute,
        "grating" | "riveted_plate" | "beam" | "panel" | "vent" => MachineRole::Structure,
        _ => return None,
    };
    Some(role)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemStack {
    pub item: String,
    pub count: u32,
}

impl ItemStack {
    pub fn new(item: impl Into<String>, count: u32) -> Self {
        Self {
            item: item.into(),
            count,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rotation {
    pub rpm: u32,
    pub direction: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmMode {
    Break,
    Place,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blueprint {
    pub width: i32,
    pub height: i32,
    pub blocks: Vec<(i32, i32, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct MachineEnv {
    /// Cells that contain flowing water. A water wheel needs this on its cell.
    pub flowing_water: HashSet<Pos>,
    /// Cells open to the sky. Windmill sails need this on their cell.
    pub open_air: HashSet<Pos>,
    /// Cells with active heat. A furnace heater or a boiler in this set is hot.
    pub heated: HashSet<Pos>,
    /// Cells whose hand crank is being turned this tick.
    pub cranked: HashSet<Pos>,
    /// Cells with an entity standing on a pressure plate.
    pub entity_present: HashSet<Pos>,
}

#[derive(Clone, Debug, Default)]
struct SignalState {
    active: bool,
    button_ticks: u32,
    lever_on: bool,
    timer_period: u32,
}

#[derive(Clone, Debug, Default)]
pub struct MachineWorld {
    pub cells: HashMap<Pos, String>,
    pub inventories: HashMap<Pos, Vec<ItemStack>>,
    pub fluids: HashMap<Pos, u32>,
    pub loose_items: HashMap<Pos, Vec<ItemStack>>,
    pub rotation: HashMap<Pos, Rotation>,
    pub progress: HashMap<Pos, u32>,
    stored_rotation: HashMap<Pos, u32>,
    clutch_engaged: HashMap<Pos, bool>,
    gearshift_reverse: HashMap<Pos, bool>,
    facing: HashMap<Pos, Direction>,
    arm_mode: HashMap<Pos, ArmMode>,
    pub arm_buffer: HashMap<Pos, Vec<ItemStack>>,
    signals: HashMap<Pos, SignalState>,
    signal_active: HashSet<Pos>,
    pub blueprints: HashMap<Pos, Blueprint>,
    pub time: u64,
    pub env: MachineEnv,
}

pub const FLUID_TANK_CAPACITY: u32 = 8000;
pub const ITEM_VAULT_CAPACITY: u32 = 4096;

pub struct MachineRecipe {
    pub inputs: &'static [(&'static str, u32)],
    pub output: &'static str,
    pub output_count: u32,
    pub ticks: u32,
}

/// Processing recipe for a processing machine role. Item ids are real library
/// items so the test can check the result against the catalog.
pub fn recipe_for(role: MachineRole) -> Option<MachineRecipe> {
    let recipe = match role {
        MachineRole::Press => MachineRecipe {
            inputs: &[("common.items.overworld_library.iron_block", 1)],
            output: "common.items.overworld_library.iron_riveted_plate",
            output_count: 1,
            ticks: 2,
        },
        MachineRole::Mixer => MachineRecipe {
            inputs: &[
                ("common.items.overworld_library.andesite_alloy", 1),
                ("common.items.overworld_library.zinc_block", 1),
            ],
            output: "common.items.overworld_library.brass_block",
            output_count: 1,
            ticks: 4,
        },
        MachineRole::Millstone => MachineRecipe {
            inputs: &[("common.items.overworld_library.quartz_ore", 1)],
            output: "common.items.overworld_library.quartz_bricks",
            output_count: 2,
            ticks: 3,
        },
        MachineRole::Saw => MachineRecipe {
            inputs: &[("common.items.overworld_library.wood_oak_log", 1)],
            output: "common.items.overworld_library.wood_oak_planks",
            output_count: 2,
            ticks: 2,
        },
        MachineRole::Crafter => MachineRecipe {
            inputs: &[("common.items.overworld_library.wood_oak_planks", 2)],
            output: "common.items.overworld_library.wood_oak_fence",
            output_count: 1,
            ticks: 3,
        },
        MachineRole::Crusher => MachineRecipe {
            inputs: &[("common.items.overworld_library.andesite_ore", 1)],
            output: "common.items.overworld_library.raw_andesite",
            output_count: 2,
            ticks: 2,
        },
        _ => return None,
    };
    Some(recipe)
}

impl MachineWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_block(&mut self, pos: Pos, id: impl Into<String>) {
        self.cells.insert(pos, id.into());
    }

    pub fn remove_block(&mut self, pos: Pos) {
        self.cells.remove(&pos);
    }

    pub fn block_at(&self, pos: Pos) -> Option<&str> {
        self.cells.get(&pos).map(String::as_str)
    }

    fn role_at(&self, pos: Pos) -> Option<MachineRole> {
        self.cells.get(&pos).and_then(|id| role_for_id(id))
    }

    pub fn set_facing(&mut self, pos: Pos, direction: Direction) {
        self.facing.insert(pos, direction);
    }

    pub fn facing_at(&self, pos: Pos) -> Direction {
        self.facing
            .get(&pos)
            .copied()
            .unwrap_or(Direction::Down)
    }

    pub fn set_clutch(&mut self, pos: Pos, engaged: bool) {
        self.clutch_engaged.insert(pos, engaged);
    }

    pub fn set_gearshift(&mut self, pos: Pos, reverse: bool) {
        self.gearshift_reverse.insert(pos, reverse);
    }

    pub fn set_arm_mode(&mut self, pos: Pos, mode: ArmMode) {
        self.arm_mode.insert(pos, mode);
    }

    pub fn arm_mode_at(&self, pos: Pos) -> ArmMode {
        self.arm_mode.get(&pos).copied().unwrap_or(ArmMode::Break)
    }

    pub fn insert_item(&mut self, pos: Pos, item: &str, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        let entry = self.inventories.entry(pos).or_default();
        if let Some(stack) = entry.iter_mut().find(|s| s.item == item) {
            stack.count += count;
        } else {
            entry.push(ItemStack::new(item, count));
        }
        0
    }

    pub fn items_at(&self, pos: Pos) -> &[ItemStack] {
        self.inventories
            .get(&pos)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn item_count(&self, pos: Pos, item: &str) -> u32 {
        self.items_at(pos)
            .iter()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    pub fn take_item(&mut self, pos: Pos, item: &str, count: u32) -> bool {
        let Some(stacks) = self.inventories.get_mut(&pos) else {
            return false;
        };
        let available: u32 = stacks
            .iter()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum();
        if available < count {
            return false;
        }
        let mut left = count;
        for stack in stacks.iter_mut() {
            if stack.item == item && left > 0 {
                let take = stack.count.min(left);
                stack.count -= take;
                left -= take;
            }
        }
        stacks.retain(|s| s.count > 0);
        true
    }

    pub fn add_loose_item(&mut self, pos: Pos, item: &str, count: u32) {
        self.loose_items
            .entry(pos)
            .or_default()
            .push(ItemStack::new(item, count));
    }

    pub fn loose_items_at(&self, pos: Pos) -> &[ItemStack] {
        self.loose_items
            .get(&pos)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn fill_fluid(&mut self, pos: Pos, amount: u32) -> u32 {
        let current = self.fluids.get(&pos).copied().unwrap_or(0);
        let accepted = amount.min(FLUID_TANK_CAPACITY.saturating_sub(current));
        self.fluids.insert(pos, current + accepted);
        amount - accepted
    }

    pub fn drain_fluid(&mut self, pos: Pos, amount: u32) -> u32 {
        let current = self.fluids.get(&pos).copied().unwrap_or(0);
        let drained = amount.min(current);
        self.fluids.insert(pos, current - drained);
        drained
    }

    pub fn fluid_at(&self, pos: Pos) -> u32 {
        self.fluids.get(&pos).copied().unwrap_or(0)
    }

    pub fn press_button(&mut self, pos: Pos) {
        let state = self.signals.entry(pos).or_default();
        state.button_ticks = 10;
    }

    pub fn toggle_lever(&mut self, pos: Pos) {
        let state = self.signals.entry(pos).or_default();
        state.lever_on = !state.lever_on;
    }

    pub fn set_timer_period(&mut self, pos: Pos, period: u32) {
        let state = self.signals.entry(pos).or_default();
        state.timer_period = period.max(1);
    }

    pub fn signal_at(&self, pos: Pos) -> bool {
        self.signals.get(&pos).map(|s| s.active).unwrap_or(false)
            || self.signal_active.contains(&pos)
    }

    pub fn rotation_at(&self, pos: Pos) -> Rotation {
        self.rotation.get(&pos).copied().unwrap_or_default()
    }

    /// True when the block at `pos` should show its running look.
    pub fn is_running_at(&self, pos: Pos) -> bool {
        match self.role_at(pos) {
            Some(MachineRole::SignalLamp) => self.signal_at(pos),
            Some(_) => self.rotation_at(pos).rpm > 0,
            None => false,
        }
    }

    /// Recompute rotation without advancing time. Used by the live bridge to
    /// decide whether a machine may pull items this tick.
    pub fn refresh_rotation(&mut self) {
        self.update_rotation();
        self.tick_power_helpers();
    }

    pub fn depot_deposit(&mut self, pos: Pos, item: &str, count: u32) {
        self.insert_item(pos, item, count);
    }

    pub fn depot_withdraw(&mut self, pos: Pos, item: &str, count: u32) -> bool {
        self.take_item(pos, item, count)
    }

    pub fn copy_blueprint(&self, origin: Pos, width: i32, height: i32) -> Blueprint {
        let mut blocks = Vec::new();
        for dy in 0..height {
            for dx in 0..width {
                let pos = (origin.0 + dx, origin.1 + dy);
                if let Some(id) = self.cells.get(&pos) {
                    blocks.push((dx, dy, id.clone()));
                }
            }
        }
        Blueprint {
            width,
            height,
            blocks,
        }
    }

    pub fn place_blueprint(&mut self, blueprint: &Blueprint, origin: Pos, replace: bool) -> usize {
        let mut placed = 0;
        for (dx, dy, id) in &blueprint.blocks {
            let pos = (origin.0 + dx, origin.1 + dy);
            if replace || !self.cells.contains_key(&pos) {
                self.cells.insert(pos, id.clone());
                placed += 1;
            }
        }
        placed
    }

    fn facing_target(&self, pos: Pos) -> Pos {
        let dir = self.facing_at(pos);
        (pos.0 + dir.delta().0, pos.1 + dir.delta().1)
    }

    fn is_container_role(role: Option<MachineRole>) -> bool {
        matches!(role, Some(MachineRole::ItemVault | MachineRole::Depot))
    }

    fn valid_item(item: &str) -> bool {
        !item.starts_with("common.items.overworld_library.__") && item != "__solid"
    }

    /// Advance the simulation by one tick.
    pub fn tick(&mut self) {
        self.time += 1;
        self.update_signals();
        self.update_rotation();
        self.tick_power_helpers();
        self.tick_machines();
        self.tick_logistics();
    }

    fn adjacent4(pos: Pos) -> [Pos; 4] {
        [
            (pos.0 + 1, pos.1),
            (pos.0 - 1, pos.1),
            (pos.0, pos.1 + 1),
            (pos.0, pos.1 - 1),
        ]
    }

    fn boiler_is_heated(&self, boiler: Pos) -> bool {
        if self.env.heated.contains(&boiler) {
            return true;
        }
        Self::adjacent4(boiler).iter().any(|p| {
            self.role_at(*p) == Some(MachineRole::FurnaceHeater)
                && self.env.heated.contains(p)
        })
    }

    fn tick_power_helpers(&mut self) {
        // Furnace heaters and boilers just hold heat state in this model. The
        // boiler needs an active heater or direct heat; steam engines check it.
    }

    fn conducts(role: MachineRole) -> bool {
        matches!(
            role,
            MachineRole::Shaft
                | MachineRole::Cogwheel
                | MachineRole::Gearbox
                | MachineRole::Clutch
                | MachineRole::Gearshift
                | MachineRole::Belt
                | MachineRole::ChainDrive
                | MachineRole::Bearing
                | MachineRole::WindmillBearing
                | MachineRole::Flywheel
        )
    }

    fn is_machine_consumer(role: MachineRole) -> bool {
        matches!(
            role,
            MachineRole::Press
                | MachineRole::Mixer
                | MachineRole::Millstone
                | MachineRole::Saw
                | MachineRole::Drill
                | MachineRole::Crafter
                | MachineRole::Deployer
                | MachineRole::Crusher
                | MachineRole::Fan
                | MachineRole::Conveyor
                | MachineRole::Pump
                | MachineRole::MechanicalArm
        )
    }

    fn direct_source(&self, pos: Pos, role: MachineRole) -> Option<Rotation> {
        match role {
            MachineRole::WaterWheel => self
                .env
                .flowing_water
                .contains(&pos)
                .then_some(Rotation { rpm: 16, direction: 1 }),
            MachineRole::WindmillSail => {
                let has_bearing = Self::adjacent4(pos)
                    .iter()
                    .any(|p| self.role_at(*p) == Some(MachineRole::WindmillBearing));
                (self.env.open_air.contains(&pos) && has_bearing)
                    .then_some(Rotation { rpm: 12, direction: 1 })
            }
            MachineRole::HandCrank => self
                .env
                .cranked
                .contains(&pos)
                .then_some(Rotation { rpm: 8, direction: 1 }),
            MachineRole::SteamEngine => {
                let heated_boiler = Self::adjacent4(pos).iter().any(|p| {
                    self.role_at(*p) == Some(MachineRole::Boiler) && self.boiler_is_heated(*p)
                });
                heated_boiler.then_some(Rotation { rpm: 24, direction: 1 })
            }
            _ => None,
        }
    }

    fn propagate_rotation(&self, seeds: &HashMap<Pos, Rotation>) -> HashMap<Pos, Rotation> {
        let mut rotation: HashMap<Pos, Rotation> = HashMap::new();
        let mut queue: VecDeque<(Pos, Rotation)> = VecDeque::new();
        let mut visited: HashSet<Pos> = HashSet::new();
        for (pos, rot) in seeds {
            rotation.insert(*pos, *rot);
            queue.push_back((*pos, *rot));
            visited.insert(*pos);
        }
        while let Some((pos, rot)) = queue.pop_front() {
            for next in Self::adjacent4(pos) {
                let Some(role) = self.role_at(next) else {
                    continue;
                };
                let mut next_rot = rot;
                if Self::conducts(role) {
                    if role == MachineRole::Clutch
                        && self.clutch_engaged.get(&next).copied().unwrap_or(true) == false
                    {
                        continue;
                    }
                    if role == MachineRole::Gearbox {
                        next_rot.direction = -next_rot.direction;
                    }
                    if role == MachineRole::Gearshift
                        && self.gearshift_reverse.get(&next).copied().unwrap_or(false)
                    {
                        next_rot.direction = -next_rot.direction;
                    }
                    if visited.insert(next) {
                        rotation.insert(next, next_rot);
                        queue.push_back((next, next_rot));
                    }
                } else if Self::is_machine_consumer(role) {
                    // Machines receive rotation from the network but do not pass
                    // it on to their neighbours.
                    rotation.insert(next, next_rot);
                }
            }
        }
        rotation
    }

    fn update_rotation(&mut self) {
        let roles: Vec<(Pos, MachineRole)> = self
            .cells
            .iter()
            .filter_map(|(pos, id)| role_for_id(id).map(|r| (*pos, r)))
            .collect();
        let mut seeds: HashMap<Pos, Rotation> = HashMap::new();
        for (pos, role) in &roles {
            if let Some(rot) = self.direct_source(*pos, *role) {
                seeds.insert(*pos, rot);
            }
        }
        let without_flywheel = self.propagate_rotation(&seeds);
        let mut stored = self.stored_rotation.clone();
        for (pos, role) in &roles {
            if *role == MachineRole::Flywheel {
                if without_flywheel.get(pos).is_some_and(|r| r.rpm > 0) {
                    // Keep a short charge so a flywheel bridges a power gap.
                    stored.insert(*pos, 4);
                }
            }
        }
        let mut seeds_with_flywheel = seeds.clone();
        for (pos, role) in &roles {
            if *role == MachineRole::Flywheel {
                if stored.get(pos).copied().unwrap_or(0) > 0 {
                    seeds_with_flywheel
                        .entry(*pos)
                        .or_insert(Rotation { rpm: 16, direction: 1 });
                }
            }
        }
        let rotation = self.propagate_rotation(&seeds_with_flywheel);
        for (pos, role) in &roles {
            if *role == MachineRole::Flywheel {
                if !without_flywheel.get(pos).is_some_and(|r| r.rpm > 0) {
                    if let Some(charge) = stored.get_mut(pos) {
                        *charge = charge.saturating_sub(1);
                    }
                }
            }
        }
        self.stored_rotation = stored;
        self.rotation = rotation;
    }

    fn is_powered(&self, pos: Pos) -> bool {
        self.rotation_at(pos).rpm > 0
    }

    fn tick_machines(&mut self) {
        let machines: Vec<(Pos, MachineRole)> = self
            .cells
            .iter()
            .filter_map(|(pos, id)| role_for_id(id).map(|r| (*pos, r)))
            .collect();
        for (pos, role) in machines {
            if let Some(recipe) = recipe_for(role) {
                if !self.is_powered(pos) {
                    self.progress.insert(pos, 0);
                    continue;
                }
                let can_start = recipe
                    .inputs
                    .iter()
                    .all(|(item, count)| self.item_count(pos, item) >= *count);
                if !can_start {
                    self.progress.insert(pos, 0);
                    continue;
                }
                let progress = self.progress.get(&pos).copied().unwrap_or(0) + 1;
                if progress >= recipe.ticks {
                    for (item, count) in recipe.inputs {
                        let _ = self.take_item(pos, item, *count);
                    }
                    self.insert_item(pos, recipe.output, recipe.output_count);
                    self.progress.insert(pos, 0);
                } else {
                    self.progress.insert(pos, progress);
                }
                continue;
            }
            match role {
                MachineRole::Drill => self.tick_drill(pos),
                MachineRole::Deployer => self.tick_deployer(pos),
                MachineRole::MechanicalArm => self.tick_arm(pos),
                MachineRole::Fan => self.tick_fan(pos),
                _ => {}
            }
        }
    }

    fn tick_drill(&mut self, pos: Pos) {
        if !self.is_powered(pos) {
            self.progress.insert(pos, 0);
            return;
        }
        let dir = self.facing_at(pos);
        let target = (pos.0 + dir.delta().0, pos.1 + dir.delta().1);
        let Some(block_id) = self.cells.get(&target).cloned() else {
            self.progress.insert(pos, 0);
            return;
        };
        let progress = self.progress.get(&pos).copied().unwrap_or(0) + 1;
        if progress >= 3 {
            self.cells.remove(&target);
            let drop = overworld_blocks::block_by_id(&block_id)
                .and_then(|def| def.item_id.clone())
                .unwrap_or_else(|| format!("common.items.overworld_library.{block_id}"));
            self.insert_item(pos, &drop, 1);
            self.progress.insert(pos, 0);
        } else {
            self.progress.insert(pos, progress);
        }
    }

    fn tick_deployer(&mut self, pos: Pos) {
        if !self.is_powered(pos) {
            return;
        }
        let dir = self.facing_at(pos);
        let target = (pos.0 + dir.delta().0, pos.1 + dir.delta().1);
        if self.cells.contains_key(&target) {
            return;
        }
        let Some((item, block_id)) = self.inventories.get(&pos).and_then(|stacks| {
            stacks.iter().find_map(|stack| {
                overworld_blocks::block_by_item_id(&stack.item)
                    .map(|def| (stack.item.clone(), def.id.clone()))
            })
        }) else {
            return;
        };
        if self.take_item(pos, &item, 1) {
            self.cells.insert(target, block_id);
        }
    }

    fn tick_arm(&mut self, pos: Pos) {
        if !self.is_powered(pos) {
            return;
        }
        let dir = self.facing_at(pos);
        let target = (pos.0 + dir.delta().0, pos.1 + dir.delta().1);
        match self.arm_mode.get(&pos).copied().unwrap_or(ArmMode::Break) {
            ArmMode::Break => {
                let Some(block_id) = self.cells.remove(&target) else {
                    return;
                };
                let item = overworld_blocks::block_by_id(&block_id)
                    .and_then(|def| def.item_id.clone())
                    .unwrap_or_else(|| format!("common.items.overworld_library.{block_id}"));
                self.arm_buffer
                    .entry(pos)
                    .or_default()
                    .push(ItemStack::new(item, 1));
            }
            ArmMode::Place => {
                if self.cells.contains_key(&target) {
                    return;
                }
                let Some(buffer) = self.arm_buffer.get_mut(&pos) else {
                    return;
                };
                let Some(index) = buffer.iter().position(|stack| {
                    overworld_blocks::block_by_item_id(&stack.item).is_some()
                }) else {
                    return;
                };
                let item = buffer[index].item.clone();
                let Some(block_id) = overworld_blocks::block_by_item_id(&item)
                    .map(|def| def.id.clone())
                else {
                    return;
                };
                buffer[index].count -= 1;
                if buffer[index].count == 0 {
                    buffer.remove(index);
                }
                self.cells.insert(target, block_id);
            }
        }
    }

    fn tick_fan(&mut self, pos: Pos) {
        if !self.is_powered(pos) {
            return;
        }
        let dir = self.facing_at(pos);
        let delta = (dir.delta().0, dir.delta().1);
        let from = (pos.0 + delta.0, pos.1 + delta.1);
        let to = (pos.0 + delta.0 * 2, pos.1 + delta.1 * 2);
        if self.cells.contains_key(&to) {
            return;
        }
        if let Some(items) = self.loose_items.remove(&from) {
            let entry = self.loose_items.entry(to).or_default();
            entry.extend(items);
        }
    }

    fn tick_logistics(&mut self) {
        let cells: Vec<(Pos, MachineRole)> = self
            .cells
            .iter()
            .filter_map(|(pos, id)| role_for_id(id).map(|r| (*pos, r)))
            .collect();
        // Conveyors move loose items one cell when powered.
        for (pos, role) in &cells {
            if *role == MachineRole::Conveyor && self.is_powered(*pos) {
                let dir = self.facing_at(*pos);
                let to = (pos.0 + dir.delta().0, pos.1 + dir.delta().1);
                if let Some(items) = self.loose_items.remove(pos) {
                    self.loose_items.entry(to).or_default().extend(items);
                }
            }
        }
        // Funnels and chutes move their inventory to the cell they face.
        for (pos, role) in &cells {
            if matches!(*role, MachineRole::Funnel | MachineRole::Chute) {
                let dir = self.facing_at(*pos);
                let to = (pos.0 + dir.delta().0, pos.1 + dir.delta().1);
                if let Some(stacks) = self.inventories.get(pos).cloned() {
                    if let Some(stack) = stacks.into_iter().find(|s| s.count > 0) {
                        if self.take_item(*pos, &stack.item, 1) {
                            self.insert_item(to, &stack.item, 1);
                        }
                    }
                }
            }
        }
        // Item pipes move one item between neighbouring containers.
        for (pos, role) in &cells {
            if *role == MachineRole::ItemPipe {
                let neighbours = Self::adjacent4(*pos);
                let source = neighbours
                    .iter()
                    .copied()
                    .find(|p| self.items_at(*p).iter().any(|s| s.count > 0));
                let dest = neighbours.iter().copied().find(|p| *p != *pos);
                if let (Some(source), Some(dest)) = (source, dest) {
                    if let Some(stack) = self.items_at(source).iter().find(|s| s.count > 0).cloned() {
                        if dest != source && self.take_item(source, &stack.item, 1) {
                            self.insert_item(dest, &stack.item, 1);
                        }
                    }
                }
            }
        }
        // Fluid pipes move one unit of fluid between neighbouring tanks.
        for (pos, role) in &cells {
            if *role == MachineRole::FluidPipe {
                let neighbours = Self::adjacent4(*pos);
                let source = neighbours
                    .iter()
                    .copied()
                    .find(|p| self.fluid_at(*p) > 0);
                let dest = neighbours
                    .iter()
                    .copied()
                    .find(|p| *p != source.unwrap_or(*pos) && self.fluid_at(*p) < FLUID_TANK_CAPACITY);
                if let (Some(source), Some(dest)) = (source, dest) {
                    if dest != source {
                        let moved = self.drain_fluid(source, 10);
                        self.fill_fluid(dest, moved);
                    }
                }
            }
        }
        // Pumps draw from flowing water next to them and fill a tank.
        for (pos, role) in &cells {
            if *role == MachineRole::Pump && self.is_powered(*pos) {
                let dir = self.facing_at(*pos);
                let source = (pos.0 + dir.delta().0, pos.1 + dir.delta().1);
                let has_water = self.env.flowing_water.contains(&source)
                    || self.fluid_at(source) > 0;
                if !has_water {
                    continue;
                }
                if let Some(tank) = Self::adjacent4(*pos).iter().copied().find(|p| {
                    matches!(
                        self.role_at(*p),
                        Some(MachineRole::FluidTank | MachineRole::FluidPipe)
                    )
                }) {
                    let target = if self.role_at(tank) == Some(MachineRole::FluidPipe) {
                        Self::adjacent4(tank)
                            .iter()
                            .copied()
                            .find(|p| self.role_at(*p) == Some(MachineRole::FluidTank))
                            .unwrap_or(tank)
                    } else {
                        tank
                    };
                    let moved = if self.env.flowing_water.contains(&source) {
                        10
                    } else {
                        self.drain_fluid(source, 10)
                    };
                    self.fill_fluid(target, moved);
                }
            }
        }
    }

    fn update_signals(&mut self) {
        let roles: Vec<(Pos, MachineRole)> = self
            .cells
            .iter()
            .filter_map(|(pos, id)| role_for_id(id).map(|r| (*pos, r)))
            .collect();
        let time = self.time;
        for (pos, role) in &roles {
            match role {
                MachineRole::SignalButton => {
                    let state = self.signals.entry(*pos).or_default();
                    state.active = state.button_ticks > 0;
                    state.button_ticks = state.button_ticks.saturating_sub(1);
                }
                MachineRole::SignalLever => {
                    let state = self.signals.entry(*pos).or_default();
                    state.active = state.lever_on;
                }
                MachineRole::SignalPressurePlate => {
                    let active = self.env.entity_present.contains(pos);
                    let state = self.signals.entry(*pos).or_default();
                    state.active = active;
                }
                MachineRole::SignalTimer => {
                    let state = self.signals.entry(*pos).or_default();
                    let period = if state.timer_period == 0 {
                        20
                    } else {
                        state.timer_period
                    };
                    state.active = (time / period as u64) % 2 == 1;
                }
                _ => {}
            }
        }
        // Propagate signals through wires and signal gates.
        let mut active: HashSet<Pos> = HashSet::new();
        let mut queue: VecDeque<Pos> = VecDeque::new();
        for (pos, role) in &roles {
            let is_source = matches!(
                role,
                MachineRole::SignalButton
                    | MachineRole::SignalLever
                    | MachineRole::SignalPressurePlate
                    | MachineRole::SignalTimer
            );
            if is_source && self.signals.get(pos).map(|s| s.active).unwrap_or(false) {
                active.insert(*pos);
                queue.push_back(*pos);
            }
        }
        while let Some(pos) = queue.pop_front() {
            for next in Self::adjacent4(pos) {
                let role = self.role_at(next);
                let conducts = matches!(
                    role,
                    Some(MachineRole::SignalWire | MachineRole::SignalGate)
                );
                if conducts && active.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        for (pos, role) in &roles {
            if matches!(role, MachineRole::SignalLamp) {
                let lit = Self::adjacent4(*pos)
                    .iter()
                    .any(|p| active.contains(p) || self.signals.get(p).is_some_and(|s| s.active));
                self.signals.entry(*pos).or_default().active = lit;
            }
        }
        self.signal_active = active;
    }
}

/// Real-world side of a live machine layer. The server implements this with
/// terrain block changes, real item storage and light emitters; tests use a
/// small in-memory world.
pub trait LiveAccess {
    /// Read real container contents at `pos` (None keeps the model inventory).
    fn load_container(&mut self, pos: Pos) -> Option<Vec<ItemStack>>;
    /// Write real container contents at `pos` back to the world.
    fn store_container(&mut self, pos: Pos, items: Vec<ItemStack>);
    /// Change a real block (`None` means air).
    fn set_world_block(&mut self, pos: Pos, id: Option<&str>);
    /// Drop a real item into the world at `pos`.
    fn drop_world_item(&mut self, pos: Pos, item: &str, count: u32);
    /// Toggle the on/off look of a machine or lamp.
    fn set_active_look(&mut self, pos: Pos, active: bool);
}

/// One live tick of a machine layer: sync containers, feed powered machines,
/// run the shared machine rules, push outputs to the next container, apply
/// block changes, settle loose items and toggle active looks.
pub fn tick_live<A: LiveAccess>(world: &mut MachineWorld, access: &mut A) {
    let roles_before: Vec<(Pos, MachineRole)> = world
        .cells
        .iter()
        .filter_map(|(pos, id)| role_for_id(id).map(|r| (*pos, r)))
        .collect();

    for (pos, role) in &roles_before {
        if *role == MachineRole::ItemVault {
            if let Some(items) = access.load_container(*pos) {
                if items.is_empty() {
                    world.inventories.remove(pos);
                } else {
                    world.inventories.insert(*pos, items);
                }
            }
        }
    }

    world.refresh_rotation();

    // Feed processing machines from adjacent containers only while powered.
    for (pos, role) in &roles_before {
        if let Some(recipe) = recipe_for(*role) {
            if !world.is_powered(*pos) {
                continue;
            }
            for (item, count) in recipe.inputs {
                let have = world.item_count(*pos, item);
                if have >= *count {
                    continue;
                }
                let mut left = *count - have;
                for adj in MachineWorld::adjacent4(*pos) {
                    if !MachineWorld::is_container_role(world.role_at(adj)) {
                        continue;
                    }
                    let take = world.item_count(adj, item).min(left);
                    if take > 0 && world.take_item(adj, item, take) {
                        world.insert_item(*pos, item, take);
                        left -= take;
                        if left == 0 {
                            break;
                        }
                    }
                }
            }
        } else if *role == MachineRole::Deployer && world.is_powered(*pos) {
            let has_block = world
                .items_at(*pos)
                .iter()
                .any(|stack| overworld_blocks::block_by_item_id(&stack.item).is_some());
            if !has_block {
                for adj in MachineWorld::adjacent4(*pos) {
                    if !MachineWorld::is_container_role(world.role_at(adj)) {
                        continue;
                    }
                    let found = world
                        .items_at(adj)
                        .iter()
                        .find(|stack| overworld_blocks::block_by_item_id(&stack.item).is_some())
                        .cloned();
                    if let Some(stack) = found {
                        if world.take_item(adj, &stack.item, 1) {
                            world.insert_item(*pos, &stack.item, 1);
                            break;
                        }
                    }
                }
            }
        } else if matches!(role, MachineRole::Funnel | MachineRole::Chute)
            && world.items_at(*pos).is_empty()
        {
            let dir = world.facing_at(*pos);
            let behind = (pos.0 - dir.delta().0, pos.1 - dir.delta().1);
            let target = world.facing_target(*pos);
            let mut candidates = vec![behind];
            for adj in MachineWorld::adjacent4(*pos) {
                if adj != behind && adj != target {
                    candidates.push(adj);
                }
            }
            for adj in candidates {
                if adj == target || !MachineWorld::is_container_role(world.role_at(adj)) {
                    continue;
                }
                let found = world
                    .items_at(adj)
                    .iter()
                    .find(|stack| stack.count > 0 && MachineWorld::valid_item(&stack.item))
                    .cloned();
                if let Some(stack) = found {
                    if world.take_item(adj, &stack.item, 1) {
                        world.insert_item(*pos, &stack.item, 1);
                        break;
                    }
                }
            }
        }
    }

    let before_cells = world.cells.clone();
    world.tick();

    let roles_after: Vec<(Pos, MachineRole)> = world
        .cells
        .iter()
        .filter_map(|(pos, id)| role_for_id(id).map(|r| (*pos, r)))
        .collect();

    // Push processed outputs to the next container in the facing direction.
    for (pos, role) in &roles_after {
        if let Some(recipe) = recipe_for(*role) {
            let target = world.facing_target(*pos);
            if MachineWorld::is_container_role(world.role_at(target)) {
                let stacks = world.inventories.get(pos).cloned().unwrap_or_default();
                for stack in stacks {
                    let is_input = recipe.inputs.iter().any(|(item, _)| *item == stack.item);
                    if is_input || stack.count == 0 || !MachineWorld::valid_item(&stack.item) {
                        continue;
                    }
                    let take = stack.count.min(world.item_count(*pos, &stack.item));
                    if take > 0 && world.take_item(*pos, &stack.item, take) {
                        world.insert_item(target, &stack.item, take);
                    }
                }
            }
        } else if *role == MachineRole::Drill {
            if let Some(target) = MachineWorld::adjacent4(*pos)
                .into_iter()
                .find(|p| MachineWorld::is_container_role(world.role_at(*p)))
            {
                let stacks = world.inventories.get(pos).cloned().unwrap_or_default();
                for stack in stacks {
                    if stack.count == 0
                        || !MachineWorld::valid_item(&stack.item)
                        || overworld_blocks::block_by_item_id(&stack.item).is_none()
                    {
                        continue;
                    }
                    let take = stack.count.min(world.item_count(*pos, &stack.item));
                    if take > 0 && world.take_item(*pos, &stack.item, take) {
                        world.insert_item(target, &stack.item, take);
                    }
                }
            }
            if let Some(stacks) = world.inventories.get_mut(pos) {
                stacks.retain(|stack| overworld_blocks::block_by_item_id(&stack.item).is_some());
                if stacks.is_empty() {
                    world.inventories.remove(pos);
                }
            }
        } else if *role == MachineRole::MechanicalArm
            && world.arm_mode_at(*pos) == ArmMode::Break
        {
            if let Some(target) = MachineWorld::adjacent4(*pos)
                .into_iter()
                .find(|p| MachineWorld::is_container_role(world.role_at(*p)))
            {
                if let Some(buffer) = world.arm_buffer.remove(pos) {
                    for stack in buffer {
                        if stack.count > 0
                            && overworld_blocks::block_by_item_id(&stack.item).is_some()
                        {
                            world.insert_item(target, &stack.item, stack.count);
                        }
                    }
                }
            }
        }
    }

    // Settle loose items: containers absorb them, belts keep carrying them,
    // everything else drops as a real world item.
    let loose_positions: Vec<Pos> = world.loose_items.keys().copied().collect();
    for pos in loose_positions {
        let Some(stacks) = world.loose_items.remove(&pos) else {
            continue;
        };
        let role = world.role_at(pos);
        if MachineWorld::is_container_role(role) {
            for stack in stacks {
                if stack.count > 0 {
                    world.insert_item(pos, &stack.item, stack.count);
                }
            }
        } else if matches!(role, Some(MachineRole::Conveyor | MachineRole::ItemPipe)) {
            world.loose_items.entry(pos).or_default().extend(stacks);
        } else {
            for stack in stacks {
                if stack.count > 0 && MachineWorld::valid_item(&stack.item) {
                    access.drop_world_item(pos, &stack.item, stack.count);
                }
            }
        }
    }

    // Write container inventories back to real storage.
    let vault_positions: Vec<Pos> = world
        .cells
        .iter()
        .filter_map(|(pos, id)| {
            (role_for_id(id) == Some(MachineRole::ItemVault)).then_some(*pos)
        })
        .collect();
    for pos in vault_positions {
        let items = world.items_at(pos).to_vec();
        access.store_container(pos, items);
    }

    // Apply block changes made by the shared rules.
    let mut changed: HashSet<Pos> = before_cells.keys().copied().collect();
    changed.extend(world.cells.keys().copied());
    let mut changed: Vec<Pos> = changed.into_iter().collect();
    changed.sort_unstable();
    for pos in changed {
        let before = before_cells.get(&pos).map(String::as_str);
        let after = world.cells.get(&pos).map(String::as_str);
        if before == after {
            continue;
        }
        if before == Some("__solid") {
            if after != Some("__solid") {
                world.cells.insert(pos, "__solid".to_string());
            }
            continue;
        }
        if after == Some("__solid") {
            continue;
        }
        access.set_world_block(pos, after);
    }

    // Toggle running looks on for working machines and lit lamps.
    for (pos, _) in &roles_after {
        access.set_active_look(*pos, world.is_running_at(*pos));
    }
    for (pos, _) in &roles_before {
        if !matches!(world.role_at(*pos), Some(_)) {
            access.set_active_look(*pos, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crank_network(world: &mut MachineWorld, machine_pos: Pos, machine_id: &str) {
        world.set_block(machine_pos, machine_id);
        world.set_block((machine_pos.0 - 1, machine_pos.1), "shaft");
        world.set_block((machine_pos.0 - 2, machine_pos.1), "hand_crank");
        world.env.cranked.insert((machine_pos.0 - 2, machine_pos.1));
    }

    #[test]
    fn every_tech_block_has_a_machine_role() {
        for def in overworld_blocks::new_blocks() {
            if matches!(
                def.section.as_str(),
                "tech_parts" | "power" | "processing" | "logistics" | "automation"
            ) {
                assert!(
                    role_for_id(&def.id).is_some(),
                    "{} has no machine role",
                    def.id
                );
            }
        }
        for id in [
            "andesite_alloy",
            "brass_block",
            "copper_casing",
            "cogwheel_casing",
            "fluid_pipe",
            "item_pipe",
            "shaft",
            "small_cogwheel",
            "large_cogwheel",
            "gearbox",
            "clutch",
            "gearshift",
            "belt",
            "chain_drive",
            "bearing",
            "andesite_tunnel",
            "brass_tunnel",
            "water_wheel",
            "windmill_sail",
            "windmill_bearing",
            "hand_crank",
            "steam_engine",
            "boiler",
            "furnace_heater",
            "flywheel",
            "mechanical_press",
            "mechanical_mixer",
            "millstone",
            "mechanical_saw",
            "mechanical_drill",
            "mechanical_crafter",
            "deployer",
            "crusher",
            "fan",
            "funnel",
            "chute",
            "conveyor_belt",
            "item_vault",
            "fluid_tank",
            "pump",
            "depot",
            "signal_button",
            "signal_lever",
            "signal_pressure_plate",
            "signal_wire",
            "signal_lamp",
            "signal_timer",
            "mechanical_arm",
            "blueprint_table",
            "andesite_ore",
            "zinc_ore",
            "brass_ore",
            "quartz_ore",
            "sulfur_ore",
            "salt_ore",
            "charge_crystal_ore",
        ] {
            assert!(
                overworld_blocks::block_by_id(id).is_some(),
                "missing library block {id}"
            );
        }
    }

    #[test]
    fn water_wheel_turns_only_in_flowing_water() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "water_wheel");
        world.set_block((1, 0), "shaft");
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 0);
        assert_eq!(world.rotation_at((1, 0)).rpm, 0);
        world.env.flowing_water.insert((0, 0));
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 16);
        assert_eq!(world.rotation_at((1, 0)).rpm, 16);
    }

    #[test]
    fn windmill_turns_in_open_air_with_a_bearing() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "windmill_sail");
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 0, "no bearing and no air");
        world.env.open_air.insert((0, 0));
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 0, "sail needs a bearing");
        world.set_block((1, 0), "windmill_bearing");
        world.set_block((2, 0), "shaft");
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 12);
        assert_eq!(world.rotation_at((1, 0)).rpm, 12);
        assert_eq!(world.rotation_at((2, 0)).rpm, 12);
        world.env.open_air.remove(&(0, 0));
        world.tick();
        assert_eq!(world.rotation_at((1, 0)).rpm, 0);
    }

    #[test]
    fn hand_crank_turns_only_when_cranked() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "hand_crank");
        world.set_block((1, 0), "shaft");
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 0);
        world.env.cranked.insert((0, 0));
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 8);
        assert_eq!(world.rotation_at((1, 0)).rpm, 8);
    }

    #[test]
    fn steam_engine_needs_a_heated_boiler() {
        let mut world = MachineWorld::new();
        world.set_block((-2, 0), "furnace_heater");
        world.set_block((-1, 0), "boiler");
        world.set_block((0, 0), "steam_engine");
        world.set_block((1, 0), "shaft");
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 0, "cold boiler");
        world.env.heated.insert((-2, 0));
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 24);
        assert_eq!(world.rotation_at((1, 0)).rpm, 24);
        // Direct heat on the boiler also works.
        world.remove_block((-2, 0));
        world.env.heated.insert((-1, 0));
        world.tick();
        assert_eq!(world.rotation_at((0, 0)).rpm, 24);
    }

    #[test]
    fn gearbox_reverses_and_clutch_and_gearshift_control_rotation() {
        let mut world = MachineWorld::new();
        world.set_block((-1, 0), "water_wheel");
        world.set_block((0, 0), "shaft");
        world.set_block((1, 0), "gearbox");
        world.set_block((2, 0), "shaft");
        world.set_block((3, 0), "clutch");
        world.set_block((4, 0), "gearshift");
        world.set_block((5, 0), "shaft");
        world.set_block((6, 0), "mechanical_press");
        world.env.flowing_water.insert((-1, 0));
        world.tick();
        assert_eq!(world.rotation_at((2, 0)).direction, -1, "gearbox flips");
        assert_eq!(world.rotation_at((5, 0)).rpm, 16);
        assert_eq!(world.rotation_at((6, 0)).rpm, 16);
        world.set_clutch((3, 0), false);
        world.tick();
        assert_eq!(world.rotation_at((5, 0)).rpm, 0, "clutch disengaged");
        world.set_clutch((3, 0), true);
        world.set_gearshift((4, 0), true);
        world.tick();
        assert_eq!(world.rotation_at((5, 0)).rpm, 16);
        assert_eq!(world.rotation_at((5, 0)).direction, 1, "gearshift flips");
    }

    #[test]
    fn belts_chains_and_bearings_carry_rotation() {
        let mut world = MachineWorld::new();
        world.set_block((-1, 0), "water_wheel");
        world.env.flowing_water.insert((-1, 0));
        for (x, id) in [
            (0, "belt"),
            (1, "chain_drive"),
            (2, "bearing"),
            (3, "small_cogwheel"),
            (4, "large_cogwheel"),
        ] {
            world.set_block((x, 0), id);
        }
        world.set_block((5, 0), "mechanical_saw");
        world.tick();
        assert_eq!(world.rotation_at((1, 0)).rpm, 16);
        assert_eq!(world.rotation_at((2, 0)).rpm, 16);
        assert_eq!(world.rotation_at((4, 0)).rpm, 16);
        assert_eq!(world.rotation_at((5, 0)).rpm, 16);
    }

    #[test]
    fn flywheel_bridges_a_short_power_gap() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "water_wheel");
        world.set_block((1, 0), "shaft");
        world.set_block((2, 0), "flywheel");
        world.set_block((3, 0), "shaft");
        world.set_block((4, 0), "mechanical_press");
        world.env.flowing_water.insert((0, 0));
        world.tick();
        assert_eq!(world.rotation_at((3, 0)).rpm, 16);
        world.env.flowing_water.clear();
        world.tick();
        assert_eq!(world.rotation_at((3, 0)).rpm, 16, "flywheel keeps turning");
        for _ in 0..4 {
            world.tick();
        }
        assert_eq!(world.rotation_at((3, 0)).rpm, 0, "charge runs out");
    }

    #[test]
    fn processing_recipes_transform_real_items() {
        for (machine, input, output, ticks) in [
            (
                "mechanical_press",
                "common.items.overworld_library.iron_block",
                "common.items.overworld_library.iron_riveted_plate",
                2,
            ),
            (
                "mechanical_saw",
                "common.items.overworld_library.wood_oak_log",
                "common.items.overworld_library.wood_oak_planks",
                2,
            ),
            (
                "millstone",
                "common.items.overworld_library.quartz_ore",
                "common.items.overworld_library.quartz_bricks",
                3,
            ),
            (
                "crusher",
                "common.items.overworld_library.andesite_ore",
                "common.items.overworld_library.raw_andesite",
                2,
            ),
        ] {
            let mut world = MachineWorld::new();
            crank_network(&mut world, (2, 0), machine);
            world.insert_item((2, 0), input, 1);
            world.tick();
            assert_eq!(
                world.item_count((2, 0), output),
                0,
                "{machine} should not finish in one tick"
            );
            for _ in 0..ticks {
                world.tick();
            }
            assert_eq!(
                world.item_count((2, 0), input),
                0,
                "{machine} consumes input"
            );
            assert!(
                world.item_count((2, 0), output) > 0,
                "{machine} makes {output}"
            );
        }
        // Mixer needs two inputs.
        let mut world = MachineWorld::new();
        crank_network(&mut world, (2, 0), "mechanical_mixer");
        world.insert_item((2, 0), "common.items.overworld_library.andesite_alloy", 1);
        world.insert_item((2, 0), "common.items.overworld_library.zinc_block", 1);
        for _ in 0..6 {
            world.tick();
        }
        assert!(
            world.item_count((2, 0), "common.items.overworld_library.brass_block") > 0,
            "mixer makes brass"
        );
        // Crafter takes two planks and makes a fence.
        let mut world = MachineWorld::new();
        crank_network(&mut world, (2, 0), "mechanical_crafter");
        world.insert_item((2, 0), "common.items.overworld_library.wood_oak_planks", 2);
        for _ in 0..6 {
            world.tick();
        }
        assert_eq!(
            world.item_count((2, 0), "common.items.overworld_library.wood_oak_fence"),
            1
        );
        // Unpowered machines do nothing.
        let mut world = MachineWorld::new();
        world.set_block((2, 0), "mechanical_press");
        world.insert_item((2, 0), "common.items.overworld_library.iron_block", 1);
        for _ in 0..4 {
            world.tick();
        }
        assert_eq!(
            world.item_count((2, 0), "common.items.overworld_library.iron_riveted_plate"),
            0
        );
    }

    #[test]
    fn mechanical_drill_mines_the_block_it_faces() {
        let mut world = MachineWorld::new();
        crank_network(&mut world, (2, 0), "mechanical_drill");
        world.set_facing((2, 0), Direction::East);
        world.set_block((3, 0), "iron_block");
        for _ in 0..3 {
            world.tick();
        }
        assert!(world.block_at((3, 0)).is_none(), "drill breaks the block");
        assert_eq!(
            world.item_count((2, 0), "common.items.overworld_library.iron_block"),
            1,
            "drill stores the drop"
        );
    }

    #[test]
    fn deployer_places_a_block_from_its_inventory() {
        let mut world = MachineWorld::new();
        crank_network(&mut world, (2, 0), "deployer");
        world.set_facing((2, 0), Direction::East);
        world.insert_item((2, 0), "common.items.overworld_library.brass_block", 1);
        world.tick();
        assert_eq!(world.block_at((3, 0)), Some("brass_block"));
        assert_eq!(
            world.item_count((2, 0), "common.items.overworld_library.brass_block"),
            0
        );
    }

    #[test]
    fn mechanical_arm_breaks_and_places_blocks() {
        let mut world = MachineWorld::new();
        crank_network(&mut world, (2, 0), "mechanical_arm");
        world.set_facing((2, 0), Direction::East);
        world.set_block((3, 0), "brass_block");
        world.set_arm_mode((2, 0), ArmMode::Break);
        world.tick();
        assert!(world.block_at((3, 0)).is_none());
        assert_eq!(
            world.arm_buffer.get(&(2, 0)).map(Vec::len),
            Some(1),
            "arm holds broken block"
        );
        world.set_arm_mode((2, 0), ArmMode::Place);
        world.tick();
        assert_eq!(world.block_at((3, 0)), Some("brass_block"));
    }

    #[test]
    fn blueprint_table_copies_and_places_a_structure() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "brass_block");
        world.set_block((1, 0), "mechanical_press");
        world.set_block((0, 1), "shaft");
        let blueprint = world.copy_blueprint((0, 0), 2, 2);
        assert_eq!(blueprint.blocks.len(), 3);
        let placed = world.place_blueprint(&blueprint, (10, 10), false);
        assert_eq!(placed, 3);
        assert_eq!(world.block_at((10, 10)), Some("brass_block"));
        assert_eq!(world.block_at((11, 10)), Some("mechanical_press"));
        assert_eq!(world.block_at((10, 11)), Some("shaft"));
        // Existing blocks are kept unless replace is asked for.
        world.set_block((10, 10), "iron_block");
        assert_eq!(world.place_blueprint(&blueprint, (10, 10), false), 0);
        assert_eq!(world.block_at((10, 10)), Some("iron_block"));
    }

    #[test]
    fn fan_moves_loose_items_along_its_facing() {
        let mut world = MachineWorld::new();
        crank_network(&mut world, (0, 0), "fan");
        world.set_facing((0, 0), Direction::East);
        world.add_loose_item((1, 0), "common.items.overworld_library.raw_andesite", 1);
        world.tick();
        assert!(world.loose_items_at((1, 0)).is_empty());
        assert_eq!(world.loose_items_at((2, 0)).len(), 1);
    }

    #[test]
    fn funnel_and_chute_move_items_into_a_container() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "funnel");
        world.set_block((0, 1), "item_vault");
        world.insert_item((0, 0), "common.items.overworld_library.quartz_ore", 1);
        world.tick();
        assert_eq!(
            world.item_count((0, 1), "common.items.overworld_library.quartz_ore"),
            1
        );
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "chute");
        world.set_block((0, 1), "item_vault");
        world.insert_item((0, 0), "common.items.overworld_library.salt_ore", 2);
        for _ in 0..2 {
            world.tick();
        }
        assert_eq!(
            world.item_count((0, 1), "common.items.overworld_library.salt_ore"),
            2
        );
    }

    #[test]
    fn conveyor_moves_items_only_when_powered() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "conveyor_belt");
        world.set_facing((0, 0), Direction::East);
        world.add_loose_item((0, 0), "common.items.overworld_library.quartz_ore", 1);
        world.tick();
        assert_eq!(world.loose_items_at((0, 0)).len(), 1, "unpowered belt");
        crank_network(&mut world, (-1, 0), "hand_crank");
        world.set_block((0, 0), "conveyor_belt");
        world.set_block((1, 0), "shaft");
        world.set_block((-1, 0), "shaft");
        world.tick();
        assert_eq!(world.loose_items_at((0, 0)).len(), 0);
        assert_eq!(world.loose_items_at((1, 0)).len(), 1);
    }

    #[test]
    fn vaults_tanks_pipes_and_pumps_move_storage() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "item_vault");
        world.set_block((1, 0), "item_pipe");
        world.set_block((2, 0), "item_vault");
        world.insert_item((0, 0), "common.items.overworld_library.quartz_ore", 2);
        world.tick();
        assert_eq!(
            world.item_count((2, 0), "common.items.overworld_library.quartz_ore"),
            1,
            "item pipe moves one item"
        );
        // Vault and depot storage helpers.
        world.depot_deposit((0, 0), "common.items.overworld_library.salt_ore", 3);
        assert!(world.depot_withdraw((0, 0), "common.items.overworld_library.salt_ore", 2));
        // Fluid tank and pipes.
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "fluid_tank");
        world.set_block((1, 0), "fluid_pipe");
        world.set_block((2, 0), "fluid_tank");
        world.fill_fluid((0, 0), 100);
        world.tick();
        assert!(world.fluid_at((2, 0)) >= 10, "fluid pipe moves fluid");
        // Pump pulls from flowing water next to it into a tank.
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "fluid_tank");
        world.set_block((1, 0), "pump");
        world.set_facing((1, 0), Direction::Down);
        world.set_block((1, 1), "water");
        world.env.flowing_water.insert((1, 1));
        world.env.cranked.insert((1, 0));
        world.set_block((1, -1), "hand_crank");
        world.tick();
        assert_eq!(world.fluid_at((0, 0)), 0, "pump needs rotation");
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "fluid_tank");
        world.set_block((1, 0), "pump");
        world.set_facing((1, 0), Direction::Down);
        world.env.flowing_water.insert((1, 1));
        world.set_block((2, 0), "shaft");
        world.set_block((3, 0), "hand_crank");
        world.env.cranked.insert((3, 0));
        world.tick();
        assert_eq!(world.fluid_at((0, 0)), 10);
    }

    #[test]
    fn signals_button_lever_plate_wire_lamp_and_timer_work() {
        let mut world = MachineWorld::new();
        world.set_block((0, 0), "signal_button");
        world.set_block((1, 0), "signal_wire");
        world.set_block((2, 0), "signal_lamp");
        assert!(!world.signal_at((2, 0)));
        world.press_button((0, 0));
        world.tick();
        assert!(world.signal_at((1, 0)), "wire carries the button signal");
        assert!(world.signal_at((2, 0)), "lamp lights from the wire");
        for _ in 0..10 {
            world.tick();
        }
        assert!(!world.signal_at((2, 0)), "button pulse ends");

        let mut world = MachineWorld::new();
        world.set_block((0, 0), "signal_lever");
        world.set_block((1, 0), "signal_wire");
        world.set_block((2, 0), "signal_lamp");
        world.toggle_lever((0, 0));
        world.tick();
        assert!(world.signal_at((2, 0)));
        world.toggle_lever((0, 0));
        world.tick();
        assert!(!world.signal_at((2, 0)));

        let mut world = MachineWorld::new();
        world.set_block((0, 0), "signal_pressure_plate");
        world.set_block((1, 0), "signal_wire");
        world.set_block((2, 0), "signal_lamp");
        world.env.entity_present.insert((0, 0));
        world.tick();
        assert!(world.signal_at((2, 0)));
        world.env.entity_present.clear();
        world.tick();
        assert!(!world.signal_at((2, 0)));

        let mut world = MachineWorld::new();
        world.set_block((0, 0), "signal_timer");
        world.set_block((1, 0), "signal_wire");
        world.set_block((2, 0), "signal_lamp");
        world.set_timer_period((0, 0), 2);
        world.tick();
        assert!(!world.signal_at((2, 0)), "tick 1 low");
        world.tick();
        assert!(world.signal_at((2, 0)), "tick 2 high");
        world.tick();
        assert!(world.signal_at((2, 0)), "tick 3 high");
        world.tick();
        assert!(!world.signal_at((2, 0)), "tick 4 low again");
    }

    #[derive(Default)]
    struct TestLive {
        blocks: HashMap<Pos, String>,
        containers: HashMap<Pos, Vec<ItemStack>>,
        active: HashMap<Pos, bool>,
        drops: Vec<(Pos, String, u32)>,
    }

    impl TestLive {
        fn place(&mut self, world: &mut MachineWorld, pos: Pos, id: &str) {
            world.set_block(pos, id);
            self.blocks.insert(pos, id.to_string());
        }

        fn put(&mut self, pos: Pos, item: &str, count: u32) {
            self.containers.insert(pos, vec![ItemStack::new(item, count)]);
        }

        fn container_count(&self, pos: Pos, item: &str) -> u32 {
            self.containers
                .get(&pos)
                .map(|stacks| {
                    stacks
                        .iter()
                        .filter(|stack| stack.item == item)
                        .map(|stack| stack.count)
                        .sum()
                })
                .unwrap_or(0)
        }
    }

    impl LiveAccess for TestLive {
        fn load_container(&mut self, pos: Pos) -> Option<Vec<ItemStack>> {
            Some(self.containers.get(&pos).cloned().unwrap_or_default())
        }

        fn store_container(&mut self, pos: Pos, items: Vec<ItemStack>) {
            self.containers.insert(pos, items);
        }

        fn set_world_block(&mut self, pos: Pos, id: Option<&str>) {
            if let Some(id) = id {
                self.blocks.insert(pos, id.to_string());
            } else {
                self.blocks.remove(&pos);
            }
        }

        fn drop_world_item(&mut self, pos: Pos, item: &str, count: u32) {
            self.drops.push((pos, item.to_string(), count));
        }

        fn set_active_look(&mut self, pos: Pos, active: bool) {
            self.active.insert(pos, active);
        }
    }

    fn place_river_press_line(world: &mut MachineWorld, live: &mut TestLive, powered: bool) {
        for (pos, id) in [
            ((1, 0), "item_vault"),
            ((2, 0), "mechanical_press"),
            ((3, 0), "item_vault"),
            ((2, -1), "shaft"),
            ((2, -2), "water_wheel"),
        ] {
            live.place(world, pos, id);
        }
        world.set_facing((2, 0), Direction::East);
        if powered {
            live.place(world, (2, -3), "__water");
            world.env.flowing_water.insert((2, -2));
        }
        live.put(
            (1, 0),
            "common.items.overworld_library.iron_block",
            1,
        );
    }

    #[test]
    fn live_line_of_machines_moves_real_items_over_a_few_ticks() {
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        place_river_press_line(&mut world, &mut live, true);
        for _ in 0..4 {
            tick_live(&mut world, &mut live);
        }
        let output = "common.items.overworld_library.iron_riveted_plate";
        assert!(
            overworld_blocks::block_by_item_id(output).is_some(),
            "press output is a real library item"
        );
        assert_eq!(
            live.container_count((1, 0), "common.items.overworld_library.iron_block"),
            0,
            "press took the real input item from the first vault"
        );
        assert_eq!(
            live.container_count((3, 0), output),
            1,
            "press put the real result into the next vault"
        );
        assert_eq!(
            live.active.get(&(2, 0)).copied(),
            Some(true),
            "working press changes to its on look"
        );
    }

    #[test]
    fn live_line_without_power_does_no_work() {
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        place_river_press_line(&mut world, &mut live, false);
        for _ in 0..4 {
            tick_live(&mut world, &mut live);
        }
        let output = "common.items.overworld_library.iron_riveted_plate";
        assert_eq!(
            live.container_count((1, 0), "common.items.overworld_library.iron_block"),
            1,
            "unpowered press leaves the input in its container"
        );
        assert_eq!(
            live.container_count((3, 0), output),
            0,
            "unpowered press makes no output"
        );
        assert_eq!(
            live.active.get(&(2, 0)).copied(),
            Some(false),
            "unpowered press shows its off look"
        );
    }

    #[test]
    fn live_bridge_runs_world_effects() {
        // Drill breaks the real block it faces and puts the drop in a vault.
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        live.place(&mut world, (1, 0), "item_vault");
        live.place(&mut world, (2, 0), "mechanical_drill");
        live.place(&mut world, (3, 0), "iron_block");
        live.place(&mut world, (2, -1), "shaft");
        live.place(&mut world, (2, -2), "hand_crank");
        world.set_facing((2, 0), Direction::East);
        world.env.cranked.insert((2, -2));
        for _ in 0..4 {
            tick_live(&mut world, &mut live);
        }
        assert!(live.blocks.get(&(3, 0)).is_none(), "drill breaks real block");
        assert_eq!(
            live.container_count((1, 0), "common.items.overworld_library.iron_block"),
            1,
            "drill drop lands in a real container"
        );

        // Deployer places a real block from vault stock.
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        live.place(&mut world, (1, 0), "item_vault");
        live.place(&mut world, (2, 0), "deployer");
        live.place(&mut world, (2, -1), "shaft");
        live.place(&mut world, (2, -2), "hand_crank");
        world.set_facing((2, 0), Direction::East);
        world.env.cranked.insert((2, -2));
        live.put((1, 0), "common.items.overworld_library.brass_block", 1);
        for _ in 0..2 {
            tick_live(&mut world, &mut live);
        }
        assert_eq!(
            live.blocks.get(&(3, 0)).map(String::as_str),
            Some("brass_block"),
            "deployer places the real block"
        );
        assert_eq!(
            live.container_count((1, 0), "common.items.overworld_library.brass_block"),
            0,
            "deployer consumes the block item"
        );

        // Mechanical arm breaks a block, then places it back from its buffer.
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        live.place(&mut world, (1, 0), "item_vault");
        live.place(&mut world, (2, 0), "mechanical_arm");
        live.place(&mut world, (3, 0), "iron_block");
        live.place(&mut world, (2, -1), "shaft");
        live.place(&mut world, (2, -2), "hand_crank");
        world.set_facing((2, 0), Direction::East);
        world.env.cranked.insert((2, -2));
        world.set_arm_mode((2, 0), ArmMode::Break);
        tick_live(&mut world, &mut live);
        assert!(live.blocks.get(&(3, 0)).is_none(), "arm breaks real block");
        assert_eq!(
            live.container_count((1, 0), "common.items.overworld_library.iron_block"),
            1,
            "arm puts broken item in container"
        );
        world.set_arm_mode((2, 0), ArmMode::Place);
        world.arm_buffer.insert(
            (2, 0),
            vec![ItemStack::new("common.items.overworld_library.iron_block", 1)],
        );
        tick_live(&mut world, &mut live);
        assert_eq!(
            live.blocks.get(&(3, 0)).map(String::as_str),
            Some("iron_block"),
            "arm places real block"
        );

        // Funnel moves a real item from one vault to the next.
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        live.place(&mut world, (1, 0), "item_vault");
        live.place(&mut world, (2, 0), "funnel");
        live.place(&mut world, (3, 0), "item_vault");
        world.set_facing((2, 0), Direction::East);
        live.put((1, 0), "common.items.overworld_library.quartz_ore", 1);
        for _ in 0..2 {
            tick_live(&mut world, &mut live);
        }
        assert_eq!(
            live.container_count((3, 0), "common.items.overworld_library.quartz_ore"),
            1,
            "funnel moves real item"
        );

        // Powered conveyor belt moves a loose item into a vault.
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        live.place(&mut world, (2, 0), "conveyor_belt");
        live.place(&mut world, (3, 0), "item_vault");
        live.place(&mut world, (2, 1), "hand_crank");
        world.set_facing((2, 0), Direction::East);
        world.env.cranked.insert((2, 1));
        world.add_loose_item((2, 0), "common.items.overworld_library.quartz_ore", 1);
        tick_live(&mut world, &mut live);
        assert_eq!(
            live.container_count((3, 0), "common.items.overworld_library.quartz_ore"),
            1,
            "belt moves real item"
        );

        // Pump draws real river water into a tank when powered.
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        live.place(&mut world, (1, 0), "fluid_tank");
        live.place(&mut world, (2, 0), "pump");
        live.place(&mut world, (2, -1), "shaft");
        live.place(&mut world, (2, -2), "hand_crank");
        world.set_facing((2, 0), Direction::Down);
        world.env.cranked.insert((2, -2));
        live.place(&mut world, (2, 1), "__water");
        world.env.flowing_water.insert((2, 1));
        tick_live(&mut world, &mut live);
        assert_eq!(world.fluid_at((1, 0)), 10, "pump moves real water");

        // Signal lamp lights up when the lever is on and goes dark when off.
        let mut world = MachineWorld::new();
        let mut live = TestLive::default();
        live.place(&mut world, (0, 0), "signal_lever");
        live.place(&mut world, (1, 0), "signal_wire");
        live.place(&mut world, (2, 0), "signal_lamp");
        world.toggle_lever((0, 0));
        tick_live(&mut world, &mut live);
        assert_eq!(live.active.get(&(2, 0)).copied(), Some(true), "lamp lit");
        world.toggle_lever((0, 0));
        tick_live(&mut world, &mut live);
        assert_eq!(live.active.get(&(2, 0)).copied(), Some(false), "lamp dark");
    }
}
