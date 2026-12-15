//! Shared, headless core for Melon b1.7.3.
//!
//! This crate must not depend on windowing, rendering, or audio.
//! It will host shared simulation/data types as the project grows.

/// Project identity constants.
pub const PROJECT_NAME: &str = "Melon b1.7.3";
pub const TARGET_VERSION: &str = "Minecraft Java Edition Beta 1.7.3";

/// Placeholder tick rate used by Beta-era Minecraft logic (20 ticks/second).
pub const TICKS_PER_SECOND: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionInfo {
    pub name: &'static str,
    pub target: &'static str,
}

pub fn version_info() -> VersionInfo {
    VersionInfo {
        name: PROJECT_NAME,
        target: TARGET_VERSION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_info_matches_target() {
        let info = version_info();
        assert_eq!(info.name, "Melon b1.7.3");
        assert_eq!(info.target, "Minecraft Java Edition Beta 1.7.3");
    }

    #[test]
    fn tick_rate_is_20() {
        assert_eq!(TICKS_PER_SECOND, 20);
    }
}
