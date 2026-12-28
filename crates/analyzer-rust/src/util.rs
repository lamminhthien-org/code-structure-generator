use csg_core::{Span, Visibility};
use quote::ToTokens;
use syn::Visibility as SynVisibility;

pub(crate) fn is_public(vis: &SynVisibility) -> bool {
    matches!(vis, SynVisibility::Public(_))
}

pub(crate) fn map_visibility(vis: &SynVisibility) -> Visibility {
    match vis {
        SynVisibility::Public(_) => Visibility::Public,
        SynVisibility::Restricted(r) if r.path.is_ident("crate") => Visibility::Crate,
        _ => Visibility::Private,
    }
}

pub(crate) fn visibility_prefix(vis: &SynVisibility) -> String {
    match vis {
        SynVisibility::Public(_) => "pub ".to_string(),
        SynVisibility::Restricted(r) => format!("pub({}) ", compact_tokens(&r.path)),
        SynVisibility::Inherited => String::new(),
    }
}

pub(crate) fn format_signature(vis: &SynVisibility, sig: &syn::Signature) -> String {
    let prefix = visibility_prefix(vis);
    format!("{prefix}{}", compact_tokens(sig))
}

pub(crate) fn compact_tokens<T: ToTokens>(node: &T) -> String {
    node.to_token_stream()
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn to_span(span: proc_macro2::Span) -> Span {
    Span {
        start_line: span.start().line,
        end_line: span.end().line,
    }
}
