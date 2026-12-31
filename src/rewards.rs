//! Classic Chance Cubes reward pool (`-100..=+100`), deterministic RNG, selection,
//! and crash-safe world execution helpers.

use crate::config::ChanceCubesConfig;
use mod_api::{
    ActiveEffect, BlockState, BlockUpdateFlags, EntityRef, EntitySpawn, EquipmentSlot,
    HostBlockStates, Identifier, ItemStack, LevelRef, LivingRef, PlayerRef, ServerHost,
    SoundSource, SpawnBody, SpawnReason, Text,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RewardCategory {
    VeryLucky,
    Lucky,
    Neutral,
    Unlucky,
    Chaos,
}

impl RewardCategory {
    pub const ALL: [Self; 5] = [
        Self::VeryLucky,
        Self::Lucky,
        Self::Neutral,
        Self::Unlucky,
        Self::Chaos,
    ];

    pub fn from_chance(chance: i32) -> Self {
        match chance.clamp(-100, 100) {
            60..=100 => Self::VeryLucky,
            15..=59 => Self::Lucky,
            -14..=14 => Self::Neutral,
            -59..=-15 => Self::Unlucky,
            _ => Self::Chaos,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::VeryLucky => "Very Lucky",
            Self::Lucky => "Lucky",
            Self::Neutral => "Neutral / Silly",
            Self::Unlucky => "Unlucky",
            Self::Chaos => "Chaos / Very Unlucky",
        }
    }

    pub fn color_code(self) -> &'static str {
        match self {
            Self::VeryLucky => "§b",
            Self::Lucky => "§a",
            Self::Neutral => "§e",
            Self::Unlucky => "§6",
            Self::Chaos => "§c",
        }
    }

    pub fn range_label(self) -> &'static str {
        match self {
            Self::VeryLucky => "+60..+100",
            Self::Lucky => "+15..+59",
            Self::Neutral => "-14..+14",
            Self::Unlucky => "-59..-15",
            Self::Chaos => "-100..-60",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RewardSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub chance_value: i32,
    pub category: RewardCategory,
    /// True when the reward places destructive blocks (lava, fire, TNT, crater).
    pub griefing: bool,
}

/// Complete registry of 55 distinct classic Chance Cubes rewards (11 per tier).
pub const REWARDS: &[RewardSpec] = &[
    // --- Very Lucky (+60..=+100) ---
    RewardSpec { id: "diamond_block_shower", name: "Diamond Block Shower", chance_value: 95, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "treasure_chest", name: "Netherite & Gem Treasure", chance_value: 90, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "diamond_gear_kit", name: "Enchanted Diamond Gear Kit", chance_value: 85, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "beacon_star", name: "Beacon & Nether Star", chance_value: 100, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "heros_feast", name: "Hero's Feast", chance_value: 70, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "totem_cache", name: "Totem & Golden Apple Cache", chance_value: 92, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "ore_fountain", name: "Ore Fountain", chance_value: 80, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "xp_rain", name: "Experience Rain", chance_value: 75, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "village_shrine", name: "Mini Shrine & Loot", chance_value: 78, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "rainbow_wool_tower", name: "Rainbow Wool Tower", chance_value: 65, category: RewardCategory::VeryLucky, griefing: false },
    RewardSpec { id: "elytra_starter", name: "Elytra & Rocket Pack", chance_value: 88, category: RewardCategory::VeryLucky, griefing: false },

    // --- Lucky (+15..=+59) ---
    RewardSpec { id: "ore_cluster", name: "Mixed Ore Cluster", chance_value: 35, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "ingot_bundle", name: "Ingot Bundle", chance_value: 42, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "archer_kit", name: "Enchanted Archer Kit", chance_value: 38, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "taming_kit", name: "Taming & Saddle Kit", chance_value: 30, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "mini_farm", name: "Instant Mini Farm", chance_value: 28, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "enchanting_corner", name: "Enchanting Corner", chance_value: 52, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "ender_pearl_stash", name: "Ender Pearl Stash", chance_value: 45, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "potion_pack", name: "Luck & Vitality Pack", chance_value: 40, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "cake_party", name: "Cake Party", chance_value: 22, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "flower_garden", name: "Flower Garden Burst", chance_value: 18, category: RewardCategory::Lucky, griefing: false },
    RewardSpec { id: "builder_bundle", name: "Builder's Supply Crate", chance_value: 25, category: RewardCategory::Lucky, griefing: false },

    // --- Neutral / Silly (-14..=+14) ---
    RewardSpec { id: "wait_for_it", name: "Wait For It...", chance_value: 0, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "renamed_mystery_item", name: "Mystery Renamed Treasure", chance_value: 2, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "sheep_rave", name: "Sheep Rave", chance_value: 6, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "animal_rain", name: "Rain of Chickens & Pigs", chance_value: 4, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "obsidian_box", name: "Obsidian Box (With Pickaxe!)", chance_value: -8, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "anvil_prank", name: "Anvil Drop Prank", chance_value: -12, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "confetti_party", name: "Confetti & Fireworks Party", chance_value: 10, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "random_potion", name: "Mystery Potion Effect", chance_value: 0, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "cobweb_room", name: "Cobweb Surprise", chance_value: -10, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "sign_message", name: "Fortune Message", chance_value: 5, category: RewardCategory::Neutral, griefing: false },
    RewardSpec { id: "slime_bounce", name: "Bouncy Slime Party", chance_value: -2, category: RewardCategory::Neutral, griefing: false },

    // --- Unlucky (-59..=-15) ---
    RewardSpec { id: "zombie_ambush", name: "Zombie Ambush", chance_value: -30, category: RewardCategory::Unlucky, griefing: false },
    RewardSpec { id: "skeleton_ambush", name: "Skeleton Ambush", chance_value: -35, category: RewardCategory::Unlucky, griefing: false },
    RewardSpec { id: "spider_ambush", name: "Spider Pack", chance_value: -25, category: RewardCategory::Unlucky, griefing: false },
    RewardSpec { id: "creeper_surprise", name: "Creeper Surprise", chance_value: -45, category: RewardCategory::Unlucky, griefing: false },
    RewardSpec { id: "lava_pit_trap", name: "Lava Pit Trap", chance_value: -50, category: RewardCategory::Unlucky, griefing: true },
    RewardSpec { id: "water_flood", name: "Water Flood Cube", chance_value: -20, category: RewardCategory::Unlucky, griefing: true },
    RewardSpec { id: "lightning_strike", name: "Lightning Strike", chance_value: -40, category: RewardCategory::Unlucky, griefing: true },
    RewardSpec { id: "silverfish_swarm", name: "Silverfish Swarm", chance_value: -38, category: RewardCategory::Unlucky, griefing: false },
    RewardSpec { id: "falling_gravel_trap", name: "Falling Sand & Gravel", chance_value: -28, category: RewardCategory::Unlucky, griefing: true },
    RewardSpec { id: "debuff_splash", name: "Debuff Splash", chance_value: -32, category: RewardCategory::Unlucky, griefing: false },
    RewardSpec { id: "iron_bar_cage", name: "Iron Bar Cage", chance_value: -48, category: RewardCategory::Unlucky, griefing: false },

    // --- Chaos / Very Unlucky (-100..=-60) ---
    RewardSpec { id: "dreaded_countdown", name: "Dreaded Countdown", chance_value: -95, category: RewardCategory::Chaos, griefing: true },
    RewardSpec { id: "mini_tnt_rain", name: "Mini TNT Rain", chance_value: -85, category: RewardCategory::Chaos, griefing: true },
    RewardSpec { id: "skeleton_sniper_squad", name: "Skeleton Sniper Squad", chance_value: -75, category: RewardCategory::Chaos, griefing: false },
    RewardSpec { id: "charged_creeper_trio", name: "Charged Creeper Trio", chance_value: -90, category: RewardCategory::Chaos, griefing: true },
    RewardSpec { id: "nether_invasion", name: "Nether Invasion", chance_value: -88, category: RewardCategory::Chaos, griefing: true },
    RewardSpec { id: "bedrock_dome", name: "Glass & Obsidian Prison", chance_value: -72, category: RewardCategory::Chaos, griefing: true },
    RewardSpec { id: "huge_crater", name: "Controlled Crater", chance_value: -92, category: RewardCategory::Chaos, griefing: true },
    RewardSpec { id: "meteor_strike", name: "Meteor Strike", chance_value: -86, category: RewardCategory::Chaos, griefing: true },
    RewardSpec { id: "slime_stampede", name: "Slime Stampede", chance_value: -65, category: RewardCategory::Chaos, griefing: false },
    RewardSpec { id: "boss_mini_fight", name: "Champion Boss Fight", chance_value: -98, category: RewardCategory::Chaos, griefing: false },
    RewardSpec { id: "tnt_drop_prank", name: "Short-Fuse TNT Drop", chance_value: -62, category: RewardCategory::Chaos, griefing: true },
];

/// Deterministic SplitMix64 PRNG (no external dependencies required).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_range_i32(&mut self, min: i32, max: i32) -> i32 {
        if min >= max {
            return min;
        }
        let span = (max as i64 - min as i64 + 1) as u64;
        min + (self.next_u64() % span) as i32
    }

    pub fn next_usize(&mut self, len: usize) -> usize {
        if len <= 1 {
            return 0;
        }
        (self.next_u64() % len as u64) as usize
    }
}

