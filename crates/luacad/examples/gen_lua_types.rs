//! Generate `types/bosl.lua`, the Lua language server definitions for the
//! `bosl` table.
//!
//! ```sh
//! cargo run --package luacad --example gen_lua_types -- path/to/BOSL2
//! ```
//!
//! (`make lua-types` runs this against the BOSL2 checkout OpenSCAD uses.)
//!
//! Two sources go into it. What LuaCAD accepts — every name on the `bosl`
//! table, how each function takes its arguments and in what order — comes
//! from the registry the registration code fills in, so the definitions
//! cannot list a parameter LuaCAD does not read. What the parameters *mean*
//! comes from the doc comments in BOSL2's own sources, which is the only
//! place those descriptions exist. A name BOSL2 does not document still gets
//! its signature, just without prose.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use luacad::bosl::signature::{self, Call, Returns};

const WIKI: &str = "https://github.com/BelfrySCAD/BOSL2/wiki";

/// Parameters every BOSL2 shape accepts on top of its own.
const COMMON_PARAMS: &[(&str, &str)] = &[
  (
    "anchor",
    "Translate so this anchor point is at the origin. Default: `CENTER`",
  ),
  (
    "spin",
    "Rotate this many degrees around the Z axis. Default: `0`",
  ),
  ("orient", "Vector to rotate the top towards. Default: `UP`"),
  ("fn", "Number of fragments for curves (OpenSCAD's `$fn`)"),
  ("fa", "Minimum fragment angle in degrees (OpenSCAD's `$fa`)"),
  ("fs", "Minimum fragment size (OpenSCAD's `$fs`)"),
];

const LUA_KEYWORDS: &[&str] = &[
  "and", "break", "do", "else", "elseif", "end", "false", "for", "function",
  "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "then",
  "true", "until", "while",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
  Function,
  Module,
  FunctionModule,
  Constant,
}

#[derive(Debug, Clone)]
struct Arg {
  names: Vec<String>,
  description: String,
  /// Listed after BOSL2's `---` separator, so only ever passed by name.
  named_only: bool,
}

#[derive(Debug, Clone)]
struct Doc {
  kind: Kind,
  /// The BOSL2 source file, for the wiki link.
  file: String,
  /// The name the wiki anchor is made from (an alias links to its target).
  anchor_name: String,
  synopsis: String,
  usage: Vec<String>,
  description: Vec<String>,
  args: Vec<Arg>,
  topics: String,
}

impl Doc {
  fn url(&self) -> String {
    let kind = match self.kind {
      Kind::Function => "function",
      Kind::Module => "module",
      Kind::FunctionModule => "functionmodule",
      Kind::Constant => "constant",
    };
    format!(
      "{WIKI}/{}#{kind}-{}",
      self.file,
      self.anchor_name.to_lowercase()
    )
  }

  fn arg(&self, name: &str) -> Option<&Arg> {
    self.args.iter().find(|a| a.names.iter().any(|n| n == name))
  }
}

fn main() {
  let bosl2_dir = std::env::args_os()
    .nth(1)
    .map(PathBuf::from)
    .unwrap_or_else(|| {
      eprintln!("Usage: gen_lua_types <BOSL2 directory> [output.lua]");
      std::process::exit(2);
    });
  let output = std::env::args_os()
    .nth(2)
    .map(PathBuf::from)
    .unwrap_or_else(|| {
      Path::new(env!("CARGO_MANIFEST_DIR")).join("types/bosl.lua")
    });

  let docs = parse_bosl2_docs(&bosl2_dir);
  let version = bosl2_version(&bosl2_dir);
  let text = generate(&docs, &version);
  std::fs::write(&output, text).unwrap_or_else(|e| {
    eprintln!("Failed to write {}: {e}", output.display());
    std::process::exit(1);
  });
  println!("Wrote {}", output.display());
}

// ---------------------------------------------------------------------------
// BOSL2 doc comments
// ---------------------------------------------------------------------------

fn bosl2_version(dir: &Path) -> String {
  let text =
    std::fs::read_to_string(dir.join("version.scad")).unwrap_or_default();
  text
    .lines()
    .find_map(|l| l.trim().strip_prefix("BOSL_VERSION = "))
    .map(|v| {
      v.trim_end_matches(';')
        .trim_matches(['[', ']'])
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(".")
    })
    .unwrap_or_else(|| "unknown".to_string())
}

