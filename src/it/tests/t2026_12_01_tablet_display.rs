use crate::cursor::KnownCursor;
use crate::ifs::wl_seat::tablet::TabletToolType;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::wire::WlSurfaceId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let tablet = run.backend.create_tablet("display-tablet");
    run.state.idle().await;
    run.cfg
        .set_input_device_seat(tablet.common.id, ds.seat.id())?;
    run.state.idle().await;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let tablet_seat = client.get_tablet_seat(&seat.seat);
    client.sync().await;

    let win = client.create_window().await?;
    win.map2().await?;

    let tool = tablet.add_tool(TabletToolType::Pen, vec![]);
    client.sync().await;
    let Some(client_tool) = tablet_seat.tools.borrow().first().cloned() else {
        bail!("The tool was not announced");
    };

    let proximity_in = client_tool.proximity_in.expect()?;
    tool.move_to(0.5, 0.5);
    client.sync().await;
    let enter = proximity_in.next()?;
    tassert_eq!(enter.surface, win.surface.id);

    let Some(cursor) = ds.seat.cursor_group().active() else {
        bail!("No cursor is active");
    };
    tassert_ne!(cursor.id, ds.seat.pointer_cursor().id);
    client.send_zwp_tablet_tool_v2_set_cursor(
        client_tool.id,
        enter.serial,
        WlSurfaceId::NONE,
        0,
        0,
    );
    client.sync().await;
    tassert_eq!(cursor.desired_known_cursor(), None);

    let proximity_out = client_tool.proximity_out.expect()?;
    win.tl.core.destroy();
    client.send_xdg_surface_destroy(win.xdg.id);
    client.send_wl_surface_destroy(win.surface.id);
    client.sync().await;
    proximity_out.next()?;
    tassert_eq!(cursor.desired_known_cursor(), Some(KnownCursor::Default));

    Ok(())
}
