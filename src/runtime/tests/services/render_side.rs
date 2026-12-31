use minimap_core::structs::draw::{DrawCommand, TextureGrant, TextureOp};
use minimap_core::structs::input::{KeyPhase, KeyResult, KeybindAction, KeybindInput};
use minimap_core::structs::settings::{SettingValue, SettingWrite};
use minimap_runtime::services::{ExportService, Runtime};
use minimap_ui::testing::HarnessEvent;

use crate::support::{Painted, SyntheticWorld};

const CENTRE: (f32, f32) = SyntheticWorld::CENTRE;

fn frame(world: &mut SyntheticWorld, runtime: &Runtime, cursor: (f32, f32), left: bool, right: bool) {
    world.paint(runtime, cursor, left, right, &[]);
}

// a frame with `events` for the world map's layer, then one with none
fn events(world: &mut SyntheticWorld, runtime: &Runtime, events: &[HarnessEvent]) {
    world.paint(runtime, CENTRE, false, false, events);
    world.paint(runtime, CENTRE, false, false, &[]);
}

// a key pressed and released on the world map's layer
fn key(world: &mut SyntheticWorld, runtime: &Runtime, code: i32, ctrl: bool) {
    let down = HarnessEvent::Key { code, down: true, ctrl, shift: false };
    let up = HarnessEvent::Key { code, down: false, ctrl, shift: false };
    events(world, runtime, &[down, up]);
}

fn type_text(world: &mut SyntheticWorld, runtime: &Runtime, text: &str) {
    let typed: Vec<HarnessEvent> = text.chars().map(HarnessEvent::Text).collect();
    events(world, runtime, &typed);
}

fn region_uploads(frame: &Painted) -> usize {
    frame.textures.iter().filter(|op| matches!(op, TextureOp::Upload { tex, .. } if *tex > 1)).count()
}

fn click(world: &mut SyntheticWorld, runtime: &Runtime, cursor: (f32, f32), right: bool) {
    frame(world, runtime, cursor, !right, right);
    frame(world, runtime, cursor, false, false);
}

// a right click at the screen centre, then a left click on the menu row named `item`
fn menu_pick(world: &mut SyntheticWorld, runtime: &Runtime, item: &str) {
    open_menu(world, runtime, CENTRE);
    click_text(world, runtime, item);
}

// a right click at `at`, then frames until the menu is laid out
fn open_menu(world: &mut SyntheticWorld, runtime: &Runtime, at: (f32, f32)) {
    click(world, runtime, at, true);
    frame(world, runtime, at, false, false);
    frame(world, runtime, at, false, false);
}

fn bind(runtime: &Runtime, action: KeybindAction, mouse_grabbed: bool) -> KeyResult {
    runtime.keybind(KeybindInput { action, phase: KeyPhase::Pressed, mouse_grabbed })
}

fn draws_text(frame: &Painted, text: &str) -> bool {
    frame.mesh.draws_text(text)
}

// the hover value of a block, as the info rows show it
fn block(x: i32, z: i32) -> String {
    format!("X {x}  Z {z}")
}

// the centre of the last text that is exactly `text` in the last frame; panels are drawn after the
// map, so a list row wins over a marker label with the same name
fn text_at(world: &SyntheticWorld, text: &str) -> (f32, f32) {
    let mesh = &world.frame.mesh;
    let found = mesh.text_rects.iter().rev().find(|t| mesh.text_of(t) == text);
    let rect = found.map(|t| t.rect).unwrap_or_else(|| panic!("{text} in {:?}", texts(&world.frame)));
    ((rect[0] + rect[2]) * 0.5, (rect[1] + rect[3]) * 0.5)
}

// moves the cursor onto a text, so the UI sees it hovered, clicks it, then draws two frames with
// the cursor on the map: a panel that opens is laid out unseen in its first frame
fn click_text(world: &mut SyntheticWorld, runtime: &Runtime, text: &str) {
    let at = text_at(world, text);
    frame(world, runtime, at, false, false);
    click(world, runtime, at, false);
    frame(world, runtime, CENTRE, false, false);
    frame(world, runtime, CENTRE, false, false);
}

fn open_world_map(world: &mut SyntheticWorld, runtime: &Runtime) {
    bind(runtime, KeybindAction::ToggleWorldMap, true);
    for _ in 0..30 {
        frame(world, runtime, CENTRE, false, false);
    }
}

// a world with explored chunks around the player and the world map open; exports go to the test folder
fn explored_map(world: &mut SyntheticWorld) -> Runtime {
    let exports = world.paths().data_dir.join(ExportService::FOLDER);
    world.config.export.folder = exports.to_string_lossy().into_owned();
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20 && rt.waypoints_loaded());
    open_world_map(world, &runtime);
    runtime
}

// right-clicks the screen centre, picks Copy coordinates, and returns the copied text
fn copied_at_centre(world: &mut SyntheticWorld, runtime: &Runtime) -> String {
    open_menu(world, runtime, CENTRE);
    let at = text_at(world, "Copy coordinates");
    frame(world, runtime, at, false, false);
    frame(world, runtime, at, true, false);
    frame(world, runtime, at, false, false);
    let copied = runtime.take_clipboard().unwrap_or_default();
    frame(world, runtime, CENTRE, false, false);
    copied
}

#[test]
fn add_here_types_a_name_and_saves_a_waypoint_on_the_clicked_column_at_its_height() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    menu_pick(&mut world, &runtime, "Add waypoint here");
    assert!(draws_text(&world.frame, "New waypoint"));
    type_text(&mut world, &runtime, "Base");
    assert!(world.frame.map_open());
    key(&mut world, &runtime, ENTER, false);
    frame(&mut world, &runtime, CENTRE, false, false);
    let saved = runtime.waypoints();
    assert_eq!(saved.len(), 1, "{:?}", texts(&world.frame));
    assert_eq!(saved[0].name, "Base");
    assert!((saved[0].x - 8).abs() <= 1 && (saved[0].z - 8).abs() <= 1, "{:?}", saved[0]);
    assert_eq!(saved[0].y, i32::from(SyntheticWorld::height(saved[0].x, saved[0].z)));
    runtime.shutdown();
}

#[test]
fn copy_coordinates_puts_its_text_on_the_clipboard_once() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    let copied = copied_at_centre(&mut world, &runtime);
    assert!(copied.contains(", ~, "), "{copied}");
    assert!(draws_text(&world.frame, &format!("Copied {copied}")));
    assert_eq!(runtime.take_clipboard(), None);
    runtime.shutdown();
}

#[test]
fn a_press_that_closes_the_menu_does_not_pan_the_map() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    let before = copied_at_centre(&mut world, &runtime);
    click(&mut world, &runtime, CENTRE, true);
    frame(&mut world, &runtime, (100.0, 100.0), true, false);
    for step in 1..=10 {
        frame(&mut world, &runtime, (100.0 + step as f32 * 20.0, 100.0), true, false);
    }
    frame(&mut world, &runtime, (300.0, 100.0), false, false);
    assert_eq!(copied_at_centre(&mut world, &runtime), before);
    runtime.shutdown();
}

