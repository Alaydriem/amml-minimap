use std::collections::HashSet;
use std::sync::Arc;

use amm_client::control::{ControlId, ControlKind};
use amm_client::test_support::{FakeControlsTable, FakeTable};
use amm_core::structs::event::{KeybindPhase, ModEvent};
use amml_api::testing::FakeGame;
use minimap_core::config::Config;
use minimap_core::structs::draw::{MapLayer, TextureGrant};
use minimap_core::structs::input::KeybindAction;
use minimap_core::structs::player::PlayersSource;
use minimap_core::structs::view::{ControlFlags, PlayerSnapshot};
use minimap_link::services::{KeyFeed, LinkPort, MinimapSession};
use minimap_link::structs::Descriptor;
use minimap_runtime::services::Runtime;
use minimap_runtime::structs::{LayerInput, RuntimePaths, ScanPlan, TickInput};
use minimap_store::structs::WorldIdentity;
use minimap_ui::testing::{HarnessEvent, HarnessInput, PassOutput, UiHarness};

use crate::support::FakeClipboard;

// minimap in a world, on a manager that has the controls table; the fake manager's records are per thread
struct Deck {
    session: MinimapSession<LinkPort, FakeClipboard>,
    runtime: Arc<Runtime>,
    input: TickInput,
    _game: FakeGame,
    _dir: tempfile::TempDir,
}

impl Deck {
    fn new() -> Self {
        Self::with_config(Config::default())
    }

    fn with_config(config: Config) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let connection = FakeTable::link_without_frame_with(Descriptor::TEXT);
        FakeControlsTable::provide(&FakeTable::ctx_of(&connection.game, Descriptor::TEXT)).unwrap();
        let paths = RuntimePaths { data_dir: dir.path().join("data") };
        let grant = TextureGrant { bytes: 64 * 1024 * 1024, count: 1024 };
        let runtime = Arc::new(Runtime::new(config, paths, grant).unwrap());
        runtime.enter_world(&WorldIdentity::Local { world_dir: dir.path().join("world") }, 0).unwrap();
        runtime.players_source(PlayersSource { reads: true, faces: true, own_actor: None });
        let session = MinimapSession::with_port(
            LinkPort::new(connection.link),
            Arc::clone(&runtime),
            FakeClipboard::default(),
            Arc::new(KeyFeed::new()),
        );
        let player = PlayerSnapshot { present: true, x: 8.5, y: 80.0, z: 8.5, yaw: 0.0, dim: 0 };
        let input =
            TickInput { player, foreground: true, cursor_hidden: true, mouse_grabbed: true, ..TickInput::default() };
        let mut deck = Self { session, runtime, input, _game: connection.game, _dir: dir };
        deck.tick();
        deck
    }

    fn tick(&mut self) {
        let mut plan = ScanPlan::default();
        self.session.tick(&self.input, &mut plan);
    }

    fn id(action: KeybindAction) -> ControlId {
        FakeControlsTable::id_of(action.id()).expect("a published control")
    }

    fn press(&mut self, action: KeybindAction) {
        FakeControlsTable::press(Self::id(action), 0);
        self.tick();
    }

    fn key(&mut self, action: KeybindAction) {
        let action = KeybindAction::ALL.iter().position(|known| *known == action).unwrap() as u16;
        FakeTable::push_event(ModEvent::Keybind { action, phase: KeybindPhase::Pressed });
        self.tick();
    }

    // (on, available) as the manager last heard them
    fn shown(action: KeybindAction) -> (bool, bool) {
        let id = Self::id(action).0;
        let last = FakeControlsTable::states().into_iter().rev().find(|update| update.id == id).expect("a state");
        (last.on, last.available)
    }

    // the text the control shows as the manager last heard it
    fn text(action: KeybindAction) -> String {
        let id = Self::id(action).0;
        let last = FakeControlsTable::states().into_iter().rev().find(|update| update.id == id).expect("a state");
        last.text
    }

    // what a key or a press can change: the view, the waypoints and the saved settings
    fn outcome(&self) -> (ControlFlags, usize, Vec<(String, String)>) {
        let settings = FakeTable::with(|state| {
            state.settings.iter().map(|call| (call.path.clone(), call.expression.clone())).collect()
        });
        (self.runtime.control_flags(), self.runtime.waypoints().len(), settings)
    }

    // the outcome of one key or press on a fresh mod; a new thread has a fresh fake manager
    fn outcome_of(action: KeybindAction, press: bool) -> (ControlFlags, usize, Vec<(String, String)>) {
        std::thread::spawn(move || {
            let mut deck = Self::new();
            let before = deck.outcome();
            if press {
                deck.press(action);
            } else {
                deck.key(action);
            }
            let after = deck.outcome();
            assert_ne!(before, after, "{} changed nothing", action.id());
            deck.session.shutdown();
            after
        })
        .join()
        .unwrap()
    }
}

