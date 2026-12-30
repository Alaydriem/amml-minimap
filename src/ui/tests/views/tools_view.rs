use amml_ui::draw::{TextStyle, TypeSize};
use amml_ui::font::{FontFace, FontSource};
use amml_ui::theme::Theme;
use minimap_core::structs::player::{PlayersState, ShowPlayers};
use minimap_core::structs::ui::{HoverInfo, MapAction};

use crate::support::Scene;

#[test]
fn the_slime_row_is_hidden_outside_the_overworld() {
    let mut scene = Scene::new(false);
    scene.dim = 1;
    scene.settle();

    assert!(!scene.mesh.draws_text("Slime chunks"));
    assert!(scene.mesh.draws_text("Nether"));
    assert!(scene.mesh.draws_text("Chunk grid"));
}

#[test]
fn a_click_on_a_switch_label_returns_its_action() {
    let mut scene = Scene::new(false);
    scene.settle();

    let grid = scene.click("Chunk grid");
    let slime = scene.click("Slime chunks");
    let list = scene.click("Waypoints");

    assert_eq!(
        (grid, slime, list),
        (vec![MapAction::ToggleGrid], vec![MapAction::ToggleSlime], vec![MapAction::ToggleList])
    );
}

#[test]
fn the_overlay_rows_say_zoom_in_below_the_overlay_zoom() {
    let mut scene = Scene::new(false);
    scene.view.zoom = 0.2;
    scene.settle();

    assert!(scene.mesh.draws_text("zoom in"));
}

#[test]
fn a_long_biome_name_wraps_inside_the_card() {
    let mut scene = Scene::new(false);
    scene.settle();
    let title = scene.right_of("World map");
    // with no hover the rows show a dash at the right edge of the card's content
    let edge = scene.right_of("\u{2014}");
    let biome = "Windswept Gravelly Hills Beyond The Old Growth Birch Forest";
    scene.hover = Some(HoverInfo { block: (214, -88), chunk: (13, -6), biome: Some(biome) });

    scene.settle();

    assert_eq!(scene.right_of("World map"), title, "the card grew wider");
    let parts: Vec<_> = scene.mesh.text_rects.iter().filter(|t| biome.contains(scene.mesh.text_of(t).trim())).collect();
    assert!(!parts.is_empty(), "the biome is not drawn");
    assert!(parts.iter().all(|t| t.rect[2] <= edge + 0.5), "the biome runs past the card: {parts:?}");
    let label = scene.right_of("Biome");
    assert!(parts.iter().all(|t| t.rect[0] >= label), "the biome runs over its label: {parts:?}");
}

#[test]
fn without_a_hover_the_info_rows_show_dashes() {
    let mut scene = Scene::new(false);
    scene.settle();

    let dashes = scene.mesh.text_rects.iter().filter(|t| scene.mesh.text_of(t) == "\u{2014}").count();
    assert_eq!(dashes, 3);
}

#[test]
fn the_card_returns_the_players_to_show_that_is_clicked() {
    let mut scene = Scene::new(false);
    scene.settle();

    assert!(scene.mesh.draws_text("Show players"));
    let everyone = scene.click("Everyone");
    scene.view.show_players = ShowPlayers::Everyone;
    let chosen = scene.click("Chosen");
    let same = scene.click("Everyone");

    assert_eq!(everyone, vec![MapAction::SetShowPlayers(ShowPlayers::Everyone)]);
    assert_eq!(chosen, vec![MapAction::SetShowPlayers(ShowPlayers::Chosen)]);
    assert_eq!(same, vec![]);
}

// the switch with `state`: what it says, and what clicks on its two other values return
fn disabled(state: PlayersState) -> (Scene, Vec<MapAction>) {
    let mut scene = Scene::new(false);
    scene.players_state = state;
    scene.settle();
    let mut actions = scene.click("Everyone");
    actions.extend(scene.click("Chosen"));
    (scene, actions)
}

