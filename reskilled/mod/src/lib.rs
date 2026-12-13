//! The native mod: the launcher compiles this crate against the pinned game and calls its hooks. Each hook turns the
//! game's event into a call of `on`, over the `Game` adapter (`game::server` or `game::client`).
// The new API's `Text` is a full component tree, so every `Result<_, Text>` the rules return is "large".
#![allow(clippy::result_large_err, clippy::large_enum_variant)]
use std::sync::Arc;

use mod_api::command::{CommandArgumentValue, CommandInvocation, CommandSource};
use mod_api::{
    AddServerReloadListenersEvent, AnvilUpdateEvent, AttackEntityEvent, BabyEntitySpawnEvent,
    BreakBlockEvent, ClientDisconnectingEvent, ClientHost, ClientTickPostEvent,
    ContainerOpenedEvent, EnchantItemEvent, EntityInteractSpecificEvent, EntityMountEvent,
    EntityPlaceEvent, EntityTameEvent, ExplosionDetonateEvent, FileToIdConverter, Flow,
    FurnaceExtractEvent, GuiRenderPostEvent, Hooks, Host, HostSide, IPayloadContext,
    IPayloadHandler, Identifier, InputKeyEvent, InteractionResult, ItemTooltipEvent, KeyAction,
    KeyRegistration, LevelRandomHost, LivingDamagePreEvent, LivingEntityUseItemStartEvent,
    LivingExperienceDropEvent, LivingIncomingDamageEvent, LootDropsEvent,
    ModifyDefaultComponentsEvent, OnEquipEvent, PayloadBytes, PayloadHandleError, PayloadId,
    PlayerBedEnterEvent, PlayerBedLeaveEvent, PlayerCloneEvent, PlayerLoggedInEvent,
    PlayerLoggedOutEvent, PlayerSetSpawnEvent, PlayerSwapHandsEvent, PlayerTickPostEvent,
    PlayerXpChangeEvent, PotentialSpawnsEvent, RegisterCommandsEvent, Registrar,
    RegistrationContext, ReloadApply, ReloadResourceError, RenderLevelStage, RenderLevelStageEvent,
    RenderTooltipTextureEvent, RightClickBlockEvent, RightClickItemEvent, RunModCommandEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent,
    ServerHost, ServerReloadContext, ServerReloadListener, ServerStoppedEvent, ServerTickEvent,
    ServerTickPhase, TimeSkipEvent,
};

mod client;
pub mod game;
pub mod integration;
pub use integration::{has_perk, may_equip, may_use_ability, may_wear, skill_level};
mod on;
mod server;
#[cfg(test)]
mod test_host;
mod text;

use game::client::ClientGame;
use game::server::{ServerGame, read_stack};
use game::{Game, HudBatch, ItemStack, NativeCommand, NativeReloadListener, NativeWorldDraw};

/// The mod's id: its namespace, and the id of its screen.
pub(crate) const MOD_ID: &str = "reskilled";
/// Server to client: definition chunks.
pub(crate) const DEFS_CHANNEL: &str = "reskilled:defs";
/// Server to client: every other message (`ToClient`).
pub(crate) const MSG_CHANNEL: &str = "reskilled:msg";
/// Client to server: requests (`ToServer`).
pub(crate) const ACT_CHANNEL: &str = "reskilled:act";
/// The largest message the mod sends, in bytes.
pub(crate) const MAX_MESSAGE_BYTES: usize = 30_000;
/// The version both sides' channels must share.
const CHANNEL_VERSION: &str = "1";
/// The listener that runs after every data folder's: it builds the definitions from what they collected.
const LOAD_LISTENER: &str = "reskilled:load";
/// A folder no pack fills, for the load listener's converter.
const LOAD_LISTENER_FOLDER: &str = "reskilled/load";

