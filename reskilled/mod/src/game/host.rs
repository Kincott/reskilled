//! What Reskilled asks of the game, as the trait mod API before Horizon's mod API merge offered it. The rules call
//! these methods; `server.rs` and `client.rs` answer them through the new `ServerHost` and `ClientHost`, and the tests
//! answer them with `TestHost`. Each default panics with its name, so a double implements only what its test calls.
#![allow(clippy::too_many_arguments)]

use std::path::PathBuf;

use super::*;

pub trait Game {
    // The holders' attachments (`impl AttachmentStore for dyn Game`).
    fn attachment_holds(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<bool> {
        let _ = (holder, namespace, name);
        unimplemented!("Game::attachment_holds")
    }
    fn attachment_decoded(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<AttachmentValue>> {
        let _ = (holder, namespace, name);
        unimplemented!("Game::attachment_decoded")
    }
    fn attachment_saved(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<Compound>> {
        let _ = (holder, namespace, name);
        unimplemented!("Game::attachment_saved")
    }
    fn attachment_store(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        value: AttachmentValue,
        form: AttachmentForm,
    ) -> AttachmentResult<()> {
        let _ = (holder, namespace, name, value, form);
        unimplemented!("Game::attachment_store")
    }
    fn attachment_discard(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        sync: bool,
    ) -> AttachmentResult<()> {
        let _ = (holder, namespace, name, sync);
        unimplemented!("Game::attachment_discard")
    }
    fn attachment_queue_sync(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<()> {
        let _ = (holder, namespace, name);
        unimplemented!("Game::attachment_queue_sync")
    }
    /// Spawns an entity of `kind` (`minecraft:item_display`) at `pos` in the
    /// level in place, `dimension`, from `nbt` (its compound, as `/summon
    /// <kind> <pos> <nbt>` takes it; passengers included): its id. None on a
    /// client's copy of the world, for a position outside
    /// `/summon`'s bounds, a chunk that isn't loaded, a kind Horizon can't
    /// load, or one a mod kept out (`native_entity_join_level`). API
    /// 59. Since API @API:npc_any_level@, `dimension` may be any level the
    /// server has loaded, which is put in place for the summon (`execute in
    /// <dimension> run summon`); a level not loaded is refused.
    fn summon(&mut self, dimension: &str, kind: &str, pos: [f64; 3], nbt: Compound) -> Option<u32> {
        let _ = dimension;
        let _ = kind;
        let _ = pos;
        let _ = nbt;
        unimplemented!("Game::summon")
    }
    /// Removes entity `id`, one Horizon keeps without simulating, as `/kill`
    /// does (it drops nothing and isn't saved). False for no such entity or
    /// another dimension. Mobs go with `native_remove_mob`. API
    /// 59. Since API @API:remove_projectiles@ it also takes projectiles
    /// (arrows, tridents, snowballs, eggs, pearls, fireballs, wind charges,
    /// llama spit, shulker bullets, firework rockets) as `/kill` does, and a
    /// server player's fishing bobber (`Entity.discard`; the player in place's,
    /// or, outside a guest's turn, any of this level's players').
    fn remove_entity(&mut self, dimension: &str, id: u32) -> bool {
        let _ = dimension;
        let _ = id;
        unimplemented!("Game::remove_entity")
    }
    /// The players on this server, in the order they joined. Empty on a
    /// client and in a world nobody else can join.
    fn server_players(&self) -> Vec<NativeServerPlayer> {
        unimplemented!("Game::server_players")
    }
    /// A system line in that player's chat, also inside a player's hook for
    /// the acting player; false when they aren't on.
    fn tell(&mut self, uuid: u128, line: Text) -> bool {
        let _ = uuid;
        let _ = line;
        unimplemented!("Game::tell")
    }
    /// A line over that player's hotbar (the action bar), also inside a
    /// player's hook for the acting player; false when they aren't on. API 21.
    fn action_bar(&mut self, uuid: u128, line: Text) -> bool {
        let _ = uuid;
        let _ = line;
        unimplemented!("Game::action_bar")
    }
    /// A line of the command's answer, inside `native_perform_command`:
    /// sent to the player whose command it is after the call, as vanilla
    /// commands' feedback is.
    fn feedback(&mut self, line: Text) {
        let _ = line;
        unimplemented!("Game::feedback")
    }
    /// The player whose action or command a hook hears, as their state is
    /// swapped in (`native_perform_command`, `native_right_click_block`,
    /// `native_use_item_on`, `native_destroy_block`...): None outside such a
    /// hook. API 21. What the hub keeps of them alone (`latency`, `nickname`, `hidden`,
    /// `address`) reads as 0 or None while the hub is out of reach.
    fn acting_player(&self) -> Option<NativeServerPlayer> {
        unimplemented!("Game::acting_player")
    }
    /// Runs `line` (no slash) as the server's console does: permission
    /// level 4, from the overworld's spawn, with no output. A teleport to
    /// another level (`execute in minecraft:the_nether run tp Alex 0 70 0`)
    /// happens at the next tick's start, as the console's. Whether it ran
    /// without failing. Only where no player's state is swapped in
    /// (`native_tick`, `native_menu_clicked`): false inside a player's hook,
    /// where the other players are out of reach. API 21.
    fn run_command(&mut self, line: &str) -> bool {
        let _ = line;
        unimplemented!("Game::run_command")
    }
    /// The main hand's stack: its item, count, and whether it is plain. On a
    /// client, the player's own.
    fn held(&self) -> Option<(String, u32, bool)> {
        unimplemented!("Game::held")
    }
    /// Gives `points` of experience to the player `uuid` as an orb they touch
    /// does (`ExperienceOrb.playerTouch`): Mending repairs their damaged items
    /// with it first (`repairPlayerItems`), then the rest goes to their
    /// experience (`Player.giveExperiencePoints`), with the level-up sound
    /// every fifth level. No orb pickup sound. False, and nothing given, for
    /// a player who isn't here or is dead, and for another player than the one
    /// whose state is swapped in (inside that player's hook, only they are
    /// reached), and while the server's player list is busy elsewhere in the
    /// tick: give first, and cancel an orb only when this returned true.
    /// Their bar follows as for any change to their experience.
    fn give_experience(&mut self, uuid: u128, points: u32) -> bool {
        let _ = uuid;
        let _ = points;
        unimplemented!("Game::give_experience")
    }
    /// Adds `levels` to the player `uuid`'s level, or takes them off when
    /// negative (`Player.giveExperienceLevels`): what the anvil and the
    /// enchanting table charge with, and a mod can charge or reward with.
    /// Below level 0 the level and the points are 0. The progress toward the
    /// next level is kept. False, and nothing changed, as for
    /// `native_give_experience`.
    fn give_levels(&mut self, uuid: u128, levels: i32) -> bool {
        let _ = uuid;
        let _ = levels;
        unimplemented!("Game::give_levels")
    }
    /// Sets a block in the current authoritative level through `Level.setBlock`.
    /// Returns false for another dimension, an invalid state, or no change.
    /// `flags` selects vanilla's neighbour and shape updates; Horizon sends
    /// every write to players whatever the flags. A block entity block gets
    /// its block entity. API 24.
    fn set_block(
        &mut self,
        dimension: &str,
        pos: [i32; 3],
        state: BlockStateId,
        flags: i32,
    ) -> bool {
        let _ = dimension;
        let _ = pos;
        let _ = state;
        let _ = flags;
        unimplemented!("Game::set_block")
    }
    /// The most of the item `item` one slot holds (`Item.getDefaultMaxStackSize`),
    /// or `None` for an unknown item: for a mod's container that fills or
    /// merges stacks itself. API 97.
    fn max_stack_size(&self, item: &str) -> Option<u32> {
        let _ = item;
        unimplemented!("Game::max_stack_size")
    }
    /// A quad of corners `points` (in order round it) in GUI pixels, `argb`:
    /// a wedge, a slanted bar, what `native_fill`'s rectangles can't draw.
    /// API 111.
    fn quad(&self, batch: &mut HudBatch, points: [[f32; 2]; 4], argb: u32) {
        batch.ops.push(DrawOp::Quad { points, argb });
    }
    /// Opens a screen of mod `mod_id`'s own over the world: the screen hooks
    /// fire over it as over any other, so the mod draws it in
    /// `native_screen_render_post` and takes its clicks, scroll, keys and
    /// typing there; the mouse is freed, and Escape closes it. Every mod's own
    /// screen has the `NativeScreenView.id` `mod`, so a mod's screen hooks
    /// check `native_mod_screen()` is its own before drawing. It doesn't pause
    /// a single-player game (as the inventory doesn't). True when it is open:
    /// false while another screen is (or another mod's), over the title
    /// screen, a book, a sign editor, a dialog or a prompt, while the world
    /// loads, and anywhere but the window's own client (the server thread, a
    /// dedicated server). A gamepad can close it (B, Start) but not click on
    /// it: its clicks don't reach the mouse hooks. API 111.
    fn mod_screen_open(&mut self, mod_id: &str) -> bool {
        let _ = mod_id;
        unimplemented!("Game::mod_screen_open")
    }
    /// Closes mod `mod_id`'s own screen, if it is open. API 111.
    fn mod_screen_close(&mut self, mod_id: &str) {
        let _ = mod_id;
        unimplemented!("Game::mod_screen_close")
    }
    /// The mod whose own screen is open, if one is (Escape, or another screen
    /// replacing it, closes it). API 111.
    fn mod_screen(&self) -> Option<&str> {
        unimplemented!("Game::mod_screen")
    }
    /// Sets the stack of item entity `id` in the server level `dimension`, as
    /// a hopper's `addItem` leaves what it couldn't take (`ItemEntity.setItem`);
    /// an empty stack (count 0) removes the entity (`setItem(EMPTY)`, then
    /// `discard`). Players see it on their next tracker update. False when the
    /// level in place has no such item entity, or on a client. API 42.
    fn set_item_entity(&mut self, dimension: &str, id: u32, stack: ItemStack) -> bool {
        let _ = dimension;
        let _ = id;
        let _ = stack;
        unimplemented!("Game::set_item_entity")
    }
    /// Plays sound event `sound` (`minecraft:entity.generic.explode`, or a
    /// mod's own from its `assets/<id>/sounds.json`) at `at` for this
    /// player only, `delay` ticks from now (0 to 1200, a minute): a client
    /// mod's sound that waits, as thunder heard after the flash or a blast
    /// heard when its shock wave arrives. `volume` past 1 carries farther,
    /// as vanilla's attenuation does (16 blocks times the volume). False, with
    /// nothing played, on a server or for a value out of range; an event the
    /// resources don't have plays nothing, as vanilla's. API
    /// 83.
    fn play_local_sound(
        &mut self,
        sound: &str,
        at: [f64; 3],
        volume: f32,
        pitch: f32,
        delay: i32,
    ) -> bool {
        let _ = sound;
        let _ = at;
        let _ = volume;
        let _ = pitch;
        let _ = delay;
        unimplemented!("Game::play_local_sound")
    }
    /// A rectangle in GUI pixels, `argb` (0x78000000 is the extras' box).
    fn fill(&self, batch: &mut HudBatch, rect: [f32; 4], argb: u32) {
        batch.ops.push(DrawOp::Fill { rect, argb });
    }
    /// Part `src` (`[x, y, w, h]` in the sprite's own pixels) of sprite
    /// `name` (vanilla's `gui/...`, or a content mod's GUI texture
    /// `mymod:gui/...`), drawn stretched into `dst` (`[x, y, w, h]` in GUI
    /// pixels). False when there is no such sprite. API 19.
    fn sprite(&self, batch: &mut HudBatch, name: &str, src: [f32; 4], dst: [f32; 4]) -> bool {
        batch.ops.push(DrawOp::Sprite {
            name: name.to_owned(),
            src,
            dst,
        });
        true
    }
    /// Item `item`'s icon (`mymod:machine`) with its top left at `at`,
    /// `size` GUI pixels square (16 in a slot); false for an unknown item.
    /// API 20.
    fn item(&self, batch: &mut HudBatch, item: &str, at: [f32; 2], size: f32) -> bool {
        batch.ops.push(DrawOp::Item {
            item: item.to_owned(),
            at,
            size,
        });
        true
    }
    /// The block at `pos` (`mymod:cable`; air where nothing is loaded).
    /// API 20.
    fn block(&self, pos: [i32; 3]) -> String {
        let _ = pos;
        unimplemented!("Game::block")
    }
    /// A line of text at `(x, y)` in GUI pixels, opaque `rgb`.
    fn text(&self, batch: &mut HudBatch, text: &str, at: [f32; 2], rgb: u32, shadow: bool) {
        batch.ops.push(DrawOp::Text {
            text: text.to_owned(),
            at,
            rgb,
            shadow,
        });
    }
    /// The key the player chose for a mod's key `name`, else `default`
    /// (`key.keyboard.z`), as the WebAssembly mods' keys were kept
    /// (`key.<mod id>.<name>` in `horizon-mods.txt`).
    fn mod_key(&self, mod_id: &str, name: &str, default: &str) -> String {
        let _ = mod_id;
        let _ = name;
        let _ = default;
        unimplemented!("Game::mod_key")
    }
    /// Sets property `key` of the block at `pos` to `value`, as a furnace's
    /// tick sets its `lit` (`Level.setBlock` with `UPDATE_ALL`: neighbours
    /// and clients are told); true when the block changed, false when the
    /// block has no such property or value, or the property already has
    /// `value` (as `Level.setBlock` for an unchanged state). The block
    /// entity stays. API 18.
    fn set_block_property(&mut self, pos: [i32; 3], key: &str, value: &str) -> bool {
        let _ = pos;
        let _ = key;
        let _ = value;
        unimplemented!("Game::set_block_property")
    }
    /// The game's `config/` folder beside `options.txt`, shared by every mod
    /// as on Fabric and NeoForge: a mod names its own files in it
    /// (`config/<id>.json`, or a folder of its own). The same folder on the
    /// window, its server thread and a LAN host; a dedicated server's is in
    /// its own folder, beside `server.properties`. Made when missing. No
    /// `self`, so a mixin helper calls `Game::native_config_dir()` and a trait
    /// mod `Game::config_dir`. API 26.
    fn config_dir(&self) -> Result<PathBuf, String> {
        unimplemented!("Game::config_dir")
    }
    /// Sends `data` on `channel` (`mod_id:name`, at most 30 000 bytes, at
    /// most 32 a player a tick) to `player`'s client, at the tick's end, from
    /// any server hook. Ok means accepted: a player who left or isn't on a
    /// Horizon client doesn't get it. API 40.
    fn net_send_to_player(
        &mut self,
        player: u128,
        channel: &str,
        data: &[u8],
    ) -> Result<(), String> {
        let _ = player;
        let _ = channel;
        let _ = data;
        unimplemented!("Game::net_send_to_player")
    }
    /// The client half: sends `data` on `channel` to the server (the same
    /// caps, 32 a tick). An error when the server doesn't carry mod messages
    /// (a vanilla server), and until the player has joined: a server says it
    /// carries them during configuration, before it can take one. API 40.
    fn net_send_to_server(&mut self, channel: &str, data: &[u8]) -> Result<(), String> {
        let _ = channel;
        let _ = data;
        unimplemented!("Game::net_send_to_server")
    }
    /// The player's 36 inventory slots (0..9 the hotbar), to show or offer
    /// them; None for a player not here, dead, or whose state is swapped in.
    fn player_stacks(&self, uuid: u128) -> Option<Vec<Option<ItemStack>>> {
        let _ = uuid;
        unimplemented!("Game::player_stacks")
    }
    /// The level in place (`minecraft:overworld`), for a hook that isn't told
    /// which it runs in. API 48.
    fn dimension(&self) -> String {
        unimplemented!("Game::dimension")
    }
    /// The entity `id` (the id events carry) as a handle for the `entity_*`
    /// methods: None with no world open, or for no such entity in the level
    /// in place or among the server's players. On a client (API
    /// @API:client_entity_refs@), any entity the server shows this window,
    /// this window's own player included. API 373.
    fn entity(&self, id: u32) -> Option<EntityRef> {
        let _ = id;
        unimplemented!("Game::entity")
    }
    /// The level `dimension` (`minecraft:the_nether`) as a handle: None on a
    /// client, with no world open, or for a dimension the server hasn't
    /// loaded. API 373.
    fn level(&self, dimension: &str) -> Option<LevelRef> {
        let _ = dimension;
        unimplemented!("Game::level")
    }
    /// The entity's position (`Entity.position`): its feet, the middle of
    /// its box for a painting or an item frame. On a client, where the
    /// window shows it (another entity eases toward the server's moves); an
    /// entity tracked without a list of its own is where the server last put
    /// it. API 373.
    fn entity_position(&self, entity: EntityRef) -> Option<[f64; 3]> {
        let _ = entity;
        unimplemented!("Game::entity_position")
    }
    /// The entity's UUID (`Entity.getUUID`), the one it is saved with; an
    /// entity that has none yet gets it now, as a new vanilla entity does.
    /// On a client, the one the server added it with (a player's is its
    /// profile's). API 373.
    fn entity_uuid(&mut self, entity: EntityRef) -> Option<u128> {
        let _ = entity;
        unimplemented!("Game::entity_uuid")
    }
    /// The level the entity is in (`Entity.level`): on a client, the
    /// client's level. API 373.
    fn entity_level(&self, entity: EntityRef) -> Option<LevelRef> {
        let _ = entity;
        unimplemented!("Game::entity_level")
    }
    /// The block at `pos` without its properties: `minecraft:oak_stairs`.
    /// None as for `block_state`. API 381.
    fn level_block(&self, level: LevelRef, pos: [i32; 3]) -> Option<String> {
        let _ = level;
        let _ = pos;
        unimplemented!("Game::level_block")
    }
    /// Property `key` of the block state at `pos` (`BlockState.getValue`):
    /// `east` for `facing`. None for a block without it, or as for
    /// `block_state`. API 381.
    fn level_block_property(&self, level: LevelRef, pos: [i32; 3], key: &str) -> Option<String> {
        let _ = level;
        let _ = pos;
        let _ = key;
        unimplemented!("Game::level_block_property")
    }
    /// Client/window/connection state, including when menus cover the world.
    fn client_state(&self) -> Option<NativeClientState> {
        unimplemented!("Game::client_state")
    }
    /// Vanilla's nine-slice widget rendering. `color` is ARGB, as `fill` uses.
    fn gui_nine_slice(&self, batch: &mut HudBatch, sprite: &str, rect: [f32; 4], color: u32) {
        batch.ops.push(DrawOp::NineSlice {
            sprite: sprite.to_owned(),
            rect,
            color,
        });
    }
    /// A vanilla tooltip at the cursor, in GUI pixels.
    fn gui_tooltip(&self, batch: &mut HudBatch, lines: &[Text], at: [f32; 2]) {
        batch.ops.push(DrawOp::Tooltip {
            lines: lines.to_vec(),
            at,
        });
    }
    /// The width of `text` in GUI pixels.
    fn text_width(&self, text: &str) -> f32 {
        let _ = text;
        unimplemented!("Game::text_width")
    }
    /// Playing, with nothing over the world: keys and zoom apply.
    fn playing(&self) -> bool {
        unimplemented!("Game::playing")
    }
    /// This `Game` is the window's, not a server's.
    fn window(&self) -> bool {
        unimplemented!("Game::window")
    }
    /// The player, in a world.
    fn player(&self) -> Option<NativePlayer> {
        unimplemented!("Game::player")
    }
    /// The stacks of the menu the server opened for this window, with their
    /// components, by the server's slot number (`AbstractContainerMenu.slots`,
    /// the numbers `ContainerSetSlot` and `ContainerClick` carry): the menu's
    /// own slots, then the player's inventory and hotbar below it. An empty
    /// slot is None. None on a server, while no server-opened menu is up (the
    /// window's own inventory, creative), and for a menu whose slots the
    /// client doesn't lay out (a lectern). API @API:client_entity_refs@.
    fn menu_stacks(&mut self) -> Option<Vec<Option<ItemStack>>> {
        unimplemented!("Game::menu_stacks")
    }
    /// The local player's own inventory, slots 0-35 by Minecraft's own
    /// numbering (`Inventory.items`: 0-8 the hotbar, 9-35 the main inventory),
    /// with their components. An empty slot is None. Armor and the off hand
    /// are not part of it (`living.equipment` reads them). The same list
    /// whichever menu is open, a server-opened one or the window's own
    /// inventory; it is what the server last synced, so before its first
    /// sync every slot is None. None on a server. API
    /// @API:client_own_inventory@.
    fn own_inventory(&mut self) -> Option<Vec<Option<ItemStack>>> {
        unimplemented!("Game::own_inventory")
    }
    /// The default state of the block named `block`, `minecraft:air` or
    /// `mymod:cable` (`Block.defaultBlockState`), what `native_set_block` takes:
    /// a machine clearing or placing a block by name. None for an unknown
    /// block. API @API:default_state@.
    fn default_state(&self, block: &str) -> Option<BlockStateId> {
        let _ = block;
        unimplemented!("Game::default_state")
    }
    /// The random of the server level `dimension`: vanilla's `Level.random`
    /// (`level.getRandom()`), the one its explosions, block drops and other
    /// level draws use, so a mod's draws move vanilla's later ones as a Java
    /// mod's do. Draw with `horizon_core::random::RandomSource` (`next_int_bound`,
    /// `next_float`...). `None` on a client of a server, and for a level not
    /// open: the Nether and the End open when someone first goes there and
    /// close after 300 ticks with nobody in them (`close_idle_levels`). API 43.
    fn level_random(&mut self, dimension: &str) -> Option<LegacyRandom> {
        let _ = dimension;
        unimplemented!("Game::level_random")
    }
    /// Puts back the level's random source after a draw from `level_random`, so vanilla's later draws follow it.
    fn set_level_random(&mut self, dimension: &str, random: LegacyRandom) -> bool {
        let _ = (dimension, random);
        unimplemented!("Game::set_level_random")
    }
    /// Whether block `block` (`minecraft:oak_log`, as `Game::block` names
    /// one) is in block tag `tag` (`minecraft:logs`, or a mod's
    /// `create:fan_transparent`) of the server's merged tags, as
    /// `BlockState.is(TagKey)`: what `native_server_block_in_tag` answers for
    /// a state of that block, from any server hook. API @API:host_bridge@.
    fn block_name_in_tag(&self, block: &str, tag: &str) -> Result<bool, NativeBlockReadError> {
        let _ = block;
        let _ = tag;
        unimplemented!("Game::block_name_in_tag")
    }
    /// Test an item stack against the server's merged item tags.
    fn server_item_in_tag(
        &self,
        stack: &ItemStack,
        tag: &str,
    ) -> Result<bool, NativeBlockReadError> {
        let _ = stack;
        let _ = tag;
        unimplemented!("Game::server_item_in_tag")
    }
    /// Puts `new` in slot `slot` of the player `uuid`'s inventory `kind`
    /// (`native_inventory`'s numbering: armour and the off hand too), which
    /// must still hold exactly `expected` (None: empty), and returns what was
    /// there (Bukkit's `setItem`, checked like `native_move_stack`). Live or
    /// their file; a player's screen follows with the tick's sync. Err as
    /// `native_inventory`, for no such slot, or when the slot changed.
    /// @API:set_inventory_slot@.
    fn set_inventory_slot_typed(
        &mut self,
        uuid: u128,
        kind: NativeInventoryKind,
        slot: usize,
        expected: Option<&ItemStack>,
        new: Option<ItemStack>,
    ) -> Result<Option<ItemStack>, NativeInventoryError> {
        let _ = uuid;
        let _ = kind;
        let _ = slot;
        let _ = expected;
        let _ = new;
        unimplemented!("Game::set_inventory_slot_typed")
    }
    /// The stack an SNBT item compound stands for, as `/give` and the data
    /// packs write one (`{id:"minecraft:diamond_sword",count:1,components:
    /// {"minecraft:damage":5}}`): vanilla's `TagParser`, then
    /// `ItemStack.CODEC`. None when the text is not one compound (whitespace
    /// around it aside), for air, and for an item this world does not have.
    /// Works on a client and a server alike. API @API:item_from_snbt@.
    fn item_from_snbt(&self, snbt: &str) -> Option<ItemStack> {
        let _ = snbt;
        unimplemented!("Game::item_from_snbt")
    }
    /// The player `uuid`'s attribute `attribute` (`minecraft:max_health`,
    /// `scale`): its base value and its value with every modifier (armour,
    /// effects, `/attribute`), as Bukkit's `AttributeInstance.getBaseValue`
    /// and `getValue`. None for an attribute players don't have, and for a
    /// player not reached or between bodies (just respawned, not yet
    /// ticked). API @API:player_attributes@.
    fn attribute(&mut self, uuid: u128, attribute: &str) -> Option<(f64, f64)> {
        let _ = uuid;
        let _ = attribute;
        unimplemented!("Game::attribute")
    }
    /// The player `uuid`'s effects, as `/effect` and potions gave them. None
    /// for a player not reached. API @API:player_effects@.
    fn effects(&self, uuid: u128) -> Option<Vec<NativeEffect>> {
        let _ = uuid;
        unimplemented!("Game::effects")
    }
    /// Gives the player `uuid` `effect` as vanilla's `LivingEntity.addEffect`
    /// (Bukkit's `addPotionEffect`): it takes the place of a weaker or
    /// shorter one of the same kind, which waits under it. Their client gets
    /// `UpdateMobEffect` with the ambient and particle flags. Whether
    /// anything changed; false also for an unknown effect, a duration of 0
    /// or below -1, a player not reached, and a dead one. API
    /// @API:player_effects@.
    fn add_effect(&mut self, uuid: u128, effect: &NativeEffect) -> bool {
        let _ = uuid;
        let _ = effect;
        unimplemented!("Game::add_effect")
    }
    /// Takes the effect `id` off the player `uuid`, as `/effect clear`:
    /// whether they had it. API @API:player_effects@.
    fn remove_effect(&mut self, uuid: u128, id: &str) -> bool {
        let _ = uuid;
        let _ = id;
        unimplemented!("Game::remove_effect")
    }
    /// The stack in the player's main hand, components and all (Bukkit's
    /// `getEquipment().getItemInMainHand()`). None for an empty hand, a player who is not on
    /// and on a client. API @API:player_equipment@.
    fn held_stack(&self, uuid: u128) -> Option<ItemStack> {
        let _ = uuid;
        unimplemented!("Game::held_stack")
    }
    /// The stack in one of the player's equipment slots (`LivingEntity.getItemBySlot`), from
    /// any server hook, the acting player's or another's. None for an empty slot, for `Body`
    /// and `Saddle`, for a player who is not on and on a client. API @API:player_equipment@.
    fn player_equipment(&self, uuid: u128, slot: EquipmentSlot) -> Option<ItemStack> {
        let _ = uuid;
        let _ = slot;
        unimplemented!("Game::player_equipment")
    }
    /// The permission level of a player who is on the server or joining it:
    /// 0 to 4, an operator's from `ops.json` above 0
    /// (`PlayerList.getProfilePermissions`; a single player world's guests
    /// get 2 with cheats on). Also inside `native_player_login`, for the
    /// player it hears, whose level is set by then: a login gate needs no
    /// `ops.json` of its own. Inside a player's hook, with the hub out of
    /// reach, only that player is found. None for a player who isn't on, and
    /// on a client. API @API:player_permission@.
    fn player_permission(&self, player: u128) -> Option<u8> {
        let _ = player;
        unimplemented!("Game::player_permission")
    }
    /// Sets what is given of the player `uuid`'s health, food (level 0 to 20,
    /// saturation, exhaustion) and experience (level, progress 0 to 1 toward
    /// the next, total points), as Bukkit's `setHealth`, `setFoodLevel`,
    /// `setSaturation`, `setExhaustion`, `setLevel`, `setExp` and
    /// `setTotalExperience`; None leaves it. Health is capped at their
    /// maximum; 0 or less kills them as `/kill` does, the death message
    /// "<player> died" (Bukkit's `setHealth(0)`). Food and experience come
    /// before health. Their client gets `SetHealth` and `SetExperience` with
    /// the tick's sync. The mod's food is not heard as a change of the
    /// player's (`native_food_level_changed`), except inside the player's
    /// own turn, where it counts with what the turn did. False, and nothing
    /// set, for a player not reached, a dead one, a value that is not a
    /// number, or a progress outside 0 to 1 or a negative level or total.
    /// API @API:player_status@.
    fn set_player_status(
        &mut self,
        uuid: u128,
        health: Option<f32>,
        food: Option<(i32, f32, f32)>,
        xp: Option<(i32, f32, i32)>,
    ) -> bool {
        let _ = uuid;
        let _ = health;
        let _ = food;
        let _ = xp;
        unimplemented!("Game::set_player_status")
    }
    /// `native_run_command` with its answer kept, as vanilla's
    /// `CommandSourceStack.withCallback` on a source that keeps what it is
    /// sent: `line` (a leading slash allowed) runs as the console, a command a
    /// mod registered going to the mods (`native_perform_console_command`),
    /// anything else to vanilla's. The lines it answers with come back in
    /// `output` and reach no one else, operators included. Only where
    /// `native_run_command` runs: inside a player's hook nothing runs. API
    /// @API:run_command_captured@.
    fn run_command_captured(&mut self, line: &str) -> NativeCommandResult {
        let _ = line;
        unimplemented!("Game::run_command_captured")
    }
    /// `Screen.renderMenuBackground`: draws the tiled menu background (32x32) across `rect`
    /// (`[x, y, w, h]` in GUI pixels). If `in_world` is true, uses the dark translucent
    /// texture (`gui/inworld_menu_background`); otherwise uses the opaque dirt-like
    /// texture (`gui/menu_background`). API @API:screen_transparent_background@.
    fn draw_menu_background(&self, batch: &mut HudBatch, rect: [f32; 4], in_world: bool) {
        batch.ops.push(DrawOp::MenuBackground { rect, in_world });
    }
    /// Whether Shift is pressed (live modifier state).
    fn has_shift_down(&self) -> bool {
        unimplemented!("Game::has_shift_down")
    }
    /// Whether Control is pressed (live modifier state).
    fn has_control_down(&self) -> bool {
        unimplemented!("Game::has_control_down")
    }
    /// Normal, depth-tested atlas quad under the current pose. UVs use 16
    /// texels per sprite side; color is [red, green, blue, alpha]. No model
    /// diffuse lighting is applied; `draw.light` still selects lightmap light.
    /// False for an unknown sprite or non-finite geometry. API @API:world_canvas@.
    fn world_quad(
        &self,
        draw: &mut NativeWorldDraw,
        sprite: &str,
        corners: [[f32; 3]; 4],
        uv: [f32; 4],
        color: [u8; 4],
    ) -> bool {
        draw.quads.push(WorldQuad {
            sprite: sprite.to_owned(),
            corners,
            uv,
            color,
        });
        true
    }
}
