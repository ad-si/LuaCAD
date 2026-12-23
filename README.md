# LuaCAD

Solid 3D CAD modeling with Lua.

Write parametric 2D and 3D models in Lua
and export them to 3MF, STL, OBJ, PLY, OFF, AMF, SVG, or SCAD,
or render them straight to a PNG.
Existing OpenSCAD files open too — LuaCAD evaluates the `.scad` language
itself, with no OpenSCAD installation involved.

![Screenshot of LuaCAD Studio previewing the MuSHR racecar model, a 43-part
assembly of 490,802 triangles, beside the Lua script that builds
it](images/screenshots/2026-08-13t1803_studio_racecar.png)

LuaCAD embeds Lua 5.4 in a Rust engine
that evaluates CSG operations directly (via [Manifold])
or generates [SCAD] code for external rendering.

[Manifold]: https://github.com/elalish/manifold
[SCAD]: https://openscad.org/documentation.html
[WebCSG]: https://github.com/ad-si/WebCSG


## Installation

### Via Homebrew

Installs the prebuilt `luacad` and `luacad-studio` binaries,
so nothing has to be compiled:

```sh
brew install ad-si/tap/luacad
```


### Via Crates

```sh
cargo install luacad  # CLI for running and converting LuaCAD scripts
cargo install luacad-studio  # GUI desktop app with live 3D preview
```


### From source