#[test]
fn a_marker_under_the_cursor_can_be_removed_and_ctrl_z_brings_it_back() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 50, |rt, _| rt.waypoints_loaded());
    bind(&runtime, KeybindAction::AddWaypoint, true);
    open_world_map(&mut world, &runtime);
    menu_pick(&mut world, &runtime, "Remove");
    assert!(runtime.waypoints().is_empty());
    assert!(draws_text(&world.frame, "Removed \"Waypoint 1\" - press Ctrl+Z to undo"));
    key(&mut world, &runtime, Z, true);
    assert_eq!(runtime.waypoints().len(), 1);
    runtime.shutdown();
}

#[test]
fn hiding_waypoints_takes_them_off_the_minimap_too() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 50, |rt, _| rt.waypoints_loaded());
    bind(&runtime, KeybindAction::AddWaypoint, true);
    world.player.x += 20.0;
    assert!(world.run_until(&runtime, 50, |_, frame| draws_text(frame, "Waypoint 1")));
    open_world_map(&mut world, &runtime);
    menu_pick(&mut world, &runtime, "Hide waypoints");
    bind(&runtime, KeybindAction::ToggleWorldMap, false);
    for _ in 0..5 {
        world.tick(&runtime);
        world.draw(&runtime);
        assert!(!draws_text(&world.frame, "Waypoint 1"));
    }
    assert!(draws_text(&world.frame, "Waypoints hidden"));
    runtime.shutdown();
}

#[test]
fn a_refused_hotkey_says_why_on_the_minimap() {
    let mut world = SyntheticWorld::new();
    world.config.waypoints.max_per_world = 1;
    let runtime = world.runtime();
    world.tick(&runtime);
    bind(&runtime, KeybindAction::AddWaypoint, true);
    bind(&runtime, KeybindAction::AddWaypoint, true);
    world.draw(&runtime);
    assert!(draws_text(&world.frame, "This world already has 1 waypoints"));
    assert_eq!(runtime.waypoints().len(), 1);
    runtime.shutdown();
}

// ticks and draws until the message line starts with `prefix`; returns the whole message
fn wait_for_message(world: &mut SyntheticWorld, runtime: &Runtime, prefix: &str) -> Option<String> {
    for _ in 0..1500 {
        world.tick(runtime);
        frame(world, runtime, (5.0, 5.0), false, false);
        let found = texts(&world.frame).into_iter().find(|text| text.starts_with(prefix));
        if found.is_some() {
            return found;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    None
}

fn exported_file(world: &SyntheticWorld, message: &str) -> std::path::PathBuf {
    let name = message.strip_prefix("Exported ").expect("an export message");
    world.paths().data_dir.join(ExportService::FOLDER).join(name)
}

fn png_size(path: &std::path::Path) -> (u32, u32) {
    let reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap())).read_info().unwrap();
    (reader.info().width, reader.info().height)
}

#[test]
fn export_explored_area_from_the_menu_writes_every_explored_region() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    world.run_until(&runtime, 500, |rt, _| rt.stats().bakes_completed > 8);
    menu_pick(&mut world, &runtime, "Export explored area");
    let message = wait_for_message(&mut world, &runtime, "Exported ").expect("the export finished");
    let file = exported_file(&world, &message);
    assert!(message.ends_with("-area.png"), "{message}");
    let (width, height) = png_size(&file);
    assert!(width >= 256 && width % 256 == 0 && height % 256 == 0, "{width} x {height}");
    runtime.shutdown();
}

// the RGBA of one pixel of a PNG
fn png_pixel(path: &std::path::Path, x: u32, y: u32) -> [u8; 4] {
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap())).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    let at = ((y * info.width + x) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

#[test]
fn export_this_view_writes_the_regions_on_screen() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    world.run_until(&runtime, 500, |rt, _| rt.stats().bakes_completed > 8);

    menu_pick(&mut world, &runtime, "Export this view");
    let message = wait_for_message(&mut world, &runtime, "Exported ").expect("the export finished");

    assert!(message.ends_with("-view.png"), "{message}");
    let (width, height) = png_size(&exported_file(&world, &message));
    assert!(width >= 256 && width % 256 == 0 && height % 256 == 0, "{width} x {height}");
    runtime.shutdown();
}

#[test]
fn a_view_export_leaves_unexplored_regions_see_through() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    world.run_until(&runtime, 500, |rt, _| rt.stats().bakes_completed > 8);

    menu_pick(&mut world, &runtime, "Export this view");
    let message = wait_for_message(&mut world, &runtime, "Exported ").expect("the export finished");

    let file = exported_file(&world, &message);
    assert_eq!(png_pixel(&file, 0, 0)[3], 0, "the view's corner is beyond the explored land");
    runtime.shutdown();
}

#[test]
fn a_view_export_respects_max_pixels() {
    let mut world = SyntheticWorld::new();
    world.config.export.max_pixels = 256;
    let runtime = explored_map(&mut world);
    world.run_until(&runtime, 500, |rt, _| rt.stats().bakes_completed > 8);

    menu_pick(&mut world, &runtime, "Export this view");
    let message = wait_for_message(&mut world, &runtime, "Exported ").expect("the export finished");

    let (width, height) = png_size(&exported_file(&world, &message));
    assert!(width <= 256 && height <= 256, "{width} x {height}");
    runtime.shutdown();
}

#[test]
fn text_grows_with_a_taller_screen() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.tick(&runtime);
    world.display = (3840.0, 2160.0);
    world.draw(&runtime);
    let sizes: Vec<f32> = world
        .frame
        .draw
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text { size, .. } => Some(*size),
            _ => None,
        })
        .collect();
    assert!(!sizes.is_empty() && sizes.iter().all(|s| (*s - 36.0).abs() < 1e-3), "{sizes:?}");
    runtime.shutdown();
}

fn north_world() -> SyntheticWorld {
    let mut world = SyntheticWorld::new();
    world.config.mini_map.show_north = true;
    world.config.world_map.show_north = true;
    world
}

fn north_is_drawn(frame: &Painted) -> bool {
    draws_text(frame, "N")
}

#[test]
fn the_n_is_on_both_maps_and_each_switch_removes_its_own() {
    for (minimap, world_map) in [(true, true), (true, false), (false, true)] {
        let mut world = SyntheticWorld::new();
        world.config.mini_map.show_north = minimap;
        world.config.world_map.show_north = world_map;
        let runtime = world.runtime();
        world.tick(&runtime);
        world.draw(&runtime);
        assert_eq!(north_is_drawn(&world.frame), minimap);
        open_world_map(&mut world, &runtime);
        assert!(world.frame.map_open());
        assert_eq!(north_is_drawn(&world.frame), world_map);
        runtime.shutdown();
    }
}

