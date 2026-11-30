use crate::utils::type_view::TypeView;
use crate::utils::type_view::TypeViewExt1;
use crate::utils::type_view::TypeViewExt2;
use crate::utils::type_view::tv_unwrap_rc_ref;
use crate::utils::type_view::tv_wrap_weak;
use std::cell::Cell;
use std::fmt::Debug;
use std::ptr;
use std::rc::Rc;
use std::rc::Weak;

#[derive(Clone, Debug, PartialEq)]
struct Unit;

#[derive(Clone, Debug, PartialEq)]
struct Overaligned(u128, u8);

enum MarkerA {}
enum MarkerB {}

// Exercises every conversion for one concrete (T, V) pair. Instantiating this
// for various T and V is what forces the assert_same_layout! consts in each
// function to be evaluated.
fn smoke<T, V>(t: T)
where
    T: Clone + Debug + PartialEq,
    V: ?Sized,
{
    let wrapped: &TypeView<T, V> = t.tv_wrap_ref::<V>();
    assert_eq!(ptr::from_ref(wrapped).cast::<T>(), ptr::from_ref(&t));
    assert_eq!(wrapped.tv_unwrap_ref(), &t);
    assert_eq!(&**wrapped, &t);

    let rc = Rc::new(t.clone());
    let ptr = Rc::as_ptr(&rc);
    let weak = Rc::downgrade(&rc);

    let view_ref: &Rc<TypeView<T, V>> = rc.tv_wrap_rc_ref::<V>();
    assert_eq!(Rc::as_ptr(view_ref).cast::<T>(), ptr);
    assert_eq!(view_ref.tv_unwrap_ref(), &t);
    assert_eq!(Rc::strong_count(&rc), 1);

    let unwrapped_ref: &Rc<T> = tv_unwrap_rc_ref(view_ref);
    assert_eq!(Rc::as_ptr(unwrapped_ref), ptr);
    assert_eq!(Rc::strong_count(&rc), 1);

    let unwrapped_ref: &Rc<T> = view_ref.tv_unwrap_rc_ref();
    assert_eq!(Rc::as_ptr(unwrapped_ref), ptr);
    assert_eq!(**unwrapped_ref, t);
    assert_eq!(Rc::strong_count(&rc), 1);

    let cloned: Rc<TypeView<T, V>> = rc.tv_wrap_rc_ref_clone::<V>();
    assert_eq!(Rc::as_ptr(&cloned).cast::<T>(), ptr);
    assert_eq!(Rc::strong_count(&rc), 2);
    drop(cloned);
    assert_eq!(Rc::strong_count(&rc), 1);

    let weak_view: Weak<TypeView<T, V>> = tv_wrap_weak::<T, V>(weak);
    assert_eq!(weak_view.strong_count(), 1);
    let upgraded = weak_view.upgrade().unwrap();
    assert_eq!(upgraded.tv_unwrap_ref(), &t);
    assert_eq!(Rc::strong_count(&rc), 2);
    drop(upgraded);

    let view: Rc<TypeView<T, V>> = rc.tv_wrap_rc::<V>();
    assert_eq!(Rc::as_ptr(&view).cast::<T>(), ptr);
    assert_eq!(&**view, &t);

    let back: Rc<T> = view.tv_unwrap_rc();
    assert_eq!(Rc::as_ptr(&back), ptr);
    assert_eq!(*back, t);
    assert_eq!(Rc::strong_count(&back), 1);

    assert_eq!(weak_view.strong_count(), 1);
    drop(back);
    assert_eq!(weak_view.strong_count(), 0);
    assert!(weak_view.upgrade().is_none());
}

#[test]
fn smoke_test() {
    smoke::<u8, MarkerA>(1);
    smoke::<u32, MarkerA>(5);
    smoke::<u32, MarkerB>(5);
    smoke::<u128, MarkerA>(1 << 100);
    smoke::<Unit, MarkerA>(Unit);
    smoke::<Overaligned, MarkerA>(Overaligned(7, 8));
    smoke::<[u8; 33], MarkerA>([9; 33]);
    smoke::<String, MarkerA>("hello".to_string());
    smoke::<Vec<u32>, MarkerA>(vec![1, 2, 3]);
    smoke::<Option<Rc<u32>>, MarkerA>(Some(Rc::new(1)));
}

#[test]
fn smoke_test_unsized_view() {
    smoke::<u32, dyn Debug>(5);
    smoke::<u32, str>(5);
    smoke::<u32, [u8]>(5);
    smoke::<String, dyn Debug>("hello".to_string());
}

#[test]
fn nested_views() {
    let rc = Rc::new(5u32);
    let ptr = Rc::as_ptr(&rc);
    let inner: Rc<TypeView<u32, MarkerA>> = rc.tv_wrap_rc::<MarkerA>();
    let outer: Rc<TypeView<TypeView<u32, MarkerA>, MarkerB>> = inner.tv_wrap_rc::<MarkerB>();
    assert_eq!(Rc::as_ptr(&outer).cast::<u32>(), ptr);
    assert_eq!(***outer, 5);
    let inner = outer.tv_unwrap_rc();
    let rc = inner.tv_unwrap_rc();
    assert_eq!(Rc::as_ptr(&rc), ptr);
    assert_eq!(*rc, 5);
}

