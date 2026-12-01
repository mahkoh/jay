use crate::client::Client;
use crate::it::test_ifs::test_image_description::TestImageDescription;
use crate::wire::WpImageDescriptionCreatorParamsV1Id;
use std::rc::Rc;

pub struct TestImageDescriptionCreatorParams {
    pub id: WpImageDescriptionCreatorParamsV1Id,
    pub client: Rc<Client>,
}

impl TestImageDescriptionCreatorParams {
    pub fn set_tf_named(&self, tf: u32) {
        self.client
            .send_wp_image_description_creator_params_v1_set_tf_named(self.id, tf);
    }

    pub fn set_primaries_named(&self, primaries: u32) {
        self.client
            .send_wp_image_description_creator_params_v1_set_primaries_named(self.id, primaries);
    }

    pub fn set_luminances(&self, min_lum: u32, max_lum: u32, reference_lum: u32) {
        self.client
            .send_wp_image_description_creator_params_v1_set_luminances(
                self.id,
                min_lum,
                max_lum,
                reference_lum,
            );
    }

    pub fn create(&self) -> Rc<TestImageDescription> {
        let id = self
            .client
            .send_wp_image_description_creator_params_v1_create(self.id);
        TestImageDescription::new(&self.client, id)
    }
}
