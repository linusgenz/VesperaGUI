use vespera_slint::WindowConfig;
use vespera_ui::theme as persisted;

slint::include_modules!();

impl From<persisted::AccentColor> for AccentColor {
    fn from(c: persisted::AccentColor) -> Self {
        match c {
            persisted::AccentColor::Blue => AccentColor::Blue,
            persisted::AccentColor::Green => AccentColor::Green,
            persisted::AccentColor::Yellow => AccentColor::Yellow,
            persisted::AccentColor::Orange => AccentColor::Orange,
            persisted::AccentColor::Red => AccentColor::Red,
            persisted::AccentColor::Purple => AccentColor::Purple,
            persisted::AccentColor::Brown => AccentColor::Brown,
        }
    }
}

impl From<AccentColor> for persisted::AccentColor {
    fn from(c: AccentColor) -> Self {
        match c {
            AccentColor::Blue => persisted::AccentColor::Blue,
            AccentColor::Green => persisted::AccentColor::Green,
            AccentColor::Yellow => persisted::AccentColor::Yellow,
            AccentColor::Orange => persisted::AccentColor::Orange,
            AccentColor::Red => persisted::AccentColor::Red,
            AccentColor::Purple => persisted::AccentColor::Purple,
            AccentColor::Brown => persisted::AccentColor::Brown,
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    vespera_slint::init(WindowConfig::new(
        "Vespera Settings",
        "dev.vespera.settings",
        900,
        600,
    ))?;

    let app = AppWindow::new()?;

    let cfg = persisted::load();
    println!("loaded cfg: {:#?}", cfg);
    let theme = app.global::<Theme>();
    theme.set_dark_mode(cfg.dark_mode);
    theme.set_accent_color(cfg.accent_color.into());

    app.on_dark_mode_changed({
        let app_weak = app.as_weak();
        move |enabled| {
            let app = app_weak.unwrap();
            app.global::<Theme>().set_dark_mode(enabled);

            let mut cfg = persisted::load();
            cfg.dark_mode = enabled;
            let _ = persisted::save(&cfg);
        }
    });

    app.on_accent_color_changed({
        let app_weak = app.as_weak();
        move |color| {
            let app = app_weak.unwrap();
            app.global::<Theme>().set_accent_color(color);

            let mut cfg = persisted::load();
            cfg.accent_color = color.into();
            let _ = persisted::save(&cfg);
        }
    });

    app.run()
}