/// Parse every `// Function:` / `// Module:` / `// Constant:` block.
///
/// The format is documented in BOSL2's `WRITING_DOCS.md`: a block is a run
/// of `//` lines, each section starts with `// Name:` and its body lines are
/// indented by three spaces.
fn parse_bosl2_docs(dir: &Path) -> BTreeMap<String, Doc> {
  let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
    .unwrap_or_else(|e| {
      eprintln!("Cannot read {}: {e}", dir.display());
      std::process::exit(1);
    })
    .filter_map(|e| e.ok().map(|e| e.path()))
    .filter(|p| p.extension().is_some_and(|e| e == "scad"))
    .collect();
  files.sort();
  if files.is_empty() {
    eprintln!("No .scad files in {}", dir.display());
    std::process::exit(1);
  }

  let mut docs = BTreeMap::new();
  for path in files {
    let file = path.file_name().unwrap().to_string_lossy().to_string();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
      let Some((kind, names)) = block_header(line) else {
        continue;
      };
      let mut block = Vec::new();
      while let Some(next) = lines.peek() {
        if !next.starts_with("//") {
          break;
        }
        block.push(lines.next().unwrap());
      }
      let doc = parse_block(kind, &file, &names[0], &block);
      let aliases = section_lines(&block, &["Alias", "Aliases"])
        .into_iter()
        .chain(header_values(&block, &["Alias", "Aliases"]))
        .flat_map(|l| split_names(&l))
        .collect::<Vec<_>>();
      for name in names.iter().chain(&aliases) {
        // The first definition wins: BOSL2 documents a few names twice
        // (once in a compatibility file), and the main one comes first in
        // alphabetical file order often enough not to matter.
        docs.entry(name.clone()).or_insert_with(|| doc.clone());
      }
    }
  }
  docs
}

fn block_header(line: &str) -> Option<(Kind, Vec<String>)> {
  let rest = line.strip_prefix("// ")?;
  let (key, value) = rest.split_once(": ")?;
  let kind = match key {
    "Function" => Kind::Function,
    "Module" => Kind::Module,
    "Function&Module" => Kind::FunctionModule,
    "Constant" => Kind::Constant,
    _ => return None,
  };
  let names = split_names(value);
  (!names.is_empty()).then_some((kind, names))
}

fn split_names(value: &str) -> Vec<String> {
  value
    .split([',', '/'])
    .map(|n| n.trim().trim_end_matches("()").trim())
    .filter(|n| is_identifier(n))
    .map(str::to_string)
    .collect()
}

fn is_identifier(s: &str) -> bool {
  let mut chars = s.chars();
  chars
    .next()
    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A section header line, `// Name: value` or `// Name(options): value`.
fn section_header(line: &str) -> Option<(&str, &str)> {
  let rest = line.strip_prefix("// ")?;
  if rest.starts_with(' ') {
    return None;
  }
  let (key, value) = rest.split_once(':')?;
  let name = key.split('(').next()?.trim();
  if name.is_empty()
    || !name.chars().next()?.is_ascii_uppercase()
    || !name
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || " &".contains(c))
  {
    return None;
  }
  Some((name, value.trim()))
}

/// The value written on the header line of the named sections.
fn header_values(block: &[&str], names: &[&str]) -> Vec<String> {
  block
    .iter()
    .filter_map(|l| section_header(l))
    .filter(|(k, v)| names.contains(k) && !v.is_empty())
    .map(|(_, v)| v.to_string())
    .collect()
}

/// The body lines of the named sections, with the indent removed.
fn section_lines(block: &[&str], names: &[&str]) -> Vec<String> {
  let mut out = Vec::new();
  let mut inside = false;
  for line in block {
    if let Some((key, _)) = section_header(line) {
      inside = names.contains(&key);
      continue;
    }
    if inside {
      let body = line.strip_prefix("//").unwrap_or(line);
      out.push(body.strip_prefix("   ").unwrap_or(body.trim()).to_string());
    }
  }
  out
}

