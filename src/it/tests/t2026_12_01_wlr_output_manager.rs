use crate::backend::ConnectorEvent;
use crate::backend::Mode;
use crate::fixed::Fixed;
use crate::ifs::wl_output::TF_90;
use crate::ifs::wl_output::TF_NORMAL;
use crate::ifs::wlr_output_manager::zwlr_output_head_v1::ADAPTIVE_SYNC_STATE_DISABLED;
use crate::ifs::wlr_output_manager::zwlr_output_head_v1::ADAPTIVE_SYNC_STATE_ENABLED;
use crate::ifs::wlr_output_manager::zwlr_output_head_v1::HEAD_ENABLED;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_wlr_output_configuration::TestWlrOutputConfigurationResult;
use crate::it::test_ifs::test_wlr_output_head::TestWlrOutputPosition;
use crate::it::test_ifs::test_wlr_output_head::TestWlrOutputSize;
use crate::it::testrun::TestRun;
use crate::tree::Transform;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::VrrMode;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let mi = &run.backend.default_monitor_info;
    let initial_mode = ds.connector.state.borrow().mode;
    let custom_mode = Mode {
        width: 1024,
        height: 768,
        refresh_rate_millihz: 75_000,
    };

    let client = run.create_client()?;
    let manager = client.new_wlr_output_manager();
    client.sync().await;

    let Some(serial) = manager.done.take() else {
        bail!("Compositor did not send done");
    };
    let heads = manager.heads.take();
    tassert_eq!(heads.len(), 1);
    let head = &heads[0];
    let connector_name = ds.connector.kernel_id.to_string();
    tassert_eq!(head.name.take(), Some(connector_name.clone()));
    tassert_eq!(
        head.description.take(),
        Some(format!(
            "{} {} {}",
            mi.output_id.manufacturer, mi.output_id.model, mi.output_id.serial_number,
        )),
    );
    tassert_eq!(head.make.take(), Some(mi.output_id.manufacturer.clone()));
    tassert_eq!(head.model.take(), Some(mi.output_id.model.clone()));
    tassert_eq!(
        head.serial_number.take(),
        Some(mi.output_id.serial_number.clone()),
    );
    tassert_eq!(
        head.physical_size.get(),
        Some(TestWlrOutputSize {
            width: mi.width_mm,
            height: mi.height_mm,
        }),
    );
    tassert_eq!(head.enabled.get(), Some(HEAD_ENABLED));
    tassert_eq!(
        head.position.get(),
        Some(TestWlrOutputPosition { x: 0, y: 0 }),
    );
    tassert_eq!(head.transform.get(), Some(TF_NORMAL));
    tassert_eq!(head.scale.get(), Some(Fixed::from_int(1)));
    tassert_eq!(head.adaptive_sync.get(), Some(ADAPTIVE_SYNC_STATE_DISABLED));
    let initial_wlr_mode = {
        let modes = head.modes.borrow();
        tassert_eq!(modes.len(), 1);
        modes[0].clone()
    };
    tassert_eq!(
        initial_wlr_mode.size.get(),
        Some(TestWlrOutputSize {
            width: initial_mode.width,
            height: initial_mode.height,
        }),
    );
    tassert_eq!(
        initial_wlr_mode.refresh.get(),
        Some(initial_mode.refresh_rate_millihz as i32),
    );
    tassert!(initial_wlr_mode.preferred.get());
    tassert_eq!(head.current_mode.get(), Some(initial_wlr_mode.id));

    let config = manager.create_configuration(serial);
    let config_head = config.enable_head(head);
    config_head.set_custom_mode(
        custom_mode.width,
        custom_mode.height,
        custom_mode.refresh_rate_millihz as i32,
    );
    config_head.set_position(100, 200);
    config_head.set_transform(TF_90);
    config_head.set_scale(Fixed::from_int(2));
    config_head.set_adaptive_sync(ADAPTIVE_SYNC_STATE_ENABLED);
    config.test();
    client.sync().await;
    tassert_eq!(
        config.result.get(),
        Some(TestWlrOutputConfigurationResult::Succeeded),
    );
    tassert_eq!(ds.connector.state.borrow().mode, initial_mode);
    tassert_eq!(manager.done.take(), None);

    let config = manager.create_configuration(serial);
    let config_head = config.enable_head(head);
    config_head.set_custom_mode(
        custom_mode.width,
        custom_mode.height,
        custom_mode.refresh_rate_millihz as i32,
    );
    config_head.set_position(100, 200);
    config_head.set_transform(TF_90);
    config_head.set_scale(Fixed::from_int(2));
    config_head.set_adaptive_sync(ADAPTIVE_SYNC_STATE_ENABLED);
    config.apply();
    client.sync().await;
    tassert_eq!(
        config.result.get(),
        Some(TestWlrOutputConfigurationResult::Succeeded),
    );
    tassert_eq!(ds.connector.state.borrow().mode, custom_mode);
    let persistent = &ds.output.global.persistent;
    tassert_eq!(persistent.pos.get(), (100, 200));
    tassert_eq!(
        ds.output.node_state[LiveTL].transform.get(),
        Transform::Rotate90
    );
    tassert_eq!(persistent.scale.get().to_f64(), 2.0);
    tassert_eq!(persistent.vrr_mode.get(), VrrMode::Always);

    let Some(new_serial) = manager.done.take() else {
        bail!("Compositor did not send done after the configuration was applied");
    };
    tassert_ne!(new_serial, serial);
    tassert_eq!(
        head.position.get(),
        Some(TestWlrOutputPosition { x: 100, y: 200 }),
    );
    tassert_eq!(head.transform.get(), Some(TF_90));
    tassert_eq!(head.scale.get(), Some(Fixed::from_int(2)));
    tassert_eq!(head.adaptive_sync.get(), Some(ADAPTIVE_SYNC_STATE_ENABLED));
    let custom_wlr_mode = {
        let modes = head.modes.borrow();
        tassert_eq!(modes.len(), 2);
        modes[1].clone()
    };
    tassert_eq!(
        custom_wlr_mode.size.get(),
        Some(TestWlrOutputSize {
            width: custom_mode.width,
            height: custom_mode.height,
        }),
    );
    tassert_eq!(
        custom_wlr_mode.refresh.get(),
        Some(custom_mode.refresh_rate_millihz as i32),
    );
    tassert!(!custom_wlr_mode.preferred.get());
    tassert_eq!(head.current_mode.get(), Some(custom_wlr_mode.id));

    let config = manager.create_configuration(serial);
    config.enable_head(head).set_mode(&initial_wlr_mode);
    config.apply();
    client.sync().await;
    tassert_eq!(
        config.result.get(),
        Some(TestWlrOutputConfigurationResult::Cancelled),
    );
    tassert_eq!(ds.connector.state.borrow().mode, custom_mode);
    tassert_eq!(manager.done.take(), None);

    let config = manager.create_configuration(new_serial);
    config.enable_head(head).set_mode(&initial_wlr_mode);
    config.apply();
    client.sync().await;
    tassert_eq!(
        config.result.get(),
        Some(TestWlrOutputConfigurationResult::Succeeded),
    );
    tassert_eq!(ds.connector.state.borrow().mode, initial_mode);
    tassert!(manager.done.take().is_some());
    tassert_eq!(head.modes.borrow().len(), 2);
    tassert_eq!(head.current_mode.get(), Some(initial_wlr_mode.id));

    ds.connector.events.send_event(ConnectorEvent::Disconnected);
    client.sync().await;
    tassert!(head.finished.get());
    tassert!(initial_wlr_mode.finished.get());
    tassert!(custom_wlr_mode.finished.get());
    tassert!(manager.done.take().is_some());

    ds.connector
        .events
        .send_event(ConnectorEvent::Connected(mi.clone()));
    client.sync().await;
    let heads = manager.heads.take();
    tassert_eq!(heads.len(), 1);
    tassert_eq!(heads[0].name.take(), Some(connector_name));
    tassert!(manager.done.take().is_some());

    manager.stop();
    client.sync().await;
    tassert!(manager.finished.get());

    Ok(())
}
