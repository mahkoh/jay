use crate::ifs::wl_surface::tray::jay_tray_item_v1::JayTrayItemV1;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_tray::TestJayTrayExt;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::NodeVisitorBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::ObjectId;
use crate::wire::WlBufferId;
use std::rc::Rc;

testcase!();

#[derive(Default)]
struct Visitor {
    tray_items: Vec<Option<ObjectId>>,
}

impl NodeVisitorBase for Visitor {
    fn visit_tray_item(&mut self, node: &Rc<JayTrayItemV1>) {
        self.tray_items.push(node.node_object_id());
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    run.cfg.show_workspace(ds.seat.id(), "1")?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    client.sync().await;

    let registry = client.new_registry();
    client.sync().await;
    let tray = client.bind_jay_tray(&registry)?;
    let surface = client.create_surface_ext().await?;
    let item = tray.get_tray_item(surface.id);
    client.sync().await;
    if item.configure.get().is_none() {
        bail!("tray item was not configured");
    }
    let size = ds.output.node_state[LiveTL]
        .theme
        .sizes
        .tray_icon_size
        .get();
    surface.map(size, size).await?;
    client.sync().await;
    tassert_eq!(ds.output.tray_items.iter().count(), 1);

    let mut visitor = Visitor::default();
    ds.output.node_visit_children(&mut visitor);
    tassert_eq!(visitor.tray_items, [Some(ObjectId::from(item.id))]);

    let pointer_at = async |x: i32, y: i32| {
        ds.mouse.abs(&ds.connector, x as f64, y as f64);
        client.sync().await;
        ds.seat.pointer_node().map(|n| n.node_id())
    };

    let pos = surface.server.node_absolute_position(LiveTL);
    let bar = ds.output.node_state[LiveTL].rects.bar_rel.get();
    tassert!(bar.contains(pos.x1(), pos.y1()));
    let (x, y) = pos.center();
    tassert_eq!(pointer_at(x, y).await, Some(surface.server.node_id()));

    tassert_eq!(pointer_at(x - size * 2, y).await, Some(ds.output.node_id()));

    tassert!(surface.server.node_visible(LiveTL));
    ds.seat.focus_node(win.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert!(!surface.server.node_visible(LiveTL));
    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;
    tassert!(surface.server.node_visible(LiveTL));

    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    surface.attach(WlBufferId::NONE);
    surface.commit();
    client.sync().await;
    tassert!(surface.server.buffer.is_none());
    tassert_eq!(ds.output.tray_items.iter().count(), 1);
    run.cfg.set_bar_separator_width(3)?;
    client.sync().await;
    tassert_eq!(ds.output.tray_items.iter().count(), 1);
    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;
    tassert!(!surface.server.node_visible(LiveTL));

    Ok(())
}
