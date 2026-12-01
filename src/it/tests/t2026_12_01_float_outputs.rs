use crate::backend::ConnectorEvent;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::ContainingNode;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let Some(dummy) = run.state.dummy_output.get() else {
        bail!("no dummy output");
    };

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    win1.set_floating(true);
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;

    let float1 = win1.tl.float_parent()?;
    let theme = &float1.node_state[LiveTL].theme;
    let bw = theme.sizes.border_width.get();
    let th = theme.sizes.title_height.get();
    tassert!(bw + th < 50);
    let opos = ds.output.node_state[LiveTL].pos.get();

    let far = Rect::new_sized(10_000, 10_000, 300, 400).unwrap();
    float1.set_position(far);
    client.sync().await;
    float1.ensure_on_output(&dummy);
    client.sync().await;
    tassert_eq!(float1.node_state[LiveTL].position.get(), far);

    float1.set_position(Rect::new_sized(10_000, -50, 300, 400).unwrap());
    client.sync().await;
    float1.ensure_on_output(&ds.output);
    client.sync().await;
    let x1 = opos.x2() - bw - 100;
    tassert_eq!(
        float1.node_state[LiveTL].position.get(),
        Rect::new_sized(x1, opos.y1(), 300, 400).unwrap(),
    );

    float1.clone().cnode_set_pinned(true);
    client.sync().await;
    tassert!(
        ds.output
            .pinned
            .iter()
            .any(|p| p.node_id() == float1.node_id())
    );

    ds.connector.events.send_event(ConnectorEvent::Disconnected);
    client.sync().await;
    tassert_eq!(float1.node_output().map(|o| o.id), Some(dummy.id));
    tassert!(dummy.pinned.iter().any(|p| p.node_id() == float1.node_id()));
    tassert!(float1.cnode_pinned());

    win2.set_floating(true);
    client.sync().await;
    let float2 = win2.tl.float_parent()?;
    tassert!(float2.needs_initial_size.get());
    let pos2 = float2.node_state[LiveTL].position.get();
    tassert_eq!(pos2.position(), (0, 0));

    ds.connector.events.send_event(ConnectorEvent::Connected(
        run.backend.default_monitor_info.clone(),
    ));
    client.sync().await;
    let Some(output) = run.state.root.outputs.get(&ds.connector.id) else {
        bail!("output was not reconnected");
    };
    tassert_eq!(float1.node_output().map(|o| o.id), Some(output.id));
    tassert!(
        output
            .pinned
            .iter()
            .any(|p| p.node_id() == float1.node_id())
    );
    tassert!(!float2.needs_initial_size.get());
    let opos = output.node_state[LiveTL].pos.get();
    let pos2_new = float2.node_state[LiveTL].position.get();
    tassert_eq!(pos2_new.size(), pos2.size());
    tassert_eq!(
        pos2_new.position(),
        (
            opos.x1() + (opos.width() - pos2.width()) / 2,
            opos.y1() + (opos.height() - pos2.height()) / 2,
        ),
    );

    let win3 = client.create_window_no_commit().await?;
    client.send_xdg_toplevel_set_min_size(win3.tl.core.id, 1000, 700);
    client.send_xdg_toplevel_set_max_size(win3.tl.core.id, 1000, 700);
    win3.surface.surface.commit();
    client.sync().await;
    win3.map2().await?;
    client.sync().await;
    let float3 = win3.tl.float_parent()?;
    tassert_eq!(float3.node_state[LiveTL].position.get(), opos);

    Ok(())
}
