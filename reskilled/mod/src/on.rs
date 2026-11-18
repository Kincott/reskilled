//! What each moment of the game does, over [`Game`]. The hooks in the crate root turn the game's events into these
//! calls; the tests make the same calls on a `TestHost`.

use serde_json::{Map, Value};
use skills_core::defs::Action;

use crate::game::{
    Flow, Game, HudBatch, ItemStack, NativeCommand, NativeServerPlayer, NativeReloadListener,
    NativeWorldDraw, Text,
};
use crate::server::commands::{Source, run_command};
use crate::server::enforce::{self, Actor, acting};
use crate::server::queue::{Job, queue};
use crate::{client, server};

/// A player's eye height asleep is 0.2 (1.62 standing, 0.4 swimming): below this they lie in bed.
const ASLEEP_EYE_HEIGHT: f32 = 0.3;

pub fn modify_default_components(item: &str, components: &mut Map<String, Value>) {
    server::data::note_repair_material(item, components);
}

pub fn add_server_reload_listeners(listeners: &mut Vec<NativeReloadListener>) {
    server::data::add_listeners(listeners);
}

pub fn server_reload_listener_apply(listener: &NativeReloadListener, files: &[(String, Value)]) {
    server::data::collect(listener, files);
}

pub fn server_data_loaded() {
    server::data::load();
}

pub fn player_logged_in(player: u128, name: &str) {
    server::state::logged_in(player, name);
}

pub fn player_logged_out(host: &mut dyn Game, player: u128) {
    server::enforce::on_logged_out(host, player);
    server::state::logged_out(player);
}

/// The new player is not placed yet, so the death penalty waits for the tick. Either way (a death or the End's exit)
/// the new player's modifiers are resynced in full.
pub fn player_clone(player: u128, was_death: bool) {
    server::effects::mark_full(player);
    if was_death {
        server::mechanics::respawned(player);
    }
    queue(if was_death {
        Job::ApplyDeath(player)
    } else {
        Job::SyncAttributes(player)
    });
}

pub fn net_from_client(host: &mut dyn Game, player: u128, channel: &str, data: &[u8]) {
    if let Some(message) = server::actions::decode(channel, data) {
        server::actions::handle(host, player, message);
    }
}

pub fn register_commands(commands: &mut Vec<NativeCommand>) {
    server::commands::register(commands);
}

/// Whether this mod ran the command, so no other mod and not vanilla answers it.
pub fn player_command(host: &mut dyn Game, player: &NativeServerPlayer, command: &str) -> bool {
    run_command(host, &Source::player(player), command)
}

pub fn console_command(host: &mut dyn Game, command: &str) -> bool {
    run_command(host, &Source::CONSOLE, command)
}

pub fn use_item(host: &mut dyn Game, item: &str) -> Flow {
    acted(host, |host, actor| enforce::on_use_item(host, actor, item))
}

pub fn use_item_on(host: &mut dyn Game, item: &str) -> Flow {
    acted(host, |host, actor| enforce::on_use_item_on(host, actor, item))
}

pub fn attack_entity(host: &mut dyn Game, kind: &str) -> Flow {
    let main_hand = host.held().map(|(item, _, _)| item);
    let flow = acted(host, |host, actor| {
        enforce::on_attack(host, actor, main_hand.as_deref())
    });
    if flow == Flow::Continue
        && let Some(player) = host.acting_player()
        && server::focus::rewarded(player.game_mode)
    {
        server::earning::on_attack(player.uuid, kind);
    }
    flow
}

pub fn enchant_item(player: u128) {
    server::earning::on_enchant(player);
}

pub fn destroy_block(host: &mut dyn Game, pos: [i32; 3]) -> Flow {
    let main_hand = host.held().map(|(item, _, _)| item);
    let flow = acted(host, |host, actor| {
        enforce::on_destroy(host, actor, main_hand.as_deref())
    });
    if flow == Flow::Continue
        && let Some(player) = host.acting_player()
    {
        let rewarded = server::focus::rewarded(player.game_mode);
        let placed =
            server::focus::on_break(host, player.uuid, rewarded, &player.dimension, pos);
        server::mechanics::on_break(host, player.uuid, &player.dimension, pos, placed);
        if rewarded && !placed {
            server::earning::on_break(host, player.uuid, main_hand.as_deref());
        }
    }
    flow
}

pub fn place_block(host: &mut dyn Game, pos: [i32; 3]) {
    if let Some(player) = host.acting_player() {
        server::focus::on_place(&player.dimension, pos);
        server::mechanics::on_place(host, &player.dimension, pos);
        if server::focus::rewarded(player.game_mode) {
            server::earning::on_place(player.uuid, &player.dimension, pos);
        }
    }
}

