//! The 1.0 promise for the web API (docs/RELEASE-1.0.md C4): the fields of the API types change only
//! by adding. `testdata/compat/api-fields.txt` lists every field and every string value of the types
//! that ts-rs writes to `src/web/ui/src/api/`.
//!
//! The list comes from those committed bindings: a binding declares every field of its type, the
//! optional ones too, and CI fails when a binding differs from the Rust type. So a renamed or
//! removed field changes its binding, and then this test.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SNAPSHOT: &str = include_str!("../../../../testdata/compat/api-fields.txt");
const BINDINGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/web/ui/src/api");
/// The longest that a rewrite of a few KB may take on a loaded CI host, with a wide margin.
const REWRITE_LIMIT: Duration = Duration::from_secs(5);

/// The part of TypeScript that ts-rs writes.
#[derive(Debug)]
enum Ty {
    Object(Vec<(String, Ty)>),
    /// `{ [key in K]: V }`: the keys are data, not fields.
    Map(Box<Ty>),
    Union(Vec<Ty>),
    Inter(Vec<Ty>),
    /// A string literal.
    Lit(String),
    /// A named or built-in type, with its type arguments.
    Name(String, Vec<Ty>),
}

/// Words, string literals (with the quote) and single punctuation marks; comments are dropped.
fn tokens(src: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = src;
    while let Some(c) = rest.chars().next() {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let len = if let Some(comment) = rest.strip_prefix("/*") {
            comment.find("*/").map_or(rest.len(), |i| i + 4)
        } else if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if c == '"' {
            let end = rest[1..].find('"').map_or(rest.len(), |i| i + 2);
            out.push(rest[..end].to_string());
            end
        } else if word(c) {
            let end = rest.find(|c| !word(c)).unwrap_or(rest.len());
            out.push(rest[..end].to_string());
            end
        } else {
            if !c.is_whitespace() {
                out.push(c.to_string());
            }
            c.len_utf8()
        };
        rest = &rest[len..];
    }
    out
}

struct Parser<'a> {
    tokens: Vec<String>,
    at: usize,
    file: &'a str,
}

impl Parser<'_> {
    fn peek(&self) -> &str {
        self.tokens.get(self.at).map_or("", String::as_str)
    }

    fn next(&mut self) -> String {
        let t = self.peek().to_string();
        self.at += 1;
        t
    }

    fn eat(&mut self, t: &str) -> bool {
        let found = self.peek() == t;
        self.at += usize::from(found);
        found
    }

    fn expect(&mut self, t: &str) {
        let got = self.next();
        assert_eq!(got, t, "{}: syntax that this reader does not know; extend crates/lw-web/src/api/compat_tests.rs", self.file);
    }

    fn union(&mut self) -> Ty {
        self.eat("|");
        let mut items = vec![self.inter()];
        while self.eat("|") {
            items.push(self.inter());
        }
        if items.len() == 1 { items.remove(0) } else { Ty::Union(items) }
    }

    fn inter(&mut self) -> Ty {
        let mut items = vec![self.primary()];
        while self.eat("&") {
            items.push(self.primary());
        }
        if items.len() == 1 { items.remove(0) } else { Ty::Inter(items) }
    }

    fn primary(&mut self) -> Ty {
        match self.next().as_str() {
            "{" => self.object(),
            "(" => {
                let t = self.union();
                self.expect(")");
                t
            }
            // A tuple (`[number, number]`): its items have no names, but may be objects.
            "[" => Ty::Name("Array".into(), self.list("]")),
            lit if lit.starts_with('"') => Ty::Lit(lit.trim_matches('"').to_string()),
            name => {
                assert!(name.chars().all(|c| c.is_alphanumeric() || c == '_'), "{}: unknown syntax at `{name}`", self.file);
                let name = name.to_string();
                let args = if self.eat("<") { self.list(">") } else { vec![] };
                Ty::Name(name, args)
            }
        }
    }

    fn list(&mut self, end: &str) -> Vec<Ty> {
        let mut items = vec![];
        while !self.eat(end) {
            items.push(self.union());
            self.eat(",");
        }
        items
    }

    /// The rest of an object or a mapped type, after its `{`.
    fn object(&mut self) -> Ty {
        if self.eat("[") {
            self.next();
            self.expect("in");
            self.union();
            self.expect("]");
            self.eat("?");
            self.expect(":");
            let value = self.union();
            self.expect("}");
            return Ty::Map(Box::new(value));
        }
        let mut fields = vec![];
        while !self.eat("}") {
            let key = self.next().trim_matches('"').to_string();
            self.eat("?");
            self.expect(":");
            fields.push((key, self.union()));
            if !self.eat(",") {
                self.eat(";");
            }
        }
        Ty::Object(fields)
    }
}

/// `(kind="start")` for the object of a tagged variant, else nothing.
fn tag(t: &Ty) -> String {
    let Ty::Object(fields) = t else { return String::new() };
    fields
        .iter()
        .filter_map(|(k, v)| match v {
            Ty::Lit(v) => Some(format!("({k}=\"{v}\")")),
            _ => None,
        })
        .collect()
}

