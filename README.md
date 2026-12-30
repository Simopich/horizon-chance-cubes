# Chance Cubes (Horizon Mod)

An original, standalone, MIT-licensed **Chance Cubes** mod built with pure `horizon-mod-api` (Rust/WebAssembly) for **Horizon**.

Break a Chance Cube to roll a random outcome weighted by its hidden chance value (`-100` chaos to `+100` very lucky) — featuring **55 distinct rewards** across 5 tiers!

## Blocks
- **Chance Cube** (`chance_cubes:chance_cube`) — Rolls a hidden `-100..+100` chance value on placement. Break it to trigger a weighted reward!
- **Compact Giant Chance Cube** (`chance_cubes:compact_giant_cube`) — Crafted from 8 Chance Cubes around a Diamond. Triggers a massive 3-reward burst!
- **Chance Icosahedron** (`chance_cubes:chance_icosahedron`) — High-variance floating crystal swinging strictly between Chaos (`-100..-60`) and Very Lucky (`+60..+100`).
- **Cube Dispenser** (`chance_cubes:cube_dispenser`) — Right-click to dispense and trigger a random Chance Cube outcome on the spot.

## Items
- **Chance Pendant (Tier 1 / 2 / 3)** (`chance_cubes:chance_pendant_tier1..3`) — Shifts broken Chance Cube rolls upward by **+10 / +25 / +50** (consumes 1 durability when held in mainhand/offhand).
- **Silk Pendant** (`chance_cubes:silk_pendant`) — Harvests a placed Chance Cube as an item without triggering its reward.
- **Chance Cube Scanner** (`chance_cubes:scanner`) — Right-click a placed Chance Cube to inspect its exact chance value (`-100..+100`) and estimated tier.

## Reward Pool (55 Distinct Outcomes)
| Tier | Chance Range | Count | Highlights |
| --- | --- | --- | --- |
| Very Lucky | `+60..+100` | 11 | Diamond Block Shower, Netherite Treasure, Enchanted Diamond Kit, Beacon Star, Totem Cache, Elytra Starter, XP Rain, Rainbow Wool Tower |
| Lucky | `+15..+59` | 11 | Ore Cluster, Ingot Bundle, Archer Kit, Taming Kit, Mini Farm, Enchanting Corner, Ender Pearl Stash, Cake Party |
| Neutral / Silly | `-14..+14` | 11 | Wait For It..., Mystery Renamed Item, Sheep Rave, Rain of Chickens & Pigs, Obsidian Box (with pickaxe!), Anvil Prank, Confetti Party |
| Unlucky | `-59..-15` | 11 | Zombie/Skeleton/Spider Ambush, Creeper Surprise, Lava Pit Trap, Water Flood, Lightning Strike, Silverfish Swarm, Iron Bar Cage |
| Chaos / Very Unlucky | `-100..-60` | 11 | Dreaded Countdown (`5..4..3..2..1`), Mini TNT Rain, Skeleton Sniper Squad, Charged Creeper Trio, Nether Invasion, Glass/Obsidian Dome, Controlled Crater, Meteor Strike, Champion Boss Fight |

## Commands
- `/chancecubes info` (alias `/cc`) — Shows mod version, reward count, and active server config.
- `/chancecubes list` — Lists reward counts and chance ranges for all 5 categories.
- `/chancecubes roll <chance>` — Triggers a reward roll at a specific chance value (`-100..100`, op level 2).

## Configuration
Auto-created at `config/chance_cubes-server.toml`:
```toml
enable_griefing = true
enable_giant_cubes = true
max_entity_spawn = 16
min_chance = -100
max_chance = 100
```

## License
MIT — original clean-room implementation with hand-crafted 16x16 pixel-art textures.
