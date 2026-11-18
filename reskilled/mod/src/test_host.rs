//! A `Game` double for the server hooks' tests, a log capture, and a lock that runs those tests one at a time
//! (the mod's server state is process-wide, as Horizon's trait mods are).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::game::TextExt;
use crate::game::{
    AttachmentResult, Compound, EntityRef, EquipmentSlot, Game, Holder, HudBatch, ItemStack,
    LegacyRandom, LevelRef, NativeBlockReadError, NativeClientState, NativeInventoryError,
    NativeInventoryKind, Text,
};
use crate::server::enforce::inventory_index;
use mod_api::{AttachmentForm, AttachmentStore, AttachmentValue, Attachments};

/// Records what the server sends and answers the tag helpers from its tables.
#[derive(Default)]
pub struct TestHost {
    /// Shift and Control held, as the client's keyboard says.
    pub shift: bool,
    pub control: bool,
    pub attachments: HashMap<Holder, Attachments>,
    pub sent: Vec<(u128, String, Vec<u8>)>,
    /// (item, tag) pairs, tags without `#`.
    pub item_tags: Vec<(String, String)>,
    /// (block, tag) pairs, tags without `#`.
    pub block_tags: Vec<(String, String)>,
    /// XP levels given (or, negative, taken) per player through `give_levels`.
    pub levels_given: HashMap<u128, i32>,
    /// Experience points given per player through `give_experience` (which fails with `give_levels_fails`).
    pub experience_given: HashMap<u128, u32>,
    pub action_bars: Vec<(u128, Text)>,
    pub told: Vec<(u128, Text)>,
    /// Lines answered on the console.
    pub feedback: Vec<Text>,
    /// The item ids the server knows.
    pub items: Vec<String>,
    /// The test player's inventory, as `NativeInventoryKind::Player` numbers it: 0..36 (0..9 the hotbar, 0 held),
    /// 36 feet, 37 legs, 38 chest, 39 head, 40 off hand. Shorter means the rest is empty.
    pub slots: Vec<Option<ItemStack>>,
    /// The stack on the test player's cursor.
    pub cursor: Option<ItemStack>,
    /// The test player's selected hotbar slot.
    pub selected: usize,
    /// This host is a server's game, not the window's.
    pub server: bool,
    /// Whether summoning an item entity fails.
    pub summon_fails: bool,
    /// Item entities summoned: dimension, kind, position, NBT.
    pub summoned: Vec<(String, String, [f64; 3], Compound)>,
    /// Stacks put into item entities, by entity id.
    pub item_entities: Vec<(u32, ItemStack)>,
    /// Whether putting a stack into an item entity fails.
    pub set_item_entity_fails: bool,
    /// Entities removed: dimension, id.
    pub removed_entities: Vec<(String, u32)>,
    /// Commands run as the console.
    pub commands: Vec<String>,
    /// `give_levels` refuses, as it does for a single-player world's owner outside their own hooks.
    pub give_levels_fails: bool,
    /// Every command fails, as inside a player's own hook.
    pub commands_fail: bool,
    /// Commands starting with one of these fail, as when their target is out of reach.
    pub refused_commands: Vec<String>,
    /// Entity id to uuid, for `entity_uuid`.
    pub entity_uuids: HashMap<u32, u128>,
    /// The level's random source, when the test seeds one.
    pub random: Option<LegacyRandom>,
    /// Messages the client sent to the server: channel and data.
    pub sent_to_server: Vec<(String, Vec<u8>)>,
    /// Sounds the client played: event, position, volume, pitch.
    pub sounds: Vec<(String, [f64; 3], f32, f32)>,
    /// Where the client's eyes are.
    pub eye: Option<[f64; 3]>,
    /// The client's own 36 inventory slots.
    pub inventory: Vec<Option<ItemStack>>,
    /// Mod screens the client opened.
    pub screens_opened: Vec<String>,
    /// Mod screens the client closed.
    pub screens_closed: Vec<String>,
    /// The config folder, when the test makes one.
    pub config: Option<std::path::PathBuf>,
    /// The mod whose own screen is open.
    pub open_screen: Option<String>,
    /// Whether the player is playing, with no screen over the world.
    pub playing: bool,
    /// The stacks of the menu the server opened for the window, by slot.
    pub menu: Option<Vec<Option<ItemStack>>>,
    /// Keys the player bound for mods, by key name.
    pub mod_keys: HashMap<String, String>,
    /// Text drawn: the string, where, and its colour.
    pub drawn: RefCell<Vec<(String, [f32; 2], u32)>>,
    /// Rectangles filled, and their colour.
    pub filled: RefCell<Vec<([f32; 4], u32)>>,
    /// Item icons drawn, and where.
    pub icons: RefCell<Vec<(String, [f32; 2])>>,
    /// Everything drawn, in order: what the preview renders and what order-sensitive tests read.
    pub painted: RefCell<Vec<Paint>>,
    /// The window's size in GUI pixels, for `client_state`.
    pub gui_size: [f32; 2],
    /// Whether a screen other than the world is up, for `client_state`.
    pub screen_up: bool,
    /// Each player's operator level; 0 when not listed.
    pub permissions: HashMap<u128, u8>,
    /// The blocks of the overworld the server sees, by position, each with its properties.
    pub blocks: HashMap<[i32; 3], (String, Properties)>,
    /// Potion effects given, by player.
    pub effects_given: Vec<(u128, crate::game::NativeEffect)>,
    /// The effects the player has now, as `effects` reads them.
    pub active_effects: Vec<crate::game::NativeEffect>,
    /// Health set through `set_player_status`, by player.
    pub health_set: Vec<(u128, f32)>,
    /// Items `item_from_snbt` does not know.
    pub unknown_items: Vec<String>,
    /// Blocks set through `set_block`: dimension, position, state.
    pub blocks_set: Vec<(String, [i32; 3], crate::game::BlockStateId)>,
    /// Each block's default state, as `default_state` gives it.
    pub default_states: HashMap<String, u32>,
}

