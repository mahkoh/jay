use crate::ifs::wl_seat::WlSeatGlobal;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_input::TestJayInputSeat;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

fn seat_event(seat: &WlSeatGlobal) -> TestJayInputSeat {
    TestJayInputSeat {
        name: seat.seat_name().to_string(),
        repeat_rate: seat.get_rate().0,
        repeat_delay: seat.get_rate().1,
        hardware_cursor: seat.cursor_group().hardware_cursor(),
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let second = run.get_seat("second")?;
    let client = run.create_client()?;
    let ji = client.get_jay_input();

    client.send_jay_input_get_all(ji.id);
    client.sync().await;
    let mut seats = ji.take_seats();
    seats.sort_by(|a, b| a.name.cmp(&b.name));
    tassert_eq!(seats, vec![seat_event(&ds.seat), seat_event(&second)]);
    let mut devices: Vec<_> = ji.take_devices().into_iter().map(|d| d.id).collect();
    devices.sort();
    let mut expected_devices = vec![
        run.backend.default_kb.common.id.raw(),
        run.backend.default_mouse.common.id.raw(),
    ];
    expected_devices.sort();
    tassert_eq!(devices, expected_devices);
    tassert_eq!(ji.take_errors(), Vec::<String>::new());

    client.send_jay_input_set_repeat_rate(ji.id, "default", 40, 300);
    client.sync().await;
    tassert_eq!(ds.seat.get_rate(), (40, 300));
    tassert_ne!(second.get_rate(), (40, 300));

    client.send_jay_input_set_repeat_rate(ji.id, "default", -1, 200);
    client.send_jay_input_set_repeat_rate(ji.id, "default", 50, -1);
    client.send_jay_input_set_repeat_rate(ji.id, "nope", 50, 200);
    client.sync().await;
    tassert_eq!(ds.seat.get_rate(), (40, 300));
    tassert_eq!(
        ji.take_errors(),
        vec![
            "Repeat rate must not be negative".to_string(),
            "Repeat delay must not be negative".to_string(),
            "There is no seat called nope".to_string(),
        ]
    );

    client.send_jay_input_get_seat(ji.id, "default");
    client.sync().await;
    tassert_eq!(
        ji.take_seats(),
        vec![TestJayInputSeat {
            name: "default".to_string(),
            repeat_rate: 40,
            repeat_delay: 300,
            hardware_cursor: ds.seat.cursor_group().hardware_cursor(),
        }]
    );
    ji.take_devices();

    let hc = ds.seat.cursor_group().hardware_cursor();
    client.send_jay_input_use_hardware_cursor(ji.id, "default", !hc);
    client.sync().await;
    tassert_eq!(ds.seat.cursor_group().hardware_cursor(), !hc);
    client.send_jay_input_get_seat(ji.id, "default");
    client.sync().await;
    tassert_eq!(
        ji.take_seats()
            .iter()
            .map(|s| s.hardware_cursor)
            .collect::<Vec<_>>(),
        vec![!hc]
    );
    ji.take_devices();
    client.send_jay_input_use_hardware_cursor(ji.id, "default", hc);
    client.sync().await;
    tassert_eq!(ds.seat.cursor_group().hardware_cursor(), hc);

    client.send_jay_input_set_cursor_size(ji.id, "default", 48);
    client.sync().await;
    tassert_eq!(ds.seat.cursor_group().cursor_size(), 48);

    let simple_im = ds.seat.simple_im_enabled();
    client.send_jay_input_set_simple_im_enabled(ji.id, "default", !simple_im);
    client.sync().await;
    tassert_eq!(ds.seat.simple_im_enabled(), !simple_im);
    client.send_jay_input_reload_simple_im(ji.id, "default");
    client.sync().await;
    tassert_eq!(ds.seat.simple_im_enabled(), !simple_im);
    client.send_jay_input_set_simple_im_enabled(ji.id, "default", simple_im);
    client.sync().await;
    tassert_eq!(ds.seat.simple_im_enabled(), simple_im);
    tassert_eq!(ji.take_errors(), Vec::<String>::new());

    client.send_jay_input_use_hardware_cursor(ji.id, "nope", true);
    client.send_jay_input_get_keymap(ji.id, "nope");
    client.send_jay_input_set_cursor_size(ji.id, "nope", 64);
    client.send_jay_input_get_seat(ji.id, "nope");
    client.send_jay_input_set_simple_im_enabled(ji.id, "nope", true);
    client.send_jay_input_reload_simple_im(ji.id, "nope");
    client.send_jay_input_attach(ji.id, run.backend.default_mouse.common.id.raw(), "nope");
    client.sync().await;
    tassert_eq!(
        ji.take_errors(),
        vec!["There is no seat called nope".to_string(); 7]
    );
    tassert_eq!(ji.take_seats(), vec![]);
    tassert_eq!(ji.take_keymaps()?.len(), 0);
    tassert_eq!(ds.seat.cursor_group().cursor_size(), 48);

    client.send_jay_input_destroy(ji.id);
    client.sync().await;
    tassert!(client.objects.get_obj(ji.id.into()).is_err());
    client.send_jay_input_get_all(ji.id);
    client.sync().await;
    tassert_eq!(ji.take_seats(), vec![]);

    Ok(())
}
