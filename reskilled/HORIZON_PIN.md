# Horizon pin

Reskilled builds on one exact Horizon build: the SDK of that build's Nightly. `reskilled/mod/horizon-mod.toml`'s
`[native]` table is the source of truth; `cargo horizon-mod update` moves it, and any `cargo horizon-mod` command
fetches the SDK into `reskilled/mod/.horizon/sdk/` (not committed).

| What | Value |
|---|---|
| Horizon build | `0b14f8acfd97fa2c750e42795249dcc981178ca4` |
| Release | Nightly `2026-11-18 · 0b14f8a`, SDK release `sdk-0b14f8acfd97fa2c750e42795249dcc981178ca4` |
| Minecraft version | 26.3 |
| horizon-mixins commit | `e59da9094f0c2fdda6c627fe9eff22dec6a906f0` (`crates/horizon-mod-package/src/mixins_tool.rs`, `REV`) |
| Launcher | 0.2.70 or newer: the first to load the `.hmod` format of Horizon's mod API merge |
| Rust | 1.99.1, the toolchain the launcher compiles native mods with (the SDK's `sdk.json`, `toolchain`) |
| Registry crates | serde 1.0.229, serde_json 1.0.151 and log 0.4.34, the SDK's own versions; thiserror 2.0.21 (`reskilled/mod/Cargo.lock`) |

## Before this pin

Reskilled 0.1.0 was built on Nightly `9f42064` (2026-11-13), before Horizon's mod API merge (2026-11-15) retired
the separate content mod and native bundle (`.hnmod`). 0.2.0 is the same mod on the new API: the rules still call
the game through their own `Game` trait (`reskilled/mod/src/game`), answered over the new `ServerHost` and
`ClientHost`.

## Hooks the new API moved

| Before the merge | Now |
|---|---|
| `destroy_block`, `block_exp` | `break_block` (its `exp_to_drop`) |
| `place_block` | `entity_place` |
| `use_item`, `use_item_on` | `right_click_item`, `right_click_block` |
| `interact_entity` | `entity_interact_specific` |
| `prepare_anvil` | `anvil_update` (`xp_cost`) |
| `living_incoming_damage_v2` | `living_incoming_damage` (its `weapon`) |
| `player_tick`, `tick` | `player_tick_post`, `server_tick` and `client_tick_post` |
| `player_spawn_point_set` | `player_set_spawn` |
| `tooltip`, `tooltip_color` | `item_tooltip`, `render_tooltip_texture` |
| `world_submit` | `render_level_stage` (world-space quads) |
| `key` | `input_key`, with the open key a registered key mapping |
| `perform_command`, `perform_console_command` | `run_mod_command` |
| `net_from_client`, `net_from_server` | registered payloads (`reskilled:act`, `reskilled:defs`, `reskilled:msg`) |
| `server_reload_listener_apply`, `server_data_loaded` | one reload listener per data folder, then `reskilled:load` |

Two have no counterpart yet: `item_decorations` is now a per-item part only, so locked items show no padlock on
their icon (their tooltip still says what they need); and there is no hook for clicks in vanilla's own inventory, so
`on_equip` takes a locked piece back off instead of the click being refused.