#[test]
fn unwrap_rc_ref_shares_allocation() {
    let rc = Rc::new(5u32);
    let ptr = Rc::as_ptr(&rc);
    let view: Rc<TypeView<u32, MarkerA>> = rc.tv_wrap_rc::<MarkerA>();
    assert_eq!(Rc::strong_count(&view), 1);

    // The reference is a view of `view` itself, not a new handle.
    let unwrapped: &Rc<u32> = view.tv_unwrap_rc_ref();
    assert_eq!(Rc::as_ptr(unwrapped), ptr);
    assert_eq!(**unwrapped, 5);
    assert_eq!(Rc::strong_count(unwrapped), 1);

    // Cloning through it shares the refcount with `view`.
    let cloned = unwrapped.clone();
    assert_eq!(Rc::strong_count(&view), 2);
    assert_eq!(Rc::as_ptr(&cloned), ptr);
    drop(view);
    assert_eq!(Rc::strong_count(&cloned), 1);
    assert_eq!(*cloned, 5);
}

#[test]
fn unwrap_rc_ref_nested() {
    let rc = Rc::new(5u32);
    let ptr = Rc::as_ptr(&rc);
    let inner: Rc<TypeView<u32, MarkerA>> = rc.tv_wrap_rc::<MarkerA>();
    let outer: Rc<TypeView<TypeView<u32, MarkerA>, MarkerB>> = inner.tv_wrap_rc::<MarkerB>();
    let inner: &Rc<TypeView<u32, MarkerA>> = outer.tv_unwrap_rc_ref();
    let rc: &Rc<u32> = inner.tv_unwrap_rc_ref();
    assert_eq!(Rc::as_ptr(rc), ptr);
    assert_eq!(**rc, 5);
    assert_eq!(Rc::strong_count(&outer), 1);
}

#[test]
fn wrap_ref() {
    let t = "hello".to_string();
    let view: &TypeView<String, MarkerA> = t.tv_wrap_ref::<MarkerA>();
    assert_eq!(ptr::from_ref(view).cast::<String>(), ptr::from_ref(&t));
    assert_eq!(view.len(), 5);
    assert_eq!(view.as_str(), "hello");
    assert!(ptr::eq(view.tv_unwrap_ref(), &t));
}

#[test]
fn wrap_ref_nested() {
    let t = 5u32;
    let inner: &TypeView<u32, MarkerA> = t.tv_wrap_ref::<MarkerA>();
    let outer: &TypeView<TypeView<u32, MarkerA>, MarkerB> = inner.tv_wrap_ref::<MarkerB>();
    assert_eq!(ptr::from_ref(outer).cast::<u32>(), ptr::from_ref(&t));
    assert_eq!(***outer, 5);
    assert!(ptr::eq(outer.tv_unwrap_ref(), inner));
    assert!(ptr::eq(outer.tv_unwrap_ref().tv_unwrap_ref(), &t));
}

#[test]
fn wrap_ref_shares_value() {
    let t = Cell::new(5u32);
    let view: &TypeView<Cell<u32>, MarkerA> = t.tv_wrap_ref::<MarkerA>();
    view.set(6);
    assert_eq!(t.get(), 6);
    t.set(7);
    assert_eq!(view.get(), 7);
}

#[test]
fn wrap_ref_rc_contents() {
    let rc = Rc::new(5u32);
    let view: &TypeView<u32, MarkerA> = (*rc).tv_wrap_ref::<MarkerA>();
    assert_eq!(ptr::from_ref(view).cast::<u32>(), Rc::as_ptr(&rc));
    assert_eq!(**view, 5);
    assert_eq!(Rc::strong_count(&rc), 1);

    let via_rc: &Rc<TypeView<u32, MarkerA>> = rc.tv_wrap_rc_ref::<MarkerA>();
    assert!(ptr::eq(view, &**via_rc));
}

#[test]
fn deref() {
    let view = Rc::new("hello".to_string()).tv_wrap_rc::<MarkerA>();
    assert_eq!(view.len(), 5);
    assert_eq!(view.as_str(), "hello");
}

#[test]
fn deref_mut() {
    let mut view = Rc::new(5u32).tv_wrap_rc::<MarkerA>();
    **Rc::get_mut(&mut view).unwrap() = 6;
    assert_eq!(*view.tv_unwrap_ref(), 6);
    assert_eq!(*view.tv_unwrap_rc(), 6);
}

#[test]
fn drop_runs_once() {
    struct Counter(Rc<Cell<usize>>);
    impl Drop for Counter {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let n = Rc::new(Cell::new(0));
    let view = Rc::new(Counter(n.clone())).tv_wrap_rc::<MarkerA>();
    assert_eq!(n.get(), 0);
    let view = view.tv_unwrap_rc().tv_wrap_rc::<MarkerB>();
    assert_eq!(n.get(), 0);
    drop(view);
    assert_eq!(n.get(), 1);
}
