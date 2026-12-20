//! JNI entry point for the static Java method `example.Mobile.answer()`.

#[no_mangle]
pub extern "system" fn Java_example_Mobile_answer(_: *mut std::ffi::c_void, _: *mut std::ffi::c_void) -> i32 {
    42
}
