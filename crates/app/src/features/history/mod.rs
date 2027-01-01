//! The past conversations picker (#41).

pub mod delete_modal;
pub mod picker;
pub mod read;
pub mod row;
pub mod store;

/// Now in epoch seconds and the local offset from UTC in seconds, for the time labels.
pub fn clock() -> (i64, i32) {
    // SAFETY: `localtime_r` fills the zeroed `tm` it is given and keeps no pointer.
    let (now, offset) = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        (now, tm.tm_gmtoff as i32)
    };
    (now, offset)
}
