use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use csg_core::{
    discover_files, DiscoveredFile, ExportKind, FileNode, Language, LanguageAnalyzer, SymbolKind,
    SymbolNode, Visibility,
};
use tempfile::TempDir;

use super::TsAnalyzer;

fn analyze_dir(root: &Path) -> HashMap<String, FileNode> {
    let analyzer = TsAnalyzer::new();
    let files = discover_files(root).expect("discover files");
    let mut out = HashMap::new();
    for f in files {
        if analyzer.supports(f.language) {
            let node = analyzer
                .analyze_file(root, &f)
                .unwrap_or_else(|e| panic!("failed analyzing {}: {e}", f.rel_path));
            out.insert(node.id.clone(), node);
        }
    }
    out
}

#[test]
fn supports_ts_tsx_js_jsx_only() {
    let analyzer = TsAnalyzer::new();
    assert!(analyzer.supports(Language::TypeScript));
    assert!(analyzer.supports(Language::Tsx));
    assert!(analyzer.supports(Language::JavaScript));
    assert!(analyzer.supports(Language::Jsx));
    assert!(!analyzer.supports(Language::Rust));
    let _ = Arc::new(analyzer);
}

#[test]
fn extracts_imports_exports_symbols_and_references() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/math.ts"),
        r#"
export interface Point {
    x: number;
    y: number;
}

export type Scalar = number;

export enum Mode {
    Fast,
    Accurate,
}

export const PI = 3.14;

export function add(a: number, b: number): number {
    return a + b;
}

const secret = 42;

export class Calculator {
    compute(a: number, b: number): number {
        return add(a, b) + secret;
    }
}
"#,
    )
    .unwrap();

    fs::write(
        root.join("src/index.ts"),
        r#"
import { add, PI, Calculator } from './math';
import type { Point } from './math';
import React from 'react';
import { debounce } from 'lodash/debounce';

export { add as sum } from './math';
export * from './math';

export const run = async (x: number) => {
    const calc = new Calculator();
    const lazy = await import('./math');
    return add(x, PI) + calc.compute(x, 1) + Number(Boolean(lazy && React && debounce));
};

export default function main(): Point {
    run(1);
    return { x: 1, y: 2 };
}
"#,
    )
    .unwrap();

    let nodes = analyze_dir(root);
    let math = &nodes["src/math.ts"];
    let index = &nodes["src/index.ts"];

    // Symbols in math.ts
    let sym_by_name: HashMap<&str, &SymbolNode> = math
        .symbols
        .iter()
        .map(|s| (s.name.as_str(), s))
        .collect();

    assert_eq!(sym_by_name["Point"].kind, SymbolKind::Interface);
    assert_eq!(sym_by_name["Point"].visibility, Visibility::Public);
    assert_eq!(sym_by_name["Scalar"].kind, SymbolKind::TypeAlias);
    assert_eq!(sym_by_name["Mode"].kind, SymbolKind::Enum);
    assert_eq!(sym_by_name["PI"].kind, SymbolKind::Const);
    assert_eq!(sym_by_name["add"].kind, SymbolKind::Function);
    assert_eq!(sym_by_name["secret"].visibility, Visibility::Private);
    assert_eq!(sym_by_name["Calculator"].kind, SymbolKind::Class);
    assert_eq!(sym_by_name["Calculator.compute"].kind, SymbolKind::Method);

    // Method references intra-file `add` call and `secret` identifier
    let compute_refs = &sym_by_name["Calculator.compute"].references;
    assert!(compute_refs.iter().any(|r| r.target_name == "add"
        && r.is_call
        && r.target_file_id.as_deref() == Some("src/math.ts")));
    assert!(compute_refs.iter().any(|r| r.target_name == "secret"
        && !r.is_call
        && r.target_file_id.as_deref() == Some("src/math.ts")));

    // Imports in index.ts
    assert!(index.imports.iter().any(|i| i.raw_specifier == "./math"
        && i.resolved_file_id.as_deref() == Some("src/math.ts")
        && !i.is_type_only
        && !i.is_dynamic
        && i.imported_names.contains(&"add".to_string())));
    assert!(index.imports.iter().any(|i| i.raw_specifier == "./math"
        && i.is_type_only
        && i.imported_names.contains(&"Point".to_string())));
    assert!(index.imports.iter().any(|i| i.raw_specifier == "./math"
        && i.is_dynamic
        && i.resolved_file_id.as_deref() == Some("src/math.ts")));
    assert!(index
        .imports
        .iter()
        .any(|i| i.external_package.as_deref() == Some("react")));
    assert!(index
        .imports
        .iter()
        .any(|i| i.external_package.as_deref() == Some("lodash")));

    // Exports in index.ts (re-export, wildcard, named, default)
    assert!(index.exports.iter().any(|e| e.kind == ExportKind::ReExport
        && e.name == "sum"
        && e.local_name.as_deref() == Some("add")
        && e.reexport_source.as_deref() == Some("src/math.ts")));
    assert!(index.exports.iter().any(|e| e.kind == ExportKind::Wildcard
        && e.name == "*"
        && e.reexport_source.as_deref() == Some("src/math.ts")));
    assert!(index
        .exports
        .iter()
        .any(|e| e.kind == ExportKind::Default && e.local_name.as_deref() == Some("main")));

    // Cross-file symbol references in `run`
    let run_sym = index.symbols.iter().find(|s| s.name == "run").unwrap();
    assert_eq!(run_sym.kind, SymbolKind::Function);
    assert!(run_sym.references.iter().any(|r| r.target_name == "add"
        && r.is_call
        && r.target_file_id.as_deref() == Some("src/math.ts")
        && r.target_symbol_id.as_deref() == Some("src/math.ts:add")));
    assert!(run_sym.references.iter().any(|r| r.target_name == "PI"
        && !r.is_call
        && r.target_file_id.as_deref() == Some("src/math.ts")));
}

