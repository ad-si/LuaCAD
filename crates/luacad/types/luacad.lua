---@meta luacad

-- Lua language server definitions for LuaCAD's built-in globals.
--
-- `luacad lsp init` writes this file, together with `bosl.lua`, into a
-- project and points `.luarc.json` at it, which gives any editor running
-- lua-language-server completion, hover docs and signature help for the
-- LuaCAD API.
--
-- This file is maintained by hand. `cargo test` checks that it names every
-- global, solid method, sketch method and vector method LuaCAD defines.

---A 3D shape. Combine solids with `+` (union), `-` (difference) and
---`*` (intersection); every method returns a new solid.
---@class luacad.Solid
---@operator add(luacad.Solid): luacad.Solid
---@operator sub(luacad.Solid): luacad.Solid
---@operator mul(luacad.Solid): luacad.Solid
local Solid = {}

---A 2D shape. Combine sketches with `+`, `-` and `*`; extrude them with
---`linear_extrude` or `rotate_extrude` to get a solid.
---@class luacad.Sketch
---@operator add(luacad.Sketch): luacad.Sketch
---@operator sub(luacad.Sketch): luacad.Sketch
---@operator mul(luacad.Sketch): luacad.Sketch
local Sketch = {}

---Either kind of shape.
---@alias luacad.Shape luacad.Solid|luacad.Sketch

---A color: a CSS/SVG color name such as `"red"` or `"steelblue"`, or an
---`{r, g, b}` / `{r, g, b, a}` table with components from 0 to 1.
---@alias luacad.Color string|number[]

---@alias luacad.MaterialName
---| "matte"
---| "plastic"
---| "metal"
---| "glass"
---| "emissive"
---| "glow"
---| "steel"    # Metal with a built-in color
---| "chrome"   # Metal with a built-in color
---| "gold"     # Metal with a built-in color
---| "copper"   # Metal with a built-in color
---| "brass"    # Metal with a built-in color
---| "rubber"   # Matte with a built-in color
---| "wood"     # Wood grain with a built-in color
---| "ivory"    # Plastic with a built-in color

---Overrides for a material's parameters. Used by the path tracer
---(`luacad render --raytrace`) and the 3MF export.
---@class luacad.MaterialOptions
---@field kind? luacad.MaterialName Base material when passed as the only argument.
---@field roughness? number Surface roughness, 0 (mirror) to 1 (diffuse).
---@field specular? number Specular strength, 0 to 1.
---@field ior? number Index of refraction (glass), at least 1.
---@field strength? number Light emitted by an emissive material.
---@field grain? boolean Turn wood grain on or off.
---@field ring_width? number Width of a wood grain ring.
---@field grain_contrast? number Contrast between wood grain rings.
---@field grain_distortion? number How irregular the wood grain rings are.
---@field grain_axis? number[] Direction the wood grain runs along.
---@field grain_offset? number[] Offset of the wood grain's center.

-- ---------------------------------------------------------------------------
-- Solid methods
-- ---------------------------------------------------------------------------

---Move the solid.
---@param x number
---@param y number
---@param z? number Default: 0
---@return luacad.Solid
function Solid:translate(x, y, z) end

---Rotate by Euler angles in degrees, applied around X, then Y, then Z.
---
---With six arguments, `rotate(cx, cy, cz, rx, ry, rz)` rotates around the
---point `(cx, cy, cz)` instead of the origin.
---@param x? number Degrees around the X axis.
---@param y? number Degrees around the Y axis.
---@param z? number Degrees around the Z axis.
---@return luacad.Solid
---@overload fun(self: luacad.Solid, cx: number, cy: number, cz: number, rx: number, ry: number, rz: number): luacad.Solid
function Solid:rotate(x, y, z) end

---Rotate around the Z axis about the point `(x, y)`.
---@param x number
---@param y number
---@param angle number Degrees.
---@return luacad.Solid
function Solid:rotate2d(x, y, angle) end

---Scale along each axis.
---@param sx number
---@param sy number
---@param sz number
---@return luacad.Solid
function Solid:scale(sx, sy, sz) end

