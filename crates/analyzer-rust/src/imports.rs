use std::collections::HashMap;

use csg_core::{ExportKind, ExportRecord, ImportRecord};
use syn::spanned::Spanned;
use syn::{Item, UseTree};

use crate::resolver::CrateResolver;
use crate::util::is_public;

struct FlattenedUse {
    segments: Vec<String>,
    imported_name: String,
    local_name: Option<String>,
    is_glob: bool,
    line: usize,
}

fn flatten_use_tree(tree: &UseTree, prefix: &mut Vec<String>, out: &mut Vec<FlattenedUse>) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            flatten_use_tree(&p.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(n) => {
            let name = n.ident.to_string();
            let mut segments = prefix.clone();
            let imported_name = if name == "self" {
                segments.last().cloned().unwrap_or_else(|| "self".to_string())
            } else {
                segments.push(name.clone());
                name
            };
            out.push(FlattenedUse {
                segments,
                imported_name,
                local_name: None,
                is_glob: false,
                line: n.span().start().line,
            });
        }
        UseTree::Rename(r) => {
            let orig = r.ident.to_string();
            let alias = r.rename.to_string();
            let mut segments = prefix.clone();
            let imported_name = if orig == "self" {
                segments.last().cloned().unwrap_or_else(|| "self".to_string())
            } else {
                segments.push(orig.clone());
                orig
            };
            out.push(FlattenedUse {
                segments,
                imported_name,
                local_name: Some(alias),
                is_glob: false,
                line: r.span().start().line,
            });
        }
        UseTree::Glob(g) => {
            let mut segments = prefix.clone();
            segments.push("*".to_string());
            out.push(FlattenedUse {
                segments,
                imported_name: "*".to_string(),
                local_name: None,
                is_glob: true,
                line: g.span().start().line,
            });
        }
        UseTree::Group(g) => {
            for item in &g.items {
                flatten_use_tree(item, prefix, out);
            }
        }
    }
}

pub(crate) fn collect_imports_and_exports(
    items: &[Item],
    resolver: &CrateResolver,
    imports: &mut Vec<ImportRecord>,
    exports: &mut Vec<ExportRecord>,
    import_map: &mut HashMap<String, String>,
) {
    for item in items {
        match item {
            Item::Mod(item_mod) => {
                let name = item_mod.ident.to_string();
                let line = item_mod.span().start().line;
                if item_mod.content.is_none() {
                    let resolved = resolver.resolve_mod(&name);
                    if let Some(ref file_id) = resolved {
                        import_map.insert(name.clone(), file_id.clone());
                    }
                    imports.push(ImportRecord {
                        raw_specifier: format!("mod {name}"),
                        resolved_file_id: resolved,
                        external_package: None,
                        imported_names: vec![name.clone()],
                        is_type_only: false,
                        is_dynamic: false,
                        line,
                    });
                }
                if is_public(&item_mod.vis) {
                    exports.push(ExportRecord {
                        name,
                        local_name: None,
                        kind: ExportKind::Named,
                        reexport_source: None,
                        line,
                    });
                }
            }
            Item::Use(item_use) => {
                let is_pub = is_public(&item_use.vis);
                let mut flattened = Vec::new();
                let mut prefix = Vec::new();
                flatten_use_tree(&item_use.tree, &mut prefix, &mut flattened);

                for entry in flattened {
                    let raw_specifier = entry.segments.join("::");
                    let resolved = resolver.resolve_use_segments(&entry.segments);

                    if let Some(ref file_id) = resolved.resolved_file_id {
                        if !entry.is_glob {
                            let binding = entry
                                .local_name
                                .as_deref()
                                .unwrap_or(&entry.imported_name);
                            import_map.insert(binding.to_string(), file_id.clone());
                        }
                    }

                    imports.push(ImportRecord {
                        raw_specifier: raw_specifier.clone(),
                        resolved_file_id: resolved.resolved_file_id.clone(),
                        external_package: resolved.external_package.clone(),
                        imported_names: vec![entry.imported_name.clone()],
                        is_type_only: false,
                        is_dynamic: false,
                        line: entry.line,
                    });

                    if is_pub {
                        let reexport_source = resolved
                            .resolved_file_id
                            .or(Some(raw_specifier));
                        if entry.is_glob {
                            exports.push(ExportRecord {
                                name: "*".to_string(),
                                local_name: None,
                                kind: ExportKind::Wildcard,
                                reexport_source,
                                line: entry.line,
                            });
                        } else {
                            let (export_name, local_name) = match entry.local_name {
                                Some(alias) => (alias, Some(entry.imported_name)),
                                None => (entry.imported_name, None),
                            };
                            exports.push(ExportRecord {
                                name: export_name,
                                local_name,
                                kind: ExportKind::ReExport,
                                reexport_source,
                                line: entry.line,
                            });
                        }
                    }
                }
            }
            Item::Fn(f) if is_public(&f.vis) => {
                exports.push(named_export(f.sig.ident.to_string(), f.span().start().line));
            }
            Item::Struct(s) if is_public(&s.vis) => {
                exports.push(named_export(s.ident.to_string(), s.span().start().line));
            }
            Item::Enum(e) if is_public(&e.vis) => {
                exports.push(named_export(e.ident.to_string(), e.span().start().line));
            }
            Item::Trait(t) if is_public(&t.vis) => {
                exports.push(named_export(t.ident.to_string(), t.span().start().line));
            }
            Item::Type(t) if is_public(&t.vis) => {
                exports.push(named_export(t.ident.to_string(), t.span().start().line));
            }
            Item::Const(c) if is_public(&c.vis) => {
                exports.push(named_export(c.ident.to_string(), c.span().start().line));
            }
            _ => {}
        }
    }
}

fn named_export(name: String, line: usize) -> ExportRecord {
    ExportRecord {
        name,
        local_name: None,
        kind: ExportKind::Named,
        reexport_source: None,
        line,
    }
}