/// Shift a cube's base chance upward by a pendant bonus, clamped to `-100..=+100`.
pub fn apply_pendant_bonus(base_chance: i32, bonus: i32) -> i32 {
    base_chance.saturating_add(bonus).clamp(-100, 100)
}

/// Bonus granted by a Chance Pendant item id (0 if not a pendant).
pub fn pendant_bonus_for_item(item_id: &str) -> i32 {
    match item_id {
        "chance_cubes:chance_pendant_tier1" => 10,
        "chance_cubes:chance_pendant_tier2" => 25,
        "chance_cubes:chance_pendant_tier3" => 50,
        _ => 0,
    }
}

/// Filter rewards eligible for a given chance value and griefing setting.
/// First tries rewards within `window` (±25), falling back to the same category, then all allowed.
pub fn filter_rewards(chance: i32, allow_griefing: bool) -> Vec<&'static RewardSpec> {
    let clamped = chance.clamp(-100, 100);
    let mut matches: Vec<&'static RewardSpec> = REWARDS
        .iter()
        .filter(|r| (allow_griefing || !r.griefing) && (r.chance_value - clamped).abs() <= 25)
        .collect();
    if !matches.is_empty() {
        return matches;
    }
    let cat = RewardCategory::from_chance(clamped);
    matches = REWARDS
        .iter()
        .filter(|r| (allow_griefing || !r.griefing) && r.category == cat)
        .collect();
    if !matches.is_empty() {
        return matches;
    }
    REWARDS
        .iter()
        .filter(|r| allow_griefing || !r.griefing)
        .collect()
}

/// Weighted selection from rewards near `chance`, favoring closer chance ratings.
pub fn select_reward(chance: i32, allow_griefing: bool, rng: &mut Rng) -> &'static RewardSpec {
    let candidates = filter_rewards(chance, allow_griefing);
    if candidates.is_empty() {
        return &REWARDS[0];
    }
    let clamped = chance.clamp(-100, 100);
    let mut total_weight: u64 = 0;
    let weights: Vec<u64> = candidates
        .iter()
        .map(|r| {
            let diff = (r.chance_value - clamped).unsigned_abs() as u64;
            let w = 30u64.saturating_sub(diff).max(1);
            total_weight += w;
            w
        })
        .collect();
    let mut roll = rng.next_u64() % total_weight.max(1);
    for (spec, w) in candidates.iter().zip(weights) {
        if roll < w {
            return spec;
        }
        roll -= w;
    }
    candidates[0]
}

