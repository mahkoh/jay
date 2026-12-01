use crate::ifs::wl_seat::WorkspaceSelector;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::testrun::TestRun;
use crate::rect::Rect;
use crate::tree::NodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceNode;
use crate::utils::clonecell::CloneCell;
use crate::wire::WlOutput;
use crate::wire::WlOutputId;
use crate::wire::WlRegionId;
use crate::wire::ZwlrLayerSurfaceV1Id;
use crate::wire::zwlr_layer_surface_v1::*;
use std::cell::Cell;
use std::rc::Rc;

testcase!();

const TOP: u32 = 2;
const ANCHOR_TOP: u32 = 1;
const ANCHOR_LEFT: u32 = 4;
const ANCHOR_RIGHT: u32 = 8;

#[derive(Default)]
struct LayerSurface {
    serial: Cell<Option<u32>>,
    size: Cell<(u32, u32)>,
}

synthetic_event_handler!(LayerSurface);

impl ZwlrLayerSurfaceV1EventHandler for LayerSurface {
    type Error = TestErrorError;

    fn configure(&self, ev: Configure, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.serial.set(Some(ev.serial));
        self.size.set((ev.width, ev.height));
        Ok(())
    }

    fn closed(&self, _ev: Closed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}

struct Selector(CloneCell<Option<Rc<WorkspaceNode>>>);

impl WorkspaceSelector for Rc<Selector> {
    fn set(&self, ws: Rc<WorkspaceNode>) {
        self.0.set(Some(ws));
    }
}

struct TestLayerSurface {
    surface: TestSurfaceExt,
    id: ZwlrLayerSurfaceV1Id,
    events: Rc<LayerSurface>,
}

async fn create_layer_surface(
    client: &TestClient,
    output: WlOutputId,
    anchor: u32,
    width: u32,
    height: u32,
    exclusive_zone: i32,
) -> TestResult<TestLayerSurface> {
    let surface = client.create_surface_ext().await?;
    let id = client.send_zwlr_layer_shell_v1_get_layer_surface(surface.id, output, TOP, "test");
    let events = Rc::new(LayerSurface::default());
    client.set_synthetic_event_handler(id, &events);
    client.send_zwlr_layer_surface_v1_set_size(id, width, height);
    client.send_zwlr_layer_surface_v1_set_anchor(id, anchor);
    client.send_zwlr_layer_surface_v1_set_exclusive_zone(id, exclusive_zone);
    surface.commit();
    client.sync().await;
    let Some(serial) = events.serial.take() else {
        bail!("Layer surface was not configured");
    };
    client.send_zwlr_layer_surface_v1_ack_configure(id, serial);
    let (width, height) = events.size.get();
    surface.map(width as i32, height as i32).await?;
    Ok(TestLayerSurface {
        surface,
        id,
        events,
    })
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;
    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let enter = seat.pointer.enter.expect()?;
    let wl_output: WlOutputId = client.bind_global(output.global.name, WlOutput, 4);

    let window = client.create_window().await?;
    window.map2().await?;

    let corner =
        create_layer_surface(&client, wl_output, ANCHOR_TOP | ANCHOR_LEFT, 100, 100, 0).await?;
    let region = client.create_region().await?;
    corner.surface.set_input_region(&region);
    corner.surface.commit();
    client.sync().await;
    let Some(server_ls) = output.layers[TOP as usize]
        .iter_valid(LiveTL)
        .next()
        .map(|ls| ls.item.clone())
    else {
        bail!("Layer surface was not added to the output");
    };
    tassert_eq!(
        server_ls.output_extents(),
        Rect::new_sized_saturating(0, 0, 100, 100)
    );

    let win_rect = window.tl.server.node_absolute_position(LiveTL);
    let (x, y) = (win_rect.x1() + 10, win_rect.y1() + 10);
    tassert!(server_ls.output_extents().contains(x, y));
    ds.move_to(x, y);
    client.sync().await;
    let ev = enter.last().with_context(|| "pointer enter")?;
    tassert_eq!(ev.surface, window.surface.id);

    ds.seat.set_window_management_enabled(true);
    ds.move_to(x + 10, y + 10);
    client.sync().await;
    ds.seat.set_window_management_enabled(false);

    let output_pos = output.node_state[LiveTL].pos.get();
    let bar = output.node_state[LiveTL]
        .rects
        .bar_rel
        .get()
        .move_(output_pos.x1(), output_pos.y1());
    tassert!(server_ls.output_extents().contains(x, bar.y1() + 2));
    let selector = Rc::new(Selector(Default::default()));
    ds.seat.select_workspace(selector.clone());
    ds.move_to(x, bar.y1() + 2);
    client.sync().await;
    ds.kb.press(1);
    client.sync().await;
    tassert!(selector.0.get().is_none());

    client.send_wl_surface_set_input_region(corner.surface.id, WlRegionId::NONE);
    corner.surface.commit();
    ds.move_to(x, y);
    client.sync().await;
    let ev = enter.last().with_context(|| "pointer enter")?;
    tassert_eq!(ev.surface, corner.surface.id);

    let ws_y1 = output.node_state[LiveTL].rects.workspace.get().y1();
    let anchor = ANCHOR_TOP | ANCHOR_LEFT | ANCHOR_RIGHT;
    let ex1 = create_layer_surface(&client, wl_output, anchor, 0, 30, 30).await?;
    tassert_eq!(
        output.node_state[LiveTL].rects.workspace.get().y1(),
        ws_y1 + 30
    );
    let ex2 = create_layer_surface(&client, wl_output, anchor, 0, 30, 30).await?;
    tassert_eq!(
        output.node_state[LiveTL].rects.workspace.get().y1(),
        ws_y1 + 30
    );
    client.send_zwlr_layer_surface_v1_set_exclusive_zone(ex2.id, 10);
    ex2.surface.commit();
    client.sync().await;
    tassert_eq!(
        output.node_state[LiveTL].rects.workspace.get().y1(),
        ws_y1 + 30
    );
    client.send_zwlr_layer_surface_v1_set_exclusive_zone(ex1.id, 0);
    ex1.surface.commit();
    client.sync().await;
    tassert_eq!(
        output.node_state[LiveTL].rects.workspace.get().y1(),
        ws_y1 + 10
    );

    let corner_rect = Rect::new_sized_saturating(0, 10, 100, 100);
    tassert_eq!(server_ls.output_extents(), corner_rect);

    run.cfg.set_scale(output, 2.0)?;
    client.sync().await;
    tassert_eq!(corner.events.size.get(), (100, 100));
    tassert_eq!(server_ls.output_extents(), corner_rect);
    output.set_position(200, 0);
    client.sync().await;
    tassert_eq!(server_ls.output_extents(), corner_rect);
    tassert_eq!(
        server_ls.node_absolute_position(LiveTL).position(),
        (200, 10)
    );

    Ok(())
}
