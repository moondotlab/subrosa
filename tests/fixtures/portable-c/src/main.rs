unsafe extern "C" {
    fn answer() -> i32;
}

fn main() {
    // The linked C function takes no arguments and returns an int.
    assert_eq!(unsafe { answer() }, 42);
}
