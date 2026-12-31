use std::ops::Range;

use egui::Context;
use minimap_core::structs::ui::{MapAction, OpenList, UiFrame};

use crate::map::LayerTextures;
use crate::runtime::UiDrafts;
use crate::views::{DialogView, HintView, ListView, MenuView, PlayersView, ToastView, ToolsView};

// every UI panel for one frame: on the world map the tools card, the open list, the hint bar, the menu
// and the dialog; on either map the message line. The panels push what they ask for onto `actions`
pub struct MapScreen;

impl MapScreen {
    // returns the player list's rows that were drawn
    pub fn show(
        ctx: &Context,
        frame: &UiFrame<'_>,
        textures: &LayerTextures,
        drafts: &mut UiDrafts,
        actions: &mut Vec<MapAction>,
    ) -> Range<usize> {
        let mut player_rows = 0..0;
        if frame.panels {
            let tools_bottom = ToolsView::show(ctx, frame, actions);
            match frame.ui.open_list() {
                OpenList::Waypoints => ListView::show(ctx, frame, tools_bottom, drafts, actions),
                OpenList::Players => {
                    player_rows = PlayersView::show(ctx, frame, textures, tools_bottom, drafts, actions);
                }
                OpenList::None => {}
            }
            HintView::show(ctx, frame.keys);
            if let Some(menu) = frame.ui.menu() {
                MenuView::show(ctx, frame, menu, actions);
            }
            if let Some(dialog) = frame.ui.dialog() {
                DialogView::show(ctx, dialog, drafts, actions);
            }
        }
        if let Some(message) = frame.ui.message() {
            ToastView::show(ctx, message);
        }
        player_rows
    }
}
