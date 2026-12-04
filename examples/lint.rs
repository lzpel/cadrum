//! Lint comments against AGENTS.md: "Remove comments that the code already says and keep a comment inline."
//!
//! Usage:
//!   cargo run --example lint -- src/*.rs src/*/*.rs examples/*.rs tests/*.rs
//!
//! - `multiline`: a `//` comment continued on the next line, or a `/* */` comment spanning lines
//! - `redundant`: every word of the comment already appears in the code beside or below it
//! - `private-doc`: a `///` on an item rustdoc does not publish; write `//`
//!
//! `//!` and the `///` of a `pub` item (or of a member of a `pub` trait or enum) feed rustdoc and are not checked. Exits with 1 when anything is reported.

use ast_grep_core::matcher::KindMatcher;
use ast_grep_core::tree_sitter::{LanguageExt, StrDoc};
use ast_grep_core::Node;
use ast_grep_language::Rust;

const STOPWORDS: [&str; 24] = ["a", "an", "the", "of", "to", "in", "on", "by", "for", "from", "with", "into", "as", "at", "and", "or", "is", "are", "it", "its", "this", "that", "all", "each"];

fn main() {
	let mut total = 0;
	for path in std::env::args().skip(1) {
		let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
		let tree = Rust.ast_grep(&source);
		let root = tree.root();
		let mut findings: Vec<(usize, &str, String)> = Vec::new();
		let mut previous: Option<usize> = None; // line of the last own-line `//` comment
		let mut in_run = false;
		for node in root.find_all(KindMatcher::new("line_comment", Rust)).chain(root.find_all(KindMatcher::new("block_comment", Rust))) {
			let text = node.text();
			if text.starts_with("//!") || text.starts_with("/*!") || ((text.starts_with("///") || text.starts_with("/**")) && documents_public(&node)) {
				continue;
			}
			let start = node.range().start;
			let line = source[..start].matches('\n').count() + 1;
			let before = source[..start].rsplit('\n').next().unwrap_or("").trim();
			let own_line = before.is_empty();
			if text.starts_with("///") || text.starts_with("/**") {
				findings.push((line, "private-doc", "`///` on a non-public item; write `//`".to_string()));
			}

			if text.trim_end().contains('\n') {
				findings.push((line, "multiline", "block comment spans several lines".to_string()));
			} else if own_line && node.kind() == "line_comment" {
				let continues = line.checked_sub(1) == previous;
				if continues && !in_run {
					findings.push((line - 1, "multiline", "comment continues on the next line".to_string()));
				}
				in_run = continues;
				previous = Some(line);
			}

			// An own-line comment describes the next sibling; a trailing one the code before it.
			let code = if own_line { node.next_all().find(|n| !n.kind().ends_with("comment")).and_then(|n| n.text().lines().next().map(str::to_string)) } else { Some(before.to_string()) };
			let said = words(&text);
			if let Some(code) = code.map(|c| words(&c)) {
				if !said.is_empty() && said.iter().all(|w| code.iter().any(|c| same(w, c))) {
					findings.push((line, "redundant", format!("code already says `{}`", text.trim())));
				}
			}
		}
		findings.sort();
		for (line, rule, message) in &findings {
			println!("{path}:{line}: {rule}: {message}");
		}
		total += findings.len();
	}
	eprintln!("{total} comment(s) reported");
	std::process::exit((total > 0) as i32);
}

// Whether the item below a `///` comment is `pub`, or a member of a `pub` trait or enum.
fn documents_public(comment: &Node<'_, StrDoc<Rust>>) -> bool {
	let public = |n: &Node<'_, StrDoc<Rust>>| n.children().any(|c| c.kind() == "visibility_modifier" && c.text() == "pub");
	let Some(item) = comment.next_all().find(|n| !n.kind().ends_with("comment") && n.kind() != "attribute_item") else { return false };
	let owner = item.parent().and_then(|p| p.parent()).filter(|g| matches!(&*g.kind(), "trait_item" | "enum_item"));
	public(&item) || owner.is_some_and(|g| public(&g))
}

// Lowercase words of `text`, split on non-alphanumerics and camelCase humps, without stopwords.
fn words(text: &str) -> Vec<String> {
	let mut spaced = String::new();
	let mut lower = false;
	for c in text.chars() {
		if lower && c.is_uppercase() {
			spaced.push(' ');
		}
		lower = c.is_lowercase();
		spaced.extend(if c.is_alphanumeric() { c.to_lowercase().next() } else { Some(' ') });
	}
	spaced.split_whitespace().filter(|w| !STOPWORDS.contains(w)).map(str::to_string).collect()
}

// Whether two words share a stem, e.g. `placed` / `place` / `placements`.
fn same(a: &str, b: &str) -> bool {
	let stem = |w| ["ing", "ed", "es", "s"].iter().find_map(|s| str::strip_suffix(w, s).filter(|r| r.len() >= 3)).unwrap_or(w);
	let (a, b) = (stem(a), stem(b));
	a == b || (a.len().min(b.len()) >= 4 && (a.starts_with(b) || b.starts_with(a)))
}