#[test]
fn a_live_settings_change_removes_the_n() {
    let mut world = north_world();
    let runtime = world.runtime();
    world.tick(&runtime);
    world.draw(&runtime);
    assert!(north_is_drawn(&world.frame));
    let mut config = world.config.clone();
    config.mini_map.show_north = false;
    config.world_map.show_north = false;
    runtime.apply_settings(config);
    world.draw(&runtime);
    assert!(!north_is_drawn(&world.frame));
    open_world_map(&mut world, &runtime);
    assert!(!north_is_drawn(&world.frame));
    runtime.shutdown();
}

// the top of the cave badge's band, and the last disc drawn as (centre, radius)
fn cave_band_and_last_disc(frame: &Painted) -> (f32, ((f32, f32), f32)) {
    let commands = &frame.draw.commands;
    let band = commands.iter().find_map(|c| match c {
        DrawCommand::RectFilled { p0, .. } => Some(p0.1),
        _ => None,
    });
    let disc = commands.iter().rev().find_map(|c| match c {
        DrawCommand::CircleFilled { centre, radius, .. } => Some((*centre, *radius)),
        _ => None,
    });
    (band.expect("a cave band"), disc.expect("a disc"))
}

#[test]
fn the_cave_badge_is_clear_of_the_n() {
    for north in [true, false] {
        let mut world = SyntheticWorld::new();
        world.config.mini_map.show_north = north;
        let runtime = world.runtime();
        bind(&runtime, KeybindAction::ToggleCave, true);
        world.tick(&runtime);
        world.draw(&runtime);
        // with the N off, the last disc is the minimap itself
        let (band, (centre, radius)) = cave_band_and_last_disc(&world.frame);
        if north {
            assert!(band >= centre.1 + radius, "band {band}, badge {centre:?} {radius}");
        } else {
            assert!((band - (centre.1 - radius) - 8.0).abs() < 1e-3, "band {band}, map {centre:?} {radius}");
        }
        runtime.shutdown();
    }
}

#[test]
fn the_n_is_drawn_after_the_waypoints() {
    let mut world = north_world();
    let runtime = world.runtime();
    world.run_until(&runtime, 50, |rt, _| rt.waypoints_loaded());
    bind(&runtime, KeybindAction::AddWaypoint, true);
    world.player.z += 200.0;
    let on_edge = |frame: &Painted| texts(frame).iter().any(|text| text.starts_with("Waypoint 1"));
    assert!(world.run_until(&runtime, 200, |_, frame| on_edge(frame)));
    let draw = &world.frame.draw;
    let last = draw.commands.iter().rev().find_map(|c| match c {
        DrawCommand::Text { start, len, .. } => Some(draw.text_of(*start, *len)),
        _ => None,
    });
    assert_eq!(last, Some("N"));
    runtime.shutdown();
}

#[test]
fn the_n_follows_the_language() {
    let mut world = north_world();
    let runtime = world.runtime();
    world.hud.set_locale("en_XA");
    world.tick(&runtime);
    world.draw(&runtime);
    assert!(!north_is_drawn(&world.frame));
    assert!(texts(&world.frame).iter().any(|text| text.contains('\u{d1}')), "{:?}", texts(&world.frame));
    runtime.shutdown();
}

// where the last N of the frame is, and the tip of the last arrow drawn
fn letter_and_tip(frame: &Painted) -> ((f32, f32), (f32, f32)) {
    let draw = &frame.draw;
    let letter = draw.commands.iter().rev().find_map(|c| match c {
        DrawCommand::Text { pos, start, len, .. } if draw.text_of(*start, *len) == "N" => Some(*pos),
        _ => None,
    });
    let tip = draw.commands.iter().rev().find_map(|c| match c {
        DrawCommand::TriangleFilled { a, .. } => Some(*a),
        _ => None,
    });
    (letter.expect("the N"), tip.expect("an arrow"))
}

#[test]
fn north_is_to_the_right_on_both_maps_when_the_player_faces_west_at_the_top() {
    let mut world = north_world();
    world.config.mini_map.rotate_with_player = true;
    world.config.world_map.rotate_with_player = true;
    world.player.yaw = 90.0;
    let runtime = world.runtime();
    world.tick(&runtime);
    world.draw(&runtime);
    let rect = world.frame.hud.rect;
    let (letter, _) = letter_and_tip(&world.frame);
    assert!(letter.0 > rect.center().x + rect.width() * 0.3, "{letter:?} {rect:?}");
    assert!((letter.1 - rect.center().y).abs() < 0.5, "{letter:?} {rect:?}");
    open_world_map(&mut world, &runtime);
    let (letter, tip) = letter_and_tip(&world.frame);
    assert!(tip.0 > letter.0 + 5.0 && (tip.1 - letter.1).abs() < 0.5, "{letter:?} {tip:?}");
    runtime.shutdown();
}

const ESCAPE: i32 = 0x1B;
const ENTER: i32 = 0x0D;
const Z: i32 = 0x5A;
fn texts(frame: &Painted) -> Vec<String> {
    frame.mesh.text_rects.iter().map(|t| frame.mesh.text_of(t).to_string()).collect()
}

fn lines(frame: &Painted) -> usize {
    frame.draw.commands.iter().filter(|c| matches!(c, DrawCommand::Line { .. })).count()
}

// one frame with the cursor at `at`; the texts it drew
fn hover(world: &mut SyntheticWorld, runtime: &Runtime, at: (f32, f32)) -> Vec<String> {
    frame(world, runtime, at, false, false);
    texts(&world.frame)
}

// "Hide waypoints" from the ground menu, opened away from the markers at the player
fn hide_waypoints(world: &mut SyntheticWorld, runtime: &Runtime) {
    open_menu(world, runtime, (900.0, 500.0));
    click_text(world, runtime, "Hide waypoints");
    assert!(draws_text(&world.frame, "Waypoints hidden"), "{:?}", texts(&world.frame));
}

// hotkey waypoints at the player, with the map closed
fn add_hotkey_waypoints(world: &mut SyntheticWorld, runtime: &Runtime, count: usize) {
    for _ in 0..count {
        bind(runtime, KeybindAction::AddWaypoint, true);
        world.tick(runtime);
    }
}

#[test]
fn the_info_block_names_the_block_chunk_and_biome_under_the_cursor() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    let named = world.run_until(&runtime, 300, |_, f| draws_text(f, "Plains"));
    assert!(named, "{:?}", texts(&world.frame));
    let lines = hover(&mut world, &runtime, CENTRE);
    for text in [block(8, 8).as_str(), "0, 0", "Plains", "Chunk grid", "Slime chunks", "Waypoints", "Overworld"] {
        assert!(lines.iter().any(|t| t == text), "{text} in {lines:?}");
    }
    runtime.shutdown();
}

