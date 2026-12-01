use crate::ifs::wl_seat::BTN_LEFT;
use crate::ifs::xdg_positioner::ANCHOR_BOTTOM_RIGHT;
use crate::ifs::xdg_positioner::ANCHOR_TOP_LEFT;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use std::rc::Rc;

testcase!();

const RESIZE_EDGE_BOTTOM_RIGHT: u32 = 10;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let win = client.create_window().await?;
    win.map2().await?;

    let positioner = client.create_xdg_positioner();
    positioner.set_size(100, 100);
    positioner.set_anchor_rect(50, 50, 1, 1);
    positioner.set_anchor(ANCHOR_TOP_LEFT);
    positioner.set_gravity(ANCHOR_BOTTOM_RIGHT);

    let surface = client.create_surface_ext().await?;
    let xdg = client.create_xdg_surface(surface.id);
    let popup = xdg.create_popup(&win.xdg, &positioner).await?;
    surface.commit();
    client.sync().await;
    let Some(serial) = xdg.last_serial.take() else {
        bail!("The popup was not configured");
    };
    xdg.ack_configure(serial);
    tassert_eq!(
        popup.core.configure.take(),
        Rect::new_sized(50, 50, 100, 100)
    );
    surface.map(100, 100).await?;

    let ext = client.get_jay_popup_ext(&popup);
    client.sync().await;

    let pos = popup.server.node_absolute_position(LiveTL);
    tassert_eq!((pos.width(), pos.height()), (100, 100));

    {
        let button = seat.pointer.button.expect()?;
        ds.move_to(pos.x1() + 10, pos.y1() + 10);
        let click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        let serial = button.next().with_context(|| "move button")?.serial;
        ext.move_(&seat.seat, serial);
        client.sync().await;

        ds.move_to(pos.x1() + 60, pos.y1() + 40);
        client.sync().await;
        tassert_eq!(
            popup.server.node_absolute_position(LiveTL),
            pos.move_(50, 30)
        );
        tassert_eq!(
            popup.core.configure.take(),
            Rect::new_sized(100, 80, 100, 100)
        );

        drop(click);
        client.sync().await;
        ds.move_to(pos.x1() + 70, pos.y1() + 50);
        client.sync().await;
        tassert_eq!(
            popup.server.node_absolute_position(LiveTL),
            pos.move_(50, 30)
        );
        tassert_eq!(popup.core.configure.take(), None);
    }

    let pos = popup.server.node_absolute_position(LiveTL);

    {
        let button = seat.pointer.button.expect()?;
        ds.move_to(pos.x2() - 10, pos.y2() - 10);
        let click = ds.mouse.click(BTN_LEFT);
        client.sync().await;
        let serial = button.next().with_context(|| "resize button")?.serial;
        ext.resize(&seat.seat, serial, RESIZE_EDGE_BOTTOM_RIGHT);
        client.sync().await;

        ds.move_to(pos.x2() + 10, pos.y2());
        client.sync().await;
        tassert_eq!(
            Some(popup.server.node_absolute_position(LiveTL)),
            Rect::new_sized(pos.x1(), pos.y1(), 120, 110),
        );
        tassert_eq!(
            popup.core.configure.take(),
            Rect::new_sized(100, 80, 120, 110)
        );

        drop(click);
        client.sync().await;
        ds.move_to(pos.x2() + 20, pos.y2() + 10);
        client.sync().await;
        tassert_eq!(
            Some(popup.server.node_absolute_position(LiveTL)),
            Rect::new_sized(pos.x1(), pos.y1(), 120, 110),
        );
        tassert_eq!(popup.core.configure.take(), None);
    }

    ext.destroy();
    popup.destroy();
    client.sync().await;
    tassert!(popup.core.done.get());

    Ok(())
}