/// The lines of `t` found at `at`.
fn walk(t: &Ty, at: &str, out: &mut BTreeSet<String>) {
    match t {
        Ty::Object(fields) => object_lines(fields, &format!("{at}{}", tag(t)), out),
        Ty::Map(value) => {
            let at = format!("{at}{{}}");
            out.insert(at.clone());
            walk(value, &at, out);
        }
        Ty::Union(items) => items.iter().for_each(|i| walk(i, at, out)),
        Ty::Inter(items) => {
            // The tag of one part names the whole variant: `{ "type": "sample" } & Sample`.
            let at = format!("{at}{}", items.iter().map(tag).collect::<String>());
            for item in items {
                match item {
                    Ty::Object(fields) => object_lines(fields, &at, out),
                    Ty::Name(name, _) => {
                        out.insert(format!("{at} & {name}"));
                    }
                    other => walk(other, &at, out),
                }
            }
        }
        Ty::Lit(v) => {
            out.insert(format!("{at} = \"{v}\""));
        }
        Ty::Name(name, args) => {
            let at = if name == "Array" { format!("{at}[]") } else { at.to_string() };
            args.iter().for_each(|a| walk(a, &at, out));
        }
    }
}

fn object_lines(fields: &[(String, Ty)], at: &str, out: &mut BTreeSet<String>) {
    for (key, value) in fields {
        let path = format!("{at}.{key}");
        // The value of a tag is already part of `at`.
        if !matches!(value, Ty::Lit(_)) {
            walk(value, &path, out);
        }
        out.insert(path);
    }
}

/// The lines of one binding file: the exported type and everything inside it.
fn binding_lines(file: &str, src: &str, out: &mut BTreeSet<String>) {
    let tokens = tokens(src);
    let start = tokens.windows(2).position(|w| w == ["export", "type"]);
    let at = start.unwrap_or_else(|| panic!("{file}: no `export type`")) + 2;
    let mut p = Parser { tokens, at, file };
    let name = p.next();
    p.expect("=");
    let ty = p.union();
    p.expect(";");
    out.insert(name.clone());
    walk(&ty, &name, out);
}

/// A binding, whole. A parallel run of the ts-rs export tests truncates and rewrites the same
/// files, so a cut-off file is read again until it is whole (no wait in the normal case).
fn read_whole(path: &Path) -> String {
    let deadline = Instant::now() + REWRITE_LIMIT;
    loop {
        let src = std::fs::read_to_string(path).unwrap_or_default();
        if src.trim_end().ends_with(';') {
            return src;
        }
        assert!(Instant::now() < deadline, "{}: not a whole binding", path.display());
        std::thread::yield_now();
    }
}

fn binding_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() {
            binding_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "ts") {
            out.push(path);
        }
    }
}

#[test]
fn api_fields_change_only_by_adding() {
    let mut files = vec![];
    binding_files(Path::new(BINDINGS), &mut files);
    let mut now = BTreeSet::new();
    for path in files {
        binding_lines(&path.display().to_string(), &read_whole(&path), &mut now);
    }
    let then: BTreeSet<String> =
        SNAPSHOT.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect();
    let gone: Vec<_> = then.difference(&now).collect();
    let new: Vec<_> = now.difference(&then).collect();
    assert!(
        gone.is_empty() && new.is_empty(),
        "the API types differ from testdata/compat/api-fields.txt.\n\
         Gone (clients read them: keep them; a rename or removal breaks the 1.0 promise and needs an owner decision): {gone:#?}\n\
         New (add one line for each to testdata/compat/api-fields.txt): {new:#?}"
    );
}

/// The reader sees fields in every shape that ts-rs writes; a shape it skipped would hide a rename.
#[test]
fn the_binding_reader_finds_every_field() {
    let src = r#"import type { B } from "./B.js";
        /** doc with { a: brace } */
        export type A = { "kind": "x", one?: string, list: Array<{ in_list: B, }>, map?: { [key in string]: { in_map: number } },
        /**
         * doc
         */
        two: "up" | "down" | null, } | { "type": "y" } & B | { "kind": "z" };"#;
    let mut out = BTreeSet::new();
    binding_lines("A.ts", src, &mut out);
    let want = [
        "A",
        r#"A(kind="x").kind"#,
        r#"A(kind="x").list"#,
        r#"A(kind="x").list[].in_list"#,
        r#"A(kind="x").map"#,
        r#"A(kind="x").map{}"#,
        r#"A(kind="x").map{}.in_map"#,
        r#"A(kind="x").one"#,
        r#"A(kind="x").two"#,
        r#"A(kind="x").two = "down""#,
        r#"A(kind="x").two = "up""#,
        r#"A(kind="z").kind"#,
        r#"A(type="y") & B"#,
        r#"A(type="y").type"#,
    ];
    assert_eq!(out.iter().map(String::as_str).collect::<Vec<_>>(), want);
}