#[derive(Default)]
pub(crate) struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        game::modlog::install();
        {
            let mut payloads = r.payload_handlers();
            let mut registrar = payloads.registrar(CHANNEL_VERSION);
            registrar.play_to_server(PayloadId(ACT_CHANNEL.to_owned()), Arc::new(FromClient));
            registrar.play_to_client(PayloadId(DEFS_CHANNEL.to_owned()), None);
            registrar.play_to_client(PayloadId(MSG_CHANNEL.to_owned()), None);
        }
        {
            let mut client = r.client_payload_handlers();
            for channel in [DEFS_CHANNEL, MSG_CHANNEL] {
                client.register(
                    &PayloadId(channel.to_owned()),
                    Arc::new(FromServer(channel)),
                );
            }
        }
        r.register_key_mapping(KeyRegistration::new(
            client::keys::OPEN_KEY,
            client::keys::DEFAULT_OPEN_KEY,
        ));
    }

    fn modify_default_components(
        &self,
        _context: &dyn mod_api::DataLoadContext,
        event: &mut ModifyDefaultComponentsEvent<'_>,
    ) {
        // The game's map is its own build of serde_json, which this crate's is not (a registry copy keeps its own
        // identity): read the one component the rules need as text, and parse it with the mod's own.
        let mut components = serde_json::Map::new();
        for (key, value) in event.components.iter() {
            if key == server::data::REPAIRABLE
                && let Ok(value) = serde_json::from_str(&value.to_string())
            {
                components.insert(key.clone(), value);
            }
        }
        on::modify_default_components(event.item, &mut components);
    }

    fn add_server_reload_listeners(
        &self,
        _host: &dyn Host,
        event: &mut AddServerReloadListenersEvent<'_>,
    ) {
        let mut folders = Vec::new();
        on::add_server_reload_listeners(&mut folders);
        let mut added = Vec::new();
        for listener in folders {
            let (Ok(id), Ok(converter)) = (
                Identifier::parse(&listener.id),
                FileToIdConverter::json(&listener.folder),
            ) else {
                log::warn!(
                    "Reskilled could not read the data folder {}",
                    listener.folder
                );
                continue;
            };
            match event
                .listeners
                .add_listener(id.clone(), converter, Arc::new(Folder(listener)))
            {
                Ok(()) => {
                    log::info!("Reskilled reads data folder {id}");
                    added.push(id)
                }
                Err(error) => log::warn!("Reskilled could not add a data listener: {error:?}"),
            }
        }
        // One listener after every folder's builds the definitions, as the old data-loaded hook did.
        let (Ok(load), Ok(converter)) = (
            Identifier::parse(LOAD_LISTENER),
            FileToIdConverter::json(LOAD_LISTENER_FOLDER),
        ) else {
            return;
        };
        match event
            .listeners
            .add_listener(load.clone(), converter, Arc::new(Load))
        {
            Ok(()) => {
                for folder in added {
                    if let Err(error) = event.listeners.add_dependency(folder, load.clone()) {
                        log::warn!("Reskilled could not order its data load: {error:?}");
                    }
                }
            }
            Err(error) => log::warn!("Reskilled could not add its data load: {error:?}"),
        }
    }

    fn player_logged_in(&self, _host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        on::player_logged_in(event.player, event.name);
    }

    fn player_logged_out(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        on::player_logged_out(&mut ServerGame::new(host, Some(event.player)), event.player);
    }

    fn player_clone(&self, _host: &mut dyn ServerHost, event: &mut PlayerCloneEvent<'_>) {
        on::player_clone(event.player, event.was_death);
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        let mut commands = Vec::new();
        on::register_commands(&mut commands);
        event
            .commands
            .extend(commands.into_iter().map(|c: NativeCommand| {
                if c.level == 0 {
                    mod_api::Command::new(&c.usage)
                } else {
                    mod_api::Command::op(&c.usage, c.level)
                }
            }));
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let line = command_line(&*host, event.command);
        let ran = match event.source {
            CommandSource::Player { player, .. } => {
                let uuid = player.uuid();
                let mut game = ServerGame::new(host, Some(uuid));
                // The command's own source hears its answers through feedback, as vanilla's do.
                game.command_source = Some(uuid);
                match game.acting_player() {
                    Some(native) => on::player_command(&mut game, &native, &line),
                    None => false,
                }
            }
            _ => on::console_command(&mut ServerGame::new(host, None), &line),
        };
        if ran { Flow::Cancel } else { Flow::Continue }
    }

    fn right_click_item(&self, host: HostSide, event: &mut RightClickItemEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        let mut game = ServerGame::new(host, Some(event.click.player));
        let item = game.read(event.click.stack.clone()).item;
        refuse(on::use_item(&mut game, &item), event.cancellation_result)
    }

    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = host else {
            return Flow::Continue;
        };
        let click = event.click;
        let mut game = ServerGame::new(host, Some(click.player));
        let item = click
            .stack
            .map(|s| game.read(s.clone()).item.to_string())
            .unwrap_or_default();
        refuse(on::use_item_on(&mut game, &item), event.cancellation_result)
    }

    fn attack_entity(&self, host: &mut dyn ServerHost, event: &mut AttackEntityEvent<'_>) -> Flow {
        on::attack_entity(&mut ServerGame::new(host, None), event.kind)
    }

    fn enchant_item(&self, _host: &mut dyn ServerHost, event: &mut EnchantItemEvent<'_>) {
        on::enchant_item(event.player);
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        if let Some(xp) = *event.exp_to_drop {
            on::block_exp(event.pos, xp);
        }
        on::destroy_block(&mut ServerGame::new(host, None), event.pos)
    }

    fn entity_place(&self, host: &mut dyn ServerHost, event: &mut EntityPlaceEvent) -> Flow {
        let mut game = ServerGame::new(host, None);
        let by_player = event.placer.is_some_and(|placer| {
            game.host
                .players()
                .acting_player()
                .is_some_and(|p| p.entity() == placer)
        });
        if by_player {
            on::place_block(&mut game, [event.pos.x, event.pos.y, event.pos.z]);
        }
        Flow::Continue
    }

    fn living_experience_drop(
        &self,
        host: &mut dyn ServerHost,
        event: &mut LivingExperienceDropEvent<'_>,
    ) -> Flow {
        on::living_experience_drop(
            &mut ServerGame::new(host, None),
            event.entity,
            event.kind,
            event.amount,
        );
        Flow::Continue
    }

    fn furnace_extract(&self, host: &mut dyn ServerHost, event: &mut FurnaceExtractEvent<'_>) {
        on::furnace_extract(
            &mut ServerGame::new(host, Some(event.player)),
            event.player,
            event.count,
        );
    }

    fn entity_tame(&self, host: &mut dyn ServerHost, event: &mut EntityTameEvent<'_>) {
        if let Some(owner) = event.owner {
            on::entity_tame(&mut ServerGame::new(host, Some(owner)), owner);
        }
    }

    fn baby_entity_spawn(
        &self,
        host: &mut dyn ServerHost,
        event: &mut BabyEntitySpawnEvent<'_>,
    ) -> Flow {
        if let Some(player) = event.player {
            on::baby_entity_spawn(&mut ServerGame::new(host, Some(player)), player);
        }
        Flow::Continue
    }

    fn entity_mount(&self, host: &mut dyn ServerHost, event: &mut EntityMountEvent<'_>) -> Flow {
        on::entity_mount(
            &mut ServerGame::new(host, None),
            event.entity,
            event.kind,
            event.vehicle,
            event.vehicle_kind,
            event.mounting,
        )
    }

    fn living_incoming_damage(
        &self,
        _level: &mut dyn LevelRandomHost,
        event: &mut LivingIncomingDamageEvent<'_>,
    ) -> Flow {
        let weapon = event.weapon.map(|stack| ItemStack {
            real: Some(stack.clone()),
            ..ItemStack::default()
        });
        let mut amount = event.container.new_damage();
        on::living_incoming_damage(
            event.entity,
            event.source.damage_type,
            event.source.causing,
            weapon.as_ref(),
            &mut amount,
        );
        event.container.set_new_damage(amount);
        Flow::Continue
    }

    fn player_xp_change(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut PlayerXpChangeEvent<'_>,
    ) -> Flow {
        on::player_xp_change(event.player, &mut event.amount);
        Flow::Continue
    }

    fn anvil_update(&self, host: HostSide, event: &mut AnvilUpdateEvent<'_>) -> Flow {
        if matches!(host, HostSide::Server(_)) {
            on::anvil_cost(event.player, &mut event.update.xp_cost);
        }
        Flow::Continue
    }

    fn loot_drops(&self, host: &mut dyn ServerHost, event: &mut LootDropsEvent<'_>) {
        let context = event.context;
        let (Some(player), Some((pos, _))) = (context.player, context.block) else {
            return;
        };
        let mut game = ServerGame::new(host, Some(player));
        let mut drops: Vec<ItemStack> = event.drops.drain(..).map(|s| game.read(s)).collect();
        on::loot_drops(
            &mut game,
            player,
            context.dimension,
            pos,
            context.table,
            &mut drops,
        );
        event
            .drops
            .extend(drops.into_iter().filter_map(|s| game.write(s)));
    }

    fn entity_interact_specific(
        &self,
        host: &mut dyn ServerHost,
        event: &mut EntityInteractSpecificEvent<'_>,
    ) -> Flow {
        let mut game = ServerGame::new(host, None);
        let held = event.stack.map(|s| game.read(s.clone()).item.to_string());
        on::interact_entity(&mut game, event.kind, held.as_deref())
    }

    fn container_opened(
        &self,
        host: &mut dyn ServerHost,
        event: &mut ContainerOpenedEvent<'_>,
    ) -> Flow {
        on::container_opened(&mut ServerGame::new(host, Some(event.player)), event.pos)
    }

    fn player_swap_hands(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerSwapHandsEvent<'_>,
    ) -> Flow {
        on::player_swap_hands(&mut ServerGame::new(host, Some(event.player)), event.player)
    }

    /// A locked piece that goes on comes back off, and the player hears why (`enforce::on_equip`).
    fn on_equip(&self, host: &mut dyn ServerHost, event: &mut OnEquipEvent<'_>) {
        let mut game = ServerGame::new(host, None);
        let new = event.new.map(|s| game.read(s.clone()).item.to_string());
        on::on_equip(&mut game, event.slot, new.as_deref());
    }

    fn player_tick_post(&self, host: HostSide, event: &mut PlayerTickPostEvent) {
        if let HostSide::Server(host) = host {
            on::player_tick(&mut ServerGame::new(host, Some(event.player.uuid())));
        }
    }

    fn player_set_spawn(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerSetSpawnEvent<'_>,
    ) -> Flow {
        if let Some(pos) = event.pos {
            let cause = if event.forced { "forced" } else { "bed" };
            on::player_spawn_point_set(
                &mut ServerGame::new(host, Some(event.player)),
                event.player,
                event.dimension,
                pos,
                cause,
            );
        }
        Flow::Continue
    }

    fn render_level_stage(&self, host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
        if event.stage != RenderLevelStage::AfterTranslucentBlocks {
            return;
        }
        let mut draw = NativeWorldDraw {
            camera: event.view.camera,
            quads: Vec::new(),
        };
        on::world_draw(&ClientGame::shared(host, None), &mut draw);
        game::client::play_world(event.draw, &draw);
    }

    fn time_skip(&self, _host: &mut dyn ServerHost, event: &mut TimeSkipEvent<'_>) -> Flow {
        on::time_skip(event.cause);
        Flow::Continue
    }

    fn player_bed_enter(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut PlayerBedEnterEvent<'_>,
    ) -> Flow {
        on::player_bed_enter(event.player);
        Flow::Continue
    }

    fn player_bed_leave(&self, _host: &mut dyn ServerHost, event: &mut PlayerBedLeaveEvent<'_>) {
        on::player_bed_leave(event.player);
    }

    fn explosion_detonate(
        &self,
        host: &mut dyn ServerHost,
        event: &mut ExplosionDetonateEvent<'_>,
    ) {
        on::explosion_detonate(
            &mut ServerGame::new(host, None),
            event.dimension,
            event.blocks,
        );
    }

    fn potential_spawns(&self, _host: &dyn Host, event: &mut PotentialSpawnsEvent<'_>) -> Flow {
        if on::may_spawn(event.dimension, event.category, event.pos) {
            Flow::Continue
        } else {
            Flow::Cancel
        }
    }

    fn living_damage_pre(
        &self,
        _level: &mut dyn LevelRandomHost,
        event: &mut LivingDamagePreEvent<'_>,
    ) {
        let mut amount = event.container.new_damage();
        on::living_damage_pre(
            event.entity,
            event.kind,
            event.source.damage_type,
            &mut amount,
        );
        event.container.set_new_damage(amount);
    }

    fn server_stopped(&self, _host: &mut dyn ServerHost, _event: &mut ServerStoppedEvent) {
        on::server_stopped();
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            on::server_tick(&mut ServerGame::new(host, None));
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        on::tick(&mut ClientGame::new(host));
    }

    /// The window's own player never starts a use the cache knows is locked, so no shield is raised and no bow
    /// drawn for show; the server refuses the use itself in `use_item` and says why.
    fn living_entity_use_item_start(
        &self,
        host: HostSide,
        event: &mut LivingEntityUseItemStartEvent<'_>,
    ) -> Flow {
        let HostSide::Client(host) = host else {
            return Flow::Continue;
        };
        let own = host
            .local_player()
            .is_some_and(|me| event.entity == Some(me.entity().id() as i32));
        if own && on::own_use_start_locked(&read_stack(&*host, event.stack.clone())) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        on::tooltip(&read_stack(host, event.stack.clone()), event.lines);
    }

    fn client_disconnecting(&self, _host: &dyn ClientHost, _event: &mut ClientDisconnectingEvent) {
        on::client_disconnecting();
    }

    fn render_tooltip_texture(
        &self,
        host: &dyn ClientHost,
        event: &mut RenderTooltipTextureEvent<'_>,
    ) {
        let Some(stack) = event.stack else {
            return;
        };
        if let Some([top, bottom]) = on::tooltip_border(&read_stack(host, stack.clone())) {
            event.border_top = top;
            event.border_bottom = bottom;
        }
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        let size = event.batch.size();
        let mut batch = HudBatch::new([size[0] as u32, size[1] as u32]);
        on::gui_render_post(
            &ClientGame::shared(host, Some(size)),
            &mut batch,
            event.gui_hidden,
        );
        game::client::play(host, event.batch, &batch);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        let size = event.draw.size();
        let mut batch = HudBatch::new([size[0] as u32, size[1] as u32]);
        let screen = screen_of(event.screen);
        on::screen_render_post(&ClientGame::shared(host, Some(size)), &mut batch, &screen);
        game::client::play(host, event.draw, &batch);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        let screen = screen_of(event.screen);
        on::screen_mouse_pressed(
            &ClientGame::shared(host, game::client::gui_size(host)),
            &screen,
            event.button,
        )
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        on::screen_mouse_scrolled(
            &ClientGame::shared(host, game::client::gui_size(host)),
            event.scroll[1],
        )
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        let pressed = event.action == KeyAction::Press;
        on::key(&mut ClientGame::new(host), event.key, pressed);
    }
}

