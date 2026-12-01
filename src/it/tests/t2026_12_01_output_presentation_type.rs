use crate::backend::BackendGammaLut;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::DefaultSetup;
use crate::it::testrun::TestRun;
use crate::tree::ContainerSplit;
use crate::tree::NodeBase;
use crate::tree::TearingMode;
use crate::tree::TearingSurfaceRequirements;
use crate::tree::ToplevelNode;
use crate::tree::ToplevelNodeBase;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::VrrContentTypeRequirements;
use crate::tree::VrrMode;
use crate::tree::VrrSurfaceRequirements;
use crate::tree::toplevel_create_split;
use std::rc::Rc;

testcase!();

const CONTENT_TYPE_PHOTO: u32 = 1;
const CONTENT_TYPE_VIDEO: u32 = 2;
const CONTENT_TYPE_GAME: u32 = 3;
const PRESENTATION_HINT_ASYNC: u32 = 1;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;
    let content_type = client.get_surface_content_type(&win.surface);

    let only = |content_type: VrrContentTypeRequirements| VrrMode::Fullscreen {
        surface: Some(VrrSurfaceRequirements {
            content_type: Some(content_type),
        }),
    };
    let no_photo = only(VrrContentTypeRequirements {
        photo: false,
        ..Default::default()
    });
    let no_video = only(VrrContentTypeRequirements {
        video: false,
        ..Default::default()
    });
    let no_game = only(VrrContentTypeRequirements {
        game: false,
        ..Default::default()
    });
    let any_content = only(Default::default());

    tassert!(!vrr(&ds, VrrMode::VARIANT_1));
    tassert!(!tearing(&ds, TearingMode::VARIANT_1));

    ds.seat.focus_node(win.tl.server.clone());
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    tassert!(win.tl.server.tl_data().is_fullscreen[LiveTL].get());

    tassert!(vrr(&ds, VrrMode::ALWAYS));
    tassert!(!vrr(&ds, VrrMode::NEVER));
    tassert!(vrr(&ds, VrrMode::VARIANT_1));
    tassert!(vrr(&ds, VrrMode::VARIANT_2));

    tassert!(!vrr(&ds, &any_content));

    content_type.set_content_type(CONTENT_TYPE_PHOTO);
    win.surface.commit();
    client.sync().await;
    tassert!(vrr(&ds, &any_content));
    tassert!(!vrr(&ds, &no_photo));
    tassert!(vrr(&ds, &no_video));

    content_type.set_content_type(CONTENT_TYPE_VIDEO);
    win.surface.commit();
    client.sync().await;
    tassert!(!vrr(&ds, &no_video));
    tassert!(vrr(&ds, &no_game));

    content_type.set_content_type(CONTENT_TYPE_GAME);
    win.surface.commit();
    client.sync().await;
    tassert!(!vrr(&ds, &no_game));
    tassert!(vrr(&ds, &no_photo));

    tassert!(tearing(&ds, TearingMode::ALWAYS));
    tassert!(!tearing(&ds, TearingMode::NEVER));
    tassert!(tearing(&ds, TearingMode::VARIANT_1));
    tassert!(tearing(&ds, TearingMode::VARIANT_2));
    tassert!(!tearing(&ds, TearingMode::VARIANT_3));

    let tc = client.send_wp_tearing_control_manager_v1_get_tearing_control(win.surface.id);
    client.send_wp_tearing_control_v1_set_presentation_hint(tc, PRESENTATION_HINT_ASYNC);
    win.surface.commit();
    client.sync().await;
    tassert!(win.surface.server.tearing.get());
    tassert!(ds.connector.state.borrow().tearing);

    let overlay = run.state.create_overlay_workspace("o");
    run.state.show_workspace2(None, &ds.output, &overlay);
    client.sync().await;
    tassert!(vrr(&ds, VrrMode::VARIANT_1));
    tassert!(tearing(&ds, TearingMode::VARIANT_1));
    ds.output.hide_overlay();
    client.sync().await;

    run.cfg.set_fullscreen(ds.seat.id(), false)?;
    client.sync().await;
    tassert!(!win.tl.server.tl_data().is_fullscreen[LiveTL].get());
    tassert!(!vrr(&ds, VrrMode::VARIANT_1));
    tassert!(!tearing(&ds, TearingMode::VARIANT_1));

    let win2 = client.create_window().await?;
    win2.map2().await?;
    toplevel_create_split(&run.state, win2.tl.server.clone(), ContainerSplit::Vertical);
    client.sync().await;
    let container = win2.tl.container_parent()?;
    let root = win.tl.container_parent()?;
    tassert!(container.node_id() != root.node_id());
    container.clone().tl_set_fullscreen(true, None);
    client.sync().await;
    tassert!(container.tl_data().is_fullscreen[LiveTL].get());
    tassert!(vrr(&ds, VrrMode::VARIANT_1));
    tassert!(!vrr(&ds, VrrMode::VARIANT_2));
    tassert!(tearing(&ds, TearingMode::VARIANT_1));
    let requested = TearingMode::Fullscreen {
        surface: Some(TearingSurfaceRequirements::default()),
    };
    tassert!(!tearing(&ds, &requested));
    container.clone().tl_set_fullscreen(false, None);
    client.sync().await;

    ds.output.set_vrr_mode(VrrMode::NEVER);
    ds.output.set_tearing_mode(TearingMode::NEVER);
    ds.connector.fail_transactions.set(true);
    ds.output.set_vrr_mode(VrrMode::ALWAYS);
    ds.output.set_tearing_mode(TearingMode::ALWAYS);
    tassert!(!ds.connector.state.borrow().vrr);
    tassert!(!ds.connector.state.borrow().tearing);
    let lut = Rc::new(BackendGammaLut::new(vec![[0, 0, 0, 0]]));
    tassert!(ds.output.set_gamma_lut(Some(lut.clone())).is_err());
    ds.connector.fail_transactions.set(false);
    tassert!(ds.output.set_gamma_lut(Some(lut)).is_ok());
    tassert!(ds.connector.state.borrow().gamma_lut.is_some());

    Ok(())
}

fn vrr(ds: &DefaultSetup, mode: &VrrMode) -> bool {
    ds.output.set_vrr_mode(VrrMode::NEVER);
    ds.output.set_vrr_mode(mode);
    ds.connector.state.borrow().vrr
}

fn tearing(ds: &DefaultSetup, mode: &TearingMode) -> bool {
    ds.output.set_tearing_mode(TearingMode::NEVER);
    ds.output.set_tearing_mode(mode);
    ds.connector.state.borrow().tearing
}
