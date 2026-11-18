//! [`Game`] over a client hook's `ClientHost`. Drawing hooks hand the host over shared, input and tick hooks
//! mutable; the rules only call the mutating methods from the latter, since those take `&mut dyn Game`.

use mod_api::{
    ClientHost, DrawContext, PayloadId, PlayerRef, SoundPlay, SoundSource, WorldDrawContext,
};

use super::server::{config_dir, read_stack};
use super::*;

enum Host<'a> {
    Shared(&'a dyn ClientHost),
    Mut(&'a mut dyn ClientHost),
}

pub struct ClientGame<'a> {
    host: Host<'a>,
    /// The GUI's size in GUI pixels, when the hook draws.
    gui_size: Option<[f32; 2]>,
}

impl<'a> ClientGame<'a> {
    pub fn shared(host: &'a dyn ClientHost, gui_size: Option<[f32; 2]>) -> Self {
        Self {
            host: Host::Shared(host),
            gui_size,
        }
    }

    pub fn new(host: &'a mut dyn ClientHost) -> Self {
        Self {
            host: Host::Mut(host),
            gui_size: None,
        }
    }

    fn host(&self) -> &dyn ClientHost {
        match &self.host {
            Host::Shared(host) => *host,
            Host::Mut(host) => &**host,
        }
    }

    fn host_mut(&mut self) -> Option<&mut dyn ClientHost> {
        match &mut self.host {
            Host::Shared(_) => {
                log::warn!("reskilled: a client hook with a shared host asked for a change");
                None
            }
            Host::Mut(host) => Some(&mut **host),
        }
    }

    fn me(&self) -> Option<PlayerRef> {
        self.host().local_player()
    }

    fn read(&self, stack: mod_api::ItemStack) -> ItemStack {
        read_stack(self.host(), stack)
    }
}

