// SPDX-License-Identifier: MPL-2.0

mod app;
mod currency;

fn main() -> cosmic::iced::Result {
    let settings = cosmic::app::Settings::default()
        .size(cosmic::iced::Size::new(420.0, 512.0))
        .size_limits(
            cosmic::iced::Limits::NONE
                .min_width(280.0)
                .min_height(180.0),
        );

    cosmic::app::run::<app::AppModel>(settings, ())
}
