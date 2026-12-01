use crate::client::Client;
use crate::ifs::wl_surface::xdg_surface::xdg_popup::XdgPopup;
use crate::it::test_error::TestErrorError;
use crate::rect::Rect;
use crate::wire::XdgPopupId;
use crate::wire::xdg_popup::*;
use std::cell::Cell;
use std::rc::Rc;

pub struct TestXdgPopupCore {
    pub id: XdgPopupId,
    pub client: Rc<Client>,
    pub configure: Cell<Option<Rect>>,
    pub done: Cell<bool>,
}

pub struct TestXdgPopup {
    pub core: Rc<TestXdgPopupCore>,
    pub server: Rc<XdgPopup>,
}

impl TestXdgPopup {
    pub fn destroy(&self) {
        self.core.client.send_xdg_popup_destroy(self.core.id);
    }
}

synthetic_event_handler!(TestXdgPopupCore);

impl XdgPopupEventHandler for TestXdgPopupCore {
    type Error = TestErrorError;

    fn configure(&self, ev: Configure, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.configure
            .set(Rect::new_sized(ev.x, ev.y, ev.width, ev.height));
        Ok(())
    }

    fn popup_done(&self, _ev: PopupDone, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(true);
        Ok(())
    }

    fn repositioned(&self, _ev: Repositioned, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}
