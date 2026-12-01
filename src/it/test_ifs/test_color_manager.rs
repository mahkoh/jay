use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::test_ifs::test_color_management_output::TestColorManagementOutput;
use crate::it::test_ifs::test_color_management_surface::TestColorManagementSurface;
use crate::it::test_ifs::test_color_management_surface_feedback::TestColorManagementSurfaceFeedback;
use crate::it::test_ifs::test_image_description::TestImageDescription;
use crate::it::test_ifs::test_image_description_creator_params::TestImageDescriptionCreatorParams;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::WlOutputId;
use crate::wire::WpColorManagerV1Id;
use crate::wire::WpImageDescriptionReferenceV1Id;
use crate::wire::wp_color_manager_v1::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestColorManager {
    pub client: Rc<Client>,
    pending: RefCell<TestColorManagerCapabilities>,
    done: RefCell<Option<TestColorManagerCapabilities>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TestColorManagerCapabilities {
    pub intents: Vec<u32>,
    pub features: Vec<u32>,
    pub tfs: Vec<u32>,
    pub primaries: Vec<u32>,
}

impl TestColorManager {
    pub fn capabilities(&self) -> TestResult<TestColorManagerCapabilities> {
        match self.done.borrow_mut().take() {
            Some(caps) => Ok(caps),
            None => bail!("Color manager did not send done"),
        }
    }

    pub fn get_output(&self, output: WlOutputId) -> Rc<TestColorManagementOutput> {
        let id = self.client.send_wp_color_manager_v1_get_output(output);
        TestColorManagementOutput::new(&self.client, id)
    }

    pub fn get_surface(&self, surface: &TestSurface) -> Rc<TestColorManagementSurface> {
        let id = self.client.send_wp_color_manager_v1_get_surface(surface.id);
        Rc::new(TestColorManagementSurface {
            id,
            client: self.client.clone(),
        })
    }

    pub fn get_surface_feedback(
        &self,
        surface: &TestSurface,
    ) -> Rc<TestColorManagementSurfaceFeedback> {
        let id = self
            .client
            .send_wp_color_manager_v1_get_surface_feedback(surface.id);
        TestColorManagementSurfaceFeedback::new(&self.client, id)
    }

    pub fn create_parametric_creator(&self) -> Rc<TestImageDescriptionCreatorParams> {
        let id = self
            .client
            .send_wp_color_manager_v1_create_parametric_creator();
        Rc::new(TestImageDescriptionCreatorParams {
            id,
            client: self.client.clone(),
        })
    }

    pub fn get_image_description(
        &self,
        reference: WpImageDescriptionReferenceV1Id,
    ) -> Rc<TestImageDescription> {
        let id = self
            .client
            .send_wp_color_manager_v1_get_image_description(reference);
        TestImageDescription::new(&self.client, id)
    }

    pub fn create_windows_scrgb(&self) -> Rc<TestImageDescription> {
        let id = self.client.send_wp_color_manager_v1_create_windows_scrgb();
        TestImageDescription::new(&self.client, id)
    }

    pub fn create_windows_bt2100(&self) -> Rc<TestImageDescription> {
        let id = self.client.send_wp_color_manager_v1_create_windows_bt2100();
        TestImageDescription::new(&self.client, id)
    }
}

synthetic_event_handler!(TestColorManager);

impl WpColorManagerV1EventHandler for TestColorManager {
    type Error = TestErrorError;

    fn supported_intent(&self, ev: SupportedIntent, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().intents.push(ev.render_intent);
        Ok(())
    }

    fn supported_feature(&self, ev: SupportedFeature, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().features.push(ev.feature);
        Ok(())
    }

    fn supported_tf_named(&self, ev: SupportedTfNamed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.pending.borrow_mut().tfs.push(ev.tf);
        Ok(())
    }

    fn supported_primaries_named(
        &self,
        ev: SupportedPrimariesNamed,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        self.pending.borrow_mut().primaries.push(ev.primaries);
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let caps = self.pending.take();
        *self.done.borrow_mut() = Some(caps);
        Ok(())
    }
}

impl TestClient {
    pub fn get_color_manager(&self) -> Rc<TestColorManager> {
        let id: WpColorManagerV1Id = self
            .client
            .get_synthetic_singleton(Singleton::WpColorManagerV1);
        let cm = Rc::new(TestColorManager {
            client: self.client.clone(),
            pending: Default::default(),
            done: Default::default(),
        });
        self.client.set_synthetic_event_handler(id, &cm);
        cm
    }
}
