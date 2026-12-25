//! A C++ object of the client library.

use std::ffi::c_void;
use std::fmt;
use std::ptr::NonNull;

/// The object a method is called on.
pub(crate) type This = *mut c_void;

/// A method Samrr does not call, which only keeps its place in a table.
pub(crate) type Unused = *const c_void;

/// An object whose methods are in a table of type `T`.
pub(crate) struct Interface<T> {
    object: NonNull<*const T>,
}

// Written out so that it asks nothing of the table, whose methods are not worth printing.
impl<T> fmt::Debug for Interface<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Interface")
            .field(&self.object)
            .finish()
    }
}

impl<T> Interface<T> {
    /// Take the object at `object`, or `None` when there is none.
    ///
    /// # Safety
    ///
    /// `object` is null, or an object of the client library whose methods are laid out as `T`
    /// says, and the library stays loaded for as long as the interface is used.
    pub(crate) unsafe fn new(object: *mut c_void) -> Option<Self> {
        NonNull::new(object.cast()).map(|object| Self { object })
    }

    /// The object, to call a method on.
    pub(crate) fn this(&self) -> This {
        self.object.as_ptr().cast()
    }

    /// The methods of the object.
    pub(crate) fn table(&self) -> &T {
        // SAFETY: whoever made the interface vouched for the object, whose first field points
        // at its table, and for the library that holds both.
        unsafe { &**self.object.as_ptr() }
    }
}
