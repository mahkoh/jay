use crate::backend::ButtonState;
use crate::backend::InputDeviceCapability;
use crate::backend::InputEvent;
use crate::globals::Global;
use crate::ifs::wl_seat::BTN_EXTRA;
use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::wl_seat::BTN_RIGHT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const KEY_ESC: u32 = 1;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);
    let dir = seat.clone().debugfs(&run.state);
    let has_dropped = || dfs_read(&dir, &["has_dropped_dnd"]);

    let a = run.create_client()?;
    let sa = a.get_default_seat().await?;
    let a_enters = sa.kb.enter.expect()?;
    let wa = a.create_window().await?;
    wa.map2().await?;
    let kb_serial = a_enters.next().with_context(|| "kb enter")?.serial;
    drop(a_enters);
    let dev_a = a.get_data_device(&sa.seat);

    let b = run.create_client()?;
    let sb = b.get_default_seat().await?;
    let wb = b.create_window().await?;
    wb.map2().await?;
    let dev_b = b.get_data_device(&sb.seat);
    dev_b.keep_offers.set(true);
    wa.map().await?;
    wb.map().await?;
    a.sync().await;

    let ra = wa.surface.server.buffer_abs_pos[LiveTL].get();
    let rb = wb.surface.server.buffer_abs_pos[LiveTL].get();
    let (ax, ay) = ra.center();
    let (bx, by) = rb.center();

    let extra =
        run.backend
            .create_input_device("extra-mouse", &[InputDeviceCapability::Pointer], None);
    a.sync().await;
    let button = |button: u32, state: ButtonState| {
        extra.send(InputEvent::Button {
            time_usec: extra.now(),
            button,
            state,
        });
    };

    let src = a.create_data_source();
    src.offer("text/plain");
    src.set_actions(1);
    let cancelled = src.cancelled.expect()?;
    dev_a.start_drag(&src, &wa.surface, None, kb_serial);
    a.sync().await;
    tassert!(cancelled.next().is_ok());
    drop(cancelled);

    let other_surface = a.create_surface().await?;
    ds.move_to(ax, ay);
    a.sync().await;
    let buttons = sa.pointer.button.expect()?;
    let click = ds.mouse.click(BTN_LEFT);
    a.sync().await;
    let serial = buttons.last()?.serial;
    let src = a.create_data_source();
    src.offer("text/plain");
    src.set_actions(1);
    let cancelled = src.cancelled.expect()?;
    dev_a.start_drag(&src, &wa.surface, None, kb_serial);
    dev_a.start_drag(&src, &other_surface, None, serial);
    button(BTN_LEFT, ButtonState::Pressed);
    button(BTN_EXTRA, ButtonState::Released);
    let right = ds.mouse.click(BTN_RIGHT);
    a.sync().await;
    dev_a.start_drag(&src, &wa.surface, None, serial);
    drop(right);
    a.sync().await;
    let enters_b = dev_b.enter.expect()?;
    ds.move_to(bx, by);
    a.sync().await;
    tassert!(enters_b.next().is_err());
    drop(click);
    a.sync().await;
    tassert!(cancelled.next().is_err());
    drop(cancelled);

    ds.move_to(ax, ay);
    a.sync().await;
    let icon = a.create_surface_ext().await?;
    let click = ds.mouse.click(BTN_LEFT);
    a.sync().await;
    let serial = buttons.last()?.serial;
    let dropped = src.dnd_drop_performed.expect()?;
    dev_a.start_drag(&src, &wa.surface, Some(&icon), serial);
    a.sync().await;
    icon.map(10, 10).await?;
    tassert!(seat.dnd_icon().is_some());
    let motions_a = dev_a.motion.expect()?;
    ds.move_to(ax + 5, ay + 5);
    a.sync().await;
    tassert!(motions_a.next().is_ok());
    let leaves_a = dev_a.leave.expect()?;
    let motions_b = dev_b.motion.expect()?;
    let drops_b = dev_b.drop.expect()?;
    ds.move_to(bx, by);
    a.sync().await;
    tassert!(leaves_a.next().is_ok());
    let enter = enters_b.next().with_context(|| "enter b")?;
    tassert_eq!(enter.surface, wb.surface.id);
    let Some(offer) = dev_b.offer.get() else {
        bail!("b did not receive an offer");
    };
    offer.accept(enter.serial, Some("text/plain"));
    offer.set_actions(1, 1);
    ds.move_to(bx + 5, by + 5);
    b.sync().await;
    tassert!(motions_b.next().is_ok());
    drop(ds.mouse.click(BTN_RIGHT));
    a.sync().await;
    tassert!(drops_b.next().is_err());
    drop(click);
    a.sync().await;
    tassert!(drops_b.next().is_ok());
    tassert!(dropped.next().is_ok());
    tassert_eq!(has_dropped()?, "true\n");
    tassert!(seat.dnd_icon().is_none());
    offer.finish();
    offer.destroy();
    src.destroy();
    a.sync().await;
    tassert_eq!(has_dropped()?, "false\n");
    drop(dropped);

    let src = a.create_data_source();
    src.offer("text/plain");
    src.set_actions(1);
    ds.move_to(ax, ay);
    a.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    a.sync().await;
    let serial = buttons.last()?.serial;
    dev_a.start_drag(&src, &wa.surface, None, serial);
    a.sync().await;
    ds.move_to(bx, by);
    a.sync().await;
    tassert!(enters_b.next().is_ok());
    drop(click);
    a.sync().await;
    tassert_eq!(has_dropped()?, "false\n");
    src.destroy();
    a.sync().await;

    let src = a.create_data_source();
    src.offer("text/plain");
    src.set_actions(1);
    ds.move_to(ax, ay);
    a.sync().await;
    let icon2 = a.create_surface_ext().await?;
    let click = ds.mouse.click(BTN_LEFT);
    a.sync().await;
    let serial = buttons.last()?.serial;
    dev_a.start_drag(&src, &wa.surface, Some(&icon2), serial);
    a.sync().await;
    icon2.map(10, 10).await?;
    tassert!(seat.dnd_icon().is_some());
    run.state.set_backend_idle(true);
    a.sync().await;
    run.state.set_backend_idle(false);
    a.sync().await;
    let second = run.create_second_output().await?;
    let sp = second.node_absolute_position(LiveTL);
    ds.move_to(sp.x1() + 50, sp.y1() + 50);
    a.sync().await;
    tassert_eq!(icon2.server.get_output().id, second.id);
    a.send_wl_surface_destroy(icon2.id);
    a.sync().await;
    tassert!(seat.dnd_icon().is_none());
    ds.move_to(ax, ay);
    a.sync().await;
    let cancelled = src.cancelled.expect()?;
    src.destroy();
    a.sync().await;
    drop(click);
    a.sync().await;
    drop(cancelled);

    let src = a.create_data_source();
    src.offer("text/plain");
    src.set_actions(1);
    let click = ds.mouse.click(BTN_LEFT);
    a.sync().await;
    let serial = buttons.last()?.serial;
    let cancelled = src.cancelled.expect()?;
    dev_a.start_drag(&src, &wa.surface, None, serial);
    a.sync().await;
    ds.kb.press(KEY_ESC);
    a.sync().await;
    drop(click);
    a.sync().await;
    tassert_eq!(has_dropped()?, "false\n");
    drop(cancelled);
    src.destroy();
    a.sync().await;

    drop(leaves_a);
    drop(motions_a);
    let leaves_a = dev_a.leave.expect()?;
    let enters_a = dev_a.enter.expect()?;
    let drops_a = dev_a.drop.expect()?;
    let motions_a = dev_a.motion.expect()?;
    ds.move_to(ax, ay);
    a.sync().await;
    let click = ds.mouse.click(BTN_LEFT);
    a.sync().await;
    let serial = buttons.last()?.serial;
    dev_a.start_drag_without_source(&wa.surface, None, serial);
    a.sync().await;
    let ev = enters_a.next().with_context(|| "self enter")?;
    tassert_eq!(ev.surface, wa.surface.id);
    tassert!(ev.id.is_none());
    ds.move_to(ax + 3, ay + 3);
    a.sync().await;
    tassert!(motions_a.next().is_ok());
    ds.move_to(bx, by);
    a.sync().await;
    tassert!(leaves_a.next().is_ok());
    tassert!(enters_b.next().is_err());
    ds.move_to(ax, ay);
    a.sync().await;
    tassert!(enters_a.next().is_ok());
    drop(click);
    a.sync().await;
    tassert!(drops_a.next().is_ok());
    tassert_eq!(has_dropped()?, "true\n");

    let click = ds.mouse.click(BTN_LEFT);
    a.sync().await;
    let serial = buttons.last()?.serial;
    dev_a.start_drag_without_source(&wa.surface, None, serial);
    a.sync().await;
    tassert_eq!(has_dropped()?, "false\n");
    ds.move_to(bx, by);
    a.sync().await;
    wb.tl.core.destroy();
    b.sync().await;
    a.sync().await;
    drop(click);
    a.sync().await;
    tassert_eq!(has_dropped()?, "true\n");

    seat.cancel_dnd();
    tassert_eq!(has_dropped()?, "false\n");
    extra.remove();
    a.sync().await;

    Ok(())
}
