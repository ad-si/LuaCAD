// Runs the LuaCAD engine off the main thread.
//
// Everything the engine does — parsing Lua, evaluating CSG in Manifold — is
// synchronous and can take seconds on a heavy model, so it lives in a worker.
// That also gives the page a way out of a runaway script: terminate the
// worker and start a new one.
//
// The buffers passed on from here are documented in
// crates/luacad-wasm/src/main.rs.

importScripts("luacad-wasm.js")

const decoder = new TextDecoder()

const ready = createLuaCAD({
  print: (text) => postMessage({ type: "log", text }),
  printErr: (text) => postMessage({ type: "log", text }),
}).then((module) => {
  postMessage({ type: "ready", version: module.UTF8ToString(module._luacad_version()) })
  return module
})

// The font families served from ./fonts (see `make playground-fonts`). The
// browser has no system fonts the engine can read, so a script's text() can
// only use what is registered here. Each family is fetched the first time a
// script names it, rather than all 9 MB of them on page load.
const FONT_FAMILIES = {
  "liberation sans": ["LiberationSans-Regular", "LiberationSans-Bold", "LiberationSans-Italic", "LiberationSans-BoldItalic"],
  "liberation serif": ["LiberationSerif-Regular", "LiberationSerif-Bold", "LiberationSerif-Italic", "LiberationSerif-BoldItalic"],
  "liberation mono": ["LiberationMono-Regular", "LiberationMono-Bold", "LiberationMono-Italic", "LiberationMono-BoldItalic"],
  "dejavu sans": ["DejaVuSans", "DejaVuSans-Bold", "DejaVuSans-Oblique", "DejaVuSans-BoldOblique"],
  "dejavu serif": ["DejaVuSerif", "DejaVuSerif-Bold", "DejaVuSerif-Italic", "DejaVuSerif-BoldItalic"],
  "dejavu sans mono": ["DejaVuSansMono", "DejaVuSansMono-Bold", "DejaVuSansMono-Oblique", "DejaVuSansMono-BoldOblique"],
}

// Names the engine resolves to one of the families above, as fontconfig
// does: the generic names, and the families Liberation is metric-compatible
// with. Keep in step with `substitutes` in crates/luacad-scad-eval/src/text.rs.
const FONT_ALIASES = {
  "sans-serif": "liberation sans",
  sans: "liberation sans",
  arial: "liberation sans",
  helvetica: "liberation sans",
  serif: "liberation serif",
  "times new roman": "liberation serif",
  times: "liberation serif",
  monospace: "liberation mono",
  mono: "liberation mono",
  "courier new": "liberation mono",
  courier: "liberation mono",
}

const loadedFamilies = new Set()

/// The families `code` needs: the default (Liberation Sans, which is also
/// what an unknown family falls back to) whenever it may draw text at all,
/// plus every served family it names in a string — `"DejaVu Sans Mono"` or
/// `"DejaVu Sans Mono:style=Bold"`.
function fontFamiliesFor(code) {
  if (!/text/i.test(code)) {
    return []
  }
  const families = new Set(["liberation sans"])
  const names = [...Object.keys(FONT_FAMILIES), ...Object.keys(FONT_ALIASES)]
  for (const name of names) {
    const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
    if (new RegExp(`["']\\s*${escaped}\\s*["':]`, "i").test(code)) {
      families.add(FONT_ALIASES[name] ?? name)
    }
  }
  return [...families]
}

async function loadFonts(module, code) {
  const families = fontFamiliesFor(code).filter((f) => !loadedFamilies.has(f))
  await Promise.all(
    families.map(async (family) => {
      try {
        const files = await Promise.all(
          FONT_FAMILIES[family].map(async (face) => {
            const response = await fetch(`fonts/${face}.ttf`)
            if (!response.ok) {
              throw new Error(`fonts/${face}.ttf: HTTP ${response.status}`)
            }
            return new Uint8Array(await response.arrayBuffer())
          }),
        )
        files.forEach((bytes) => registerFont(module, bytes))
        loadedFamilies.add(family)
      } catch (error) {
        postMessage({
          type: "log",
          text: `Warning: could not load the font ${family}: ${error?.message ?? error}`,
        })
      }
    }),
  )
}

function registerFont(module, bytes) {
  const pointer = module._malloc(bytes.length)
  try {
    module.HEAPU8.set(bytes, pointer)
    module.ccall("luacad_register_font", "number", ["number", "number"], [pointer, bytes.length])
  } finally {
    module._free(pointer)
  }
}

onmessage = async (event) => {
  const module = await ready
  const { type } = event.data
  try {
    if (type === "run") {
      await loadFonts(module, event.data.code)
      handleRun(module, event.data.code)
    } else if (type === "export") {
      handleExport(module, event.data.format)
    }
  } catch (error) {
    postMessage({ type: "error", message: String(error?.message ?? error) })
  }
}

function handleRun(module, code) {
  const started = performance.now()
  const { ok, payload } = call(module, "luacad_run", code)
  if (!ok) {
    postMessage({ type: "error", message: decoder.decode(payload) })
    return
  }
  // The payload is the flattened CSG scene; the viewer module on the page
  // decodes and draws it. It is transferred rather than cloned.
  postMessage(
    { type: "scene", scene: payload, milliseconds: performance.now() - started },
    [payload.buffer],
  )
}

function handleExport(module, format) {
  const { ok, payload } = call(module, "luacad_export", format)
  if (!ok) {
    postMessage({ type: "error", message: decoder.decode(payload) })
    return
  }
  postMessage({ type: "file", format, bytes: payload }, [payload.buffer])
}

/// Call one of the engine's entry points with a string and copy the buffer it
/// returns out of the wasm heap.
function call(module, name, argument) {
  const argumentPointer = module.stringToNewUTF8(argument)
  let pointer = 0
  try {
    pointer = module.ccall(name, "number", ["number"], [argumentPointer])
    const view = new DataView(module.HEAPU8.buffer)
    const length = view.getUint32(pointer, true)
    const ok = view.getUint32(pointer + 4, true) === 1
    // `slice` copies: the heap can move under us on the next allocation.
    const payload = module.HEAPU8.slice(pointer + 8, pointer + 4 + length)
    return { ok, payload }
  } finally {
    module._free(argumentPointer)
    if (pointer !== 0) {
      module.ccall("luacad_free", null, ["number"], [pointer])
    }
  }
}
