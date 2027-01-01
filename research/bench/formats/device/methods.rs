//! Generates one type for each call in any protobuf contract, for `micropb`. It knows nothing about VAP or transports.
//!
//! `Handle::PATH`, `Handle::In` and `Handle::Out` are all that a transport needs, so its code can be generic.

use micropb_gen::{ServiceGenerator, ServiceView, TypeResolver};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};

pub struct Methods;

impl ServiceGenerator for Methods {
    fn generate(&mut self, service: &ServiceView, types: &dyn TypeResolver) -> TokenStream {
        let methods = service.methods.iter().map(|m| {
            let (name, path) = (format_ident!("{}", m.name), &m.full_path);
            let (input, output) = (types.rust_path(m.input_type), types.rust_path(m.output_type));
            let (up, down) = (m.client_streaming, m.server_streaming);
            quote! {
                pub struct #name;
                impl crate::Method for #name {
                    type In = #input;
                    type Out = #output;
                    const PATH: &'static str = #path;
                    const CLIENT_STREAMING: bool = #up;
                    const SERVER_STREAMING: bool = #down;
                }
            }
        });
        let module = format_ident!("{}_methods", service.name);
        quote! { #[allow(non_snake_case)] pub mod #module { use super::*; #(#methods)* } }
    }
}
