/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use syn::parse_quote;
use synstructure::{decl_derive, quote};

decl_derive!([JSTraceable, attributes(no_trace, custom_trace)] =>
/// Implements `JSTraceable` on structs and enums
///
/// Example:
/// ```rust
/// #[derive(JSTraceable)]
/// struct S {
///   js_managed: JSManagedType,
///   #[no_trace]
///   non_js: NonJSManagedType,
///   #[custom_trace] // Extern type implements CustomTraceable that is in servo => no problem with orphan rules
///   extern_managed_type: Extern<JSManagedType>,
/// }
/// ```
///
/// creates (on SpiderMonkey, `js::custom_trace!` writes the one `trace` method of `Traceable`;
/// on Boa it writes the three methods of Boa's `Trace`, and `js::impl_finalize!` writes the
/// `Finalize` that Boa's trait needs; neither is written by this crate, which has no feature):
///
/// ```rust
/// unsafe impl JSTraceable for S {
///     js::custom_trace!(this, mark, tracer, mark_custom: crate::CustomTraceable, {
///         match *this {
///             S {
///                 js_managed: ref __binding_0,
///                 non_js: ref __binding_1,
///                 extern_managed_type: ref __binding_2,
///             } => {
///                 {
///                     js::trace_field!(mark, tracer, __binding_0);
///                 }
///                 {
///                     // __binding_1 is not traceable so we do not need to trace it
///                 }
///                 {
///                     mark_custom(__binding_2);
///                 }
///             },
///         }
///     });
/// }
/// js::impl_finalize!([] [where] S);
/// ```
///
/// The second form of `custom_trace!`, the one that has `mark_custom`, is only written for a
/// struct with a `#[custom_trace]` field.
///
/// In cases where there is a need to make type (empty) traceable (`HashMap<NoTraceable, Traceable>`),
/// NoTrace wrapper can be used, because it implements empty traceble:
/// ```rust
/// unsafe impl<T> JSTraceable for NoTrace<T> {
///     js::custom_trace!(this, mark, {});
/// }
/// ```
///
/// ## SAFETY
/// Puting `#[no_trace]` on fields is safe if there are no types that are JS managed in that field.
/// `#[no_trace]` should NOT be put on field that does implement (non-empty) `JSTraceable` (is JS managed).
/// There are safeguards in place to prevent such mistakes. Example error:
///
/// ```console
/// error[E0282]: type annotations needed
/// |
/// | #[derive(JSTraceable, MallocSizeOf)]
/// |          ^^^^^^^^^^^ cannot infer type of the type parameter `Self` declared on the trait `NoTraceOnJSTraceable`
/// |
/// = note: this error originates in the derive macro `JSTraceable`
/// ```
///
/// If you can assure that type has empty JSTraceable impl, you can bypass guards, providing your reasoning:
/// ```rust
/// #[derive(JSTraceable)]
/// struct S {
///   #[no_trace = "Safe because both u32 and u64 are empty traceable"]
///   field: HashMap<u32, u64>,
/// }
/// ```
js_traceable_derive);

// based off https://docs.rs/static_assertions/latest/src/static_assertions/assert_impl.rs.html#263
fn assert_not_impl_traceable(ty: &syn::Type) -> proc_macro2::TokenStream {
    quote!(
        const _: fn() = || {
            // Generic trait with a blanket impl over `()` for all types.
            // becomes ambiguous if impl
            trait NoTraceOnJSTraceable<A> {
                // Required for actually being able to reference the trait.
                fn some_item() {}
            }

            impl<T: ?Sized> NoTraceOnJSTraceable<()> for T {}

            // Used for the specialized impl when JSTraceable is implemented.
            #[expect(dead_code)]
            struct Invalid0;
            // forbids JSTraceable
            impl<T> NoTraceOnJSTraceable<Invalid0> for T where T: ?Sized + crate::JSTraceable {}

            #[expect(dead_code)]
            struct Invalid2;
            // forbids HashMap<JSTraceble, _>
            impl<K, V, S> NoTraceOnJSTraceable<Invalid2> for std::collections::HashMap<K, V, S>
            where
                K: crate::JSTraceable + std::cmp::Eq + std::hash::Hash,
                S: std::hash::BuildHasher,
            {
            }

            #[expect(dead_code)]
            struct Invalid3;
            // forbids HashMap<_, JSTraceble>
            impl<K, V, S> NoTraceOnJSTraceable<Invalid3> for std::collections::HashMap<K, V, S>
            where
                K: std::cmp::Eq + std::hash::Hash,
                V: crate::JSTraceable,
                S: std::hash::BuildHasher,
            {
            }

            #[expect(dead_code)]
            struct Invalid4;
            // forbids BTreeMap<_, JSTraceble>
            impl<K, V> NoTraceOnJSTraceable<Invalid4> for std::collections::BTreeMap<K, V> where
                K: crate::JSTraceable + std::cmp::Eq + std::hash::Hash
            {
            }

            #[expect(dead_code)]
            struct Invalid5;
            // forbids BTreeMap<_, JSTraceble>
            impl<K, V> NoTraceOnJSTraceable<Invalid5> for std::collections::BTreeMap<K, V>
            where
                K: std::cmp::Eq + std::hash::Hash,
                V: crate::JSTraceable,
            {
            }

            // If there is only one specialized trait impl, type inference with
            // `_` can be resolved and this can compile. Fails to compile if
            // ty implements `NoTraceOnJSTraceable<InvalidX>`.
            let _ = <#ty as NoTraceOnJSTraceable<_>>::some_item;
        };
    )
}

