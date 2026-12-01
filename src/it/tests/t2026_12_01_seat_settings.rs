use crate::backend::InputDeviceAccelProfile;
use crate::backend::InputDeviceCapability;
use crate::backend::InputDeviceClickMethod;
use crate::backend::InputDeviceScrollMethod;
use crate::evdev::input_event_codes::InputEventCode;
use crate::globals::Global;
use crate::ifs::wl_seat::FallbackOutputMode;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::ContainerTarget;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::utils::static_text::StaticText;
use jay_config::input::JcFallbackOutputMode;
use jay_config::input::JcWarpTarget;
use jay_config::keyboard::syms::SYM_Escape;
use jay_config::keyboard::syms::SYM_q;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    let other = run.get_seat("settings-other")?;
    tassert!(**seat == **seat);
    tassert!(**seat != *other);
    tassert_eq!(seat.keymap().id, run.state.default_keymap.id);
    tassert_eq!(
        seat.seat_kb_state().borrow().id,
        seat.latest_kb_state().borrow().id
    );
    let dir = seat.clone().debugfs(&run.state);

    let client = run.create_client()?;
    let default_seat = client.get_default_seat().await?;
    let repeat_info = default_seat.kb.repeat_info.expect()?;
    tassert_eq!(seat.get_rate(), (25, 250));
    seat.set_rate(40, 300);
    client.sync().await;
    tassert_eq!(seat.get_rate(), (40, 300));
    let ev = repeat_info.next().with_context(|| "repeat info")?;
    tassert_eq!((ev.rate, ev.delay), (40, 300));
    tassert_eq!(dfs_read(&dir, &["repeat_rate"])?, "40\n");
    tassert_eq!(dfs_read(&dir, &["repeat_delay"])?, "300\n");
    seat.set_rate(0, 300);
    client.sync().await;
    tassert_eq!(repeat_info.next()?.rate, 0);
    seat.set_rate(25, 250);

    tassert!(!seat.focus_history_visible());
    seat.focus_history_set_visible(true);
    tassert!(seat.focus_history_visible());
    seat.focus_history_set_visible(false);
    tassert!(!seat.focus_history_same_workspace());
    seat.focus_history_set_same_workspace(true);
    tassert!(seat.focus_history_same_workspace());
    seat.focus_history_set_same_workspace(false);

    tassert!(seat.focus_follows_mouse());
    seat.set_focus_follows_mouse(false);
    tassert!(!seat.focus_follows_mouse());
    tassert_eq!(dfs_read(&dir, &["focus_follows_mouse"])?, "false\n");
    seat.set_focus_follows_mouse(true);

    tassert_eq!(seat.pointer_revert_key(), SYM_Escape);
    seat.set_pointer_revert_key(SYM_q);
    tassert_eq!(seat.pointer_revert_key(), SYM_q);
    seat.set_pointer_revert_key(SYM_Escape);

    seat.set_forward(true);
    tassert_eq!(dfs_read(&dir, &["forward"])?, "true\n");
    seat.set_forward(false);
    tassert_eq!(dfs_read(&dir, &["forward"])?, "false\n");

    tassert_eq!(FallbackOutputMode::Cursor.text(), "Cursor");
    tassert_eq!(FallbackOutputMode::Focus.text(), "Focus");
    tassert_eq!(seat.fallback_output_mode(), FallbackOutputMode::Cursor);
    run.cfg
        .set_fallback_output_mode(seat.id(), JcFallbackOutputMode::Focus)?;
    tassert_eq!(seat.fallback_output_mode(), FallbackOutputMode::Focus);
    let jc: JcFallbackOutputMode = seat.fallback_output_mode().into();
    tassert_eq!(jc, JcFallbackOutputMode::Focus);
    let jc: JcFallbackOutputMode = FallbackOutputMode::Cursor.into();
    tassert_eq!(jc, JcFallbackOutputMode::Cursor);

    tassert_eq!(seat.get_mono(ContainerTarget::Auto), None);
    tassert_eq!(seat.get_floating(), None);
    tassert!(!seat.get_fullscreen());
    tassert!(!seat.pinned());
    seat.set_pinned(true);
    seat.set_split(ContainerTarget::Auto, ContainerSplit::Vertical);
    let ws = ds.output.ensure_workspace();
    seat.set_workspace(&ws);
    tassert!(seat.get_fallback_workspace().is_some());

    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    client.sync().await;
    tassert_eq!(
        seat.get_keyboard_node().node_id(),
        w2.surface.server.node_id()
    );
    let c = w2.tl.container_parent()?;
    tassert_eq!(seat.get_mono(ContainerTarget::Auto), Some(false));
    tassert_eq!(seat.get_floating(), Some(false));
    tassert_eq!(c.node_state[LiveTL].split.get(), ContainerSplit::Horizontal);
    seat.set_split(ContainerTarget::Auto, ContainerSplit::Vertical);
    tassert_eq!(c.node_state[LiveTL].split.get(), ContainerSplit::Vertical);
    let fallback = seat.get_fallback_workspace();
    tassert_eq!(fallback.map(|w| w.id), w2.workspace_id());
    run.cfg
        .set_fallback_output_mode(seat.id(), JcFallbackOutputMode::Cursor)?;
    tassert_eq!(seat.fallback_output_mode(), FallbackOutputMode::Cursor);
    let fallback = seat.get_fallback_workspace();
    tassert_eq!(fallback.map(|w| w.id), ds.output.workspace().map(|w| w.id));

    seat.set_fullscreen(true);
    client.sync().await;
    tassert!(seat.get_fullscreen());
    seat.set_fullscreen(false);
    client.sync().await;
    tassert!(!seat.get_fullscreen());

    seat.set_floating(true);
    client.sync().await;
    tassert_eq!(seat.get_floating(), Some(true));
    tassert!(!seat.pinned());
    seat.set_pinned(true);
    tassert!(seat.pinned());
    seat.set_pinned(false);
    tassert!(!seat.pinned());

    let ws2 = ds.output.generate_normal_workspace();
    seat.set_mouse_follows_focus(true);
    tassert!(seat.mouse_follows_focus());
    seat.set_workspace(&ws2);
    client.sync().await;
    tassert_eq!(w2.workspace_id(), Some(ws2.id));
    seat.set_mouse_follows_focus(false);

    seat.focus_toplevel(w1.tl.server.clone());
    client.sync().await;
    let warp = |target: JcWarpTarget| -> TestResult<String> {
        run.cfg.warp_mouse_to_focus_target(seat.id(), target)?;
        dfs_read(&dir, &["warp_mouse_to_focus_target"])
    };
    tassert_eq!(warp(JcWarpTarget::Workspace)?, "Workspace\n");
    client.sync().await;
    let ws1 = ds
        .output
        .workspace()
        .map(|w| w.node_absolute_position(LiveTL));
    tassert_eq!(
        Some(seat.pointer_cursor().position_int()),
        ws1.map(|r| r.center())
    );
    tassert_eq!(warp(JcWarpTarget::Output)?, "Output\n");
    client.sync().await;
    tassert_eq!(
        seat.pointer_cursor().position_int(),
        ds.output.node_absolute_position(LiveTL).center()
    );
    tassert_eq!(warp(JcWarpTarget::Window)?, "Window\n");
    client.sync().await;
    tassert_eq!(
        seat.pointer_cursor().position_int(),
        w1.tl.server.node_absolute_position(LiveTL).center()
    );
    tassert_eq!(dfs_read(&dir, &["warp_mouse_to_focus_target"])?, "nil\n");

    let dev = run.backend.create_input_device(
        "settings-touchpad",
        &[InputDeviceCapability::Pointer],
        None,
    );
    client.sync().await;
    let data = match run.state.input_device_handlers.borrow().get(&dev.common.id) {
        Some(d) => d.data.clone(),
        None => bail!("device has no handler"),
    };
    let state = &run.state;
    data.set_accel_profile(state, InputDeviceAccelProfile::Adaptive);
    data.set_accel_speed(state, 0.5);
    tassert_eq!(dev.accel_speed.get(), Some(0.5));
    data.set_tap_enabled(state, true);
    tassert_eq!(dev.tap_enabled.get(), Some(true));
    data.set_drag_enabled(state, true);
    tassert_eq!(dev.drag_enabled.get(), Some(true));
    data.set_drag_lock_enabled(state, false);
    tassert_eq!(dev.drag_lock_enabled.get(), Some(false));
    data.set_left_handed(state, true);
    data.set_natural_scrolling_enabled(state, true);
    tassert_eq!(dev.natural_scrolling_enabled.get(), Some(true));
    data.set_px_per_scroll_wheel(state, 30.0);
    tassert_eq!(data.px_per_scroll_wheel.get(), 30.0);
    data.set_transform_matrix(state, [[2.0, 0.0], [0.0, 2.0]]);
    data.set_calibration_matrix(state, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    tassert_eq!(
        dev.calibration_matrix.get(),
        Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])
    );
    data.set_click_method(state, InputDeviceClickMethod::Clickfinger);
    tassert_eq!(
        dev.click_method.get(),
        Some(InputDeviceClickMethod::Clickfinger)
    );
    data.set_middle_button_emulation_enabled(state, true);
    tassert_eq!(dev.middle_button_emulation_enabled.get(), Some(true));
    data.set_scroll_method(state, InputDeviceScrollMethod::OnButtonDown);
    tassert_eq!(
        dev.scroll_method.get(),
        Some(InputDeviceScrollMethod::OnButtonDown)
    );
    data.set_scroll_button(state, Some(InputEventCode::BTN_MIDDLE));
    tassert_eq!(
        dev.scroll_button.get(),
        Some(Some(InputEventCode::BTN_MIDDLE))
    );
    data.set_scroll_button_lock(state, true);
    tassert_eq!(dev.scroll_button_lock.get(), Some(true));
    data.set_disable_while_typing(state, true);
    tassert_eq!(dev.disable_while_typing.get(), Some(true));
    dev.remove();
    client.sync().await;

    Ok(())
}
