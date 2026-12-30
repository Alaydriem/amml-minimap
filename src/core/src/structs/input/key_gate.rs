use crate::structs::input::KeybindAction;

// what decides whether a keybind would do anything now; the keybinds and the deck controls both ask it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyGate {
    pub world_map_open: bool,
    // a text field has the keyboard; it counts only over the open world map
    pub typing: bool,
    // the corner map radius is not yet at the closest or the farthest zoom
    pub can_zoom_in: bool,
    pub can_zoom_out: bool,
    // waypoints are on in the settings
    pub waypoints: bool,
    // there are faces to show other players with
    pub players: bool,
}

impl KeyGate {
    // on the closed map a keybind acts only while the game holds the mouse, so typing in chat is left alone; on the
    // open map a key typed into a text field is a letter, not a keybind
    pub fn would_act(&self, action: KeybindAction, mouse_grabbed: bool) -> bool {
        let heard = if self.world_map_open { !self.typing } else { mouse_grabbed };
        heard
            && match action {
                KeybindAction::ZoomIn => !self.world_map_open && self.can_zoom_in,
                KeybindAction::ZoomOut => !self.world_map_open && self.can_zoom_out,
                KeybindAction::AddWaypoint => !self.world_map_open && self.waypoints,
                KeybindAction::CyclePlayers => self.players,
                KeybindAction::ToggleWorldMap
                | KeybindAction::ToggleMinimap
                | KeybindAction::ToggleCave
                | KeybindAction::ToggleCoordinates => true,
            }
    }
}
