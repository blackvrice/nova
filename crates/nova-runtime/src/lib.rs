//! Host-side runtime services for the two x64 targets. The compiler checks
//! Nova payloads independently of the Rust bounds on this platform layer.
#![forbid(unsafe_code)]

pub mod atomic;

use std::io;
use std::sync::{Mutex, TryLockError};
use std::thread::{self, JoinHandle};

/// Owns the native join right. Dropping without joining detaches the worker.
///
/// ```compile_fail
/// let worker = nova_runtime::Worker::spawn(|| {}).unwrap();
/// worker.join().unwrap();
/// worker.join().unwrap();
/// ```
///
/// ```compile_fail
/// let owner = vec![1, 2];
/// let view = &owner[..];
/// nova_runtime::Worker::spawn(move || { std::hint::black_box(view); }).unwrap();
/// ```
///
/// ```compile_fail
/// let item = Box::new(42);
/// nova_runtime::Worker::spawn(move || drop(item)).unwrap();
/// drop(item);
/// ```
///
/// ```compile_fail
/// let address = std::ptr::null_mut::<u8>();
/// nova_runtime::Worker::spawn(move || { std::hint::black_box(address); }).unwrap();
/// ```
#[must_use = "dropping a worker detaches it"]
pub struct Worker(JoinHandle<()>);

impl Worker {
    pub fn spawn(entry: impl FnOnce() + Send + 'static) -> io::Result<Self> {
        thread::Builder::new().spawn(entry).map(Self)
    }

    /// Nova executables use panic=abort. A foreign host with unwinding enabled
    /// can also observe a panicked Rust worker through this separate channel.
    pub fn join(self) -> thread::Result<()> {
        self.0.join()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Poisoned;

/// The guard never leaves this module. Returning early from the operation
/// releases the lock before its result is delivered to the caller.
///
/// ```compile_fail
/// let state = nova_runtime::Locked::new(1);
/// let escaped = state.with_lock(|value| value).unwrap();
/// *escaped = 2;
/// ```
pub struct Locked<T>(Mutex<T>);

impl<T> Locked<T> {
    pub fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    pub fn with_lock<R>(&self, operation: impl FnOnce(&mut T) -> R) -> Result<R, Poisoned> {
        let mut guard = self.0.lock().map_err(|_| Poisoned)?;
        Ok(operation(&mut guard))
    }

    /// None indicates contention. A poisoned lock is reported separately.
    pub fn try_with_lock<R>(
        &self,
        operation: impl FnOnce(&mut T) -> R,
    ) -> Result<Option<R>, Poisoned> {
        match self.0.try_lock() {
            Ok(mut guard) => Ok(Some(operation(&mut guard))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Poisoned(_)) => Err(Poisoned),
        }
    }
}

#[cfg(test)]
mod tests;