pub fn block_exp(pos: [i32; 3], experience: u32) {
    server::focus::block_xp(pos, experience);
}

pub fn living_experience_drop(host: &mut dyn Game, entity: u32, kind: &str, xp: i32) {
    server::mechanics::on_kill(host, entity, kind);
    server::focus::kill_xp(entity, xp);
}

pub fn furnace_extract(host: &mut dyn Game, player: u128, count: u32) {
    server::focus::on_smelt(host, player, count);
}

pub fn entity_tame(host: &mut dyn Game, owner: u128) {
    server::focus::on_tame(host, owner);
}

pub fn baby_entity_spawn(host: &mut dyn Game, player: u128) {
    if player != 0 {
        server::focus::on_breed(host, player);
    }
}

pub fn entity_mount(
    host: &mut dyn Game,
    entity: u32,
    kind: &str,
    vehicle: u32,
    vehicle_kind: &str,
    mounting: bool,
) -> Flow {
    let Some(actor) = enforce::rider(host, entity, kind) else {
        return Flow::Continue;
    };
    let flow = enforce::on_mount(host, &actor, vehicle_kind, mounting);
    if flow == Flow::Continue {
        queue(Job::Mount {
            player: actor.player,
            vehicle,
            mounting,
        });
    }
    flow
}

pub fn living_incoming_damage(
    entity: i32,
    damage_type: &str,
    causing: i32,
    weapon: Option<&ItemStack>,
    amount: &mut f32,
) {
    server::effects::on_damage(entity, damage_type, causing, amount);
    server::focus::hurt(entity, causing);
    server::earning::hurt(entity, causing, damage_type);
    server::mechanics::on_weapon_hit(causing, weapon, amount);
}

pub fn player_xp_change(player: u128, amount: &mut i32) {
    server::effects::on_xp(player, amount);
}

pub fn anvil_cost(player: u128, cost: &mut i32) {
    server::effects::on_anvil(player, cost);
}

pub fn loot_drops(
    host: &mut dyn Game,
    player: u128,
    dimension: &str,
    pos: [i32; 3],
    table: &str,
    drops: &mut Vec<ItemStack>,
) {
    server::mechanics::on_drops(host, player, dimension, pos, drops);
    if server::mechanics::drop_bonus_allowed(player, dimension, pos) {
        server::effects::bonus_drops(host, player, dimension, table, drops);
    }
}

pub fn interact_entity(host: &mut dyn Game, kind: &str, held: Option<&str>) -> Flow {
    acted(host, |host, actor| enforce::on_interact(host, actor, kind, held))
}

pub fn container_opened(host: &mut dyn Game, pos: Option<[i32; 3]>) -> Flow {
    let block = pos.map(|pos| host.block(pos));
    acted(host, |host, actor| {
        enforce::on_container(host, actor, block.as_deref())
    })
}

pub fn inventory_click(
    host: &mut dyn Game,
    player: u128,
    window: i32,
    slot: i32,
    button: i32,
    mode: i32,
) -> Flow {
    match enforce::listed(host, |p| p.uuid == player) {
        Some(actor) => enforce::on_inventory_click(host, &actor, window, slot, button, mode),
        None => Flow::Continue,
    }
}

pub fn player_swap_hands(host: &mut dyn Game, player: u128) -> Flow {
    match enforce::listed(host, |p| p.uuid == player) {
        Some(actor) => enforce::on_swap_hands(host, &actor),
        None => Flow::Continue,
    }
}

pub fn on_equip(host: &mut dyn Game, slot: &str, new: Option<&str>) {
    if let Some(actor) = acting(host) {
        enforce::on_equip(host, &actor, slot, new);
    }
}

pub fn net_from_server(host: &mut dyn Game, channel: &str, data: &[u8]) {
    client::cache::on_message(host, channel, data);
}

/// Each player's own tick, where Horizon reaches them: their waiting requests and the focus XP they are owed.
pub fn player_tick(host: &mut dyn Game) {
    if let Some(player) = host.acting_player() {
        server::actions::run_pending_for(host, player.uuid);
        server::rules::run_for(host, player.uuid);
        server::earning::run_for(host, player.uuid);
        server::focus::pay(host, player.uuid);
        server::mechanics::run_for(
            host,
            player.uuid,
            &player.dimension,
            player.position,
            player.health,
            usize::from(player.selected_slot),
            player.eye_height < ASLEEP_EYE_HEIGHT,
        );
    }
}

pub fn player_spawn_point_set(
    host: &mut dyn Game,
    player: u128,
    dimension: &str,
    pos: [i32; 3],
    cause: &str,
) {
    server::homes::set(host, player, dimension, pos, cause);
}