Requires [Rust](https://www.rust-lang.org/tools/install).

```sh
git clone https://github.com/ad-si/LuaCAD.git
cd LuaCAD
make install
```


### Build requirements

Both crates vendor their C/C++ dependencies, so no system libraries need to
be installed — but a C++ compiler and CMake must be available to build
[Manifold] and Clipper2.

`luacad-studio` renders its viewport through [wgpu], which at runtime needs
Metal (macOS), Vulkan or DirectX 12 (Windows), or Vulkan (Linux). On Linux
the window system libraries are loaded at runtime as well; nothing has to
be installed to build.

[wgpu]: https://wgpu.rs


## Usage

### CLI

```sh
luacad convert model.lua output.3mf   # Convert to 3MF
luacad convert model.lua output.stl   # Convert to STL
luacad convert model.lua output.scad  # Export as SCAD for OpenSCAD
luacad watch model.lua output.3mf     # Rebuild on file changes
luacad render model.lua preview.png   # Render to a PNG image
luacad info model.lua                 # Print triangle counts and bounding box
luacad lint model.lua                 # Lint with selene (also takes directories)
luacad lsp init                       # Set up editor completion (lua-language-server)
luacad mcp                            # Serve AI assistants (Model Context Protocol)
luacad run model.lua                  # Execute (side-effects only)
```

Every subcommand also takes a `.scad` file wherever it takes a `.lua` one:

```sh
luacad convert model.scad output.3mf  # Mesh an OpenSCAD file
luacad render model.scad preview.png  # Render one to a PNG
luacad info model.scad                # Its triangle count and bounding box
```

`convert` and `watch` infer the format from the output extension;
`--format <fmt>` overrides it.
`--via-openscad` hands the export to an installed OpenSCAD binary instead of
building the mesh with Manifold;
set `OPENSCAD` to run one that is not the `openscad` on `PATH`, e.g.
a development snapshot alongside a distribution's release.
`render` shades flat by default, so the tessellation stays visible;
`--smooth` turns that off.
`--raytrace` renders with a path tracer instead of the rasterizer:
soft shadows and ambient occlusion, at a few seconds per image.
Path-traced renders always shade smooth (creases stay sharp).
`--samples N` sets the path tracer's samples per pixel (default: 128);
more samples mean less noise at proportionally longer render times.

`luacad --help` lists the subcommands, and `luacad --version` (or `-v`)
prints the version — see [Version information](#version-information).

#### Will a 5.98 mm pin fit a 6 mm hole?

In the [difference example](examples/difference/difference.lua), the cutter
has a 3 mm radius. With 32 sides the opening across opposite flats is only
`6 × cos(π/32) ≈ 5.971 mm`. Both exports can have the right bounding box
and still block a centred pin.

To check the actual STLs, run these commands from the repository root with
OpenSCAD installed. The optional check uses [Mesh Repair MCP](https://github.com/alphadl/mesh-repair-mcp)
via `uvx`. Save this as `pin.json` first:

```json
{
  "expected_holes": [
    {"center": [0, 0], "diameter": 6, "tolerance": 0.05, "pin_diameter": 5.98, "min_radial_clearance": 0}
  ]
}
```

```sh
luacad convert examples/difference/difference.lua manifold.stl
luacad convert --via-openscad examples/difference/difference.lua openscad.stl
uvx --from mesh-repair-mcp==0.7.0 mesh-repair check manifold.stl --contract pin.json --json
uvx --from mesh-repair-mcp==0.7.0 mesh-repair check openscad.stl --contract pin.json --json
```

With LuaCAD 1.3.0 both checks exit 1 for negative `radial_clearance`.
Try setting `fn = 64` on the cylinder in a copy and checking fresh exports.
The gap becomes positive. This is a geometric test of straight axial
insertion only. Allow for manufacturing tolerances separately.


### Editor support

Any editor running [lua-language-server] (Helix, Neovim, VS Code, Zed, …)
can complete and document the LuaCAD API. Set a project up with:

```sh
luacad lsp init  # In the project directory, or: luacad lsp init path/to/project
```

This writes the API definitions to `.luacad/types/` and adds that directory
to the project's `.luarc.json`, creating it if needed.
The definitions cover every global, the methods of solids, sketches and
vectors, and all of `bosl.*`, including the arguments a shape takes inside
its table (`bosl.cuboid { {30, 20, 10}, rounding = 2 }`) with descriptions
from the BOSL2 documentation.
Rerun the command after upgrading LuaCAD so they match the new version.

[lua-language-server]: https://luals.github.io


### AI assistants

`luacad mcp` is a [Model Context Protocol][MCP] server on stdio. It lets an
assistant write a model, look at it and export it. For Claude Code:

```sh
claude mcp add luacad -- luacad mcp
```

Other clients take the same command in their configuration file:

```json
{
  "mcpServers": {
    "luacad": { "command": "luacad", "args": ["mcp"] }
  }
}
```

| Tool       | Purpose                                                    |
| ---------- | ---------------------------------------------------------- |
| `info`     | Run a model, report its size, triangles and printed output |
| `render`   | Return an image of it, from any side                       |
| `convert`  | Export it to any of the [supported formats][formats]       |
| `lint`     | Check a script without running it                          |
| `api_docs` | Look up or search the LuaCAD and `bosl` API                |

Models are passed as source code or as the path of a `.lua` or `.scad` file.
A client that does not start the server in the project directory, such as a
desktop app, has to use absolute paths or the `working_dir` argument.
A model that runs for longer than two minutes is stopped;
`luacad mcp --timeout <seconds>` changes that.

**Scripts are not sandboxed.** They have Lua's `io` and `os` libraries, so
allowing an assistant to use `info`, `render` or `convert` without asking
allows it to run any program and change any file that you can.

[MCP]: https://modelcontextprotocol.io
[formats]: #supported-export-formats


### Studio

```sh
luacad-studio            # Reopen the file from the last session
luacad-studio model.lua  # Open a file
luacad-studio --help     # Show the command line options and exit
luacad-studio --version  # Show the version and exit
```

Desktop app with a code editor and 3D viewport.
Edit Lua code on the right, see the model update on the left.
The viewport draws the CSG tree itself through [WebCSG],
an image-based CSG renderer on the GPU,
so a boolean shows up as soon as the script runs,
without waiting for a mesh to be built for it.
Settings → About shows the same version information as `--version`,
plus the target the binary was built for.


### Version information

Both binaries accept `-v` / `--version` and `-h` / `--help`, and exit
immediately:

```sh
$ luacad --version
luacad 1.2.0 (v1.2.0-3-g23a0ea2-dirty)
```

A binary built from a git checkout appends
`git describe --always --dirty --tags` to the crate version, so a local build
can be traced back to the commit it came from — the hash alone when the
checkout has no tags, with `-dirty` marking a modified working tree.
Released binaries and installs from crates.io print the plain version
(`luacad 1.2.0`).
Set `LUACAD_GIT_DESCRIBE` at build time to pin the suffix (or to drop it,
with an empty value) for reproducible builds:

```sh
LUACAD_GIT_DESCRIBE=nixpkgs cargo build --release
```


### Playground

<https://luacad.ad-si.com/playground>

The same engine, compiled to WebAssembly and running in the browser —
no installation, and nothing is uploaded.
Write a script, see the model, download it as STL, 3MF, OBJ, PLY, OFF, AMF
or, for a 2D model, SVG.
*Copy link* puts the script in the URL fragment, which makes a model
shareable without a server ever seeing it.
The preview is Studio's: the CSG tree drawn by [WebCSG] on WebGPU,
so a script shows up without waiting for its booleans to be computed.
A browser without WebGPU says so in place of the viewport and keeps
everything else — running scripts and exporting them included.

Building it locally needs [Emscripten](https://emscripten.org/) for the
engine, `wasm-bindgen` for the viewer, and a Rust toolchain with the
`wasm32-unknown-emscripten` and `wasm32-unknown-unknown` targets. The dev
shell brings all of them:

```sh
nix develop        # Or: source <emsdk>/emsdk_env.sh
make test-wasm     # Build both modules and check the engine still runs a script
make serve-website # Serve the site at http://localhost:8000/playground/
```

Open that address rather than an equivalent one: WebGPU exists only in a
secure context, which over plain HTTP means `localhost`, `127.0.0.1` or
`[::1]`. A page served from `http://[::]:8000` or from a LAN address has no
`navigator.gpu` at all, and the playground says so in place of the viewport.

Without Nix, install the targets with `rustup target add
wasm32-unknown-emscripten wasm32-unknown-unknown` and the CLI with
`cargo install wasm-bindgen-cli --version <the one in Cargo.lock>`.

The deployed copy is rebuilt by CI on every push to `main`.


## Example

```lua
my_cube = cube { size = { 1, 2, 3 } }

function my_sphere(radius)
  return sphere({ r = radius }):translate(5, 0, 0)
end

model = my_cube + my_sphere(2)

render(model)
```

**Equivalent OpenSCAD:**

```openscad
module my_cube() {
  cube(size=[1,2,3]);
}

module my_sphere(radius) {
  translate([5,0,0]) sphere(r = radius);
}

union() {
  my_cube();
  my_sphere(2);
}
```

More examples in the [examples/](examples/) directory.

[Check out the website](https://ad-si.github.io/LuaCAD/openscad-to-luacad.html)
to see all supported features!

For easier usage, LuaCAD has full support for the
[Belfry OpenSCAD Library v2][BOSL2].
You can use its functions like this:

```lua
bosl.cuboid { {40, 40, 40}, rounding = 2 }
bosl.regular_prism { 5, r = 10, h = 25 }
bosl.spur_gear { circ_pitch = 5, teeth = 20, thickness = 5 }
```

All 712 of its geometry functions are part of LuaCAD, so they
render, preview and export to a mesh without OpenSCAD or BOSL2 installed.
Most are reimplemented. Screws, threads, hinges and other parts that have to
fit something else run BOSL2's own source, which the binary contains.
Exporting to `.scad` still writes the BOSL2 call itself, which keeps the
exported file as short as the script that produced it.

What is deliberately left out is the part of BOSL2 that exists to work
around OpenSCAD not being a real language — `fnliterals.scad`,
`strings.scad`, `utility.scad`, `structs.scad` and the BOSL1 compatibility
names. Lua has closures, a string library and tables of its own.

Two things read differently here, because a shape in LuaCAD is a value
rather than a child of the call that made it:

```lua
-- Attaching is a function of two shapes, not a wrapper around one.
local slab = bosl.cuboid { {40, 40, 10} }
local post = bosl.attach(slab, bosl.cyl { d = 10, h = 20 }, bosl.TOP)

-- A tag rides on the shape, and diff() reads it off the list.
bosl.diff { slab, post, bosl.tag(bosl.cyl { d = 5, h = 60 }, "remove") }
```

`scad()` and `import()` of a DXF file do still need OpenSCAD;
`luacad` names them rather than exporting a file without them.

[BOSL2]: https://github.com/BelfrySCAD/BOSL2/wiki


## Why Lua?

The OpenSCAD language is limited and has several issues:

- Confusing functions vs modules
- Weird variable scoping
- Not a well establised programming language
    - Bad editor support
    - Limited documentation
    - Limited libraries
    - Bad error messages
    - Bad performance

Therefore, a *real* programming language should be used
and it should ideally be interpreted and have good
[operator overloading support](https://en.wikipedia.org/wiki/Operator_overloading)

- Julia - Too complex
- Python - Too slow and while easy to get started, hard to master

Lua is a better fit:

- Well-established, embeddable language
- Operator overloading for natural CSG syntax (`a + b`, `a - b`)
- Consistent semantics and good performance
- Similar syntax to OpenSCAD's language
- Already used in other CAD software ([LibreCAD], [Autodesk Netfabb])

[LibreCAD]: https://github.com/LibreCAD/LibreCAD_3
[Autodesk Netfabb]:
  https://help.autodesk.com/view/NETF/2025/ENU/?guid=GUID-93C06838-2623-4573-9BFB-B1EF4628AC4A


## Supported Export Formats

- [SCAD](https://en.wikipedia.org/wiki/OpenSCAD)
- [3MF](https://en.wikipedia.org/wiki/3D_Manufacturing_Format)
- [STL](https://en.wikipedia.org/wiki/STL_(file_format))
- [OBJ](https://en.wikipedia.org/wiki/Wavefront_.obj_file)
- [PLY](https://en.wikipedia.org/wiki/PLY_(file_format))
- [OFF](https://en.wikipedia.org/wiki/OFF_(file_format))
- [AMF](https://en.wikipedia.org/wiki/Additive_manufacturing_file_format)
- [SVG](https://en.wikipedia.org/wiki/SVG) (2D models)

Every value your script returns becomes its own 3MF object,
so slicers like BambuStudio load them as individually movable objects
without needing "Split to Objects".
Label them with `:name(…)` to control how they appear in the object list:

```lua
return
  cube(10, 10, 10):name("base"),
  sphere(6):translate(25, 0, 0):name("knob")
```

The other formats cannot express separate objects,
so they flatten everything into a single mesh.

A 2D shape is output in its own right — render it without extruding first:

```lua
render(square { 60, 40, center = true } - circle { r = 8 })
```

It exports to SCAD as the 2D calls it is made of, and previews as a flat
area on the build plate, in the CLI's PNG renderer, in Studio and in the
playground. The mesh formats need a solid and say so, since an outline has
no volume to print — give it a `linear_extrude(height)` for those.

SVG is the format for outlines, e.g. for a laser cutter or a plotter:

```sh
luacad convert plate.lua plate.svg
```

Every shape the script returns is merged into one outline, in mm,
laid out the way OpenSCAD writes SVG.
A solid has no outline to write; flatten it with `:projection()` first.


## Supported Import Formats

`import()` reads every mesh format LuaCAD writes — 3MF, STL, OBJ, PLY, OFF and
AMF — and returns a solid you can transform and combine like any primitive:

```lua
bracket = import("bracket.stl")
render(bracket - cylinder { r = 3, h = 30 }:translate(5, 5, -5))
```

SVG and DXF return a 2D sketch instead, ready to extrude:

```lua
render(import("logo.svg"):linear_extrude(2))
```

An SVG keeps its physical units (mm, cm, in, …); unitless coordinates are read
at 72 dpi, the default OpenSCAD's `import()` uses, and the y-axis is flipped so
the drawing keeps the orientation it has on screen.

Only geometry is read; colors, materials and texture coordinates are dropped.
A DXF sketch reaches the SCAD tree only, so exporting one to a mesh needs
`--via-openscad`.


## Opening OpenSCAD Files

A `.scad` file works anywhere a `.lua` one does — on the command line and in
Studio, where it opens through File → Open or by dropping it on the window.
LuaCAD parses and evaluates the OpenSCAD language itself, so nothing has to be
installed and `--via-openscad` is not involved:

```sh
luacad convert bracket.scad bracket.3mf
luacad render bracket.scad bracket.png
```

The language support is a vendored copy of [OpenRSCAD]'s front end, a
clean-room reimplementation of OpenSCAD 2021.01 — modules, functions,
`include`/`use`, `for`, list comprehensions, recursion, dynamically scoped
`$` variables, the modifier characters, and the standard library. `include`
and `use` resolve relative to the file, then against `OPENSCADPATH`.

Both languages produce the same internal tree, so an opened `.scad` file
reaches every export format, the PNG renderer, the path tracer and Studio's
live preview unchanged. `luacad convert model.scad out.scad` round-trips it,
with modules inlined and `$fn`/`$fa`/`$fs` resolved to facet counts.

Three constructs cannot be carried across exactly and report a warning rather
than quietly differing: `linear_extrude` with a non-uniform `scale`
(LuaCAD scales both axes together), `resize(auto = …)`, and an `import()` in a
format LuaCAD's own `import()` cannot read. Anything OpenSCAD itself does
differently is listed in [OpenRSCAD's compatibility register][COMPAT].

Editing is still Lua's job: Studio does not lint `.scad` buffers, and the
browser playground remains Lua-only.

[OpenRSCAD]: https://github.com/matthova/openrscad
[COMPAT]: https://github.com/matthova/openrscad/blob/main/COMPAT.md


## Text

`text()` outlines a system font into a sketch, and `text3d()` extrudes it in
one step:

```lua
render(text("LuaCAD", { size = 12, halign = "center" }):linear_extrude(2))
render(text3d("v1.0", { size = 8, depth = 1.5 }))
```

Fonts are looked up by family, optionally with a style — `"DejaVu Sans"` or
`"DejaVu Sans:style=Bold"` — and an unknown family falls back to the default
sans-serif face. Layout is a single line of glyph advances plus kerning pairs;
ligatures and complex scripts need `--via-openscad`, which runs the text
through OpenSCAD's shaping engine instead.


## Related

Other CAD software with programmatic model creation:

- [3DScad] - Visual editor for OpenSCAD-style modeling
- [bevy_editor_cam] - Camera controller for 2D/3D editors and CAD in Bevy
- [BlocksCAD] - Blockly-based CAD
- [CadQuery] - Python module for parametric 3D CAD models
- [DSLCAD] - Programming language and interpreter for building 3D models
- [Flowscad] - Rust interface to OpenSCAD
- [FluidCAD] - Hybrid GUI and JavaScript parametric CAD
- [ForgeCAD] - AI-native CAD for products, manufacturing, and robotics
- [FreeCAD] - Python scripting
- [HelloTriangle] - 3D modeling with Python
- [ImplicitCAD] - Haskell-based CAD
- [LibreCAD] - Lua scripting
- [Liquid CAD] - 2D constraint-solving CAD
- [ManifoldCAD] - JavaScript-based online CAD
- [ModelRift] - Browser-based AI modeler that generates OpenSCAD code
- [NassCAD] - Browser-based parametric CAD with JavaScript scripting
- [OpenSCAD Rust] - Rust OpenSCAD VM
- [openscad-rs] - OpenSCAD parser library for Rust
- [OpenSCAD] - OpenSCAD language
- [Rust Scad] - Generate OpenSCAD from Rust
- [scad_tree] - Rust solid modeling via OpenSCAD
- [ScalaCad] - CSG in Scala
- [SolidRS] - Rust OpenSCAD model generation
- [SpaceCAD] - Model rocket design and simulation software
- [SynapsCAD] - AI-powered 3D CAD IDE
- [vcad] - Parametric CAD library for Rust with operator-overloaded CSG

[3DScad]: https://github.com/42ne/3dscad
[bevy_editor_cam]: https://github.com/aevyrie/bevy_editor_cam
[BlocksCAD]: https://www.blockscad3d.com/editor/
[CadQuery]: https://github.com/CadQuery/cadquery
[DSLCAD]: https://dslcad.com
[Flowscad]: https://github.com/SmoothDragon/flowscad
[FluidCAD]: https://fluidcad.io/
[ForgeCAD]: https://forgecad.io/
[FreeCAD]: https://wiki.freecad.org/Python_scripting_tutorial
[HelloTriangle]: https://www.hellotriangle.io/
[ImplicitCAD]: https://implicitcad.org/
[LibreCAD]: https://github.com/LibreCAD/LibreCAD_3
[Liquid CAD]: https://github.com/twitchyliquid64/liquid-cad
[ManifoldCAD]: https://manifoldcad.org/
[ModelRift]: https://modelrift.com/
[NassCAD]: https://www.nasscad.com/
[OpenSCAD Rust]: https://github.com/Michael-F-Bryan/scad-rs
[openscad-rs]: https://github.com/ierror/openscad-rs
[OpenSCAD]: https://openscad.org
[Rust Scad]: https://github.com/TheZoq2/Rust-Scad
[scad_tree]: https://github.com/mrclean71774/scad_tree
[ScalaCad]: https://github.com/joewing/ScalaCad
[SolidRS]: https://github.com/MnlPhlp/solidrs
[SpaceCAD]: https://www.spacecad.de/
[SynapsCAD]: https://github.com/ierror/synaps-cad
[vcad]: https://campedersen.com/vcad


## History

The initial Lua implementation was done by Michael Lutz at
[thechillcode/Lua_CAD](https://github.com/thechillcode/Lua_CAD).
The project was later rewritten in Rust.
