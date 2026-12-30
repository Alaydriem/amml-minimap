use minimap_core::services::players::ChosenPlayers;
use minimap_core::services::ui::MapUi;
use minimap_core::services::waypoints::WaypointStore;
use minimap_core::structs::export::ExportKind;
use minimap_core::structs::player::{PlayerKey, ShowPlayers};
use minimap_core::structs::ui::{MapAction, MenuItem, MenuTarget, MessageKind, MessageText, OpenList, PlayerRow};
use minimap_core::structs::view::ViewState;
use minimap_core::structs::waypoint::WaypointSource;

const AT: (f32, f32) = (300.0, 200.0);
const GROUND: MenuTarget = MenuTarget::Ground { dim: 0, x: 38, y: 71, z: -26 };
const NOW: u64 = 1_792_138_360;

// a panel's action, with `name` as the dialog's typed name
fn act(ui: &mut MapUi, store: &mut WaypointStore, action: MapAction, name: &str) {
    ui.apply(action, name, 0, &mut ViewState::new(5), store, NOW);
}

// the menu row holding `item`, as the menu view reports a click on it
fn choose(ui: &mut MapUi, store: &mut WaypointStore, item: MenuItem) {
    assert!(ui.menu().expect("an open menu").items.contains(&item));
    act(ui, store, MapAction::Choose(item), "");
}

fn with_home() -> (MapUi, WaypointStore, minimap_core::structs::waypoint::WaypointId) {
    let mut store = WaypointStore::new(8, 1);
    store.add("Other", 0, (0, 64, 0), WaypointSource::Manual, NOW).unwrap();
    let home = store.add("Home", 0, (5, 70, 6), WaypointSource::Manual, NOW).unwrap();
    store.add("Third", 0, (9, 64, 9), WaypointSource::Manual, NOW).unwrap();
    (MapUi::new(1.0), store, home)
}

#[test]
fn add_here_opens_the_dialog_at_the_column_and_save_keeps_the_typed_name_and_picks() {
    let mut store = WaypointStore::new(8, 1);
    let mut ui = MapUi::new(1.0);
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::AddWaypoint);
    let dialog = ui.dialog().expect("the dialog");
    assert_eq!(dialog.position, (38, 71, -26));
    assert_eq!(dialog.colour, store.next_colour());
    assert!(dialog.initial_name.is_empty());
    assert!(ui.menu().is_none());
    act(&mut ui, &mut store, MapAction::DialogColour(WaypointStore::PALETTE[3]), "");
    act(&mut ui, &mut store, MapAction::DialogEdge, "");
    act(&mut ui, &mut store, MapAction::SaveDialog, "Base");
    assert!(ui.dialog().is_none());
    let saved = &store.waypoints()[0];
    assert_eq!((saved.name.as_str(), saved.x, saved.y, saved.z), ("Base", 38, 71, -26));
    assert_eq!(saved.colour, WaypointStore::PALETTE[3]);
    assert!(!saved.show_on_edge && saved.show_distance);
    assert_eq!(saved.source, WaypointSource::Manual);
}

#[test]
fn a_blank_name_saves_as_the_next_waypoint_number() {
    let mut store = WaypointStore::new(8, 1);
    let mut ui = MapUi::new(1.0);
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::AddWaypoint);
    act(&mut ui, &mut store, MapAction::SaveDialog, "");
    assert_eq!(store.waypoints()[0].name, "Waypoint 1");
}

#[test]
fn each_dialog_opened_gets_a_new_serial() {
    let (mut ui, mut store, home) = with_home();
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::AddWaypoint);
    let first = ui.dialog().unwrap().serial;
    act(&mut ui, &mut store, MapAction::CancelDialog, "");
    ui.open_menu(AT, MenuTarget::Marker(home));
    choose(&mut ui, &mut store, MenuItem::EditWaypoint);
    assert!(ui.dialog().unwrap().serial > first);
}

#[test]
fn close_menu_closes_the_menu_without_choosing() {
    let mut store = WaypointStore::new(8, 1);
    let mut ui = MapUi::new(1.0);
    ui.open_menu(AT, GROUND);
    act(&mut ui, &mut store, MapAction::CloseMenu, "");
    assert!(!ui.is_open() && ui.dialog().is_none());
}

