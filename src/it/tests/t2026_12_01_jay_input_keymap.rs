use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::wire::JayKeymapBuilderId;
use kbvm::GroupIndex;
use std::rc::Rc;
use uapi::OwnedFd;
use uapi::c;

testcase!();

const KEYMAP: &str = r#"
xkb_keymap {
    xkb_keycodes {
          <1> = 9;
    };
    xkb_types {
    };
    xkb_compatibility {
    };
    xkb_symbols {
        key <1> { [ F13 ] };
    };
};
"#;

struct KeymapFd {
    fd: Rc<OwnedFd>,
    len: u32,
}

struct Names {
    rules: Option<&'static str>,
    model: Option<&'static str>,
    layout: Option<&'static str>,
    variant: Option<&'static str>,
    options: Option<&'static str>,
}

#[derive(Copy, Clone)]
enum BadFd {
    Pipe,
    Truncated,
}

#[derive(Copy, Clone)]
enum KeymapTarget {
    Seat,
    Device,
    SeatBuilder,
    DeviceBuilder,
}

fn sealed_memfd(text: &str) -> TestResult<KeymapFd> {
    let memfd = uapi::memfd_create("keymap", c::MFD_CLOEXEC | c::MFD_ALLOW_SEALING)?;
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    let n = uapi::write(memfd.raw(), &bytes[..])?;
    tassert_eq!(n, bytes.len());
    uapi::fcntl_add_seals(
        memfd.raw(),
        c::F_SEAL_SEAL | c::F_SEAL_GROW | c::F_SEAL_SHRINK,
    )?;
    Ok(KeymapFd {
        fd: Rc::new(memfd),
        len: text.len() as u32,
    })
}

