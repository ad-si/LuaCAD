//! Keep the lua-language-server definitions in `types/` in step with the API
//! LuaCAD actually defines.
//!
//! `types/luacad.lua` is written by hand, so these tests are what notices a
//! new global or method that it does not describe yet (or one it still
//! describes after removal). `types/bosl.lua` is generated; when its test
//! fails, regenerate it with `make lua-types`.

use std::collections::BTreeSet;

use luacad::bosl::signature::{self, Call};
use luacad::lua_types::{BOSL_TYPES, LUACAD_TYPES};

/// Names declared as `function <prefix><name>(` or `<prefix><name> = ` at
/// the start of a line.
fn declared(source: &str, prefix: &str) -> BTreeSet<String> {
  source
    .lines()
    .filter_map(|line| {
      let rest = line
        .strip_prefix("function ")
        .and_then(|l| l.strip_prefix(prefix))
        .or_else(|| line.strip_prefix(prefix))?;
      let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
      let name = &rest[..end];
      let after = rest[end..].trim_start();
      let is_declaration = (line.starts_with("function ")
        && after.starts_with('('))
        || (!line.starts_with("function ") && after.starts_with('='));
      (is_declaration && !name.is_empty()).then(|| name.to_string())
    })
    .collect()
}

fn diff_report(
  what: &str,
  file: &str,
  runtime: &BTreeSet<String>,
  stubs: &BTreeSet<String>,
) -> Option<String> {
  let missing: Vec<_> = runtime.difference(stubs).cloned().collect();
  let stale: Vec<_> = stubs.difference(runtime).cloned().collect();
  if missing.is_empty() && stale.is_empty() {
    return None;
  }
  let mut msg = String::new();
  if !missing.is_empty() {
    msg += &format!("{what} missing from {file}: {}\n", missing.join(" "));
  }
  if !stale.is_empty() {
    msg += &format!(
      "{what} in {file} that LuaCAD does not define: {}\n",
      stale.join(" ")
    );
  }
  Some(msg)
}

/// Globals of the LuaCAD environment other than Lua's own standard library,
/// which lua-language-server already knows.
#[test]
fn every_global_is_described() {
  let stubs: BTreeSet<String> = declared(LUACAD_TYPES, "");
  // The environment is only reachable through script execution, so the
  // script itself compares and reports.
  let expected = stubs
    .iter()
    .map(|n| format!("[{n:?}] = true"))
    .collect::<Vec<_>>()
    .join(", ");
  let script = format!(
    r#"
    local std = {{}}
    for _, k in ipairs {{
      "_G", "_VERSION", "assert", "collectgarbage", "coroutine", "debug",
      "dofile", "error", "getmetatable", "io", "ipairs", "load", "loadfile",
      "math", "next", "os", "package", "pairs", "pcall", "print", "rawequal",
      "rawget", "rawlen", "rawset", "require", "select", "setmetatable",
      "string", "table", "tonumber", "tostring", "type", "utf8", "xpcall",
      "warn", "bosl",
    }} do std[k] = true end
    local expected = {{ {expected} }}
    local missing, stale = {{}}, {{}}
    for k in pairs(_G) do
      if not std[k] and not expected[k] then missing[#missing + 1] = k end
    end
    for k in pairs(expected) do
      if _G[k] == nil then stale[#stale + 1] = k end
    end
    table.sort(missing)
    table.sort(stale)
    if #missing > 0 or #stale > 0 then
      error("globals missing from types/luacad.lua: " .. table.concat(missing, " ")
        .. "\nglobals in types/luacad.lua that LuaCAD does not define: "
        .. table.concat(stale, " "))
    end
    "#
  );
  if let Err(e) = luacad::lua_engine::execute_lua(&script) {
    panic!("{e}");
  }
}

/// The methods of solids, sketches and vectors.
#[test]
fn every_method_is_described() {
  // `debug.getmetatable` sees through mlua's protected metatables, so the
  // test needs the full standard library.
  let lua = unsafe { mlua::Lua::unsafe_new() };
  luacad::bosl::register_bosl(&lua).unwrap();
  lua
    .globals()
    .set(
      "vector_value",
      luacad::lua_engine::LuaVector {
        x: 1.0,
        y: 2.0,
        z: 3.0,
      },
    )
    .unwrap();

  let mut failures = String::new();
  for (class, value) in [
    ("Solid", "bosl.cuboid(1)"),
    ("Sketch", "bosl.rect { {1, 1} }"),
    ("Vector", "vector_value"),
  ] {
    let names: Vec<String> = lua
      .load(format!(
        "local mt = debug.getmetatable({value})
         local out = {{}}
         for k, v in pairs(mt.__index) do
           if type(v) == 'function' then out[#out + 1] = k end
         end
         return out"
      ))
      .eval()
      .unwrap();
    let runtime: BTreeSet<String> = names.into_iter().collect();
    let stubs = declared(LUACAD_TYPES, &format!("{class}:"));
    if let Some(msg) = diff_report(
      &format!("{class} methods"),
      "types/luacad.lua",
      &runtime,
      &stubs,
    ) {
      failures += &msg;
    }
  }
  assert!(failures.is_empty(), "{failures}");
}

/// Every entry of the `bosl` table, with the calling convention it has.
#[test]
fn bosl_definitions_are_current() {
  let lua = mlua::Lua::new();
  luacad::bosl::register_bosl(&lua).unwrap();
  let names: Vec<String> = lua
    .load(
      "local out = {} for k in pairs(bosl) do out[#out + 1] = k end return out",
    )
    .eval()
    .unwrap();
  let runtime: BTreeSet<String> = names.into_iter().collect();
  let stubs = declared(BOSL_TYPES, "bosl.");

  let hint = "Regenerate types/bosl.lua with `make lua-types`.";
  if let Some(msg) =
    diff_report("bosl entries", "types/bosl.lua", &runtime, &stubs)
  {
    panic!("{msg}{hint}");
  }

  // A shape is declared as `function bosl.name(args)`; anything else lists
  // its positional parameters. A function that switched convention without
  // a regeneration would be offered with the wrong call shape.
  let mut wrong = Vec::new();
  for (name, sig) in signature::all() {
    let shape_decl = format!("function bosl.{name}(args) end");
    let declared_as_shape = BOSL_TYPES.lines().any(|l| l == shape_decl);
    let positional_decl = format!("function bosl.{name}(");
    let declared_at_all =
      BOSL_TYPES.lines().any(|l| l.starts_with(&positional_decl));
    let as_shape = sig.call == Call::Shape;
    // A one-parameter value function named `args` would read as a shape;
    // no such function exists, and this would flag it if one appeared.
    if declared_at_all && as_shape != declared_as_shape {
      wrong.push(name);
    }
  }
  assert!(
    wrong.is_empty(),
    "types/bosl.lua declares these with the wrong calling convention: {}\n{hint}",
    wrong.join(" ")
  );
}