#[test]
fn the_controls_replace_the_buttons_of_the_keybinds() {
    let deck = Deck::new();

    let published = FakeControlsTable::published();

    let ids: Vec<&str> = published.iter().map(|control| control.id.as_str()).collect();
    assert_eq!(ids, KeybindAction::ALL.map(KeybindAction::id));
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len(), "an id is used twice: {ids:?}");
    // the fake lists a refused control too; only an accepted one has a number
    for id in ids {
        assert!(FakeControlsTable::id_of(id).is_some(), "the manager refused {id}");
    }
    let toggles: Vec<&str> = published
        .iter()
        .filter(|control| control.kind == ControlKind::Toggle as u32)
        .map(|control| control.id.as_str())
        .collect();
    assert_eq!(toggles, ["toggle_world_map", "toggle_minimap", "toggle_cave", "toggle_coordinates", "cycle_players"]);
    deck.session.shutdown();
}

#[test]
fn a_press_does_the_same_as_the_key() {
    for action in KeybindAction::ALL {
        assert_eq!(Deck::outcome_of(action, true), Deck::outcome_of(action, false), "{}", action.id());
    }
}

#[test]
fn a_press_with_a_step_is_ignored() {
    let mut deck = Deck::new();

    FakeControlsTable::press(Deck::id(KeybindAction::ToggleMinimap), 1);
    deck.tick();

    assert!(deck.runtime.view_flags().show_minimap);
    deck.session.shutdown();
}

#[test]
fn state_follows_a_change_made_with_the_keyboard() {
    let mut deck = Deck::new();
    assert_eq!(Deck::shown(KeybindAction::ToggleMinimap), (true, true));
    assert_eq!(Deck::shown(KeybindAction::ToggleCave), (false, true));
    assert_eq!(Deck::shown(KeybindAction::ToggleCoordinates), (true, true));
    assert_eq!(Deck::shown(KeybindAction::ToggleWorldMap), (false, true));

    deck.key(KeybindAction::ToggleMinimap);
    deck.key(KeybindAction::ToggleCave);
    deck.key(KeybindAction::ToggleCoordinates);
    deck.key(KeybindAction::ToggleWorldMap);

    assert_eq!(Deck::shown(KeybindAction::ToggleMinimap), (false, true));
    assert_eq!(Deck::shown(KeybindAction::ToggleCave), (true, true));
    assert_eq!(Deck::shown(KeybindAction::ToggleCoordinates), (false, true));
    assert_eq!(Deck::shown(KeybindAction::ToggleWorldMap), (true, true));
    deck.session.shutdown();
}

#[test]
fn state_follows_a_change_made_in_the_settings_screen() {
    let mut deck = Deck::new();
    FakeTable::set_config("mini_map {\n  show_coordinates = false\n}\nworld_map {\n  show_coordinates = false\n}\n");

    FakeTable::push_event(ModEvent::SettingsChanged { paths: 1 });
    deck.tick();

    assert_eq!(Deck::shown(KeybindAction::ToggleCoordinates), (false, true));
    deck.session.shutdown();
}

