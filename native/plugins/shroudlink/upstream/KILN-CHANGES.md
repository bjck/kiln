# Kiln changes to shroudlink

`upstream/` is [bjck/shroudlink](https://github.com/bjck/shroudlink) v0.9.0 plus its component tables for game build
27235125 (commit `821210f`, MIT, `LICENSE`; before: v0.8.0, commit `bfeebd07`):
the crates `server`, `common`, `link` and `sdk` from its `mod/` workspace, and its `Cargo.lock`. Every change is
marked `kiln:` in the code. Without the cargo feature `kiln` the server crate builds as upstream's
`steam_api64.dll` proxy again; `../build.sh` builds it with `--features kiln` as `kiln-shroudlink.dll`.

| File | Change |
|---|---|
| `server/src/kiln.rs` | new (Kiln's own, MIT): `kiln_plugin_early` (EML data mods to kiln-eml), `kiln_plugin_main`/`on_ready` (profile mod list, step aside, start), log mirror, `kiln/state/shroudlink.json`, host tests |
| `server/Cargo.toml` | feature `kiln` |
| `server/build.rs` | with `kiln`, the Steam stubs are not exported |
| `server/src/lib.rs` | with `kiln`: no `DirectInput8Create`/crash-handler exports, no steam proxy, no start from `DllMain`, Kiln's crash handler kept; `init` split into `start(load_mods)` returning whether this copy claimed the process |
| `server/src/plugins.rs` | the loader reads several roots (folders or single DLLs) with a chosen shadow folder (`load_from`); `OUTCOMES` records each DLL's result; `touch_for_test` searches the roots |
| `common/src/log.rs` | `set_sink`: every line also goes to Kiln's log |
| `common/src/scan.rs` | `find` falls back to `.text` as the exe file holds it when the live code no longer matches (another hook, e.g. Kiln.Gameplay's on the event dispatcher, already replaced the prologue), so shroudlink's hook chains onto it |

Review corrections (all integration changes, marked `kiln:`; upstream runtime callbacks and game APIs unchanged):

| File | Change |
|---|---|
| `server/src/kiln.rs` | Validate API and info sizes before accessing full structs or writing fields; require ABI/service versions and required non-null slots. EML requests and accepts the v1 prefix, including larger v2 tables. Lock mod paths through reading/copying, reject traversal/aliases/reparse points from the authorized root down, compare final handle paths, and apply the same discovery policy to DLLs and EML folders. Core detection also requires shroudlink's own strings; export names alone are ambiguous. ABI, EML, path, proxy-identity and existing-detour regression tests. |
| `server/src/plugins.rs` | With `kiln`, validate sources again on hot reload, keep paths locked while copying, check the shadow root before cleanup/writes, exclusively create new shadow files, restrict dependency search, and catch native initialization faults without unloading possibly active modules. Shadow-overwrite/link and SEH regression tests. Non-Kiln loading retains upstream's copy/load behavior. |
| `server/Cargo.toml`, `server/build.rs` | Compile the Kiln-only SEH bridge in `../../src/guard.c` using the already pinned `cc` build dependency. The workspace lock lists that dependency. |
| `common/src/scan.rs`, `common/src/file_scan.rs` | Bound and validate the exe-file fallback's PE headers, architecture, executable `.text` identity, section table and raw data; reject empty patterns. The new parser and malformed/truncated-file tests can also run directly with `rustc --test` without Windows. |

Launcher server sync (marked `kiln:`):

| File | Change |
|---|---|
| `server/src/kiln.rs` | `roots` also takes the direct subfolders of `shroudlink_mods/` (`mod_folders`: not hidden, not an EML folder, no links), where the launcher's server sync puts each mod (`shroudlink_mods/<id>/`). Discovery keeps the outermost listed root as its path-check boundary; the running loader retains checked directory handles for its automatic dropin root from before discovery until process exit, preventing root/ancestor replacement between discovery, copying and hot reload while allowing DLL updates. Handles use `OwnedHandle` for ownership and cross-thread transfer. Discovery deduplicates DLLs by volume/file identity and exact contents, including hard links and separately copied/renamed DLLs, with the first profile/dropin occurrence winning. Content comparisons hold checked paths and use bounded buffers for equal-sized files; distinct DLLs sharing a filename remain separate. Profile order, then sorted flat DLLs, then sorted subfolders and their DLLs determine load order. Overlapping-root/copy/hard-link, directory-pinning/update and replaced-dropin-root regression tests. Upstream's own core still reads only `shroudlink_mods/*.dll`. |

Own loader and drop-ins (dev.22, marked `kiln:`):

| File | Change |
|---|---|
| `server/src/kiln.rs` | With an active profile `shroudlink_mods/` is read only with drop-ins on for shroudlink (`"dropins": true` or a list naming `shroudlink`), whether or not the profile lists shroudlink mods (before, a profile without a `mods.shroudlink` list read it too). While standing aside (a real core runs, or another core claimed the process), `kiln/state/shroudlink.json` lists every enabled profile entry: `own-loader` when its DLL is a file directly in `shroudlink_mods/` (the only place upstream's core reads), else `not-loaded` with the reason, and each `not-loaded` entry is logged at WARN. Host test `standing_aside_reports_profile_entries_truthfully`. |

The step-aside hint (dev.30, marked `kiln:`):

| File | Change |
|---|---|
| `server/src/kiln.rs` | `aside_entry` names the core file `real_core_in_process` found in the `not-loaded` reason, and `shroudlink.json` carries that path in `corePath`. Advice names that file, including a core under `kiln/chain/`, and keeps the client addon for its MODS tab. With none known (another core claimed the process), the reason lists possible names. Host test `standing_aside_reports_profile_entries_truthfully`. |

The chest-name scan (0.2.0-dev.29.19, marked `kiln:`; a player's report: with the assistants mod on, a busy area
stuttered at every scan on a 4-thread CPU with the page file on a hard drive):

| File | Change |
|---|---|
| `server/src/names.rs` | A scan reads only the pages in the working set (`K32QueryWorkingSetEx` per 1 MiB chunk): a record on a skipped page stays as the scan before saw it (`keep_skipped`; such a page was not written since it was paged out), and the scan no longer pages the game's memory back in. The background thread runs in `THREAD_MODE_BACKGROUND_BEGIN` and rests 4 ms after each 4 ms of work; a scan the game thread waits for (`lookup_fresh`) does not rest. The log line says what a scan read and skipped and how many records it kept. Host tests `ranges_and_runs`, `records_on_skipped_pages_are_kept`, `a_scan_finds_a_record_in_this_process`. |

The chest-name index, steady state (0.2.0-dev.29.22, marked `kiln:`; the same player on 29.21: with nearly all of the
game's 5.9 GB of private memory resident, each background scan read all of it in 90-155 s with its rests, the next began
15 s after it ended, so it never stopped, and an unknown key ran the whole sweep on the game thread):

| File | Change |
|---|---|
| `server/src/names.rs` | No sweep on a timer. A name key is the FNV-1a 64 of its text, so a record whose text hashes to its key stays in the index for good (`known`); a renamed object carries a new key. A sweep runs only for a key that is asked for and not known (`lookup_known` / `lookup_fresh` -> `want`): first a warm sweep of the 4 MiB windows around the records found before, then (background) a whole sweep that reads the allocations that held records first and stops when the asked keys are found. Asked whole sweeps start at least 30 s, and at least the last whole sweep's duration, after it ended (`ask_gap`); a key a whole sweep missed is not asked for again for 5-30 min (`miss_retry`). The game thread runs at most a 32 MiB warm sweep (before: the whole sweep). Periodic sweeps only while the name component is not known by its type hash (4x the last duration, doubled per quiet sweep, 30 s to 30 min, a quarter of a core); asked sweeps half a core. Records whose text does not hash to their key keep upstream's address rules and are re-read every 15 s (`verify`). One log line per sweep (kind, read, skipped, kept, stopped early). Host tests `schedule_sweeps_only_when_asked_or_learning_and_never_back_to_back`, `unknown_keys_are_asked_for_once_and_a_missed_one_waits`, `merge_keeps_hashed_names_for_good_and_counts_new_ones`, `name_keys_are_fnv1a_64_of_the_text`, `warm_and_asked_sweeps_read_near_known_records_first`, `benchmark_whole_against_warm_sweep` (512 MiB synthetic heap: whole sweep 108 ms, warm 44 us, asked 256 us under Wine). |
| `server/src/game_api.rs` | The `CustomPlayerString` component's index is found once by its type hash (`components::index_of`, `0x0e699564`), so the index needs no sweep to learn it (the learning path stays as the fallback and turns periodic sweeps on). With `kiln`, a named object's text comes from kiln.items `container_name` first (the game's string table, no sweep), accepted only when its FNV-1a 64 is the object's key; the index answers when Kiln cannot (no service, feature off, not the tick thread). An unknown key from `name_known` is handed to the index (`lookup_known`). |
| `server/src/kiln.rs` | `container_name`: kiln.items v3 table up to `container_name`; logs once which source answers chest names. |
| `server/src/plugins.rs`, `server/src/lib.rs` | `LoadLibraryW` and `proxy` imported only without `kiln` (no unused-import warnings in the Kiln build). |

Staleness: a name Kiln reads is current at every ask. From the index: a known key's text never changes; a new or
renamed object's key is found at the ask when its record lies near known ones, else by the background within
`ask_gap` (30 s, or the last whole sweep's duration) plus the time an early-stopping sweep takes to reach it.

Game update 27054986 (server 2026-12-01, 0.2.0-dev.32.4, marked `kiln:`; the plugin read `ItemInfo.flags` at a
compiled-in +0x5d8, which on server 27054986 is `fitToItemModelBoundingBox`, and its inventory-context constructor
signature no longer matched, so world_context and with it items were off):

| File | Change |
|---|---|
| `server/src/kiln.rs` | `KilnApi.constant` declared; `item_flags` reads `keen::ItemInfo.flags` for the running build from Kiln's sigdb (`items/item.flags`, captured from the game's own HasPIDE test in its give function: +0x5d8 on server 26430253 / client 26430625, +0x5dc on server 27054986). The capture must agree with this build's reflected 4-byte `ItemInfo.flags` and fit inside its reflected ItemInfo size (`kiln.types` v1, checked service prefix). Missing, unresolved, stale, wrong-width or out-of-bounds metadata: an error, never a guessed offset. Host tests `item_flags_come_from_kiln_s_sigdb_per_build`, `item_flags_outside_the_actual_item_info_are_refused` and `item_flags_reflection_uses_the_checked_types_service_prefix`. |
| `server/src/items.rs` | `install` first requires the inventory feature (give/remove also call its `events::game()` helpers), then resolves the two functions and the flags offset once at start; `plain` reads `HasPIDE` at that offset (`no_pide`). Without the offset the feature is off with the reason, and give/remove say once why they refuse. Host test `has_pide_is_read_where_the_build_keeps_the_flags` (both layouts). Without `kiln`: upstream's +0x5d8. |
| `server/src/lib.rs` | items starts after world_context (`items::install`); without world_context or the flags offset it is off with the reason (before: on, and every call created or removed nothing). |
| `server/src/hooks.rs` | `ALTERNATIVES`: other builds' code of a hook point, tried in order when its own signature is not found (`find_point`). `init_ctx` has server 27054986's constructor (the same stores reordered; context size, +0xb0 flags and the +0x118 inline buffer unchanged). Host tests `init_ctx_is_found_on_both_server_builds`, `alternatives_belong_to_known_hook_points_and_never_to_a_build_s_other_code`. |

Checked against both server builds' reflection and code (dev32 out/game-update-27054986/gu-shroudlink/): every other
compiled-in layout is unchanged on 27054986: ItemInfo itemId +0 / maxStackSize +0x14, ItemStack (12 bytes), the
inventory context's words 0/1/3/0x1d and +0xb0, InventorySetup +0x53, SlotSelection (216 bytes; equipment +0,
actionbar pages +0xa0, item in hand +0xa8), the ECS entity record and archetype tables, the component hashes, transforms
(+0x18 orientation), TeleportCount, ImpactVariable (0x18, +0xe), the impact VM fields, the event queues, the context
descriptor (0xf0 bytes read) and the SDK's `GameEvent::known` offsets. Apart from `ItemInfo.flags` (read by quick
stack, area deposit, give and take), the functions shroudlink hooks or calls differ only in addresses, in the order of
the same stores (world system, context constructor and builder) or in fields shroudlink never reads (the event
scheduler's program table, the running impact program's context).

Hook points from Kiln's sigdb, inventory fields from kiln.types (0.2.0-dev.32.16, marked `kiln:`; Kiln's build
compiled in the 14 hook point signatures, the `init_ctx` alternative and two inventory component offsets, so a game
update that moved one needed a new plugin build):

| File | Change |
|---|---|
| `server/src/hooks.rs` | `HookPoint.signature`, `ALTERNATIVES` and `find_point` are upstream's standalone build's only (`#[cfg(not(feature = "kiln"))]`). Kiln's build asks Kiln's sigdb for each hook point by name, `shroudlink/<name>` (`sigdb/symbols/server.d/shroudlink.json`: each one's signature, unchanged, then its alternatives, in the order `find_point` tried them; shared with the client for the singleplayer host). A name the running build's sigdb does not resolve is that hook point's reason (`<name>: Kiln's sigdb has no shroudlink/<name> on this game build`) and turns off its feature alone, as a missing signature did. The self-test's `break <name>` is unchanged. Host test `kiln_hook_points_are_sigdb_names_and_a_lost_one_turns_off_its_feature_alone`; upstream's two `init_ctx` tests run without `kiln`. |
| `server/src/kiln.rs` | `KilnApi.symbol` declared; `symbol(name)`: the address Kiln's sigdb resolved for this build, or an error naming it. `inventory_layout`: `keen::ecs::InventorySetup.isInitialized` (1 byte) and `keen::ecs::SlotSelection.actionbarEntityIds` (8 bytes) from kiln.types (`field_layout`, which `item_flags` now uses too), each inside its reflected type; missing, of another size or outside: an error. Host tests `symbols_come_from_kiln_s_sigdb_and_a_missing_one_is_an_error_naming_it`, `inventory_fields_come_from_kiln_types_per_build`. |
| `server/src/game.rs` | `Layout`: where `inventory_setup`, `is_player` and `player_reserved` read `isInitialized` (+0x53) and the two actionbar pages (+0xa0); `Game::resolve` takes it from `kiln::inventory_layout` (without it the inventory feature is off with the reason). Without `kiln`: upstream's +0x53 / +0xa0. |

Sigdb resolves against the exe file, so a function another mod (or Kiln) already hooked in memory is found as before
(`Module::find`'s file fallback); one difference: when a hook point's own signature and an alternative both match one
place each, at different addresses, sigdb resolves neither (shroudlink took the own one). On the 7 builds Kiln has
exes of, every hook point resolves where the signatures found it (`../tests/shroudlink_hooks_sigdb_test.py`).

The enclosing workspace enables `Win32_Storage_FileSystem` and `Win32_Security` for those checked handles.
`../build.sh --test` also includes the common crate's tests. `../src/guard.c` and `../tests/nearby/` are Kiln's own
integration code/tests outside the vendored crates.

Update to 0.9.0 (commit `821210f`, marked `kiln:`). The four crates were three-way merged (base `bfeebd07`, Kiln's
copy, `821210f`): 10 files merged cleanly, 8 are new, 5 needed a hand merge. 0.9.0 adds HostApi v9-v15: attributes, loot
boosts, extra updrafts, death guards, component fields by name, `raise_event` (Ascension's), `player_account` and
`pay_items`.

| File | Change |
|---|---|
| `server/src/kiln_unported.rs` | new (Kiln's own, MIT): what Kiln's build leaves out for now, attributes, loot, movement, death, component fields by name and `raise_event`. Upstream binds them with byte patterns, struct offsets and `component_fields.tsv` compiled in; Kiln's build takes game values from sigdb/kiln.types only. Their HostApi entries answer as upstream's do with the feature off (false, 0, nothing written), so 0.9.0 mods load; `FEATURES`/`REASON` turn the four features off in `shroudlink.json` and `shroudlink_hooks.txt`. Host test `left_out_features_answer_like_upstream_with_the_feature_off`. |
| `server/src/lib.rs` | `attributes`, `death`, `fields`, `loot`, `movement` are `#[cfg(not(feature = "kiln"))]`; Kiln's build uses `kiln_unported`'s modules under the same names and skips their `install`. `start` sets upstream's new `CORE_READY` (export `shroudlink_core_ready`, for the addon in singleplayer) before returning. |
| `server/src/hooks.rs` | 0.9.0's seven hook points (`attr_lookup`, `attr_set_u32`, `attr_set_f32`, `loot_slot`, `loot_gen_init`, `death_system`, `glider`) with their signatures for upstream's standalone build only, like the others. Kiln's build does not ask the sigdb for a left-out feature's hook point: it is off with `kiln_unported::REASON`. Upstream's new `init_ctx` signature (build 27094742) is not taken: Kiln's standalone build keeps the old one and its `ALTERNATIVES`, and Kiln's build resolves `shroudlink/init_ctx` from the sigdb as before. |
| `server/src/game_events.rs` | `raise_event`'s queue (`RAISED`, `append_raised`, the real `api_raise_event`) only without `kiln`; Kiln's build has an `api_raise_event` that refuses, as upstream does before its dispatch hook is installed. Its writes into the game's event queue records carry `kiln-game-value` annotations (standalone build only). |
| `server/src/selftest.rs` | Kiln's build skips the attribute, loot boost and field-by-name checks with `kiln_unported::REASON`. |
| `server/src/items.rs`, `server/src/game.rs` | Upstream moved `ItemInfo.flags` to +0x5dc (build 27094742); Kiln's build keeps reading it from the sigdb (`items/item.flags`), the standalone build uses upstream's new `ITEM_FLAGS`. Upstream's new `pay` (HostApi v14) checks the item with `plain` at the flags offset `install` resolved, as give does. |
| `common/src/scan.rs` | Upstream split `find` into `find_all` (several copies of a template); Kiln's empty-pattern check and exe-file fallback stay in `find`, the pattern parser is shared (`pattern_bytes`). |
| `common/Cargo.toml`, `common/src/lib.rs`, `server/Cargo.toml` | feature `kiln` in the common crate (the server's `kiln` turns it on): common's `movement` (the extra-updraft rule, layouts compiled in) only without it. |
| `../../../../tools/gate/game_values.tsv` | whole-file `kept` rows for the left-out modules (`#[cfg(not(feature = "kiln"))]`, not in kiln-shroudlink.dll). |

Not updated: the client-menu bridge recipe (`../client-bridge`) still anchors on 0.8.0's client source, and Kiln's
addon test harness follows that source too.

Updating: three-way merge the four crates of the new tag into `upstream/` (base: the commit named above), keep the
`kiln:` changes, keep compiled-in game values out of Kiln's build (`python3 -I tools/gate/game_values.py
native/plugins/shroudlink`), bump `version` in `../Cargo.toml` and `cargo update --workspace`, then run
`../build.sh --test` and the lab self-test (docs/kiln/engines/shroudlink.md).
