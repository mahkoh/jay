use crate::backend::HardwareCursorUpdate;
use crate::gfx_api::FdSync;
use crate::gfx_api::GfxFramebuffer;
use crate::ifs::wl_output::TF_90;
use crate::ifs::wl_output::TF_180;
use crate::ifs::wl_output::TF_270;
use crate::ifs::wl_output::TF_FLIPPED;
use crate::ifs::wl_output::TF_FLIPPED_90;
use crate::ifs::wl_output::TF_FLIPPED_180;
use crate::ifs::wl_output::TF_FLIPPED_270;
use crate::ifs::wl_output::TF_NORMAL;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_dfs::dfs_read;
use crate::it::testrun::TestRun;
use crate::object::ObjectDebugfs;
use crate::theme::Color;
use crate::tree::ToplevelNodeBase;
use crate::tree::Transform;
use crate::tree::TreeTimeline::LiveTL;
use crate::utils::static_text::StaticText;
use jay_config::video::Transform as ConfigTransform;
use std::rc::Rc;

testcase!();

const POINTER: (i32, i32) = (100, 50);
const HC_SIZE: (i32, i32) = (64, 64);

struct Case {
    config: ConfigTransform,
    transform: Transform,
    wl: i32,
    text: &'static str,
    hc_position: (i32, i32),
}

const CASES: [Case; 8] = [
    Case {
        config: ConfigTransform::None,
        transform: Transform::None,
        wl: TF_NORMAL,
        text: "none",
        hc_position: (100, 50),
    },
    Case {
        config: ConfigTransform::Rotate90,
        transform: Transform::Rotate90,
        wl: TF_90,
        text: "rotate-90",
        hc_position: (50, 436),
    },
    Case {
        config: ConfigTransform::Rotate180,
        transform: Transform::Rotate180,
        wl: TF_180,
        text: "rotate-180",
        hc_position: (636, 486),
    },
    Case {
        config: ConfigTransform::Rotate270,
        transform: Transform::Rotate270,
        wl: TF_270,
        text: "rotate-270",
        hc_position: (686, 100),
    },
    Case {
        config: ConfigTransform::Flip,
        transform: Transform::Flip,
        wl: TF_FLIPPED,
        text: "flip",
        hc_position: (636, 50),
    },
    Case {
        config: ConfigTransform::FlipRotate90,
        transform: Transform::FlipRotate90,
        wl: TF_FLIPPED_90,
        text: "flip-rotate-90",
        hc_position: (50, 100),
    },
    Case {
        config: ConfigTransform::FlipRotate180,
        transform: Transform::FlipRotate180,
        wl: TF_FLIPPED_180,
        text: "flip-rotate-180",
        hc_position: (100, 486),
    },
    Case {
        config: ConfigTransform::FlipRotate270,
        transform: Transform::FlipRotate270,
        wl: TF_FLIPPED_270,
        text: "flip-rotate-270",
        hc_position: (686, 436),
    },
];

#[derive(Default)]
struct TestHardwareCursorUpdate {
    enabled: Option<bool>,
    position: Option<(i32, i32)>,
}

impl HardwareCursorUpdate for TestHardwareCursorUpdate {
    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = Some(enabled);
    }

    fn get_buffer(&self) -> Rc<dyn GfxFramebuffer> {
        panic!("the hardware cursor was not supposed to be rendered");
    }

    fn set_position(&mut self, x: i32, y: i32) {
        self.position = Some((x, y));
    }

    fn swap_buffer(&mut self, sync: Option<FdSync>) {
        let _ = sync;
    }

    fn size(&self) -> (i32, i32) {
        HC_SIZE
    }
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let seat = client.get_default_seat().await?;
    let enter = seat.pointer.enter.expect()?;
    let manager = client.new_wlr_output_manager();
    let win = client.create_window().await?;
    win.map2().await?;
    run.cfg.set_fullscreen(ds.seat.id(), true)?;
    client.sync().await;
    win.map().await?;
    tassert!(win.tl.server.tl_data().is_fullscreen[LiveTL].get());
    let head = {
        let heads = manager.heads.borrow();
        tassert_eq!(heads.len(), 1);
        heads[0].clone()
    };

    let cursor = client.create_surface().await?;
    let cursor_buffer = client.create_single_pixel_buffer(Color::from_srgb(255, 0, 0));
    cursor.attach(cursor_buffer.id);
    cursor.commit();

    let bt_surface = client.create_surface().await?;
    let bt_buffer = client.create_single_pixel_buffer(Color::from_srgb(0, 255, 0));
    bt_surface.attach(bt_buffer.id);
    bt_surface.commit();
    client.sync().await;
    let bt_dir = bt_surface.server.clone().object_debugfs(&client.client);

    let mut enter_serial = 0;
    for case in &CASES {
        run.cfg.set_output_transform(&ds.output, case.config)?;
        client.sync().await;
        win.map().await?;
        tassert_eq!(ds.output.node_state[LiveTL].transform.get(), case.transform);
        tassert_eq!(
            (case.transform, head.transform.get()),
            (case.transform, Some(case.wl))
        );
        tassert_eq!(case.transform.to_wl(), case.wl);
        tassert_eq!(case.transform.text(), case.text);
        let config: ConfigTransform = case.transform.into();
        tassert_eq!(config, case.config);

        ds.move_to(POINTER.0, POINTER.1);
        client.sync().await;
        while let Ok(ev) = enter.next() {
            enter_serial = ev.serial;
        }
        seat.pointer.set_cursor(enter_serial, Some(&cursor), 0, 0);
        client.sync().await;
        tassert_eq!(
            (case.transform, ds.seat.pointer_cursor().position_int()),
            (case.transform, POINTER),
        );
        let mut hc = TestHardwareCursorUpdate::default();
        ds.output.hardware_cursor_needs_render.set(false);
        run.state.present_hardware_cursor(&ds.output, &mut hc);
        tassert_eq!(
            (case.transform, hc.enabled, hc.position),
            (case.transform, Some(true), Some(case.hc_position)),
        );

        bt_surface.set_buffer_transform(case.wl);
        bt_surface.commit();
        client.sync().await;
        tassert_eq!(
            dfs_read(&bt_dir, &["buffer_transform"])?,
            format!("{}\n", case.text),
        );
    }

    let other = run.create_client()?;
    let surface = other.create_surface().await?;
    surface.set_buffer_transform(TF_FLIPPED_270 + 1);
    expect_disconnected(&run, &other).await?;

    Ok(())
}

async fn expect_disconnected(run: &TestRun, client: &TestClient) -> TestResult {
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());
    Ok(())
}
