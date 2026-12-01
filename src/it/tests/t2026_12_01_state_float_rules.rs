use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use jay_config::_private::WindowCriterionIpc;
use jay_config::window::JcTileState;
use jay_config::window::XDG_TOPLEVEL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let matcher = run
        .cfg
        .create_window_matcher(WindowCriterionIpc::Types(XDG_TOPLEVEL))?;
    run.cfg
        .set_window_matcher_initial_tile_state(matcher, JcTileState::Floating)?;
    run.cfg
        .set_window_matcher_initial_floating_size(matcher, 321, 234)?;
    run.cfg
        .set_window_matcher_initial_floating_position(matcher, 17, 23)?;
    run.cfg.set_window_matcher_auto_focus(matcher, false)?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.tl.float_parent()?;
    let pos = win.tl.server.node_absolute_position(LiveTL);
    tassert_eq!(pos.position(), (17, 23));
    tassert_eq!(pos.size(), (321, 234));
    tassert_ne!(
        ds.seat.get_keyboard_node().node_id(),
        win.tl.server.node_id()
    );

    Ok(())
}
