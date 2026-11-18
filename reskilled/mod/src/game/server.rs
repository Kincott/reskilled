//! [`Game`] over a server hook's `ServerHost`: the acting player, when the hook has one, answers `acting_player`.

use mod_api::{
    ActiveEffect, GameMode, Identifier, ItemStack as RealStack, PayloadId, PlayerRef, ServerHost,
};

use super::*;

pub struct ServerGame<'a> {
    pub host: &'a mut dyn ServerHost,
    /// The player whose action the hook is about, as the old API's swapped-in player; the game's acting player
    /// when the hook names none.
    pub acting: Option<u128>,
    /// A command's player source: what the rules tell them goes back as the command's feedback.
    pub command_source: Option<u128>,
}

impl<'a> ServerGame<'a> {
    pub fn new(host: &'a mut dyn ServerHost, acting: Option<u128>) -> Self {
        let acting = acting.or_else(|| host.players().acting_player().map(|p| p.uuid()));
        Self {
            host,
            acting,
            command_source: None,
        }
    }

    fn player(&self, uuid: u128) -> Option<PlayerRef> {
        self.host.player(uuid)
    }

    fn native_player(&self, player: PlayerRef) -> Option<NativeServerPlayer> {
        let host: &dyn mod_api::Host = &*self.host;
        let entity = player.entity();
        let living = host.living(entity);
        let experience = player.experience(host);
        Some(NativeServerPlayer {
            uuid: player.uuid(),
            name: player.name(host)?,
            permission: player.permission_level(host).unwrap_or(0),
            dimension: player
                .dimension(host)
                .map(|d| d.to_string())
                .unwrap_or_default(),
            position: entity.position(host)?,
            game_mode: match player.game_mode(host) {
                Some(GameMode::Creative) => 1,
                Some(GameMode::Adventure) => 2,
                Some(GameMode::Spectator) => 3,
                _ => 0,
            },
            health: living.and_then(|l| l.health(host)).unwrap_or(0.0),
            entity_id: entity.id() as i32,
            xp_level: experience.as_ref().map_or(0, |e| e.level),
            xp_progress: experience.as_ref().map_or(0.0, |e| e.progress),
            flying: player.abilities(host).is_some_and(|a| a.flying),
            eye_height: entity.eye_height(host).unwrap_or(1.62) as f32,
            selected_slot: player.selected_slot(host).unwrap_or(0) as u8,
        })
    }

    /// The game's stack as the rules read it.
    pub fn read(&self, stack: RealStack) -> ItemStack {
        read_stack(&*self.host, stack)
    }

    /// The rules' stack as the game takes it: the one it was read from, at its count, or a new one of its item.
    pub fn write(&self, stack: ItemStack) -> Option<RealStack> {
        write_stack(&*self.host, stack)
    }
}

/// The game's stack as the rules read it: id, count, damage and enchantments, the stack itself kept beside them.
pub fn read_stack(host: &dyn mod_api::Host, stack: RealStack) -> ItemStack {
    let enchantments = stack
        .to_nbt(host)
        .and_then(|nbt| enchantments_of(&nbt))
        .unwrap_or_default();
    ItemStack {
        item: stack.item().id(host).into(),
        count: stack.count(),
        damage: stack.damage(),
        enchantments,
        real: Some(stack),
    }
}

pub fn write_stack(host: &dyn mod_api::Host, stack: ItemStack) -> Option<RealStack> {
    if stack.is_empty() {
        return None;
    }
    if let Some(mut real) = stack.real {
        real.set_count(stack.count).ok()?;
        return Some(real);
    }
    let key = host.item_key(&Identifier::parse(&stack.item).ok()?)?;
    let mut real = RealStack::new(key, stack.count)?;
    if stack.damage > 0 {
        real.set_damage(stack.damage);
    }
    Some(real)
}

/// `components."minecraft:enchantments"` of a stack's saved form: id to level.
fn enchantments_of(nbt: &Compound) -> Option<Vec<(String, u32)>> {
    let Tag::Compound(components) = nbt.get(&"components".into())? else {
        return None;
    };
    let Tag::Compound(enchantments) = components.get(&"minecraft:enchantments".into())? else {
        return None;
    };
    // Saved either as the map itself or, with a tooltip flag, under `levels`.
    let levels = match enchantments.get(&"levels".into()) {
        Some(Tag::Compound(levels)) => levels,
        _ => enchantments,
    };
    Some(
        levels
            .iter()
            .filter_map(|(id, level)| Some((id.to_string().ok()?, tag_int(level)? as u32)))
            .collect(),
    )
}

fn tag_int(tag: &Tag) -> Option<i64> {
    match tag {
        Tag::Byte(v) => Some(i64::from(*v)),
        Tag::Short(v) => Some(i64::from(*v)),
        Tag::Int(v) => Some(i64::from(*v)),
        Tag::Long(v) => Some(*v),
        _ => None,
    }
}

