use crate::ifs::wl_surface::xdg_surface::xdg_popup::XdgPopup;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_xdg_surface::TestXdgSurface;
use crate::it::test_utils::test_surface_ext::TestSurfaceExt;
use crate::it::test_utils::test_window::TestWindow;
use std::rc::Rc;

pub struct TestPopup {
    pub surface: TestSurfaceExt,
    pub xdg: Rc<TestXdgSurface>,
    pub server: Rc<XdgPopup>,
}

impl TestClient {
    pub async fn create_popup(&self, parent: &TestWindow) -> TestResult<TestPopup> {
        let surface = self.client.create_surface_ext().await?;
        let xdg = self.client.create_xdg_surface(surface.surface.id);
        let positioner = self.create_xdg_positioner();
        positioner.set_size(20, 20);
        positioner.set_anchor_rect(0, 0, 10, 10);
        let id = self
            .client
            .send_xdg_surface_get_popup(xdg.id, parent.xdg.id, positioner.id);
        positioner.destroy();
        surface.surface.commit();
        self.client.sync().await;
        let server = self.client.lookup(id)?;
        Ok(TestPopup {
            surface,
            xdg,
            server,
        })
    }
}

impl TestPopup {
    pub async fn map(&self) -> TestResult {
        if let Some(serial) = self.xdg.last_serial.take() {
            self.xdg.ack_configure(serial);
        }
        self.surface.map(20, 20).await
    }
}
