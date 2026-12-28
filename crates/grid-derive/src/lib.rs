// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `#[derive(GridRow)]`: a struct with named fields as a grid's rows.
//! Each field is a column, its name the column's ID and, spelled out,
//! its title; its type gives the column's type through
//! `grid_core::CellValue`. An `Option` field holds nulls; any other is
//! required. The generated code names `grid_core`, so the crate using
//! the derive depends on it.
//!
//! Field attributes, in `#[grid(...)]`:
//!
//! - `id = "..."`: the column's ID; two columns may not share one.
//! - `title = "..."`: the column's title.
//! - `hide`: the column starts hidden.
//! - `width = 8.0`: the starting width, in rems.
//! - `read_only`: the column takes no edits.
//! - `choices("a", "b")`: a `String` or `Option<String>` holds one of
//!   these labels.
//! - `multi`: with `choices`, a `Vec<String>` holds any of them.
//!
//! ```
//! use grid_core::{GridRow, Table, Value};
//! use grid_derive::GridRow;
//!
//! #[derive(GridRow)]
//! struct Person {
//!     name: String,
//!     #[grid(title = "Age in years")]
//!     age: Option<u32>,
//!     #[grid(choices("core", "apps"))]
//!     team: String,
//! }
//!
//! let rows = [Person { name: "Ada".into(), age: None, team: "apps".into() }];
//! let table = Table::from_rows(&rows).unwrap_or_else(|_| Table::new(Vec::new()));
//! assert_eq!(table.specs()[1].title, "Age in years");
//! assert_eq!(table.row(0)[2], Value::Choice(1));
//! ```
//!
//! Two columns with one ID do not compile:
//!
//! ```compile_fail
//! #[derive(grid_derive::GridRow)]
//! struct Twice {
//!     a: i64,
//!     #[grid(id = "a")]
//!     b: i64,
//! }
//! ```
//!
//! Nor does a list without `multi`:
//!
//! ```compile_fail
//! #[derive(grid_derive::GridRow)]
//! struct Tags {
//!     tags: Vec<String>,
//! }
//! ```
//!
//! Nor a field type no column holds:
//!
//! ```compile_fail
//! #[derive(grid_derive::GridRow)]
//! struct Big {
//!     n: u64,
//! }
//! ```

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, LitFloat, LitStr, Type, parse_macro_input};

/// Derives `grid_core::GridRow` for a struct with named fields.
#[proc_macro_derive(GridRow, attributes(grid))]
pub fn derive_grid_row(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input).unwrap_or_else(Error::into_compile_error).into()
}

/// What a field's attributes say.
#[derive(Default)]
struct Field {
    id: Option<String>,
    title: Option<String>,
    hide: bool,
    width: Option<f64>,
    read_only: bool,
    choices: Option<Vec<String>>,
    multi: bool,
}

fn parse_field(field: &syn::Field) -> Result<Field, Error> {
    let mut out = Field::default();
    for attr in field.attrs.iter().filter(|attr| attr.path().is_ident("grid")) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("id") {
                out.id = Some(meta.value()?.parse::<LitStr>()?.value());
            } else if meta.path.is_ident("title") {
                out.title = Some(meta.value()?.parse::<LitStr>()?.value());
            } else if meta.path.is_ident("hide") {
                out.hide = true;
            } else if meta.path.is_ident("read_only") {
                out.read_only = true;
            } else if meta.path.is_ident("multi") {
                out.multi = true;
            } else if meta.path.is_ident("width") {
                out.width = Some(meta.value()?.parse::<LitFloat>()?.base10_parse()?);
            } else if meta.path.is_ident("choices") {
                let content;
                syn::parenthesized!(content in meta.input);
                let list = content.parse_terminated(|input| input.parse::<LitStr>(), syn::Token![,])?;
                out.choices = Some(list.iter().map(LitStr::value).collect());
            } else {
                return Err(meta.error(
                    "unknown grid attribute; use id, title, hide, width, read_only, choices or multi",
                ));
            }
            Ok(())
        })?;
    }
    Ok(out)
}

/// Whether a type is spelled `Vec<...>`.
fn is_list(ty: &Type) -> bool {
    matches!(ty, Type::Path(path) if path.path.segments.last().is_some_and(|last| last.ident == "Vec"))
}

