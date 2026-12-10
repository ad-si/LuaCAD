.PHONY: help
help: makefile
	@tail -n +4 makefile | grep ".PHONY"


.PHONY: format
format:
	cargo clippy --fix --allow-dirty
	cargo fmt
	# nix fmt  # TODO: Reactivate when it's faster


.PHONY: lint
lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- --deny warnings


.PHONY: lint-lua
lint-lua:
	cargo run --package luacad -- lint examples/


# Regenerate the lua-language-server definitions of the `bosl` table from
# LuaCAD's parameter lists and the doc comments of a BOSL2 checkout.
# `cargo test` fails when they are out of date with the code.
BOSL2 ?= $(HOME)/Documents/OpenSCAD/libraries/BOSL2
.PHONY: lua-types
lua-types:
	@test -f "$(BOSL2)/std.scad" \
		|| (echo "No BOSL2 checkout at $(BOSL2): pass BOSL2=<dir>" && exit 1)
	cargo run --package luacad --example gen_lua_types -- "$(BOSL2)"


.PHONY: test-units
test-units:
	cargo test --lib --bins -- --show-output
	@echo "✅ All unit tests passed!\n\n"


.PHONY: build
build:
	cargo build


.PHONY: test
test:
	cargo test


# Regenerate the rasterized and path-traced image next to every example's
# entry point (literal_openscad has none: it only emits OpenSCAD code).
#
# They are stored as WebP: a path-traced PNG is a megabyte of sampling noise
# that changes on every render, and at quality 90 the WebP is a tenth of that
# with no visible difference, so a release stops adding 20 MB of images to the
# repository. `luacad render` writes PNG, so `cwebp` (libwebp) converts.
.PHONY: example-images
example-images:
	@command -v cwebp > /dev/null \
		|| (echo "No cwebp on this shell: run \`nix develop\`," \
			"or install libwebp" && exit 1)
	cargo build --package luacad --release
	@for entry in examples/*/*.lua examples/*/*.scad; do \
		case $$entry in examples/literal_openscad/*) continue;; esac; \
		base=$${entry%.*}; \
		for suffix in "" _raytraced; do \
			case $$suffix in _raytraced) flag=--raytrace;; *) flag=;; esac; \
			echo "→ $$base$$suffix.webp"; \
			target/release/luacad render $$flag "$$entry" "$$base$$suffix.png" \
				&& cwebp -quiet -q 90 -m 6 "$$base$$suffix.png" \
					-o "$$base$$suffix.webp" \
				|| exit 1; \
			rm -f "$$base$$suffix.png"; \
		done; \
	done


# Regenerates website/examples.html — every example's source, the OpenSCAD it
# exports to and a preview — from the examples themselves. The page is checked
# in because GitHub Pages deploys `website/` as it stands, so it has to be
# rebuilt whenever an example changes.
.PHONY: website-examples
website-examples:
	@command -v lua > /dev/null \
		|| (echo "No lua interpreter on this shell" && exit 1)
	cargo build --package luacad --release
	cd website-src \
		&& LUACAD=../target/release/luacad lua build_examples.lua


# The browser build behind https://luacad.ad-si.com/playground, which is two
# WebAssembly modules: the engine, which needs Manifold's C++ and therefore
# Emscripten, and the viewer, which needs wgpu and therefore wasm-bindgen.
.PHONY: wasm
wasm: wasm-engine wasm-viewer playground-fonts


# The fonts the playground offers to text(): a browser has no system fonts
# the engine can read, so the worker fetches these from the site and hands
# them over. Liberation is what OpenSCAD itself bundles and the stand-in for
# Arial, Times New Roman and Courier New; DejaVu is the default on most Linux
# desktops, so scripts written there tend to name it.
#
# Downloaded rather than checked in, like the wasm modules next to them, and
# pinned by checksum so a changed upstream archive fails the build instead
# of silently changing the site.
FONTS_DIR = website/playground/fonts
FONTS_CACHE = target/playground-fonts
LIBERATION = liberation-fonts-ttf-2.1.5
LIBERATION_URL = https://github.com/liberationfonts/liberation-fonts/files/7261482/$(LIBERATION).tar.gz
LIBERATION_SHA256 = 7191c669bf38899f73a2094ed00f7b800553364f90e2637010a69c0e268f25d0
DEJAVU = dejavu-fonts-ttf-2.37
DEJAVU_URL = https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/$(DEJAVU).tar.bz2
DEJAVU_SHA256 = fa9ca4d13871dd122f61258a80d01751d603b4d3ee14095d65453b4e846e17d7
LIBERATION_FACES = $(foreach family,Sans Serif Mono,\
	$(foreach style,Regular Bold Italic BoldItalic,Liberation$(family)-$(style).ttf))
DEJAVU_FACES = $(foreach family,Sans Serif,\
	DejaVu$(family).ttf DejaVu$(family)-Bold.ttf) \
	DejaVuSans-Oblique.ttf DejaVuSans-BoldOblique.ttf \
	DejaVuSerif-Italic.ttf DejaVuSerif-BoldItalic.ttf \
	DejaVuSansMono.ttf DejaVuSansMono-Bold.ttf \
	DejaVuSansMono-Oblique.ttf DejaVuSansMono-BoldOblique.ttf

.PHONY: playground-fonts
playground-fonts: $(FONTS_DIR)/LiberationSans-Regular.ttf \
	$(FONTS_DIR)/DejaVuSans.ttf

$(FONTS_DIR)/LiberationSans-Regular.ttf:
	mkdir -p $(FONTS_CACHE) $(FONTS_DIR)
	curl -fsSL -o $(FONTS_CACHE)/$(LIBERATION).tar.gz $(LIBERATION_URL)
	echo "$(LIBERATION_SHA256)  $(FONTS_CACHE)/$(LIBERATION).tar.gz" \
		| shasum -a 256 -c -
	tar -xzf $(FONTS_CACHE)/$(LIBERATION).tar.gz -C $(FONTS_CACHE)
	cp $(addprefix $(FONTS_CACHE)/$(LIBERATION)/,$(LIBERATION_FACES)) \
		$(FONTS_DIR)/
	cp $(FONTS_CACHE)/$(LIBERATION)/LICENSE $(FONTS_DIR)/LICENSE-Liberation

$(FONTS_DIR)/DejaVuSans.ttf:
	mkdir -p $(FONTS_CACHE) $(FONTS_DIR)
	curl -fsSL -o $(FONTS_CACHE)/$(DEJAVU).tar.bz2 $(DEJAVU_URL)
	echo "$(DEJAVU_SHA256)  $(FONTS_CACHE)/$(DEJAVU).tar.bz2" \
		| shasum -a 256 -c -
	tar -xjf $(FONTS_CACHE)/$(DEJAVU).tar.bz2 -C $(FONTS_CACHE)
	cp $(addprefix $(FONTS_CACHE)/$(DEJAVU)/ttf/,$(DEJAVU_FACES)) \
		$(FONTS_DIR)/
	cp $(FONTS_CACHE)/$(DEJAVU)/LICENSE $(FONTS_DIR)/LICENSE-DejaVu


# Lua and Manifold, run in the playground's worker.
#
# Needs Emscripten on the shell: `nix develop` provides it, as does sourcing
# an emsdk's `emsdk_env.sh`. The per-target compiler variables are set because
# a `CC` inherited from the environment — a Nix dev shell sets one, for
# instance — otherwise wins over the `emcc` the `cc` crate would pick for this
# target on its own.
.PHONY: wasm-engine
wasm-engine:
	@command -v emcc > /dev/null \
		|| (echo "No emcc on this shell: run \`nix develop\`," \
			"or source <emsdk>/emsdk_env.sh" && exit 1)
	CC_wasm32_unknown_emscripten=emcc \
	CXX_wasm32_unknown_emscripten=em++ \
	AR_wasm32_unknown_emscripten=emar \
		cargo build --package luacad-wasm --release \
			--target wasm32-unknown-emscripten
	cp target/wasm32-unknown-emscripten/release/luacad-wasm.js \
		target/wasm32-unknown-emscripten/release/luacad_wasm.wasm \
		website/playground/


# WebCSG on wgpu, run on the page itself: the same preview the studio draws.
#
# The `wasm-bindgen` CLI has to be the exact version of the crate the module
# was built against — a mismatch produces glue that does not fit the module —
# so the build checks it instead of failing in the browser.
WASM_BINDGEN_VERSION = $(shell awk '/^name = "wasm-bindgen"$$/ { found = 1 } \
	found && /^version = / { gsub(/[",]/, ""); print $$3; exit }' Cargo.lock)

.PHONY: wasm-viewer
wasm-viewer:
	@command -v wasm-bindgen > /dev/null \
		|| (echo "No wasm-bindgen on this shell: run \`nix develop\`, or" \
			"\`cargo install wasm-bindgen-cli --version" \
			"$(WASM_BINDGEN_VERSION)\`" && exit 1)
	@have=$$(wasm-bindgen --version | cut -d' ' -f2); \
		[ "$$have" = "$(WASM_BINDGEN_VERSION)" ] \
		|| (echo "wasm-bindgen $$have on this shell, but the viewer is" \
			"built against $(WASM_BINDGEN_VERSION)" && exit 1)
	cargo build --package luacad-viewer --profile wasm-release \
		--target wasm32-unknown-unknown
	wasm-bindgen --target web --no-typescript \
		--out-dir website/playground/viewer \
		target/wasm32-unknown-unknown/wasm-release/luacad_viewer.wasm


# An activated emsdk puts its own root on `PATH`, and that root holds a
# `node` *directory* — which shadows the real interpreter and fails with
# "Permission denied". Emscripten names the node it installed in
# `EMSDK_NODE`, so prefer that whenever it is set.
NODE ?= $(if $(EMSDK_NODE),$(EMSDK_NODE),node)

.PHONY: test-wasm
test-wasm: wasm
	$(NODE) crates/luacad-wasm/smoke_test.mjs website/playground


# Serves the website exactly as GitHub Pages does, so the playground can be
# tried out locally. The wasm module needs a real HTTP server; opening the
# file directly does not work.
#
# Bound to the loopback address rather than to every interface, because that
# is what the banner python prints then says. Its default banner offers
# `http://[::]:8000/`, and that origin is not a secure context — WebGPU is
# not exposed there, so the playground would report having no GPU to draw on.
.PHONY: serve-website
serve-website: wasm
	@echo "→ http://localhost:8000/playground/"
	cd website && python3 -m http.server 8000 --bind 127.0.0.1


.PHONY: run
run:
	cargo run --package luacad-studio


.PHONY: dev
dev:
	watchexec --restart --exts rs,toml -- cargo run --package luacad-studio


.PHONY: package
package:
	cargo package --workspace


.PHONY: release
release:
	@echo '1. `cai changelog <first-commit-hash>`, then give the'
	@echo '   `## Unreleased` heading its version and date, as in'
	@echo '   `## 2026-08-22 - 1.2.0`.'
	@echo '2. Bump the version in the root `Cargo.toml`: `workspace.package`'
	@echo '   and every entry of `workspace.dependencies`. No member manifest'
	@echo '   names a version, so those are all of them. A `cargo check`'
	@echo '   writes the new versions into `Cargo.lock`.'
	@echo '3. Regenerate what is derived from the sources, in case a change'
	@echo '   since the last release did not:'
	@echo '     make example-images    # the images next to every example'
	@echo '     make website-examples  # website/examples.html'
	@echo '4. `git add -u && git commit -m "Release <version>"`'
	@echo '5. Check CI is green on main — the `package` job verifies every'
	@echo '   crate builds from its tarball. `make package` does the same'
	@echo '   locally, but reuses cached builds of the local registry and can'
	@echo '   pass or fail against stale artifacts; trust CI over it.'
	@echo '6. Publish in dependency order — each must be live on crates.io'
	@echo '   before the next one can resolve it:'
	@echo '     cargo publish -p luacad-manifold-sys'
	@echo '     cargo publish -p luacad-prime-core'
	@echo '     cargo publish -p luacad-scad-syntax'
	@echo '     cargo publish -p luacad-scad-ir'
	@echo '     cargo publish -p luacad-scad-eval'
	@echo '     cargo publish -p luacad'
	@echo '     cargo publish -p luacad-preview'
	@echo '     cargo publish -p luacad-studio'
	@echo '7. Push a `v*` tag, or create the release at' \
		'https://github.com/ad-si/LuaCAD/releases/new'
	@echo '   The `release` job attaches the binaries of every platform and'
	@echo '   their checksums; a bare tag gets a draft release to publish.'
	@echo '8. Point the Homebrew tap at the new release:'
	@echo '   https://github.com/ad-si/homebrew-tap'
	@echo '   `brew install ad-si/tap/luacad` hands out the prebuilt binaries'
	@echo '   attached in step 7, so the formula needs their new URLs and the'
	@echo '   checksums from the `SHA256SUMS.txt` next to them.'
	@echo -e \
		"9. Announce release on \n" \
		"   - https://x.com \n" \
		"   - https://bsky.app \n" \
		"   - https://this-week-in-rust.org \n" \
		"   - https://news.ycombinator.com \n" \
		"   - https://lobste.rs \n" \
		"   - Reddit \n" \
		"     - https://reddit.com/r/rust \n"


.PHONY: install
install:
	cargo install --path crates/luacad
	cargo install --path crates/luacad-studio
