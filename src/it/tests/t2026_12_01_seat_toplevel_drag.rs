use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    let second = run.create_second_output().await?;

    let client = run.create_client()?;
    let tseat = client.get_default_seat().await?;
    let source = client.create_data_source();
    let dev = client.get_data_device(&tseat.seat);
    let drag = client.get_xdg_toplevel_drag(&source);
    let origin = client.create_window().await?;
    origin.map2().await?;
    let dragged = client.create_window().await?;
    dragged.map2().await?;
    origin.map().await?;
    client.sync().await;
    let (ox, oy) = origin.tl.server.node_absolute_position(LiveTL).center();
    ds.move_to(ox, oy);
    client.sync().await;

    let button = tseat.pointer.button.expect()?;
    let click = ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let serial = button.next().with_context(|| "button")?.serial;
    drag.attach(&dragged.tl, 10, 10);
    source.set_actions(1);
    dev.start_drag(&source, &origin.surface, None, serial);
    client.sync().await;
    tassert!(seat.toplevel_drag().is_some());

    ds.move_to(ox + 20, oy + 30);
    client.sync().await;
    let pos = dragged.tl.server.node_absolute_position(LiveTL);
    tassert_eq!(pos.position(), (ox + 20 - 10, oy + 30 - 10));

    run.state.set_backend_idle(true);
    client.sync().await;
    tassert!(!dragged.tl.server.node_visible(LiveTL));
    run.state.set_backend_idle(false);
    client.sync().await;
    tassert!(dragged.tl.server.node_visible(LiveTL));

    let sp = second.node_absolute_position(LiveTL);
    ds.move_to(sp.x1() + 100, sp.y1() + 100);
    client.sync().await;
    tassert_eq!(dragged.surface.server.get_output().id, second.id);

    drop(click);
    client.sync().await;
    tassert!(seat.toplevel_drag().is_none());

    Ok(())
}