/// "first_name" as "First name".
fn title_of(name: &str) -> String {
    let spaced = name.trim_start_matches("r#").replace('_', " ");
    let mut chars = spaced.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn expand(input: &DeriveInput) -> Result<Tokens, Error> {
    let name = &input.ident;
    let Data::Struct(data) = &input.data else {
        return Err(Error::new_spanned(name, "GridRow is derived for a struct with named fields"));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new_spanned(name, "GridRow is derived for a struct with named fields"));
    };
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let mut ids: Vec<String> = Vec::new();
    let (mut columns, mut values, mut reads, mut hidden) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (at, field) in fields.named.iter().enumerate() {
        let ident =
            field.ident.as_ref().ok_or_else(|| Error::new_spanned(field, "a named field"))?;
        let ty = &field.ty;
        let attrs = parse_field(field)?;
        let key = ident.to_string();
        let id = attrs.id.clone().unwrap_or_else(|| key.trim_start_matches("r#").to_owned());
        if ids.contains(&id) {
            return Err(Error::new_spanned(ident, format!("two columns have the ID \"{id}\"")));
        }
        ids.push(id.clone());
        let title = attrs.title.clone().unwrap_or_else(|| title_of(&key));
        if attrs.multi && attrs.choices.is_none() {
            return Err(Error::new_spanned(ident, "#[grid(multi)] needs #[grid(choices(...))]"));
        }
        if is_list(ty) && !attrs.multi {
            return Err(Error::new_spanned(
                ty,
                "a list field is a multi-choice column: add #[grid(multi, choices(...))]",
            ));
        }
        let labels = attrs.choices.clone().unwrap_or_default();
        let (column_type, nullable, value, read) = match (&attrs.choices, attrs.multi) {
            (Some(_), true) => (
                quote!(::grid_core::ColumnType::Choices),
                quote!(true),
                quote!(::grid_core::choices_value(&[#(#labels),*], &self.#ident)),
                quote!(::grid_core::choices_field(&[#(#labels),*], values.get(#at)?)?),
            ),
            (Some(_), false) => (
                quote!(::grid_core::ColumnType::Choice),
                quote!(<#ty as ::grid_core::ChoiceText>::NULLABLE),
                quote!(::grid_core::choice_value(&[#(#labels),*], &self.#ident)),
                quote!(::grid_core::choice_field::<#ty>(&[#(#labels),*], values.get(#at)?)?),
            ),
            (None, _) => (
                quote!(<#ty as ::grid_core::CellValue>::TYPE),
                quote!(<#ty as ::grid_core::CellValue>::NULLABLE),
                quote!(<#ty as ::grid_core::CellValue>::to_value(&self.#ident)),
                quote!(<#ty as ::grid_core::CellValue>::from_value(values.get(#at)?)?),
            ),
        };
        let width = attrs.width.map(|rems| {
            let rems = rems as f32;
            quote!(spec = spec.width(#rems);)
        });
        let choices = attrs.choices.as_ref().map(|_| quote!(spec = spec.choices(&[#(#labels),*]);));
        let read_only = attrs.read_only.then(|| quote!(spec = spec.read_only(true);));
        columns.push(quote! {{
            let mut spec = ::grid_core::ColumnSpec::new(#id, #title, #column_type);
            #width
            #choices
            #read_only
            if !#nullable {
                spec = spec.rule(::grid_core::Rule::Required);
            }
            spec
        }});
        values.push(value);
        reads.push(quote!(#ident: #read));
        if attrs.hide {
            hidden.push(quote!(::grid_core::ColumnId::new(#id)));
        }
    }
    Ok(quote! {
        impl #impl_generics ::grid_core::GridRow for #name #ty_generics #where_clause {
            fn columns() -> ::std::vec::Vec<::grid_core::ColumnSpec> {
                ::std::vec![#(#columns),*]
            }
            fn values(&self) -> ::std::vec::Vec<::grid_core::Value> {
                ::std::vec![#(#values),*]
            }
            fn from_values(values: &[::grid_core::Value]) -> ::std::option::Option<Self> {
                ::std::option::Option::Some(Self { #(#reads),* })
            }
            fn hidden() -> ::std::vec::Vec<::grid_core::ColumnId> {
                ::std::vec![#(#hidden),*]
            }
        }
    })
}
