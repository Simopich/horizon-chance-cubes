//! Original standalone MIT-licensed Chance Cubes mod for Horizon (`pure horizon-mod-api`).
//!
//! Features:
//! - `-100..=+100` chance value system with 55 distinct classic rewards across 5 tiers.
//! - Blocks: `chance_cube`, `compact_giant_cube`, `chance_icosahedron`, `cube_dispenser`.
//! - Items: `chance_pendant_tier1` (`+10`), `chance_pendant_tier2` (`+25`),
//!   `chance_pendant_tier3` (`+50`), `silk_pendant`, `scanner`.
//! - Commands: `/chancecubes info`, `/chancecubes roll <chance>`, `/chancecubes list`.
//! - Server config: `config/chance_cubes-server.toml`.

pub mod config;
pub mod rewards;

use config::ChanceCubesConfig;
use mod_api::{
    Block, BlockEntityPart, BlockEntityRef, BlockPart, BlockState, BlockUpdateFlags, BlocksEvent,
    Command, EntityRef, EquipmentSlot, Flow, Hooks, HostBlockStates, Identifier, InteractionResult,
    Item, ItemStack, ItemsEvent, LevelRef, LivingRef, NeighborChangedEvent,
    OnDestroyedByPlayerEvent, PlayerCommandEvent, PlayerRef, Rarity, RegisterCommandsEvent,
    Registrar, RegistrationContext, ServerHost, ServerTickEvent, SetPlacedByEvent, SoundSource,
    Tag, Text, UseItemOnEvent, UseWithoutItemEvent,
};
use rewards::{
    REWARDS, RewardCategory, Rng, ScheduledEvent, apply_pendant_bonus, execute_reward,
    pendant_bonus_for_item, run_delayed_action, select_reward,
};
use std::sync::{Mutex, OnceLock};

pub const MOD_ID: &str = "chance_cubes";
pub const NBT_CHANCE: &str = "cc_chance";
pub const NBT_INIT: &str = "cc_init";

#[derive(Default)]
struct RuntimeState {
    rng_counter: u64,
    pending: Vec<ScheduledEvent>,
    cached_config: Option<ChanceCubesConfig>,
}

fn runtime() -> &'static Mutex<RuntimeState> {
    static STATE: OnceLock<Mutex<RuntimeState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(RuntimeState::default()))
}

fn get_config(host: &dyn ServerHost) -> ChanceCubesConfig {
    if let Ok(mut st) = runtime().lock() {
        if let Some(cfg) = st.cached_config.clone() {
            return cfg;
        }
        let loaded = ChanceCubesConfig::load_or_create(host);
        st.cached_config = Some(loaded.clone());
        return loaded;
    }
    ChanceCubesConfig::default()
}

fn next_rng(seed_hint: u64) -> Rng {
    let counter = runtime()
        .lock()
        .map(|mut s| {
            s.rng_counter = s.rng_counter.wrapping_add(1);
            s.rng_counter
        })
        .unwrap_or(1);
    let seed = seed_hint
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(counter.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        ^ 0x94D0_49BB_1331_11EB;
    Rng::new(seed)
}

fn pos_seed(pos: [i32; 3], extra: u64) -> u64 {
    (pos[0] as u64).wrapping_mul(73_856_093)
        ^ (pos[1] as u64).wrapping_mul(19_349_663)
        ^ (pos[2] as u64).wrapping_mul(83_492_791)
        ^ extra
}

fn read_chance(nbt: &mod_api::Compound) -> Option<i32> {
    match nbt.get(&NBT_CHANCE.into()) {
        Some(Tag::Int(n)) => Some((*n).clamp(-100, 100)),
        _ => None,
    }
}

fn chance_color(cat: RewardCategory) -> &'static str {
    match cat {
        RewardCategory::VeryLucky => "#38BDF8",
        RewardCategory::Lucky => "#4CAF50",
        RewardCategory::Neutral => "#FBBF24",
        RewardCategory::Unlucky => "#F97316",
        RewardCategory::Chaos => "#EF4444",
    }
}