#[test]
fn copy_coordinates_puts_x_tilde_z_for_ground_and_x_y_z_for_a_marker() {
    let (mut ui, mut store, home) = with_home();
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::CopyCoordinates);
    assert_eq!(ui.take_clipboard().as_deref(), Some("38, ~, -26"));
    assert_eq!(ui.message().unwrap().text, MessageText::Plain("Copied 38, ~, -26".to_string()));
    assert_eq!(ui.message().unwrap().kind, MessageKind::Done);
    assert!(ui.take_clipboard().is_none());
    ui.open_menu(AT, MenuTarget::Marker(home));
    choose(&mut ui, &mut store, MenuItem::CopyCoordinates);
    assert_eq!(ui.take_clipboard().as_deref(), Some("5, 70, 6"));
}

#[test]
fn remove_shows_how_to_undo_and_undo_remove_puts_it_back_in_its_place() {
    let (mut ui, mut store, home) = with_home();
    ui.open_menu(AT, MenuTarget::Marker(home));
    choose(&mut ui, &mut store, MenuItem::RemoveWaypoint);
    assert_eq!(store.len(), 2);
    assert_eq!(ui.message().unwrap().text, MessageText::Plain("Removed \"Home\" - press Ctrl+Z to undo".to_string()));
    assert_eq!(ui.message().unwrap().kind, MessageKind::Info);
    assert!(ui.can_undo());
    act(&mut ui, &mut store, MapAction::UndoRemove, "");
    assert_eq!(store.waypoints()[1].id, home);
    assert_eq!(ui.message().unwrap().text, MessageText::Plain("Restored \"Home\"".to_string()));
    assert!(!ui.can_undo());
}

#[test]
fn the_undo_runs_out_with_its_message() {
    let (mut ui, mut store, home) = with_home();
    ui.open_menu(AT, MenuTarget::Marker(home));
    choose(&mut ui, &mut store, MenuItem::RemoveWaypoint);
    ui.tick(MapUi::MESSAGE_SECONDS - 0.1);
    assert!(ui.message().is_some());
    ui.tick(0.2);
    assert!(ui.message().is_none());
    act(&mut ui, &mut store, MapAction::UndoRemove, "");
    assert_eq!(store.len(), 2);
}

#[test]
fn edit_changes_the_name_colour_and_flags_but_not_the_place() {
    let (mut ui, mut store, home) = with_home();
    ui.open_menu(AT, MenuTarget::Marker(home));
    choose(&mut ui, &mut store, MenuItem::EditWaypoint);
    assert_eq!(ui.dialog().unwrap().initial_name, "Home");
    act(&mut ui, &mut store, MapAction::DialogColour(WaypointStore::PALETTE[5]), "");
    act(&mut ui, &mut store, MapAction::DialogDistance, "");
    act(&mut ui, &mut store, MapAction::SaveDialog, "Homy");
    let edited = store.get(home).unwrap();
    assert_eq!((edited.name.as_str(), edited.x, edited.y, edited.z), ("Homy", 5, 70, 6));
    assert_eq!(edited.colour, WaypointStore::PALETTE[5]);
    assert!(!edited.show_distance && edited.show_on_edge);
    assert_eq!(store.len(), 3);
}

#[test]
fn hiding_waypoints_flips_the_menu_label_and_says_so() {
    let mut store = WaypointStore::new(8, 1);
    let mut ui = MapUi::new(1.0);
    assert_eq!(MenuItem::ToggleWaypoints.label(ui.waypoints_shown()), "Hide waypoints");
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::ToggleWaypoints);
    assert!(!ui.waypoints_shown());
    assert_eq!(ui.message().unwrap().text, MessageText::Plain("Waypoints hidden".to_string()));
    assert_eq!(MenuItem::ToggleWaypoints.label(ui.waypoints_shown()), "Show waypoints");
    ui.reset();
    assert!(!ui.waypoints_shown());
}