#[test]
fn the_hover_lines_hide_over_the_tools_block() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    let at = text_at(&world, "Chunk grid");
    hover(&mut world, &runtime, at);
    let lines = hover(&mut world, &runtime, at);
    assert!(!lines.iter().any(|t| t.starts_with("X ")), "{lines:?}");
    runtime.shutdown();
}

#[test]
fn hover_over_land_known_only_from_disk_shows_its_biome_after_a_restart() {
    let mut world = SyntheticWorld::new();
    {
        let runtime = world.runtime();
        assert!(world.run_until(&runtime, 300, |rt, _| rt.column_biome(8, 8).as_deref() == Some("plains")
            && rt.waypoints_loaded()));
        add_hotkey_waypoints(&mut world, &runtime, 1);
        runtime.leave_world();
        runtime.shutdown();
    }
    world.player.x = 5000.5;
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.waypoints_loaded());
    open_world_map(&mut world, &runtime);
    click_text(&mut world, &runtime, "Waypoints");
    click_text(&mut world, &runtime, "Waypoint 1");
    let mut found = false;
    for _ in 0..300 {
        world.tick(&runtime);
        let lines = hover(&mut world, &runtime, CENTRE);
        if lines.iter().any(|t| t == "Plains") {
            assert!(lines.iter().any(|t| *t == block(8, 8)), "{lines:?}");
            found = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(found, "{:?}", texts(&world.frame));
    runtime.shutdown();
}

#[test]
fn a_click_on_the_tools_block_toggles_the_grid_and_does_not_pan() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    // the grid covers explored chunks only, which the baked region tiles show
    assert!(world.run_until(&runtime, 500, |rt, _| rt.stats().tiles_resident > 0));
    for _ in 0..5 {
        frame(&mut world, &runtime, CENTRE, false, false);
    }
    frame(&mut world, &runtime, CENTRE, false, false);
    let before = lines(&world.frame);
    let row = text_at(&world, "Chunk grid");
    frame(&mut world, &runtime, row, false, false);
    click(&mut world, &runtime, row, false);
    frame(&mut world, &runtime, CENTRE, false, false);
    assert!(lines(&world.frame) > before, "the grid is drawn over the explored chunks");
    frame(&mut world, &runtime, row, true, false);
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        let at = (row.0 + (600.0 - row.0) * t, row.1 + (400.0 - row.1) * t);
        frame(&mut world, &runtime, at, true, false);
    }
    frame(&mut world, &runtime, CENTRE, false, false);
    let lines = hover(&mut world, &runtime, CENTRE);
    assert!(lines.iter().any(|t| *t == block(8, 8)), "a press on the panel does not pan: {lines:?}");
    runtime.shutdown();
}

#[test]
fn a_right_click_on_the_tools_block_or_list_opens_no_menu() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    click_text(&mut world, &runtime, "Waypoints");
    for text in ["Chunk grid", "Search waypoints"] {
        let at = text_at(&world, text);
        frame(&mut world, &runtime, at, false, false);
        click(&mut world, &runtime, at, true);
        assert!(!draws_text(&world.frame, "Copy coordinates"), "a right click on {text} opens no menu");
    }
    runtime.shutdown();
}

#[test]
fn a_wheel_turn_over_the_list_scrolls_it_and_does_not_zoom() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20 && rt.waypoints_loaded());
    add_hotkey_waypoints(&mut world, &runtime, 15);
    open_world_map(&mut world, &runtime);
    hide_waypoints(&mut world, &runtime);
    click_text(&mut world, &runtime, "Waypoints");
    let row = text_at(&world, "Waypoint 2");
    frame(&mut world, &runtime, row, false, false);
    frame(&mut world, &runtime, row, false, false);
    assert!(draws_text(&world.frame, "Waypoint 1"));
    let wheel = [HarnessEvent::Wheel(-120), HarnessEvent::Wheel(-120), HarnessEvent::Wheel(-120)];
    world.paint(&runtime, row, false, false, &wheel);
    for _ in 0..30 {
        frame(&mut world, &runtime, row, false, false);
    }
    let lines = texts(&world.frame);
    assert!(!lines.iter().any(|t| t == "Waypoint 1"), "{lines:?}");
    assert!(lines.iter().any(|t| t.contains("Zoom: 1.00x")), "{lines:?}");
    runtime.shutdown();
}

// a waypoint at (40, 64, 8): the list picks it
fn pick_far_waypoint(world: &mut SyntheticWorld, runtime: &Runtime) {
    world.player.x = 40.5;
    world.tick(runtime);
    add_hotkey_waypoints(world, runtime, 1);
    world.player.x = 8.5;
    for _ in 0..20 {
        world.tick(runtime);
        frame(world, runtime, CENTRE, false, false);
    }
    open_world_map(world, runtime);
    click_text(world, runtime, "Waypoints");
    click_text(world, runtime, "Waypoint 1");
}

#[test]
fn picking_a_row_holds_the_map_on_the_waypoint_while_the_player_walks() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20 && rt.waypoints_loaded());
    pick_far_waypoint(&mut world, &runtime);
    assert!(hover(&mut world, &runtime, CENTRE).iter().any(|t| *t == block(40, 8)));
    for _ in 0..64 {
        world.player.x += 1.0;
        world.tick(&runtime);
        frame(&mut world, &runtime, CENTRE, false, false);
    }
    let lines = hover(&mut world, &runtime, CENTRE);
    assert!(lines.iter().any(|t| *t == block(40, 8)), "{lines:?}");
    runtime.shutdown();
}

#[test]
fn a_drag_after_a_pick_moves_the_anchor_and_closing_the_map_clears_it() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20 && rt.waypoints_loaded());
    pick_far_waypoint(&mut world, &runtime);
    frame(&mut world, &runtime, (800.0, 400.0), true, false);
    frame(&mut world, &runtime, (768.0, 400.0), true, false);
    frame(&mut world, &runtime, (768.0, 400.0), false, false);
    let lines = hover(&mut world, &runtime, CENTRE);
    assert!(lines.iter().any(|t| *t == block(72, 8)), "{lines:?}");
    key(&mut world, &runtime, ESCAPE, false);
    assert!(!runtime.view_flags().world_map_open, "Escape closes the world map");
    open_world_map(&mut world, &runtime);
    let lines = hover(&mut world, &runtime, CENTRE);
    assert!(lines.iter().any(|t| *t == block(8, 8)), "{lines:?}");
    runtime.shutdown();
}

#[test]
fn hiding_waypoints_keeps_the_list_full() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20 && rt.waypoints_loaded());
    add_hotkey_waypoints(&mut world, &runtime, 1);
    open_world_map(&mut world, &runtime);
    hide_waypoints(&mut world, &runtime);
    click_text(&mut world, &runtime, "Waypoints");
    assert!(draws_text(&world.frame, "Waypoint 1"));
    runtime.shutdown();
}

