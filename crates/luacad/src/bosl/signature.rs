//! The calling convention and parameter list of every registered `bosl.*`
//! function.
//!
//! The registration helpers record each function here as they put it on the
//! `bosl` table. Nothing at run time reads it back: it exists so that the
//! editor type definitions (`types/bosl.lua`, written by the
//! `gen_lua_types` example) describe the parameters LuaCAD actually accepts,
//! rather than ones copied by hand that drift from the code.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

/// How a `bosl.*` function takes its arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
  /// One table holding the positional arguments in its array part and the
  /// named ones under string keys: `bosl.cuboid { {30, 20, 10}, rounding = 2 }`.
  Shape,
  /// Plain positional arguments, optionally followed by a table of named
  /// ones: `bosl.lerp(0, 10, 0.5)`, `bosl.lerp(0, 10, { u = 0.5 })`. A
  /// lone table mixing both is read as a whole argument list, as for a
  /// shape: `bosl.zrot { 45, p = cube(4) }`.
  Value,
}

/// What a shape function hands back, where the registration knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Returns {
  Solid,
  Sketch,
}

/// A function's calling convention and its parameters in positional order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signature {
  pub call: Call,
  pub params: &'static [&'static str],
  pub returns: Option<Returns>,
}

static SIGNATURES: OnceLock<Mutex<BTreeMap<&'static str, Signature>>> =
  OnceLock::new();

/// Record the signature of a function registered under `bosl.<name>`.
pub fn record(name: &'static str, call: Call, params: &'static [&'static str]) {
  insert(
    name,
    Signature {
      call,
      params,
      returns: None,
    },
  );
}

/// Record a shape whose kind of result the registration knows.
pub fn record_shape(
  name: &'static str,
  params: &'static [&'static str],
  returns: Returns,
) {
  insert(
    name,
    Signature {
      call: Call::Shape,
      params,
      returns: Some(returns),
    },
  );
}

fn insert(name: &'static str, signature: Signature) {
  let map = SIGNATURES.get_or_init(|| Mutex::new(BTreeMap::new()));
  if let Ok(mut map) = map.lock() {
    map.insert(name, signature);
  }
}

/// Every signature recorded so far, by function name.
///
/// Registration fills this in, so it is only complete once
/// [`register_bosl`](super::register_bosl) has run.
pub fn all() -> BTreeMap<&'static str, Signature> {
  SIGNATURES
    .get()
    .and_then(|map| map.lock().ok().map(|map| map.clone()))
    .unwrap_or_default()
}
