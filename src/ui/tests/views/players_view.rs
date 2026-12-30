use minimap_core::structs::ui::MapAction;
use minimap_ui::id::MinimapUiId;
use minimap_ui::testing::HarnessEvent;
use minimap_ui::views::ToolsView;

use crate::support::Scene;

const CLOSE: &str = "\u{e8bb}";

// three players, the player list open and laid out
fn scene() -> Scene {
    let mut scene = Scene::new(false);
    scene.join(2, "Alex");
    scene.join(3, "Riley");
    scene.choose(9, "Jo");
    scene.open_players();
    scene.settle();
    scene
}

// the switch of the row that shows `name`: at the right edge of the list's card, level with the name
fn switch_of(scene: &Scene, name: &str) -> (f32, f32) {
    let close = scene.mesh.text_rects.iter().rev().find(|t| scene.mesh.text_of(t) == CLOSE);
    let right = close.map(|t| (t.rect[0] + t.rect[2]) * 0.5).unwrap_or_else(|| panic!("no close button"));
    (right - 10.0, scene.centre_of(name).1)
}

fn press(scene: &mut Scene, at: (f32, f32)) -> Vec<MapAction> {
    scene.frame(at, false, &[]);
    scene.frame(at, true, &[]);
    scene.frame(at, false, &[]);
    scene.actions.clone()
}

fn top_of(scene: &Scene, name: &str) -> f32 {
    scene.mesh.text_rect(name).map(|rect| rect[1]).unwrap_or_else(|| panic!("{name} not drawn"))
}

#[test]
fn the_rows_show_chosen_first_and_who_is_offline() {
    let scene = scene();

    let (jo, alex, riley) = (top_of(&scene, "Jo"), top_of(&scene, "Alex"), top_of(&scene, "Riley"));
    let offline = scene.mesh.text_rects.iter().filter(|t| scene.mesh.text_of(t) == "offline").count();

    assert!(jo < alex && alex < riley, "{jo} {alex} {riley}");
    assert_eq!(offline, 1);
    assert!((scene.centre_of("offline").1 - scene.centre_of("Jo").1).abs() < 4.0);
}

#[test]
fn a_row_switch_returns_the_row_it_was_pressed_on() {
    let mut scene = scene();

    let at = switch_of(&scene, "Riley");
    let actions = press(&mut scene, at);

    assert_eq!(actions, vec![MapAction::ToggleChosen(2)]);
}

#[test]
fn a_switch_whose_row_moved_during_the_press_picks_nobody_else() {
    let mut scene = scene();
    let at = switch_of(&scene, "Alex");
    scene.frame(at, false, &[]);
    scene.frame(at, true, &[]);

    // Riley is now where Alex was
    scene.leave(2);
    scene.frame(at, false, &[]);

    assert_eq!(scene.actions, vec![]);
}

#[test]
fn an_empty_name_shows_as_an_unnamed_player() {
    let mut scene = Scene::new(false);
    scene.join(2, "  ");
    scene.open_players();

    scene.settle();

    assert!(scene.mesh.draws_text("Unnamed player"));
}

#[test]
fn a_long_name_stays_inside_the_card() {
    let mut scene = Scene::new(false);
    let long = "W".repeat(64);
    scene.join(2, &long);
    scene.choose(9, &"\u{5d0}".repeat(64));
    scene.open_players();

    scene.settle();

    let ctx = scene.harness.context();
    let card = ctx.memory(|memory| memory.area_rect(MinimapUiId::Players.id())).unwrap_or(egui::Rect::NOTHING);
    assert!(card.width() <= ToolsView::WIDTH + 0.5, "the card grew to {}", card.width());
    let switch = switch_of(&scene, "offline");
    for text in scene.mesh.text_rects.iter().filter(|t| scene.mesh.text_of(t).starts_with(['W', '\u{5d0}'])) {
        assert!(text.rect[2] < switch.0 - 17.0, "the name runs under its switch: {:?}", text.rect);
    }
}

#[test]
fn the_close_button_of_the_player_list_returns_toggle_player_list() {
    let mut scene = scene();

    let actions = scene.click(CLOSE);

    assert_eq!(actions, vec![MapAction::TogglePlayerList]);
}

#[test]
fn typing_in_the_player_search_filters_the_rows_and_holds_the_keyboard() {
    let mut scene = scene();
    scene.click("Search players");

    scene.frame((1200.0, 700.0), false, &[HarnessEvent::Text('a'), HarnessEvent::Text('l')]);
    scene.frame((1200.0, 700.0), false, &[]);

    assert_eq!(scene.painter.player_search(), "al");
    assert!(scene.mesh.wants_keyboard);
    assert!(scene.mesh.draws_text("Alex"));
    assert!(!scene.mesh.draws_text("Riley"));
}

#[test]
fn a_search_that_finds_no_player_says_so() {
    let mut scene = scene();
    scene.click("Search players");

    scene.frame((1200.0, 700.0), false, &[HarnessEvent::Text('q')]);
    scene.frame((1200.0, 700.0), false, &[]);

    assert!(scene.mesh.draws_text("No players to show"));
}

#[test]
fn only_the_rows_in_view_are_drawn() {
    let mut scene = Scene::new(false);
    for actor in 2..102 {
        scene.join(actor, &format!("player{actor:03}"));
    }
    scene.open_players();

    scene.settle();

    let drawn = scene.mesh.text_rects.iter().filter(|t| scene.mesh.text_of(t).starts_with("player")).count();
    let shown = scene.painter.player_rows();
    assert!(drawn > 2 && drawn < 30, "{drawn}");
    assert_eq!((shown.start, shown.len()), (0, drawn));
}

#[test]
fn a_row_with_a_face_draws_it_from_the_face_texture() {
    let mut scene = scene();
    let without = scene.mesh.textured().count();

    scene.face(2);
    scene.settle();

    assert_eq!(without, 0);
    let mesh = scene.mesh.textured().next().expect("a textured mesh");
    let level = scene.centre_of("Alex").1;
    assert!(mesh.vertices.iter().all(|v| (v.pos.y - level).abs() <= 14.0), "the face is not in Alex's row");
}

#[test]
fn a_closed_list_shows_no_rows_in_view() {
    let mut scene = scene();
    scene.open_players();

    scene.settle();

    assert!(scene.painter.player_rows().is_empty());
    assert!(!scene.mesh.draws_text("Riley"));
}