impl Game for ServerGame<'_> {
    fn attachment_holds(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<bool> {
        AttachmentStore::holds(&mut *self.host, holder, namespace, name)
    }
    fn attachment_decoded(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<AttachmentValue>> {
        AttachmentStore::decoded(&mut *self.host, holder, namespace, name)
    }
    fn attachment_saved(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<Compound>> {
        AttachmentStore::saved(&mut *self.host, holder, namespace, name)
    }
    fn attachment_store(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        value: AttachmentValue,
        form: AttachmentForm,
    ) -> AttachmentResult<()> {
        AttachmentStore::store(&mut *self.host, holder, namespace, name, value, form)
    }
    fn attachment_discard(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        sync: bool,
    ) -> AttachmentResult<()> {
        AttachmentStore::discard(&mut *self.host, holder, namespace, name, sync)
    }
    fn attachment_queue_sync(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<()> {
        AttachmentStore::queue_sync(&mut *self.host, holder, namespace, name)
    }

    fn window(&self) -> bool {
        false
    }

    fn server_players(&self) -> Vec<NativeServerPlayer> {
        self.host
            .players()
            .server_players()
            .into_iter()
            .filter_map(|p| self.native_player(p))
            .collect()
    }

    fn acting_player(&self) -> Option<NativeServerPlayer> {
        self.native_player(self.player(self.acting?)?)
    }

    fn player_permission(&self, player: u128) -> Option<u8> {
        self.player(player)?.permission_level(&*self.host)
    }

    fn tell(&mut self, uuid: u128, line: Text) -> bool {
        if self.command_source == Some(uuid) {
            return self.host.commands().feedback(line).is_ok();
        }
        self.player(uuid)
            .is_some_and(|p| p.tell(self.host, line).unwrap_or(false))
    }

    fn action_bar(&mut self, uuid: u128, line: Text) -> bool {
        self.player(uuid)
            .is_some_and(|p| p.action_bar(self.host, line).unwrap_or(false))
    }

    fn feedback(&mut self, line: Text) {
        let _ = self.host.commands().feedback(line);
    }

    fn run_command(&mut self, line: &str) -> bool {
        self.host.commands().run_command(line)
    }

    fn run_command_captured(&mut self, line: &str) -> NativeCommandResult {
        let result = self.host.commands().run_command_with_output(line);
        NativeCommandResult {
            ran: result.success,
            result: i32::from(result.success),
            output: result.feedback.into_iter().map(Text::literal).collect(),
        }
    }

    fn give_experience(&mut self, uuid: u128, points: u32) -> bool {
        self.player(uuid)
            .is_some_and(|p| p.give_experience_points(self.host, points))
    }

    fn give_levels(&mut self, uuid: u128, levels: i32) -> bool {
        self.player(uuid)
            .is_some_and(|p| p.give_levels(self.host, levels))
    }

    fn held(&self) -> Option<(String, u32, bool)> {
        let stack = self.held_stack(self.acting?)?;
        let plain = stack.enchantments.is_empty() && stack.damage == 0;
        Some((stack.item.to_string(), stack.count, plain))
    }

    fn held_stack(&self, uuid: u128) -> Option<ItemStack> {
        self.player_equipment(uuid, EquipmentSlot::MainHand)
    }

    fn player_equipment(&self, uuid: u128, slot: EquipmentSlot) -> Option<ItemStack> {
        let host: &dyn mod_api::Host = &*self.host;
        let living = host.living(self.player(uuid)?.entity())?;
        living.equipment(host, slot).map(|s| self.read(s))
    }

    fn player_stacks(&self, uuid: u128) -> Option<Vec<Option<ItemStack>>> {
        let host: &dyn mod_api::Host = &*self.host;
        let slots = self.player(uuid)?.inventory_slots(host)?;
        let mut out = vec![None; 36];
        for (index, stack) in slots {
            if let Some(cell) = out.get_mut(index as usize) {
                *cell = Some(self.read(stack));
            }
        }
        Some(out)
    }

    fn set_inventory_slot_typed(
        &mut self,
        uuid: u128,
        kind: NativeInventoryKind,
        slot: usize,
        expected: Option<&ItemStack>,
        new: Option<ItemStack>,
    ) -> Result<Option<ItemStack>, NativeInventoryError> {
        let player = self.player(uuid).ok_or(NativeInventoryError::NotOnline)?;
        let host: &dyn mod_api::Host = &*self.host;
        let current = match kind {
            NativeInventoryKind::Player => player.inventory_slots(host),
            NativeInventoryKind::Ender => player.ender_chest(host),
            _ => return Err(NativeInventoryError::NoSuchSlot),
        }
        .ok_or(NativeInventoryError::NotOnline)?
        .into_iter()
        .find(|(index, _)| *index as usize == slot)
        .map(|(_, stack)| self.read(stack));
        if current.as_ref() != expected {
            return Err(NativeInventoryError::StackChanged);
        }
        let new = new.and_then(|s| self.write(s));
        let written = match kind {
            NativeInventoryKind::Player => player.set_inventory_slot(self.host, slot as u32, new),
            _ => player.set_ender_chest_slot(self.host, slot as u32, new),
        };
        written
            .map(|()| current)
            .map_err(|e| NativeInventoryError::Refused(format!("{e:?}")))
    }

    fn set_player_status(
        &mut self,
        uuid: u128,
        health: Option<f32>,
        food: Option<(i32, f32, f32)>,
        xp: Option<(i32, f32, i32)>,
    ) -> bool {
        let Some(player) = self.player(uuid) else {
            return false;
        };
        let mut ok = true;
        if let Some(health) = health {
            let living = self.host.living(player.entity());
            ok &= living.is_some_and(|l| l.set_health(self.host, health));
        }
        if let Some((level, saturation, exhaustion)) = food {
            ok &= player.set_food_level(self.host, level);
            ok &= player.set_saturation(self.host, saturation);
            ok &= player.set_exhaustion(self.host, exhaustion);
        }
        if let Some((level, _progress, total)) = xp {
            ok &= player.set_experience_levels(self.host, level);
            ok &= player.set_experience_points(self.host, total);
        }
        ok
    }

    fn effects(&self, uuid: u128) -> Option<Vec<NativeEffect>> {
        let host: &dyn mod_api::Host = &*self.host;
        let living = host.living(self.player(uuid)?.entity())?;
        Some(
            living
                .effects(host)?
                .iter()
                .map(|e| NativeEffect {
                    id: e.id.id(host),
                    amplifier: e.amplifier.clamp(0, 255) as u8,
                    duration: e.duration,
                    ambient: e.ambient,
                    particles: e.visible,
                })
                .collect(),
        )
    }

    fn add_effect(&mut self, uuid: u128, effect: &NativeEffect) -> bool {
        let (Some(player), Some(key)) = (self.player(uuid), self.host.effect_key(&effect.id))
        else {
            return false;
        };
        let Some(living) = self.host.living(player.entity()) else {
            return false;
        };
        let active = ActiveEffect::new(
            key,
            effect.duration,
            i32::from(effect.amplifier),
            effect.ambient,
            effect.particles,
            effect.particles,
        );
        living.add_effect(self.host, &active)
    }

    fn remove_effect(&mut self, uuid: u128, id: &str) -> bool {
        let (Some(player), Some(key)) = (self.player(uuid), self.host.effect_key(id)) else {
            return false;
        };
        self.host
            .living(player.entity())
            .is_some_and(|l| l.remove_effect(self.host, key))
    }

    fn attribute(&mut self, uuid: u128, attribute: &str) -> Option<(f64, f64)> {
        let host: &dyn mod_api::Host = &*self.host;
        let living = host.living(self.player(uuid)?.entity())?;
        Some((
            living.attribute_base(host, attribute)?,
            living.attribute_value(host, attribute)?,
        ))
    }

    fn net_send_to_player(
        &mut self,
        player: u128,
        channel: &str,
        data: &[u8],
    ) -> Result<(), String> {
        let target = self.player(player).ok_or("not online")?;
        target
            .send_payload(
                self.host,
                &PayloadId(channel.to_owned()),
                mod_api::PayloadBytes(data.to_vec()),
            )
            .map(|_| ())
            .map_err(|e| format!("{e:?}"))
    }

    fn entity(&self, id: u32) -> Option<EntityRef> {
        self.host.entity(id).map(|e| EntityRef::new(e.id() as i32))
    }

    fn entity_position(&self, entity: EntityRef) -> Option<[f64; 3]> {
        self.host.entity(entity.id as u32)?.position(&*self.host)
    }

    fn entity_uuid(&mut self, entity: EntityRef) -> Option<u128> {
        self.host.entity(entity.id as u32)?.uuid(self.host)
    }

    fn entity_level(&self, entity: EntityRef) -> Option<LevelRef> {
        let host: &dyn mod_api::Host = &*self.host;
        let level = host.entity(entity.id as u32)?.level(host)?;
        Some(LevelRef::new(&level.dimension().id(host)?))
    }

    fn level(&self, dimension: &str) -> Option<LevelRef> {
        self.host.level(dimension).map(|_| LevelRef::new(dimension))
    }

    fn level_block(&self, level: LevelRef, pos: [i32; 3]) -> Option<String> {
        let host: &dyn mod_api::Host = &*self.host;
        let key = host.level(level.dimension())?.block(host, pos)?;
        Some(key.id(host))
    }

    fn level_block_property(&self, level: LevelRef, pos: [i32; 3], key: &str) -> Option<String> {
        let host: &dyn mod_api::Host = &*self.host;
        host.level(level.dimension())?
            .block_property(host, pos, key)
    }

    fn block(&self, pos: [i32; 3]) -> String {
        let dimension = self
            .acting_player()
            .map_or_else(|| "minecraft:overworld".to_owned(), |p| p.dimension);
        self.level_block(LevelRef::new(&dimension), pos)
            .unwrap_or_else(|| "minecraft:air".to_owned())
    }

    fn summon(&mut self, dimension: &str, kind: &str, pos: [f64; 3], nbt: Compound) -> Option<u32> {
        self.host.summon(dimension, kind, pos, nbt)
    }

    fn set_item_entity(&mut self, _dimension: &str, id: u32, stack: ItemStack) -> bool {
        let Some(entity) = self.host.entity(id) else {
            return false;
        };
        let Some(item) = self.host.item_entity(entity) else {
            return false;
        };
        match self.write(stack) {
            Some(real) => item.set_stack(self.host, real).unwrap_or(false),
            None => entity.discard(self.host),
        }
    }

    fn remove_entity(&mut self, _dimension: &str, id: u32) -> bool {
        self.host.entity(id).is_some_and(|e| e.discard(self.host))
    }

    fn max_stack_size(&self, item: &str) -> Option<u32> {
        let key = self.host.item_key(&Identifier::parse(item).ok()?)?;
        self.host.max_stack_size(key)
    }

    fn item_from_snbt(&self, snbt: &str) -> Option<ItemStack> {
        self.host.item_from_snbt(snbt).map(|s| self.read(s))
    }

    fn server_item_in_tag(
        &self,
        stack: &ItemStack,
        tag: &str,
    ) -> Result<bool, NativeBlockReadError> {
        let real = match &stack.real {
            Some(real) => real.clone(),
            None => self
                .write(stack.clone())
                .ok_or(NativeBlockReadError::InvalidState)?,
        };
        let tags = self.host.tags();
        let tag = Identifier::parse(tag).map_err(|_| NativeBlockReadError::InvalidState)?;
        let key = tags
            .key(&tag)
            .ok_or(NativeBlockReadError::TagsUnavailable)?;
        tags.is_in_tag(real.item(), key)
            .ok_or(NativeBlockReadError::TagsUnavailable)
    }

    fn block_name_in_tag(&self, block: &str, tag: &str) -> Result<bool, NativeBlockReadError> {
        let key = self
            .host
            .block_key(block)
            .ok_or(NativeBlockReadError::InvalidState)?;
        self.host
            .block_in_tag(key, tag)
            .ok_or(NativeBlockReadError::TagsUnavailable)
    }

    fn default_state(&self, block: &str) -> Option<BlockStateId> {
        let key = self.host.block_key(block)?;
        self.host.block_state_default(key).map(BlockStateId::of)
    }

    fn set_block(
        &mut self,
        dimension: &str,
        pos: [i32; 3],
        state: BlockStateId,
        flags: i32,
    ) -> bool {
        let Some(level) = self.host.level(dimension) else {
            return false;
        };
        let Some(state) = state.state() else {
            return false;
        };
        level
            .set_block(self.host, pos, state, update_flags(flags))
            .unwrap_or(false)
    }

    fn set_block_property(&mut self, pos: [i32; 3], key: &str, value: &str) -> bool {
        self.host.set_block_property(pos, key, value)
    }

    fn level_random(&mut self, dimension: &str) -> Option<LegacyRandom> {
        self.host.level(dimension)?.random(&*self.host)
    }

    fn set_level_random(&mut self, dimension: &str, random: LegacyRandom) -> bool {
        self.host
            .level(dimension)
            .is_some_and(|level| level.set_random(self.host, random))
    }

    fn config_dir(&self) -> Result<std::path::PathBuf, String> {
        config_dir(self.host.instance_dir())
    }
}

/// Vanilla's `Block.UPDATE_*` bits as the new API names them.
fn update_flags(flags: i32) -> mod_api::BlockUpdateFlags {
    use mod_api::BlockUpdateFlags as F;
    [
        (1, F::NEIGHBORS),
        (2, F::CLIENTS),
        (4, F::INVISIBLE),
        (16, F::KNOWN_SHAPE),
        (32, F::SUPPRESS_DROPS),
    ]
    .into_iter()
    .filter(|(bit, _)| flags & bit != 0)
    .fold(F::NONE, |all, (_, flag)| all | flag)
}

/// The game's `config` folder, made when missing.
pub fn config_dir(instance: std::path::PathBuf) -> Result<std::path::PathBuf, String> {
    let dir = instance.join("config");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}
