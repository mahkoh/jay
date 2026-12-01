use crate::backend::InputDeviceCapability;
use crate::backend::InputEvent;
use crate::fixed::Fixed;
use crate::globals::Global;
use crate::globals::GlobalBase;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::zwlr_layer_shell_v1::TOP;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_ext_idle_notification::TestIdleEvent;
use crate::it::test_ifs::test_layer_surface::ANCHOR_LEFT;
use crate::it::test_ifs::test_layer_surface::ANCHOR_TOP;
use crate::it::test_ifs::test_layer_surface::TestLayerShellExt;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::ContainerTarget;
use crate::tree::Node;
use crate::tree::NodeBase;
use crate::tree::RelativeAxis;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlSeat;
use std::rc::Rc;

testcase!();

const KI_ON_DEMAND: u32 = 2;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);
    let dir = seat.clone().debugfs(&run.state);

    seat.set_mono(ContainerTarget::Auto, true);
    seat.set_split_relative(ContainerTarget::Auto, RelativeAxis::Major);
    seat.create_split(ContainerSplit::Vertical);
    seat.create_split_relative(RelativeAxis::Minor);
    seat.focus_parent();
    seat.set_floating(true);
    seat.close();
    seat.set_fullscreen(true);
    tassert!(!seat.get_fullscreen());
    tassert!(seat.get_keyboard_node().node_into_toplevel().is_none());

    let client = run.create_client()?;
    let tseat = client.get_default_seat().await?;
    let enters = tseat.kb.enter.expect()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let serial1 = enters.next().with_context(|| "enter")?.serial;
    drop(enters);
    let float = client.create_window().await?;
    float.map2().await?;
    float.set_floating(true);
    seat.focus_toplevel(float.tl.server.clone());
    client.sync().await;
    seat.focus_parent();
    client.sync().await;
    tassert_eq!(
        seat.get_keyboard_node().node_id(),
        float.surface.server.node_id()
    );
    seat.focus_toplevel(win.tl.server.clone());
    client.sync().await;

    let dd1 = client.get_data_device(&tseat.seat);
    let dd2 = client.get_data_device(&tseat.seat);
    client.send_wl_data_device_release(dd2.id);
    let pd1 = client.get_primary_selection_device(&tseat.seat);
    let pd2 = client.get_primary_selection_device(&tseat.seat);
    client.send_zwp_primary_selection_device_v1_destroy(pd2.id);
    client.sync().await;

    let buttons = tseat.pointer.button.expect()?;
    let (wx, wy) = win.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(wx, wy);
    client.sync().await;
    drop(ds.mouse.click(BTN_LEFT));
    client.sync().await;
    let serial2 = buttons.last()?.serial;

    let src = client.create_data_source();
    src.offer("text/plain");
    dd1.set_selection(&src, serial2);
    dd1.set_selection(&src, serial2);
    client.sync().await;
    tassert_eq!(dfs_read(&dir, &["has_selection"])?, "true\n");
    let first = seat.get_selection().map(|s| s.source_data().id);
    tassert!(first.is_some());
    let src2 = client.create_data_source();
    src2.offer("text/plain");
    dd1.set_selection(&src2, serial1);
    client.sync().await;
    tassert_eq!(seat.get_selection().map(|s| s.source_data().id), first);

    let other = run.create_client()?;
    let oseat = other.get_default_seat().await?;
    let opd = other.get_primary_selection_device(&oseat.seat);
    let ow = other.create_window().await?;
    ow.map2().await?;
    seat.focus_toplevel(win.tl.server.clone());
    other.sync().await;
    float.tl.core.destroy();
    client.sync().await;
    let (ox, oy) = ow.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(2, 2);
    other.sync().await;
    let pointer_enters = oseat.pointer.enter.expect()?;
    ds.move_to(ox, oy);
    other.sync().await;
    let pserial = pointer_enters
        .next()
        .with_context(|| "pointer enter")?
        .serial;
    tassert_eq!(
        seat.get_keyboard_node().node_id(),
        win.surface.server.node_id()
    );
    let psrc = other.create_primary_selection_source();
    psrc.offer("text/plain");
    opd.set_selection(&psrc, pserial);
    other.sync().await;
    tassert_eq!(dfs_read(&dir, &["has_primary_selection"])?, "true\n");
    drop(pd1);

    let bad = run.create_client()?;
    let bseat = bad.get_default_seat().await?;
    let benters = bseat.kb.enter.expect()?;
    let bwin = bad.create_window().await?;
    bwin.map2().await?;
    seat.focus_toplevel(bwin.tl.server.clone());
    bad.sync().await;
    let bserial = benters.last()?.serial;
    let bdd = bad.get_data_device(&bseat.seat);
    let bsrc = bad.create_data_source();
    bsrc.offer("text/plain");
    bsrc.set_actions(1);
    let _drag = bad.get_xdg_toplevel_drag(&bsrc);
    bdd.set_selection(&bsrc, bserial);
    bad.sync().await;
    tassert!(run.state.clients.get(bad.id).is_err());

    let v1 = client.bind_global::<crate::wire::WlSeatId>(seat.name(), WlSeat, 1);
    let v3 = client.get_default_seat2(3).await?;
    let repeat = v3.kb.repeat_info.expect()?;
    seat.set_rate(30, 300);
    client.sync().await;
    tassert!(repeat.next().is_err());
    seat.set_rate(25, 250);
    let _ = v1;
    client.sync().await;

    let lone = run.create_client()?;
    let lseat = lone.get_default_seat().await?;
    lseat.seat.release();
    lone.sync().await;
    let multi = run.create_client()?;
    let _m1 = multi.get_default_seat().await?;
    let _m2 = multi.get_default_seat().await?;
    multi.sync().await;
    multi.kill();
    drop(multi);
    run.state.idle().await;

    let old_mouse =
        run.backend
            .create_input_device("old-mouse", &[InputDeviceCapability::Pointer], None);
    client.sync().await;
    old_mouse.send(InputEvent::Motion {
        time_usec: old_mouse.now() - 10_000_000,
        dx: Fixed::from_int(1),
        dy: Fixed::from_int(0),
        dx_unaccelerated: Fixed::from_int(1),
        dy_unaccelerated: Fixed::from_int(0),
    });
    client.sync().await;
    let notification = client.get_idle_notification(&tseat.seat, 0);
    let events = notification.events.expect()?;
    client.sync().await;
    tassert_eq!(events.next()?, TestIdleEvent::Idled);
    tassert_eq!(dfs_read(&dir, &["num_idle_notifications"])?, "1\n");
    ds.mouse.rel(1.0, 0.0);
    client.sync().await;
    tassert_eq!(events.next()?, TestIdleEvent::Resumed);
    drop(events);
    notification.destroy();
    old_mouse.remove();
    client.sync().await;

    let surface = client.create_surface_ext().await?;
    let ls = client.create_layer_surface(surface.id, TOP, "misc");
    ls.set_anchor(ANCHOR_TOP | ANCHOR_LEFT);
    ls.set_size(50, 20);
    ls.set_keyboard_interactivity(KI_ON_DEMAND);
    surface.commit();
    client.sync().await;
    let Some(configure) = ls.configure.get() else {
        bail!("layer surface was not configured");
    };
    ls.ack_configure(configure.serial);
    surface.map(50, 20).await?;
    seat.focus_node(surface.server.clone() as Rc<dyn Node>);
    client.sync().await;
    tassert_eq!(
        seat.get_keyboard_workspace().map(|w| w.id),
        ds.output.workspace().map(|w| w.id)
    );

    let kb = run
        .backend
        .create_input_device("misc-kb", &[InputDeviceCapability::Keyboard], None);
    client.sync().await;
    let data = match run.state.input_device_handlers.borrow().get(&kb.common.id) {
        Some(d) => d.data.clone(),
        None => bail!("device has no handler"),
    };
    data.set_keymap(&run.state, Some(run.state.default_keymap.clone()));
    let map = run.state.kb_ctx.parse_keymap(
        run.state.default_keymap.map_text.as_bytes(),
        Some(kbvm::GroupIndex(0)),
    )?;
    seat.set_seat_keymap(&map);
    seat.set_seat_keymap(&run.state.default_keymap.clone());
    data.set_seat(&run.state, None);
    data.set_seat(&run.state, None);
    tassert!(data.seat.get().is_none());
    kb.remove();
    client.sync().await;

    Ok(())
}
