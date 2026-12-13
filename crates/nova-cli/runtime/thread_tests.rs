use super::*;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, ThreadId};
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Ran(ThreadId),
    Dropped(ThreadId),
}

struct Captures {
    events: Sender<Event>,
    permit: Option<Receiver<()>>,
}

impl Drop for Captures {
    fn drop(&mut self) {
        self.events
            .send(Event::Dropped(thread::current().id()))
            .unwrap();
    }
}

unsafe extern "C" fn drop_captures(data: *mut u8) {
    unsafe { data.cast::<Captures>().drop_in_place() };
}

unsafe extern "C" fn run_captures(data: *mut u8) {
    let captures = unsafe { &mut *data.cast::<Captures>() };
    if let Some(permit) = captures.permit.take() {
        if permit.recv_timeout(Duration::from_secs(3)).is_err() {
            return;
        }
    }
    captures
        .events
        .send(Event::Ran(thread::current().id()))
        .unwrap();
}

fn environment(events: Sender<Event>, permit: Option<Receiver<()>>) -> *mut u8 {
    let payload = std::mem::ManuallyDrop::new(Captures { events, permit });
    unsafe {
        nova_shared_new(
            std::ptr::from_ref(&*payload).cast(),
            std::mem::size_of::<Captures>() as u64,
            std::mem::align_of::<Captures>() as u64,
            Some(drop_captures),
            0,
            0,
            0,
        )
    }
}

#[test]
fn join_waits_for_the_callback_and_its_environment_drop() {
    let (events, log) = mpsc::channel();
    let mut error = -1;
    unsafe {
        let handle =
            nova_thread_spawn(run_captures, environment(events, None), &mut error, 0, 0, 0);
        assert!(!handle.is_null(), "spawn failed: {error}");
        assert_eq!(nova_thread_join(handle), 0);
    }
    assert_eq!(error, -1);
    let Event::Ran(worker) = log.try_recv().unwrap() else {
        panic!("worker did not run before releasing the captures");
    };
    assert_ne!(worker, thread::current().id());
    assert_eq!(log.try_recv(), Ok(Event::Dropped(worker)));
    assert_eq!(log.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn failed_spawn_releases_captures_without_running_the_callback() {
    let (events, log) = mpsc::channel();
    let task = WorkerTask {
        entry: run_captures,
        environment: environment(events, None),
    };
    let handle = start_worker(
        task,
        |_| Err(std::io::Error::from_raw_os_error(11)),
        0,
        0,
        0,
    );
    assert_eq!(handle, Err(11));
    assert_eq!(log.try_recv(), Ok(Event::Dropped(thread::current().id())));
    assert_eq!(log.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn dropping_an_unjoined_handle_detaches_the_worker() {
    let (events, log) = mpsc::channel();
    let (release, permit) = mpsc::channel();
    let mut error = 0;
    unsafe {
        let handle = nova_thread_spawn(
            run_captures,
            environment(events, Some(permit)),
            &mut error,
            0,
            0,
            0,
        );
        assert!(!handle.is_null(), "spawn failed: {error}");
        nova_shared_release(handle);
    }
    assert_eq!(log.try_recv(), Err(mpsc::TryRecvError::Empty));
    release.send(()).unwrap();
    let Event::Ran(worker) = log.recv_timeout(Duration::from_secs(3)).unwrap() else {
        panic!("detached worker did not run");
    };
    assert_eq!(
        log.recv_timeout(Duration::from_secs(3)),
        Ok(Event::Dropped(worker))
    );
    assert_eq!(
        log.recv_timeout(Duration::from_secs(3)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}

#[test]
fn joining_the_current_thread_returns_an_error() {
    let (handle, incoming) = mpsc::channel();
    let (result, outgoing) = mpsc::channel();
    let thread = thread::spawn(move || {
        let task = WorkerTask {
            entry: run_captures,
            environment: std::ptr::null_mut(),
        };
        let handle = start_worker(task, |_| Ok(incoming.recv().unwrap()), 0, 0, 0).unwrap();
        result.send(unsafe { nova_thread_join(handle) }).unwrap();
    });
    handle.send(thread).unwrap();
    assert_eq!(outgoing.recv_timeout(Duration::from_secs(3)), Ok(1));
}
