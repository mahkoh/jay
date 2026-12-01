use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_ext_image_copy_capture_frame::TestExtImageCopyCaptureFrame;
use crate::it::test_ifs::test_image_description::TestImageDescription;
use crate::it::test_utils::test_expected_event::TEEH;
use crate::wire::ExtImageCaptureSourceV1Id;
use crate::wire::WpImageDescriptionReferenceV1Id;
use crate::wire::XxImageCaptureSourceColorsV1Id;
use crate::wire::xx_image_capture_source_colors_v1::*;
use std::rc::Rc;

pub struct TestImageCaptureSourceColors {
    pub id: XxImageCaptureSourceColorsV1Id,
    pub client: Rc<Client>,
    pub preferred_changed: TEEH<u64>,
}

impl TestImageCaptureSourceColors {
    pub fn get_preferred(&self) -> WpImageDescriptionReferenceV1Id {
        self.client
            .send_xx_image_capture_source_colors_v1_get_preferred(self.id)
    }
}

synthetic_event_handler!(TestImageCaptureSourceColors);

impl XxImageCaptureSourceColorsV1EventHandler for TestImageCaptureSourceColors {
    type Error = TestErrorError;

    fn preferred_changed(&self, ev: PreferredChanged, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.preferred_changed.push(ev.identity);
        Ok(())
    }
}

impl TestClient {
    pub fn get_capture_source_colors(
        &self,
        source: ExtImageCaptureSourceV1Id,
    ) -> Rc<TestImageCaptureSourceColors> {
        let id = self
            .client
            .send_xx_image_capture_color_manager_v1_get_capture_source_colors(source);
        let obj = Rc::new(TestImageCaptureSourceColors {
            id,
            client: self.client.clone(),
            preferred_changed: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &obj);
        obj
    }

    pub fn set_frame_image_description(
        &self,
        frame: &TestExtImageCopyCaptureFrame,
        desc: &TestImageDescription,
    ) {
        self.client
            .send_xx_image_capture_color_manager_v1_set_frame_image_description(frame.id, desc.id);
    }
}
