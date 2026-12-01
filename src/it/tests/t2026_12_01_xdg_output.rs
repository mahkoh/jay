use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_output::TestOutputEvent::*;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let client = run.create_client()?;
    let name = "VGA-1".to_string();
    let description = format!("jay TestConnector {}", ds.connector.id);

    let output = client.bind_output(&ds.output, 4);
    client.sync().await;
    tassert_eq!(output.take_events(), vec![WlOutputDone]);

    let manager = client.bind_xdg_output_manager(3);
    let xdg = manager.get_xdg_output(&output);
    client.sync().await;
    tassert_eq!(
        output.take_events(),
        vec![
            XdgLogicalPosition { x: 0, y: 0 },
            XdgLogicalSize {
                width: 800,
                height: 600,
            },
            XdgName { name: name.clone() },
            XdgDescription {
                description: description.clone(),
            },
            WlOutputDone,
        ],
    );

    ds.output.set_position(100, 200);
    client.sync().await;
    tassert_eq!(
        output.take_events(),
        vec![
            WlOutputDone,
            XdgLogicalPosition { x: 100, y: 200 },
            XdgLogicalSize {
                width: 800,
                height: 600,
            },
            WlOutputDone,
        ],
    );

    run.cfg.set_scale(&ds.output, 2.0)?;
    client.sync().await;
    let events = output.take_events();
    tassert!(events.ends_with(&[
        XdgLogicalPosition { x: 100, y: 200 },
        XdgLogicalSize {
            width: 400,
            height: 300,
        },
        WlOutputDone,
    ]));
    tassert!(
        events
            .iter()
            .all(|e| !matches!(e, XdgName { .. } | XdgDescription { .. } | XdgDone))
    );

    manager.destroy();
    client.sync().await;
    ds.output.set_position(0, 0);
    client.sync().await;
    tassert_eq!(
        output.take_events(),
        vec![
            WlOutputDone,
            XdgLogicalPosition { x: 0, y: 0 },
            XdgLogicalSize {
                width: 400,
                height: 300,
            },
            WlOutputDone,
        ],
    );

    xdg.destroy();
    client.sync().await;
    tassert!(client.lookup(output.id)?.xdg_outputs.is_empty());
    ds.output.set_position(100, 200);
    client.sync().await;
    tassert_eq!(output.take_events(), vec![WlOutputDone]);

    let output_v2 = client.bind_output(&ds.output, 4);
    let manager_v2 = client.bind_xdg_output_manager(2);
    client.sync().await;
    output_v2.take_events();
    let _xdg_v2 = manager_v2.get_xdg_output(&output_v2);
    client.sync().await;
    tassert_eq!(
        output_v2.take_events(),
        vec![
            XdgLogicalPosition { x: 100, y: 200 },
            XdgLogicalSize {
                width: 400,
                height: 300,
            },
            XdgName { name: name.clone() },
            XdgDescription {
                description: description.clone(),
            },
            XdgDone,
        ],
    );

    let output_v1 = client.bind_output(&ds.output, 4);
    let manager_v1 = client.bind_xdg_output_manager(1);
    client.sync().await;
    output_v1.take_events();
    let _xdg_v1 = manager_v1.get_xdg_output(&output_v1);
    client.sync().await;
    tassert_eq!(
        output_v1.take_events(),
        vec![
            XdgLogicalPosition { x: 100, y: 200 },
            XdgLogicalSize {
                width: 400,
                height: 300,
            },
            XdgDone,
        ],
    );

    ds.output.set_position(0, 0);
    client.sync().await;
    tassert_eq!(output.take_events(), vec![WlOutputDone]);
    tassert_eq!(
        output_v2.take_events(),
        vec![
            WlOutputDone,
            XdgLogicalPosition { x: 0, y: 0 },
            XdgLogicalSize {
                width: 400,
                height: 300,
            },
            XdgDone,
        ],
    );
    tassert_eq!(
        output_v1.take_events(),
        vec![
            WlOutputDone,
            XdgLogicalPosition { x: 0, y: 0 },
            XdgLogicalSize {
                width: 400,
                height: 300,
            },
            XdgDone,
        ],
    );

    Ok(())
}