#[test]
fn a_save_on_a_full_world_keeps_the_dialog_and_says_why() {
    let mut store = WaypointStore::new(1, 1);
    store.add("Only", 0, (0, 64, 0), WaypointSource::Manual, NOW).unwrap();
    let mut ui = MapUi::new(1.0);
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::AddWaypoint);
    act(&mut ui, &mut store, MapAction::SaveDialog, "Two");
    assert!(ui.dialog().is_some());
    assert_eq!(ui.message().unwrap().text, MessageText::Plain("This world already has 1 waypoints".to_string()));
    assert_eq!(store.len(), 1);
}

#[test]
fn closing_the_map_drops_the_menu_and_dialog_but_keeps_the_message() {
    let (mut ui, mut store, home) = with_home();
    ui.open_menu(AT, MenuTarget::Marker(home));
    choose(&mut ui, &mut store, MenuItem::RemoveWaypoint);
    ui.open_menu(AT, GROUND);
    ui.close();
    assert!(!ui.is_open());
    assert!(ui.message().is_some());
    ui.reset();
    assert!(ui.message().is_none());
}

#[test]
fn the_export_items_hand_their_kind_to_the_runtime_once() {
    let mut store = WaypointStore::new(8, 1);
    let mut ui = MapUi::new(1.0);
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::ExportArea);
    assert!(!ui.is_open());
    assert_eq!(ui.take_export(), Some(ExportKind::Area));
    assert_eq!(ui.take_export(), None);
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::ExportView);
    assert_eq!(ui.take_export(), Some(ExportKind::View));
}

fn apply(ui: &mut MapUi, view: &mut minimap_core::structs::view::ViewState, action: MapAction, dim: i32) {
    let mut store = WaypointStore::new(8, 1);
    ui.apply(action, "", dim, view, &mut store, NOW);
}

#[test]
fn slime_chunks_switch_only_in_the_overworld_and_the_grid_switches_anywhere() {
    let (mut ui, mut view) = (MapUi::new(1.0), minimap_core::structs::view::ViewState::new(5));

    apply(&mut ui, &mut view, MapAction::ToggleSlime, 1);
    let in_nether = view.show_slime_chunks;
    apply(&mut ui, &mut view, MapAction::ToggleSlime, 0);
    apply(&mut ui, &mut view, MapAction::ToggleGrid, 2);

    assert!(!in_nether);
    assert!(view.show_slime_chunks && view.show_chunk_grid);
}

#[test]
fn centre_on_holds_the_map_on_the_point() {
    let (mut ui, mut view) = (MapUi::new(1.0), minimap_core::structs::view::ViewState::new(5));

    apply(&mut ui, &mut view, MapAction::CentreOn { x: 40.5, z: 8.5 }, 0);

    assert_eq!(view.anchor, Some((40.5, 8.5)));
}

#[test]
fn the_list_stays_open_when_the_map_closes_and_closes_when_the_world_is_left() {
    let (mut ui, mut view) = (MapUi::new(1.0), minimap_core::structs::view::ViewState::new(5));
    apply(&mut ui, &mut view, MapAction::ToggleList, 0);

    ui.close();
    let after_close = ui.list_open();
    ui.reset();

    assert!(after_close);
    assert!(!ui.list_open());
}

#[test]
fn close_world_map_closes_the_map_its_menu_and_its_dialog() {
    let mut store = WaypointStore::new(8, 1);
    let mut ui = MapUi::new(1.0);
    let mut view = ViewState { world_map_open: true, anchor: Some((1.0, 2.0)), ..ViewState::new(5) };
    ui.open_menu(AT, GROUND);
    choose(&mut ui, &mut store, MenuItem::AddWaypoint);

    ui.apply(MapAction::CloseWorldMap, "", 0, &mut view, &mut store, NOW);

    assert!(!view.world_map_open && view.anchor.is_none());
    assert!(!ui.is_open());
}

fn players(names: &[&str], chosen: &ChosenPlayers) -> Vec<PlayerRow> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let key = PlayerKey::Xuid((*name).to_owned());
            PlayerRow { chosen: chosen.contains(&key), key, name: (*name).to_owned(), actor: Some(i as i64 + 2) }
        })
        .collect()
}