#[test]
fn a_tick_with_no_change_sends_no_state() {
    let mut deck = Deck::new();
    let sent = FakeControlsTable::states().len();

    deck.tick();

    assert_eq!(FakeControlsTable::states().len(), sent);
    deck.session.shutdown();
}

#[test]
fn all_are_unavailable_out_of_a_world() {
    let mut deck = Deck::new();
    deck.runtime.leave_world();
    deck.input.player = PlayerSnapshot::default();
    deck.tick();

    for action in KeybindAction::ALL {
        assert!(!Deck::shown(action).1, "{}", action.id());
        let before = deck.outcome();
        deck.press(action);
        assert_eq!(deck.outcome(), before, "{}", action.id());
    }
    deck.session.shutdown();
}

#[test]
fn all_are_unavailable_while_a_game_screen_is_open() {
    let mut deck = Deck::new();
    deck.input.mouse_grabbed = false;
    deck.tick();

    for action in KeybindAction::ALL {
        assert!(!Deck::shown(action).1, "{}", action.id());
    }
    deck.session.shutdown();
}

#[test]
fn zoom_and_waypoint_are_unavailable_over_the_open_world_map() {
    let mut deck = Deck::new();
    deck.press(KeybindAction::ToggleWorldMap);
    // the game gives up the mouse while the map is open
    deck.input.mouse_grabbed = false;
    deck.tick();

    for action in KeybindAction::ALL {
        let usable = !matches!(action, KeybindAction::ZoomIn | KeybindAction::ZoomOut | KeybindAction::AddWaypoint);
        assert_eq!(Deck::shown(action).1, usable, "{}", action.id());
    }
    deck.press(KeybindAction::ToggleWorldMap);
    assert!(!deck.runtime.view_flags().world_map_open);
    deck.session.shutdown();
}

#[test]
fn a_zoom_control_is_unavailable_at_its_limit() {
    let mut config = Config::default();
    config.mini_map.radius_chunks = config.mini_map.min_radius_chunks;
    let mut deck = Deck::with_config(config);
    assert!(!Deck::shown(KeybindAction::ZoomIn).1);
    assert!(Deck::shown(KeybindAction::ZoomOut).1);

    deck.press(KeybindAction::ZoomOut);

    assert!(Deck::shown(KeybindAction::ZoomIn).1);
    deck.session.shutdown();
}

#[test]
fn add_waypoint_is_unavailable_with_waypoints_off() {
    let mut config = Config::default();
    config.waypoints.enabled = false;
    let deck = Deck::with_config(config);

    assert!(!Deck::shown(KeybindAction::AddWaypoint).1);
    deck.session.shutdown();
}

#[test]
fn a_disabled_mod_has_no_usable_control() {
    let mut deck = Deck::new();
    FakeTable::push_event(ModEvent::Disabled);
    deck.tick();

    for action in KeybindAction::ALL {
        assert!(!Deck::shown(action).1, "{}", action.id());
    }
    deck.press(KeybindAction::ToggleMinimap);
    assert!(deck.runtime.view_flags().show_minimap);
    deck.session.shutdown();
}

// the world map's layer, drawn the way the manager draws it
struct MapScreen {
    harness: UiHarness,
    out: PassOutput,
    time: f64,
}

impl MapScreen {
    const CENTRE: (f32, f32) = (640.0, 360.0);

    fn new() -> Self {
        Self { harness: UiHarness::new(), out: PassOutput::new(), time: 0.0 }
    }

    fn frame(&mut self, deck: &Deck, cursor: (f32, f32), left: bool, events: &[HarnessEvent]) {
        self.time += 0.016;
        let time = self.time;
        let input = HarnessInput {
            time_s: time,
            foreground: true,
            events,
            ..HarnessInput::new((1280.0, 720.0), cursor, left, &[])
        };
        let layer =
            LayerInput { layer: MapLayer::Overlay, width: 1280, height: 720, pixels_per_point: 1.0, time_secs: time };
        self.harness.run(&input, &mut self.out, |ctx| {
            deck.runtime.paint_layer(ctx, &layer);
        });
    }