/// A block's properties, as pairs of name and value.
pub type Properties = Vec<(String, String)>;

/// One drawing call, as the test host saw it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Paint {
    Fill {
        rect: [f32; 4],
        argb: u32,
    },
    Text {
        text: String,
        at: [f32; 2],
        rgb: u32,
        shadow: bool,
    },
    Item {
        item: String,
        at: [f32; 2],
        size: f32,
    },
    Quad {
        points: [[f32; 2]; 4],
        argb: u32,
    },
    /// One of the game's GUI sprites stretched over `rect` (a button, a tab).
    Sprite {
        name: String,
        rect: [f32; 4],
    },
    /// Part `src` (in the texture's own pixels) of one of the game's GUI textures, stretched into `dst`.
    Part {
        name: String,
        src: [f32; 4],
        dst: [f32; 4],
    },
    /// The game's menu background over `rect`.
    Background {
        rect: [f32; 4],
    },
    Tooltip {
        lines: Vec<String>,
        /// Each line's parts with their colours, for the preview.
        spans: Vec<Vec<(String, Option<u32>)>>,
        at: [f32; 2],
    },
}

/// A line's parts with their colours.
pub fn spans_of(line: &Text) -> Vec<(String, Option<u32>)> {
    line.spans()
}

/// Vanilla's default font advances for the printable ASCII characters from the space on, in GUI pixels, so text
/// lays out in tests as it does in the game.
const ADVANCES: [u8; 95] = [
    4, 2, 4, 6, 6, 6, 6, 2, 4, 4, 4, 6, 2, 6, 2, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 2, 2, 5, 6, 5, 6,
    7, 6, 6, 6, 6, 6, 6, 6, 6, 4, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 4, 6, 4, 6, 6,
    3, 6, 6, 6, 6, 6, 5, 6, 6, 2, 6, 5, 3, 6, 6, 6, 6, 6, 6, 6, 4, 6, 6, 6, 6, 6, 6, 4, 2, 4, 7,
];