#[test]
fn opening_players_closes_waypoints() {
    let (mut ui, mut view) = (MapUi::new(1.0), ViewState::new(5));
    apply(&mut ui, &mut view, MapAction::ToggleList, 0);

    apply(&mut ui, &mut view, MapAction::TogglePlayerList, 0);
    let players = (ui.open_list(), ui.list_open());
    apply(&mut ui, &mut view, MapAction::ToggleList, 0);
    let waypoints = ui.open_list();
    apply(&mut ui, &mut view, MapAction::TogglePlayerList, 0);
    apply(&mut ui, &mut view, MapAction::TogglePlayerList, 0);

    assert_eq!(players, (OpenList::Players, false));
    assert_eq!(waypoints, OpenList::Waypoints);
    assert_eq!(ui.open_list(), OpenList::None);
}

#[test]
fn leaving_the_world_closes_the_player_list() {
    let (mut ui, mut view) = (MapUi::new(1.0), ViewState::new(5));
    apply(&mut ui, &mut view, MapAction::TogglePlayerList, 0);

    ui.reset();

    assert_eq!(ui.open_list(), OpenList::None);
}

#[test]
fn the_card_sets_which_players_are_shown() {
    let (mut ui, mut view) = (MapUi::new(1.0), ViewState::new(5));

    apply(&mut ui, &mut view, MapAction::SetShowPlayers(ShowPlayers::Chosen), 0);

    assert_eq!(view.show_players, ShowPlayers::Chosen);
}

#[test]
fn a_full_list_shows_a_message_and_adds_nobody() {
    let mut chosen = ChosenPlayers::new();
    for i in 0..ChosenPlayers::CAPACITY {
        chosen.toggle(&PlayerKey::Xuid(format!("old{i}")), "old").unwrap();
    }
    let rows = players(&["Alex"], &chosen);
    let mut ui = MapUi::new(1.0);

    ui.toggle_chosen(&rows, 0, &mut chosen);

    assert_eq!(chosen.entries().len(), ChosenPlayers::CAPACITY);
    assert!(!chosen.contains(&rows[0].key));
    assert_eq!(ui.message().unwrap().text, MessageText::ChosenFull(ChosenPlayers::CAPACITY));
}

#[test]
fn a_row_switch_changes_the_player_of_that_row_to_the_other_state() {
    let mut chosen = ChosenPlayers::new();
    let rows = players(&["Alex", "Bo"], &chosen);
    let mut ui = MapUi::new(1.0);

    ui.toggle_chosen(&rows, 1, &mut chosen);
    // the same rows again, not yet rebuilt: the switch that showed off asks for on, not for a flip
    ui.toggle_chosen(&rows, 1, &mut chosen);
    ui.toggle_chosen(&rows, 7, &mut chosen);

    let names: Vec<&str> = chosen.entries().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Bo"]);
    assert!(ui.message().is_none());
}

#[test]
fn a_press_on_chosen_opens_the_player_list() {
    let (mut ui, mut view) = (MapUi::new(1.0), ViewState::new(5));
    let chosen = MapAction::SetShowPlayers(ShowPlayers::Chosen);
    apply(&mut ui, &mut view, MapAction::ToggleList, 0);

    apply(&mut ui, &mut view, chosen, 0);
    assert_eq!(ui.open_list(), OpenList::Players);
    // a second press keeps it open, and so do the other two choices
    for action in
        [chosen, MapAction::SetShowPlayers(ShowPlayers::Off), MapAction::SetShowPlayers(ShowPlayers::Everyone)]
    {
        apply(&mut ui, &mut view, action, 0);
        assert_eq!(ui.open_list(), OpenList::Players);
    }
}

#[test]
fn a_change_of_show_players_off_and_everyone_opens_no_list() {
    let (mut ui, mut view) = (MapUi::new(1.0), ViewState::new(5));

    for players in [ShowPlayers::Everyone, ShowPlayers::Off] {
        apply(&mut ui, &mut view, MapAction::SetShowPlayers(players), 0);
        assert_eq!(ui.open_list(), OpenList::None);
        assert!(ui.message().is_none());
    }
    apply(&mut ui, &mut view, MapAction::SetShowPlayers(ShowPlayers::Chosen), 0);
    assert!(ui.message().is_none());
}