pub fn world_draw(host: &dyn Game, draw: &mut NativeWorldDraw) {
    client::areas::draw(host, draw);
}

pub fn time_skip(cause: &str) {
    server::mechanics::on_time_skip(cause);
}

pub fn player_bed_enter(player: u128) {
    server::mechanics::on_bed_enter(player);
}

pub fn player_bed_leave(player: u128) {
    server::mechanics::on_bed_leave(player);
}

pub fn explosion_detonate(host: &mut dyn Game, dimension: &str, blocks: &mut Vec<[i32; 3]>) {
    server::homes::ensure_loaded(host);
    server::mechanics::on_explosion(dimension, blocks);
}

pub fn may_spawn(dimension: &str, category: &str, pos: [i32; 3]) -> bool {
    server::mechanics::may_spawn(dimension, category, pos)
}

pub fn living_damage_pre(entity: i32, kind: &str, damage_type: &str, amount: &mut f32) {
    server::mechanics::on_damage(entity, kind, damage_type, amount);
}

pub fn server_stopped() {
    server::forget_world();
}

/// Once a tick in each game: the window's runs the client's part, the server's its own.
pub fn tick(host: &mut dyn Game) {
    if host.window() {
        client::cache::on_tick(host);
        client::anvil::on_tick(host);
    } else {
        server_tick(host);
    }
}

/// The server's part of a tick: tell clients their status, count travel, and run the queued jobs.
pub fn server_tick(host: &mut dyn Game) {
    server::state::watch_players(host);
    server::focus::watch(host);
    server::queue::run(host, server::queue::take_queued());
}

/// The window's own player never starts a use the cache knows is locked, so no shield is raised and no bow drawn
/// for show; the server refuses the use itself in `use_item` and says why.
pub fn own_use_start_locked(stack: &ItemStack) -> bool {
    client::cache::with(|cache| cache.lacks(stack, |action| action == Action::Use))
}

pub fn item_decorations(host: &dyn Game, batch: &mut HudBatch, stack: &ItemStack, x: f32, y: f32) {
    client::badge::draw_lock_badge(host, batch, stack, x, y);
}

pub fn tooltip(stack: &ItemStack, lines: &mut Vec<(Text, u32)>) {
    lines.extend(client::tooltip::requirement_lines(stack));
}

pub fn client_disconnecting() {
    client::cache::on_disconnect();
}

/// The border of a locked stack's tooltip: top and bottom, ARGB.
pub fn tooltip_border(stack: &ItemStack) -> Option<[u32; 2]> {
    client::tooltip::locked_border(stack)
}

pub fn gui_render_post(host: &dyn Game, batch: &mut HudBatch, gui_hidden: bool) {
    client::warning::draw(host, batch, gui_hidden);
}

/// The skills window and the extras drawn beside vanilla's menus.
pub fn screen_render_post(host: &dyn Game, batch: &mut HudBatch, screen: &Screen<'_>) {
    let size = [batch.width, batch.height];
    client::screen::draw(host, batch, size, screen.mouse);
    client::anvil::note_screen(screen.menu);
    client::anvil::draw(host, batch, screen.menu, screen.rect, screen.mouse);
    client::strip::draw_beside(host, batch, screen.id, screen.menu, screen.rect, screen.mouse);
}

pub fn screen_mouse_pressed(host: &dyn Game, screen: &Screen<'_>, button: i32) -> Flow {
    if client::anvil::click(host, screen.menu, screen.rect, screen.mouse, button) == Flow::Cancel {
        return Flow::Cancel;
    }
    let Some(size) = host.client_state().map(|state| state.gui_size) else {
        return Flow::Continue;
    };
    client::screen::click(host, size, screen.mouse, button)
}

pub fn screen_mouse_scrolled(host: &dyn Game, scroll_y: f64) -> Flow {
    client::screen::scroll(host, scroll_y)
}

pub fn key(host: &mut dyn Game, key: &str, pressed: bool) {
    client::keys::on_key(host, key, pressed);
}

/// The screen a frame or a click is about: what the old `ScreenView` carried.
pub struct Screen<'a> {
    pub id: &'a str,
    pub menu: Option<&'a str>,
    pub rect: [f32; 4],
    pub mouse: [f32; 2],
}

/// Runs an enforcement check for the acting player; with no acting player there is nothing to check.
fn acted(host: &mut dyn Game, decide: impl FnOnce(&mut dyn Game, &Actor) -> Flow) -> Flow {
    match acting(host) {
        Some(actor) => decide(host, &actor),
        None => Flow::Continue,
    }
}

