use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let client = run.create_client()?;
    let win = client.create_window().await?;
    win.map2().await?;

    let dialog1 = client.get_xdg_dialog(&win);
    dialog1.set_modal();
    dialog1.unset_modal();
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    tassert!(Rc::ptr_eq(&dialog1.server()?.toplevel, &win.tl.server));

    dialog1.destroy();
    client.sync().await;
    tassert!(dialog1.server().is_err());

    let dialog2 = client.get_xdg_dialog(&win);
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_ok());
    tassert!(Rc::ptr_eq(&dialog2.server()?.toplevel, &win.tl.server));

    let _dialog3 = client.get_xdg_dialog(&win);
    client.sync().await;
    tassert!(run.state.clients.get(client.id).is_err());

    Ok(())
}
