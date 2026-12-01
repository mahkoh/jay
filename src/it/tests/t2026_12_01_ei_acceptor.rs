use crate::env::XDG_RUNTIME_DIR;
use crate::it::test_error::TestErrorExt;
use crate::it::test_error::TestResult;
use crate::it::test_utils::test_ei_client::EI_ALL_VERSIONS;
use crate::it::test_utils::test_ei_client::EI_CONTEXT_SENDER;
use crate::it::test_utils::test_ei_client::TestEiClient;
use crate::it::testrun::TestRun;
use std::rc::Rc;
use uapi::OwnedFd;
use uapi::c;

testcase!();

#[derive(Default)]
struct Cleanup {
    unlink: Vec<String>,
    rmdir: Vec<String>,
    locks: Vec<OwnedFd>,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        for path in &self.rmdir {
            let _ = uapi::unlinkat(c::AT_FDCWD, path.as_str(), c::AT_REMOVEDIR);
        }
        for path in &self.unlink {
            let _ = uapi::unlink(path.as_str());
        }
    }
}

fn lock_path(xrd: &str, id: u32) -> String {
    format!("{xrd}/eis-{id}.lock")
}

fn socket_path(xrd: &str, id: u32) -> String {
    format!("{xrd}/eis-{id}")
}

fn lock_free_id(xrd: &str, start: u32) -> TestResult<(u32, OwnedFd)> {
    for id in start..1000 {
        let Ok(fd) = uapi::open(
            lock_path(xrd, id).as_str(),
            c::O_CREAT | c::O_CLOEXEC | c::O_RDWR,
            0o644,
        ) else {
            continue;
        };
        if uapi::flock(fd.raw(), c::LOCK_EX | c::LOCK_NB).is_ok() {
            return Ok((id, fd));
        }
    }
    bail!("There is no free libei socket id")
}

async fn test(run: Rc<TestRun>) -> TestResult {
    let Some(xrd) = *XDG_RUNTIME_DIR else {
        run.state.set_ei_socket_enabled(true);
        tassert!(run.state.ei_acceptor.is_none());
        return Ok(());
    };
    let mut cleanup = Cleanup::default();

    let (locked, fd) = lock_free_id(xrd, 1)?;
    cleanup.unlink.push(lock_path(xrd, locked));
    cleanup.locks.push(fd);

    let (lock_is_dir, fd) = lock_free_id(xrd, locked + 1)?;
    let path = lock_path(xrd, lock_is_dir);
    uapi::unlink(path.as_str()).with_context(|| "Could not unlink the lock file")?;
    drop(fd);
    uapi::mkdir(path.as_str(), 0o755).with_context(|| "Could not create a directory")?;
    cleanup.rmdir.push(path);

    let (socket_is_dir, fd) = lock_free_id(xrd, lock_is_dir + 1)?;
    cleanup.unlink.push(lock_path(xrd, socket_is_dir));
    let path = socket_path(xrd, socket_is_dir);
    let _ = uapi::unlink(path.as_str());
    uapi::mkdir(path.as_str(), 0o755).with_context(|| "Could not create a directory")?;
    cleanup.rmdir.push(path);
    drop(fd);

    run.state.set_ei_socket_enabled(true);
    let Some(acceptor) = run.state.ei_acceptor.get() else {
        bail!("The libei socket was not created");
    };
    let name = acceptor.socket_name().to_string();
    drop(acceptor);
    let Some(id) = name.strip_prefix("eis-") else {
        bail!("Unexpected socket name {}", name);
    };
    let id: u32 = id.parse()?;
    tassert!(id > socket_is_dir);
    let path = socket_path(xrd, id);

    let fd = uapi::socket(c::AF_UNIX, c::SOCK_STREAM | c::SOCK_CLOEXEC, 0)
        .with_context(|| "Could not create a socket")?;
    let mut addr: c::sockaddr_un = uapi::pod_zeroed();
    addr.sun_family = c::AF_UNIX as _;
    let sun_path = uapi::as_bytes_mut(&mut addr.sun_path[..]);
    sun_path[..path.len()].copy_from_slice(path.as_bytes());
    uapi::connect(fd.raw(), &addr).with_context(|| "Could not connect to the libei socket")?;
    let mut client = TestEiClient::from_socket(&run, Rc::new(fd));
    client.handshake(EI_CONTEXT_SENDER, EI_ALL_VERSIONS).await?;
    client.roundtrip().await?;
    let seat = client.expect_seat()?;
    client.none()?;
    tassert_eq!(seat.name, "default");

    run.state.set_ei_socket_enabled(false);
    tassert!(run.state.ei_acceptor.is_none());
    tassert!(uapi::lstat(path.as_str()).is_err());
    tassert!(uapi::lstat(lock_path(xrd, id).as_str()).is_err());

    client.roundtrip().await?;
    client.none()?;

    drop(cleanup);
    Ok(())
}