pub fn chance_open_waila_nbt(chance: i32) -> mod_api::Compound {
    let clamped = chance.clamp(-100, 100);
    let cat = RewardCategory::from_chance(clamped);

    let mut bar = mod_api::Compound::new();
    bar.insert("label".into(), Tag::String(format!("Chance: {clamped:+}").as_str().into()));
    bar.insert("value".into(), Tag::Int(clamped + 100));
    bar.insert("max".into(), Tag::Int(200));
    bar.insert("color".into(), Tag::String(chance_color(cat).into()));

    let mut section = mod_api::Compound::new();
    section.insert(
        "lines".into(),
        Tag::List(vec![Tag::String(format!("Tier: {}", cat.label()).as_str().into())]),
    );
    section.insert("bar".into(), Tag::Compound(bar));
    section
}

fn ensure_cube_chance(host: &mut dyn ServerHost, be: BlockEntityRef, pos: [i32; 3]) -> i32 {
    if let Some(mut data) = be.data(host)
        && let Some(c) = read_chance(&data)
    {
        if !matches!(data.get(&"open_waila".into()), Some(Tag::Compound(_))) {
            data.insert("open_waila".into(), Tag::Compound(chance_open_waila_nbt(c)));
            let _ = be.merge_data(host, data);
        }
        return c;
    }
    let cfg = get_config(host);
    let mut rng = next_rng(pos_seed(pos, 0xCC01));
    let chance = rng.next_range_i32(cfg.min_chance, cfg.max_chance);
    if let Some(mut nbt) = be.data(host) {
        nbt.insert(NBT_CHANCE.into(), Tag::Int(chance));
        nbt.insert(NBT_INIT.into(), Tag::Byte(1));
        nbt.insert(
            "open_waila".into(),
            Tag::Compound(chance_open_waila_nbt(chance)),
        );
        let _ = be.merge_data(host, nbt);
    }
    chance
}

/// Inspect player's held hands (mainhand/offhand) and inventory for pendants.
/// Returns `(total_bonus, silk_active)`. Consumes 1 durability from the matching hand item.
fn check_and_consume_pendant(host: &mut dyn ServerHost, player: PlayerRef) -> (i32, bool) {
    let living = LivingRef::new(EntityRef::from(player));
    let mut best_bonus = 0i32;
    let mut best_slot: Option<EquipmentSlot> = None;
    let mut silk_slot: Option<EquipmentSlot> = None;

    for slot in [EquipmentSlot::OffHand, EquipmentSlot::MainHand] {
        if let Some(stack) = living.equipment(host, slot) {
            let id = stack.item().id(host);
            if id == "chance_cubes:silk_pendant" {
                silk_slot = Some(slot);
            }
            let b = pendant_bonus_for_item(&id);
            if b > best_bonus {
                best_bonus = b;
                best_slot = Some(slot);
            }
        }
    }

    if let Some(slot) = silk_slot {
        let _ = living.hurt_and_break(host, slot, 1);
        return (0, true);
    }

    if let Some(slot) = best_slot {
        let _ = living.hurt_and_break(host, slot, 1);
        return (best_bonus, false);
    }

    // Fallback: passive scan of inventory for a Chance Pendant (does not lose bonus if in bag).
    if let Some(inv) = player.inventory_slots(host) {
        for (_slot_idx, stack) in inv {
            let id = stack.item().id(host);
            let b = pendant_bonus_for_item(&id);
            if b > best_bonus {
                best_bonus = b;
            }
        }
    }

    (best_bonus, false)
}

fn holding_scanner(host: &dyn ServerHost, player: PlayerRef) -> bool {
    let living = LivingRef::new(EntityRef::from(player));
    [EquipmentSlot::MainHand, EquipmentSlot::OffHand]
        .into_iter()
        .any(|slot| {
            living
                .equipment(host, slot)
                .is_some_and(|s| s.item().id(host) == "chance_cubes:scanner")
        })
}

