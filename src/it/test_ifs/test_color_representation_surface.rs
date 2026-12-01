use crate::client::Client;
use crate::wire::WpColorRepresentationSurfaceV1Id;
use crate::wire::wp_color_representation_surface_v1::*;
use std::rc::Rc;

pub struct TestColorRepresentationSurface {
    pub id: WpColorRepresentationSurfaceV1Id,
    pub client: Rc<Client>,
}

impl TestColorRepresentationSurface {
    pub fn set_alpha_mode(&self, alpha_mode: u32) {
        self.client.request(SetAlphaMode {
            self_id: self.id,
            alpha_mode,
        });
    }

    pub fn set_coefficients_and_range(&self, coefficients: u32, range: u32) {
        self.client.request(SetCoefficientsAndRange {
            self_id: self.id,
            coefficients,
            range,
        });
    }

    pub fn set_chroma_location(&self, chroma_location: u32) {
        self.client.request(SetChromaLocation {
            self_id: self.id,
            chroma_location,
        });
    }

    pub fn destroy(&self) {
        self.client.request(Destroy { self_id: self.id });
    }
}
