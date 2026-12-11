//! Checked memory orders for fixed-width atomic operations.
//! Invalid combinations fail before touching the underlying atomic.
pub use host::Ordering as Order;
use std::sync::atomic as host;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidOrder {
    Load(Order),
    Store(Order),
    CompareExchange { success: Order, failure: Order },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Exchange<T> {
    Exchanged(T),
    Mismatch(T),
}

pub fn check_load(order: Order) -> Result<(), InvalidOrder> {
    match order {
        Order::Relaxed | Order::Acquire | Order::SeqCst => Ok(()),
        _ => Err(InvalidOrder::Load(order)),
    }
}

pub fn check_store(order: Order) -> Result<(), InvalidOrder> {
    match order {
        Order::Relaxed | Order::Release | Order::SeqCst => Ok(()),
        _ => Err(InvalidOrder::Store(order)),
    }
}

/// Failure only reads. It cannot request more synchronization than success.
pub fn check_exchange(success: Order, failure: Order) -> Result<(), InvalidOrder> {
    use Order::*;
    match (success, failure) {
        (Relaxed | Release, Relaxed)
        | (Acquire | AcqRel, Relaxed | Acquire)
        | (SeqCst, Relaxed | Acquire | SeqCst) => Ok(()),
        _ => Err(InvalidOrder::CompareExchange { success, failure }),
    }
}

macro_rules! atomic_integer {
    ($name:ident, $value:ty) => {
        pub struct $name(host::$name);

        impl $name {
            pub const fn new(value: $value) -> Self {
                Self(host::$name::new(value))
            }
            pub fn load(&self, order: Order) -> Result<$value, InvalidOrder> {
                check_load(order)?;
                Ok(self.0.load(order))
            }
            pub fn store(&self, value: $value, order: Order) -> Result<(), InvalidOrder> {
                check_store(order)?;
                self.0.store(value, order);
                Ok(())
            }
            pub fn compare_exchange(
                &self,
                expected: $value,
                desired: $value,
                success: Order,
                failure: Order,
            ) -> Result<Exchange<$value>, InvalidOrder> {
                check_exchange(success, failure)?;
                Ok(
                    match self.0.compare_exchange(expected, desired, success, failure) {
                        Ok(old) => Exchange::Exchanged(old),
                        Err(actual) => Exchange::Mismatch(actual),
                    },
                )
            }
        }
    };
}

atomic_integer!(AtomicI8, i8);
atomic_integer!(AtomicU8, u8);
atomic_integer!(AtomicI16, i16);
atomic_integer!(AtomicU16, u16);
atomic_integer!(AtomicI32, i32);
atomic_integer!(AtomicU32, u32);
atomic_integer!(AtomicI64, i64);
atomic_integer!(AtomicU64, u64);