fn js_traceable_derive(s: synstructure::Structure) -> proc_macro2::TokenStream {
    let mut asserts = quote!();
    // Whether a field has `#[custom_trace]`, which `js::custom_trace!` needs to be told.
    let mut has_custom_trace = false;
    let match_body = s.each(|binding| {
        for attr in binding.ast().attrs.iter() {
            if attr.path().is_ident("no_trace") {
                // If no reason argument is provided to `no_trace` (ie `#[no_trace="This types does not need..."]`),
                // assert that the type in this bound field does not implement traceable.
                if !matches!(attr.meta, syn::Meta::NameValue(_)) {
                    asserts.extend(assert_not_impl_traceable(&binding.ast().ty));
                }
                return None;
            } else if attr.path().is_ident("custom_trace") {
                has_custom_trace = true;
                return Some(quote!(mark_custom(#binding);));
            }
        }
        Some(quote!(js::trace_field!(mark, tracer, #binding);))
    });

    let ast = s.ast();
    let name = &ast.ident;
    let (impl_generics, ty_generics, where_clause) = ast.generics.split_for_impl();
    let mut where_clause = where_clause.unwrap_or(&parse_quote!(where)).clone();
    for param in ast.generics.type_params() {
        let ident = &param.ident;
        where_clause
            .predicates
            .push(parse_quote!(#ident: crate::JSTraceable))
    }

    // The methods of the trait are written by `js::custom_trace!`, which is the one place that
    // knows what the trait looks like for the engine in use; so this crate needs no feature. The
    // form with `mark_custom` is only used by a struct that has a `#[custom_trace]` field, which
    // is reported through `crate::CustomTraceable`, the trait of `script_bindings`.
    let trace_methods = if has_custom_trace {
        quote! {
            js::custom_trace!(this, mark, tracer, mark_custom: crate::CustomTraceable, {
                match *this {
                    #match_body
                }
            });
        }
    } else {
        quote! {
            js::custom_trace!(this, mark, tracer, {
                match *this {
                    #match_body
                }
            });
        }
    };

    let tokens = quote! {
        #asserts

        #[expect(unsafe_code)]
        unsafe impl #impl_generics crate::JSTraceable for #name #ty_generics #where_clause {
            #trace_methods
        }

        // Boa's `Trace` needs `Finalize`; SpiderMonkey has none, and this writes nothing there.
        js::impl_finalize!([#impl_generics] [#where_clause] #name #ty_generics);
    };

    tokens
}

/// What the derive writes, for three structs that stand for the three shapes in Servo's code: fields
/// that are all traced, a field with `#[no_trace]`, and a field with `#[custom_trace]` in a generic
/// struct. The expected text is the order and the choice of fields (issue 10 of
/// `docs/design/boa-swap/milestone-2.md`): the same fields are reported in the same order on both
/// engines, because the one text is written for both, and `js::custom_trace!` makes of it what the
/// engine needs.
#[cfg(test)]
mod expansion {
    use super::*;

    fn expand(input: proc_macro2::TokenStream) -> String {
        let input: syn::DeriveInput = syn::parse2(input).expect("a struct");
        let structure = synstructure::Structure::new(&input);
        let output = js_traceable_derive(structure);
        let file: syn::File = syn::parse2(output).expect("the output of the derive is items");
        prettyplease::unparse(&file)
    }

    #[test]
    fn expansion_of_three_structs() {
        for (name, input) in [
            (
                "Plain",
                quote! { struct Plain { first: Heap<*mut JSObject>, second: Dom<Node>, third: Vec<Dom<Node>> } },
            ),
            (
                "NoTrace",
                quote! { struct NoTrace { traced: Dom<Node>, #[no_trace] counter: Cell<u32>, last: Heap<JSVal> } },
            ),
            (
                "Custom",
                quote! { struct Custom<T: JSTraceable> { value: T, #[custom_trace] shared: ServoArc<T>, #[no_trace = "empty"] id: u64 } },
            ),
        ] {
            println!("==== {name}\n{}", expand(input));
        }
    }
}
