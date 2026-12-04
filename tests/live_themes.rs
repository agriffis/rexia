//! Settings › Themes against a real Rex server named by REXIA_TEST_SERVER: the interface
//! and the terminal each follow Noctalia or a chosen theme, picked from their strip.
mod common;

use common::{Harness, Sessions};
use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point, point, px,
};
use rexia::{
    noctalia::NoctaliaTheme,
    ui::{
        theme::{Theme, color},
        workspace::SettingsSection,
    },
};
use serde_json::Value;

/// Where a strip's cards are: Noctalia's first, then the themes in order.
fn card(h: &mut Harness, strip: &str, index: usize) -> Point<Pixels> {
    let key = format!("theme-strip:{strip}");
    let bounds = h.wait_ui(&key, |ws| ws.element_bounds(&key));
    // Cards are 120 px wide with 6 px between, inside 10 px of padding.
    bounds.origin + point(px(10. + 60. + 126. * index as f32), px(10. + 34.))
}

fn click(h: &mut Harness, at: Point<Pixels>) {
    h.input(PlatformInput::MouseDown(MouseDownEvent {
        position: at,
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    }));
    h.input(PlatformInput::MouseUp(MouseUpEvent {
        position: at,
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        click_count: 1,
    }));
}

fn theme(h: &mut Harness) -> Theme {
    h.cx.update(|cx| Theme::get(cx).clone())
}

#[test]
fn interface_and_terminal_each_follow_noctalia_or_a_theme() {
    let Some(address) = common::server() else {
        return;
    };
    let control = common::connect(&address);
    let sessions = Sessions::create(&control, "rexia-themes");
    let mut h = Harness::open(&address, &sessions.ids[0], 1280., 900.);
    h.cx.update(|cx| cx.set_global(Theme::from_noctalia(&NoctaliaTheme::default())));
    let noctalia = theme(&mut h);
    h.run("client.settings", Value::Null);
    let window = h.window;
    h.cx.update(|cx| {
        window
            .update(cx, |ws, window, cx| {
                ws.show_settings_section(SettingsSection::Themes, window, cx)
            })
            .unwrap()
    });
    h.pump();
    // The search starts focused: narrow both strips to Dracula.
    h.type_text("dracula");
    h.pump();
    h.screenshot("themes-search");

    let at = card(&mut h, "terminal", 1);
    click(&mut h, at);
    assert_eq!(
        h.workspace(|ws| ws.settings.themes.terminal.clone()),
        Some("Dracula".to_owned())
    );
    let themed = theme(&mut h);
    assert_eq!(
        themed.terminal.background, 0x282a36,
        "the terminal is Dracula"
    );
    assert_eq!(
        themed.background, noctalia.background,
        "the interface is still Noctalia"
    );

    let at = card(&mut h, "interface", 1);
    click(&mut h, at);
    let themed = theme(&mut h);
    assert_eq!(
        themed.background,
        color(0x282a36),
        "the interface is Dracula too"
    );
    h.screenshot("themes-dracula");

    for strip in ["interface", "terminal"] {
        let at = card(&mut h, strip, 0);
        click(&mut h, at);
    }
    assert_eq!(
        h.workspace(|ws| ws.settings.themes.clone()),
        Default::default()
    );
    assert_eq!(theme(&mut h), noctalia, "both follow Noctalia again");
}
