use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_zwlr_foreign_toplevel_handle::STATE_ACTIVATED;
use crate::it::test_ifs::test_zwlr_foreign_toplevel_handle::STATE_FULLSCREEN;
use crate::it::testrun::TestRun;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlBufferId;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client1 = run.create_client()?;
    let client2 = run.create_client()?;
    let seat2 = client2.get_default_seat().await?;

    let win1 = client1.create_window().await?;
    win1.tl.core.set_title("a");
    client1.send_xdg_toplevel_set_app_id(win1.tl.core.id, "app-a");
    win1.map().await?;

    let manager = client2.new_zwlr_foreign_toplevel_manager();
    client2.sync().await;
    tassert_eq!(manager.toplevels.borrow().len(), 1);
    let tl1 = manager.toplevels.borrow()[0].clone();
    tassert_eq!(tl1.title.take().as_deref(), Some("a"));
    tassert_eq!(tl1.app_id.take().as_deref(), Some("app-a"));
    tassert!(tl1.done.get() > 0);

    let win2 = client1.create_window().await?;
    win2.map().await?;
    client2.sync().await;
    tassert_eq!(manager.toplevels.borrow().len(), 2);
    let tl2 = manager.toplevels.borrow()[1].clone();
    tassert_eq!(tl2.title.take(), None);
    tassert_eq!(tl2.app_id.take(), None);
    tassert!(tl2.done.get() > 0);

    win2.tl.core.set_title("b");
    client1.send_xdg_toplevel_set_app_id(win2.tl.core.id, "app-b");
    client1.sync().await;
    client2.sync().await;
    tassert_eq!(tl2.title.take().as_deref(), Some("b"));
    tassert_eq!(tl2.app_id.take().as_deref(), Some("app-b"));

    tl2.activate(seat2.seat.id);
    client2.sync().await;
    tassert!(tl2.has_state(STATE_ACTIVATED));
    tassert!(!tl1.has_state(STATE_ACTIVATED));

    tl1.activate(seat2.seat.id);
    client2.sync().await;
    tassert!(tl1.has_state(STATE_ACTIVATED));
    tassert!(!tl2.has_state(STATE_ACTIVATED));

    tl1.set_fullscreen();
    client2.sync().await;
    tassert!(win1.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert!(tl1.has_state(STATE_FULLSCREEN));
    tassert!(!tl2.has_state(STATE_FULLSCREEN));

    tl1.unset_fullscreen();
    client2.sync().await;
    tassert!(!win1.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert!(!tl1.has_state(STATE_FULLSCREEN));

    tl2.close();
    client2.sync().await;
    client1.sync().await;
    tassert!(win2.tl.core.close_requested.get());
    tassert!(!win1.tl.core.close_requested.get());

    win2.surface.attach(WlBufferId::NONE);
    win2.surface.commit();
    client1.sync().await;
    client2.sync().await;
    tassert!(tl2.closed.get());
    tassert!(!tl1.closed.get());

    manager.stop();
    client2.sync().await;
    tassert!(manager.finished.get());

    let win3 = client1.create_window().await?;
    win3.map().await?;
    client2.sync().await;
    tassert_eq!(manager.toplevels.borrow().len(), 2);

    Ok(())
}
