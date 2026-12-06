use serde::{Deserialize, Serialize};

/// The only state the first-run gate owns. Every other gate answer is written
/// straight into the setting it belongs to.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(default)]
pub struct SetupSettings {
    pub prompted_gate: bool,
}

impl SetupSettings {
    pub fn prompt_gate_setup(&mut self) {
        self.prompted_gate = true;
    }
}