/// Where the test player stands.
pub const PLAYER_POSITION: [f64; 3] = [1.5, 64.0, -2.5];
/// The one level the test host has.
pub const OVERWORLD: &str = "minecraft:overworld";
/// The id a summoned item entity gets.
pub const SUMMONED_ID: u32 = 900;

impl Game for TestHost {
    fn attachment_holds(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<bool> {
        self.attachments
            .entry(holder)
            .or_default()
            .holds(holder, namespace, name)
    }
    fn attachment_decoded(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<AttachmentValue>> {
        self.attachments
            .entry(holder)
            .or_default()
            .decoded(holder, namespace, name)
    }
    fn attachment_saved(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<Compound>> {
        self.attachments
            .entry(holder)
            .or_default()
            .saved(holder, namespace, name)
    }
    fn attachment_store(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        value: AttachmentValue,
        form: AttachmentForm,
    ) -> AttachmentResult<()> {
        self.attachments
            .entry(holder)
            .or_default()
            .store(holder, namespace, name, value, form)
    }
    fn attachment_discard(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        sync: bool,
    ) -> AttachmentResult<()> {
        self.attachments
            .entry(holder)
            .or_default()
            .discard(holder, namespace, name, sync)
    }
    fn attachment_queue_sync(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<()> {
        self.attachments
            .entry(holder)
            .or_default()
            .queue_sync(holder, namespace, name)
    }

    fn net_send_to_player(
        &mut self,
        player: u128,
        channel: &str,
        data: &[u8],
    ) -> Result<(), String> {
        self.sent.push((player, channel.to_string(), data.to_vec()));
        Ok(())
    }

    fn server_item_in_tag(
        &self,
        stack: &ItemStack,
        tag: &str,
    ) -> Result<bool, NativeBlockReadError> {
        Ok(self
            .item_tags
            .iter()
            .any(|(i, t)| **i == *stack.item && t == tag))
    }

    fn block_name_in_tag(&self, block: &str, tag: &str) -> Result<bool, NativeBlockReadError> {
        Ok(self.block_tags.iter().any(|(b, t)| b == block && t == tag))
    }

    fn player_permission(&self, player: u128) -> Option<u8> {
        Some(self.permissions.get(&player).copied().unwrap_or(0))
    }

    fn give_experience(&mut self, uuid: u128, points: u32) -> bool {
        if self.give_levels_fails {
            return false;
        }
        *self.experience_given.entry(uuid).or_default() += points;
        true
    }

    fn give_levels(&mut self, uuid: u128, levels: i32) -> bool {
        if self.give_levels_fails {
            return false;
        }
        *self.levels_given.entry(uuid).or_default() += levels;
        true
    }

    fn action_bar(&mut self, uuid: u128, line: Text) -> bool {
        self.action_bars.push((uuid, line));
        true
    }

    fn tell(&mut self, uuid: u128, line: Text) -> bool {
        self.told.push((uuid, line));
        true
    }

    fn feedback(&mut self, line: Text) {
        self.feedback.push(line);
    }

    fn max_stack_size(&self, item: &str) -> Option<u32> {
        self.items.iter().any(|known| known == item).then_some(64)
    }

    fn entity(&self, id: u32) -> Option<EntityRef> {
        Some(EntityRef::new(id as i32))
    }

    fn entity_level(&self, _entity: EntityRef) -> Option<LevelRef> {
        Some(LevelRef::new("minecraft:overworld"))
    }

    fn entity_position(&self, _entity: EntityRef) -> Option<[f64; 3]> {
        Some(PLAYER_POSITION)
    }

    fn summon(&mut self, dimension: &str, kind: &str, pos: [f64; 3], nbt: Compound) -> Option<u32> {
        if self.summon_fails {
            return None;
        }
        self.summoned
            .push((dimension.to_string(), kind.to_string(), pos, nbt));
        Some(SUMMONED_ID)
    }

    fn set_item_entity(&mut self, _dimension: &str, id: u32, stack: ItemStack) -> bool {
        if self.set_item_entity_fails {
            return false;
        }
        self.item_entities.push((id, stack));
        true
    }

    fn remove_entity(&mut self, dimension: &str, id: u32) -> bool {
        self.removed_entities.push((dimension.to_string(), id));
        true
    }

    fn player_stacks(&self, _uuid: u128) -> Option<Vec<Option<ItemStack>>> {
        Some(
            (0..MAIN_SLOTS)
                .map(|i| self.slots.get(i).cloned().flatten())
                .collect(),
        )
    }

    fn held_stack(&self, _uuid: u128) -> Option<ItemStack> {
        self.slots.get(self.selected).cloned().flatten()
    }

    fn player_equipment(&self, _uuid: u128, slot: EquipmentSlot) -> Option<ItemStack> {
        let index = if slot == EquipmentSlot::MainHand {
            Some(self.selected)
        } else {
            inventory_index(slot)
        };
        self.slots.get(index?).cloned().flatten()
    }

    fn set_inventory_slot_typed(
        &mut self,
        _uuid: u128,
        kind: NativeInventoryKind,
        slot: usize,
        expected: Option<&ItemStack>,
        new: Option<ItemStack>,
    ) -> Result<Option<ItemStack>, NativeInventoryError> {
        let at = match kind {
            NativeInventoryKind::Player if slot < PLAYER_SLOTS => {
                self.slots.resize(PLAYER_SLOTS.max(self.slots.len()), None);
                &mut self.slots[slot]
            }
            NativeInventoryKind::Cursor if slot == 0 => &mut self.cursor,
            _ => return Err(NativeInventoryError::NoSuchSlot),
        };
        if at.as_ref() != expected {
            return Err(NativeInventoryError::StackChanged);
        }
        Ok(std::mem::replace(at, new))
    }

    fn run_command(&mut self, line: &str) -> bool {
        self.commands.push(line.to_string());
        !self.commands_fail
            && !self
                .refused_commands
                .iter()
                .any(|r| line.starts_with(r.as_str()))
    }

    fn run_command_captured(&mut self, line: &str) -> crate::game::NativeCommandResult {
        let ran = self.run_command(line);
        let output = if ran {
            Vec::new()
        } else {
            vec![Text::literal("No player was found")]
        };
        crate::game::NativeCommandResult {
            ran,
            result: i32::from(ran),
            output,
        }
    }

    fn entity_uuid(&mut self, entity: EntityRef) -> Option<u128> {
        self.entity_uuids.get(&(entity.id as u32)).copied()
    }

    fn level(&self, dimension: &str) -> Option<LevelRef> {
        (dimension == OVERWORLD).then(|| LevelRef::new(OVERWORLD))
    }

    fn level_block(&self, _level: LevelRef, pos: [i32; 3]) -> Option<String> {
        self.blocks.get(&pos).map(|(block, _)| block.clone())
    }

    fn level_block_property(&self, _level: LevelRef, pos: [i32; 3], key: &str) -> Option<String> {
        let (_, properties) = self.blocks.get(&pos)?;
        properties
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value.clone())
    }

    fn add_effect(&mut self, uuid: u128, effect: &crate::game::NativeEffect) -> bool {
        self.effects_given.push((uuid, effect.clone()));
        self.active_effects.retain(|e| e.id != effect.id);
        self.active_effects.push(effect.clone());
        true
    }

    fn set_player_status(
        &mut self,
        uuid: u128,
        health: Option<f32>,
        _food: Option<(i32, f32, f32)>,
        _xp: Option<(i32, f32, i32)>,
    ) -> bool {
        if let Some(health) = health {
            self.health_set.push((uuid, health));
        }
        true
    }

    fn attribute(&mut self, _uuid: u128, attribute: &str) -> Option<(f64, f64)> {
        (attribute == "minecraft:max_health").then_some((20.0, 24.0))
    }

    fn item_from_snbt(&self, snbt: &str) -> Option<ItemStack> {
        let id = snbt.split('"').nth(1)?;
        (!self.unknown_items.iter().any(|unknown| unknown == id)).then(|| ItemStack::new(id, 1))
    }

    fn effects(&self, _uuid: u128) -> Option<Vec<crate::game::NativeEffect>> {
        Some(self.active_effects.clone())
    }

    fn remove_effect(&mut self, _uuid: u128, id: &str) -> bool {
        let before = self.active_effects.len();
        self.active_effects.retain(|e| e.id != id);
        before != self.active_effects.len()
    }

    fn set_block(
        &mut self,
        dimension: &str,
        pos: [i32; 3],
        state: crate::game::BlockStateId,
        _flags: i32,
    ) -> bool {
        self.blocks_set.push((dimension.to_string(), pos, state));
        true
    }

    fn default_state(&self, block: &str) -> Option<crate::game::BlockStateId> {
        self.default_states
            .get(block)
            .map(|id| crate::game::BlockStateId(*id))
    }

    fn set_block_property(&mut self, pos: [i32; 3], key: &str, value: &str) -> bool {
        let Some((_, properties)) = self.blocks.get_mut(&pos) else {
            return false;
        };
        match properties.iter_mut().find(|(k, _)| k == key) {
            Some((_, old)) if old != value => {
                *old = value.to_string();
                true
            }
            _ => false,
        }
    }

    fn level_random(&mut self, _dimension: &str) -> Option<LegacyRandom> {
        self.random.clone()
    }

    fn set_level_random(&mut self, _dimension: &str, random: LegacyRandom) -> bool {
        self.random = Some(random);
        true
    }

    fn window(&self) -> bool {
        !self.server
    }

    fn menu_stacks(&mut self) -> Option<Vec<Option<ItemStack>>> {
        self.menu.clone()
    }

    fn net_send_to_server(&mut self, channel: &str, data: &[u8]) -> Result<(), String> {
        self.sent_to_server
            .push((channel.to_string(), data.to_vec()));
        Ok(())
    }

    fn play_local_sound(
        &mut self,
        sound: &str,
        at: [f64; 3],
        volume: f32,
        pitch: f32,
        _delay: i32,
    ) -> bool {
        self.sounds.push((sound.to_string(), at, volume, pitch));
        true
    }

    fn client_state(&self) -> Option<NativeClientState> {
        let mut state = NativeClientState {
            eye_position: self.eye,
            gui_size: self.gui_size,
            ..NativeClientState::default()
        };
        if self.screen_up {
            state.screen = crate::game::NativeScreenKind::Other;
        }
        Some(state)
    }

    fn own_inventory(&mut self) -> Option<Vec<Option<ItemStack>>> {
        Some(self.inventory.clone())
    }

    fn mod_screen_open(&mut self, mod_id: &str) -> bool {
        self.screens_opened.push(mod_id.to_string());
        true
    }

    fn mod_screen_close(&mut self, mod_id: &str) {
        self.screens_closed.push(mod_id.to_string());
    }

    fn config_dir(&self) -> Result<std::path::PathBuf, String> {
        self.config
            .clone()
            .ok_or_else(|| "no config folder in this test".to_string())
    }

    fn mod_screen(&self) -> Option<&str> {
        self.open_screen.as_deref()
    }

    fn has_shift_down(&self) -> bool {
        self.shift
    }

    fn has_control_down(&self) -> bool {
        self.control
    }

    fn playing(&self) -> bool {
        self.playing
    }

    fn mod_key(&self, _mod_id: &str, name: &str, default: &str) -> String {
        self.mod_keys
            .get(name)
            .cloned()
            .unwrap_or_else(|| default.to_string())
    }

    fn text(&self, _batch: &mut HudBatch, text: &str, at: [f32; 2], rgb: u32, shadow: bool) {
        self.drawn.borrow_mut().push((text.to_string(), at, rgb));
        self.painted.borrow_mut().push(Paint::Text {
            text: text.to_string(),
            at,
            rgb,
            shadow,
        });
    }

    fn text_width(&self, text: &str) -> f32 {
        let advance = |c: char| match u32::from(c).checked_sub(32) {
            Some(n) if n < 95 => ADVANCES[n as usize],
            // The symbols the mod draws from vanilla's font are 8 wide; anything else about a letter.
            _ => 8,
        };
        text.chars().map(|c| f32::from(advance(c))).sum()
    }

    fn fill(&self, _batch: &mut HudBatch, rect: [f32; 4], argb: u32) {
        self.filled.borrow_mut().push((rect, argb));
        self.painted.borrow_mut().push(Paint::Fill { rect, argb });
    }

    fn item(&self, _batch: &mut HudBatch, item: &str, at: [f32; 2], size: f32) -> bool {
        self.icons.borrow_mut().push((item.to_string(), at));
        self.painted.borrow_mut().push(Paint::Item {
            item: item.to_string(),
            at,
            size,
        });
        true
    }

    fn sprite(&self, _batch: &mut HudBatch, name: &str, src: [f32; 4], dst: [f32; 4]) -> bool {
        self.painted.borrow_mut().push(Paint::Part {
            name: name.to_string(),
            src,
            dst,
        });
        true
    }

    fn gui_nine_slice(&self, _batch: &mut HudBatch, sprite: &str, rect: [f32; 4], _color: u32) {
        self.painted.borrow_mut().push(Paint::Sprite {
            name: sprite.to_string(),
            rect,
        });
    }

    fn draw_menu_background(&self, _batch: &mut HudBatch, rect: [f32; 4], _in_world: bool) {
        self.painted.borrow_mut().push(Paint::Background { rect });
    }

    fn quad(&self, _batch: &mut HudBatch, points: [[f32; 2]; 4], argb: u32) {
        self.painted.borrow_mut().push(Paint::Quad { points, argb });
    }

    fn gui_tooltip(&self, _batch: &mut HudBatch, lines: &[Text], at: [f32; 2]) {
        self.painted.borrow_mut().push(Paint::Tooltip {
            lines: lines.iter().map(Text::plain).collect(),
            spans: lines.iter().map(spans_of).collect(),
            at,
        });
    }

    /// Players cannot be built in a test (`NativeServerPlayer` is `#[non_exhaustive]`): nobody is listed.
    fn server_players(&self) -> Vec<crate::game::NativeServerPlayer> {
        Vec::new()
    }

    fn acting_player(&self) -> Option<crate::game::NativeServerPlayer> {
        None
    }
}

/// `NativeInventoryKind::Player`'s size, and its main part.
const PLAYER_SLOTS: usize = 41;
const MAIN_SLOTS: usize = 36;

impl TestHost {
    /// Puts the stack in the test player's equipment slot.
    pub fn wear(&mut self, slot: EquipmentSlot, stack: ItemStack) {
        let index = inventory_index(slot).expect("a worn slot");
        self.slots.resize(PLAYER_SLOTS.max(self.slots.len()), None);
        self.slots[index] = Some(stack);
    }

    /// What the test player wears in the slot.
    pub fn worn(&self, slot: EquipmentSlot) -> Option<&ItemStack> {
        self.slots.get(inventory_index(slot)?)?.as_ref()
    }

    /// Fills every main inventory slot with cobblestone.
    pub fn fill_inventory(&mut self) {
        self.slots.resize(PLAYER_SLOTS.max(self.slots.len()), None);
        for slot in &mut self.slots[..MAIN_SLOTS] {
            *slot = Some(ItemStack {
                item: "minecraft:cobblestone".into(),
                count: 64,
                damage: 0,
                ..ItemStack::default()
            });
        }
    }

    /// The main inventory slots holding something, by index.
    pub fn carried(&self) -> Vec<(usize, ItemStack)> {
        self.slots
            .iter()
            .take(MAIN_SLOTS)
            .enumerate()
            .filter_map(|(i, s)| s.clone().map(|s| (i, s)))
            .collect()
    }

    /// What the player was told in chat, as plain English text.
    pub fn told_to(&self, player: u128) -> Vec<String> {
        self.told
            .iter()
            .filter(|(p, _)| *p == player)
            .map(|(_, t)| t.plain())
            .collect()
    }

    /// The player's action-bar lines, as plain English text.
    pub fn action_bars_of(&self, player: u128) -> Vec<String> {
        self.action_bars
            .iter()
            .filter(|(p, _)| *p == player)
            .map(|(_, t)| t.plain())
            .collect()
    }

    /// Every string drawn, in order.
    pub fn drawn_text(&self) -> Vec<String> {
        self.drawn
            .borrow()
            .iter()
            .map(|(text, _, _)| text.clone())
            .collect()
    }

    /// The messages sent to the player on the channel, in order.
    pub fn sent_to(&self, player: u128, channel: &str) -> Vec<&[u8]> {
        self.sent
            .iter()
            .filter(|(p, c, _)| *p == player && c == channel)
            .map(|(_, _, d)| d.as_slice())
            .collect()
    }
}

/// The mod, as the tests' dispatch shims below take it (the shims call `crate::on` directly).
pub fn mods() -> [(); 1] {
    [()]
}

static SERIAL: Mutex<()> = Mutex::new(());

/// Runs the calling test alone, with the mod's server state and the captured log emptied.
pub fn exclusive() -> MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    crate::server::data::reset();
    crate::server::effects::reset();
    crate::server::enforce::reset();
    crate::server::queue::reset();
    crate::server::state::reset();
    crate::server::focus::reset();
    crate::server::actions::reset();
    crate::server::rules::reset();
    crate::server::sharing::reset();
    crate::server::earning::reset();
    crate::server::mechanics::reset();
    crate::client::cache::reset();
    crate::text::shipped_english::reset();
    logged();
    guard
}

struct Capture;

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CAPTURE: Capture = Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &log::Record<'_>) {
        LINES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{} {}", record.level(), record.args()));
    }
    fn flush(&self) {}
}