fn alive(run: &TestRun, client: &TestClient) -> bool {
    run.state.clients.get(client.id).is_ok()
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let kb_id = ds.kb.common.id.raw();
    let mouse_id = ds.mouse.common.id.raw();
    let client = run.create_client()?;
    let ji = client.get_jay_input();
    let kb_ctx = &run.state.kb_ctx;

    let device_keymap_text = |id| {
        let handlers = run.state.input_device_handlers.borrow();
        handlers
            .get(&crate::backend::InputDeviceId::from_raw(id))
            .and_then(|d| d.data.keymap.get())
            .map(|m| m.map_text.clone())
    };

    let parsed = kb_ctx.parse_keymap(KEYMAP.as_bytes(), None)?;
    let KeymapFd { fd, len } = sealed_memfd(KEYMAP)?;
    tassert_ne!(&ds.seat.keymap().map_text, &parsed.map_text);
    client.send_jay_input_set_keymap(ji.id, "default", &fd, len);
    client.sync().await;
    tassert_eq!(ji.take_errors(), Vec::<String>::new());
    tassert_eq!(&ds.seat.keymap().map_text, &parsed.map_text);

    client.send_jay_input_get_keymap(ji.id, "default");
    client.sync().await;
    tassert_eq!(ji.take_keymaps()?, vec![parsed.map_text.clone()]);

    let KeymapFd {
        fd: bad_fd,
        len: bad_len,
    } = sealed_memfd("this is not a keymap")?;
    client.send_jay_input_set_keymap(ji.id, "default", &bad_fd, bad_len);
    client.send_jay_input_set_device_keymap(ji.id, kb_id, &bad_fd, bad_len);
    client.send_jay_input_set_keymap(ji.id, "nope", &fd, len);
    client.send_jay_input_set_device_keymap(ji.id, 9999, &fd, len);
    client.sync().await;
    let errors = ji.take_errors();
    tassert_eq!(errors.len(), 4);
    tassert!(errors[0].starts_with("Could not parse keymap: could not parse the keymap"));
    tassert!(errors[1].starts_with("Could not parse keymap: could not parse the keymap"));
    tassert_eq!(errors[2].as_str(), "There is no seat called nope");
    tassert_eq!(errors[3].as_str(), "There is no device with id 9999");
    tassert_eq!(&ds.seat.keymap().map_text, &parsed.map_text);
    tassert_eq!(device_keymap_text(kb_id), None);

    client.send_jay_input_get_device_keymap(ji.id, kb_id);
    client.sync().await;
    tassert_eq!(ji.take_keymaps()?.len(), 0);
    tassert_eq!(ji.take_errors(), Vec::<String>::new());

    client.send_jay_input_set_device_keymap(ji.id, kb_id, &fd, len);
    client.sync().await;
    tassert_eq!(device_keymap_text(kb_id), Some(parsed.map_text.clone()));
    client.send_jay_input_get_device_keymap(ji.id, kb_id);
    client.sync().await;
    tassert_eq!(ji.take_keymaps()?, vec![parsed.map_text.clone()]);

    let names = Names {
        rules: Some("evdev"),
        model: Some("pc105"),
        layout: Some("de"),
        variant: Some("nodeadkeys"),
        options: Some("compose:ralt"),
    };
    let from_names = kb_ctx.keymap_from_rmlvo(
        names.rules,
        names.model,
        names.layout,
        names.variant,
        names.options,
        None,
    )?;
    client.send_jay_input_set_keymap_from_names(
        ji.id,
        "default",
        names.rules,
        names.model,
        names.layout,
        names.variant,
        names.options,
    );
    client.send_jay_input_set_device_keymap_from_names(
        ji.id,
        mouse_id,
        names.rules,
        names.model,
        names.layout,
        names.variant,
        names.options,
    );
    client.send_jay_input_set_keymap_from_names(ji.id, "nope", None, None, None, None, None);
    client.send_jay_input_set_device_keymap_from_names(ji.id, 9999, None, None, None, None, None);
    client.sync().await;
    tassert_eq!(
        ji.take_errors(),
        vec![
            "There is no seat called nope".to_string(),
            "There is no device with id 9999".to_string(),
        ]
    );
    tassert_eq!(&ds.seat.keymap().map_text, &from_names.map_text);
    tassert_eq!(
        device_keymap_text(mouse_id),
        Some(from_names.map_text.clone())
    );

    let map_builder = client.send_jay_compositor_create_keymap_builder();
    client.send_jay_keymap_builder_set_map(map_builder, &fd, len);
    client.send_jay_keymap_builder_set_shortcuts_group(map_builder, 1);
    client.send_jay_input_set_keymap_from_builder(ji.id, "default", map_builder);
    client.sync().await;
    tassert_eq!(ji.take_errors(), Vec::<String>::new());
    tassert_eq!(&ds.seat.keymap().map_text, &parsed.map_text);
    tassert_eq!(ds.seat.keymap().shortcuts_group, Some(GroupIndex(1)));

    client.send_jay_input_set_keymap_from_builder(ji.id, "default", map_builder);
    client.send_jay_input_set_device_keymap_from_builder(ji.id, kb_id, map_builder);
    client.sync().await;
    tassert_eq!(
        ji.take_errors(),
        vec!["Keymap builder has neither a map nor names set".to_string(); 2]
    );
    client.send_jay_keymap_builder_destroy(map_builder);

    let names_builder = client.send_jay_compositor_create_keymap_builder();
    client.send_jay_keymap_builder_set_names(
        names_builder,
        names.rules,
        names.model,
        names.layout,
        names.variant,
        names.options,
    );
    client.send_jay_keymap_builder_set_shortcuts_group(names_builder, 0);
    client.send_jay_input_set_device_keymap_from_builder(ji.id, kb_id, names_builder);
    client.sync().await;
    tassert_eq!(ji.take_errors(), Vec::<String>::new());
    let expected = kb_ctx.keymap_from_rmlvo(
        names.rules,
        names.model,
        names.layout,
        names.variant,
        names.options,
        Some(GroupIndex(0)),
    )?;
    tassert_eq!(device_keymap_text(kb_id), Some(expected.map_text.clone()));
    {
        let handlers = run.state.input_device_handlers.borrow();
        let Some(dev) = handlers.get(&ds.kb.common.id) else {
            bail!("keyboard has no device handler");
        };
        let Some(map) = dev.data.keymap.get() else {
            bail!("keyboard has no keymap");
        };
        tassert_eq!(map.shortcuts_group, Some(GroupIndex(0)));
    }
    client.send_jay_keymap_builder_destroy(names_builder);

    let seat_builder = client.send_jay_compositor_create_keymap_builder();
    client.send_jay_keymap_builder_set_map(seat_builder, &fd, len);
    client.send_jay_input_set_keymap_from_builder(ji.id, "nope", seat_builder);
    let device_builder = client.send_jay_compositor_create_keymap_builder();
    client.send_jay_keymap_builder_set_names(device_builder, None, None, None, None, None);
    client.send_jay_input_set_device_keymap_from_builder(ji.id, 9999, device_builder);
    let missing: JayKeymapBuilderId = client.new_synthetic_id();
    client.send_jay_input_set_keymap_from_builder(ji.id, "default", missing);
    client.send_jay_input_set_device_keymap_from_builder(ji.id, kb_id, missing);
    client.sync().await;
    let errors = ji.take_errors();
    tassert_eq!(errors.len(), 4);
    tassert_eq!(errors[0].as_str(), "There is no seat called nope");
    tassert_eq!(errors[1].as_str(), "There is no device with id 9999");
    tassert!(errors[2].starts_with("There is no `jay_keymap_builder` with id"));
    tassert!(errors[3].starts_with("There is no `jay_keymap_builder` with id"));
    client.send_jay_keymap_builder_destroy(seat_builder);
    client.send_jay_keymap_builder_destroy(device_builder);
    client.sync().await;
    tassert!(alive(&run, &client));

    for bad_fd in [BadFd::Pipe, BadFd::Truncated] {
        for target in [
            KeymapTarget::Seat,
            KeymapTarget::Device,
            KeymapTarget::SeatBuilder,
            KeymapTarget::DeviceBuilder,
        ] {
            let client = run.create_client()?;
            let ji = client.get_jay_input();
            client.sync().await;
            tassert!(alive(&run, &client));
            let fd = match bad_fd {
                BadFd::Pipe => {
                    let pipe = uapi::pipe2(c::O_CLOEXEC)?;
                    Rc::new(pipe.0)
                }
                BadFd::Truncated => Rc::new(uapi::memfd_create("keymap", c::MFD_CLOEXEC)?),
            };
            match target {
                KeymapTarget::Seat => {
                    client.send_jay_input_set_keymap(ji.id, "default", &fd, 16);
                }
                KeymapTarget::Device => {
                    client.send_jay_input_set_device_keymap(ji.id, kb_id, &fd, 16);
                }
                KeymapTarget::SeatBuilder => {
                    let builder = client.send_jay_compositor_create_keymap_builder();
                    client.send_jay_keymap_builder_set_map(builder, &fd, 16);
                    client.send_jay_input_set_keymap_from_builder(ji.id, "default", builder);
                }
                KeymapTarget::DeviceBuilder => {
                    let builder = client.send_jay_compositor_create_keymap_builder();
                    client.send_jay_keymap_builder_set_map(builder, &fd, 16);
                    client.send_jay_input_set_device_keymap_from_builder(ji.id, kb_id, builder);
                }
            }
            client.sync().await;
            match target {
                KeymapTarget::Seat | KeymapTarget::Device => {
                    tassert!(!alive(&run, &client));
                }
                KeymapTarget::SeatBuilder | KeymapTarget::DeviceBuilder => {
                    tassert!(alive(&run, &client));
                    let errors = ji.take_errors();
                    tassert_eq!(errors.len(), 1);
                    let expected_error = match bad_fd {
                        BadFd::Pipe => "Could not access client memory: mmap failed",
                        BadFd::Truncated => {
                            "Could not access client memory: A SIGBUS occurred while accessing mapped memory"
                        }
                    };
                    tassert!(errors[0].starts_with(expected_error));
                }
            }
        }
    }

    tassert_eq!(&ds.seat.keymap().map_text, &parsed.map_text);
    tassert_eq!(device_keymap_text(kb_id), Some(expected.map_text.clone()));

    Ok(())
}
