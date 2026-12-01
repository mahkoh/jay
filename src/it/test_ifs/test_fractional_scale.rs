use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::WpFractionalScaleV1Id;
use crate::wire::wp_fractional_scale_v1::*;
use std::rc::Rc;

pub struct TestFractionalScale {
    pub id: WpFractionalScaleV1Id,
    pub client: Rc<Client>,
    pub preferred_scale: TEEH<u32>,
}

impl TestFractionalScale {
    pub fn destroy(&self) {
        self.client.send_wp_fractional_scale_v1_destroy(self.id);
    }
}

impl TestClient {
    pub fn get_fractional_scale(&self, surface: &TestSurface) -> Rc<TestFractionalScale> {
        let id = self
            .client
            .send_wp_fractional_scale_manager_v1_get_fractional_scale(surface.id);
        let fs = Rc::new(TestFractionalScale {
            id,
            client: self.client.clone(),
            preferred_scale: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &fs);
        fs
    }
}

synthetic_event_handler!(TestFractionalScale);

impl WpFractionalScaleV1EventHandler for TestFractionalScale {
    type Error = TestErrorError;

    fn preferred_scale(&self, ev: PreferredScale, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.preferred_scale.push(ev.scale);
        Ok(())
    }
}