/// The log lines since the last call, as `LEVEL message`.
pub fn logged() -> Vec<String> {
    if log::set_logger(&CAPTURE).is_ok() {
        log::set_max_level(log::LevelFilter::Debug);
    }
    std::mem::take(&mut *LINES.lock().unwrap_or_else(PoisonError::into_inner))
}

/// The old hook dispatch, as the tests drive it: each shim makes the call the crate root's hook makes.
pub mod dispatch {
    use serde_json::{Map, Value};

    use crate::game::{Game, HudBatch, ItemStack, NativeCommand, NativeReloadListener, Text};
    use crate::on;

    pub fn dispatch_add_server_reload_listeners(
        _host: &mut dyn Game,
        _mods: &[()],
        listeners: &mut Vec<NativeReloadListener>,
    ) {
        on::add_server_reload_listeners(listeners);
    }

    pub fn dispatch_server_reload_listener_apply(
        _host: &mut dyn Game,
        _mods: &[()],
        listener: &NativeReloadListener,
        files: &[(String, Value)],
    ) {
        on::server_reload_listener_apply(listener, files);
    }

    pub fn dispatch_server_data_loaded(_host: &mut dyn Game, _mods: &[()], _reload: bool) {
        on::server_data_loaded();
    }

    pub fn dispatch_modify_default_components(
        _mods: &[()],
        item: &str,
        components: &mut Map<String, Value>,
    ) {
        on::modify_default_components(item, components);
    }

