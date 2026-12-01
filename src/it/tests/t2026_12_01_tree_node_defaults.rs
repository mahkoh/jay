use crate::gfx_api::ScalingFilter;
use crate::gfx_api::create_render_pass;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_tray::TestJayTrayExt;
use crate::it::test_utils::test_dfs::dfs_readlink;
use crate::it::test_utils::test_ouput_node_ext::TestOutputNodeExt;
use crate::it::testrun::TestRun;
use crate::scale::Scale;
use crate::theme::Color;
use crate::tree::Direction;
use crate::tree::FindTreeResult;
use crate::tree::FindTreeUsecase;
use crate::tree::Node;
use crate::tree::NodeBase;
use crate::tree::Transform;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

fn render_ops(run: &TestRun, node: &dyn Node) -> usize {
    create_render_pass(
        (800, 600),
        node,
        &run.state,
        None,
        Scale::from_int(1),
        ScalingFilter::default(),
        false,
        false,
        false,
        false,
        Transform::None,
        None,
        false,
    )
    .ops
    .len()
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;
    let ws = ds.output.workspace2()?;
    let container = win.tl.container_parent()?;
    let focus = || seat.get_keyboard_node().node_id();
    tassert_eq!(focus(), win.surface.server.node_id());

    let root = run.state.root.clone();
    root.clone().node_do_focus_dyn(seat, Direction::Unspecified);
    win.surface
        .server
        .clone()
        .node_do_focus_dyn(seat, Direction::Left);
    client.sync().await;
    tassert_eq!(focus(), win.surface.server.node_id());

    root.clone().node_make_visible_dyn();
    ds.output.clone().node_make_visible_dyn();
    client.sync().await;
    tassert_eq!(ds.output.workspace2()?.id, ws.id);
    tassert!(root.node_visible(LiveTL));
    tassert!(ds.output.node_visible(LiveTL));

    tassert!(root.node_object_id().is_none());
    tassert!(ds.output.node_object_id().is_none());
    tassert!(ws.node_object_id().is_none());
    tassert!(container.node_object_id().is_none());
    tassert!(ws.node_tray_item().is_none());
    tassert!(ds.output.node_tray_item().is_none());
    tassert!(root.clone().node_into_containing_node().is_none());
    tassert!(ds.output.clone().node_into_containing_node().is_none());
    tassert!(win.tl.server.clone().node_into_containing_node().is_none());
    tassert!(win.tl.server.clone().node_into_popup().is_none());
    tassert!(ws.clone().node_into_popup().is_none());
    tassert!(ds.output.clone().node_into_popup().is_none());

    let mut tree = vec![];
    let res = win
        .surface
        .server
        .node_find_tree_at(1, 1, &mut tree, FindTreeUsecase::None);
    tassert!(res == FindTreeResult::Other);
    tassert!(tree.is_empty());

    let registry = client.new_registry();
    client.sync().await;
    let tray = client.bind_jay_tray(&registry)?;
    let surface = client.create_surface().await?;
    let item = tray.get_tray_item(surface.id);
    client.sync().await;
    let buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    surface.attach(buffer.id);
    surface.commit();
    client.sync().await;
    let Some(link) = ds.output.tray_items.iter_valid(LiveTL).next() else {
        bail!("tray item was not mapped");
    };
    let node = link.item.clone();
    tassert!(node.node_visible(LiveTL));
    tassert_eq!(node.object_id(), item.id.into());
    tassert_eq!(render_ops(&run, &*node), 0);
    tassert!(render_ops(&run, &*ds.output) > 0);
    tassert_eq!(
        dfs_readlink(&node.clone().node_debugfs_dyn(), &[])?,
        format!("clients/{}/objects/{}", client.id.raw(), item.id.raw()),
    );
    node.clone().node_do_focus_dyn(seat, Direction::Unspecified);
    node.clone().node_make_visible_dyn();
    client.sync().await;
    tassert_eq!(focus(), win.surface.server.node_id());
    tassert!(node.node_visible(LiveTL));

    Ok(())
}
