use amm_core::structs::event::ModEvent;
use minimap_core::structs::input::{KeyPhase, KeybindAction};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoutedEvent {
    Keybind(KeybindAction, KeyPhase),
    SettingsChanged,
    // a button deck press; `step` is not 0 only for a stepper
    Control { control: u16, step: i8 },
    // the person picked another language in the manager
    LocaleChanged,
    WorldReloadApply,
    // enable, disable and lease changes, for the lease controller
    Lease(ModEvent),
    Ignored,
}
