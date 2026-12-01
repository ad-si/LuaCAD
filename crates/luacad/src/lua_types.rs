//! Editor support: definitions of the LuaCAD API for lua-language-server.
//!
//! lua-language-server (LuaLS) reads `---@meta` files listed under
//! `workspace.library` in a project's `.luarc.json`. LuaCAD ships two:
//! `types/luacad.lua`, written by hand, for the globals and the methods of
//! solids, sketches and vectors, and `types/bosl.lua`, generated from the
//! `bosl` registry and BOSL2's doc comments (see
//! `examples/gen_lua_types.rs`). [`init`] writes both into a project, which
//! gives every editor that runs LuaLS — Helix, Neovim, VS Code, Zed —
//! completion, hover docs and signature help for the API.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// Definitions of the globals and of the solid, sketch and vector methods.
pub const LUACAD_TYPES: &str = include_str!("../types/luacad.lua");

/// Definitions of the `bosl` table.
pub const BOSL_TYPES: &str = include_str!("../types/bosl.lua");

/// Where [`init`] puts the definitions, relative to the project.
pub const TYPES_DIR: &str = ".luacad/types";

/// What [`init`] did to the project's `.luarc.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LuarcChange {
  Created,
  Updated,
  /// It already listed the definitions directory.
  Unchanged,
}

/// The outcome of [`init`].
#[derive(Debug)]
pub struct InitReport {
  pub types_dir: PathBuf,
  pub luarc: PathBuf,
  pub luarc_change: LuarcChange,
}

/// Set up a project for lua-language-server.
///
/// Writes the definitions to `<project>/.luacad/types/`, replacing those of
/// an earlier version, and adds that directory to `workspace.library` in
/// `<project>/.luarc.json`, creating the file if there is none. The rest of
/// an existing `.luarc.json` is left as it is.
///
/// The definitions describe the installed LuaCAD, so `.luacad/` gets a
/// `.gitignore` of its own: each checkout runs `luacad lsp init` with the
/// version it has rather than sharing files from another one.
pub fn init(project: &Path) -> Result<InitReport, String> {
  if !project.is_dir() {
    return Err(format!("{} is not a directory", project.display()));
  }

  let types_dir = project.join(TYPES_DIR);
  std::fs::create_dir_all(&types_dir)
    .map_err(|e| format!("Cannot create {}: {e}", types_dir.display()))?;
  for (name, contents) in
    [("luacad.lua", LUACAD_TYPES), ("bosl.lua", BOSL_TYPES)]
  {
    let path = types_dir.join(name);
    std::fs::write(&path, contents)
      .map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
  }
  let gitignore = project.join(".luacad/.gitignore");
  if !gitignore.exists() {
    std::fs::write(&gitignore, "*\n")
      .map_err(|e| format!("Cannot write {}: {e}", gitignore.display()))?;
  }

  let luarc = project.join(".luarc.json");
  let luarc_change = if luarc.exists() {
    let text = std::fs::read_to_string(&luarc)
      .map_err(|e| format!("Cannot read {}: {e}", luarc.display()))?;
    match add_library(&text, TYPES_DIR) {
      Ok(Some(updated)) => {
        std::fs::write(&luarc, updated)
          .map_err(|e| format!("Cannot write {}: {e}", luarc.display()))?;
        LuarcChange::Updated
      }
      Ok(None) => LuarcChange::Unchanged,
      Err(e) => {
        return Err(format!(
          "Cannot update {}: {e}\n\
           Add \"{TYPES_DIR}\" to its \"workspace.library\" list yourself.",
          luarc.display()
        ));
      }
    }
  } else {
    std::fs::write(&luarc, new_luarc(TYPES_DIR))
      .map_err(|e| format!("Cannot write {}: {e}", luarc.display()))?;
    LuarcChange::Created
  };

  Ok(InitReport {
    types_dir,
    luarc,
    luarc_change,
  })
}

/// A `.luarc.json` for a new LuaCAD project.
fn new_luarc(library: &str) -> String {
  let config = serde_json::json!({
    "$schema": "https://raw.githubusercontent.com/LuaLS/vscode-lua/master/setting/schema.json",
    "runtime.version": "Lua 5.4",
    "workspace.library": [library],
  });
  to_pretty_json(&config)
}

