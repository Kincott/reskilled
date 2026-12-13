//! Reskilled's view of the game. The rules were written against the trait mod API Horizon had before its mod API
//! merge (Nightly 9f42064); they still ask for the game through [`Game`] and these value types, and the adapters in
//! [`server`] and [`client`] answer through the new `ServerHost` and `ClientHost`. Tests answer through
//! `crate::test_host::TestHost`.

use std::sync::Arc;

pub use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentForm, AttachmentStore, AttachmentType,
    AttachmentValue, Compound, EquipmentSlot, Flow, Holder, LegacyRandom, RandomSource, Tag, Text,
};

mod host;
pub use host::Game;

pub mod client;
pub mod modlog;
mod text;
pub use text::TextExt;
pub mod server;

pub type AttachmentResult<T> = std::result::Result<T, AttachmentError>;

/// An item stack as the rules read it: the item's id, count and damage, with the game's own stack kept beside them
/// so that a stack the rules move goes back with every component it came with.
#[derive(Clone, Debug, Default)]
pub struct ItemStack {
    pub item: Arc<str>,
    pub count: u32,
    pub damage: u32,
    /// Enchantment ids and levels, as the stack's `minecraft:enchantments` component holds them.
    pub enchantments: Vec<(String, u32)>,
    /// The game's stack this one was read from; `None` for one the rules made.
    pub(crate) real: Option<mod_api::ItemStack>,
}

impl PartialEq for ItemStack {
    fn eq(&self, other: &Self) -> bool {
        self.item == other.item
            && self.count == other.count
            && self.damage == other.damage
            && self.enchantments == other.enchantments
    }
}

impl ItemStack {
    pub fn new(item: impl Into<Arc<str>>, count: u32) -> Self {
        Self {
            item: item.into(),
            count,
            ..Self::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0 || &*self.item == "minecraft:air"
    }

    /// The stack's enchantments: id and level.
    pub fn enchantments(&self) -> &[(String, u32)] {
        &self.enchantments
    }
}

/// A block state the game handed over (`default_state`), for `set_block`: an index into the states seen so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockStateId(pub u32);

static STATES: std::sync::Mutex<Vec<mod_api::BlockState>> = std::sync::Mutex::new(Vec::new());

impl BlockStateId {
    pub fn of(state: mod_api::BlockState) -> Self {
        let mut states = STATES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let index = states.iter().position(|s| *s == state).unwrap_or_else(|| {
            states.push(state);
            states.len() - 1
        });
        Self(index as u32)
    }

    pub fn state(self) -> Option<mod_api::BlockState> {
        let states = STATES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        states.get(self.0 as usize).copied()
    }
}

/// A live entity, by the id the game gave it (`Entity.getId`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntityRef {
    pub id: i32,
}

impl EntityRef {
    pub fn new(id: i32) -> Self {
        Self { id }
    }
}

/// A loaded level, by its dimension's id (`minecraft:overworld`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LevelRef {
    dimension: &'static str,
}

impl LevelRef {
    pub fn new(dimension: &str) -> Self {
        Self {
            dimension: intern(dimension),
        }
    }

    pub fn dimension(&self) -> &'static str {
        self.dimension
    }
}

/// One `'static` copy of each dimension id: a world has a handful, so the copies are never many.
fn intern(dimension: &str) -> &'static str {
    use std::collections::BTreeSet;
    use std::sync::Mutex;
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(name) = names.get(dimension) {
        return name;
    }
    let name: &'static str = Box::leak(dimension.to_owned().into_boxed_str());
    names.insert(name);
    name
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NativeServerPlayer {
    pub uuid: u128,
    pub name: String,
    pub permission: u8,
    pub dimension: String,
    pub position: [f64; 3],
    pub game_mode: i32,
    pub health: f32,
    pub entity_id: i32,
    pub xp_level: i32,
    pub xp_progress: f32,
    pub flying: bool,
    pub eye_height: f32,
    pub selected_slot: u8,
}

/// The window's own player, where the client sees them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NativePlayer {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub dimension: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NativeEffect {
    pub id: String,
    pub amplifier: u8,
    pub duration: i32,
    pub ambient: bool,
    pub particles: bool,
}

