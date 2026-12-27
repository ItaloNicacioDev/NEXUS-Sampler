//! VST3/CLAP plugin for NEXUS Sampler.
//!
//! NIH-plug based plugin with egui interface.

#![warn(missing_docs)]

use nexus_core::Sample;

/// VST3 plugin placeholder.
pub struct NexusPlugin;

impl NexusPlugin {
    pub fn new() -> Self {
        Self
    }
}

impl Default for NexusPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_creates() {
        let _plugin = NexusPlugin::new();
    }
}