#[test]
fn a_pointer_off_the_window_shows_no_hover() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    world.foreground = false;
    world.draw(&runtime);
    world.draw(&runtime);
    let lines = texts(&world.frame);
    assert!(!lines.iter().any(|t| t.starts_with("X ")), "{lines:?}");
    runtime.shutdown();
}

#[test]
fn the_minimap_reaches_the_mesh_with_its_texture_and_coordinates() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20);
    for _ in 0..3 {
        frame(&mut world, &runtime, CENTRE, false, false);
    }
    assert!(world.frame.mesh.textured().count() > 0, "the corner map draws with its texture");
    assert!(!world.frame.map_open());
    assert!(world.frame.hud.rect.is_positive(), "the hud owns the corner map's rect");
    runtime.shutdown();
}

#[test]
fn a_world_map_frame_owns_the_screen_and_wants_the_arrow() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    frame(&mut world, &runtime, CENTRE, false, false);
    assert!(world.frame.overlay.arrow_cursor);
    assert_eq!(world.frame.overlay.rect.size(), egui::vec2(1280.0, 720.0));
    assert!(world.frame.mesh.text_starting("X "), "the hover lines reach the mesh");
    runtime.shutdown();
}

#[test]
fn typing_in_the_search_filters_the_list() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20 && rt.waypoints_loaded());
    add_hotkey_waypoints(&mut world, &runtime, 2);
    open_world_map(&mut world, &runtime);
    click_text(&mut world, &runtime, "Waypoints");
    let listed = |world: &SyntheticWorld| texts(&world.frame).iter().filter(|t| *t == "Waypoint 1").count();
    let before = listed(&world);
    click_text(&mut world, &runtime, "Search waypoints");
    type_text(&mut world, &runtime, "2");
    for _ in 0..3 {
        frame(&mut world, &runtime, CENTRE, false, false);
    }
    let lines = texts(&world.frame);
    assert!(lines.iter().any(|t| t == "Waypoint 2"), "{lines:?}");
    assert_eq!(listed(&world), before - 1, "the search hides the row of Waypoint 1: {lines:?}");
    runtime.shutdown();
}

#[test]
fn a_world_change_drops_the_search_and_a_new_dialog_starts_empty() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    click_text(&mut world, &runtime, "Waypoints");
    click_text(&mut world, &runtime, "Search waypoints");
    type_text(&mut world, &runtime, "q");
    for _ in 0..3 {
        frame(&mut world, &runtime, CENTRE, false, false);
    }
    let typed = texts(&world.frame).iter().any(|t| t == "q");
    runtime.leave_world();
    runtime.enter_world(&world.identity(), 0).unwrap();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20 && rt.waypoints_loaded());
    open_world_map(&mut world, &runtime);
    click_text(&mut world, &runtime, "Waypoints");
    let search_cleared = !texts(&world.frame).iter().any(|t| t == "q");
    menu_pick(&mut world, &runtime, "Add waypoint here");
    assert!(typed && search_cleared);
    assert!(draws_text(&world.frame, "New waypoint"));
    assert!(!texts(&world.frame).iter().any(|t| t == "q"), "the name field starts empty");
    runtime.shutdown();
}

#[test]
fn toolbar_grid_switch_queues_show_chunk_grid() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    let mut out = Vec::new();
    runtime.take_setting_writes(&mut out);

    click_text(&mut world, &runtime, "Chunk grid");
    world.tick(&runtime);
    out.clear();
    runtime.take_setting_writes(&mut out);

    assert_eq!(out, [SettingWrite { path: "world_map.show_chunk_grid", value: SettingValue::Bool(true) }]);
    runtime.shutdown();
}

#[test]
fn the_hud_paints_the_corner_map_and_the_overlay_nothing_while_the_map_is_closed() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.run_until(&runtime, 200, |rt, _| rt.stats().surfaces_resident > 20);

    world.draw(&runtime);

    assert!(world.frame.hud.rect.is_positive() && !world.frame.map_open());
    assert_eq!(world.frame.overlay, minimap_runtime::structs::LayerReply::EMPTY);
    runtime.shutdown();
}

#[test]
fn the_overlay_paints_the_world_map_and_the_hud_nothing_while_it_is_open() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);

    world.draw(&runtime);

    assert!(world.frame.map_open());
    assert_eq!(world.frame.hud, minimap_runtime::structs::LayerReply::EMPTY);
    assert!(draws_text(&world.frame, "Chunk grid"));
    runtime.shutdown();
}

#[test]
fn a_toast_shows_on_the_hud_when_closed_and_on_the_overlay_when_open() {
    let mut world = SyntheticWorld::new();
    let runtime = world.runtime();
    world.tick(&runtime);
    bind(&runtime, KeybindAction::ToggleCave, true);
    world.draw(&runtime);
    let on_hud = draws_text(&world.frame, "Cave view on") && !world.frame.map_open();

    open_world_map(&mut world, &runtime);
    bind(&runtime, KeybindAction::ToggleCave, false);
    world.draw(&runtime);

    assert!(on_hud);
    assert!(world.frame.map_open() && draws_text(&world.frame, "Cave view off"), "{:?}", texts(&world.frame));
    runtime.shutdown();
}

// frames with the world map open until a region tile is uploaded; true when one was
fn wait_for_region_upload(world: &mut SyntheticWorld, runtime: &Runtime) -> bool {
    for _ in 0..300 {
        world.tick(runtime);
        world.draw(runtime);
        if region_uploads(&world.frame) > 0 {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    false
}

#[test]
fn a_new_overlay_context_uploads_the_visible_tiles_again() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    assert!(wait_for_region_upload(&mut world, &runtime));
    for _ in 0..30 {
        world.draw(&runtime);
    }

    world.overlay.replace_context();

    assert!(wait_for_region_upload(&mut world, &runtime), "the tiles go to the new context");
    runtime.shutdown();
}

#[test]
fn textures_lost_uploads_the_visible_tiles_and_the_corner_map_again() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    assert!(wait_for_region_upload(&mut world, &runtime));
    for _ in 0..30 {
        world.draw(&runtime);
    }

    runtime.textures_lost();

    assert!(wait_for_region_upload(&mut world, &runtime), "the region tiles are uploaded again");
    runtime.shutdown();
}

#[test]
fn zoomed_out_tiles_stay_inside_a_small_grant() {
    let mut world = SyntheticWorld::new();
    world.grant = TextureGrant { bytes: 16 * 1024 * 1024 + 512 * 1024, count: 4096 };
    let runtime = explored_map(&mut world);
    assert!(world.run_until(&runtime, 500, |rt, _| rt.stats().tiles_resident > 2), "{:?}", runtime.stats());

    for _ in 0..100 {
        world.paint(&runtime, CENTRE, false, false, &[HarnessEvent::Wheel(-120)]);
        assert!(runtime.stats().gpu_textures <= 3, "{:?}", runtime.stats());
    }

    runtime.shutdown();
}

