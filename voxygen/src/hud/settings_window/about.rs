//! Android About tab: device report (model, Android version, RAM, CPU cores,
//! GPU and the chosen quality level).

use crate::{
    GlobalState,
    hud::{TEXT_COLOR, img_ids::Imgs},
    ui::fonts::Fonts,
};
use conrod_core::{
    Colorable, Positionable, Sizeable, Widget, WidgetCommon, color,
    widget::{self, Rectangle, Scrollbar, Text},
    widget_ids,
};
use i18n::Localization;

widget_ids! {
    struct Ids {
        window,
        window_r,
        window_scrollbar,
        header,
        lines[],
        note,
    }
}

#[derive(WidgetCommon)]
pub struct About<'a> {
    global_state: &'a GlobalState,
    fonts: &'a Fonts,
    #[conrod(common_builder)]
    common: widget::CommonBuilder,
}

impl<'a> About<'a> {
    pub fn new(
        global_state: &'a GlobalState,
        _imgs: &'a Imgs,
        fonts: &'a Fonts,
        _localized_strings: &'a Localization,
    ) -> Self {
        Self {
            global_state,
            fonts,
            common: widget::CommonBuilder::default(),
        }
    }
}

pub struct State {
    ids: Ids,
}

impl Widget for About<'_> {
    type Event = Vec<()>;
    type State = State;
    type Style = ();

    fn init_state(&self, id_gen: widget::id::Generator) -> Self::State {
        State {
            ids: Ids::new(id_gen),
        }
    }

    fn style(&self) -> Self::Style {}

    fn update(self, args: widget::UpdateArgs<Self>) -> Self::Event {
        let widget::UpdateArgs { state, ui, .. } = args;
        Rectangle::fill_with(args.rect.dim(), color::TRANSPARENT)
            .xy(args.rect.xy())
            .graphics_for(args.id)
            .scroll_kids()
            .scroll_kids_vertically()
            .set(state.ids.window, ui);
        Rectangle::fill_with([args.rect.w() / 2.0, args.rect.h()], color::TRANSPARENT)
            .top_right()
            .parent(state.ids.window)
            .set(state.ids.window_r, ui);
        Scrollbar::y_axis(state.ids.window)
            .thickness(5.0)
            .rgba(0.33, 0.33, 0.33, 1.0)
            .set(state.ids.window_scrollbar, ui);

        let settings = &self.global_state.settings.graphics;
        let lines = self.global_state.device_report.lines(Some(settings.quality_level));
        if state.ids.lines.len() < lines.len() + 1 {
            state.update(|s| {
                s.ids
                    .lines
                    .resize(lines.len() + 1, &mut ui.widget_id_generator())
            });
        }

        Text::new("About this phone")
            .top_left_with_margins_on(state.ids.window, 5.0, 5.0)
            .font_size(self.fonts.cyri.scale(18))
            .font_id(self.fonts.cyri.conrod_id)
            .color(TEXT_COLOR)
            .set(state.ids.header, ui);

        for (i, line) in lines.iter().enumerate() {
            let widget = Text::new(line)
                .font_size(self.fonts.cyri.scale(14))
                .font_id(self.fonts.cyri.conrod_id)
                .color(TEXT_COLOR);
            let widget = if i == 0 {
                widget.down_from(state.ids.header, 20.0)
            } else {
                widget.down_from(state.ids.lines[i - 1], 8.0)
            };
            widget.set(state.ids.lines[i], ui);
        }

        Text::new(
            "This report is also written to the game log and to userdata/amalgam/device-report.txt. \
             Send that file with a bug report.",
        )
        .down_from(state.ids.lines[lines.len() - 1], 20.0)
        .font_size(self.fonts.cyri.scale(12))
        .font_id(self.fonts.cyri.conrod_id)
        .color(TEXT_COLOR)
        .set(state.ids.note, ui);

        Vec::new()
    }
}
