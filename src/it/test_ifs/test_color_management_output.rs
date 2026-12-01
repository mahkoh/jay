use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_image_description::TestImageDescription;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::WpColorManagementOutputV1Id;
use crate::wire::wp_color_management_output_v1::*;
use std::rc::Rc;

pub struct TestColorManagementOutput {
    pub id: WpColorManagementOutputV1Id,
    pub client: Rc<Client>,
    pub image_description_changed: TEEH<()>,
}

impl TestColorManagementOutput {
    pub fn new(client: &Rc<Client>, id: WpColorManagementOutputV1Id) -> Rc<Self> {
        let slf = Rc::new(Self {
            id,
            client: client.clone(),
            image_description_changed: Default::default(),
        });
        client.set_synthetic_event_handler(id, &slf);
        slf
    }

    pub fn destroy(&self) {
        self.client
            .send_wp_color_management_output_v1_destroy(self.id);
    }

    pub fn get_image_description(&self) -> Rc<TestImageDescription> {
        let id = self
            .client
            .send_wp_color_management_output_v1_get_image_description(self.id);
        TestImageDescription::new(&self.client, id)
    }
}

synthetic_event_handler!(TestColorManagementOutput);

impl WpColorManagementOutputV1EventHandler for TestColorManagementOutput {
    type Error = TestErrorError;

    fn image_description_changed(
        &self,
        _ev: ImageDescriptionChanged,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.image_description_changed.push(());
        Ok(())
    }
}
