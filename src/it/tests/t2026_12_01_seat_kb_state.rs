use crate::backend::InputDeviceCapability;
use crate::backend::InputEvent;
use crate::backend::KeyState;
use crate::backend::LED_CAPS_LOCK;
use crate::it::test_backend::TestBackendInputDevice;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use kbvm::GroupIndex;
use std::rc::Rc;

testcase!();

const KEY_A: u32 = 30;
const KEY_LEFTSHIFT: u32 = 42;
const KEY_CAPSLOCK: u32 = 58;

fn tap(dev: &TestBackendInputDevice, key: u32) {
    for state in [KeyState::Pressed, KeyState::Released] {
        dev.send(InputEvent::Key {
            time_usec: dev.now(),
            key,
            state,
        });
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;

    let client = run.create_client()?;
    let default_seat = client.get_default_seat().await?;
    let old_seat = client.get_default_seat2(6).await?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;
    tassert_eq!(
        seat.get_keyboard_node().node_id(),
        win.surface.server.node_id()
    );

    let mods = default_seat.kb.modifiers.expect()?;
    let keymaps = default_seat.kb.keymap.expect()?;
    let enters = default_seat.kb.enter.expect()?;
    let leaves = default_seat.kb.leave.expect()?;
    let old_keymaps = old_seat.kb.keymap.expect()?;

    let shift = ds.kb.press(KEY_LEFTSHIFT);
    client.sync().await;
    let (_, ev) = mods.next().with_context(|| "shift pressed")?;
    tassert_ne!(ev.mods_depressed, 0);
    drop(shift);
    client.sync().await;
    let (_, ev) = mods.next().with_context(|| "shift released")?;
    tassert_eq!(ev.mods_depressed, 0);

    let kb2 = run
        .backend
        .create_input_device("kb2", &[InputDeviceCapability::Keyboard], None);
    client.sync().await;
    let data = match run.state.input_device_handlers.borrow().get(&kb2.common.id) {
        Some(d) => d.data.clone(),
        None => bail!("device has no handler"),
    };

    let text = include_str!("../../keymap.xkb")
        .replace(r#"indicator 1 = "DUMMY";"#, r#"indicator 1 = "Caps Lock";"#)
        .replace(
            "interpret.locking = False;",
            r#"interpret.locking = False; indicator "Caps Lock" { modifiers = Lock; };"#,
        );
    let leds_map = run.state.kb_ctx.parse_keymap(text.as_bytes(), None)?;
    let map2 = run
        .state
        .kb_ctx
        .parse_keymap(text.as_bytes(), Some(GroupIndex(0)))?;
    tassert_ne!(leds_map.id, run.state.default_keymap.id);
    tassert_ne!(map2.id, leds_map.id);

    seat.set_seat_keymap(&leds_map);
    client.sync().await;
    tassert_eq!(seat.keymap().id, leds_map.id);
    tassert!(leaves.next().is_ok());
    tassert_eq!(enters.next()?.surface, win.surface.id);
    tassert!(keymaps.next().is_ok());
    tassert!(old_keymaps.next().is_ok());

    tassert!(!kb2.enabled_leds.get().contains(LED_CAPS_LOCK));
    ds.kb.press(KEY_CAPSLOCK);
    client.sync().await;
    tassert!(kb2.enabled_leds.get().contains(LED_CAPS_LOCK));
    ds.kb.press(KEY_CAPSLOCK);
    client.sync().await;
    tassert!(!kb2.enabled_leds.get().contains(LED_CAPS_LOCK));
    drop(mods);

    data.set_keymap(&run.state, Some(map2.clone()));
    tap(&kb2, KEY_CAPSLOCK);
    client.sync().await;
    tassert!(kb2.enabled_leds.get().contains(LED_CAPS_LOCK));
    tassert!(keymaps.next().is_ok());
    tap(&kb2, KEY_CAPSLOCK);
    client.sync().await;
    tassert!(!kb2.enabled_leds.get().contains(LED_CAPS_LOCK));
    tassert!(keymaps.next().is_err());
    tassert!(leaves.next().is_err());

    ds.kb.press(KEY_A);
    client.sync().await;
    tassert!(keymaps.next().is_ok());
    tassert!(old_keymaps.next().is_ok());

    data.set_keymap(&run.state, None);
    tap(&kb2, KEY_A);
    client.sync().await;
    tassert!(keymaps.next().is_err());

    seat.set_seat_keymap(&leds_map);
    seat.set_seat_keymap(&run.state.default_keymap.clone());
    client.sync().await;
    tassert!(leaves.next().is_ok());

    let xclient = run.create_xwayland_client()?;
    let xseat = xclient.get_default_seat().await?;
    let xkeymaps = xseat.kb.keymap.expect()?;
    let xwin = xclient.create_window().await?;
    xwin.map2().await?;
    xclient.sync().await;
    seat.focus_toplevel(xwin.tl.server.clone());
    xclient.sync().await;
    tassert!(xkeymaps.next().is_ok());

    kb2.remove();
    client.sync().await;

    Ok(())
}