fn parse_block(kind: Kind, file: &str, name: &str, block: &[&str]) -> Doc {
  let synopsis = header_values(block, &["Synopsis"])
    .into_iter()
    .next()
    .unwrap_or_default();
  let topics = header_values(block, &["Topics"]).join(", ");
  let usage = section_lines(block, &["Usage"])
    .into_iter()
    .filter(|l| !l.trim().is_empty())
    .collect();

  // The first paragraph of the description is the summary; the rest is
  // detail the wiki page carries better than a hover can.
  let description = section_lines(block, &["Description"])
    .into_iter()
    .map(|l| l.trim_end().to_string())
    .take_while(|l| !l.trim().is_empty())
    .collect();

  let mut args: Vec<Arg> = Vec::new();
  let mut named_only = false;
  for line in section_lines(block, &["Arguments"]) {
    if line.trim() == "---" {
      named_only = true;
      continue;
    }
    // Argument lines sit at the section's own indent; anything indented
    // further continues the previous argument's description.
    if line.starts_with(' ') {
      if let Some(last) = args.last_mut() {
        last.description.push(' ');
        last.description.push_str(line.trim());
      }
      continue;
    }
    let Some((names, description)) = line.split_once(" = ") else {
      continue;
    };
    let names: Vec<String> = names
      .split('/')
      .map(str::trim)
      .filter(|n| is_identifier(n))
      .map(str::to_string)
      .collect();
    if names.is_empty() {
      continue;
    }
    args.push(Arg {
      names,
      description: description.trim().to_string(),
      named_only,
    });
  }

  Doc {
    kind,
    file: file.to_string(),
    anchor_name: name.to_string(),
    synopsis,
    usage,
    description,
    args,
    topics,
  }
}

/// Rewrite BOSL2's relative doc links to absolute wiki links, so they work
/// in a hover outside the wiki.
fn absolute_links(text: &str, file: &str) -> String {
  let mut out = String::with_capacity(text.len());
  let mut rest = text;
  while let Some(at) = rest.find("](") {
    let (before, after) = rest.split_at(at + 2);
    out.push_str(before);
    let end = after.find(')').unwrap_or(after.len());
    let target = &after[..end];
    if target.starts_with("http") {
      out.push_str(target);
    } else if let Some(anchor) = target.strip_prefix('#') {
      write!(out, "{WIKI}/{file}#{anchor}").unwrap();
    } else {
      write!(out, "{WIKI}/{target}").unwrap();
    }
    rest = &after[end..];
  }
  out.push_str(rest);
  out
}

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

/// A runtime entry of the `bosl` table.
enum Entry {
  Function,
  /// A constant, with its Lua literal and LuaLS type.
  Value {
    literal: String,
    ty: &'static str,
  },
}

fn bosl_entries() -> BTreeMap<String, Entry> {
  let lua = mlua::Lua::new();
  luacad::bosl::register_bosl(&lua).expect("bosl should register");
  let bosl: mlua::Table = lua.globals().get("bosl").unwrap();
  let mut entries = BTreeMap::new();
  for pair in bosl.pairs::<String, mlua::Value>() {
    let (name, value) = pair.unwrap();
    let entry = match &value {
      mlua::Value::Function(_) => Entry::Function,
      mlua::Value::Integer(n) => Entry::Value {
        literal: n.to_string(),
        ty: "integer",
      },
      mlua::Value::Number(n) => Entry::Value {
        literal: format!("{n:?}"),
        ty: "number",
      },
      mlua::Value::Table(t) => table_entry(t),
      other => panic!("bosl.{name} is an unexpected {}", other.type_name()),
    };
    entries.insert(name, entry);
  }
  entries
}

fn table_entry(t: &mlua::Table) -> Entry {
  let items: Vec<mlua::Value> =
    t.sequence_values().map(Result::unwrap).collect();
  let literal = |v: &mlua::Value| match v {
    mlua::Value::Integer(n) => Some(n.to_string()),
    mlua::Value::Number(n) => Some(format_number(*n)),
    mlua::Value::Boolean(b) => Some(b.to_string()),
    _ => None,
  };
  if items.iter().all(|v| matches!(v, mlua::Value::Boolean(_))) {
    let parts: Vec<String> = items.iter().filter_map(literal).collect();
    return Entry::Value {
      literal: format!("{{ {} }}", parts.join(", ")),
      ty: "boolean[]",
    };
  }
  if let Some(parts) = items.iter().map(literal).collect::<Option<Vec<_>>>() {
    return Entry::Value {
      literal: format!("{{ {} }}", parts.join(", ")),
      ty: "number[]",
    };
  }
  let rows: Option<Vec<String>> = items
    .iter()
    .map(|row| match row {
      mlua::Value::Table(r) => r
        .clone()
        .sequence_values()
        .map(|v| v.ok().as_ref().and_then(literal))
        .collect::<Option<Vec<_>>>()
        .map(|p| format!("{{ {} }}", p.join(", "))),
      _ => None,
    })
    .collect();
  match rows {
    Some(rows) => Entry::Value {
      literal: format!("{{ {} }}", rows.join(", ")),
      ty: "number[][]",
    },
    None => Entry::Value {
      literal: "{}".to_string(),
      ty: "table",
    },
  }
}