/// Scheduled delayed event executed in `Hooks::server_tick`.
#[derive(Clone, Debug)]
pub enum DelayedAction {
    Message { player: u128, text: String },
    Title { player: u128, title: String, subtitle: String },
    GiveItem { player: u128, item: &'static str, count: u32, name: Option<&'static str> },
    PlaceBlock { dimension: String, pos: [i32; 3], block: &'static str },
    SpawnMob { dimension: String, pos: [f64; 3], entity: &'static str, count: u32 },
    LavaTrap { dimension: String, center: [i32; 3] },
    BlastEffect { dimension: String, pos: [i32; 3], radius: i32, enable_griefing: bool },
}

#[derive(Clone, Debug)]
pub struct ScheduledEvent {
    pub ticks_left: u32,
    pub action: DelayedAction,
}

fn block_state(host: &dyn ServerHost, id: &str) -> Option<BlockState> {
    let key = host.block_key(id)?;
    let meta = host.block_states();
    BlockState::of(&meta, key, &[]).ok()
}

fn set_block(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], id: &str) {
    if let Some(state) = block_state(host, id) {
        let _ = level.set_block(
            host,
            pos,
            state,
            BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
        );
    }
}

fn make_stack(host: &dyn ServerHost, id: &str, count: u32) -> Option<ItemStack> {
    let ident = Identifier::parse(id).ok()?;
    let key = host.item_key(&ident)?;
    ItemStack::new(key, count.max(1))
}

fn give_item(host: &mut dyn ServerHost, player: PlayerRef, id: &str, count: u32) {
    if let Some(stack) = make_stack(host, id, count) {
        let _ = player.give_stack(host, stack);
    }
}

fn give_named_glint_item(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    id: &str,
    count: u32,
    name: &str,
    glint: bool,
) {
    if let Some(mut stack) = make_stack(host, id, count) {
        let _ = stack.set_display(host, Some(&Text::literal(name)), &[]);
        if glint {
            stack.set_glint_override(host, Some(true));
        }
        let _ = player.give_stack(host, stack);
    }
}

fn add_effect(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    effect_id: &str,
    duration_ticks: i32,
    amplifier: i32,
) {
    let Some(key) = host.effect_key(effect_id) else {
        return;
    };
    let living = LivingRef::new(EntityRef::from(player));
    let effect = ActiveEffect::new(key, duration_ticks, amplifier, false, true, true);
    let _ = living.add_effect(host, &effect);
}

fn spawn_mobs(
    host: &mut dyn ServerHost,
    level: LevelRef,
    entity_id: &str,
    pos: [f64; 3],
    count: u32,
    cap: u32,
    rng: &mut Rng,
) -> Vec<mod_api::EntityRef> {
    let actual = count.min(cap.max(1));
    let mut out = Vec::with_capacity(actual as usize);
    for _ in 0..actual {
        let ox = rng.next_range_i32(-2, 2) as f64;
        let oz = rng.next_range_i32(-2, 2) as f64;
        if let Some(e) = level.spawn_mob(host, entity_id, [pos[0] + ox, pos[1], pos[2] + oz], SpawnReason::Event) {
            out.push(e);
        }
    }
    out
}

fn spawn_entity(
    host: &mut dyn ServerHost,
    level: LevelRef,
    entity_id: &str,
    pos: [f64; 3],
) -> Option<mod_api::EntityRef> {
    let spawn = EntitySpawn::new(SpawnBody::General);
    level.spawn_entity(host, entity_id, pos, &spawn)
}

fn play_sound(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3], sound: &str, vol: f32, pitch: f32) {
    let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    let _ = level.play_sound(host, sound, at, SoundSource::Blocks, vol, pitch);
}

fn tell_player(host: &mut dyn ServerHost, player: PlayerRef, msg: &str) {
    let _ = player.tell(host, Text::literal(msg));
}

fn schedule(pending: &mut Vec<ScheduledEvent>, ticks_left: u32, action: DelayedAction) {
    // Hard cap pending queue to protect against spam/crashes.
    if pending.len() < 128 {
        pending.push(ScheduledEvent { ticks_left, action });
    }
}

