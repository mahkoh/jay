use crate::gfx_api::AlphaMode;
use crate::ifs::wl_surface::wp_color_representation_surface_v1::AM_PREMULTIPLIED_ELECTRICAL;
use crate::ifs::wl_surface::wp_color_representation_surface_v1::AM_STRAIGHT;
use crate::ifs::wl_surface::wp_color_representation_surface_v1::COEF_IDENTITY;
use crate::ifs::wl_surface::wp_color_representation_surface_v1::RANGE_FULL;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_color_representation_manager::TestCoefficientsAndRange;
use crate::it::testrun::TestRun;
use std::rc::Rc;

testcase!();

async fn test(run: Rc<TestRun>) -> TestResult {
    let _ds = run.create_default_setup().await?;

    let alive = |client: &TestClient| run.state.clients.get(client.id).is_ok();

    let client = run.create_client()?;
    let manager = client.new_color_representation_manager();
    client.sync().await;
    tassert!(manager.done.get());
    tassert_eq!(
        manager.alpha_modes.borrow().as_slice(),
        &[AM_PREMULTIPLIED_ELECTRICAL][..],
    );
    tassert_eq!(
        manager.coefficients_and_ranges.borrow().as_slice(),
        &[TestCoefficientsAndRange {
            coefficients: COEF_IDENTITY,
            range: RANGE_FULL,
        }][..],
    );

    let surface = client.create_surface().await?;
    let cr = manager.get_surface(&surface);
    cr.set_alpha_mode(AM_PREMULTIPLIED_ELECTRICAL);
    cr.set_coefficients_and_range(COEF_IDENTITY, RANGE_FULL);
    cr.set_chroma_location(1);
    surface.commit();
    client.sync().await;
    tassert!(alive(&client));
    tassert_eq!(
        surface.server.alpha_mode(),
        AlphaMode::PremultipliedElectrical
    );

    cr.destroy();
    surface.commit();
    client.sync().await;
    tassert!(alive(&client));

    let cr = manager.get_surface(&surface);
    client.sync().await;
    tassert!(alive(&client));

    manager.destroy();
    cr.set_alpha_mode(AM_PREMULTIPLIED_ELECTRICAL);
    surface.commit();
    client.sync().await;
    tassert!(alive(&client));

    let client = run.create_client()?;
    let manager = client.new_color_representation_manager();
    let surface = client.create_surface().await?;
    manager.get_surface(&surface);
    client.sync().await;
    tassert!(alive(&client));
    manager.get_surface(&surface);
    client.sync().await;
    tassert!(!alive(&client));

    let client = run.create_client()?;
    let manager = client.new_color_representation_manager();
    let surface = client.create_surface().await?;
    let cr = manager.get_surface(&surface);
    cr.set_alpha_mode(AM_STRAIGHT);
    client.sync().await;
    tassert!(!alive(&client));

    let client = run.create_client()?;
    let manager = client.new_color_representation_manager();
    let surface = client.create_surface().await?;
    let cr = manager.get_surface(&surface);
    cr.set_coefficients_and_range(COEF_IDENTITY, RANGE_FULL + 1);
    client.sync().await;
    tassert!(!alive(&client));

    Ok(())
}
