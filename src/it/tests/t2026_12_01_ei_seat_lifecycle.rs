use crate::ei::ei_ifs::ei_seat::EI_CAP_ALL;
use crate::ei::ei_ifs::ei_seat::EI_CAP_KEYBOARD;
use crate::ei::ei_ifs::ei_seat::EI_CAP_POINTER;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ei_client::EI_ALL_VERSIONS;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_RECEIVER;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_SENDER;
use crate::it::test_utils::test_ei_client::TestEiClient;
use crate::it::test_utils::test_ei_client::TestEiDevice;
use crate::it::test_utils::test_ei_client::TestEiSeat;
use crate::it::testrun::TestRun;
use crate::wire_ei::EiKeyboardId;
use crate::wire_ei::ei_device;
use crate::wire_ei::ei_keyboard;
use crate::wire_ei::ei_seat;
use std::rc::Rc;

testcase!();

const KEY_LEFTSHIFT: u32 = 42;

const KEYMAP_1: &str = r#"
xkb_keymap {
    xkb_keycodes {
        <a> = 38;
        <lshift> = 50;
    };
    xkb_types {
    };
    xkb_compatibility {
        interpret Shift_L {
            action = SetMods(modifiers = Shift);
        };
    };
    xkb_symbols {
        key <a> { [ a ] };
        key <lshift> { [ Shift_L ] };
        modifier_map Shift { <lshift> };
    };
};
"#;

const KEYMAP_2: &str = r#"
xkb_keymap {
    xkb_keycodes {
        <b> = 38;
        <lshift> = 50;
    };
    xkb_types {
    };
    xkb_compatibility {
        interpret Shift_L {
            action = SetMods(modifiers = Shift);
        };
    };
    xkb_symbols {
        key <b> { [ b ] };
        key <lshift> { [ Shift_L ] };
        modifier_map Shift { <lshift> };
    };
};
"#;

struct Bound {
    c: TestEiClient,
    seat: TestEiSeat,
    dev: TestEiDevice,
}

async fn bound(
    run: &Rc<TestRun>,
    context: u32,
    versions: &[(&str, u32)],
    caps: u64,
) -> TestResult<Bound> {
    let mut c = TestEiClient::new(run)?;
    c.handshake(context, versions).await?;
    c.roundtrip().await?;
    let mut default = None;
    while c.events.len() > 0 {
        let seat = c.expect_seat()?;
        if seat.name == "default" {
            default = Some(seat);
        }
    }
    let Some(seat) = default else {
        bail!("The default seat was not announced");
    };
    c.bind(&seat, caps);
    c.roundtrip().await?;
    let dev = c.expect_device(&seat)?;
    c.none()?;
    Ok(Bound { c, seat, dev })
}

fn versions_without(name: &str) -> Vec<(&'static str, u32)> {
    EI_ALL_VERSIONS
        .iter()
        .copied()
        .filter(|v| v.0 != name)
        .collect()
}

impl Bound {
    fn expect_recreated(&mut self) -> TestResult {
        self.c.expect_device_destroyed(&self.dev)?;
        self.dev = self.c.expect_device(&self.seat)?;
        Ok(())
    }

