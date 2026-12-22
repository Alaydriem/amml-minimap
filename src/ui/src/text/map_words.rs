use amml_i18n::text::Text;
use amml_ui::text::UiLocale;
use egui::Context;

use crate::message::MinimapMessage;

/// The words that the map painters put in the draw list, in the context's language.
pub struct MapWords;

impl MapWords {
    /// Puts the letter for north in `out`, which keeps its capacity between frames.
    pub fn write_north(ctx: &Context, out: &mut String) {
        out.clear();
        out.push_str(&Text::message(MinimapMessage::North).resolve(&UiLocale::get(ctx)));
    }
}
