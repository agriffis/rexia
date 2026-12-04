//! Settings › Client & Hosts against a real Rex server named by REXIA_TEST_SERVER: dragging
//! a host's grip reorders the list, and Edit renames a host on the home server while
//! keeping the rest of its entry.
mod common;

use common::{Harness, Sessions};
use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, point, px,
};
use rexia::ui::workspace::SettingsSection;
use serde_json::{Value, json};

fn hosts(host: &rexia::rex::host::HostHandle) -> Vec<Value> {
    common::request(host, "hosts.list", json!({})).unwrap()["hosts"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn hosts_drag_into_order_and_edit_in_place() {
    let Some(address) = common::server() else {
        return;
    };
    let control = common::connect(&address);
    let sessions = Sessions::create(&control, "rexia-host-editing");
    let mut h = Harness::open(&address, &sessions.ids[0], 1280., 900.);
    for (label, icon) in [("alpha", "star"), ("beta", "moon")] {
        common::request(
            &h.host,
            "hosts.put",
            json!({"host": {"label": label, "endpoints": [format!("{label}.invalid:7297")], "icon": icon}}),
        )
        .unwrap();
    }
    h.wait_ui("both remote hosts", |ws| {
        let labels = ws.host_labels();
        (labels.contains(&"alpha".to_owned()) && labels.contains(&"beta".to_owned()))
            .then_some(labels)
    });
    h.run("client.settings", Value::Null);
    let window = h.window;
    h.cx.update(|cx| {
        window
            .update(cx, |ws, window, cx| {
                ws.show_settings_section(SettingsSection::Hosts, window, cx)
            })
            .unwrap()
    });
    h.pump();

    // Drag alpha's grip below beta's row.
    let labels = h.workspace(|ws| ws.host_labels());
    let alpha = labels.iter().position(|l| l == "alpha").unwrap();
    let beta = labels.iter().position(|l| l == "beta").unwrap();
    let grip = h
        .wait_ui("alpha's grip", |ws| {
            ws.element_bounds(&format!("host-grip:{alpha}"))
        })
        .center();
    let below = h
        .wait_ui("beta's row", |ws| {
            ws.element_bounds(&format!("settings-host:{beta}"))
        })
        .bottom()
        - px(2.);
    h.input(PlatformInput::MouseDown(MouseDownEvent {
        position: grip,
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    }));
    let drop = point(grip.x, below);
    h.input(PlatformInput::MouseMove(MouseMoveEvent {
        position: drop,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    }));
    h.input(PlatformInput::MouseUp(MouseUpEvent {
        position: drop,
        button: MouseButton::Left,
        modifiers: Modifiers::default(),
        click_count: 1,
    }));
    let reordered = h.workspace(|ws| ws.host_labels());
    println!("before {labels:?}, after {reordered:?}");
    assert!(
        reordered.iter().position(|l| l == "alpha") > reordered.iter().position(|l| l == "beta"),
        "alpha dropped below beta"
    );

    // Edit beta: a new name and address, saved over its entry.
    let index = h.workspace(|ws| ws.host_labels().iter().position(|l| l == "beta").unwrap());
    let id = hosts(&control)
        .iter()
        .find(|host| host["label"] == "beta")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    h.cx.update(|cx| {
        window
            .update(cx, |ws, window, cx| {
                ws.open_edit_host(index, id.clone(), window, cx)
            })
            .unwrap()
    });
    h.pump();
    assert_eq!(
        h.cx.update(|cx| window.read(cx).unwrap().add_host_fields(cx)),
        Some(("beta".to_owned(), "beta.invalid:7297".to_owned()))
    );
    h.press("ctrl-a");
    h.type_text("gamma");
    h.press("enter");
    h.wait_ui("the renamed host in the list", |ws| {
        ws.host_labels().contains(&"gamma".to_owned()).then_some(())
    });
    let host = hosts(&control)
        .into_iter()
        .find(|host| host["id"] == id)
        .unwrap();
    println!("edited {host}");
    assert_eq!(host["label"], "gamma");
    assert_eq!(host["icon"], "moon", "the rest of the entry survives");
    assert_eq!(hosts(&control).len(), 2, "edited in place, not added");

    // A new address keeps the host's place and reconnects it there.
    let index = h.workspace(|ws| ws.host_labels().iter().position(|l| l == "gamma").unwrap());
    h.cx.update(|cx| {
        window
            .update(cx, |ws, window, cx| {
                ws.open_edit_host(index, id.clone(), window, cx)
            })
            .unwrap()
    });
    h.pump();
    h.press("tab");
    h.press("ctrl-a");
    h.type_text("gamma.invalid:7298");
    h.press("enter");
    h.wait_ui("the new address on the server", |_| {
        let host = hosts(&control).into_iter().find(|host| host["id"] == id)?;
        (host["endpoints"][0] == "gamma.invalid:7298").then_some(())
    });
    let labels = h.workspace(|ws| ws.host_labels());
    assert_eq!(
        labels.iter().position(|l| l == "gamma"),
        Some(index),
        "the host keeps its place: {labels:?}"
    );
    assert_eq!(hosts(&control).len(), 2);
    for host in hosts(&control) {
        common::request(&control, "hosts.remove", json!({"id": host["id"]})).unwrap();
    }
}
