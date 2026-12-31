use std::borrow::Cow;
use std::ops::Range;

use amml_i18n::text::Text;
use amml_ui::AmmlUiMessage;
use amml_ui::draw::{Corner, Draw, TextFit, TextStyle, TypeSize};
use amml_ui::font::FontFace;
use amml_ui::icon::Icon;
use amml_ui::text::UiText;
use amml_ui::tokens::rule::Elevation;
use amml_ui::tokens::{ColorToken, SpacingToken, color, spacing};
use amml_ui::widget::{IconButton, IconButtonSize, Surface, SurfaceLevel, TextField, TextFieldKind, Toggle};
use egui::{Align2, Area, Color32, Context, Order, Rect, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};
use minimap_core::services::players::FaceBook;
use minimap_core::services::ui::WaypointFilter;
use minimap_core::structs::ui::{MapAction, PlayerRow, UiFrame};

use crate::id::MinimapUiId;
use crate::map::LayerTextures;
use crate::message::MinimapMessage;
use crate::runtime::UiDrafts;
use crate::views::{ListView, SplitRow, ToolsView, Words};

// the player list under the tools card on the left: a header with a close button, the search field and a row
// for each player with their face, their name and whether they are chosen
pub struct PlayersView;

impl PlayersView {
    /// The height of one player's row. Paper draws no player list.
    pub const ROW_HEIGHT: f32 = 36.0;
    // the header, the search field and the card's padding, around the rows
    const CHROME: f32 = 120.0;
    /// The side of a face in a row. Paper draws no player list.
    const FACE: f32 = 24.0;
    const PAD: f32 = 8.0;
    const BODY: TextStyle = TextStyle::new(TypeSize::Body, FontFace::Regular);
    const SMALL: TextStyle = TextStyle::new(TypeSize::Caption, FontFace::Regular);

    // `top` is the tools card's bottom edge; the rows fill the height left on the screen. Returns the rows drawn
    pub fn show(
        ctx: &Context,
        frame: &UiFrame<'_>,
        textures: &LayerTextures,
        top: f32,
        drafts: &mut UiDrafts,
        actions: &mut Vec<MapAction>,
    ) -> Range<usize> {
        let (gap, small) = (<spacing::L as SpacingToken>::VALUE, <spacing::S as SpacingToken>::VALUE);
        let top = top + small;
        let rows_height =
            (ctx.content_rect().bottom() - gap - top - Self::CHROME).max((Self::ROW_HEIGHT + 4.0) * ListView::MIN_ROWS);
        let area = Area::new(MinimapUiId::Players.id()).fixed_pos(pos2(gap, top)).order(Order::Foreground);
        let shown = area.show(ctx, |ui| {
            let card = Surface::frame(SurfaceLevel::Card, Elevation::Floating);
            let inner = ToolsView::WIDTH - card.total_margin().sum().x;
            card.show(ui, |ui| {
                ui.set_width(inner);
                Self::header(ui, actions);
                ui.add_space(small);
                Self::search(ui, drafts);
                ui.add_space(small);
                Self::rows(ui, frame, textures, rows_height, actions)
            })
            .inner
        });
        shown.inner
    }

    fn header(ui: &mut Ui, actions: &mut Vec<MapAction>) {
        let close =
            IconButton::new(Icon::Close).size(IconButtonSize::Small).tooltip(Text::message(AmmlUiMessage::Close));
        let (closed, ()) = SplitRow::show(
            ui,
            |ui| close.show(ui).clicked(),
            |ui| {
                let title = Text::message(MinimapMessage::Players);
                ui.label(Words::rich(ui, &title, ToolsView::TITLE, <color::Text as ColorToken>::VALUE));
            },
        );
        if closed {
            actions.push(MapAction::TogglePlayerList);
        }
    }

    fn search(ui: &mut Ui, drafts: &mut UiDrafts) {
        let placeholder = Text::message(MinimapMessage::SearchPlayers);
        let id = MinimapUiId::PlayerSearch.id();
        let field = TextField::new(id, &mut drafts.player_search, TextFieldKind::Search, placeholder);
        field.show(ui, ui.available_width());
        ListView::limit(&mut drafts.player_search, WaypointFilter::QUERY_CHARS);
    }