fn trigger_cube_reward(
    host: &mut dyn ServerHost,
    level: LevelRef,
    dimension: &str,
    player_uuid: u128,
    pos: [i32; 3],
    base_chance: i32,
    pendant_bonus: i32,
) {
    let cfg = get_config(host);
    let effective = apply_pendant_bonus(base_chance, pendant_bonus);
    let mut rng = next_rng(pos_seed(pos, (effective as i64 as u64).wrapping_add(player_uuid as u64)));
    let spec = select_reward(effective, cfg.enable_griefing, &mut rng);

    let mut pending = Vec::new();
    execute_reward(host, level, dimension, player_uuid, pos, spec, &cfg, &mut rng, &mut pending);
    if !pending.is_empty()
        && let Ok(mut st) = runtime().lock()
    {
        for ev in pending {
            if st.pending.len() < 128 {
                st.pending.push(ev);
            }
        }
    }
}

fn remove_block_air(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    if let Some(key) = host.block_key("minecraft:air")
        && let Ok(state) = BlockState::of(&host.block_states(), key, &[])
    {
        let _ = level.set_block(
            host,
            pos,
            state,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        );
    }
}

fn give_block_item(host: &mut dyn ServerHost, player: PlayerRef, id: &str) {
    if let Ok(ident) = Identifier::parse(id)
        && let Some(key) = host.item_key(&ident)
        && let Some(stack) = ItemStack::new(key, 1)
    {
        let _ = player.give_stack(host, stack);
    }
}

// ===========================================================================
// 1. Standard Chance Cube
// ===========================================================================

pub struct ChanceCubePart;