fn screen_of<'a>(screen: &'a mod_api::ScreenView<'a>) -> on::Screen<'a> {
    on::Screen {
        id: screen.id,
        menu: screen.menu,
        rect: screen.rect,
        mouse: screen.mouse,
    }
}

/// A refused use ends as vanilla's `InteractionResult.FAIL`, so neither the item nor the block acts.
fn refuse(flow: Flow, result: &mut InteractionResult) -> Flow {
    if flow == Flow::Cancel {
        *result = InteractionResult::Fail;
    }
    flow
}

/// The command as typed: its literals, then its arguments (every usage of `/skills` puts the literals first).
fn command_line(host: &dyn Host, command: &CommandInvocation) -> String {
    let mut words: Vec<String> = command.literals.clone();
    for argument in &command.arguments {
        words.push(match &argument.value {
            CommandArgumentValue::String(s) => s.clone(),
            CommandArgumentValue::Integer(i) => i.to_string(),
            CommandArgumentValue::Number(n) => n.to_string(),
            CommandArgumentValue::Boolean(b) => b.to_string(),
            CommandArgumentValue::Player(player) => player.name(host).unwrap_or_default(),
            _ => String::new(),
        });
    }
    words.join(" ")
}

/// One of the mod's data folders: its files, by id, handed to `on` when the reload applies.
struct Folder(NativeReloadListener);