    pub fn dispatch_player_logged_in(_host: &mut dyn Game, _mods: &[()], player: u128, name: &str) {
        on::player_logged_in(player, name);
    }

    pub fn dispatch_player_logged_out(
        host: &mut dyn Game,
        _mods: &[()],
        player: u128,
        _name: &str,
    ) {
        on::player_logged_out(host, player);
    }

    pub fn dispatch_player_clone(
        _host: &mut dyn Game,
        _mods: &[()],
        player: u128,
        _name: &str,
        was_death: bool,
    ) {
        on::player_clone(player, was_death);
    }

    pub fn dispatch_net_from_client(
        host: &mut dyn Game,
        _mods: &[()],
        player: u128,
        channel: &str,
        data: &[u8],
    ) {
        on::net_from_client(host, player, channel, data);
    }

    pub fn dispatch_net_from_server(host: &mut dyn Game, _mods: &[()], channel: &str, data: &[u8]) {
        on::net_from_server(host, channel, data);
    }

    pub fn dispatch_register_commands(
        _host: &mut dyn Game,
        _mods: &[()],
        commands: &mut Vec<NativeCommand>,
    ) {
        on::register_commands(commands);
    }

    pub fn dispatch_player_xp_change(
        _host: &mut dyn Game,
        _mods: &[()],
        player: u128,
        _name: &str,
        amount: &mut i32,
        _cancel: &mut bool,
    ) {
        on::player_xp_change(player, amount);
    }

