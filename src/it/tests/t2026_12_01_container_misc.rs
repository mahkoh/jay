use crate::ifs::wl_seat::BTN_RIGHT;
use crate::ifs::wl_seat::ToplevelSelector;
use crate::ifs::wl_seat::wl_pointer::PendingScroll;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::theme::ContainerBorders;
use crate::tree::ContainingNode;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::toplevel_set_floating;
use crate::utils::clonecell::CloneCell;
use jay_config::Axis;
use jay_config::theme::JcContainerBorders;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = ds.seat.id();

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;
    run.cfg.create_split(seat, Axis::Horizontal)?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    let nested = w3.tl.container_parent()?;
    tassert_ne!(root.node_id(), nested.node_id());

    nested.node_on_pointer_focus(&ds.seat);
    nested.node_on_pointer_unfocus(&ds.seat);
    nested.node_on_leave(&ds.seat);
    nested
        .clone()
        .node_on_axis_event(&ds.seat, &PendingScroll::default());

    run.cfg
        .set_container_borders(JcContainerBorders::FullSmart)?;
    client.sync().await;
    tassert_eq!(root.container_borders(LiveTL), ContainerBorders::Full);
    tassert_eq!(nested.container_borders(LiveTL), ContainerBorders::Full);
    run.cfg.show_workspace(seat, "2")?;
    client.sync().await;
    let w4 = client.create_window().await?;
    w4.map2().await?;
    client.sync().await;
    let root2 = w4.tl.container_parent()?;
    tassert_eq!(
        root2.container_borders(LiveTL),
        ContainerBorders::Separators
    );
    run.cfg.show_workspace(seat, "")?;
    client.sync().await;
    run.cfg
        .set_container_borders(JcContainerBorders::Separators)?;
    client.sync().await;

    tassert!(root.get_child_node(w1.tl.server.node_id()).is_some());
    tassert!(root.get_child_node(ds.output.node_id()).is_none());
    tassert_eq!(nested.clone().node_debugfs().key, 0);

    root.clone()
        .move_child(w2.tl.server.clone(), Direction::Unspecified);
    client.sync().await;
    tassert_eq!(
        root.child_ids(),
        vec![
            w2.tl.server.node_id(),
            w1.tl.server.node_id(),
            nested.node_id(),
        ],
    );

    let ids = root.child_ids();
    let body = root.child_body(&*w1.tl.server)?;
    root.clone().node_child_title_changed(&*ds.output, "title");
    root.clone().node_child_size_changed(&*ds.output, 1, 1);
    root.clone()
        .cnode_replace_child(&*ds.output, w4.tl.server.clone());
    root.clone()
        .cnode_child_attention_request_changed(&*ds.output, true);
    root.clone()
        .cnode_child_attention_request_changed(&*w1.tl.server, false);
    root.clone()
        .cnode_child_icon_factory_changed(ds.output.node_id());
    root.clone().cnode_child_theme_changed(ds.output.node_id());
    root.clone().cnode_set_child_position(&*ds.output, 0, 0);
    client.sync().await;
    tassert_eq!(root.child_ids(), ids);
    tassert_eq!(root.child_body(&*w1.tl.server)?, body);
    tassert!(!root.tl_data().wants_attention.get());
    tassert_eq!(w4.tl.container_parent()?.node_id(), root2.node_id());

    run.state.set_render_ctx(run.state.render_ctx.get());
    client.sync().await;
    client.take_screenshot(false).await?;

    struct Selector(CloneCell<Option<Rc<dyn ToplevelNode>>>);
    impl ToplevelSelector for Rc<Selector> {
        fn set(&self, toplevel: Rc<dyn ToplevelNode>) {
            self.0.set(Some(toplevel));
        }
    }
    let pos = root.node_absolute_position(LiveTL);
    let t1 = root
        .child_title_rect(&*w1.tl.server)?
        .move_(pos.x1(), pos.y1());
    ds.move_to(t1.center().0, t1.center().1);
    client.sync().await;
    let selector = Rc::new(Selector(Default::default()));
    ds.seat.select_toplevel(selector.clone());
    ds.move_to(t1.center().0 + 1, t1.center().1);
    client.sync().await;
    ds.mouse.click(BTN_RIGHT);
    client.sync().await;
    tassert_eq!(
        selector.0.get().map(|tl| tl.node_id()),
        Some(root.node_id())
    );

    w3.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    let w5 = client.create_window().await?;
    w5.map2().await?;
    client.sync().await;
    tassert_eq!(w5.tl.container_parent()?.node_id(), nested.node_id());
    toplevel_set_floating(&run.state, nested.clone(), true);
    client.sync().await;
    let Some(float) = nested.tl_data().float.get() else {
        bail!("container is not floating");
    };

    tassert!(!w3.tl.server.tl_pinned());
    w3.tl.server.tl_set_pinned(true, true);
    client.sync().await;
    tassert!(float.cnode_pinned());
    tassert!(w3.tl.server.tl_pinned());
    w3.tl.server.tl_set_pinned(true, false);
    client.sync().await;
    tassert!(!float.cnode_pinned());

    let b3 = nested.child_abs_body(&*w3.tl.server)?;
    let b5 = nested.child_abs_body(&*w5.tl.server)?;
    nested
        .clone()
        .cnode_set_child_position(&*w5.tl.server, b5.x1() + 10, b5.y1() + 13);
    client.sync().await;
    tassert_eq!(nested.child_abs_body(&*w3.tl.server)?, b3.move_(10, 13));
    tassert_eq!(nested.child_abs_body(&*w5.tl.server)?, b5.move_(10, 13));

    let b5 = nested.child_abs_body(&*w5.tl.server)?;
    nested
        .clone()
        .cnode_resize_child(&*w5.tl.server, None, None, Some(b5.x1() - 1000), None);
    client.sync().await;
    tassert_eq!(nested.child_abs_body(&*w3.tl.server)?.width(), 0);
    tassert_eq!(nested.child_abs_body(&*w5.tl.server)?.width(), 0);
    let b5 = nested.child_abs_body(&*w5.tl.server)?;
    nested
        .clone()
        .cnode_resize_child(&*w5.tl.server, Some(b5.x1() + 10), None, None, None);
    client.sync().await;
    tassert_eq!(nested.child_ids().len(), 2);

    Ok(())
}
