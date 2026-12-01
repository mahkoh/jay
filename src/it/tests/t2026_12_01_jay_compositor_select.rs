use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::JayToplevelId;
use crate::wire::WlSeatId;
use std::rc::Rc;

testcase!();

const KEY_ESC: u32 = 1;

/// Test selecting toplevels and workspaces via jay_compositor with an explicit seat
/// and with the most recently used seat.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let win = client.create_window().await?;
    win.map2().await?;

    let pos = win.tl.server.node_absolute_position(LiveTL);
    ds.move_to(pos.x1() + pos.width() / 2, pos.y1() + pos.height() / 2);
    client.sync().await;

    let select = client.select_toplevel(seat.seat.id);
    client.sync().await;
    tassert_eq!(select.done.get(), None);
    ds.mouse.click(BTN_LEFT);
    client.sync().await;
    let Some(id) = select.done.get() else {
        bail!("Toplevel selection did not complete");
    };
    tassert!(id.is_some());
    let data = win.tl.server.tl_data();
    let Some(jtl) = data.jay_toplevels.get(&(client.id, id)) else {
        bail!("Selected toplevel has no jay_toplevel");
    };
    tassert_eq!(jtl.toplevel.node_id(), win.tl.server.node_id);

    let select = client.select_toplevel(WlSeatId::NONE);
    client.sync().await;
    tassert_eq!(select.done.get(), None);
    ds.kb.press(KEY_ESC);
    client.sync().await;
    tassert_eq!(select.done.get(), Some(JayToplevelId::NONE));

    let select = client.select_workspace(seat.seat.id);
    client.sync().await;
    tassert!(!select.cancelled.get());
    ds.kb.press(KEY_ESC);
    client.sync().await;
    tassert!(select.cancelled.get());
    tassert_eq!(select.selected.get(), None);

    let Some(ws) = ds.output.node_state[LiveTL].workspace.get() else {
        bail!("Output has no workspace");
    };
    let select = client.select_workspace(WlSeatId::NONE);
    client.sync().await;
    tassert_eq!(select.selected.get(), None);
    ds.mouse.click(BTN_LEFT);
    client.sync().await;
    tassert!(!select.cancelled.get());
    let Some(selected) = select.selected.get() else {
        bail!("Workspace selection did not complete");
    };
    tassert_eq!(selected.output, ds.output.global.name.raw());
    tassert!(ws.jay_workspaces.get(&(client.id, selected.id)).is_some());

    Ok(())
}
