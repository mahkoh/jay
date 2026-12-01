use crate::client::Client;
use crate::it::test_error::TestErrorError;
use crate::wire::WlOutputId;
use crate::wire::WlSurfaceId;
use crate::wire::ZwlrLayerSurfaceV1Id;
use crate::wire::zwlr_layer_surface_v1::*;
use std::cell::Cell;
use std::rc::Rc;

pub const ANCHOR_TOP: u32 = 1;
pub const ANCHOR_LEFT: u32 = 4;
pub const ANCHOR_RIGHT: u32 = 8;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TestLayerSurfaceConfigure {
    pub serial: u32,
    pub width: u32,
    pub height: u32,
}

pub struct TestLayerSurface {
    pub id: ZwlrLayerSurfaceV1Id,
    pub client: Rc<Client>,
    pub configure: Cell<Option<TestLayerSurfaceConfigure>>,
    pub closed: Cell<bool>,
}

pub trait TestLayerShellExt {
    fn create_layer_surface(
        self: &Rc<Self>,
        surface: WlSurfaceId,
        layer: u32,
        namespace: &str,
    ) -> Rc<TestLayerSurface>;
}

impl TestLayerShellExt for Client {
    fn create_layer_surface(
        self: &Rc<Self>,
        surface: WlSurfaceId,
        layer: u32,
        namespace: &str,
    ) -> Rc<TestLayerSurface> {
        let id = self.send_zwlr_layer_shell_v1_get_layer_surface(
            surface,
            WlOutputId::NONE,
            layer,
            namespace,
        );
        let ls = Rc::new(TestLayerSurface {
            id,
            client: self.clone(),
            configure: Default::default(),
            closed: Default::default(),
        });
        self.set_synthetic_event_handler(id, &ls);
        ls
    }
}

impl TestLayerSurface {
    pub fn set_size(&self, width: u32, height: u32) {
        self.client
            .send_zwlr_layer_surface_v1_set_size(self.id, width, height);
    }

    pub fn set_anchor(&self, anchor: u32) {
        self.client
            .send_zwlr_layer_surface_v1_set_anchor(self.id, anchor);
    }

    pub fn set_exclusive_zone(&self, zone: i32) {
        self.client
            .send_zwlr_layer_surface_v1_set_exclusive_zone(self.id, zone);
    }

    pub fn set_keyboard_interactivity(&self, keyboard_interactivity: u32) {
        self.client
            .send_zwlr_layer_surface_v1_set_keyboard_interactivity(self.id, keyboard_interactivity);
    }

    pub fn ack_configure(&self, serial: u32) {
        self.client
            .send_zwlr_layer_surface_v1_ack_configure(self.id, serial);
    }
}

synthetic_event_handler!(TestLayerSurface);

impl ZwlrLayerSurfaceV1EventHandler for TestLayerSurface {
    type Error = TestErrorError;

    fn configure(&self, ev: Configure, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.configure.set(Some(TestLayerSurfaceConfigure {
            serial: ev.serial,
            width: ev.width,
            height: ev.height,
        }));
        Ok(())
    }

    fn closed(&self, _ev: Closed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.closed.set(true);
        Ok(())
    }
}
