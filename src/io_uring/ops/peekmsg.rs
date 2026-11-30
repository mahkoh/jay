use crate::io_uring::IoUring;
use crate::io_uring::IoUringData;
use crate::io_uring::IoUringError;
use crate::io_uring::IoUringTaskId;
use crate::io_uring::Task;
use crate::io_uring::TaskResultExt;
use crate::io_uring::pending_result::PendingResult;
use crate::io_uring::sys::IORING_OP_RECV;
use crate::io_uring::sys::io_uring_cqe;
use crate::io_uring::sys::io_uring_sqe;
use std::rc::Rc;
use uapi::OwnedFd;
use uapi::c;

#[cfg(test)]
mod tests;

impl IoUring {
    #[cfg_attr(not(test), expect(unused))]
    pub async fn peekmsg(&self, fd: &Rc<OwnedFd>) -> Result<usize, IoUringError> {
        self.ring.check_destroyed()?;
        let id = self.ring.id();
        let pr = self.ring.pending_results.acquire();
        {
            let mut pw = self.ring.cached_peekmsg.pop().unwrap_or_default();
            pw.id = id.id;
            pw.fd = fd.raw() as _;
            pw.data = Some(Data {
                pr: pr.clone(),
                _fd: fd.clone(),
            });
            self.ring.schedule(pw);
        }
        Ok(pr.await.map(|v| v as usize)).merge()
    }
}

struct Data {
    pr: PendingResult,
    _fd: Rc<OwnedFd>,
}

#[derive(Default)]
pub struct PeekmsgTask {
    id: IoUringTaskId,
    fd: i32,
    data: Option<Data>,
}

unsafe impl Task for PeekmsgTask {
    fn id(&self) -> IoUringTaskId {
        self.id
    }

    fn complete(mut self: Box<Self>, ring: &IoUringData, cqe: &io_uring_cqe) {
        let res = cqe.res;
        if let Some(data) = self.data.take() {
            data.pr.complete(res);
        }
        ring.cached_peekmsg.push(self);
    }

    fn encode(&self, sqe: &mut io_uring_sqe) {
        sqe.opcode = IORING_OP_RECV;
        sqe.fd = self.fd;
        sqe.u3.msg_flags = (c::MSG_PEEK | c::MSG_TRUNC) as _;
    }
}
