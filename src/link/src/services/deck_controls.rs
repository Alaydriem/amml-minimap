use amm_client::control::{ControlKind, ControlSpec, ControlState, ControlText};
use minimap_core::structs::input::KeybindAction;
use minimap_core::structs::player::ShowPlayers;
use minimap_core::structs::view::ControlFlags;
use minimap_runtime::structs::TickInput;

// the controls minimap shows on a button deck: one for each keybind, under the keybind's id, so it takes the place
// of the button the manager makes for that bind
pub struct DeckControls;

impl DeckControls {
    const ACCENT: &'static str = "#5CE383";

    // in the order of `KeybindAction::ALL`, so a control's index is its action's
    pub const SPECS: [ControlSpec; KeybindAction::ALL.len()] = [
        Self::spec(
            "toggle_world_map",
            "World map",
            ControlKind::Toggle,
            include_str!("../../../amml/icons/controls/world_map.svg"),
        ),
        Self::spec(
            "toggle_minimap",
            "Minimap",
            ControlKind::Toggle,
            include_str!("../../../amml/icons/controls/corner_map.svg"),
        ),
        Self::spec("zoom_in", "Zoom in", ControlKind::Button, include_str!("../../../amml/icons/controls/zoom_in.svg")),
        Self::spec(
            "zoom_out",
            "Zoom out",
            ControlKind::Button,
            include_str!("../../../amml/icons/controls/zoom_out.svg"),
        ),
        Self::spec(
            "add_waypoint",
            "Waypoint",
            ControlKind::Button,
            include_str!("../../../amml/icons/controls/waypoint.svg"),
        ),
        Self::spec(
            "toggle_cave",
            "Cave view",
            ControlKind::Toggle,
            include_str!("../../../amml/icons/controls/cave.svg"),
        ),
        Self::spec(
            "toggle_coordinates",
            "Coordinates",
            ControlKind::Toggle,
            include_str!("../../../amml/icons/controls/coordinates.svg"),
        ),
        Self::spec(
            "cycle_players",
            "Players",
            ControlKind::Toggle,
            include_str!("../../../amml/icons/controls/players.svg"),
        ),
    ];

    // what each control shows now, in the order of `SPECS`. A control is available when its keybind would act
    pub fn states(flags: ControlFlags, input: &TickInput) -> [ControlState; KeybindAction::ALL.len()] {
        KeybindAction::ALL.map(|action| Self::state(action, flags, input))
    }

    pub fn state(action: KeybindAction, flags: ControlFlags, input: &TickInput) -> ControlState {
        let on = match action {
            KeybindAction::ToggleWorldMap => flags.world_map_open,
            KeybindAction::ToggleMinimap => flags.show_minimap,
            KeybindAction::ToggleCave => flags.cave,
            KeybindAction::ToggleCoordinates => flags.show_coordinates,
            KeybindAction::CyclePlayers => flags.show_players != ShowPlayers::Off,
            KeybindAction::ZoomIn | KeybindAction::ZoomOut | KeybindAction::AddWaypoint => false,
        };
        let text = match action {
            KeybindAction::CyclePlayers => Self::players_text(flags.show_players),
            _ => ControlText::EMPTY,
        };
        let available = flags.active && input.player.present && flags.gate.would_act(action, input.mouse_grabbed);
        ControlState { on, text, available }
    }

    fn players_text(players: ShowPlayers) -> ControlText {
        let text = match players {
            ShowPlayers::Off => "Off",
            ShowPlayers::Everyone => "Everyone",
            ShowPlayers::Chosen => "Chosen",
        };
        ControlText::new(format_args!("{text}"))
    }

    const fn spec(id: &'static str, label: &'static str, kind: ControlKind, icon: &'static str) -> ControlSpec {
        ControlSpec { icon: Some(icon), accent: Some(Self::ACCENT), ..ControlSpec::new(id, label, kind) }
    }
}
