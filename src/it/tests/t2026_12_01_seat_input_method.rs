use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::NodeBase;
use std::rc::Rc;

testcase!();

const KEY_A: u32 = 30;
const KEY_LEFTSHIFT: u32 = 42;

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let seat = &ds.seat;
    seat.set_focus_follows_mouse(false);

    let consumer = run.create_client()?;
    let cseat = consumer.get_default_seat().await?;
    let text = consumer.get_text_input(&cseat.seat);
    let win = consumer.create_window().await?;
    win.map2().await?;
    let other = consumer.create_window().await?;
    other.map2().await?;
    seat.focus_toplevel(win.tl.server.clone());
    consumer.sync().await;

    let supplier = run.create_client()?;
    let sseat = supplier.get_default_seat().await?;
    let im = supplier.get_input_method(&sseat.seat);
    let surface = supplier.create_surface_ext().await?;
    surface.map(50, 50).await?;
    let _popup = im.get_popup(&surface);
    supplier.sync().await;
    let activate = im.activate.expect()?;

    text.enable();
    text.set_cursor_rectangle(10, 10, 10, 10);
    text.commit();
    consumer.sync().await;
    supplier.sync().await;
    tassert!(matches!(activate.next(), Ok(true)));

    let grab = im.grab();
    supplier.sync().await;
    let repeat = grab.repeat_info.expect()?;
    let keys = grab.key.expect()?;
    let mods = grab.modifiers.expect()?;
    let client_keys = cseat.kb.key.expect()?;

    seat.set_rate(33, 333);
    supplier.sync().await;
    let ev = repeat.next().with_context(|| "repeat info")?;
    tassert_eq!((ev.rate, ev.delay), (33, 333));
    seat.set_rate(25, 250);

    let shift = ds.kb.press(KEY_LEFTSHIFT);
    ds.kb.press(KEY_A);
    drop(shift);
    supplier.sync().await;
    consumer.sync().await;
    tassert!(keys.next().is_ok());
    tassert!(mods.next().is_ok());
    tassert!(client_keys.next().is_err());

    run.state.set_backend_idle(true);
    supplier.sync().await;
    run.state.set_backend_idle(false);
    supplier.sync().await;

    seat.focus_toplevel(other.tl.server.clone());
    consumer.sync().await;
    supplier.sync().await;
    tassert!(matches!(activate.next(), Ok(false)));
    tassert_eq!(
        seat.get_keyboard_node().node_id(),
        other.surface.server.node_id()
    );

    Ok(())
}