/// Execute a single Chance Cubes reward safely. Returns any delayed events to schedule.
#[allow(clippy::too_many_arguments)]
pub fn execute_reward(
    host: &mut dyn ServerHost,
    level: LevelRef,
    dimension: &str,
    player_uuid: u128,
    pos: [i32; 3],
    spec: &RewardSpec,
    cfg: &ChanceCubesConfig,
    rng: &mut Rng,
    pending: &mut Vec<ScheduledEvent>,
) {
    let Some(player) = host.player(player_uuid) else {
        return;
    };
    let center_f = [pos[0] as f64 + 0.5, pos[1] as f64 + 1.0, pos[2] as f64 + 0.5];
    let p_pos = EntityRef::from(player).position(host).unwrap_or(center_f);
    let p_block = [p_pos[0].floor() as i32, p_pos[1].floor() as i32, p_pos[2].floor() as i32];
    let cap = cfg.max_entity_spawn.clamp(1, 32);

    tell_player(
        host,
        player,
        &format!(
            "§7[§dChance Cubes§7] {}{} §7(chance {})",
            spec.category.color_code(),
            spec.name,
            spec.chance_value
        ),
    );

    match spec.id {
        // ==================== VERY LUCKY ====================
        "diamond_block_shower" => {
            give_item(host, player, "minecraft:diamond_block", 4);
            give_item(host, player, "minecraft:diamond", 12);
            play_sound(host, level, pos, "minecraft:entity.player.levelup", 1.0, 1.3);
        }
        "treasure_chest" => {
            give_item(host, player, "minecraft:netherite_ingot", 2);
            give_item(host, player, "minecraft:emerald", 16);
            give_item(host, player, "minecraft:gold_ingot", 24);
            give_item(host, player, "minecraft:diamond", 10);
            set_block(host, level, pos, "minecraft:chest");
            play_sound(host, level, pos, "minecraft:ui.toast.challenge_complete", 1.0, 1.0);
        }
        "diamond_gear_kit" => {
            for (item, name) in [
                ("minecraft:diamond_helmet", "Lucky Crown"),
                ("minecraft:diamond_chestplate", "Lucky Aegis"),
                ("minecraft:diamond_leggings", "Lucky Greaves"),
                ("minecraft:diamond_boots", "Lucky Striders"),
                ("minecraft:diamond_sword", "Blade of Fortune"),
                ("minecraft:diamond_pickaxe", "Fortune's Pick"),
            ] {
                give_named_glint_item(host, player, item, 1, name, true);
            }
            play_sound(host, level, pos, "minecraft:item.armor.equip_diamond", 1.0, 1.1);
        }
        "beacon_star" => {
            give_item(host, player, "minecraft:nether_star", 1);
            give_item(host, player, "minecraft:emerald_block", 9);
            give_item(host, player, "minecraft:glass", 5);
            give_item(host, player, "minecraft:obsidian", 3);
            play_sound(host, level, pos, "minecraft:block.beacon.activate", 1.0, 1.0);
        }
        "heros_feast" => {
            give_item(host, player, "minecraft:golden_apple", 6);
            give_item(host, player, "minecraft:golden_carrot", 24);
            give_item(host, player, "minecraft:cooked_beef", 32);
            give_item(host, player, "minecraft:cake", 2);
            give_item(host, player, "minecraft:milk_bucket", 1);
            play_sound(host, level, pos, "minecraft:entity.player.burp", 0.9, 1.1);
        }
        "totem_cache" => {
            give_item(host, player, "minecraft:totem_of_undying", 2);
            give_item(host, player, "minecraft:enchanted_golden_apple", 1);
            give_item(host, player, "minecraft:golden_apple", 4);
            play_sound(host, level, pos, "minecraft:item.totem.use", 0.8, 1.2);
        }
        "ore_fountain" => {
            let ores = [
                "minecraft:iron_block",
                "minecraft:gold_block",
                "minecraft:emerald_block",
                "minecraft:diamond_block",
            ];
            for (dy, ore) in ores.iter().enumerate() {
                set_block(host, level, [pos[0], pos[1] + dy as i32, pos[2]], ore);
            }
            give_item(host, player, "minecraft:raw_gold", 16);
            give_item(host, player, "minecraft:raw_iron", 24);
            play_sound(host, level, pos, "minecraft:entity.experience_orb.pickup", 1.0, 1.4);
        }
        "xp_rain" => {
            let _ = player.give_levels(host, 12);
            give_item(host, player, "minecraft:experience_bottle", 32);
            play_sound(host, level, pos, "minecraft:entity.player.levelup", 1.0, 1.0);
        }
        "village_shrine" => {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    set_block(host, level, [pos[0] + dx, pos[1] - 1, pos[2] + dz], "minecraft:quartz_block");
                }
            }
            set_block(host, level, pos, "minecraft:chest");
            set_block(host, level, [pos[0], pos[1] + 1, pos[2]], "minecraft:lantern");
            give_item(host, player, "minecraft:emerald", 12);
            give_item(host, player, "minecraft:bell", 1);
            play_sound(host, level, pos, "minecraft:block.bell.use", 1.0, 1.0);
        }
        "rainbow_wool_tower" => {
            let wools = [
                "minecraft:red_wool",
                "minecraft:orange_wool",
                "minecraft:yellow_wool",
                "minecraft:lime_wool",
                "minecraft:light_blue_wool",
                "minecraft:purple_wool",
                "minecraft:magenta_wool",
            ];
            for (dy, wool) in wools.iter().enumerate() {
                set_block(host, level, [pos[0], pos[1] + dy as i32, pos[2]], wool);
            }
            set_block(host, level, [pos[0], pos[1] + wools.len() as i32, pos[2]], "minecraft:cake");
            give_item(host, player, "minecraft:firework_rocket", 16);
            play_sound(host, level, pos, "minecraft:entity.firework_rocket.launch", 1.0, 1.2);
        }
        "elytra_starter" => {
            give_named_glint_item(host, player, "minecraft:elytra", 1, "Wings of Chance", true);
            give_item(host, player, "minecraft:firework_rocket", 32);
            add_effect(host, player, "minecraft:slow_falling", 20 * 20, 0);
            play_sound(host, level, pos, "minecraft:item.armor.equip_elytra", 1.0, 1.0);
        }

        // ==================== LUCKY ====================
        "ore_cluster" => {
            for (off, ore) in [
                ([0, 0, 0], "minecraft:iron_ore"),
                ([1, 0, 0], "minecraft:coal_ore"),
                ([-1, 0, 0], "minecraft:redstone_ore"),
                ([0, 0, 1], "minecraft:lapis_ore"),
                ([0, 0, -1], "minecraft:copper_ore"),
                ([0, 1, 0], "minecraft:gold_ore"),
            ] {
                set_block(host, level, [pos[0] + off[0], pos[1] + off[1], pos[2] + off[2]], ore);
            }
            play_sound(host, level, pos, "minecraft:block.stone.place", 1.0, 1.1);
        }
        "ingot_bundle" => {
            give_item(host, player, "minecraft:iron_ingot", 16);
            give_item(host, player, "minecraft:gold_ingot", 10);
            give_item(host, player, "minecraft:copper_ingot", 24);
            give_item(host, player, "minecraft:emerald", 6);
            play_sound(host, level, pos, "minecraft:entity.item.pickup", 1.0, 1.2);
        }
        "archer_kit" => {
            give_named_glint_item(host, player, "minecraft:bow", 1, "Lucky Bow", true);
            give_item(host, player, "minecraft:arrow", 48);
            give_item(host, player, "minecraft:spectral_arrow", 12);
            give_item(host, player, "minecraft:leather_helmet", 1);
            play_sound(host, level, pos, "minecraft:entity.arrow.shoot", 1.0, 1.2);
        }
        "taming_kit" => {
            give_item(host, player, "minecraft:saddle", 1);
            give_item(host, player, "minecraft:lead", 2);
            give_item(host, player, "minecraft:bone", 16);
            give_item(host, player, "minecraft:wheat", 16);
            give_item(host, player, "minecraft:name_tag", 2);
            let _ = spawn_mobs(host, level, "minecraft:wolf", center_f, 1, cap, rng);
            play_sound(host, level, pos, "minecraft:entity.wolf.ambient", 1.0, 1.0);
        }
        "mini_farm" => {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let b = if dx == 0 && dz == 0 { "minecraft:water" } else { "minecraft:farmland" };
                    set_block(host, level, [pos[0] + dx, pos[1] - 1, pos[2] + dz], b);
                    if !(dx == 0 && dz == 0) {
                        let crop = match (dx + dz).rem_euclid(3) {
                            0 => "minecraft:wheat",
                            1 => "minecraft:carrots",
                            _ => "minecraft:potatoes",
                        };
                        set_block(host, level, [pos[0] + dx, pos[1], pos[2] + dz], crop);
                    }
                }
            }
            give_item(host, player, "minecraft:bone_meal", 16);
            play_sound(host, level, pos, "minecraft:item.hoe.till", 1.0, 1.0);
        }
        "enchanting_corner" => {
            set_block(host, level, pos, "minecraft:enchanting_table");
            set_block(host, level, [pos[0] + 2, pos[1], pos[2]], "minecraft:bookshelf");
            set_block(host, level, [pos[0] + 2, pos[1] + 1, pos[2]], "minecraft:bookshelf");
            set_block(host, level, [pos[0], pos[1], pos[2] + 2], "minecraft:bookshelf");
            give_item(host, player, "minecraft:lapis_lazuli", 24);
            give_item(host, player, "minecraft:book", 4);
            play_sound(host, level, pos, "minecraft:block.enchantment_table.use", 1.0, 1.0);
        }
        "ender_pearl_stash" => {
            give_item(host, player, "minecraft:ender_pearl", 12);
            give_item(host, player, "minecraft:obsidian", 10);
            give_item(host, player, "minecraft:chorus_fruit", 8);
            play_sound(host, level, pos, "minecraft:entity.enderman.teleport", 0.9, 1.1);
        }
        "potion_pack" => {
            add_effect(host, player, "minecraft:speed", 20 * 60, 1);
            add_effect(host, player, "minecraft:regeneration", 20 * 30, 1);
            add_effect(host, player, "minecraft:luck", 20 * 120, 1);
            give_item(host, player, "minecraft:golden_carrot", 12);
            play_sound(host, level, pos, "minecraft:entity.witch.drink", 1.0, 1.3);
        }
        "cake_party" => {
            for off in [[0, 0, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
                set_block(host, level, [pos[0] + off[0], pos[1] + off[1], pos[2] + off[2]], "minecraft:cake");
            }
            give_item(host, player, "minecraft:sweet_berries", 16);
            play_sound(host, level, pos, "minecraft:entity.player.levelup", 0.8, 1.6);
        }
        "flower_garden" => {
            let flowers = [
                "minecraft:poppy",
                "minecraft:dandelion",
                "minecraft:cornflower",
                "minecraft:allium",
                "minecraft:oxeye_daisy",
                "minecraft:pink_tulip",
            ];
            for dx in -2i32..=2 {
                for dz in -2i32..=2 {
                    if (dx + dz).rem_euclid(2) == 0 {
                        let f = flowers[rng.next_usize(flowers.len())];
                        set_block(host, level, [pos[0] + dx, pos[1], pos[2] + dz], f);
                    }
                }
            }
            let _ = spawn_mobs(host, level, "minecraft:bee", center_f, 2, cap, rng);
            play_sound(host, level, pos, "minecraft:block.grass.place", 1.0, 1.2);
        }
        "builder_bundle" => {
            give_item(host, player, "minecraft:stone_bricks", 64);
            give_item(host, player, "minecraft:oak_planks", 64);
            give_item(host, player, "minecraft:glass", 32);
            give_item(host, player, "minecraft:torch", 32);
            give_item(host, player, "minecraft:lantern", 4);
            play_sound(host, level, pos, "minecraft:block.wood.place", 1.0, 1.0);
        }

        // ==================== NEUTRAL / SILLY ====================
        "wait_for_it" => {
            tell_player(host, player, "§eWait for it...");
            schedule(pending, 40, DelayedAction::Message { player: player_uuid, text: "§eStill waiting...".into() });
            schedule(pending, 80, DelayedAction::Message { player: player_uuid, text: "§6Almost there...".into() });
            schedule(pending, 120, DelayedAction::Message { player: player_uuid, text: "§aHere you go! Enjoy your cookie!".into() });
            schedule(pending, 120, DelayedAction::GiveItem {
                player: player_uuid,
                item: "minecraft:cookie",
                count: 1,
                name: Some("Cookie of Patience"),
            });
        }
        "renamed_mystery_item" => {
            let picks = [
                ("minecraft:cod", "Slightly Suspicious Fish"),
                ("minecraft:stick", "Stick of Destiny (+0)"),
                ("minecraft:cookie", "Emotional Support Cookie"),
                ("minecraft:potato", "Ancient Relic Potato"),
            ];
            let (id, name) = picks[rng.next_usize(picks.len())];
            give_named_glint_item(host, player, id, 1, name, true);
            play_sound(host, level, pos, "minecraft:entity.villager.ambient", 1.0, 1.3);
        }
        "sheep_rave" => {
            let count = 5u32.min(cap);
            let sheep = spawn_mobs(host, level, "minecraft:sheep", center_f, count, cap, rng);
            for s in sheep {
                let _ = s.set_custom_name(host, Some(Text::literal("jeb_")));
                let _ = s.set_custom_name_visible(host, false);
            }
            play_sound(host, level, pos, "minecraft:block.note_block.pling", 1.0, 1.5);
        }
        "animal_rain" => {
            let high = [center_f[0], center_f[1] + 7.0, center_f[2]];
            let count = (4u32).min(cap);
            let _ = spawn_mobs(host, level, "minecraft:chicken", high, count, cap, rng);
            let _ = spawn_mobs(host, level, "minecraft:pig", high, (count / 2).max(1), cap, rng);
            play_sound(host, level, pos, "minecraft:entity.chicken.ambient", 1.0, 1.2);
        }
        "obsidian_box" => {
            for dx in -1i32..=1 {
                for dy in -1i32..=2 {
                    for dz in -1i32..=1 {
                        let on_shell = dx.abs() == 1 || dz.abs() == 1 || dy == -1 || dy == 2;
                        if on_shell {
                            set_block(host, level, [p_block[0] + dx, p_block[1] + dy, p_block[2] + dz], "minecraft:obsidian");
                        }
                    }
                }
            }
            give_named_glint_item(host, player, "minecraft:diamond_pickaxe", 1, "Escape Pickaxe", false);
            tell_player(host, player, "§dTrapped! Good thing you got a pickaxe.");
            play_sound(host, level, p_block, "minecraft:block.anvil.place", 0.9, 0.8);
        }
        "anvil_prank" => {
            tell_player(host, player, "§cLook up!");
            schedule(pending, 20, DelayedAction::PlaceBlock {
                dimension: dimension.to_owned(),
                pos: [p_block[0], p_block[1] + 7, p_block[2]],
                block: "minecraft:anvil",
            });
            play_sound(host, level, p_block, "minecraft:block.note_block.bass", 1.0, 0.6);
        }
        "confetti_party" => {
            let wools = ["minecraft:red_wool", "minecraft:yellow_wool", "minecraft:lime_wool", "minecraft:cyan_wool", "minecraft:pink_wool"];
            for dx in -2..=2 {
                for dz in -2..=2 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    if rng.next_range_i32(0, 2) == 0 {
                        set_block(host, level, [pos[0] + dx, pos[1], pos[2] + dz], wools[rng.next_usize(wools.len())]);
                    }
                }
            }
            give_item(host, player, "minecraft:firework_rocket", 8);
            play_sound(host, level, pos, "minecraft:entity.firework_rocket.blast", 1.0, 1.3);
        }
        "random_potion" => {
            let effects = [
                ("minecraft:speed", 20 * 25, 1, "Zoomies!"),
                ("minecraft:jump_boost", 20 * 25, 2, "Boing!"),
                ("minecraft:nausea", 20 * 10, 0, "Feeling dizzy..."),
                ("minecraft:glowing", 20 * 30, 0, "Shiny!"),
                ("minecraft:night_vision", 20 * 45, 0, "Cat Eyes!"),
                ("minecraft:levitation", 20 * 4, 0, "Up, up, and away!"),
            ];
            let (id, dur, amp, msg) = effects[rng.next_usize(effects.len())];
            add_effect(host, player, id, dur, amp);
            tell_player(host, player, &format!("§e{msg}"));
            play_sound(host, level, pos, "minecraft:entity.generic.drink", 1.0, 1.1);
        }
        "cobweb_room" => {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    set_block(host, level, [pos[0] + dx, pos[1], pos[2] + dz], "minecraft:cobweb");
                }
            }
            give_item(host, player, "minecraft:shears", 1);
            play_sound(host, level, pos, "minecraft:entity.spider.ambient", 0.8, 1.2);
        }
        "sign_message" => {
            let wisdom = [
                "Never dig straight down... unless it's a Chance Cube.",
                "Fortune favors the bold (and people with Tier 3 Pendants).",
                "The cake is NOT a lie this time. Probably.",
                "Have you tried using a Scanner first?",
            ];
            let line = wisdom[rng.next_usize(wisdom.len())];
            set_block(host, level, pos, "minecraft:oak_sign");
            tell_player(host, player, &format!("§e\"{line}\""));
            play_sound(host, level, pos, "minecraft:block.wood.place", 1.0, 1.0);
        }
        "slime_bounce" => {
            add_effect(host, player, "minecraft:jump_boost", 20 * 20, 3);
            let _ = spawn_mobs(host, level, "minecraft:slime", center_f, 3u32.min(cap), cap, rng);
            play_sound(host, level, pos, "minecraft:block.slime_block.bounce", 1.0, 1.2);
        }

        // ==================== UNLUCKY ====================
        "zombie_ambush" => {
            let _ = spawn_mobs(host, level, "minecraft:zombie", center_f, 4u32.min(cap), cap, rng);
            play_sound(host, level, pos, "minecraft:entity.zombie.ambient", 1.0, 0.9);
        }
        "skeleton_ambush" => {
            let _ = spawn_mobs(host, level, "minecraft:skeleton", center_f, 3u32.min(cap), cap, rng);
            play_sound(host, level, pos, "minecraft:entity.skeleton.ambient", 1.0, 0.9);
        }
        "spider_ambush" => {
            let _ = spawn_mobs(host, level, "minecraft:spider", center_f, 3u32.min(cap), cap, rng);
            let _ = spawn_mobs(host, level, "minecraft:cave_spider", center_f, 1u32.min(cap), cap, rng);
            play_sound(host, level, pos, "minecraft:entity.spider.ambient", 1.0, 0.8);
        }
        "creeper_surprise" => {
            let _ = spawn_mobs(host, level, "minecraft:creeper", center_f, 2u32.min(cap), cap, rng);
            play_sound(host, level, pos, "minecraft:entity.creeper.primed", 1.0, 1.0);
        }
        "lava_pit_trap" => {
            if cfg.enable_griefing {
                tell_player(host, player, "§6Watch your step!");
                schedule(pending, 20, DelayedAction::LavaTrap {
                    dimension: dimension.to_owned(),
                    center: [p_block[0], p_block[1] - 1, p_block[2]],
                });
            } else {
                tell_player(host, player, "§7(Lava trap disabled by server config; enjoy magma blocks!)");
                set_block(host, level, [p_block[0], p_block[1] - 1, p_block[2]], "minecraft:magma_block");
            }
            play_sound(host, level, p_block, "minecraft:block.lava.ambient", 1.0, 1.0);
        }
        "water_flood" => {
            if cfg.enable_griefing {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        set_block(host, level, [pos[0] + dx, pos[1], pos[2] + dz], "minecraft:water");
                    }
                }
            } else {
                give_item(host, player, "minecraft:water_bucket", 1);
            }
            play_sound(host, level, pos, "minecraft:item.bucket.empty", 1.0, 0.9);
        }
        "lightning_strike" => {
            if cfg.enable_griefing {
                let _ = spawn_entity(host, level, "minecraft:lightning_bolt", center_f);
            } else {
                play_sound(host, level, pos, "minecraft:entity.lightning_bolt.thunder", 1.0, 1.0);
            }
        }
        "silverfish_swarm" => {
            let _ = spawn_mobs(host, level, "minecraft:silverfish", center_f, 6u32.min(cap), cap, rng);
            play_sound(host, level, pos, "minecraft:entity.silverfish.ambient", 1.0, 1.0);
        }
        "falling_gravel_trap" => {
            if cfg.enable_griefing {
                for dy in 4..=8 {
                    let b = if dy % 2 == 0 { "minecraft:gravel" } else { "minecraft:sand" };
                    set_block(host, level, [p_block[0], p_block[1] + dy, p_block[2]], b);
                }
            }
            play_sound(host, level, p_block, "minecraft:block.gravel.fall", 1.0, 0.8);
        }
        "debuff_splash" => {
            add_effect(host, player, "minecraft:poison", 20 * 8, 0);
            add_effect(host, player, "minecraft:slowness", 20 * 12, 1);
            add_effect(host, player, "minecraft:blindness", 20 * 6, 0);
            play_sound(host, level, pos, "minecraft:entity.splash_potion.break", 1.0, 0.8);
        }
        "iron_bar_cage" => {
            for dx in -1i32..=1 {
                for dy in 0i32..=2 {
                    for dz in -1i32..=1 {
                        if dx.abs() == 1 || dz.abs() == 1 || dy == 2 {
                            set_block(host, level, [pos[0] + dx, pos[1] + dy, pos[2] + dz], "minecraft:iron_bars");
                        }
                    }
                }
            }
            let _ = spawn_mobs(host, level, "minecraft:skeleton", center_f, 1, cap, rng);
            play_sound(host, level, pos, "minecraft:block.iron_door.close", 1.0, 0.8);
        }

        // ==================== CHAOS / VERY UNLUCKY ====================
        "dreaded_countdown" => {
            for step in 0..5u32 {
                let num = 5 - step;
                let color = match num {
                    5 | 4 => "§e",
                    3 | 2 => "§6",
                    _ => "§c§l",
                };
                schedule(pending, step * 20, DelayedAction::Title {
                    player: player_uuid,
                    title: format!("{color}{num}"),
                    subtitle: "§7Brace yourself...".into(),
                });
            }
            schedule(pending, 100, DelayedAction::Title {
                player: player_uuid,
                title: "§c§lBOOM!".into(),
                subtitle: "§7You survived... right?".into(),
            });
            schedule(pending, 100, DelayedAction::BlastEffect {
                dimension: dimension.to_owned(),
                pos,
                radius: 2,
                enable_griefing: cfg.enable_griefing,
            });
        }
        "mini_tnt_rain" => {
            if cfg.enable_griefing {
                let count = 6u32.min(cap);
                for _ in 0..count {
                    let ox = rng.next_range_i32(-3, 3) as f64;
                    let oz = rng.next_range_i32(-3, 3) as f64;
                    let _ = spawn_entity(
                        host,
                        level,
                        "minecraft:tnt",
                        [center_f[0] + ox, center_f[1] + 5.0, center_f[2] + oz],
                    );
                }
            } else {
                tell_player(host, player, "§7(TNT Rain disabled by server config.)");
            }
            play_sound(host, level, pos, "minecraft:entity.tnt.primed", 1.0, 0.9);
        }
        "skeleton_sniper_squad" => {
            let mobs = spawn_mobs(host, level, "minecraft:skeleton", center_f, 4u32.min(cap), cap, rng);
            for mob in mobs {
                let living = LivingRef::new(mob);
                if let Some(helm) = make_stack(host, "minecraft:iron_helmet", 1) {
                    let _ = living.set_equipment(host, EquipmentSlot::Head, Some(helm));
                }
            }
            play_sound(host, level, pos, "minecraft:entity.skeleton.hurt", 1.0, 0.7);
        }
        "charged_creeper_trio" => {
            let mobs = spawn_mobs(host, level, "minecraft:creeper", center_f, 3u32.min(cap), cap, rng);
            if cfg.enable_griefing {
                for mob in mobs {
                    if let Some(ep) = mob.position(host) {
                        let _ = spawn_entity(host, level, "minecraft:lightning_bolt", ep);
                    }
                }
            }
            play_sound(host, level, pos, "minecraft:entity.creeper.primed", 1.0, 0.7);
        }
        "nether_invasion" => {
            if cfg.enable_griefing {
                for dx in -2..=2 {
                    for dz in -2..=2 {
                        set_block(host, level, [pos[0] + dx, pos[1] - 1, pos[2] + dz], "minecraft:netherrack");
                    }
                }
                set_block(host, level, [pos[0] + 1, pos[1], pos[2]], "minecraft:fire");
            }
            let _ = spawn_mobs(host, level, "minecraft:blaze", center_f, 2u32.min(cap), cap, rng);
            let _ = spawn_mobs(host, level, "minecraft:wither_skeleton", center_f, 2u32.min(cap), cap, rng);
            play_sound(host, level, pos, "minecraft:entity.blaze.ambient", 1.0, 0.8);
        }
        "bedrock_dome" => {
            let shell = if cfg.enable_griefing { "minecraft:obsidian" } else { "minecraft:glass" };
            for dx in -2i32..=2 {
                for dy in 0i32..=3 {
                    for dz in -2i32..=2 {
                        let edge = dx.abs() == 2 || dz.abs() == 2 || dy == 3;
                        if edge {
                            let block = if dy == 1 && (dx == 0 || dz == 0) { "minecraft:tinted_glass" } else { shell };
                            set_block(host, level, [p_block[0] + dx, p_block[1] + dy, p_block[2] + dz], block);
                        }
                    }
                }
            }
            tell_player(host, player, "§cSealed in the dome!");
            play_sound(host, level, p_block, "minecraft:block.end_portal.spawn", 0.8, 0.9);
        }
        "huge_crater" => {
            if cfg.enable_griefing {
                schedule(pending, 10, DelayedAction::BlastEffect {
                    dimension: dimension.to_owned(),
                    pos,
                    radius: 3,
                    enable_griefing: true,
                });
            } else {
                tell_player(host, player, "§7(Crater disabled by server config.)");
            }
            play_sound(host, level, pos, "minecraft:entity.generic.explode", 1.0, 0.7);
        }
        "meteor_strike" => {
            if cfg.enable_griefing {
                for dx in -2i32..=2 {
                    for dz in -2i32..=2 {
                        if dx * dx + dz * dz <= 5 {
                            let b = if dx == 0 && dz == 0 {
                                "minecraft:ancient_debris"
                            } else if (dx + dz).rem_euclid(2) == 0 {
                                "minecraft:magma_block"
                            } else {
                                "minecraft:netherrack"
                            };
                            set_block(host, level, [pos[0] + dx, pos[1] - 1, pos[2] + dz], b);
                        }
                    }
                }
                set_block(host, level, pos, "minecraft:gold_block");
            } else {
                give_item(host, player, "minecraft:gold_ore", 4);
            }
            play_sound(host, level, pos, "minecraft:entity.generic.explode", 1.0, 0.6);
        }
        "slime_stampede" => {
            let _ = spawn_mobs(host, level, "minecraft:slime", center_f, 4u32.min(cap), cap, rng);
            let _ = spawn_mobs(host, level, "minecraft:magma_cube", center_f, 3u32.min(cap), cap, rng);
            play_sound(host, level, pos, "minecraft:entity.slime.squish", 1.0, 0.7);
        }
        "boss_mini_fight" => {
            let mobs = spawn_mobs(host, level, "minecraft:wither_skeleton", center_f, 1, cap, rng);
            if let Some(boss) = mobs.first().copied() {
                let _ = boss.set_custom_name(host, Some(Text::literal("§c§lChance Cube Champion")));
                let _ = boss.set_custom_name_visible(host, true);
                let living = LivingRef::new(boss);
                if let Some(sword) = make_stack(host, "minecraft:diamond_sword", 1) {
                    let _ = living.set_equipment(host, EquipmentSlot::MainHand, Some(sword));
                }
                if let Some(chest) = make_stack(host, "minecraft:diamond_chestplate", 1) {
                    let _ = living.set_equipment(host, EquipmentSlot::Chest, Some(chest));
                }
                if let Some(helm) = make_stack(host, "minecraft:golden_helmet", 1) {
                    let _ = living.set_equipment(host, EquipmentSlot::Head, Some(helm));
                }
            }
            give_item(host, player, "minecraft:golden_apple", 2);
            give_item(host, player, "minecraft:diamond", 4);
            let _ = player.title(host, Text::literal("§c§lBOSS FIGHT!"));
            let _ = player.subtitle(host, Text::literal("§7Bonus loot granted!"));
            play_sound(host, level, pos, "minecraft:entity.wither.spawn", 0.9, 1.0);
        }
        "tnt_drop_prank" => {
            if cfg.enable_griefing {
                let _ = spawn_entity(host, level, "minecraft:tnt", [center_f[0], center_f[1] + 2.0, center_f[2]]);
            }
            play_sound(host, level, pos, "minecraft:entity.tnt.primed", 1.0, 1.2);
        }
        _ => {
            give_item(host, player, "minecraft:cookie", 4);
        }
    }
}

