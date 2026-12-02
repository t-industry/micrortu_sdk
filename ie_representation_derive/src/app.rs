//! `app!`: the closing macro of a final crate, with the glue every wasm
//! application needs.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{
    bracketed,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
    Ident, LitBool, Path, Token,
};

/// Parsed `app!` options, each at most once.
#[derive(Default)]
struct AppArgs {
    init: Option<Path>,
    blocks: Option<Punctuated<Ident, Token![,]>>,
    panic_handler: Option<LitBool>,
}

impl Parse for AppArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut args = Self::default();
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let duplicate = || syn::Error::new(key.span(), format!("`{key}` is given twice"));
            match key.to_string().as_str() {
                "init" => {
                    if args.init.replace(input.parse()?).is_some() {
                        return Err(duplicate());
                    }
                }
                "blocks" => {
                    let content;
                    bracketed!(content in input);
                    let blocks = Punctuated::parse_terminated(&content)?;
                    if args.blocks.replace(blocks).is_some() {
                        return Err(duplicate());
                    }
                }
                "panic_handler" => {
                    if args.panic_handler.replace(input.parse()?).is_some() {
                        return Err(duplicate());
                    }
                }
                _ => {
                    return Err(syn::Error::new(
                        key.span(),
                        "unknown option; app! takes `init = path`, `blocks = [name, ...]` \
                         and `panic_handler = bool`",
                    ))
                }
            }
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(args)
    }
}

pub fn app(input: TokenStream) -> TokenStream {
    let args = match syn::parse::<AppArgs>(input) {
        Ok(args) => args,
        Err(err) => return err.to_compile_error().into(),
    };

    let panic_handler = if args.panic_handler.as_ref().is_none_or(LitBool::value) {
        quote! {
            /// A panic traps: the message is never formatted, so none of the
            /// formatting code ends up in the package.
            #[cfg(all(target_arch = "wasm32", not(test)))]
            #[panic_handler]
            fn __micrortu_panic(_: &::core::panic::PanicInfo) -> ! {
                ::core::arch::wasm32::unreachable()
            }
        }
    } else {
        quote! {}
    };

    let host_check = args.init.as_ref().map(|init| {
        quote! {
            // used by `init` on wasm32 only: checked, and not unused, elsewhere
            #[cfg(not(target_arch = "wasm32"))]
            const _: fn() = #init;
        }
    });
    let hook = args.init.map(|init| quote! { #init(); });
    let init = quote! {
        #host_check
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            /// Called by the device once, when the application starts,
            /// before the blocks' factories.
            #[unsafe(no_mangle)]
            extern "C" fn init() {
                #hook
            }
        };
    };

    let blocks: TokenStream2 = args
        .blocks
        .map(|blocks| quote! { #blocks })
        .unwrap_or_default();
    let finalize: TokenStream2 = crate::finalize::finalize_as(blocks.into(), "app!").into();

    quote! {
        #panic_handler
        #init
        #finalize
    }
    .into()
}