#[mod_api::horizon_part]
impl BlockPart for ChanceCubePart {
    fn set_placed_by(&self, host: &mut dyn ServerHost, event: &mut SetPlacedByEvent<'_>) {
        let Some(level) = host.level(host.dimension()) else {
            return;
        };
        if let Some(be) = host.block_entity(level, event.pos) {
            let _ = ensure_cube_chance(host, be, event.pos);
        }
    }

    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        let player = host.player(event.click.player)?;
        if !holding_scanner(host, player) {
            return None;
        }
        let level = player.level(host)?;
        let be = host.block_entity(level, event.click.pos)?;
        let chance = ensure_cube_chance(host, be, event.click.pos);
        let cat = RewardCategory::from_chance(chance);
        let _ = player.tell(
            host,
            Text::literal(format!(
                "§7[§bScanner§7] Chance Value: {}{chance:+} §7| Tier: {}{}",
                cat.color_code(),
                cat.color_code(),
                cat.label()
            )),
        );
        let _ = player.play_sound(
            host,
            "minecraft:block.note_block.chime",
            SoundSource::Players,
            0.9,
            1.4,
        );
        Some(InteractionResult::Consume)
    }

    fn on_destroyed_by_player(
        &self,
        host: &mut dyn ServerHost,
        event: &mut OnDestroyedByPlayerEvent<'_>,
    ) -> Option<bool> {
        let player = host.player(event.player)?;
        let level = player.level(host)?;
        let dim = host.dimension();
        let base_chance = host
            .block_entity(level, event.pos)
            .map_or(0, |be| ensure_cube_chance(host, be, event.pos));

        let (bonus, silk) = check_and_consume_pendant(host, player);
        remove_block_air(host, level, event.pos);

        if silk {
            give_block_item(host, player, "chance_cubes:chance_cube");
            let _ = player.tell(
                host,
                Text::literal("§7[§dSilk Pendant§7] Harvested Chance Cube safely!"),
            );
            let _ = player.play_sound(
                host,
                "minecraft:entity.experience_orb.pickup",
                SoundSource::Players,
                0.8,
                1.5,
            );
        } else {
            if bonus > 0 {
                let _ = player.action_bar(
                    host,
                    Text::literal(format!("§bPendant Shift: +{bonus} chance!")),
                );
            }
            trigger_cube_reward(host, level, dim, event.player, event.pos, base_chance, bonus);
        }
        Some(true)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for ChanceCubePart {}

// ===========================================================================
// 2. Compact Giant Cube (triple reward burst!)
// ===========================================================================

pub struct CompactGiantCubePart;

#[mod_api::horizon_part]
impl BlockPart for CompactGiantCubePart {
    fn on_destroyed_by_player(
        &self,
        host: &mut dyn ServerHost,
        event: &mut OnDestroyedByPlayerEvent<'_>,
    ) -> Option<bool> {
        let player = host.player(event.player)?;
        let level = player.level(host)?;
        let dim = host.dimension();
        let cfg = get_config(host);
        let (bonus, silk) = check_and_consume_pendant(host, player);
        remove_block_air(host, level, event.pos);

        if silk {
            give_block_item(host, player, "chance_cubes:compact_giant_cube");
            let _ = player.tell(
                host,
                Text::literal("§7[§dSilk Pendant§7] Harvested Compact Giant Cube safely!"),
            );
            return Some(true);
        }

        if !cfg.enable_giant_cubes {
            let _ = player.tell(
                host,
                Text::literal("§7[§dChance Cubes§7] Giant Cubes are disabled by server config."),
            );
            trigger_cube_reward(host, level, dim, event.player, event.pos, 0, bonus);
            return Some(true);
        }

        let _ = player.title_times(host, 5, 35, 10);
        let _ = player.title(host, Text::literal("§d§lGIANT CHANCE CUBE!"));
        let _ = player.subtitle(host, Text::literal("§7Rolling 3 rewards..."));
        let _ = level.play_sound(
            host,
            "minecraft:entity.ender_dragon.growl",
            [
                event.pos[0] as f64 + 0.5,
                event.pos[1] as f64 + 0.5,
                event.pos[2] as f64 + 0.5,
            ],
            SoundSource::Blocks,
            0.8,
            1.1,
        );

        let mut rng = next_rng(pos_seed(event.pos, 0x61A7_C0BE));
        for i in 0..3 {
            let base = rng.next_range_i32(cfg.min_chance, cfg.max_chance);
            let shifted = apply_pendant_bonus(base, bonus);
            let spec = select_reward(shifted, cfg.enable_griefing, &mut rng);
            let mut pending = Vec::new();
            let offset_pos = [event.pos[0] + i - 1, event.pos[1], event.pos[2]];
            execute_reward(host, level, dim, event.player, offset_pos, spec, &cfg, &mut rng, &mut pending);
            if let Ok(mut st) = runtime().lock() {
                for ev in pending {
                    if st.pending.len() < 128 {
                        st.pending.push(ev);
                    }
                }
            }
        }
        Some(true)
    }
}

// ===========================================================================
// 3. Chance Icosahedron (high-variance rare loot cube)
// ===========================================================================

pub struct ChanceIcosahedronPart;

#[mod_api::horizon_part]
impl BlockPart for ChanceIcosahedronPart {
    fn on_destroyed_by_player(
        &self,
        host: &mut dyn ServerHost,
        event: &mut OnDestroyedByPlayerEvent<'_>,
    ) -> Option<bool> {
        let player = host.player(event.player)?;
        let level = player.level(host)?;
        let dim = host.dimension();
        let (bonus, silk) = check_and_consume_pendant(host, player);
        remove_block_air(host, level, event.pos);

        if silk {
            give_block_item(host, player, "chance_cubes:chance_icosahedron");
            return Some(true);
        }

        let mut rng = next_rng(pos_seed(event.pos, 0x1C05_AE90));
        // High variance: swings hard between -100..-60 or +60..+100!
        let base = if rng.next_range_i32(0, 1) == 0 {
            rng.next_range_i32(-100, -60)
        } else {
            rng.next_range_i32(60, 100)
        };
        let _ = player.title(host, Text::literal("§b§lICOSAHEDRON!"));
        let _ = player.subtitle(host, Text::literal("§7High-stakes roll..."));
        trigger_cube_reward(host, level, dim, event.player, event.pos, base, bonus);
        Some(true)
    }
}

// ===========================================================================
// 4. Cube Dispenser (right-click or redstone triggers a Chance Cube roll)
// ===========================================================================

pub struct CubeDispenserPart;

#[mod_api::horizon_part]
impl BlockPart for CubeDispenserPart {
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let player = host.player(event.click.player)?;
        let level = player.level(host)?;
        let dim = host.dimension();
        let mut rng = next_rng(pos_seed(event.click.pos, 0xD15F_E45E));
        let cfg = get_config(host);
        let base = rng.next_range_i32(cfg.min_chance, cfg.max_chance);
        let spawn_pos = [event.click.pos[0], event.click.pos[1] + 1, event.click.pos[2]];
        let _ = level.play_sound(
            host,
            "minecraft:block.dispenser.dispense",
            [
                event.click.pos[0] as f64 + 0.5,
                event.click.pos[1] as f64 + 0.5,
                event.click.pos[2] as f64 + 0.5,
            ],
            SoundSource::Blocks,
            1.0,
            1.0,
        );
        trigger_cube_reward(host, level, dim, event.click.player, spawn_pos, base, 0);
        Some(InteractionResult::Consume)
    }

    fn neighbor_changed(
        &self,
        _level: &mut dyn mod_api::LevelTicksHost,
        _event: &mut NeighborChangedEvent,
    ) {
        // Redstone trigger place-holder: actual reward dispensing runs safely via player interaction
        // to ensure a valid target player UUID is always available.
    }
}