---Scale the solid so its bounding box has the given size.
---@param x number
---@param y number
---@param z number
---@return luacad.Solid
function Solid:resize(x, y, z) end

---Mirror across the plane through the origin with normal `(x, y, z)`.
---@param x number
---@param y number
---@param z number
---@return luacad.Solid
function Solid:mirror(x, y, z) end

---Apply an affine transformation: a 4×4 (or 3×4) matrix as nested tables.
---@param matrix number[][]
---@return luacad.Solid
function Solid:multmatrix(matrix) end

---Union with the given solids, the same as `a + b + ...`.
---@param ... luacad.Solid
---@return luacad.Solid
function Solid:add(...) end

---Subtract the given solids, the same as `a - b - ...`.
---@param ... luacad.Solid
---@return luacad.Solid
function Solid:sub(...) end

---Intersect with the given solids, the same as `a * b * ...`.
---@param ... luacad.Solid
---@return luacad.Solid
function Solid:intersect(...) end

---The convex hull.
---@return luacad.Solid
function Solid:hull() end

---The Minkowski sum with another solid.
---@param other luacad.Solid
---@return luacad.Solid
function Solid:minkowski(other) end

---Project onto the XY plane. With `cut = true`, take the cross-section at
---`z = 0` instead of the shadow.
---@param cut? boolean Default: false
---@return luacad.Sketch
function Solid:projection(cut) end

