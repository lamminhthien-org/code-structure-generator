use std::collections::{BTreeSet, HashMap};

use csg_core::BusinessRule;
use syn::spanned::Spanned;
use syn::Item;

use crate::resolver::CrateResolver;
use crate::symbols::extract_references;
use crate::util::to_span;

fn is_rust_test_fn(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .map(|seg| {
                let ident = seg.ident.to_string();
                ident == "test" || ident == "rstest"
            })
            .unwrap_or(false)
    })
}

fn humanize_rust_test_name(raw: &str) -> String {
    let trimmed = raw.strip_prefix("test_").unwrap_or(raw);
    trimmed.replace('_', " ")
}

fn is_rust_test_noise(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "vec"
            | "format"
            | "println"
            | "eprintln"
            | "panic"
            | "unwrap"
            | "expect"
            | "clone"
            | "to_string"
            | "to_owned"
            | "into"
            | "from"
            | "as_str"
            | "as_deref"
            | "len"
            | "is_empty"
            | "iter"
            | "into_iter"
            | "collect"
            | "push"
            | "insert"
            | "get"
            | "contains"
            | "any"
            | "all"
            | "find"
            | "map"
            | "filter"
            | "ok"
            | "err"
            | "is_ok"
            | "is_err"
            | "is_some"
            | "is_none"
            | "Some"
            | "None"
            | "Ok"
            | "Err"
            | "Vec"
            | "String"
            | "PathBuf"
            | "Path"
            | "HashMap"
            | "HashSet"
            | "BTreeMap"
            | "BTreeSet"
            | "Default"
            | "default"
            | "new"
    )
}

pub(crate) fn collect_rust_business_rules(
    items: &[Item],
    file_id: &str,
    resolver: &CrateResolver,
    import_map: &HashMap<String, String>,
    suite_stack: &mut Vec<String>,
    rules: &mut Vec<BusinessRule>,
) {
    for item in items {
        match item {
            Item::Fn(f) if is_rust_test_fn(&f.attrs) => {
                let raw_name = f.sig.ident.to_string();
                let name = humanize_rust_test_name(&raw_name);
                let span = to_span(f.span());
                let refs = extract_references(&f.block, resolver, import_map);
                let mut exercised: BTreeSet<String> = BTreeSet::new();
                for r in refs {
                    if r.is_call && !is_rust_test_noise(&r.target_name) {
                        exercised.insert(r.target_name);
                    }
                }
                let suite_prefix = if suite_stack.is_empty() {
                    String::new()
                } else {
                    format!("{}::", suite_stack.join("::"))
                };
                rules.push(BusinessRule {
                    id: format!("{file_id}::{suite_prefix}{raw_name}"),
                    name,
                    suite: suite_stack.clone(),
                    file_id: file_id.to_string(),
                    span,
                    framework: "rust-test".to_string(),
                    exercised_symbols: exercised.into_iter().collect(),
                });
            }
            Item::Mod(m) => {
                if let Some((_, inner_items)) = &m.content {
                    suite_stack.push(m.ident.to_string());
                    collect_rust_business_rules(
                        inner_items,
                        file_id,
                        resolver,
                        import_map,
                        suite_stack,
                        rules,
                    );
                    suite_stack.pop();
                }
            }
            _ => {}
        }
    }
}