#[test]
fn a_keybind_while_typing_in_the_search_does_not_close_the_map() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    click_text(&mut world, &runtime, "Waypoints");
    click_text(&mut world, &runtime, "Search waypoints");
    type_text(&mut world, &runtime, "m");

    let toggled = bind(&runtime, KeybindAction::ToggleWorldMap, false);
    let cave = bind(&runtime, KeybindAction::ToggleCave, false);

    assert!(runtime.view_flags().world_map_open, "the typed M does not close the map");
    assert_eq!(toggled, KeyResult::default());
    assert!(!cave.toggle_cave, "the typed K does not switch cave view");
    runtime.shutdown();
}

#[test]
fn a_keybind_closes_the_map_again_once_the_search_lets_go_of_the_keyboard() {
    let mut world = SyntheticWorld::new();
    let runtime = explored_map(&mut world);
    click_text(&mut world, &runtime, "Waypoints");
    click_text(&mut world, &runtime, "Search waypoints");
    type_text(&mut world, &runtime, "m");
    click(&mut world, &runtime, CENTRE, false);
    frame(&mut world, &runtime, CENTRE, false, false);

    bind(&runtime, KeybindAction::ToggleWorldMap, false);

    assert!(!runtime.view_flags().world_map_open);
    runtime.shutdown();
}

mod players {
    use minimap_core::services::players::FaceBook;
    use minimap_core::structs::Rgba;
    use minimap_core::structs::player::{FaceAnswer, PlayerMark, PlayersSource, RosterChange, ShowPlayers};

    use super::*;

    fn mark(actor: i64, x: f32) -> PlayerMark {
        PlayerMark { actor, x, z: 8.5, dim: 0, colour: [255, 0, 0, 255], live: true }
    }

    // the own player and one other, with the maps ticked once so that both faces have a place
    fn show(world: &mut SyntheticWorld, runtime: &Runtime) {
        runtime.players_source(PlayersSource { reads: true, faces: true, own_actor: Some(1) });
        runtime.player_marks(&[mark(2, 20.0)]);
        world.tick_without_probes(runtime);
    }

    fn face(runtime: &Runtime, actor: i64, revision: u64) {
        runtime.face(actor, FaceAnswer::Face { revision, pixels: &[200; 4096] });
    }

    // the atlas uploads of the next frame
    fn uploads(world: &mut SyntheticWorld, runtime: &Runtime) -> usize {
        world.draw(runtime);
        let ops = world.frame.textures.iter();
        ops.filter(|op| matches!(op, TextureOp::Upload { tex: FaceBook::TEXTURE, .. })).count()
    }

    fn faces_drawn(world: &SyntheticWorld) -> usize {
        let commands = world.frame.draw.commands.iter();
        commands.filter(|c| matches!(c, DrawCommand::Image { tex: FaceBook::TEXTURE, .. })).count()
    }

    fn commands(world: &mut SyntheticWorld, runtime: &Runtime) -> Vec<DrawCommand> {
        world.draw(runtime);
        world.frame.draw.commands.clone()
    }

    fn set_show(world: &SyntheticWorld, runtime: &Runtime, value: i32) {
        let mut config = world.config.clone();
        config.players.show = value;
        runtime.apply_settings(config);
    }

    fn toggle_map(runtime: &Runtime) {
        let action = KeybindAction::ToggleWorldMap;
        runtime.keybind(KeybindInput { action, phase: KeyPhase::Pressed, mouse_grabbed: true });
    }

    // the side of the first face drawn in the next frame
    fn face_side(world: &mut SyntheticWorld, runtime: &Runtime) -> f32 {
        let side = commands(world, runtime).iter().find_map(|c| match c {
            DrawCommand::Image { tex: FaceBook::TEXTURE, p0, p1, .. } => Some(p1.0 - p0.0),
            _ => None,
        });
        side.expect("a face")
    }

    #[test]
    fn the_north_badge_is_drawn_above_the_heads() {
        let mut world = SyntheticWorld::new();
        world.config.players.show = 1;
        world.config.mini_map.show_north = true;
        let runtime = world.runtime();
        show(&mut world, &runtime);
        face(&runtime, 1, 1);
        face(&runtime, 2, 1);

        let drawn = commands(&mut world, &runtime);

        let head = |c: &DrawCommand| matches!(c, DrawCommand::Image { tex: FaceBook::TEXTURE, .. });
        let last_head = drawn.iter().rposition(head).expect("a head");
        let north = world.frame.draw.commands.iter().position(
            |c| matches!(c, DrawCommand::Text { start, len, .. } if world.frame.draw.text_of(*start, *len) == "N"),
        );
        assert!(north.expect("the N") > last_head);
        runtime.shutdown();
    }

    #[test]
    fn a_new_head_size_shows_on_the_next_frame() {
        let mut world = SyntheticWorld::new();
        world.config.players.show = 1;
        world.config.players.head_scale = 1.0;
        let runtime = world.runtime();
        show(&mut world, &runtime);
        face(&runtime, 1, 1);
        face(&runtime, 2, 1);
        for map_open in [false, true] {
            if map_open {
                toggle_map(&runtime);
            }
            runtime.apply_settings(world.config.clone());
            let before = face_side(&mut world, &runtime);
            let mut config = world.config.clone();
            config.players.head_scale = 2.0;
            runtime.apply_settings(config);
            assert_eq!(face_side(&mut world, &runtime), before * 2.0, "world map {map_open}");
        }
        runtime.shutdown();
    }

    #[test]
    fn the_atlas_is_uploaded_once_for_each_change_and_layer() {
        let mut world = SyntheticWorld::new();
        world.config.players.show = 1;
        let runtime = world.runtime();
        show(&mut world, &runtime);
        assert_eq!(uploads(&mut world, &runtime), 0);

        face(&runtime, 1, 1);
        face(&runtime, 2, 1);
        assert_eq!(uploads(&mut world, &runtime), 1);
        assert_eq!(faces_drawn(&world), 2);
        assert_eq!(uploads(&mut world, &runtime), 0);
        runtime.face(2, FaceAnswer::Unchanged);
        assert_eq!(uploads(&mut world, &runtime), 0);
        face(&runtime, 2, 2);
        assert_eq!(uploads(&mut world, &runtime), 1);

        toggle_map(&runtime);
        assert_eq!(uploads(&mut world, &runtime), 1);
        assert!(world.frame.map_open());
        assert_eq!(faces_drawn(&world), 2);
        assert_eq!(uploads(&mut world, &runtime), 0);

        toggle_map(&runtime);
        assert_eq!(uploads(&mut world, &runtime), 0);
        assert_eq!(faces_drawn(&world), 2);
        runtime.shutdown();
    }