    fn rows(
        ui: &mut Ui,
        frame: &UiFrame<'_>,
        textures: &LayerTextures,
        height: f32,
        actions: &mut Vec<MapAction>,
    ) -> Range<usize> {
        let rows = frame.players.rows();
        if rows.is_empty() {
            let empty = Text::message(MinimapMessage::NoPlayers);
            ui.label(Words::rich(ui, &empty, Self::BODY, <color::TextFaint as ColorToken>::VALUE));
            return 0..0;
        }
        ScrollArea::vertical()
            .id_salt(MinimapUiId::PlayerRows)
            .max_height(height)
            .auto_shrink([false, true])
            .show_rows(ui, Self::ROW_HEIGHT, rows.len(), |ui, range| {
                for index in range.clone() {
                    let Some(row) = rows.get(index) else { continue };
                    if Self::row(ui, row, frame.players.face(index), textures) {
                        actions.push(MapAction::ToggleChosen(index));
                    }
                }
                range
            })
            .inner
    }

    // one player: their face, name and switch; true when the switch was pressed
    fn row(ui: &mut Ui, row: &PlayerRow, face: Option<u8>, textures: &LayerTextures) -> bool {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), Self::ROW_HEIGHT), Sense::hover());
        let y = rect.center().y;
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let head =
            Rect::from_center_size(pos2(rect.left() + Self::PAD + Self::FACE * 0.5, y), vec2(Self::FACE, Self::FACE));
        Self::face(&painter, head, face, textures);
        let track = Rect::from_min_size(
            pos2(rect.right() - Self::PAD - Toggle::TRACK.x, y - Toggle::TRACK.y * 0.5),
            Toggle::TRACK,
        );
        let mut right = track.left() - Self::PAD;
        if row.actor.is_none() {
            let faint = <color::TextFaint as ColorToken>::VALUE;
            let away = Text::message(MinimapMessage::Offline);
            let away = painter.layout_no_wrap(UiText::resolve(ui.ctx(), &away), Self::SMALL.font_id(), faint);
            right -= away.size().x;
            painter.galley(pos2(right, y - away.size().y * 0.5), away, faint);
            right -= Self::PAD;
        }
        let left = head.right() + Self::PAD;
        let text = <color::Text as ColorToken>::VALUE;
        // the name comes from a server: shown as sent, cut before what is at its right
        let name: Cow<'_, str> = if row.name.trim().is_empty() {
            Cow::Owned(UiText::resolve(ui.ctx(), &Text::message(MinimapMessage::UnnamedPlayer)))
        } else {
            Cow::Borrowed(&row.name)
        };
        let name = Draw::galley(&painter, &name, Self::BODY, text, TextFit::Truncate((right - left).max(0.0)));
        let at = Align2::LEFT_CENTER.anchor_size(pos2(left, y), name.size());
        painter.galley(at.min, name, text);
        // the switch's id is the player's, so a press never lands on the row that took its place
        let id = MinimapUiId::PlayerRow.id().with((&row.key, row.actor));
        let mut switch = ui.new_child(UiBuilder::new().scope_id(id).max_rect(track));
        let mut chosen = row.chosen;
        Toggle::new(&mut chosen).show(&mut switch).clicked()
    }

    // the face from the atlas, or an empty square for a player with none
    fn face(painter: &egui::Painter, rect: Rect, face: Option<u8>, textures: &LayerTextures) {
        match face.zip(textures.id(FaceBook::TEXTURE)) {
            Some((cell, texture)) => {
                let (uv0, uv1) = FaceBook::uv(cell);
                let uv = Rect::from_min_max(pos2(uv0.0, uv0.1), pos2(uv1.0, uv1.1));
                painter.image(texture, rect, uv, Color32::WHITE);
            }
            None => Draw::fill(painter, rect, Corner::Small, <color::BgField as ColorToken>::VALUE),
        }
    }
}