    pub fn dispatch_prepare_anvil(
        _host: &mut dyn Game,
        _mods: &[()],
        player: u128,
        _name: &str,
        _pos: [i32; 3],
        cost: &mut i32,
        _result: &mut Option<ItemStack>,
    ) {
        on::anvil_cost(player, cost);
    }

    /// The old `living_incoming_damage` hook, which had no weapon (the weapon came through `_v2`).
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_living_incoming_damage(
        _mods: &[()],
        entity: i32,
        _kind: &str,
        damage_type: &str,
        causing: i32,
        _direct: i32,
        amount: &mut f32,
        _canceled: &mut bool,
    ) {
        on::living_incoming_damage(entity, damage_type, causing, None, amount);
    }

    pub fn dispatch_tick(host: &mut dyn Game, _mods: &[()]) {
        on::tick(host);
    }

    pub fn dispatch_key(host: &mut dyn Game, _mods: &[()], key: &str, pressed: bool) {
        on::key(host, key, pressed);
    }

    pub fn dispatch_living_entity_use_item_start(
        host: &mut dyn Game,
        _mods: &[()],
        stack: &ItemStack,
        entity: Option<i32>,
        _hand: (),
        _duration: &mut i32,
        canceled: &mut bool,
    ) {
        if entity.is_none() && host.window() && on::own_use_start_locked(stack) {
            *canceled = true;
        }
    }