    #[test]
    fn the_face_atlas_of_each_layer_is_counted() {
        let mut world = SyntheticWorld::new();
        world.config.players.show = 1;
        let runtime = world.runtime();
        show(&mut world, &runtime);
        world.draw(&runtime);
        let without = runtime.stats();

        face(&runtime, 1, 1);
        face(&runtime, 2, 1);
        world.draw(&runtime);
        let corner = runtime.stats();
        toggle_map(&runtime);
        world.draw(&runtime);
        let both = runtime.stats();

        assert_eq!(corner.gpu_textures, without.gpu_textures + 1);
        assert_eq!(both.gpu_textures, without.gpu_textures + 2);
        // two atlases of 512 x 256 RGBA make one MiB
        assert_eq!(both.gpu_texture_mb, without.gpu_texture_mb + 1);
        runtime.textures_lost();
        assert_eq!(runtime.stats().gpu_textures, 0);
        runtime.shutdown();
    }

    #[test]
    fn lost_textures_upload_the_atlas_again() {
        let mut world = SyntheticWorld::new();
        world.config.players.show = 1;
        let runtime = world.runtime();
        show(&mut world, &runtime);
        face(&runtime, 1, 1);
        assert_eq!(uploads(&mut world, &runtime), 1);

        runtime.textures_lost();
        assert_eq!(uploads(&mut world, &runtime), 1);
        world.hud.replace_context();
        assert_eq!(uploads(&mut world, &runtime), 1);
        assert_eq!(uploads(&mut world, &runtime), 0);
        runtime.shutdown();
    }

    #[test]
    fn the_arrow_stays_until_the_own_face_is_copied() {
        let mut world = SyntheticWorld::new();
        world.config.players.show = 1;
        let runtime = world.runtime();
        world.tick_without_probes(&runtime);
        let arrow = commands(&mut world, &runtime);
        runtime.players_source(PlayersSource { reads: true, faces: true, own_actor: Some(1) });
        world.tick_without_probes(&runtime);

        assert_eq!(commands(&mut world, &runtime), arrow);

        face(&runtime, 1, 1);
        assert_ne!(commands(&mut world, &runtime), arrow);
        assert_eq!(faces_drawn(&world), 1);
        runtime.shutdown();
    }

    #[test]
    fn the_map_with_players_off_draws_what_it_drew_before() {
        for map_open in [false, true] {
            let mut world = SyntheticWorld::new();
            let runtime = world.runtime();
            if map_open {
                toggle_map(&runtime);
            }
            world.tick_without_probes(&runtime);
            world.draw(&runtime);
            let before = commands(&mut world, &runtime);
            set_show(&world, &runtime, 1);
            show(&mut world, &runtime);
            face(&runtime, 1, 1);
            face(&runtime, 2, 1);
            assert_ne!(commands(&mut world, &runtime), before);

            set_show(&world, &runtime, 0);
            show(&mut world, &runtime);
            runtime.textures_lost();

            assert_eq!(uploads(&mut world, &runtime), 0);
            assert_eq!(world.frame.map_open(), map_open);
            assert_eq!(world.frame.draw.commands, before, "map open: {map_open}");
            runtime.shutdown();
        }
    }

