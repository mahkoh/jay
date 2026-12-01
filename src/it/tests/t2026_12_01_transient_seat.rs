use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestError;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> Result<(), TestError> {
    let client = run.create_client()?;
    let registry = client.new_registry();
    client.sync().await;

    let num_seats = registry.seats.len();
    let num_globals = registry.globals.len();

    let seat1 = client.create_transient_seat();
    let seat2 = client.create_transient_seat();
    client.sync().await;

    tassert!(seat1.denied.get());
    tassert!(seat2.denied.get());
    tassert_eq!(seat1.ready.get(), None);
    tassert_eq!(seat2.ready.get(), None);
    tassert_eq!(registry.seats.len(), num_seats);
    tassert_eq!(registry.globals.len(), num_globals);

    seat1.destroy();
    seat2.destroy();
    client.sync().await;

    let seat3 = client.create_transient_seat();
    client.destroy_transient_seat_manager();
    client.sync().await;

    tassert!(seat3.denied.get());
    tassert_eq!(seat3.ready.get(), None);

    seat3.destroy();
    client.sync().await;

    tassert_eq!(registry.seats.len(), num_seats);
    tassert_eq!(registry.globals.len(), num_globals);

    Ok(())
}