#[test]
fn resolves_tsconfig_path_aliases_and_cjs_require() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::create_dir_all(root.join("src/utils")).unwrap();
    fs::write(
        root.join("tsconfig.json"),
        r#"{
  "compilerOptions": {
    "baseUrl": ".",
    "paths": {
      "@utils/*": ["src/utils/*"]
    }
  }
}"#,
    )
    .unwrap();

    fs::write(
        root.join("src/utils/format.ts"),
        "export function formatName(s: string): string { return s.trim(); }\n",
    )
    .unwrap();

    fs::write(
        root.join("src/app.ts"),
        r#"
import { formatName } from '@utils/format';

export function greet(name: string) {
    return formatName(name);
}
"#,
    )
    .unwrap();

    fs::write(
        root.join("src/legacy.js"),
        r#"
const { formatName } = require('./utils/format');

function legacyGreet(n) {
    return formatName(n);
}
"#,
    )
    .unwrap();

    let nodes = analyze_dir(root);

    let app = &nodes["src/app.ts"];
    assert!(app.imports.iter().any(|i| i.raw_specifier == "@utils/format"
        && i.resolved_file_id.as_deref() == Some("src/utils/format.ts")));

    let greet = app.symbols.iter().find(|s| s.name == "greet").unwrap();
    assert!(greet.references.iter().any(|r| r.target_name == "formatName"
        && r.is_call
        && r.target_file_id.as_deref() == Some("src/utils/format.ts")));

    let legacy = &nodes["src/legacy.js"];
    assert!(legacy
        .imports
        .iter()
        .any(|i| i.raw_specifier == "./utils/format"
            && i.resolved_file_id.as_deref() == Some("src/utils/format.ts")
            && !i.is_dynamic));

    let legacy_greet = legacy
        .symbols
        .iter()
        .find(|s| s.name == "legacyGreet")
        .unwrap();
    assert!(legacy_greet
        .references
        .iter()
        .any(|r| r.target_name == "formatName"
            && r.is_call
            && r.target_file_id.as_deref() == Some("src/utils/format.ts")));
}

#[test]
fn handles_tsx_namespace_imports_and_scoped_packages() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/helpers.ts"),
        "export function renderLabel(v: string) { return v.toUpperCase(); }\n",
    )
    .unwrap();
    fs::write(
        root.join("src/Button.tsx"),
        r#"
import * as helpers from './helpers';
import { track } from '@analytics/core/browser';

export function Button({ label }: { label: string }) {
    track('render');
    return <button>{helpers.renderLabel(label)}</button>;
}
"#,
    )
    .unwrap();

    let nodes = analyze_dir(root);
    let btn = &nodes["src/Button.tsx"];

    assert_eq!(btn.language, Language::Tsx);
    assert!(btn
        .imports
        .iter()
        .any(|i| i.external_package.as_deref() == Some("@analytics/core")));
    assert!(btn.imports.iter().any(|i| i.raw_specifier == "./helpers"
        && i.resolved_file_id.as_deref() == Some("src/helpers.ts")
        && i.imported_names == vec!["*".to_string()]));

    let btn_sym = btn.symbols.iter().find(|s| s.name == "Button").unwrap();
    assert!(btn_sym.references.iter().any(|r| r.target_name == "renderLabel"
        && r.is_call
        && r.target_file_id.as_deref() == Some("src/helpers.ts")
        && r.target_symbol_id.as_deref() == Some("src/helpers.ts:renderLabel")));
}

#[test]
fn extracts_business_rules_from_ts_test_suites() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();

    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("src/cart.ts"),
        "export function checkout(items: string[]) { return items.length > 0; }\n",
    )
    .unwrap();
    let test_path = root.join("src/cart.test.ts");
    fs::write(
        &test_path,
        r#"import { describe, it, expect } from 'vitest';
import { checkout } from './cart';

describe('CheckoutService', () => {
    describe('when cart is empty', () => {
        it('rejects checkout with empty cart', () => {
            expect(checkout([])).toBe(false);
        });
    });

    test('allows checkout when items exist', () => {
        expect(checkout(['book'])).toBe(true);
    });
});
"#,
    )
    .unwrap();

    let analyzer = TsAnalyzer::new();
    let discovered = DiscoveredFile {
        id: "src/cart.test.ts".to_string(),
        rel_path: "src/cart.test.ts".to_string(),
        abs_path: test_path,
        language: Language::TypeScript,
        size_bytes: 300,
    };
    let node = analyzer.analyze_file(root, &discovered).unwrap();

    assert_eq!(node.business_rules.len(), 2);
    assert_eq!(
        node.business_rules[0].name,
        "rejects checkout with empty cart"
    );
    assert_eq!(
        node.business_rules[0].suite,
        vec!["CheckoutService", "when cart is empty"]
    );
    assert_eq!(node.business_rules[0].framework, "vitest");
    assert!(node.business_rules[0]
        .exercised_symbols
        .contains(&"checkout".to_string()));

    assert_eq!(
        node.business_rules[1].name,
        "allows checkout when items exist"
    );
    assert_eq!(node.business_rules[1].suite, vec!["CheckoutService"]);
}
