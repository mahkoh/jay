use crate::backend::ConnectorEvent;
use crate::backend::InputDeviceCapability;
use crate::backend::InputDeviceScrollMethod;
use crate::evdev::input_event_codes::InputEventCode;
use crate::ifs::wl_seat::PX_PER_SCROLL;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_input::TestJayInput;
use crate::it::test_ifs::test_jay_input::TestJayInputDevice;
use crate::it::testrun::TestRun;
use crate::libinput::consts::LIBINPUT_CONFIG_ACCEL_PROFILE_ADAPTIVE;
use crate::libinput::consts::LIBINPUT_CONFIG_ACCEL_PROFILE_FLAT;
use crate::libinput::consts::LIBINPUT_CONFIG_CLICK_METHOD_BUTTON_AREAS;
use crate::libinput::consts::LIBINPUT_CONFIG_CLICK_METHOD_CLICKFINGER;
use crate::libinput::consts::LIBINPUT_CONFIG_CLICK_METHOD_NONE;
use crate::libinput::consts::LIBINPUT_CONFIG_SCROLL_2FG;
use crate::libinput::consts::LIBINPUT_CONFIG_SCROLL_EDGE;
use crate::libinput::consts::LIBINPUT_CONFIG_SCROLL_NO_SCROLL;
use crate::libinput::consts::LIBINPUT_CONFIG_SCROLL_ON_BUTTON_DOWN;
use linearize::StaticCopyMap;
use std::rc::Rc;

testcase!();

