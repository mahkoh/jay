use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_image_description::TestImageDescription;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::WpColorManagementSurfaceFeedbackV1Id;
use crate::wire::wp_color_management_surface_feedback_v1::*;
use std::rc::Rc;

pub struct TestColorManagementSurfaceFeedback {
    pub id: WpColorManagementSurfaceFeedbackV1Id,
    pub client: Rc<Client>,
    pub preferred_changed: TEEH<u64>,
}

impl TestColorManagementSurfaceFeedback {
    pub fn new(client: &Rc<Client>, id: WpColorManagementSurfaceFeedbackV1Id) -> Rc<Self> {
        let slf = Rc::new(Self {
            id,
            client: client.clone(),
            preferred_changed: Default::default(),
        });
        client.set_synthetic_event_handler(id, &slf);
        slf
    }

    pub fn destroy(&self) {
        self.client
            .send_wp_color_management_surface_feedback_v1_destroy(self.id);
    }

    pub fn get_preferred(&self) -> Rc<TestImageDescription> {
        let id = self
            .client
            .send_wp_color_management_surface_feedback_v1_get_preferred(self.id);
        TestImageDescription::new(&self.client, id)
    }

    pub fn get_preferred_parametric(&self) -> Rc<TestImageDescription> {
        let id = self
            .client
            .send_wp_color_management_surface_feedback_v1_get_preferred_parametric(self.id);
        TestImageDescription::new(&self.client, id)
    }
}

synthetic_event_handler!(TestColorManagementSurfaceFeedback);

impl WpColorManagementSurfaceFeedbackV1EventHandler for TestColorManagementSurfaceFeedback {
    type Error = TestErrorError;

    fn preferred_changed(&self, ev: PreferredChanged, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.preferred_changed.push(ev.identity as u64);
        Ok(())
    }

    fn preferred_changed2(
        &self,
        ev: PreferredChanged2,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.preferred_changed.push(ev.identity);
        Ok(())
    }
}
