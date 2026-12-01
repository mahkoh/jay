use crate::client::Client;
use crate::it::test_ifs::test_image_description::TestImageDescription;
use crate::wire::WpColorManagementSurfaceV1Id;
use std::rc::Rc;

pub struct TestColorManagementSurface {
    pub id: WpColorManagementSurfaceV1Id,
    pub client: Rc<Client>,
}

impl TestColorManagementSurface {
    pub fn destroy(&self) {
        self.client
            .send_wp_color_management_surface_v1_destroy(self.id);
    }

    pub fn set_image_description(&self, desc: &TestImageDescription, render_intent: u32) {
        self.client
            .send_wp_color_management_surface_v1_set_image_description(
                self.id,
                desc.id,
                render_intent,
            );
    }

    pub fn unset_image_description(&self) {
        self.client
            .send_wp_color_management_surface_v1_unset_image_description(self.id);
    }
}
