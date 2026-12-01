use crate::client::Client;
use crate::ifs::wl_surface::xdg_surface::xdg_toplevel::xdg_dialog_v1::XdgDialogV1;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_window::TestWindow;
use crate::wire::XdgDialogV1Id;
use std::any::Any;
use std::rc::Rc;

pub struct TestXdgDialog {
    pub id: XdgDialogV1Id,
    pub client: Rc<Client>,
}

impl TestXdgDialog {
    pub fn destroy(&self) {
        self.client.send_xdg_dialog_v1_destroy(self.id);
    }

    pub fn set_modal(&self) {
        self.client.send_xdg_dialog_v1_set_modal(self.id);
    }

    pub fn unset_modal(&self) {
        self.client.send_xdg_dialog_v1_unset_modal(self.id);
    }

    pub fn server(&self) -> TestResult<Rc<XdgDialogV1>> {
        let obj = self.client.objects.get_obj(self.id.into())?;
        match (obj as Rc<dyn Any>).downcast() {
            Ok(d) => Ok(d),
            Err(_) => bail!("object {} is not an xdg_dialog_v1", self.id),
        }
    }
}

impl TestClient {
    pub fn get_xdg_dialog(&self, window: &TestWindow) -> Rc<TestXdgDialog> {
        let id = self
            .client
            .send_xdg_wm_dialog_v1_get_xdg_dialog(window.tl.core.id);
        Rc::new(TestXdgDialog {
            id,
            client: self.client.clone(),
        })
    }
}
