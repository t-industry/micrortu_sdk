use proc_macro::TokenStream;
use quote::quote;
use syn::{
    parse::{Parse, ParseStream},
    parse_macro_input, Ident, Token,
};

use crate::state::{set_block, BlockFns, Loc};

/// The device looks a block up by its exports `factory_<name>`, `init_<name>`
/// and `step_<name>`, in 32-byte names: longer type ids fail to load with
/// `TypeIdTooLong`.
const MAX_BLOCK_NAME_LEN: usize = 32 - "factory_".len();

struct RegisterBlockInput {
    block_type: Ident,
    block_name: Ident,
    factory_fn: Ident,
    /// `None` in the 4-argument form: `init` returns 0.
    init_fn: Option<Ident>,
    step_fn: Ident,
}

impl Parse for RegisterBlockInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let block_type = input.parse()?;
        input.parse::<Token![,]>()?;
        let block_name = input.parse()?;
        input.parse::<Token![,]>()?;
        let factory_fn = input.parse()?;
        input.parse::<Token![,]>()?;
        let fourth: Ident = input.parse()?;
        let fifth = if input.peek(Token![,]) && input.peek2(Ident) {
            input.parse::<Token![,]>()?;
            Some(input.parse::<Ident>()?)
        } else {
            None
        };
        if input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
        }
        if !input.is_empty() {
            return Err(input.error(
                "expected register_block!(Type, name, factory, step) or \
                 register_block!(Type, name, factory, init, step)",
            ));
        }
        let (init_fn, step_fn) = match fifth {
            Some(step) => (Some(fourth), step),
            None => (None, fourth),
        };

        Ok(Self {
            block_type,
            block_name,
            factory_fn,
            init_fn,
            step_fn,
        })
    }
}

pub fn register_block(input: TokenStream) -> TokenStream {
    let RegisterBlockInput {
        block_type,
        block_name,
        factory_fn,
        init_fn,
        step_fn,
    } = parse_macro_input!(input as RegisterBlockInput);

    let block_name_str = block_name.to_string();
    if block_name_str.len() < 2 {
        return syn::Error::new_spanned(
            block_name,
            "Block name must be at least 2 characters long",
        )
        .to_compile_error()
        .into();
    }
    if block_name_str.len() > MAX_BLOCK_NAME_LEN {
        return syn::Error::new_spanned(
            block_name,
            format!(
                "Block name must be at most {MAX_BLOCK_NAME_LEN} characters long: the device \
                 looks the block up as `factory_<name>` in a 32-byte export name"
            ),
        )
        .to_compile_error()
        .into();
    }
    if block_name_str.starts_with('_') {
        return syn::Error::new_spanned(block_name, "Block name cannot start with underscore")
            .to_compile_error()
            .into();
    }
    if block_name_str
        .chars()
        .any(|c| c.is_ascii_alphabetic() && !c.is_lowercase())
    {
        return syn::Error::new_spanned(block_name, "Block name must be all lowercase")
            .to_compile_error()
            .into();
    }

    let fns = BlockFns {
        block_type: block_type.to_string(),
        factory: factory_fn.to_string(),
        init: init_fn
            .as_ref()
            .map_or_else(|| "<none>".to_string(), |init| init.to_string()),
        step: step_fn.to_string(),
    };
    if let Err(prev) = set_block(&block_name_str, fns, Loc::of(block_name.span())) {
        return syn::Error::new_spanned(
            block_name,
            format!("block `{block_name_str}` is already registered at {prev}"),
        )
        .to_compile_error()
        .into();
    }

    let module_name = Ident::new(&format!("_block_{block_name}"), block_name.span());
    let factory_name = Ident::new(&format!("factory_{block_name}"), block_name.span());
    let init_name = Ident::new(&format!("init_{block_name}"), block_name.span());
    let step_name = Ident::new(&format!("step_{block_name}"), block_name.span());

    let (init_use, init_call) = match &init_fn {
        Some(init_fn) => (
            quote! { use super::#init_fn as init_fn; },
            quote! { init_fn(shared, block) },
        ),
        None => (quote! {}, quote! { let _ = (shared, block); 0 }),
    };

    // Elsewhere than on wasm32 the functions are only checked against their
    // signatures, which also keeps them from looking unused in host builds.
    // The firmware registers its native blocks with placeholder names.
    let host_check = if cfg!(feature = "micrortu_sdk_internal") {
        quote! {}
    } else {
        let init_check = init_fn.as_ref().map(|init_fn| {
            quote! {
                let _: fn(&mut ::micrortu_sdk::Shared, &mut #block_type) -> ::micrortu_sdk::StepResult = #init_fn;
            }
        });
        quote! {
            #[cfg(not(target_arch = "wasm32"))]
            const _: () = {
                let _: fn(&::micrortu_sdk::FactoryInput) -> ::core::option::Option<&'static mut #block_type> = #factory_fn;
                #init_check
                let _: fn(&mut ::micrortu_sdk::Shared, &mut #block_type) -> ::micrortu_sdk::StepResult = #step_fn;
            };
        }
    };

    let output = quote! {
        #host_check

        #[cfg(target_arch = "wasm32")]
        mod #module_name {
            use ::micrortu_sdk::{Shared, StepResult, FactoryInput};

            use super::#factory_fn as factory_fn;
            #init_use
            use super::#step_fn as step_fn;
            use super::#block_type as _BLOCK_TYPE;

            #[unsafe(no_mangle)]
            extern "C" fn #factory_name(shared: &FactoryInput) -> Option<&'static mut _BLOCK_TYPE> {
                factory_fn(shared)
            }
            #[unsafe(no_mangle)]
            extern "C" fn #init_name(shared: &mut Shared, block: &mut _BLOCK_TYPE) -> StepResult {
                #init_call
            }
            #[unsafe(no_mangle)]
            extern "C" fn #step_name(shared: &mut Shared, block: &mut _BLOCK_TYPE) -> StepResult {
                step_fn(shared, block)
            }
        }
    };
    output.into()
}
