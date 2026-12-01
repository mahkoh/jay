use crate::ifs::xdg_positioner::ANCHOR_BOTTOM_LEFT;
use crate::ifs::xdg_positioner::ANCHOR_BOTTOM_RIGHT;
use crate::ifs::xdg_positioner::ANCHOR_TOP_LEFT;
use crate::ifs::xdg_positioner::ANCHOR_TOP_RIGHT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_jay_tray::TestJayTrayExt;
use crate::it::test_ifs::test_jay_tray::TestJayTrayItem;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::theme::Color;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::ObjectId;
use crate::wire::WlBufferId;
use jay_config::theme::JcBarPosition;
use jay_config::theme::sized::BAR_HEIGHT;
use std::rc::Rc;

testcase!();

fn tray_items(output: &OutputNode) -> Vec<ObjectId> {
    output
        .tray_items
        .iter_valid(LiveTL)
        .map(|i| i.item.object_id())
        .collect()
}

fn check_configure(
    item: &TestJayTrayItem,
    size: i32,
    anchor: u32,
    gravity: u32,
    num_configures: usize,
) -> TestResult {
    tassert_eq!(item.configure_size.get(), Some((size, size)));
    tassert_eq!(item.preferred_anchor.get(), Some(anchor));
    tassert_eq!(item.preferred_gravity.get(), Some(gravity));
    tassert_eq!(item.num_configures.get(), num_configures);
    Ok(())
}

fn check_position(
    output: &OutputNode,
    item: &TestJayTrayItem,
    surface: &TestSurface,
    slot: i32,
) -> TestResult {
    let ns = &output.node_state[LiveTL];
    let pos = ns.pos.get();
    let bar = ns.rects.bar_rel.get().move_(pos.x1(), pos.y1());
    let icon_size = output.state.tray_icon_size();
    let Some(link) = output
        .tray_items
        .iter_valid(LiveTL)
        .find(|i| i.item.object_id() == item.id.into())
    else {
        bail!("Tray item {} is not attached to the output", item.id);
    };
    tassert!(link.item.node_visible(LiveTL));
    let rel_pos = link.item.data().rel_pos[LiveTL].get();
    let expected =
        Rect::new_sized_saturating(bar.width() - slot * bar.height(), 1, icon_size, icon_size);
    tassert_eq!(rel_pos, expected);
    let abs_pos = surface.server.buffer_abs_pos[LiveTL].get();
    tassert_eq!(
        (abs_pos.x1(), abs_pos.y1()),
        (bar.x1() + expected.x1(), bar.y1() + expected.y1())
    );
    Ok(())
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;

    run.cfg.set_bar_position(JcBarPosition::Top)?;
    run.sync().await;

    let client = run.create_client()?;
    let registry = client.new_registry();
    client.sync().await;
    let tray = client.bind_jay_tray(&registry)?;

    let icon_size = run.state.tray_icon_size();
    tassert!(icon_size > 0);

    let s1 = client.create_surface().await?;
    let item1 = tray.get_tray_item(s1.id);
    client.sync().await;
    check_configure(
        &item1,
        icon_size,
        ANCHOR_BOTTOM_RIGHT,
        ANCHOR_BOTTOM_LEFT,
        1,
    )?;
    tassert_eq!(tray_items(output), vec![]);

    s1.commit();
    client.sync().await;
    tassert_eq!(tray_items(output), vec![]);

    let buffer1 = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    s1.attach(buffer1.id);
    s1.commit();
    client.sync().await;
    tassert_eq!(tray_items(output), vec![item1.id.into()]);
    check_position(output, &item1, &s1, 1)?;

    let s2 = client.create_surface().await?;
    let item2 = tray.get_tray_item(s2.id);
    client.sync().await;
    check_configure(
        &item2,
        icon_size,
        ANCHOR_BOTTOM_RIGHT,
        ANCHOR_BOTTOM_LEFT,
        1,
    )?;
    let buffer2 = client.create_single_pixel_buffer(Color::from_srgb(0, 255, 0));
    s2.attach(buffer2.id);
    s2.commit();
    client.sync().await;
    tassert_eq!(tray_items(output), vec![item1.id.into(), item2.id.into()]);
    check_position(output, &item2, &s2, 1)?;
    check_position(output, &item1, &s1, 2)?;

    run.cfg.set_bar_position(JcBarPosition::Bottom)?;
    client.sync().await;
    check_configure(&item1, icon_size, ANCHOR_TOP_RIGHT, ANCHOR_TOP_LEFT, 2)?;
    check_configure(&item2, icon_size, ANCHOR_TOP_RIGHT, ANCHOR_TOP_LEFT, 2)?;
    check_position(output, &item2, &s2, 1)?;
    check_position(output, &item1, &s1, 2)?;

    run.cfg.set_size(BAR_HEIGHT, 30)?;
    client.sync().await;
    tassert_eq!(run.state.tray_icon_size(), 28);
    check_configure(&item1, 28, ANCHOR_TOP_RIGHT, ANCHOR_TOP_LEFT, 3)?;
    check_configure(&item2, 28, ANCHOR_TOP_RIGHT, ANCHOR_TOP_LEFT, 3)?;
    check_position(output, &item2, &s2, 1)?;
    check_position(output, &item1, &s1, 2)?;

    s2.attach(WlBufferId::NONE);
    s2.commit();
    client.sync().await;
    tassert_eq!(tray_items(output), vec![item1.id.into()]);
    check_position(output, &item1, &s1, 1)?;

    s2.attach(buffer2.id);
    s2.commit();
    client.sync().await;
    tassert_eq!(tray_items(output), vec![item1.id.into(), item2.id.into()]);
    check_position(output, &item2, &s2, 1)?;
    check_position(output, &item1, &s1, 2)?;

    item2.destroy();
    client.sync().await;
    tassert_eq!(tray_items(output), vec![item1.id.into()]);
    check_position(output, &item1, &s1, 1)?;

    tray.destroy();
    client.sync().await;
    tassert_eq!(tray_items(output), vec![item1.id.into()]);

    item1.destroy();
    client.sync().await;
    tassert_eq!(tray_items(output), vec![]);

    Ok(())
}