    pub fn dispatch_item_decorations(
        host: &dyn Game,
        _mods: &[()],
        stack: &ItemStack,
        x: f32,
        y: f32,
        batch: &mut HudBatch,
    ) {
        on::item_decorations(host, batch, stack, x, y);
    }

    pub fn dispatch_tooltip(
        _host: &dyn Game,
        _mods: &[()],
        stack: &ItemStack,
        lines: &mut Vec<(Text, u32)>,
    ) {
        on::tooltip(stack, lines);
    }

    pub fn dispatch_tooltip_color(
        _host: &dyn Game,
        _mods: &[()],
        stack: Option<&ItemStack>,
        _background: &mut u32,
        border_top: &mut u32,
        border_bottom: &mut u32,
    ) {
        if let Some([top, bottom]) = stack.and_then(on::tooltip_border) {
            *border_top = top;
            *border_bottom = bottom;
        }
    }

    pub fn dispatch_client_disconnecting(_host: &dyn Game, _mods: &[()]) {
        on::client_disconnecting();
    }

    pub fn dispatch_gui_render_post(
        host: &dyn Game,
        _mods: &[()],
        batch: &mut HudBatch,
        gui_hidden: bool,
        _focused: bool,
    ) {
        on::gui_render_post(host, batch, gui_hidden);
    }
}
