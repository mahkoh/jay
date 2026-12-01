use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use linearize::StaticCopyMap;
use std::rc::Rc;

testcase!();

#[derive(Debug, PartialEq)]
struct Present {
    calibration_matrix: bool,
    click_method: bool,
    middle_button_emulation: bool,
    scroll_methods: bool,
    scroll_method: bool,
    scroll_button: bool,
    scroll_button_lock: bool,
    disable_while_typing: bool,
}

async fn test(run: Rc<TestRun>) -> TestResult {
    run.create_default_setup().await?;
    let tp = run
        .backend
        .create_touchpad("touchpad", StaticCopyMap::from_fn(|_| true));
    run.sync().await;
    let id = tp.common.id.raw();
    let client = run.create_client()?;

    let present = |v: u32| Present {
        calibration_matrix: v >= 4,
        click_method: v >= 19,
        middle_button_emulation: v >= 19,
        scroll_methods: v >= 34,
        scroll_method: v >= 34,
        scroll_button: v >= 35,
        scroll_button_lock: v >= 36,
        disable_while_typing: v >= 47,
    };

    for version in [1, 3, 4, 18, 19, 33, 34, 35, 36, 46, 47] {
        let ji = client.get_jay_input_with_version(version);
        client.send_jay_input_get_device(ji.id, id);
        client.sync().await;
        let mut devices = ji.take_devices();
        tassert_eq!(devices.len(), 1);
        let dev = devices.pop().unwrap();
        tassert_eq!(dev.id, id);
        tassert_eq!(
            Present {
                calibration_matrix: dev.calibration_matrix.is_some(),
                click_method: dev.click_method.is_some(),
                middle_button_emulation: dev.middle_button_emulation_enabled.is_some(),
                scroll_methods: dev.scroll_methods.is_some(),
                scroll_method: dev.scroll_method.is_some(),
                scroll_button: dev.scroll_button.is_some(),
                scroll_button_lock: dev.scroll_button_lock.is_some(),
                disable_while_typing: dev.disable_while_typing.is_some(),
            },
            present(version)
        );
        tassert_eq!(ji.take_errors(), Vec::<String>::new());
    }

    Ok(())
}
