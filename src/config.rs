//! Server configuration for Chance Cubes (`config/chance_cubes-server.toml`).

use mod_api::{ConfigPath, ServerHost};

pub const CONFIG_FILE_NAME: &str = "chance_cubes-server.toml";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChanceCubesConfig {
    /// Whether destructive rewards (explosions, craters, lava, fire) are allowed.
    pub enable_griefing: bool,
    /// Whether Compact Giant Cubes trigger giant reward events.
    pub enable_giant_cubes: bool,
    /// Hard safety cap on entities spawned by a single reward.
    pub max_entity_spawn: u32,
    /// Minimum rolled chance value for newly placed Chance Cubes (`-100..=100`).
    pub min_chance: i32,
    /// Maximum rolled chance value for newly placed Chance Cubes (`-100..=100`).
    pub max_chance: i32,
}

impl Default for ChanceCubesConfig {
    fn default() -> Self {
        Self {
            enable_griefing: true,
            enable_giant_cubes: true,
            max_entity_spawn: 16,
            min_chance: -100,
            max_chance: 100,
        }
    }
}

impl ChanceCubesConfig {
    /// Normalize bounds so invalid config values cannot break rolling or crash the server.
    pub fn sanitize(mut self) -> Self {
        self.min_chance = self.min_chance.clamp(-100, 100);
        self.max_chance = self.max_chance.clamp(-100, 100);
        if self.min_chance > self.max_chance {
            core::mem::swap(&mut self.min_chance, &mut self.max_chance);
        }
        self.max_entity_spawn = self.max_entity_spawn.clamp(1, 32);
        self
    }

    pub fn to_toml(&self) -> String {
        format!(
            "# Chance Cubes server configuration\n\
enable_griefing = {}\n\
enable_giant_cubes = {}\n\
max_entity_spawn = {}\n\
min_chance = {}\n\
max_chance = {}\n",
            self.enable_griefing,
            self.enable_giant_cubes,
            self.max_entity_spawn,
            self.min_chance,
            self.max_chance
        )
    }

    pub fn parse_toml(input: &str) -> Self {
        let mut cfg = Self::default();
        for raw in input.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "enable_griefing" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.enable_griefing = b;
                    }
                }
                "enable_giant_cubes" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.enable_giant_cubes = b;
                    }
                }
                "max_entity_spawn" => {
                    if let Ok(n) = val.parse::<u32>() {
                        cfg.max_entity_spawn = n;
                    }
                }
                "min_chance" => {
                    if let Ok(n) = val.parse::<i32>() {
                        cfg.min_chance = n;
                    }
                }
                "max_chance" => {
                    if let Ok(n) = val.parse::<i32>() {
                        cfg.max_chance = n;
                    }
                }
                _ => {}
            }
        }
        cfg.sanitize()
    }

    pub fn load_or_create(host: &dyn ServerHost) -> Self {
        if let Ok(path) = ConfigPath::new(CONFIG_FILE_NAME)
            && let Ok(bytes) = host.config_files().read(&path)
        {
            let text = String::from_utf8_lossy(&bytes);
            return Self::parse_toml(&text);
        }
        // Fallback for modpack `.hpack` overrides stored in `horizon-mods/.horizon-mod-data/chance_cubes/server.toml`.
        if let Ok(path) = ConfigPath::new("server.toml")
            && let Ok(bytes) = host.data_files().read(&path)
        {
            let text = String::from_utf8_lossy(&bytes);
            return Self::parse_toml(&text);
        }
        let cfg = Self::default();
        if let Ok(path) = ConfigPath::new(CONFIG_FILE_NAME) {
            let _ = host.config_files().write(&path, cfg.to_toml().as_bytes());
        }
        cfg
    }
}
