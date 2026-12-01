use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::xwayland::XWaylandEvent;
use std::rc::Rc;

testcase!();

fn take_events(run: &TestRun) -> Vec<XWaylandEvent> {
    let mut events = vec![];
    while let Some(event) = run.state.xwayland.queue.try_pop() {
        events.push(event);
    }
    events
}

async fn alive(client: &TestClient) -> bool {
    client.sync().await;
    client.state.clients.get(client.id).is_ok()
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let shell = run.state.globals.singletons[Singleton::XwaylandShellV1]
        .name
        .raw();

    {
        let client = run.create_client()?;
        let registry = client.new_registry();
        client.sync().await;
        tassert!(registry.globals.is_not_empty());
        tassert!(registry.globals.not_contains(&shell));
        let surface = client.create_surface().await?;
        tassert!(alive(&client).await);
        client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        tassert!(!alive(&client).await);
    }

    {
        let client = run.create_xwayland_client()?;
        let registry = client.new_registry();
        client.sync().await;
        tassert!(registry.globals.contains(&shell));

        take_events(&run);
        let surface = client.create_surface().await?;
        let events = take_events(&run);
        tassert_eq!(events.len(), 1);
        tassert!(matches!(events[0], XWaylandEvent::SurfaceCreated(id) if id == surface.id));

        let xs = client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        client.send_xwayland_surface_v1_set_serial(xs, 1);
        client.sync().await;
        tassert_eq!(surface.server.xwayland_serial(), None);
        tassert!(client.surfaces_by_xwayland_serial.not_contains(&1));
        tassert!(take_events(&run).is_empty());

        surface.commit();
        client.sync().await;
        tassert_eq!(surface.server.xwayland_serial(), Some(1));
        let Some(by_serial) = client.surfaces_by_xwayland_serial.get(&1) else {
            bail!("The surface is not registered under its serial");
        };
        tassert!(Rc::ptr_eq(&by_serial, &surface.server));
        let events = take_events(&run);
        tassert_eq!(events.len(), 1);
        tassert!(matches!(events[0], XWaylandEvent::SurfaceSerialAssigned(id) if id == surface.id));

        let surface2 = client.create_surface().await?;
        let xs2 = client.send_xwayland_shell_v1_get_xwayland_surface(surface2.id);
        client.send_xwayland_surface_v1_set_serial(xs2, 2);
        surface2.commit();
        client.sync().await;
        tassert_eq!(surface2.server.xwayland_serial(), Some(2));
        tassert!(client.surfaces_by_xwayland_serial.contains(&2));

        client.send_xwayland_surface_v1_destroy(xs);
        let xs = client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        client.send_xwayland_surface_v1_destroy(xs);
        client.send_wl_surface_destroy(surface.id);
        tassert!(alive(&client).await);
        tassert!(client.surfaces_by_xwayland_serial.not_contains(&1));
        tassert!(client.surfaces_by_xwayland_serial.contains(&2));
    }

    {
        let client = run.create_xwayland_client()?;
        let surface = client.create_surface().await?;
        let xs = client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        tassert!(alive(&client).await);
        client.send_xwayland_surface_v1_set_serial(xs, 0);
        tassert!(!alive(&client).await);
    }

    {
        let client = run.create_xwayland_client()?;
        let surface = client.create_surface().await?;
        let xs = client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        client.send_xwayland_surface_v1_set_serial(xs, 5);
        surface.commit();
        let surface2 = client.create_surface().await?;
        let xs2 = client.send_xwayland_shell_v1_get_xwayland_surface(surface2.id);
        tassert!(alive(&client).await);
        client.send_xwayland_surface_v1_set_serial(xs2, 5);
        tassert!(!alive(&client).await);
    }

    {
        let client = run.create_xwayland_client()?;
        let surface = client.create_surface().await?;
        let xs = client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        client.send_xwayland_surface_v1_set_serial(xs, 1);
        surface.commit();
        tassert!(alive(&client).await);
        client.send_xwayland_surface_v1_set_serial(xs, 2);
        tassert!(!alive(&client).await);
    }

    {
        let client = run.create_xwayland_client()?;
        let surface = client.create_surface().await?;
        client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        tassert!(alive(&client).await);
        client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        tassert!(!alive(&client).await);
    }

    {
        let client = run.create_xwayland_client()?;
        let surface = client.create_surface().await?;
        client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        tassert!(alive(&client).await);
        client.send_wl_surface_destroy(surface.id);
        tassert!(!alive(&client).await);
    }

    {
        let client = run.create_xwayland_client()?;
        let surface = client.create_surface().await?;
        client.create_xdg_surface(surface.id);
        tassert!(alive(&client).await);
        client.send_xwayland_shell_v1_get_xwayland_surface(surface.id);
        tassert!(!alive(&client).await);
    }

    Ok(())
}