---Force the subtree to be rendered (OpenSCAD's `render()`).
---@param convexity? integer
---@return luacad.Solid
function Solid:render_node(convexity) end

---A copy of the solid.
---@return luacad.Solid
function Solid:clone() end

---A copy of the solid.
---@return luacad.Solid
function Solid:copy() end

---Name the solid. The name becomes the object name in a 3MF export.
---@param name string
---@return luacad.Solid
function Solid:name(name) end

---Set the color.
---@param color luacad.Color|number Color name, `{r, g, b[, a]}`, or the red component.
---@param g_or_alpha? number Green component, or the alpha after a color name.
---@param b? number
---@param a? number
---@return luacad.Solid
function Solid:color(color, g_or_alpha, b, a) end

---Set the color, without alpha. Prefer `color`.
---@param color string|number Color name, or the red component.
---@param g? number
---@param b? number
---@return luacad.Solid
function Solid:setcolor(color, g, b) end

---Set the material the path tracer and 3MF export use.
---@param material luacad.MaterialName|luacad.MaterialOptions
---@param options? luacad.MaterialOptions Overrides for the named material.
---@return luacad.Solid
function Solid:material(material, options) end

---Disable the solid (OpenSCAD's `*` modifier).
---@return luacad.Solid
function Solid:skip() end

---Show only this solid (OpenSCAD's `!` modifier).
---@return luacad.Solid
function Solid:only() end

---Highlight the solid (OpenSCAD's `#` modifier).
---@return luacad.Solid
function Solid:debug() end

---Show the solid as a transparent background (OpenSCAD's `%` modifier).
---@return luacad.Solid
function Solid:transparent() end

-- ---------------------------------------------------------------------------
-- Sketch methods
-- ---------------------------------------------------------------------------

---Move the sketch.
---@param x number
---@param y number
---@return luacad.Sketch
function Sketch:translate(x, y) end

---Rotate around the origin.
---@param angle number Degrees.
---@return luacad.Sketch
function Sketch:rotate(angle) end

---Scale along each axis.
---@param sx number
---@param sy number
---@return luacad.Sketch
function Sketch:scale(sx, sy) end

---Mirror across the line through the origin with normal `(x, y)`.
---@param x number
---@param y number
---@return luacad.Sketch
function Sketch:mirror(x, y) end

---Grow (positive) or shrink (negative) the outline by `delta`, keeping sharp
---corners, or chamfering them with `chamfer = true`.
---@param delta number
---@param chamfer? boolean Default: false
---@return luacad.Sketch
function Sketch:offset(delta, chamfer) end

---Grow (positive) or shrink (negative) the outline by `r`, rounding the
---corners.
---@param r number
---@param chamfer? boolean Default: false
---@return luacad.Sketch
function Sketch:offsetradius(r, chamfer) end

---The convex hull.
---@return luacad.Sketch
function Sketch:hull() end

---The Minkowski sum with another sketch.
---@param other luacad.Sketch
---@return luacad.Sketch
function Sketch:minkowski(other) end

---@class luacad.LinearExtrudeOptions
---@field [1]? number Height.
---@field height? number
---@field h? number
---@field center? boolean Center along Z. Default: false
---@field twist? number Degrees of twist over the height. Default: 0
---@field slices? integer Number of layers the twist is split into.
---@field scale? number Scale of the top relative to the bottom. Default: 1

---Extrude along Z into a solid.
---@param height number|luacad.LinearExtrudeOptions Height, or a table of all options.
---@param options? luacad.LinearExtrudeOptions
---@return luacad.Solid
function Sketch:linear_extrude(height, options) end

---Revolve around the Z axis into a solid. The sketch must lie on the
---positive X side.
---@param angle? number Degrees. Default: 360
---@param segments? integer
---@return luacad.Solid
function Sketch:rotate_extrude(angle, segments) end

---Alias of `rotate_extrude`.
---@param angle? number Degrees. Default: 360
---@param segments? integer
---@return luacad.Solid
function Sketch:rotateextrude(angle, segments) end

---A copy of the sketch.
---@return luacad.Sketch
function Sketch:clone() end

---A copy of the sketch.
---@return luacad.Sketch
function Sketch:copy() end

---Set the color.
---@param color luacad.Color|number Color name, `{r, g, b[, a]}`, or the red component.
---@param g_or_alpha? number Green component, or the alpha after a color name.
---@param b? number
---@param a? number
---@return luacad.Sketch
function Sketch:color(color, g_or_alpha, b, a) end

---Set the color, without alpha. Prefer `color`.
---@param color string|number Color name, or the red component.
---@param g? number
---@param b? number
---@return luacad.Sketch
function Sketch:setcolor(color, g, b) end

---Set the material the path tracer and 3MF export use.
---@param material luacad.MaterialName|luacad.MaterialOptions
---@param options? luacad.MaterialOptions Overrides for the named material.
---@return luacad.Sketch
function Sketch:material(material, options) end

---Disable the sketch (OpenSCAD's `*` modifier).
---@return luacad.Sketch
function Sketch:skip() end

---Show only this sketch (OpenSCAD's `!` modifier).
---@return luacad.Sketch
function Sketch:only() end

---Highlight the sketch (OpenSCAD's `#` modifier).
---@return luacad.Sketch
function Sketch:debug() end

---Show the sketch as a transparent background (OpenSCAD's `%` modifier).
---@return luacad.Sketch
function Sketch:transparent() end

-- ---------------------------------------------------------------------------
-- Vectors
-- ---------------------------------------------------------------------------

---A 3D vector (2D vectors have `z = 0`).
---@class luacad.Vector
---@operator add(luacad.Vector): luacad.Vector
---@operator sub(luacad.Vector): luacad.Vector
---@operator mul(number): luacad.Vector
---@operator unm: luacad.Vector
---@operator len: number
local Vector = {}

---@return number
function Vector:getx() end

---@return number
function Vector:gety() end

---@return number
function Vector:getz() end

---The length (magnitude), the same as `#v`.
---@return number
function Vector:len() end

---The vector scaled to length 1, or the zero vector.
---@return luacad.Vector
function Vector:unit() end

---The cross product.
---@param other luacad.Vector
---@return luacad.Vector
function Vector:cross(other) end

---The dot product.
---@param other luacad.Vector
---@return number
function Vector:scalar(other) end

---The 2D normal: the vector rotated 90° in the XY plane.
---@param direction? number `1` for counterclockwise, `-1` for clockwise. Default: 1
---@return luacad.Vector
function Vector:normal(direction) end

---Rotate around a coordinate axis.
---@param angle number Degrees.
---@param axis? "x"|"y"|"z" Default: "z"
---@return luacad.Vector
function Vector:rot(angle, axis) end

---Create a vector.
---@param x number
---@param y number
---@param z? number Default: 0
---@return luacad.Vector
function vector(x, y, z) end

---Create a vector. Alias of `vector`.
---@param x number
---@param y number
---@param z? number Default: 0
---@return luacad.Vector
function vec(x, y, z) end

---The cross product of two vectors.
---@param a luacad.Vector
---@param b luacad.Vector
---@return luacad.Vector
function cross(a, b) end

---The length of a vector.
---@param v luacad.Vector
---@return number
function norm(v) end

-- ---------------------------------------------------------------------------
-- 3D primitives
-- ---------------------------------------------------------------------------

---@class luacad.cube.args
---@field [1]? number|number[] Size: one length for all sides, or `{x, y, z}`.
---@field [2]? number Y size, when the X size is `[1]`.
---@field [3]? number Z size, when the X size is `[1]`.
---@field size? number|number[] One length for all sides, or `{x, y, z}`.
---@field center? boolean Center on the origin instead of sitting in the positive octant. Default: false

---A box.
---
---```lua
---cube(10)
---cube(10, 20, 30)
---cube { size = {10, 20, 30}, center = true }
---```
---@param size number|luacad.cube.args
---@return luacad.Solid
---@overload fun(x: number, y: number, z: number): luacad.Solid
function cube(size) end

---@class luacad.sphere.args
---@field [1]? number Radius.
---@field r? number Radius.
---@field d? number Diameter.
---@field segments? integer Number of segments around.
---@field fn? integer Alias of `segments`.

---A sphere centered on the origin.
---
---```lua
---sphere(5)
---sphere { d = 10 }
---```
---@param r number|luacad.sphere.args Radius, or a table of options.
---@param segments? integer
---@return luacad.Solid
function sphere(r, segments) end

---@class luacad.cylinder.args
---@field h? number Height.
---@field height? number Alias of `h`.
---@field r? number Radius.
---@field r1? number Bottom radius (for a cone).
---@field r2? number Top radius (for a cone).
---@field d? number Diameter.
---@field d1? number Bottom diameter.
---@field d2? number Top diameter.
---@field segments? integer Number of segments around.
---@field fn? integer Alias of `segments`.
---@field center? boolean Center along Z. Default: false

---A cylinder or cone along Z.
---
---```lua
---cylinder(10, 2)
---cylinder { h = 10, r1 = 4, r2 = 1, center = true }
---```
---@param h number|luacad.cylinder.args Height, or a table of options.
---@param r? number Radius.
---@param center? boolean Default: false
---@return luacad.Solid
function cylinder(h, r, center) end

---@class luacad.polyhedron.args
---@field points number[][] Vertices, `{x, y, z}` each.
---@field faces integer[][] Faces as lists of 0-based indices into `points`.

---A solid from vertices and faces.
---@param args luacad.polyhedron.args
---@return luacad.Solid
---@overload fun(x: number, y: number, z: number, points: number[][], faces: integer[][]): luacad.Solid
function polyhedron(args) end

---A pyramid with a square base of side `length` at `(x, y, z)` and its apex
---`height` above the base.
---@param x number
---@param y number
---@param z number
---@param length number
---@param height number
---@return luacad.Solid
function pyramid(x, y, z, length, height) end

---@class luacad.torus.args
---@field R? number Major radius: center of the tube to the center of the torus.
---@field major? number Alias of `R`.
---@field r? number Minor radius: the radius of the tube.
---@field minor? number Alias of `r`.
---@field segments? integer Segments around the torus.
---@field fn? integer Alias of `segments`.
---@field segments_minor? integer Segments around the tube.

---A torus in the XY plane.
---@param args luacad.torus.args
---@return luacad.Solid
function torus(args) end

---@class luacad.octahedron.args
---@field [1]? number Radius.
---@field r? number Radius.
---@field radius? number Alias of `r`.

---A regular octahedron.
---@param r number|luacad.octahedron.args
---@return luacad.Solid
function octahedron(r) end

---A regular icosahedron.
---@param r number|luacad.octahedron.args
---@return luacad.Solid
function icosahedron(r) end

---@class luacad.ellipsoid.args
---@field rx? number
---@field ry? number
---@field rz? number
---@field segments? integer
---@field fn? integer Alias of `segments`.

---An ellipsoid centered on the origin.
---@param args luacad.ellipsoid.args
---@return luacad.Solid
function ellipsoid(args) end

-- ---------------------------------------------------------------------------
-- 2D primitives
-- ---------------------------------------------------------------------------

---@class luacad.circle.args
---@field [1]? number Radius.
---@field r? number Radius.
---@field d? number Diameter.
---@field segments? integer
---@field fn? integer Alias of `segments`.

---A circle centered on the origin.
---@param r number|luacad.circle.args Radius, or a table of options.
---@param segments? integer
---@return luacad.Sketch
function circle(r, segments) end

---@class luacad.rect.args
---@field [1]? number Width.
---@field [2]? number Height (defaults to the width).
---@field size? number|number[] One length for both sides, or `{width, height}`.
---@field center? boolean Center on the origin. Default: false

---A rectangle.
---
---```lua
---rect(20, 10)
---rect { size = {20, 10}, center = true }
---```
---@param width number|luacad.rect.args Width, or a table of options.
---@param height? number Defaults to the width.
---@return luacad.Sketch
function rect(width, height) end

---A square or rectangle. Alias of `rect`.
---@param width number|luacad.rect.args Width, or a table of options.
---@param height? number Defaults to the width.
---@return luacad.Sketch
function square(width, height) end

---@class luacad.polygon.args
---@field points number[][] Vertices, `{x, y}` each.

---A polygon from its vertices.
---@param args luacad.polygon.args|number[][] Options, or the list of points.
---@return luacad.Sketch
function polygon(args) end

---@class luacad.text.options
---@field size? number Text height. Default: 10
---@field font? string Font family. Default: "Arial"
---@field halign? "left"|"center"|"right" Default: "left"
---@field valign? "baseline"|"bottom"|"center"|"top" Default: "baseline"

---Outline text in a system font as a sketch.
---@param text string
---@param options? luacad.text.options
---@return luacad.Sketch
function text(text, options) end

---@class luacad.text3d.options: luacad.text.options
---@field depth? number Extrusion depth.

---Text extruded into a solid.
---@param text string
---@param options? luacad.text3d.options
---@return luacad.Solid
function text3d(text, options) end

-- ---------------------------------------------------------------------------
-- Import and output
-- ---------------------------------------------------------------------------

---Import a file: a mesh (3MF, STL, OBJ, PLY, OFF, AMF) as a solid, or an
---SVG or DXF drawing as a sketch.
---@param file string Path, relative to the script.
---@param convexity? integer
---@return luacad.Shape
function import(file, convexity) end

---@class luacad.surface.args
---@field [1]? string Heightmap file.
---@field file? string Heightmap file (PNG or DAT).
---@field center? boolean
---@field convexity? integer
---@field invert? boolean

---A solid from a heightmap (PNG or DAT).
---@param args string|luacad.surface.args File name, or a table of options.
---@param center? boolean
---@param convexity? integer
---@param invert? boolean
---@return luacad.Solid
function surface(args, center, convexity, invert) end

---Add a shape to the output. Only rendered shapes are previewed and
---exported.
---@param shape luacad.Shape
function render(shape) end

---Insert OpenSCAD code verbatim. Only the `.scad` export (and exports run
---through OpenSCAD) see it.
---@param code string
---@return luacad.Solid
function scad(code) end

---An OpenSCAD customizer variable. Returns `value` unchanged.
---@param name string
---@param value number
---@return number
function var(name, value) end

---An empty shape, to accumulate others into with `+`.
---@return luacad.Solid
function cad() end

---LuaCAD's version.
---@return integer[] version `{major, minor, patch}`
function version() end

-- ---------------------------------------------------------------------------
-- Modifier shortcuts
-- ---------------------------------------------------------------------------

---Shortcut for `shape:skip()` (OpenSCAD's `*`).
---@generic T: luacad.Shape
---@param shape T
---@return T
function s(shape) end

---Shortcut for `shape:only()` (OpenSCAD's `!`).
---@generic T: luacad.Shape
---@param shape T
---@return T
function o(shape) end

---Shortcut for `shape:debug()` (OpenSCAD's `#`).
---@generic T: luacad.Shape
---@param shape T
---@return T
function d(shape) end

---Shortcut for `shape:transparent()` (OpenSCAD's `%`).
---@generic T: luacad.Shape
---@param shape T
---@return T
function t(shape) end

-- ---------------------------------------------------------------------------
-- Math (angles in degrees, as in OpenSCAD)
-- ---------------------------------------------------------------------------

---π
PI = math.pi

---Sine of an angle in degrees.
---@param deg number
---@return number
function sin(deg) end

---Cosine of an angle in degrees.
---@param deg number
---@return number
function cos(deg) end

---Tangent of an angle in degrees.
---@param deg number
---@return number
function tan(deg) end

---Arcsine, in degrees.
---@param x number
---@return number
function asin(x) end

---Arccosine, in degrees.
---@param x number
---@return number
function acos(x) end

---Arctangent, in degrees.
---@param x number
---@return number
function atan(x) end

---Arctangent of `y / x`, in degrees, using the signs of both to pick the
---quadrant.
---@param y number
---@param x number
---@return number
function atan2(y, x) end

---@param x number
---@return number
function abs(x) end

---@param x number
---@return integer
function floor(x) end

---@param x number
---@return integer
function ceil(x) end

---Round to the nearest integer, halves away from zero.
---@param x number
---@return integer
function round(x) end

---`-1`, `0` or `1`.
---@param x number
---@return number
function sign(x) end

---@param x number
---@return number
function sqrt(x) end

---`x` to the power of `y`.
---@param x number
---@param y number
---@return number
function pow(x, y) end

---e to the power of `x`.
---@param x number
---@return number
function exp(x) end

---Logarithm, natural unless a base is given.
---@param x number
---@param base? number
---@return number
function log(x, base) end

---Natural logarithm.
---@param x number
---@return number
function ln(x) end

---@param x number
---@param ... number
---@return number
function min(x, ...) end

---@param x number
---@param ... number
---@return number
function max(x, ...) end

---`count` pseudo-random numbers between `min` and `max`. The same seed
---always gives the same numbers.
---@param min number
---@param max number
---@param count integer
---@param seed? integer Default: 42
---@return number[]
function rands(min, max, count, seed) end

---Look up `key` in a table of `{key, value}` pairs, interpolating linearly
---between neighbors and clamping outside the range.
---@param key number
---@param table number[][]
---@return number
function lookup(key, table) end

-- ---------------------------------------------------------------------------
-- Type checks and lists
-- ---------------------------------------------------------------------------

---@param v any
---@return boolean
function is_bool(v) end

---@param v any
---@return boolean
function is_num(v) end

---@param v any
---@return boolean
function is_str(v) end

---@param v any
---@return boolean
function is_table(v) end

---@param v any
---@return boolean
function is_list(v) end

---@param v any
---@return boolean
function is_func(v) end

---A new list with the elements of `a` followed by those of `b`.
---@generic T
---@param a T[]
---@param b T[]
---@return T[]
function concat(a, b) end

-- ---------------------------------------------------------------------------
-- Settings
-- ---------------------------------------------------------------------------

---Global settings, the counterparts of OpenSCAD's special variables.
---@class luacad.Settings
---@field fa number Minimum angle of a fragment, in degrees (`$fa`). Default: 12
---@field fs number Minimum size of a fragment (`$fs`). Default: 2
---@field fn number Fixed number of fragments; 0 uses `fa`/`fs` (`$fn`). Default: 0
---@field t number Animation step, 0 to 1 (`$t`). Default: 0
---@field vpr number[] Viewport rotation (`$vpr`).
---@field vpt number[] Viewport translation (`$vpt`).
---@field vpd number Viewport camera distance (`$vpd`).
---@field vpf number Viewport field of view (`$vpf`).
---@field children table (`$children`)
---@field preview boolean True when previewing rather than rendering (`$preview`).
settings = {}
