use crate::structs::input::KeyGate;

// what the deck controls show, and whether their keybinds would act
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlFlags {
    pub world_map_open: bool,
    pub show_minimap: bool,
    pub show_coordinates: bool,
    pub cave: bool,
    // false while the manager has the mod disabled
    pub active: bool,
    pub gate: KeyGate,
}
