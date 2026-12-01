use crate::ifs::wl_seat::BTN_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::ContainingNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceType;
use std::rc::Rc;

testcase!();

async fn click_at(run: &TestRun, ds: &DefaultSetup, x: i32, y: i32) {
    ds.mouse.abs(&ds.connector, x as f64, y as f64);
    run.state.idle().await;
    drop(ds.mouse.click(BTN_LEFT));
    run.state.idle().await;
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.state.double_click_distance.set(-1);

    let client = run.create_client()?;
    let win1 = client.create_window().await?;
    win1.map2().await?;
    win1.set_floating(true);
    client.sync().await;

    let float1 = win1.tl.float_parent()?;
    let theme = &float1.node_state[LiveTL].theme;
    let bw = theme.sizes.border_width.get();
    let th = theme.sizes.title_height.get();
    tassert!(th > 0);

    let start = Rect::new_sized(200, 150, 300, 200).unwrap();
    float1.set_position(start);
    client.sync().await;

    let title_y = start.y1() + bw + th / 2;
    let icon_x = |idx: i32| start.x1() + bw + idx * th + th / 2;

    tassert!(!theme.show_pin_icon.get());
    click_at(&run, &ds, icon_x(0), title_y).await;
    tassert!(!float1.cnode_pinned());

    run.state.set_show_pin_icon(true);
    client.sync().await;
    tassert!(theme.show_pin_icon.get());

    click_at(&run, &ds, icon_x(0), title_y).await;
    tassert!(float1.cnode_pinned());
    tassert_eq!(float1.node_state[LiveTL].position.get(), start);

    click_at(&run, &ds, icon_x(2), title_y).await;
    tassert!(float1.cnode_pinned());

    click_at(&run, &ds, icon_x(0), title_y).await;
    tassert!(!float1.cnode_pinned());

    run.state.set_show_pin_icon(false);
    client.sync().await;
    tassert!(!theme.show_pin_icon.get());

    float1.clone().cnode_set_pinned(true);
    client.sync().await;
    click_at(&run, &ds, icon_x(0), title_y).await;
    tassert!(!float1.cnode_pinned());

    let overlay = run.state.create_overlay_workspace("o1");
    run.state.show_workspace2(None, &ds.output, &overlay);
    let win2 = client.create_window().await?;
    win2.map2().await?;
    client.sync().await;
    let float2 = win2.tl.float_parent()?;
    tassert_eq!(
        float2.node_state[LiveTL].workspace_ty.get(),
        WorkspaceType::Overlay,
    );
    float2.set_position(start);
    float2.clone().cnode_set_pinned(true);
    client.sync().await;

    click_at(&run, &ds, icon_x(0), title_y).await;
    tassert!(float2.cnode_pinned());
    tassert!(!float1.cnode_pinned());

    click_at(&run, &ds, icon_x(1), title_y).await;
    tassert!(!float2.cnode_pinned());

    click_at(&run, &ds, icon_x(1), title_y).await;
    tassert!(!float2.cnode_pinned());

    Ok(())
}