    // from the centre of the own head to the tip of its pointer
    fn pointer(world: &SyntheticWorld) -> (f32, f32) {
        let fill = Rgba::new(0x11, 0x22, 0x33, 0xFF).packed();
        let commands = &world.frame.draw.commands;
        let head = commands.iter().find_map(|c| match c {
            DrawCommand::Image { tex: FaceBook::TEXTURE, p0, p1, .. } => {
                Some(((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5))
            }
            _ => None,
        });
        let tip = commands.iter().find_map(|c| match c {
            DrawCommand::TriangleFilled { a, colour, .. } if *colour == fill => Some(*a),
            _ => None,
        });
        let (head, tip) = (head.expect("the own head"), tip.expect("its pointer"));
        (tip.0 - head.0, tip.1 - head.1)
    }

    #[test]
    fn the_own_head_points_where_the_camera_faces_on_both_maps() {
        for map_open in [false, true] {
            let mut world = SyntheticWorld::new();
            world.config.players.show = 1;
            world.config.mini_map.rotate_with_player = false;
            world.config.world_map.rotate_with_player = false;
            world.config.mini_map.player_arrow_fill_color = 0x1122_33FF;
            let runtime = world.runtime();
            if map_open {
                toggle_map(&runtime);
            }
            // yaw -90 faces east, and yaw 0 faces south
            world.player.yaw = -90.0;
            show(&mut world, &runtime);
            face(&runtime, 1, 1);
            world.draw(&runtime);

            let east = pointer(&world);
            assert!(east.0 > 9.5 && east.1.abs() < 0.1, "map open {map_open}: {east:?}");

            world.player.yaw = 0.0;
            world.tick_without_probes(&runtime);
            for _ in 0..200 {
                world.draw(&runtime);
            }

            assert_eq!(world.frame.map_open(), map_open);
            let south = pointer(&world);
            assert!(south.1 > 9.5 && south.0.abs() < 0.1, "map open {map_open}: {south:?}");
            runtime.shutdown();
        }
    }

    fn uuid(actor: i64) -> [u8; 16] {
        let mut uuid = [0; 16];
        uuid[..8].copy_from_slice(&actor.to_le_bytes());
        uuid
    }

    fn join(runtime: &Runtime, actor: i64, name: &str) {
        let xuid = format!("x{actor}");
        runtime.roster(RosterChange::Add { uuid: uuid(actor), actor, name: name.to_owned(), xuid });
    }

    fn frames(world: &mut SyntheticWorld, runtime: &Runtime, count: usize) {
        for _ in 0..count {
            world.tick_without_probes(runtime);
            frame(world, runtime, CENTRE, false, false);
        }
    }

    // the world map open with faces ready, Alex and Riley online and the player list open
    fn listed(world: &mut SyntheticWorld, show: i32) -> Runtime {
        world.config.players.show = show;
        let runtime = world.runtime();
        runtime.players_source(PlayersSource { reads: true, faces: true, own_actor: Some(1) });
        join(&runtime, 2, "Alex");
        join(&runtime, 3, "Riley");
        world.tick_without_probes(&runtime);
        open_world_map(world, &runtime);
        click_text(world, &runtime, "Players");
        frames(world, &runtime, 3);
        runtime
    }

    // the switch of the row that shows `name`: at the right edge of the list's card, level with the name
    fn switch_of(world: &SyntheticWorld, name: &str) -> (f32, f32) {
        (text_at(world, "\u{e8bb}").0 - 10.0, text_at(world, name).1)
    }

    #[test]
    fn a_row_switch_works_in_every_mode() {
        for show in [0, 1, 2] {
            let mut world = SyntheticWorld::new();
            let runtime = listed(&mut world, show);
            assert!(draws_text(&world.frame, "0 of 2"), "{:?}", texts(&world.frame));

            let at = switch_of(&world, "Riley");
            frame(&mut world, &runtime, at, false, false);
            click(&mut world, &runtime, at, false);
            frames(&mut world, &runtime, 3);

            assert!(draws_text(&world.frame, "1 of 2"), "show {show}: {:?}", texts(&world.frame));
            assert!(text_at(&world, "Riley").1 < text_at(&world, "Alex").1, "the chosen player comes first");
            runtime.shutdown();
        }
    }

    #[test]
    fn a_row_switch_picks_nobody_else_when_the_rows_move_during_the_press() {
        let mut world = SyntheticWorld::new();
        let runtime = listed(&mut world, 2);
        let at = switch_of(&world, "Alex");
        frame(&mut world, &runtime, at, false, false);
        frame(&mut world, &runtime, at, true, false);

        // Riley moves up to the place of Alex
        runtime.roster(RosterChange::Remove { uuid: uuid(2) });
        frame(&mut world, &runtime, at, false, false);
        frames(&mut world, &runtime, 3);

        assert!(draws_text(&world.frame, "0 of 1"), "{:?}", texts(&world.frame));
        runtime.shutdown();
    }

    #[test]
    fn m_typed_in_the_search_does_not_close_the_map() {
        let mut world = SyntheticWorld::new();
        let runtime = listed(&mut world, 1);
        click_text(&mut world, &runtime, "Search players");
        type_text(&mut world, &runtime, "m");

        let toggled = bind(&runtime, KeybindAction::ToggleWorldMap, false);
        let players = bind(&runtime, KeybindAction::CyclePlayers, false);

        assert!(runtime.view_flags().world_map_open, "the typed M does not close the map");
        assert_eq!(toggled, KeyResult::default());
        assert!(!players.players_changed);
        runtime.shutdown();
    }

    #[test]
    fn a_choice_on_the_card_is_saved_once() {
        let mut world = SyntheticWorld::new();
        let runtime = listed(&mut world, 0);
        let mut out = Vec::new();
        runtime.take_setting_writes(&mut out);
        out.clear();

        click_text(&mut world, &runtime, "Everyone");
        frames(&mut world, &runtime, 2);
        runtime.take_setting_writes(&mut out);

        assert_eq!(out, [SettingWrite { path: "players.show", value: SettingValue::Int(1) }]);
        out.clear();
        frames(&mut world, &runtime, 2);
        runtime.take_setting_writes(&mut out);
        assert!(out.is_empty(), "{out:?}");
        runtime.shutdown();
    }

    #[test]
    fn a_change_of_show_players_on_the_card_says_nothing() {
        let mut world = SyntheticWorld::new();
        let runtime = listed(&mut world, 0);

        for (choice, words) in [
            ("Everyone", "Show players: Everyone"),
            ("Chosen", "Show players: Only chosen"),
            ("Off", "Show players: Off"),
        ] {
            click_text(&mut world, &runtime, choice);
            frames(&mut world, &runtime, 2);
            assert!(!draws_text(&world.frame, words), "{words}");
        }
        runtime.shutdown();
    }

    #[test]
    fn a_players_setting_from_the_manager_is_not_written_back() {
        let mut world = SyntheticWorld::new();
        let runtime = world.runtime();
        world.tick_without_probes(&runtime);
        let mut out = Vec::new();
        runtime.take_setting_writes(&mut out);
        out.clear();

        set_show(&world, &runtime, 2);
        world.tick_without_probes(&runtime);
        runtime.take_setting_writes(&mut out);

        assert!(out.is_empty(), "{out:?}");
        runtime.shutdown();
    }

    #[test]
    fn the_open_list_shows_faces_with_the_setting_off() {
        let mut world = SyntheticWorld::new();
        let runtime = listed(&mut world, 0);
        let mut asked: Vec<i64> = world.plan.face_requests.iter().map(|request| request.actor).collect();
        asked.sort_unstable();
        assert_eq!(asked, [2, 3]);

        face(&runtime, 2, 1);
        assert_eq!(uploads(&mut world, &runtime), 1);
        frames(&mut world, &runtime, 2);

        let level = text_at(&world, "Alex").1;
        let in_row = world
            .frame
            .mesh
            .textured()
            .any(|mesh| mesh.vertices.iter().all(|v| v.pos.x < 320.0 && (v.pos.y - level).abs() <= 14.0));
        assert!(in_row, "no face in the row of Alex");
        runtime.shutdown();
    }

    #[test]
    fn a_closed_list_or_map_asks_for_no_faces_of_its_rows() {
        let mut world = SyntheticWorld::new();
        let runtime = listed(&mut world, 0);
        toggle_map(&runtime);
        frames(&mut world, &runtime, 2);
        let map_closed = world.plan.face_requests.len();

        toggle_map(&runtime);
        frames(&mut world, &runtime, 3);
        let reopened = world.plan.face_requests.len();
        click_text(&mut world, &runtime, "\u{e8bb}");
        frames(&mut world, &runtime, 2);

        assert_eq!((map_closed, reopened, world.plan.face_requests.len()), (0, 2, 0));
        runtime.shutdown();
    }

    // a click on the card or a switch that no game tick has seen yet, then a change of another setting
    fn click_then_change_another(world: &mut SyntheticWorld, runtime: &Runtime, text: &str) -> Vec<SettingWrite> {
        let mut out = Vec::new();
        runtime.take_setting_writes(&mut out);
        click_text(world, runtime, text);
        let mut config = world.config.clone();
        config.players.head_scale = 1.5;
        runtime.apply_settings(config);
        world.tick_without_probes(runtime);
        out.clear();
        runtime.take_setting_writes(&mut out);
        out
    }

    #[test]
    fn a_change_of_another_setting_keeps_a_click_that_waits_for_the_tick() {
        let cases = [
            ("Everyone", SettingWrite { path: "players.show", value: SettingValue::Int(1) }),
            ("Chunk grid", SettingWrite { path: "world_map.show_chunk_grid", value: SettingValue::Bool(true) }),
            ("Slime chunks", SettingWrite { path: "world_map.show_slime_chunks", value: SettingValue::Bool(true) }),
        ];
        for (text, write) in cases {
            let mut world = SyntheticWorld::new();
            let runtime = listed(&mut world, 0);

            assert_eq!(click_then_change_another(&mut world, &runtime, text), [write], "{text}");
            runtime.shutdown();
        }
    }

    #[test]
    fn a_later_change_in_the_panel_wins_over_a_click() {
        let mut world = SyntheticWorld::new();
        let runtime = listed(&mut world, 0);
        let mut out = Vec::new();
        click_text(&mut world, &runtime, "Everyone");
        runtime.take_setting_writes(&mut out);
        out.clear();

        set_show(&world, &runtime, 2);
        world.tick_without_probes(&runtime);
        runtime.take_setting_writes(&mut out);

        assert!(out.is_empty(), "{out:?}");
        assert_eq!(runtime.control_flags().show_players, ShowPlayers::from_setting(2));
        runtime.shutdown();
    }
}
