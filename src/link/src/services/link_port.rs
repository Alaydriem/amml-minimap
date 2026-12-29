use std::sync::Arc;

use amm_client::control::{ControlId, ControlSet, ControlState};
use amm_client::link::ManagerLink;
use amm_core::errors::LinkError;
use amm_core::structs::descriptor::Capability;
use amm_core::structs::event::ModEvent;
use amm_core::structs::lease::AcquireOutcome;
use amml_i18n::localize::Localizer;
use minimap_core::config::{Config, ConfigClamp};
use minimap_core::structs::draw::TextureGrant;

use crate::services::{DeckControls, TextureGrantReader};
use crate::traits::ManagerPort;

// the manager link and what minimap has published on it
pub struct LinkPort {
    link: ManagerLink,
    controls: ControlSet,
}

impl LinkPort {
    pub fn new(link: ManagerLink) -> Self {
        Self { link, controls: ControlSet::new(&DeckControls::SPECS) }
    }
}

impl ManagerPort for LinkPort {
    fn drain_events(&mut self, out: &mut Vec<ModEvent>) {
        loop {
            let before = out.len();
            out.extend(self.link.events());
            if out.len() == before {
                return;
            }
        }
    }

    fn config(&self) -> Result<Config, LinkError> {
        ManagerLink::config::<Config>(&self.link).map(ConfigClamp::apply)
    }

    fn acquire(&self, capability: Capability) -> Result<AcquireOutcome, LinkError> {
        ManagerLink::acquire(&self.link, capability)
    }

    fn release(&self, capability: Capability) {
        ManagerLink::release(&self.link, capability);
    }

    fn set_setting(&self, path: &str, value: &hcl::Value) -> Result<(), LinkError> {
        ManagerLink::set_setting(&self.link, path, value)
    }

    fn set_cursor_mode(&self, on: bool) -> Result<(), LinkError> {
        ManagerLink::set_cursor_mode(&self.link, on)
    }

    fn holder(&self, capability: Capability) -> Option<String> {
        ManagerLink::holder(&self.link, capability)
    }

    fn texture_budget_grant(&self) -> TextureGrant {
        TextureGrantReader::read(ManagerLink::texture_budget(&self.link))
    }

    fn locale(&self) -> Option<String> {
        ManagerLink::locale(&self.link)
    }

    fn set_localizer(&self, localizer: Arc<Localizer>) {
        ManagerLink::set_localizer(&self.link, localizer);
    }

    fn panel_open(&self) -> bool {
        ManagerLink::panel_open(&self.link)
    }

    fn sync_controls(&mut self, states: &[ControlState]) {
        self.controls.sync(&self.link, states);
    }

    fn control_action(&self, control: u16) -> Option<usize> {
        self.controls.action(ControlId(control))
    }
}