// ===========================================================================
// Command Helpers
// ===========================================================================

fn handle_command(host: &mut dyn ServerHost, event: &mut PlayerCommandEvent<'_>) -> Flow {
    let raw = event.command.trim().trim_start_matches('/');
    let mut parts = raw.split_whitespace();
    let Some(root) = parts.next() else {
        return Flow::Continue;
    };
    if root != "chancecubes" && root != "cc" {
        return Flow::Continue;
    }

    let sub = parts.next().unwrap_or("info");
    match sub {
        "info" => {
            let cfg = get_config(host);
            event.replies.push(Text::literal(format!(
                "§d§lChance Cubes v0.1.0 §7— {} distinct rewards | griefing: {} | giant_cubes: {} | max_spawn: {} | range: {}..{}",
                REWARDS.len(),
                cfg.enable_griefing,
                cfg.enable_giant_cubes,
                cfg.max_entity_spawn,
                cfg.min_chance,
                cfg.max_chance
            )));
            Flow::Cancel
        }
        "list" => {
            let mut summary = String::from("§d§lChance Cubes Rewards: ");
            for cat in RewardCategory::ALL {
                let count = REWARDS.iter().filter(|r| r.category == cat).count();
                summary.push_str(&format!(
                    "{}{} ({}, {})§7 | ",
                    cat.color_code(),
                    cat.label(),
                    count,
                    cat.range_label()
                ));
            }
            event.replies.push(Text::literal(summary));
            Flow::Cancel
        }
        "roll" => {
            let Some(raw_val) = parts.next() else {
                event
                    .replies
                    .push(Text::literal("§cUsage: /chancecubes roll <-100..100>"));
                return Flow::Cancel;
            };
            let Ok(chance) = raw_val.parse::<i32>() else {
                event
                    .replies
                    .push(Text::literal("§cChance must be an integer between -100 and 100."));
                return Flow::Cancel;
            };
            let clamped = chance.clamp(-100, 100);
            if let Some(player) = host.player(event.player)
                && let Some(level) = player.level(host)
                && let Some(p_pos) = EntityRef::from(player).position(host)
            {
                let pos = [
                    p_pos[0].floor() as i32,
                    p_pos[1].floor() as i32,
                    p_pos[2].floor() as i32,
                ];
                let dim = host.dimension();
                trigger_cube_reward(host, level, dim, event.player, pos, clamped, 0);
            }
            Flow::Cancel
        }
        _ => {
            event.replies.push(Text::literal(
                "§dChance Cubes commands: §f/chancecubes info §7| §f/chancecubes list §7| §f/chancecubes roll <chance>",
            ));
            Flow::Cancel
        }
    }
}

// ===========================================================================
// Mod Entry Point
// ===========================================================================

#[derive(Default)]
pub struct ChanceCubesMod;

fn make_pendant_item(id: &str, max_damage: i32, rarity: Rarity) -> Item {
    let mut item = Item::default();
    item.id = format!("{MOD_ID}:{id}");
    item.template = "minecraft:emerald".to_owned();
    item.max_stack_size = Some(1);
    item.rarity = Some(rarity);
    item.components
        .push(("minecraft:max_damage".to_owned(), Some(Tag::Int(max_damage))));
    item
}

