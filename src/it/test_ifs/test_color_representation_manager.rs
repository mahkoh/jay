use crate::client::Client;
use crate::globals::Singleton;
use crate::it::test_client::TestClient;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_ifs::test_color_representation_surface::TestColorRepresentationSurface;
use crate::it::test_ifs::test_surface::TestSurface;
use crate::wire::WpColorRepresentationManagerV1Id;
use crate::wire::wp_color_representation_manager_v1::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TestCoefficientsAndRange {
    pub coefficients: u32,
    pub range: u32,
}

pub struct TestColorRepresentationManager {
    pub id: WpColorRepresentationManagerV1Id,
    pub client: Rc<Client>,
    pub alpha_modes: RefCell<Vec<u32>>,
    pub coefficients_and_ranges: RefCell<Vec<TestCoefficientsAndRange>>,
    pub done: Cell<bool>,
}

impl TestClient {
    pub fn new_color_representation_manager(&self) -> Rc<TestColorRepresentationManager> {
        let id = self.client.bind(Singleton::WpColorRepresentationManagerV1);
        let slf = Rc::new(TestColorRepresentationManager {
            id,
            client: self.client.clone(),
            alpha_modes: Default::default(),
            coefficients_and_ranges: Default::default(),
            done: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestColorRepresentationManager {
    pub fn get_surface(&self, surface: &TestSurface) -> Rc<TestColorRepresentationSurface> {
        let id = self.client.new_synthetic_id();
        self.client.request(GetSurface {
            self_id: self.id,
            id,
            surface: surface.id,
        });
        Rc::new(TestColorRepresentationSurface {
            id,
            client: self.client.clone(),
        })
    }

    pub fn destroy(&self) {
        self.client.request(Destroy { self_id: self.id });
    }
}

synthetic_event_handler!(TestColorRepresentationManager);

impl WpColorRepresentationManagerV1EventHandler for TestColorRepresentationManager {
    type Error = TestErrorError;

    fn supported_alpha_mode(
        &self,
        ev: SupportedAlphaMode,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        if self.done.get() {
            bail!("Compositor sent supported_alpha_mode after done");
        }
        self.alpha_modes.borrow_mut().push(ev.alpha_mode);
        Ok(())
    }

    fn supported_coefficients_and_ranges(
        &self,
        ev: SupportedCoefficientsAndRanges,
        _slf: &Rc<Self>,
    ) -> Result<(), Self::Error> {
        if self.done.get() {
            bail!("Compositor sent supported_coefficients_and_ranges after done");
        }
        self.coefficients_and_ranges
            .borrow_mut()
            .push(TestCoefficientsAndRange {
                coefficients: ev.coefficients,
                range: ev.range,
            });
        Ok(())
    }

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        if self.done.replace(true) {
            bail!("Compositor sent done twice");
        }
        Ok(())
    }
}