    async fn rebind(&mut self, caps: u64) -> TestResult {
        self.c.bind(&self.seat, caps);
        self.c.roundtrip().await?;
        self.expect_recreated()?;
        self.c.none()?;
        Ok(())
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let mut r = bound(&run, EI_CONTEXT_RECEIVER, EI_ALL_VERSIONS, EI_CAP_ALL).await?;
    tassert_eq!(
        r.dev.interface_names(),
        ["ei_pointer", "ei_scroll", "ei_button", "ei_keyboard"]
    );
    tassert!(r.dev.regions.is_empty());

    let mut s = TestEiClient::connect(&run, EI_CONTEXT_SENDER).await?;
    s.roundtrip().await?;
    s.expect_seat()?;
    s.none()?;

    let mut pending = TestEiClient::new(&run)?;
    pending.begin_handshake().await?;

    let second = run.get_seat("ei-second")?;
    for c in [&mut r.c, &mut s] {
        c.roundtrip().await?;
        let seat = c.expect_seat()?;
        c.none()?;
        tassert_eq!(seat.name, second.seat_name());
    }
    pending
        .continue_handshake(EI_CONTEXT_RECEIVER, EI_ALL_VERSIONS)
        .await?;
    pending.roundtrip().await?;
    let mut names = vec![pending.expect_seat()?.name, pending.expect_seat()?.name];
    names.sort();
    tassert_eq!(names, ["default", "ei-second"]);
    pending.none()?;

    let ds = run.create_default_setup().await?;
    r.c.roundtrip().await?;
    while let Some(msg) = r.c.events.pop_front() {
        tassert_ne!(msg.interface, crate::wire_ei::EiSeat);
        tassert_ne!(msg.opcode, ei_device::DESTROYED);
    }

    r.rebind(EI_CAP_ALL).await?;
    tassert_eq!(
        r.dev.interface_names(),
        [
            "ei_pointer",
            "ei_pointer_absolute",
            "ei_scroll",
            "ei_button",
            "ei_keyboard",
            "ei_touchscreen",
        ]
    );
    tassert_eq!(r.dev.regions.len(), 1);

    let v1 = bound(
        &run,
        EI_CONTEXT_RECEIVER,
        &[
            ("ei_callback", 1),
            ("ei_connection", 1),
            ("ei_seat", 1),
            ("ei_device", 1),
            ("ei_pointer_absolute", 1),
        ],
        EI_CAP_ALL,
    )
    .await?;
    tassert_eq!(v1.dev.version, 1);
    tassert_eq!(v1.dev.interface_names(), ["ei_pointer_absolute"]);
    tassert_eq!(v1.dev.regions.len(), 1);
    tassert!(v1.dev.regions[0].mapping_id.is_none());
    tassert!(v1.dev.keymap.is_none());
    tassert!(v1.dev.modifiers.is_none());

    let no_scroll = bound(
        &run,
        EI_CONTEXT_RECEIVER,
        &versions_without("ei_scroll"),
        EI_CAP_ALL,
    )
    .await?;
    tassert_eq!(
        no_scroll.dev.interface_names(),
        [
            "ei_pointer",
            "ei_pointer_absolute",
            "ei_button",
            "ei_keyboard",
            "ei_touchscreen",
        ]
    );

    {
        let mut c = TestEiClient::new(&run)?;
        c.handshake(EI_CONTEXT_RECEIVER, &versions_without("ei_device"))
            .await?;
        c.roundtrip().await?;
        let seat = c.expect_seat()?;
        c.clear();
        c.bind(&seat, EI_CAP_ALL);
        c.roundtrip().await?;
        c.none()?;
        c.send(ei_seat::Release { self_id: seat.id });
        c.roundtrip().await?;
        c.expect_destroyed(seat.id)?;
        c.none()?;
    }

    run.create_second_output().await?;
    let mut recreated = 0;
    r.c.roundtrip().await?;
    while r.c.events.len() > 0 {
        r.expect_recreated()?;
        recreated += 1;
    }
    tassert!(recreated > 0);
    tassert_eq!(r.dev.regions.len(), 2);
    let mut mapping_ids: Vec<_> = r
        .dev
        .regions
        .iter()
        .map(|r| r.mapping_id.clone().unwrap_or_default())
        .collect();
    mapping_ids.sort();
    let mut expected: Vec<_> = run
        .state
        .root
        .outputs
        .lock()
        .values()
        .map(|o| o.global.connector.name.to_string())
        .collect();
    expected.sort();
    tassert_eq!(mapping_ids, expected);

    keymaps(&run, &ds, &mut r).await?;
    double_destroy(&run).await?;

    r.c.send(ei_seat::Release { self_id: r.seat.id });
    r.c.roundtrip().await?;
    r.c.expect_destroyed(r.seat.id)?;
    r.c.expect_device_destroyed(&r.dev)?;
    r.c.none()?;

    Ok(())
}

async fn keymaps(
    run: &Rc<TestRun>,
    ds: &crate::it::testrun::DefaultSetup,
    r: &mut Bound,
) -> TestResult {
    let mut rp = bound(run, EI_CONTEXT_RECEIVER, EI_ALL_VERSIONS, EI_CAP_POINTER).await?;
    let mut sp = bound(run, EI_CONTEXT_SENDER, EI_ALL_VERSIONS, EI_CAP_POINTER).await?;
    let mut sk = bound(run, EI_CONTEXT_SENDER, EI_ALL_VERSIONS, EI_CAP_KEYBOARD).await?;
    tassert_eq!(rp.dev.interface_names(), ["ei_pointer"]);
    tassert_eq!(sk.dev.interface_names(), ["ei_keyboard"]);

    let keymap_size = |dev: &TestEiDevice| dev.keymap.as_ref().map(|k| k.size);
    let initial_size = keymap_size(&r.dev);

    let keymap1 = run.cfg.parse_keymap(KEYMAP_1)?;
    run.cfg.set_keymap(ds.seat.id(), keymap1)?;
    for b in [&mut *r, &mut sk] {
        b.c.roundtrip().await?;
        b.expect_recreated()?;
        b.c.none()?;
    }
    let keymap1_size = keymap_size(&r.dev);
    tassert_ne!(keymap1_size, initial_size);
    tassert_eq!(keymap_size(&sk.dev), keymap1_size);
    for b in [&mut rp, &mut sp] {
        b.c.roundtrip().await?;
        b.c.none()?;
    }

    r.rebind(EI_CAP_ALL).await?;
    tassert_eq!(keymap_size(&r.dev), initial_size);

    let keymap2 = run.cfg.parse_keymap(KEYMAP_2)?;
    run.cfg.set_keymap(ds.seat.id(), keymap2)?;
    r.c.roundtrip().await?;
    r.c.none()?;
    sk.c.roundtrip().await?;
    sk.expect_recreated()?;
    sk.c.none()?;

    let shift = ds.kb.press(KEY_LEFTSHIFT);
    r.c.roundtrip().await?;
    r.expect_recreated()?;
    tassert_eq!(keymap_size(&r.dev), keymap_size(&sk.dev));
    let kb: EiKeyboardId = r.dev.get("ei_keyboard")?;
    {
        let ev =
            r.c.next_ev_of::<ei_keyboard::ServerKey>(kb, ei_keyboard::SERVER_KEY)?;
        tassert_eq!((ev.key, ev.state), (KEY_LEFTSHIFT, 1));
        r.c.next_ev_of::<ei_device::ServerFrame>(r.dev.id, ei_device::SERVER_FRAME)?;
        let ev =
            r.c.next_ev_of::<ei_keyboard::Modifiers>(kb, ei_keyboard::MODIFIERS)?;
        tassert_eq!(ev.depressed, 1);
    }
    r.c.none()?;
    let sk_kb: EiKeyboardId = sk.dev.get("ei_keyboard")?;
    sk.c.roundtrip().await?;
    {
        let ev =
            sk.c.next_ev_of::<ei_keyboard::Modifiers>(sk_kb, ei_keyboard::MODIFIERS)?;
        tassert_eq!(ev.depressed, 1);
    }
    sk.c.none()?;
    for b in [&mut rp, &mut sp] {
        b.c.roundtrip().await?;
        b.c.none()?;
    }
    drop(shift);
    for b in [&mut *r, &mut rp, &mut sp, &mut sk] {
        b.c.roundtrip().await?;
        b.c.clear();
    }
    Ok(())
}

async fn double_destroy(run: &Rc<TestRun>) -> TestResult {
    for rebind in [true, false] {
        let mut b = bound(run, EI_CONTEXT_RECEIVER, EI_ALL_VERSIONS, EI_CAP_ALL).await?;
        b.c.send(ei_device::Release { self_id: b.dev.id });
        b.c.roundtrip().await?;
        b.c.expect_device_destroyed(&b.dev)?;
        b.c.none()?;
        if rebind {
            b.c.bind(&b.seat, EI_CAP_ALL);
        } else {
            b.c.send(ei_seat::Release { self_id: b.seat.id });
        }
        b.c.flush().await?;
        let n = if rebind { 1 } else { 2 };
        for _ in 0..n {
            let msg = b.c.recv().await?;
            b.c.events.push_back(msg);
        }
        if !rebind {
            b.c.expect_destroyed(b.seat.id)?;
        }
        b.c.expect_destroyed(b.dev.id)?;
        let explanation = b.c.expect_disconnected().await?;
        tassert!(explanation.contains("The object id is unknown"));
    }
    Ok(())
}