#[mod_api::horizon_mod]
impl Hooks for ChanceCubesMod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let cc_be = r
            .block_entity_type("chance_cube")
            .blocks(&["chance_cubes:chance_cube"])
            .build();
        let _ = r.block_entity_part(&cc_be, ChanceCubePart);

        let giant_key = r.block_key("chance_cubes:compact_giant_cube");
        r.block_part(giant_key, CompactGiantCubePart);

        let ico_key = r.block_key("chance_cubes:chance_icosahedron");
        r.block_part(ico_key, ChanceIcosahedronPart);

        let disp_key = r.block_key("chance_cubes:cube_dispenser");
        r.block_part(disp_key, CubeDispenserPart);
    }

    fn blocks(&self, _cx: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        let mut chance_cube = Block::new("chance_cubes:chance_cube", "minecraft:iron_block");
        chance_cube.properties.hardness = Some(0.5);
        chance_cube.properties.explosion_resistance = Some(1.0);
        event.blocks.push(chance_cube);

        let mut giant_cube =
            Block::new("chance_cubes:compact_giant_cube", "minecraft:diamond_block");
        giant_cube.properties.hardness = Some(1.0);
        giant_cube.properties.explosion_resistance = Some(4.0);
        event.blocks.push(giant_cube);

        let mut icosahedron =
            Block::new("chance_cubes:chance_icosahedron", "minecraft:amethyst_block");
        icosahedron.properties.hardness = Some(0.8);
        icosahedron.properties.explosion_resistance = Some(3.0);
        icosahedron.properties.occludes = Some(false);
        event.blocks.push(icosahedron);

        let mut dispenser = Block::new("chance_cubes:cube_dispenser", "minecraft:iron_block");
        dispenser.properties.hardness = Some(2.5);
        dispenser.properties.explosion_resistance = Some(6.0);
        event.blocks.push(dispenser);
    }

    fn items(&self, _cx: &RegistrationContext, event: &mut ItemsEvent<'_>) {
        event.items.push(make_pendant_item("chance_pendant_tier1", 16, Rarity::Uncommon));
        event.items.push(make_pendant_item("chance_pendant_tier2", 32, Rarity::Rare));
        event.items.push(make_pendant_item("chance_pendant_tier3", 64, Rarity::Epic));
        event.items.push(make_pendant_item("silk_pendant", 16, Rarity::Rare));

        let mut scanner = Item::default();
        scanner.id = format!("{MOD_ID}:scanner");
        scanner.template = "minecraft:spyglass".to_owned();
        scanner.max_stack_size = Some(1);
        scanner.rarity = Some(Rarity::Uncommon);
        event.items.push(scanner);
    }

    fn register_commands(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event
            .commands
            .push(Command::new("chancecubes info").alias("cc"));
        event.commands.push(Command::new("chancecubes list"));
        event
            .commands
            .push(Command::op("chancecubes roll <chance:integer>", 2));
    }

    fn player_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerCommandEvent<'_>,
    ) -> Flow {
        handle_command(host, event)
    }

    fn server_tick(&self, host: &mut dyn ServerHost, _event: &mut ServerTickEvent<'_>) {
        let ready: Vec<rewards::DelayedAction> = {
            let Ok(mut st) = runtime().lock() else {
                return;
            };
            if st.pending.is_empty() {
                return;
            }
            let mut due = Vec::new();
            st.pending.retain_mut(|ev| {
                if ev.ticks_left == 0 {
                    due.push(ev.action.clone());
                    false
                } else {
                    ev.ticks_left -= 1;
                    true
                }
            });
            due
        };
        for action in ready {
            run_delayed_action(host, action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rewards::filter_rewards;
    use std::collections::HashSet;

    #[test]
    fn reward_pool_has_50_plus_unique_valid_rewards() {
        assert!(REWARDS.len() >= 50, "expected >= 50 rewards, got {}", REWARDS.len());
        let mut ids = HashSet::new();
        for r in REWARDS {
            assert!(ids.insert(r.id), "duplicate reward id: {}", r.id);
            assert!(!r.name.is_empty(), "empty name for {}", r.id);
            assert!(
                (-100..=100).contains(&r.chance_value),
                "chance out of bounds for {}: {}",
                r.id,
                r.chance_value
            );
            assert_eq!(
                RewardCategory::from_chance(r.chance_value),
                r.category,
                "reward {} category mismatch for chance {}",
                r.id,
                r.chance_value
            );
        }
    }

    #[test]
    fn all_five_categories_are_well_populated() {
        for cat in RewardCategory::ALL {
            let count = REWARDS.iter().filter(|r| r.category == cat).count();
            assert!(count >= 10, "category {:?} has only {} rewards", cat, count);
        }
    }

    #[test]
    fn reward_filtering_respects_chance_and_griefing() {
        let lucky = filter_rewards(90, true);
        assert!(!lucky.is_empty());
        assert!(lucky.iter().all(|r| r.chance_value >= 65));

        let safe_chaos = filter_rewards(-90, false);
        assert!(!safe_chaos.is_empty());
        assert!(safe_chaos.iter().all(|r| !r.griefing));
    }

    #[test]
    fn pendant_shift_math_clamps_properly() {
        assert_eq!(pendant_bonus_for_item("chance_cubes:chance_pendant_tier1"), 10);
        assert_eq!(pendant_bonus_for_item("chance_cubes:chance_pendant_tier2"), 25);
        assert_eq!(pendant_bonus_for_item("chance_cubes:chance_pendant_tier3"), 50);
        assert_eq!(pendant_bonus_for_item("minecraft:stick"), 0);

        assert_eq!(apply_pendant_bonus(-20, 10), -10);
        assert_eq!(apply_pendant_bonus(0, 25), 25);
        assert_eq!(apply_pendant_bonus(80, 50), 100);
        assert_eq!(apply_pendant_bonus(-100, 0), -100);
    }

    #[test]
    fn config_toml_roundtrip_and_sanitize() {
        let cfg = ChanceCubesConfig {
            enable_griefing: false,
            enable_giant_cubes: true,
            max_entity_spawn: 99,
            min_chance: 50,
            max_chance: -20,
        };
        let parsed = ChanceCubesConfig::parse_toml(&cfg.to_toml());
        assert!(!parsed.enable_griefing);
        assert!(parsed.enable_giant_cubes);
        assert_eq!(parsed.max_entity_spawn, 32);
        assert_eq!(parsed.min_chance, -20);
        assert_eq!(parsed.max_chance, 50);
    }

    #[test]
    fn rng_select_reward_is_deterministic_and_varied() {
        let mut r1 = Rng::new(42);
        let mut r2 = Rng::new(42);
        for _ in 0..10 {
            assert_eq!(
                select_reward(0, true, &mut r1).id,
                select_reward(0, true, &mut r2).id
            );
        }
        let mut seen = HashSet::new();
        for _ in 0..30 {
            seen.insert(select_reward(0, true, &mut r1).id);
        }
        assert!(seen.len() >= 3, "expected varied reward selection");
    }

    #[test]
    fn open_waila_compound_matches_chance_and_tier() {
        let lucky = chance_open_waila_nbt(75);
        assert!(matches!(lucky.get(&"lines".into()), Some(Tag::List(l)) if l.len() == 1));
        let Some(Tag::Compound(bar)) = lucky.get(&"bar".into()) else {
            panic!("expected open_waila.bar compound");
        };
        assert_eq!(bar.get(&"label".into()), Some(&Tag::String("Chance: +75".into())));
        assert_eq!(bar.get(&"value".into()), Some(&Tag::Int(175)));
        assert_eq!(bar.get(&"max".into()), Some(&Tag::Int(200)));
        assert_eq!(bar.get(&"color".into()), Some(&Tag::String("#38BDF8".into())));

        let chaos = chance_open_waila_nbt(-150);
        let Some(Tag::Compound(cbar)) = chaos.get(&"bar".into()) else {
            panic!("expected open_waila.bar compound");
        };
        assert_eq!(cbar.get(&"label".into()), Some(&Tag::String("Chance: -100".into())));
        assert_eq!(cbar.get(&"value".into()), Some(&Tag::Int(0)));
        assert_eq!(cbar.get(&"color".into()), Some(&Tag::String("#EF4444".into())));
    }
}