/// Process one delayed action during `Hooks::server_tick`.
pub fn run_delayed_action(host: &mut dyn ServerHost, action: DelayedAction) {
    match action {
        DelayedAction::Message { player, text } => {
            if let Some(p) = host.player(player) {
                let _ = p.tell(host, Text::literal(text));
            }
        }
        DelayedAction::Title { player, title, subtitle } => {
            if let Some(p) = host.player(player) {
                let _ = p.title_times(host, 2, 18, 4);
                let _ = p.title(host, Text::literal(title));
                let _ = p.subtitle(host, Text::literal(subtitle));
            }
        }
        DelayedAction::GiveItem { player, item, count, name } => {
            if let Some(p) = host.player(player) {
                if let Some(n) = name {
                    give_named_glint_item(host, p, item, count, n, true);
                } else {
                    give_item(host, p, item, count);
                }
            }
        }
        DelayedAction::PlaceBlock { dimension, pos, block } => {
            if let Some(level) = host.level(&dimension) {
                set_block(host, level, pos, block);
            }
        }
        DelayedAction::SpawnMob { dimension, pos, entity, count } => {
            if let Some(level) = host.level(&dimension) {
                let mut rng = Rng::new(pos[0] as u64 ^ (pos[2] as u64).rotate_left(17));
                let _ = spawn_mobs(host, level, entity, pos, count, 16, &mut rng);
            }
        }
        DelayedAction::LavaTrap { dimension, center } => {
            if let Some(level) = host.level(&dimension) {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        set_block(host, level, [center[0] + dx, center[1], center[2] + dz], "minecraft:lava");
                    }
                }
            }
        }
        DelayedAction::BlastEffect { dimension, pos, radius, enable_griefing } => {
            if let Some(level) = host.level(&dimension) {
                play_sound(host, level, pos, "minecraft:entity.generic.explode", 1.2, 0.8);
                if enable_griefing {
                    let r = radius.clamp(1, 3);
                    for dx in -r..=r {
                        for dy in -r..=r {
                            for dz in -r..=r {
                                if dx * dx + dy * dy + dz * dz <= r * r {
                                    set_block(host, level, [pos[0] + dx, pos[1] + dy, pos[2] + dz], "minecraft:air");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_small_seeds_well_distributed() {
        let mut high = 0usize;
        let mut low = 0usize;
        for seed in 0..1000u64 {
            let v = Rng::new(seed).next_u64();
            if v >= (1u64 << 63) {
                high += 1;
            } else {
                low += 1;
            }
        }
        assert!(
            high > 400 && low > 400,
            "expected balanced first rolls across seeds 0..1000, got low={low}, high={high}"
        );
    }
}
