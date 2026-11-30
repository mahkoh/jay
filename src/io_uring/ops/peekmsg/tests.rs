use crate::async_engine::AsyncEngine;
use crate::io_uring::IoUring;
use crate::wheel::Wheel;
use std::rc::Rc;
use uapi::c;

#[test]
fn test() {
    let eng = AsyncEngine::new();
    let ring = IoUring::new(&eng, 32).unwrap();
    let ring2 = ring.clone();
    let wheel = Wheel::new(&eng, &ring).unwrap();
    let (a, b) = uapi::socketpair(c::AF_UNIX, c::SOCK_DGRAM | c::SOCK_CLOEXEC, 0).unwrap();
    let a = Rc::new(a);
    let _fut1 = eng.spawn("", async move {
        let mut buf = [0u8; 200];
        assert_eq!(ring.peekmsg(&a).await.unwrap(), 100);
        assert_eq!(ring.peekmsg(&a).await.unwrap(), 100);
        assert_eq!(uapi::read(a.raw(), &mut buf[..]).unwrap().len(), 100);
        assert_eq!(ring.peekmsg(&a).await.unwrap(), 7);
        assert_eq!(uapi::read(a.raw(), &mut buf[..]).unwrap().len(), 7);
        ring.stop();
    });
    let _fut2 = eng.spawn("", async move {
        wheel.timeout(1).await.unwrap();
        uapi::write(b.raw(), &[0u8; 100][..]).unwrap();
        uapi::write(b.raw(), &[0u8; 7][..]).unwrap();
    });
    ring2.run().unwrap();
}
