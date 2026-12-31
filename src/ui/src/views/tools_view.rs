use amml_i18n::text::{Args, Text};
use amml_ui::draw::{Corner, Draw, TextFit, TextStyle, TypeSize};
use amml_ui::font::FontFace;
use amml_ui::icon::{Icon, IconSize};
use amml_ui::state::DisabledReason;
use amml_ui::text::UiText;
use amml_ui::tokens::rule::Elevation;
use amml_ui::tokens::{ColorToken, SpacingToken, color, spacing};
use amml_ui::widget::{SectionHeader, Segment, Segmented, Surface, SurfaceLevel};
use egui::{Align2, Area, Context, Order, Rect, RichText, Sense, Ui, pos2, vec2};
use minimap_core::services::draw::OverlayGate;
use minimap_core::services::ui::DimensionName;
use minimap_core::structs::player::{PlayersState, ShowPlayers};
use minimap_core::structs::ui::{MapAction, OpenList, UiFrame};

use crate::id::MinimapUiId;
use crate::message::MinimapMessage;
use crate::views::{HoverView, SplitRow, ToggleRow, Words};

// the top-left card: the dimension, the overlay switches, which players to show, the player and waypoint list
// switches and what is under the cursor
pub struct ToolsView;

impl ToolsView {
    /// The width of the tools card and of the waypoint list under it. Paper draws no minimap card.
    pub const WIDTH: f32 = 300.0;
    // the card titles: Paper has no 16 px size, so the label size (15.5)
    pub const TITLE: TextStyle = TextStyle::new(TypeSize::Label, FontFace::Semibold);
    const ROW: TextStyle = TextStyle::new(TypeSize::Body, FontFace::Regular);
    const NOTE: TextStyle = TextStyle::new(TypeSize::Note, FontFace::Regular);
    const LIST_ROW: f32 = 32.0;
    // the smallest count badge of a list switch
    const COUNT_BADGE: egui::Vec2 = vec2(28.0, 18.0);

    // returns the card's bottom edge, where the open list starts
    pub fn show(ctx: &Context, frame: &UiFrame<'_>, actions: &mut Vec<MapAction>) -> f32 {
        let gap = <spacing::L as SpacingToken>::VALUE;
        let small = <spacing::S as SpacingToken>::VALUE;
        let area = Area::new(MinimapUiId::Tools.id()).fixed_pos(pos2(gap, gap)).order(Order::Foreground);
        let shown = area.show(ctx, |ui| {
            let card = Surface::frame(SurfaceLevel::Card, Elevation::Floating);
            let inner = Self::WIDTH - card.total_margin().sum().x;
            card.show(ui, |ui| {
                ui.set_width(inner);
                Self::header(ui, frame.dim);
                ui.add_space(small);
                SectionHeader::new(Text::message(MinimapMessage::Overlays)).show(ui);
                let gated = !OverlayGate::open(frame.view.zoom);
                let note = gated.then(|| Text::message(MinimapMessage::ZoomIn));
                let mut grid = frame.view.show_chunk_grid;
                if ToggleRow::new(Text::message(MinimapMessage::ChunkGrid), &mut grid).note(note.clone()).show(ui) {
                    actions.push(MapAction::ToggleGrid);
                }
                let mut slime = frame.view.show_slime_chunks;
                if frame.dim == DimensionName::OVERWORLD
                    && ToggleRow::new(Text::message(MinimapMessage::SlimeChunks), &mut slime).note(note).show(ui)
                {
                    actions.push(MapAction::ToggleSlime);
                }
                Self::show_players(ui, frame, actions);
                let open = frame.ui.open_list();
                if Self::players_row(ui, frame.players.counts(), open == OpenList::Players) {
                    actions.push(MapAction::TogglePlayerList);
                }
                let waypoints = Text::message(MinimapMessage::Waypoints);
                let count = frame.in_dimension.to_string();
                if Self::list_row(ui, Icon::Pin, &waypoints, &count, open == OpenList::Waypoints) {
                    actions.push(MapAction::ToggleList);
                }
                ui.add_space(small);
                ui.separator();
                ui.add_space(small);
                SectionHeader::new(Text::message(MinimapMessage::UnderCursor)).show(ui);
                HoverView::show(ui, frame.hover);
            });
        });
        shown.response.rect.bottom()
    }

    fn header(ui: &mut Ui, dim: i32) {
        SplitRow::show(
            ui,
            |ui| {
                // the dimension name comes from minimap-core and stays English for now
                let name = RichText::new(DimensionName::of(dim))
                    .font(Self::NOTE.font_id())
                    .color(<color::TextDim as ColorToken>::VALUE);
                ui.label(name);
            },
            |ui| {
                let title = Text::message(MinimapMessage::WorldMap);
                ui.label(Words::rich(ui, &title, Self::TITLE, <color::Text as ColorToken>::VALUE));
            },
        );
    }