impl Game for ClientGame<'_> {
    fn attachment_holds(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<bool> {
        let host = self.host_mut().ok_or(AttachmentError::Decode)?;
        AttachmentStore::holds(host, holder, namespace, name)
    }
    fn attachment_decoded(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<AttachmentValue>> {
        let host = self.host_mut().ok_or(AttachmentError::Decode)?;
        AttachmentStore::decoded(host, holder, namespace, name)
    }
    fn attachment_saved(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<Option<Compound>> {
        let host = self.host_mut().ok_or(AttachmentError::Decode)?;
        AttachmentStore::saved(host, holder, namespace, name)
    }
    fn attachment_store(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        value: AttachmentValue,
        form: AttachmentForm,
    ) -> AttachmentResult<()> {
        let host = self.host_mut().ok_or(AttachmentError::Decode)?;
        AttachmentStore::store(host, holder, namespace, name, value, form)
    }
    fn attachment_discard(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
        sync: bool,
    ) -> AttachmentResult<()> {
        let host = self.host_mut().ok_or(AttachmentError::Decode)?;
        AttachmentStore::discard(host, holder, namespace, name, sync)
    }
    fn attachment_queue_sync(
        &mut self,
        holder: Holder,
        namespace: &str,
        name: &str,
    ) -> AttachmentResult<()> {
        let host = self.host_mut().ok_or(AttachmentError::Decode)?;
        AttachmentStore::queue_sync(host, holder, namespace, name)
    }

    fn window(&self) -> bool {
        true
    }

    fn playing(&self) -> bool {
        self.host().playing()
    }

    fn client_state(&self) -> Option<NativeClientState> {
        let host = self.host();
        Some(NativeClientState {
            focused: host.window_focused(),
            gui_size: self.gui_size.unwrap_or([0.0, 0.0]),
            logged_in: host.local_player().is_some(),
            eye_position: host.camera().map(|camera| camera.position),
            screen: if host.playing() {
                NativeScreenKind::Playing
            } else {
                NativeScreenKind::Other
            },
            ..NativeClientState::default()
        })
    }

    fn dimension(&self) -> String {
        let host = self.host();
        self.me()
            .and_then(|me| me.dimension(host))
            .map(|d| d.to_string())
            .unwrap_or_default()
    }

    fn text_width(&self, text: &str) -> f32 {
        self.host()
            .text_width(&Text::literal(text))
            .map_or(0.0, |width| width as f32)
    }

    fn mod_key(&self, mod_id: &str, name: &str, default: &str) -> String {
        self.host()
            .mod_key(mod_id, name)
            .map_or_else(|| default.to_owned(), |(key, _)| key)
    }

    fn has_shift_down(&self) -> bool {
        self.host().modifiers().shift()
    }

    fn has_control_down(&self) -> bool {
        self.host().modifiers().control()
    }

    fn mod_screen(&self) -> Option<&str> {
        self.host().mod_screen()
    }

    fn mod_screen_open(&mut self, mod_id: &str) -> bool {
        self.host_mut()
            .is_some_and(|host| host.mod_screen_open(mod_id))
    }

    fn mod_screen_close(&mut self, mod_id: &str) {
        if let Some(host) = self.host_mut() {
            host.mod_screen_close(mod_id);
        }
    }

    fn play_local_sound(
        &mut self,
        sound: &str,
        at: [f64; 3],
        volume: f32,
        pitch: f32,
        delay: i32,
    ) -> bool {
        let mut play = SoundPlay::at(sound, SoundSource::Master, at);
        play.volume = volume;
        play.pitch = pitch;
        self.host()
            .play_local_sound(&play, delay.max(0) as u32)
            .is_some()
    }

    fn net_send_to_server(&mut self, channel: &str, data: &[u8]) -> Result<(), String> {
        let host = self.host_mut().ok_or("no client host to send with")?;
        host.send_payload_to_server(
            &PayloadId(channel.to_owned()),
            mod_api::PayloadBytes(data.to_vec()),
        )
        .map(|_| ())
        .map_err(|e| format!("{e:?}"))
    }

    fn menu_stacks(&mut self) -> Option<Vec<Option<ItemStack>>> {
        let host = self.host();
        let menu = self.me()?.container_menu(host)?;
        let count = menu.slot_count(host)?;
        Some(
            (0..count)
                .map(|slot| menu.slot(host, slot).flatten().map(|s| self.read(s)))
                .collect(),
        )
    }

    fn own_inventory(&mut self) -> Option<Vec<Option<ItemStack>>> {
        let host = self.host();
        let slots = self.me()?.inventory_slots(host)?;
        let mut out = vec![None; 36];
        for (index, stack) in slots {
            if let Some(cell) = out.get_mut(index as usize) {
                *cell = Some(self.read(stack));
            }
        }
        Some(out)
    }

    fn config_dir(&self) -> Result<std::path::PathBuf, String> {
        config_dir(self.host().instance_dir())
    }
}

/// The GUI's size at the last frame drawn, for hooks that have no frame (clicks and scrolls).
static GUI_SIZE: std::sync::Mutex<Option<[f32; 2]>> = std::sync::Mutex::new(None);

/// The GUI's size in GUI pixels, outside a draw: the last frame's.
pub fn gui_size(_host: &dyn ClientHost) -> Option<[f32; 2]> {
    *GUI_SIZE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Draws what the rules recorded onto the game's frame.
pub fn play(host: &dyn ClientHost, draw: &mut dyn DrawContext, batch: &HudBatch) {
    *GUI_SIZE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(draw.size());
    for op in &batch.ops {
        match op {
            DrawOp::Fill { rect, argb } => draw.fill(*rect, *argb),
            DrawOp::Quad { points, argb } => draw.quad(*points, *argb),
            DrawOp::Text {
                text,
                at,
                rgb,
                shadow,
            } => draw.text(text, *at, 0xFF00_0000 | rgb, *shadow),
            DrawOp::Item { item, at, size } => {
                let key = mod_api::Identifier::parse(item)
                    .ok()
                    .and_then(|id| host.item_key(&id));
                if let Some(key) = key {
                    let _ = draw.item(key, *at, *size);
                }
            }
            DrawOp::Sprite { name, src, dst } => {
                let _ = draw.sprite(name, *src, *dst, None);
            }
            DrawOp::NineSlice {
                sprite,
                rect,
                color,
            } => draw.gui_nine_slice(sprite, *rect, *color),
            DrawOp::MenuBackground { rect, in_world } => {
                draw.draw_menu_background(*rect, *in_world)
            }
            DrawOp::Tooltip { lines, at } => {
                let _ = draw.gui_tooltip(lines, *at);
            }
        }
    }
}

/// Draws the world quads the rules recorded: their corners come relative to the camera, their colour as RGBA.
pub fn play_world(draw: &mut dyn WorldDrawContext, world: &NativeWorldDraw) {
    let camera = world.camera;
    let quads: Vec<mod_api::WorldQuad> = world
        .quads
        .iter()
        .map(|quad| {
            let corners = quad
                .corners
                .map(|c| [0, 1, 2].map(|i| f64::from(c[i]) + camera[i]));
            let [r, g, b, a] = quad.color;
            let argb = u32::from_be_bytes([a, r, g, b]);
            mod_api::WorldQuad::new(corners, argb, mod_api::WorldDepth::Tested)
        })
        .collect();
    if let Err(error) = draw.quads(&quads) {
        log::warn!("Reskilled could not draw its areas: {error:?}");
    }
}
