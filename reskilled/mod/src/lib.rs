//! Temporary crate root while the modules move onto the `Game` adapter; the hooks come back in the next step.
#![allow(dead_code)]
mod client;
pub mod game;
pub mod integration;
pub use integration::{has_perk, may_equip, may_use_ability, may_wear, skill_level};
mod on;
mod server;
#[cfg(test)]
mod test_host;
mod text;

pub(crate) const MOD_ID: &str = "reskilled";
pub(crate) const DEFS_CHANNEL: &str = "reskilled:defs";
pub(crate) const MSG_CHANNEL: &str = "reskilled:msg";
pub(crate) const ACT_CHANNEL: &str = "reskilled:act";
pub(crate) const MAX_MESSAGE_BYTES: usize = 30_000;
pub(crate) struct Mod;