async fn get_device(ji: &TestJayInput, id: u32) -> TestResult<TestJayInputDevice> {
    ji.client.send_jay_input_get_device(ji.id, id);
    ji.client.sync().await;
    let mut devices = ji.take_devices();
    tassert_eq!(devices.len(), 1);
    Ok(devices.pop().unwrap())
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let tp = run
        .backend
        .create_touchpad("touchpad", StaticCopyMap::from_fn(|_| true));
    run.sync().await;
    let id = tp.common.id.raw();
    let client = run.create_client()?;
    let ji = client.get_jay_input();

    let identity: [[f64; 2]; 2] = [[1.0, 0.0], [0.0, 1.0]];
    let mut expected = TestJayInputDevice {
        id,
        name: "touchpad".to_string(),
        seat: "default".to_string(),
        syspath: "".to_string(),
        devnode: "".to_string(),
        capabilities: vec![
            InputDeviceCapability::Pointer.to_libinput().raw(),
            InputDeviceCapability::Gesture.to_libinput().raw(),
        ],
        accel_available: true,
        accel_profile: LIBINPUT_CONFIG_ACCEL_PROFILE_FLAT.0,
        accel_speed: 0.0,
        tap_available: true,
        tap_enabled: false,
        tap_drag_enabled: false,
        tap_drag_lock_enabled: false,
        left_handed_available: true,
        left_handed: false,
        natural_scrolling_available: true,
        natural_scrolling_enabled: false,
        px_per_wheel_scroll: PX_PER_SCROLL,
        transform_matrix: uapi::as_bytes(&identity).to_vec(),
        output: None,
        calibration_matrix: Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
        click_method: Some(LIBINPUT_CONFIG_CLICK_METHOD_NONE.0),
        middle_button_emulation_enabled: Some(false),
        scroll_methods: Some(
            (LIBINPUT_CONFIG_SCROLL_NO_SCROLL.0
                | LIBINPUT_CONFIG_SCROLL_2FG.0
                | LIBINPUT_CONFIG_SCROLL_EDGE.0
                | LIBINPUT_CONFIG_SCROLL_ON_BUTTON_DOWN.0) as u32,
        ),
        scroll_method: Some(LIBINPUT_CONFIG_SCROLL_NO_SCROLL.0),
        scroll_button: Some(0),
        scroll_button_lock: Some(false),
        disable_while_typing: Some(false),
    };
    tassert_eq!(&get_device(&ji, id).await?, &expected);

    let kb = get_device(&ji, ds.kb.common.id.raw()).await?;
    tassert_eq!(
        kb,
        TestJayInputDevice {
            id: ds.kb.common.id.raw(),
            name: "default-keyboard".to_string(),
            seat: "default".to_string(),
            capabilities: vec![InputDeviceCapability::Keyboard.to_libinput().raw()],
            px_per_wheel_scroll: PX_PER_SCROLL,
            ..Default::default()
        }
    );

    let transform: [[f64; 2]; 2] = [[2.0, 0.5], [0.25, 3.0]];
    let calibration: [[f32; 3]; 2] = [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]];
    client.send_jay_input_set_accel_profile(ji.id, id, LIBINPUT_CONFIG_ACCEL_PROFILE_ADAPTIVE.0);
    client.send_jay_input_set_accel_speed(ji.id, id, 0.5);
    client.send_jay_input_set_tap_enabled(ji.id, id, true);
    client.send_jay_input_set_tap_drag_enabled(ji.id, id, true);
    client.send_jay_input_set_tap_drag_lock_enabled(ji.id, id, true);
    client.send_jay_input_set_left_handed(ji.id, id, true);
    client.send_jay_input_set_natural_scrolling(ji.id, id, true);
    client.send_jay_input_set_px_per_wheel_scroll(ji.id, id, 20.0);
    client.send_jay_input_set_transform_matrix(
        ji.id,
        id,
        transform[0][0],
        transform[0][1],
        transform[1][0],
        transform[1][1],
    );
    client.send_jay_input_set_calibration_matrix(
        ji.id,
        id,
        calibration[0][0],
        calibration[0][1],
        calibration[0][2],
        calibration[1][0],
        calibration[1][1],
        calibration[1][2],
    );
    client.send_jay_input_set_click_method(ji.id, id, LIBINPUT_CONFIG_CLICK_METHOD_CLICKFINGER.0);
    client.send_jay_input_set_middle_button_emulation(ji.id, id, true);
    client.send_jay_input_set_px_scroll_multiplier(ji.id, id, 2.0);
    client.send_jay_input_set_scroll_method(ji.id, id, LIBINPUT_CONFIG_SCROLL_ON_BUTTON_DOWN.0);
    client.send_jay_input_set_scroll_button(ji.id, id, InputEventCode::BTN_MIDDLE.raw());
    client.send_jay_input_set_scroll_button_lock(ji.id, id, true);
    client.send_jay_input_set_disable_while_typing(ji.id, id, true);
    client.sync().await;
    tassert_eq!(ji.take_errors(), Vec::<String>::new());
    expected.accel_profile = LIBINPUT_CONFIG_ACCEL_PROFILE_ADAPTIVE.0;
    expected.accel_speed = 0.5;
    expected.tap_enabled = true;
    expected.tap_drag_enabled = true;
    expected.tap_drag_lock_enabled = true;
    expected.left_handed = true;
    expected.natural_scrolling_enabled = true;
    expected.px_per_wheel_scroll = 20.0;
    expected.transform_matrix = uapi::as_bytes(&transform).to_vec();
    expected.calibration_matrix = Some(calibration);
    expected.click_method = Some(LIBINPUT_CONFIG_CLICK_METHOD_CLICKFINGER.0);
    expected.middle_button_emulation_enabled = Some(true);
    expected.scroll_method = Some(LIBINPUT_CONFIG_SCROLL_ON_BUTTON_DOWN.0);
    expected.scroll_button = Some(InputEventCode::BTN_MIDDLE.raw());
    expected.scroll_button_lock = Some(true);
    expected.disable_while_typing = Some(true);
    tassert_eq!(&get_device(&ji, id).await?, &expected);
    tassert_eq!(
        tp.scroll_method.get(),
        InputDeviceScrollMethod::OnButtonDown
    );
    {
        let handlers = run.state.input_device_handlers.borrow();
        let Some(dev) = handlers.get(&tp.common.id) else {
            bail!("touchpad has no device handler");
        };
        tassert_eq!(dev.data.px_scroll_multiplier.get(), Some(2.0));
    }

    client.send_jay_input_set_accel_profile(ji.id, id, LIBINPUT_CONFIG_ACCEL_PROFILE_FLAT.0);
    client.send_jay_input_set_click_method(ji.id, id, LIBINPUT_CONFIG_CLICK_METHOD_BUTTON_AREAS.0);
    client.send_jay_input_set_scroll_button(ji.id, id, 0);
    client.sync().await;
    expected.accel_profile = LIBINPUT_CONFIG_ACCEL_PROFILE_FLAT.0;
    expected.click_method = Some(LIBINPUT_CONFIG_CLICK_METHOD_BUTTON_AREAS.0);
    expected.scroll_button = Some(0);
    tassert_eq!(&get_device(&ji, id).await?, &expected);
    tassert_eq!(tp.scroll_button.get(), None);

    client.send_jay_input_set_click_method(ji.id, id, LIBINPUT_CONFIG_CLICK_METHOD_NONE.0);
    client.sync().await;
    expected.click_method = Some(LIBINPUT_CONFIG_CLICK_METHOD_NONE.0);
    tassert_eq!(&get_device(&ji, id).await?, &expected);

    client.send_jay_input_set_accel_profile(ji.id, id, 4);
    client.send_jay_input_set_click_method(ji.id, id, 8);
    client.send_jay_input_set_scroll_method(ji.id, id, 8);
    client.send_jay_input_set_scroll_button(ji.id, id, u32::MAX);
    client.send_jay_input_map_to_output(ji.id, id, Some("nope"));
    client.sync().await;
    tassert_eq!(
        ji.take_errors(),
        vec![
            "There is no acceleration profile with id 4".to_string(),
            "There is no click method with id 8".to_string(),
            "There is no scroll method with id 8".to_string(),
            format!("There is no input event code with id {}", u32::MAX),
            "Output is not connected".to_string(),
        ]
    );
    tassert_eq!(&get_device(&ji, id).await?, &expected);

    let bad = 9999;
    client.send_jay_input_set_accel_profile(ji.id, bad, LIBINPUT_CONFIG_ACCEL_PROFILE_FLAT.0);
    client.send_jay_input_set_accel_speed(ji.id, bad, 0.0);
    client.send_jay_input_set_tap_enabled(ji.id, bad, true);
    client.send_jay_input_set_tap_drag_enabled(ji.id, bad, true);
    client.send_jay_input_set_tap_drag_lock_enabled(ji.id, bad, true);
    client.send_jay_input_set_left_handed(ji.id, bad, true);
    client.send_jay_input_set_natural_scrolling(ji.id, bad, true);
    client.send_jay_input_set_px_per_wheel_scroll(ji.id, bad, 1.0);
    client.send_jay_input_set_transform_matrix(ji.id, bad, 1.0, 0.0, 0.0, 1.0);
    client.send_jay_input_attach(ji.id, bad, "default");
    client.send_jay_input_detach(ji.id, bad);
    client.send_jay_input_get_device(ji.id, bad);
    client.send_jay_input_get_device_keymap(ji.id, bad);
    client.send_jay_input_map_to_output(ji.id, bad, None);
    client.send_jay_input_set_calibration_matrix(ji.id, bad, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0);
    client.send_jay_input_set_click_method(ji.id, bad, LIBINPUT_CONFIG_CLICK_METHOD_NONE.0);
    client.send_jay_input_set_middle_button_emulation(ji.id, bad, true);
    client.send_jay_input_set_px_scroll_multiplier(ji.id, bad, 1.0);
    client.send_jay_input_set_scroll_method(ji.id, bad, LIBINPUT_CONFIG_SCROLL_2FG.0);
    client.send_jay_input_set_scroll_button(ji.id, bad, 0);
    client.send_jay_input_set_scroll_button_lock(ji.id, bad, true);
    client.send_jay_input_set_disable_while_typing(ji.id, bad, true);
    client.sync().await;
    tassert_eq!(
        ji.take_errors(),
        vec!["There is no device with id 9999".to_string(); 22]
    );
    tassert_eq!(ji.take_devices(), vec![]);

    let second = run.get_seat("second")?;
    client.send_jay_input_detach(ji.id, id);
    client.sync().await;
    tassert!(tp_seat_is(&run, &tp.common.id, None));
    expected.seat = "".to_string();
    tassert_eq!(&get_device(&ji, id).await?, &expected);

    client.send_jay_input_attach(ji.id, id, "second");
    client.sync().await;
    tassert!(tp_seat_is(&run, &tp.common.id, Some("second")));
    expected.seat = "second".to_string();
    tassert_eq!(&get_device(&ji, id).await?, &expected);

    client.send_jay_input_get_seat(ji.id, "second");
    client.sync().await;
    tassert_eq!(
        ji.take_seats()
            .into_iter()
            .map(|s| s.name)
            .collect::<Vec<_>>(),
        vec![second.seat_name().to_string()]
    );
    tassert_eq!(ji.take_devices(), vec![expected.clone()]);

    client.send_jay_input_get_seat(ji.id, "default");
    client.sync().await;
    tassert_eq!(ji.take_seats().len(), 1);
    let mut ids: Vec<_> = ji.take_devices().into_iter().map(|d| d.id).collect();
    ids.sort();
    let mut expected_ids = vec![ds.kb.common.id.raw(), ds.mouse.common.id.raw()];
    expected_ids.sort();
    tassert_eq!(ids, expected_ids);

    client.send_jay_input_map_to_output(ji.id, id, Some("vga-1"));
    client.sync().await;
    expected.output = Some(ds.output.global.connector.name.to_string());
    tassert_eq!(expected.output.as_deref(), Some("VGA-1"));
    tassert_eq!(&get_device(&ji, id).await?, &expected);

    client.send_jay_input_map_to_output(ji.id, id, None);
    client.sync().await;
    expected.output = None;
    tassert_eq!(&get_device(&ji, id).await?, &expected);

    client.send_jay_input_map_to_output(ji.id, id, Some("VGA-1"));
    client.sync().await;
    expected.output = Some("VGA-1".to_string());
    tassert_eq!(&get_device(&ji, id).await?, &expected);

    ds.connector.events.send_event(ConnectorEvent::Disconnected);
    run.sync().await;
    expected.output = None;
    tassert_eq!(&get_device(&ji, id).await?, &expected);
    tassert_eq!(ji.take_errors(), Vec::<String>::new());

    let tp2 = run.backend.create_touchpad(
        "touchpad2",
        StaticCopyMap::from_fn(|m| m == InputDeviceScrollMethod::NoScroll),
    );
    run.sync().await;
    let dev2 = get_device(&ji, tp2.common.id.raw()).await?;
    tassert_eq!(dev2.scroll_methods, None);
    tassert_eq!(dev2.scroll_method, Some(LIBINPUT_CONFIG_SCROLL_NO_SCROLL.0));
    tassert_eq!(dev2.scroll_button, None);
    tassert_eq!(dev2.scroll_button_lock, None);
    tassert_eq!(dev2.disable_while_typing, Some(false));

    Ok(())
}

fn tp_seat_is(run: &TestRun, id: &crate::backend::InputDeviceId, seat: Option<&str>) -> bool {
    let handlers = run.state.input_device_handlers.borrow();
    let Some(dev) = handlers.get(id) else {
        return false;
    };
    dev.data
        .seat
        .get()
        .map(|s| s.seat_name().to_string())
        .as_deref()
        == seat
}