#[test]
fn the_switch_is_disabled_with_needs_the_heads_mod() {
    let (scene, actions) = disabled(PlayersState::NoProvider);

    assert!(scene.mesh.draws_text("Needs the Heads mod"));
    assert_eq!(actions, vec![]);
}

#[test]
fn the_switch_is_disabled_with_needs_a_newer_amml_or_game_version() {
    let (scene, actions) = disabled(PlayersState::NoGameRead);

    assert!(scene.mesh.draws_text("Needs a newer AMML or game version"));
    assert!(!scene.mesh.draws_text("Needs the Heads mod"));
    assert_eq!(actions, vec![]);
}

#[test]
fn the_players_row_counts_chosen_of_listed_and_opens_the_list() {
    let mut scene = Scene::new(false);
    scene.join(2, "Alex");
    scene.join(3, "Riley");
    scene.choose(9, "Jo");
    scene.settle();

    assert!(scene.mesh.draws_text("1 of 3"));
    assert!(!scene.mesh.draws_text("Alex"));
    assert_eq!(scene.click("Players"), vec![MapAction::TogglePlayerList]);
}

// the game's font is much wider than egui's own
#[test]
fn the_players_switch_and_its_label_are_whole_in_the_game_font() {
    let mut scene = Scene::new(false);
    Theme::install(scene.harness.context(), FontSource::Embedded);
    scene.settle();

    for (text, size, face) in [
        ("Show players", TypeSize::Body, FontFace::Regular),
        ("Off", TypeSize::Note, FontFace::Semibold),
        ("Everyone", TypeSize::Note, FontFace::Regular),
        ("Chosen", TypeSize::Note, FontFace::Regular),
    ] {
        let font = TextStyle::new(size, face).font_id();
        let whole = scene
            .harness
            .context()
            .fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE).size().x);
        let shown = scene.mesh.text_rect(text).map_or(0.0, |rect| rect[2] - rect[0]);
        assert!(shown >= whole - 2.0, "{text:?} is cut: {shown} of {whole} wide");
    }
}

// the game's font is the widest the card is drawn with, and the card has one width
#[test]
fn the_game_version_note_is_whole_and_inside_the_card_in_the_game_font() {
    let mut scene = Scene::new(false);
    Theme::install(scene.harness.context(), FontSource::Embedded);
    scene.players_state = PlayersState::NoGameRead;
    scene.settle();
    let text = "Needs a newer AMML or game version";
    // with no hover the rows show a dash at the right edge of the card's content
    let edge = scene.right_of("\u{2014}");

    let rect = scene.mesh.text_rect(text).expect("the note is not drawn");

    let font = TextStyle::new(TypeSize::Note, FontFace::Regular).font_id();
    let wrapped = scene
        .harness
        .context()
        .fonts_mut(|fonts| fonts.layout(text.to_owned(), font, egui::Color32::WHITE, edge - rect[0]).size());
    assert!(rect[2] <= edge + 0.5, "the note runs past the card: {rect:?} {edge}");
    // the drawn glyphs are a few pixels narrower and lower than the layout that holds them
    assert!(rect[2] - rect[0] >= wrapped.x - 10.0, "the note is cut: {rect:?} {wrapped:?}");
    assert!(rect[3] - rect[1] >= wrapped.y - 10.0, "a line of the note is not drawn: {rect:?} {wrapped:?}");
    let next = scene.mesh.text_rect("Players").expect("the players row is not drawn");
    assert!(rect[3] <= next[1], "the note runs into the row under it: {rect:?} {next:?}");
}

#[test]
fn a_press_on_chosen_opens_the_player_list_when_it_is_chosen_already() {
    let mut scene = Scene::new(false);
    scene.view.show_players = ShowPlayers::Chosen;
    scene.settle();

    assert_eq!(scene.click("Chosen"), vec![MapAction::SetShowPlayers(ShowPlayers::Chosen)]);
}