    // which other players the maps show; disabled, with the reason under it, while they cannot be shown
    fn show_players(ui: &mut Ui, frame: &UiFrame<'_>, actions: &mut Vec<MapAction>) {
        let reason = match frame.players_state {
            PlayersState::Ready => None,
            PlayersState::NoProvider => Some(MinimapMessage::NeedsHeads),
            PlayersState::NoGameRead => Some(MinimapMessage::NoPlayerRead),
        };
        let current = frame.view.show_players.setting();
        let mut selected = usize::try_from(current).unwrap_or_default();
        // the label has its own line: beside it, the game's wide font leaves no room for the three words
        let label = Text::message(MinimapMessage::ShowPlayers);
        ui.label(Words::rich(ui, &label, Self::ROW, <color::Text as ColorToken>::VALUE));
        let segments = [MinimapMessage::PlayersOff, MinimapMessage::PlayersEveryone, MinimapMessage::PlayersChosen];
        let segments = segments.map(|message| Segment::Text(Text::message(message))).into();
        let height = <spacing::Row as SpacingToken>::VALUE;
        let mut choices = Segmented::new(MinimapUiId::ShowPlayers.id(), &mut selected, segments).height(height);
        if let Some(reason) = reason {
            choices = choices.enabled(false, DisabledReason::message(reason));
        }
        let pressed = choices.show(ui, ui.available_width()).clicked();
        let chosen = i32::try_from(selected).map_or(ShowPlayers::Off, ShowPlayers::from_setting);
        // a press on Chosen asks again when it is set already: it opens the list
        if chosen.setting() != current || (pressed && chosen == ShowPlayers::Chosen) {
            actions.push(MapAction::SetShowPlayers(chosen));
        }
        if let Some(reason) = reason {
            let note = Text::message(reason);
            ui.label(Words::rich(ui, &note, Self::NOTE, <color::TextFaint as ColorToken>::VALUE));
        }
    }

    // the player list switch, with how many of the listed players are chosen
    fn players_row(ui: &mut Ui, (chosen, listed): (usize, usize), open: bool) -> bool {
        let args = Args::new().uint("chosen", chosen as u64).uint("listed", listed as u64);
        let count = UiText::resolve(ui.ctx(), &Text::format(MinimapMessage::ChosenOfListed, args));
        Self::list_row(ui, Icon::People, &Text::message(MinimapMessage::Players), &count, open)
    }

    // the switch of a list: an icon, the label, the count and a chevron; true when clicked
    fn list_row(ui: &mut Ui, icon: Icon, label: &Text, count: &str, open: bool) -> bool {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), Self::LIST_ROW), Sense::click());
        let painter = ui.painter();
        let row = rect.expand2(vec2(<spacing::S as SpacingToken>::VALUE * 0.75, 0.0));
        if open {
            Draw::fill(painter, row, Corner::Control, <color::AccentSoft as ColorToken>::VALUE);
        } else if response.hovered() {
            Draw::fill(painter, row, Corner::Control, <color::BgHover as ColorToken>::VALUE);
        }
        let tint = if open { <color::Accent as ColorToken>::VALUE } else { <color::TextDim as ColorToken>::VALUE };
        let y = rect.center().y;
        let side = IconSize::Regular.points();
        icon.paint(
            painter,
            Rect::from_center_size(pos2(rect.left() + 8.0, y), vec2(side, side)),
            IconSize::Regular,
            tint,
        );
        let dim = <color::TextDim as ColorToken>::VALUE;
        let count = painter.layout_no_wrap(count.to_owned(), FontFace::Regular.id(12.0), dim);
        let width = (count.size().x + <spacing::S as SpacingToken>::VALUE * 2.0).max(Self::COUNT_BADGE.x);
        let badge = Rect::from_min_max(
            pos2(rect.right() - 22.0 - width, y - Self::COUNT_BADGE.y * 0.5),
            pos2(rect.right() - 22.0, y + Self::COUNT_BADGE.y * 0.5),
        );
        let text = <color::Text as ColorToken>::VALUE;
        let room = badge.left() - 8.0 - (rect.left() + 26.0);
        Draw::text(
            painter,
            pos2(rect.left() + 26.0, y),
            Align2::LEFT_CENTER,
            label,
            Self::ROW,
            text,
            TextFit::Truncate(room),
        );
        Draw::fill(painter, badge, Corner::Full, <color::BgField as ColorToken>::VALUE);
        painter.galley(badge.center() - count.size() * 0.5, count, dim);
        let small = IconSize::Small.points();
        let chevron = Rect::from_center_size(pos2(rect.right() - 8.0, y), vec2(small, small));
        Icon::Chevron.paint(painter, chevron, IconSize::Small, dim);
        response.clicked()
    }
}