/// Add `library` to the `workspace.library` list of an existing
/// `.luarc.json`, or `None` when it is listed already.
///
/// LuaLS accepts both the dotted spelling, `"workspace.library": [...]`, and
/// the nested one, `"workspace": { "library": [...] }`; whichever the file
/// already uses is the one extended. A file without either gets the dotted
/// key, which is what LuaLS's own documentation shows.
fn add_library(text: &str, library: &str) -> Result<Option<String>, String> {
  let mut config: Value = serde_json::from_str(text)
    .map_err(|e| format!("it is not plain JSON ({e})"))?;
  let root = config
    .as_object_mut()
    .ok_or("its top level is not a JSON object")?;

  let nested = !root.contains_key("workspace.library")
    && root.get("workspace").is_some_and(Value::is_object);
  let list = if nested {
    let workspace = root
      .get_mut("workspace")
      .and_then(Value::as_object_mut)
      .expect("checked above");
    library_list(workspace, "library")?
  } else {
    library_list(root, "workspace.library")?
  };
  if list.iter().any(|v| v.as_str() == Some(library)) {
    return Ok(None);
  }
  list.push(Value::from(library));
  Ok(Some(to_pretty_json(&config)))
}

/// The array under `key`, created empty if missing.
fn library_list<'a>(
  object: &'a mut Map<String, Value>,
  key: &str,
) -> Result<&'a mut Vec<Value>, String> {
  object
    .entry(key)
    .or_insert_with(|| Value::Array(Vec::new()))
    .as_array_mut()
    .ok_or_else(|| format!("its \"{key}\" is not a list"))
}

fn to_pretty_json(value: &Value) -> String {
  let mut text =
    serde_json::to_string_pretty(value).expect("JSON values serialize");
  text.push('\n');
  text
}

#[cfg(test)]
mod tests {
  use super::*;

  fn temp_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
      .join(format!("luacad-lsp-init-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
  }

  fn library_of(luarc: &Path) -> Vec<String> {
    let config: Value =
      serde_json::from_str(&std::fs::read_to_string(luarc).unwrap()).unwrap();
    let list = config
      .get("workspace.library")
      .or_else(|| config.get("workspace").and_then(|w| w.get("library")))
      .and_then(Value::as_array)
      .cloned()
      .unwrap_or_default();
    list
      .iter()
      .filter_map(|v| v.as_str().map(str::to_string))
      .collect()
  }

  #[test]
  fn a_fresh_project_gets_definitions_and_a_luarc() {
    let dir = temp_project("fresh");
    let report = init(&dir).unwrap();
    assert_eq!(report.luarc_change, LuarcChange::Created);
    assert_eq!(
      std::fs::read_to_string(dir.join(".luacad/types/luacad.lua")).unwrap(),
      LUACAD_TYPES
    );
    assert!(dir.join(".luacad/types/bosl.lua").exists());
    assert_eq!(library_of(&report.luarc), [TYPES_DIR]);
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn running_init_twice_leaves_the_luarc_alone() {
    let dir = temp_project("twice");
    init(&dir).unwrap();
    let before = std::fs::read_to_string(dir.join(".luarc.json")).unwrap();
    let report = init(&dir).unwrap();
    assert_eq!(report.luarc_change, LuarcChange::Unchanged);
    let after = std::fs::read_to_string(dir.join(".luarc.json")).unwrap();
    assert_eq!(before, after);
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn an_existing_luarc_keeps_its_settings() {
    let updated = add_library(
      r#"{ "diagnostics.globals": ["foo"], "workspace.library": ["libs"] }"#,
      TYPES_DIR,
    )
    .unwrap()
    .unwrap();
    let config: Value = serde_json::from_str(&updated).unwrap();
    assert_eq!(config["diagnostics.globals"][0], "foo");
    assert_eq!(
      config["workspace.library"],
      serde_json::json!(["libs", TYPES_DIR])
    );
  }

  #[test]
  fn the_nested_spelling_is_extended_in_place() {
    let updated = add_library(
      r#"{ "workspace": { "checkThirdParty": false, "library": ["libs"] } }"#,
      TYPES_DIR,
    )
    .unwrap()
    .unwrap();
    let config: Value = serde_json::from_str(&updated).unwrap();
    assert_eq!(
      config["workspace"]["library"],
      serde_json::json!(["libs", TYPES_DIR])
    );
    assert!(config.get("workspace.library").is_none());
  }

  #[test]
  fn a_luarc_with_comments_is_reported_not_rewritten() {
    let err = add_library("{ // comment\n }", TYPES_DIR).unwrap_err();
    assert!(err.contains("not plain JSON"), "{err}");
  }
}