fn format_number(n: f64) -> String {
  if n.fract() == 0.0 && n.abs() < 1e15 {
    format!("{n:.0}")
  } else {
    format!("{n}")
  }
}

fn generate(docs: &BTreeMap<String, Doc>, version: &str) -> String {
  let entries = bosl_entries();
  let signatures = signature::all();

  let mut out = String::new();
  writeln!(
    out,
    "---@meta bosl\n\
     \n\
     -- Lua language server definitions for LuaCAD's `bosl` table.\n\
     --\n\
     -- GENERATED by `make lua-types` from LuaCAD's own parameter lists and\n\
     -- the doc comments of BOSL2 {version}. Do not edit by hand.\n\
     --\n\
     -- The descriptions are taken from BOSL2 (https://github.com/BelfrySCAD/BOSL2),\n\
     -- Copyright (c) 2017-2024, Revar Desmera, BSD 2-Clause License.\n\
     \n\
     ---The Belfry OpenSCAD Library v2, reimplemented natively in LuaCAD.\n\
     ---\n\
     ---Shapes take one table of arguments, positional values first:\n\
     ---`bosl.cuboid {{ {{30, 20, 10}}, rounding = 2 }}`.\n\
     ---Functions that compute a value take plain arguments:\n\
     ---`bosl.lerp(0, 10, 0.5)`.\n\
     ---@class bosl\n\
     bosl = {{}}\n\
     \n\
     ---Arguments every BOSL2 shape accepts.\n\
     ---@class bosl.shape_args\n\
     ---@field [integer] any Positional arguments, in the order listed for the shape."
  )
  .unwrap();
  for (name, description) in COMMON_PARAMS {
    writeln!(out, "---@field {}? any {description}", field_name(name)).unwrap();
  }
  out.push('\n');

  for (name, entry) in &entries {
    let doc = docs.get(name);
    match entry {
      Entry::Value { literal, ty } => {
        if let Some(doc) = doc {
          write_doc_comment(&mut out, doc);
        }
        writeln!(out, "---@type {ty}\nbosl.{name} = {literal}\n").unwrap();
      }
      Entry::Function => {
        let sig = signatures
          .get(name.as_str())
          .unwrap_or_else(|| panic!("bosl.{name} has no recorded signature"));
        let params = own_params(name, sig, doc, &signatures);
        match sig.call {
          Call::Shape => write_shape(&mut out, name, sig, &params, doc),
          Call::Value => write_value_fn(&mut out, name, &params, doc),
        }
      }
    }
  }
  out
}

/// The parameters worth offering for one function.
///
/// A family of parts often shares one parameter list that is the union of
/// what its members read (`PART_PARAMS` has some sixty names), so LuaCAD
/// accepts every one of them on every member without complaint. Offering all
/// sixty in a completion list would bury the few that matter, so a shared
/// list is narrowed to the parameters BOSL2 documents for this function.
fn own_params(
  name: &str,
  sig: &signature::Signature,
  doc: Option<&Doc>,
  signatures: &BTreeMap<&'static str, signature::Signature>,
) -> Vec<&'static str> {
  let shared = signatures.iter().any(|(other, s)| {
    *other != name
      && s.params.len() == sig.params.len()
      && std::ptr::eq(s.params.as_ptr(), sig.params.as_ptr())
  });
  match doc {
    Some(doc) if shared && !doc.args.is_empty() => sig
      .params
      .iter()
      .copied()
      .filter(|p| {
        doc.arg(p).is_some() || COMMON_PARAMS.iter().any(|(c, _)| c == p)
      })
      .collect(),
    _ => sig.params.to_vec(),
  }
}

fn write_doc_comment(out: &mut String, doc: &Doc) {
  if !doc.synopsis.is_empty() {
    writeln!(out, "---{}", doc.synopsis).unwrap();
    writeln!(out, "---").unwrap();
  }
  if !doc.description.is_empty() {
    for line in &doc.description {
      writeln!(out, "---{}", absolute_links(line.trim(), &doc.file)).unwrap();
    }
    writeln!(out, "---").unwrap();
  }
  if !doc.usage.is_empty() {
    writeln!(out, "---BOSL2 usage (OpenSCAD syntax):\n---```openscad").unwrap();
    for line in &doc.usage {
      writeln!(out, "---{}", line.trim_end()).unwrap();
    }
    writeln!(out, "---```\n---").unwrap();
  }
  writeln!(out, "---[BOSL2 documentation]({})", doc.url()).unwrap();
}

/// A table field name, quoted when it collides with a Lua keyword.
fn field_name(name: &str) -> String {
  if LUA_KEYWORDS.contains(&name) {
    format!("[\"{name}\"]")
  } else {
    name.to_string()
  }
}