impl ServerReloadListener for Folder {
    fn prepare(
        &self,
        context: &ServerReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let mut files = Vec::new();
        for id in context.list() {
            let Some(bytes) = context.read(id) else {
                continue;
            };
            match serde_json::from_slice(bytes) {
                Ok(json) => files.push((id.to_string(), json)),
                Err(error) => log::warn!("Reskilled skipped {id}: {error}"),
            }
        }
        log::info!("Reskilled found {} files in {}", files.len(), self.0.folder);
        let listener = self.0.clone();
        Ok(<dyn ReloadApply>::new(move || {
            on::server_reload_listener_apply(&listener, &files);
        }))
    }
}

/// Runs after every folder's listener: builds the definitions from what they collected.
struct Load;

impl ServerReloadListener for Load {
    fn prepare(
        &self,
        _context: &ServerReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        Ok(<dyn ReloadApply>::new(on::server_data_loaded))
    }
}

/// The client's requests, on the server's main thread.
struct FromClient;

impl IPayloadHandler for FromClient {
    fn handle(
        &self,
        payload: PayloadBytes,
        context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let Ok(player) = context.player() else {
            return Ok(());
        };
        if let Ok(host) = context.server_host() {
            let uuid = player.uuid();
            on::net_from_client(
                &mut ServerGame::new(host, Some(uuid)),
                uuid,
                ACT_CHANNEL,
                &payload.0,
            );
        }
        Ok(())
    }
}

/// The server's messages on one channel, on the client's main thread.
struct FromServer(&'static str);

impl IPayloadHandler for FromServer {
    fn handle(
        &self,
        payload: PayloadBytes,
        context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        if let Ok(host) = context.client_host() {
            on::net_from_server(&mut ClientGame::new(host), self.0, &payload.0);
        }
        Ok(())
    }
}
