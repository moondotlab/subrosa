//! Export one C function for the iOS archive.

#[no_mangle]
pub extern "C" fn portable_answer() -> i32 {
    42
}