/// A function parameter name, renamed when it collides with a Lua keyword.
fn param_name(name: &str) -> String {
  if LUA_KEYWORDS.contains(&name) {
    format!("{name}_")
  } else {
    name.to_string()
  }
}

fn arg_description(doc: Option<&Doc>, name: &str) -> String {
  doc
    .and_then(|d| d.arg(name).map(|a| absolute_links(&a.description, &d.file)))
    .unwrap_or_default()
}

/// What a shape gives back, from the registration where it is known and
/// otherwise from the topics BOSL2 files it under.
fn shape_return(sig: &signature::Signature, doc: Option<&Doc>) -> &'static str {
  match sig.returns {
    Some(Returns::Solid) => "luacad.Solid",
    Some(Returns::Sketch) => "luacad.Sketch",
    None => match doc.map(|d| d.topics.as_str()) {
      Some(t) if t.contains("(2D)") && !t.contains("(3D)") => "luacad.Sketch",
      Some(t) if t.contains("(3D)") && !t.contains("(2D)") => "luacad.Solid",
      _ => "luacad.Shape",
    },
  }
}

fn write_args_class(
  out: &mut String,
  class: &str,
  parent: Option<&str>,
  params: &[&str],
  positional: &[&str],
  doc: Option<&Doc>,
) {
  match parent {
    Some(parent) => writeln!(out, "---@class {class}: {parent}").unwrap(),
    None => writeln!(out, "---@class {class}").unwrap(),
  }
  for (i, name) in positional.iter().enumerate() {
    writeln!(out, "---@field [{}] any `{name}`", i + 1).unwrap();
  }
  for name in params {
    let description = arg_description(doc, name);
    writeln!(out, "---@field {}? any {description}", field_name(name)).unwrap();
  }
  out.push('\n');
}

fn write_shape(
  out: &mut String,
  name: &str,
  sig: &signature::Signature,
  params: &[&'static str],
  doc: Option<&Doc>,
) {
  let class = format!("bosl.{name}.args");
  // BOSL2 marks where the positional arguments end with `---`; LuaCAD reads
  // them in the same order, so the leading run is what goes in the array
  // part. Without docs, every parameter can be positional.
  let positional: Vec<&str> = match doc {
    Some(doc) => params
      .iter()
      .copied()
      .take_while(|p| doc.arg(p).is_some_and(|a| !a.named_only))
      .collect(),
    None => params.to_vec(),
  };
  write_args_class(
    out,
    &class,
    Some("bosl.shape_args"),
    params,
    &positional,
    doc,
  );

  if let Some(doc) = doc {
    write_doc_comment(out, doc);
  }
  writeln!(
    out,
    "---@param args? {class}|number|number[]|string\n\
     ---@return {}\n\
     function bosl.{name}(args) end\n",
    shape_return(sig, doc)
  )
  .unwrap();
}

fn write_value_fn(
  out: &mut String,
  name: &str,
  params: &[&'static str],
  doc: Option<&Doc>,
) {
  let kind = doc.map(|d| d.kind);
  let returns = match kind {
    Some(Kind::Module) => "luacad.Shape",
    _ => "any",
  };

  // Every parameter can also be given by name in a trailing table, and the
  // whole call can be one table, positional values first, as for a shape.
  // Modules are mostly called that way — `bosl.zrot { 45, p = cube(4) }`,
  // `bosl.spur_gear { teeth = 20, ... }` — so they get a class for field
  // completion; a pure function such as `bosl.lerp(a, b, u)` is called
  // positionally and does without.
  let class = format!("bosl.{name}.args");
  let named_form = !params.is_empty()
    && matches!(kind, Some(Kind::Module | Kind::FunctionModule) | None);
  if named_form {
    write_args_class(out, &class, None, params, params, doc);
  }

  if let Some(doc) = doc {
    write_doc_comment(out, doc);
  }
  let mut names = Vec::new();
  if params.is_empty() {
    writeln!(out, "---@param ... any").unwrap();
    names.push("...".to_string());
  } else {
    for p in params {
      let description = arg_description(doc, p);
      let lua_name = param_name(p);
      writeln!(out, "---@param {lua_name}? any {description}").unwrap();
      names.push(lua_name);
    }
    if named_form {
      writeln!(out, "---@overload fun(args: {class}): {returns}").unwrap();
    }
  }
  writeln!(
    out,
    "---@return {returns}\nfunction bosl.{name}({}) end\n",
    names.join(", ")
  )
  .unwrap();
}
