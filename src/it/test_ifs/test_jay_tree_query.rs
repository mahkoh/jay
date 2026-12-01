use crate::client::Client;
use crate::it::test_client::TestClient;
use crate::it::test_error::TestErrorError;
use crate::wire::JayTreeQueryId;
use crate::wire::jay_tree_query::*;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TestJayTreeQuery {
    pub id: JayTreeQueryId,
    pub client: Rc<Client>,
    pub starts: RefCell<Vec<u32>>,
    pub done: Cell<bool>,
    pub not_found: Cell<bool>,
}

impl TestClient {
    pub fn create_tree_query(&self) -> Rc<TestJayTreeQuery> {
        let id = self.client.send_jay_compositor_create_tree_query();
        let slf = Rc::new(TestJayTreeQuery {
            id,
            client: self.client.clone(),
            starts: Default::default(),
            done: Cell::new(false),
            not_found: Cell::new(false),
        });
        self.client.set_synthetic_event_handler(id, &slf);
        slf
    }
}

impl TestJayTreeQuery {
    pub fn set_root_display(&self) {
        self.client.send_jay_tree_query_set_root_display(self.id);
    }

    pub fn set_root_workspace_name(&self, name: &str) {
        self.client
            .send_jay_tree_query_set_root_workspace_name(self.id, name);
    }

    pub fn set_recursive(&self, recursive: bool) {
        self.client
            .send_jay_tree_query_set_recursive(self.id, recursive);
    }

    pub fn execute(&self) {
        self.starts.borrow_mut().clear();
        self.done.set(false);
        self.not_found.set(false);
        self.client.send_jay_tree_query_execute(self.id);
    }

    pub fn count(&self, ty: u32) -> usize {
        self.starts.borrow().iter().filter(|t| **t == ty).count()
    }
}

synthetic_event_handler!(TestJayTreeQuery);

impl JayTreeQueryEventHandler for TestJayTreeQuery {
    type Error = TestErrorError;

    fn done(&self, _ev: Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.done.set(true);
        Ok(())
    }

    fn not_found(&self, _ev: NotFound, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.not_found.set(true);
        Ok(())
    }

    fn start(&self, ev: Start, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.starts.borrow_mut().push(ev.ty);
        Ok(())
    }

    fn end(&self, _ev: End, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn position(&self, _ev: Position, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn workspace_name(&self, _ev: WorkspaceName<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn output_name(&self, _ev: OutputName<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn toplevel_id(&self, _ev: ToplevelId<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn client_id(&self, _ev: ClientId, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn title(&self, _ev: Title<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn app_id(&self, _ev: AppId<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn floating(&self, _ev: Floating, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn visible(&self, _ev: Visible, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn urgent(&self, _ev: Urgent, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn focused(&self, _ev: Focused, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn fullscreen(&self, _ev: Fullscreen, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn tag(&self, _ev: Tag<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn x_class(&self, _ev: XClass<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn x_instance(&self, _ev: XInstance<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn x_role(&self, _ev: XRole<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn workspace(&self, _ev: Workspace<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn placeholder_for(&self, _ev: PlaceholderFor<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn content_type(&self, _ev: ContentType<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn workspace_type(&self, _ev: WorkspaceType<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}
