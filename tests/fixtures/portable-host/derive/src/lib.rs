extern crate proc_macro;

#[proc_macro]
pub fn compiler(_: proc_macro::TokenStream) -> proc_macro::TokenStream {
    proc_macro::TokenTree::Literal(proc_macro::Literal::string(std::env::consts::ARCH)).into()
}