    // clicks the last text that is exactly `text`, then draws until the click has taken
    fn click_text(&mut self, deck: &mut Deck, text: &str) {
        for _ in 0..200 {
            deck.tick();
            self.frame(deck, Self::CENTRE, false, &[]);
            let found = self.out.text_rects.iter().rev().find(|shown| self.out.text_of(shown) == text);
            if let Some(rect) = found.map(|shown| shown.rect) {
                let at = ((rect[0] + rect[2]) * 0.5, (rect[1] + rect[3]) * 0.5);
                self.frame(deck, at, false, &[]);
                self.click(deck, at);
                return;
            }
        }
        panic!("{text} is not shown");
    }

    fn click(&mut self, deck: &Deck, at: (f32, f32)) {
        self.frame(deck, at, true, &[]);
        self.frame(deck, at, false, &[]);
        self.frame(deck, Self::CENTRE, false, &[]);
        self.frame(deck, Self::CENTRE, false, &[]);
    }
}

#[test]
fn a_control_that_would_do_nothing_while_typing_on_the_world_map_is_unavailable() {
    let mut deck = Deck::new();
    let mut screen = MapScreen::new();
    deck.press(KeybindAction::ToggleWorldMap);
    deck.input.mouse_grabbed = false;
    screen.click_text(&mut deck, "Waypoints");
    screen.click_text(&mut deck, "Search waypoints");
    screen.frame(&deck, MapScreen::CENTRE, false, &[HarnessEvent::Text('m')]);
    screen.frame(&deck, MapScreen::CENTRE, false, &[]);
    deck.tick();

    for action in KeybindAction::ALL {
        assert!(!Deck::shown(action).1, "{} while typing", action.id());
    }

    // a click on the map takes the keyboard from the search field
    screen.click(&deck, MapScreen::CENTRE);
    screen.frame(&deck, MapScreen::CENTRE, false, &[]);
    deck.tick();

    for action in KeybindAction::ALL {
        let usable = !matches!(action, KeybindAction::ZoomIn | KeybindAction::ZoomOut | KeybindAction::AddWaypoint);
        assert_eq!(Deck::shown(action).1, usable, "{} after typing", action.id());
    }
    deck.session.shutdown();
}

#[test]
fn the_players_button_shows_off_everyone_or_chosen() {
    let mut deck = Deck::new();
    let mut seen = vec![Deck::text(KeybindAction::CyclePlayers)];

    for _ in 0..3 {
        deck.press(KeybindAction::CyclePlayers);
        seen.push(Deck::text(KeybindAction::CyclePlayers));
    }

    assert_eq!(seen, ["Off", "Everyone", "Chosen", "Off"]);
    deck.session.shutdown();
}

#[test]
fn the_players_button_is_on_when_not_off() {
    let mut deck = Deck::new();
    let mut seen = vec![Deck::shown(KeybindAction::CyclePlayers).0];

    for _ in 0..3 {
        deck.press(KeybindAction::CyclePlayers);
        seen.push(Deck::shown(KeybindAction::CyclePlayers).0);
    }

    assert_eq!(seen, [false, true, true, false]);
    deck.session.shutdown();
}

#[test]
fn the_players_button_is_not_available_without_faces() {
    let mut deck = Deck::new();
    deck.runtime.players_source(PlayersSource { reads: true, faces: false, own_actor: None });
    deck.tick();

    assert!(!Deck::shown(KeybindAction::CyclePlayers).1);
    let before = deck.outcome();
    deck.press(KeybindAction::CyclePlayers);
    assert_eq!(deck.outcome(), before);
    deck.session.shutdown();
}