#[derive(Clone, Debug, Default)]
pub struct NativeClientState {
    pub focused: bool,
    pub gui_hidden: bool,
    pub gui_size: [f32; 2],
    pub logged_in: bool,
    pub world_partial_tick: f64,
    pub eye_position: Option<[f64; 3]>,
    pub screen: NativeScreenKind,
    pub world: Option<NativeWorldId>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NativeScreenKind {
    #[default]
    Playing,
    Chat,
    Death,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NativeWorldId {
    Singleplayer(String),
    Server(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NativeCommandResult {
    pub ran: bool,
    pub result: i32,
    pub output: Vec<Text>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeInventoryKind {
    Player,
    Ender,
    Cursor,
    Crafting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeInventoryError {
    NotOnline,
    StackChanged,
    NoSuchSlot,
    Refused(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum NativeBlockReadError {
    NotServer,
    TagsUnavailable,
    Unloaded,
    InvalidState,
}

/// A command the mod adds to the server's tree: its usage (`skills <player>`) and the permission level it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeCommand {
    pub usage: String,
    pub level: u8,
}

impl NativeCommand {
    pub fn new(usage: &str) -> Self {
        Self {
            usage: usage.to_owned(),
            level: 0,
        }
    }

    pub fn op(usage: &str, level: u8) -> Self {
        Self {
            usage: usage.to_owned(),
            level,
        }
    }
}

/// A data folder the mod reads on every data load: `data/<namespace>/<folder>/**.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeReloadListener {
    pub id: String,
    pub folder: String,
}

impl NativeReloadListener {
    pub fn json(id: &str, folder: &str) -> Self {
        Self {
            id: id.to_owned(),
            folder: folder.to_owned(),
        }
    }
}

/// What a frame draws in GUI pixels, recorded by the rules and played onto the game's `DrawContext` by the hook.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HudBatch {
    pub width: f32,
    pub height: f32,
    pub ops: Vec<DrawOp>,
}

impl HudBatch {
    /// A frame of `size` GUI pixels.
    pub fn new(size: [u32; 2]) -> Self {
        Self {
            width: size[0] as f32,
            height: size[1] as f32,
            ops: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawOp {
    Fill {
        rect: [f32; 4],
        argb: u32,
    },
    Quad {
        points: [[f32; 2]; 4],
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
    Sprite {
        name: String,
        src: [f32; 4],
        dst: [f32; 4],
    },
    NineSlice {
        sprite: String,
        rect: [f32; 4],
        color: u32,
    },
    MenuBackground {
        rect: [f32; 4],
        in_world: bool,
    },
    Tooltip {
        lines: Vec<Text>,
        at: [f32; 2],
    },
}

/// The world quads a frame draws, recorded by the rules and played onto the game's level draw by the hook.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NativeWorldDraw {
    pub camera: [f64; 3],
    pub quads: Vec<WorldQuad>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorldQuad {
    pub sprite: String,
    pub corners: [[f32; 3]; 4],
    pub uv: [f32; 4],
    pub color: [u8; 4],
}

/// The attachments of every holder, through the game the rules were handed, so `TYPE.get(host, holder)` reads one.
impl AttachmentStore for dyn Game + '_ {
    fn holds(&mut self, holder: Holder, namespace: &str, name: &str) -> AttachmentResult<bool> {
        self.attachment_holds(holder, namespace, name)
    }
    fn decoded(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<AttachmentValue>> {
        self.attachment_decoded(holder, namespace, name)
    }
    fn saved(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<Compound>> {
        self.attachment_saved(holder, namespace, name)
    }
    fn store(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        value: AttachmentValue,
        form: AttachmentForm,
    ) -> AttachmentResult<()> {
        self.attachment_store(holder, namespace, name, value, form)
    }
    fn discard(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        sync: bool,
    ) -> AttachmentResult<()> {
        self.attachment_discard(holder, namespace, name, sync)
    }
    fn queue_sync(&mut self, holder: Holder, namespace: &str, name: &str) -> AttachmentResult<()> {
        self.attachment_queue_sync(holder, namespace, name)
    }
}
