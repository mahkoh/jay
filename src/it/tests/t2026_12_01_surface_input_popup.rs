use crate::ifs::wl_surface::WlSurface;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use crate::tree::NodeVisitorBase;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::wire::WlSurfaceId;
use std::rc::Rc;

testcase!();

struct CollectSurfaces(Vec<WlSurfaceId>);

impl NodeVisitorBase for CollectSurfaces {
    fn visit_surface(&mut self, node: &Rc<WlSurface>) {
        self.0.push(node.id);
        node.node_visit_children(self);
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let consumer = run.create_client()?;
    let consumer_seat = consumer.get_default_seat().await?;
    let text = consumer.get_text_input(&consumer_seat.seat);
    let win = consumer.create_window().await?;
    win.map2().await?;
    consumer.sync().await;

    let supplier = run.create_client()?;
    let supplier_seat = supplier.get_default_seat().await?;
    let im = supplier.get_input_method(&supplier_seat.seat);
    let popup_surface = supplier.create_surface_ext().await?;
    popup_surface.map(50, 50).await?;
    let _popup = im.get_popup(&popup_surface);
    supplier.sync().await;

    text.enable();
    text.set_cursor_rectangle(10, 10, 10, 10);
    text.commit();
    consumer.sync().await;
    supplier.sync().await;
    popup_surface.commit();
    supplier.sync().await;
    tassert!(popup_surface.server.node_visible(LiveTL));
    tassert!(win.surface.server.text_input_connections.is_not_empty());

    let mut visitor = CollectSurfaces(vec![]);
    win.surface.server.node_visit_children(&mut visitor);
    tassert_eq!(visitor.0, vec![popup_surface.id]);

    let popup_pos = popup_surface.server.buffer_abs_pos[LiveTL].get();
    let win_pos = win.surface.server.buffer_abs_pos[LiveTL].get();
    tassert_eq!(
        (popup_pos.x1(), popup_pos.y1()),
        (win_pos.x1() + 10, win_pos.y1() + 20)
    );

    win.set_floating(true);
    consumer.sync().await;
    supplier.sync().await;
    tassert!(win.surface.server.text_input_connections.is_not_empty());
    let win_pos2 = win.surface.server.buffer_abs_pos[LiveTL].get();
    tassert_ne!(win_pos2, win_pos);
    let popup_pos = popup_surface.server.buffer_abs_pos[LiveTL].get();
    tassert_eq!(
        (popup_pos.x1(), popup_pos.y1()),
        (win_pos2.x1() + 10, win_pos2.y1() + 20)
    );

    let second = run.create_second_output().await?;
    let Some(ws) = win.tl.server.tl_data().workspace[LiveTL].get() else {
        bail!("window has no workspace");
    };
    run.state.move_ws_to_output(&ws, &second);
    consumer.sync().await;
    supplier.sync().await;
    tassert!(win.surface.server.text_input_connections.is_not_empty());
    tassert!(
        win.surface
            .server
            .node_output()
            .is_some_and(|o| o.id == second.id)
    );
    tassert!(
        popup_surface
            .server
            .node_output()
            .is_some_and(|o| o.id == second.id)
    );
    tassert!(run.state.clients.get(consumer.id).is_ok());
    tassert!(run.state.clients.get(supplier.id).is_ok());
    Ok(())
}
