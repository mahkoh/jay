use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    win.set_floating(true);
    client.sync().await;
    let float = win.tl.float_parent()?;
    let ws1 = win.tl.server.tl_data().workspace[LiveTL].get().unwrap();
    let wants_attention = || win.tl.server.tl_data().wants_attention.get();

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    tassert!(!float.node_visible(LiveTL));
    tassert!(!float.node_state[LiveTL].attention_requested.get());

    let token = client.get_activation_token().await?;
    client.activate(&win.surface, &token);
    client.sync().await;
    tassert!(wants_attention());
    tassert!(float.node_state[LiveTL].attention_requested.get());
    tassert!(ws1.attention_requests.active());

    win.set_floating(false);
    client.sync().await;
    tassert!(float.node_state[LiveTL].child.is_none());
    tassert!(!ws1.attention_requests.active());
    win.tl.container_parent()?;
    let ws2 = win.tl.server.tl_data().workspace[LiveTL].get().unwrap();
    tassert_eq!(&*ws2.name, "2");
    tassert!(win.tl.server.node_visible(LiveTL));
    tassert!(!wants_attention());

    run.cfg.show_workspace(ds.seat.id(), "3")?;
    client.sync().await;
    tassert!(!win.tl.server.node_visible(LiveTL));
    let token = client.get_activation_token().await?;
    client.activate(&win.surface, &token);
    client.sync().await;
    tassert!(wants_attention());
    tassert!(ws2.attention_requests.active());

    win.set_floating(true);
    client.sync().await;
    let float = win.tl.float_parent()?;
    tassert!(!float.node_visible(LiveTL));
    tassert!(float.node_state[LiveTL].attention_requested.get());
    tassert!(ws2.attention_requests.active());

    run.cfg.show_workspace(ds.seat.id(), "2")?;
    client.sync().await;
    tassert!(float.node_visible(LiveTL));
    tassert!(!wants_attention());
    tassert!(!float.node_state[LiveTL].attention_requested.get());
    tassert!(!ws2.attention_requests.active());

    Ok(())
}
