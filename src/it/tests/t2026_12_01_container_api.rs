use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_container_node_ext::TestContainerExt;
use crate::it::testrun::TestRun;
use crate::tree::ContainerMonoStyle;
use crate::tree::ContainerSplit;
use crate::tree::Direction;
use crate::tree::NodeBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::utils::static_text::StaticText;
use jay_config::Axis;
use jay_config::JcContainerTarget;
use jay_config::JcRelativeAxis;
use jay_config::window::JcMonoStyle;
use std::rc::Rc;

testcase!();

/// Test the container getters, setters, and relative splits, including calls
/// that are rejected or that do not change anything.
async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat_id = ds.seat.id();

    tassert_eq!(ContainerSplit::Horizontal.text(), "Horizontal");
    tassert_eq!(ContainerSplit::Vertical.text(), "Vertical");
    tassert_eq!(ContainerMonoStyle::Tabbed.text(), "Tabbed");
    tassert_eq!(ContainerMonoStyle::Stacked.text(), "Stacked");

    let client = run.create_client()?;
    let w1 = client.create_window().await?;
    w1.map2().await?;
    let w2 = client.create_window().await?;
    w2.map2().await?;
    let w3 = client.create_window().await?;
    w3.map2().await?;
    client.sync().await;

    let root = w1.tl.container_parent()?;
    tassert_eq!(format!("{:?}", root), "ContainerNode { .. }");
    tassert_eq!(run.cfg.get_split(seat_id)?, Axis::Horizontal);

    let pos = w3.tl.server.node_absolute_position(LiveTL);
    tassert!(pos.height() > pos.width());
    run.cfg
        .create_split_relative(seat_id, JcRelativeAxis::Major)?;
    client.sync().await;
    let inner = w3.tl.container_parent()?;
    tassert_ne!(inner.node_id(), root.node_id());
    tassert_eq!(
        inner.node_state[LiveTL].split.get(),
        ContainerSplit::Vertical
    );
    tassert_eq!(run.cfg.get_split(seat_id)?, Axis::Vertical);

    run.cfg
        .set_split_relative(seat_id, JcContainerTarget::Parent, JcRelativeAxis::Minor)?;
    client.sync().await;
    tassert_eq!(
        inner.node_state[LiveTL].split.get(),
        ContainerSplit::Horizontal,
    );

    w1.tl.server.node_do_focus(&ds.seat, Direction::Unspecified);
    client.sync().await;
    let pos = root.node_absolute_position(LiveTL);
    tassert!(pos.width() > pos.height());
    run.cfg
        .set_split_relative(seat_id, JcContainerTarget::Parent, JcRelativeAxis::Minor)?;
    client.sync().await;
    tassert_eq!(
        root.node_state[LiveTL].split.get(),
        ContainerSplit::Vertical
    );
    run.cfg
        .set_split_relative(seat_id, JcContainerTarget::Parent, JcRelativeAxis::Major)?;
    client.sync().await;
    tassert_eq!(
        root.node_state[LiveTL].split.get(),
        ContainerSplit::Horizontal,
    );

    let title = root.tl_data().title.borrow().clone();
    root.set_split(ContainerSplit::Horizontal);
    client.sync().await;
    tassert_eq!(root.tl_data().title.borrow().as_str(), title.as_str());

    root.set_mono_style(ContainerMonoStyle::Stacked);
    client.sync().await;
    tassert_eq!(
        run.cfg
            .get_container_mono_style(seat_id, JcContainerTarget::Parent)?,
        JcMonoStyle::Stacked,
    );
    root.set_mono_style(ContainerMonoStyle::Tabbed);
    client.sync().await;
    tassert_eq!(
        run.cfg
            .get_container_mono_style(seat_id, JcContainerTarget::Parent)?,
        JcMonoStyle::Tabbed,
    );
    root.set_mono_style(ContainerMonoStyle::Tabbed);
    client.sync().await;
    tassert_eq!(
        root.node_state[LiveTL].mono_style.get(),
        ContainerMonoStyle::Tabbed,
    );

    let root_children = vec![
        w1.tl.server.node_id(),
        w2.tl.server.node_id(),
        inner.node_id(),
    ];
    tassert_eq!(root.child_ids(), root_children.clone());

    root.set_mono(Some(&*w3.tl.server));
    client.sync().await;
    tassert!(!root.is_mono());

    root.add_child_after(&*w3.tl.server, w2.tl.server.clone());
    root.add_child_before(&*w3.tl.server, w2.tl.server.clone());
    client.sync().await;
    tassert_eq!(root.child_ids(), root_children.clone());

    root.append_child(w1.tl.server.clone());
    client.sync().await;
    tassert_eq!(root.child_ids(), root_children.clone());
    tassert_eq!(root.node_state[LiveTL].num_children.get(), 3);

    root.clone()
        .move_child(w3.tl.server.clone(), Direction::Left);
    client.sync().await;
    tassert_eq!(root.child_ids(), root_children.clone());
    tassert_eq!(inner.child_ids(), vec![w3.tl.server.node_id()]);

    root.clone()
        .move_focus_from_child(&ds.seat, &*w3.tl.server, Direction::Left);
    client.sync().await;
    tassert_eq!(
        ds.seat.get_keyboard_node().node_id(),
        w1.surface.server.node_id(),
    );

    Ok(())
}
