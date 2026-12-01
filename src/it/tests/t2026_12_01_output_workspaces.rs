use crate::client::Client;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorError;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use crate::tree::OutputNode;
use crate::tree::TreeTimeline::LiveTL;
use crate::tree::WorkspaceDisplayOrder;
use crate::utils::copyhashmap::CopyHashMap;
use crate::wire::jay_workspace;
use crate::wire::jay_workspace::JayWorkspaceEventHandler;
use crate::wire::jay_workspace_watcher;
use crate::wire::jay_workspace_watcher::JayWorkspaceWatcherEventHandler;
use jay_config::video::Connector;
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

testcase!();

struct Watcher {
    client: Rc<Client>,
    workspaces: CopyHashMap<String, Rc<WatchedWorkspace>>,
}

#[derive(Default)]
struct WatchedWorkspace {
    name: RefCell<String>,
    destroyed: Cell<bool>,
}

synthetic_event_handler!(Watcher);

impl JayWorkspaceWatcherEventHandler for Watcher {
    type Error = TestErrorError;

    fn new(&self, ev: jay_workspace_watcher::New, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        let ws = Rc::new(WatchedWorkspace::default());
        self.client.set_synthetic_event_handler(ev.id, &ws);
        self.workspaces.set(format!("pending-{}", ev.linear_id), ws);
        Ok(())
    }
}

synthetic_event_handler!(WatchedWorkspace);

impl JayWorkspaceEventHandler for WatchedWorkspace {
    type Error = TestErrorError;

    fn linear_id(&self, _ev: jay_workspace::LinearId, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn name(&self, ev: jay_workspace::Name<'_>, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        *self.name.borrow_mut() = ev.name.to_string();
        Ok(())
    }

    fn destroyed(&self, _ev: jay_workspace::Destroyed, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        self.destroyed.set(true);
        Ok(())
    }

    fn done(&self, _ev: jay_workspace::Done, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn output(&self, _ev: jay_workspace::Output, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }

    fn visible(&self, _ev: jay_workspace::Visible, _slf: &Rc<Self>) -> Result<(), Self::Error> {
        Ok(())
    }
}

impl Watcher {
    fn get(&self, name: &str) -> Option<Rc<WatchedWorkspace>> {
        self.workspaces
            .lock()
            .values()
            .find(|ws| *ws.name.borrow() == name)
            .cloned()
    }
}

fn names(output: &OutputNode) -> Vec<String> {
    output
        .workspaces
        .iter_valid(LiveTL)
        .map(|ws| ws.name.to_string())
        .collect()
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let ds = run.create_default_setup().await?;
    let output = &ds.output;

    let client = run.create_client()?;
    let watcher = Rc::new(Watcher {
        client: client.client.clone(),
        workspaces: Default::default(),
    });
    let watcher_id = client.send_jay_compositor_watch_workspaces();
    client.set_synthetic_event_handler(watcher_id, &watcher);
    client.sync().await;

    let initial = names(output);
    output.create_normal_workspace("b");
    output.create_normal_workspace("a");
    let mut expected = initial.clone();
    expected.push("b".to_string());
    expected.push("a".to_string());
    tassert_eq!(names(output), expected);
    client.sync().await;
    tassert!(watcher.get("a").is_some());
    tassert!(watcher.get("b").is_some());

    run.state
        .set_workspace_display_order(WorkspaceDisplayOrder::Sorted);
    output.create_normal_workspace("ab");
    output.create_normal_workspace("zz");
    let mut expected = initial.clone();
    expected.extend(["a", "ab", "b", "zz"].map(|s| s.to_string()));
    expected.sort_by(|a, b| numeric_sort::cmp(a, b));
    tassert_eq!(names(output), expected);
    run.state
        .set_workspace_display_order(WorkspaceDisplayOrder::Manual);
    output.create_normal_workspace("aa");
    tassert_eq!(names(output).last().map(|s| &**s), Some("aa"));

    client.sync().await;
    let Some(ws_a) = watcher.get("a") else {
        bail!("Watcher did not receive workspace a");
    };
    run.cfg.show_workspace(ds.seat.id(), "a")?;
    run.cfg.show_workspace(ds.seat.id(), "b")?;
    tassert!(!run.state.workspaces.contains("a"));
    client.sync().await;
    tassert!(ws_a.destroyed.get());

    for name in ["1", "2"] {
        if !run.state.workspaces.contains(name) {
            output.create_normal_workspace(name);
        }
    }
    let own_connector = Connector(output.global.connector.connector.id().raw() as _);
    run.cfg
        .set_workspace_initial_connector("3", Some(Connector(u64::MAX)))?;
    run.cfg
        .set_workspace_initial_connector("4", Some(own_connector))?;
    let ws = output.generate_normal_workspace();
    tassert_eq!(&*ws.name, "4");
    let ws = output.generate_normal_workspace();
    tassert_eq!(&*ws.name, "5");

    let dummy = run.state.dummy_output.get().unwrap();
    tassert!(!dummy.show_workspace(&ws));
    tassert_eq!(ws.node_state[LiveTL].output.get().id, output.id);

    Ok(())
}
