use crate::client::Client;
use crate::it::test_client::TestClientExt;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::testrun::TestRun;
use std::rc::Rc;
use uapi::OwnedFd;
use uapi::c;

testcase!();

const SANDBOX_ENGINE: &str = "org.example.sandbox";
const APP_ID: &str = "org.example.app";
const INSTANCE_ID: &str = "instance-1";

async fn test(run: Rc<TestRun>) -> TestResult {
    let client = run.create_client()?;

    let addr = socket_address();
    let listen_fd = new_socket()?;
    uapi::bind(listen_fd.raw(), &addr).with_context(|| "Could not bind the socket")?;
    uapi::listen(listen_fd.raw(), 4096).with_context(|| "Could not listen on the socket")?;
    let (close_fd, _close_fd_peer) =
        uapi::pipe2(c::O_CLOEXEC).with_context(|| "Could not create a pipe")?;

    let ctx = client.create_security_context_listener(&Rc::new(listen_fd), &Rc::new(close_fd));
    ctx.set_sandbox_engine(SANDBOX_ENGINE);
    ctx.set_app_id(APP_ID);
    ctx.set_instance_id(INSTANCE_ID);
    ctx.commit();
    ctx.destroy();
    client.sync().await;

    tassert!(find_sandboxed_client(&run).is_none());

    Ok(())
}

fn socket_address() -> c::sockaddr_un {
    let mut addr: c::sockaddr_un = uapi::pod_zeroed();
    addr.sun_family = c::AF_UNIX as _;
    let name = format!("jay-it-security-context-{}", uapi::getpid());
    let sun_path = uapi::as_bytes_mut(&mut addr.sun_path[..]);
    sun_path[1..][..name.len()].copy_from_slice(name.as_bytes());
    addr
}

fn new_socket() -> TestResult<OwnedFd> {
    uapi::socket(c::AF_UNIX, c::SOCK_STREAM | c::SOCK_CLOEXEC, 0)
        .with_context(|| "Could not create a socket")
}

fn find_sandboxed_client(run: &TestRun) -> Option<Rc<Client>> {
    run.state
        .clients
        .clients
        .borrow()
        .values()
        .find(|c| c.data.acceptor.sandboxed)
        .map(|c| c.data.clone())
}
