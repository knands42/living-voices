# AGENTS.md

Local-first roleplay chat app. Rust workspace: one shared lib plus two front-ends (ratatui TUI +
iced GUI), SQLite via `sqlx`, all LLMs local (Ollama / ComfyUI, OpenAI-compatible). Read
`docs/Flow.md` for the wiring map, `docs/design-guide.md` for UI/terminology rules, `README.md`
for the product overview.

## Commands

Everything goes through `just` (root `justfile`).

| Command | What it does |
| --- | --- |
| `just setup` | installs build deps + llvm-tools + `cargo-llvm-cov`, copies `config.toml` to `config-local.toml` |
| `just build` | `cargo build --workspace` (the root package is the lib only) |
| `just test` | `cargo test` (offline-safe, see Testing) |
| `just test-ignored` | pulls the required Ollama models (`test-models`), then `cargo test --test mod -- --ignored --test-threads=1` — LLM/ComfyUI tests need real servers, **must** stay single-threaded |
| `just lint` | `cargo fmt`, then `cargo clippy --fix` |
| `just run-debug` | builds, stages the gallery fixtures, deletes `*.db*`, then runs `target/debug/living_voices` |
| `just seed-gallery` | copies `tests/assets/adventures` into `comfyui/output/adventures`; no-ops when either side is missing |
| `just create-migration <name>` | `sqlx migrate add -r <name>` |
| `just db` / `just db-tables` / `just db-reset` | sqlite3 shell / list tables / delete `$DB` (default `living_voices.db`) |
| `just coverage` | `cargo llvm-cov`, ignoring `src/ui/`, `src/cli/`, `app.rs` |
| `just provision-status` | what `./llama`, `./comfyui`, `./provision` have, and the recipe for each gap |
| `just provision-llama` | fetch → extract → cmake build → install `llama/llama-server` |
| `cargo xtask llama [fetch\|extract\|build\|install]` | those steps themselves, in `xtask/`; `just provision-llama` is a one-line delegate |
| `just provision-llama-model` | download the GGUF into `llama/models` (same bytes fetched on first run) |
| `just provision-comfy` | `cargo xtask comfy install` (checkout at the pinned commit, unpack interpreter, venv from lock) then `cargo xtask comfy bundle`; models stay in `*-model-all` |
| `just provision-comfy-lock` | re-freeze the lock and attach a wheel sha256 per pin (`uv pip compile --generate-hashes`); installs use `--require-hashes`, so bump it when a version/commit/index moves |
| `cargo xtask comfy install` / `bundle` | the install steps / packing release artifacts into `provision/comfyui-<version>-<os>.tar.zst` + `.sha256` (no `.git`, no venv, no models) |
| `just provision` / `provision-clean` | install llama + ComfyUI / delete `./provision`, `./llama`, `./comfyui` |
| `just release` | `cargo xtask release`: release build, payload staging, then AppImage + checksum on Linux or zip + NSIS installer on Windows |
| `just release-clean` | delete `dist/` |

- `.githooks/pre-commit` runs `cargo fmt`, `git add -u`, then `cargo test` — staged formatting
  changes land in the commit.
- CI only runs `cargo test --locked` on pull requests.
- One `build.rs` exists: `apps/gui/build.rs`, and off Windows it does nothing. It embeds the exe
  icon and version info (`winresource`, `windows`-only build-dependency) so `cargo build` needs no
  other code generation step. Provisioning never runs from a build step, only from `cargo xtask` or
  the app at first run.
- Windows branding is generated, not hand-drawn: `assets/installer/make_branding.py` turns
  `assets/living-voices.png` into `assets/living-voices.ico` plus the installer's wizard/header
  bitmaps. Re-run it by hand when the icon or the palette changes; nothing rebuilds it.

## Layout

```
src/                        the lib: `cargo build` targets this package only
src/startup.rs              boot shared by both front-ends: config, store, app, gpu
apps/gui/src/main.rs        the GUI binary (`living_voices`; windows_subsystem on Windows release)
apps/cli/src/main.rs        the terminal binary (`living_voices_cli`, needs its console)
lib.rs, app.rs              lib root, AppContext / DefaultContext wiring
src/backend/domain/             pure types, no I/O (no sqlx, no reqwest)
src/backend/application/        managers + prompt builders + engines + document + galleries
  port/                         ChatPort / NarratorPort / PromptPort / ImagePort / MemoryDistillerPort / ActCloserPort
  context/prompts.rs            every LLM system prompt, as &str consts
  state.rs                      SharedState = Arc<RwLock<AppState>>
  engines.rs                    EnginesHandle: installs/keeps the local text + image servers
  document/                     adventure package export/import (json document + zipped assets)
  gallery/                      adventure/character image paths + shot numbering
src/backend/persistence/        one file per aggregate, raw sqlx queries
src/ai/integrations/            adapters: text/{chat,memory,narrator,open_api_client}, image/comfy_image
src/ui/                         iced GUI: main.rs (entry), app.rs (shell + router), pages/ (main_hub, builder, chat, setup)
src/cli/                        ratatui TUI: draw/ + events/
src/config/                     one file per TOML section: models, memory, director, setup,
                                plus settings.rs (the document) and handle.rs (live + shared)
src/provision/                  runtime engine provisioning: llama + comfy layout/fetch/extract,
                                system_check (GPU), entrypoint (start/install engines)
tests/                          mirrors src/, single binary entry tests/mod.rs
xtask/src/chain.rs              Step/Base/run_chain: the provisioning chain both engines share
xtask/src/provision/llama/      fetch → extract → build → install, one file per step
xtask/src/provision/comfy/      fetch source → python → venv → assert → pack
xtask/src/release/              stage() the payload once, then AppImage (unix) or zip+installer (windows)
```

Layering rules the code actually follows:

- **The UI calls managers only** (`MessageManager`, `AdventureManager`, `CharacterManager`, …);
  never `persistence` or `ai` directly.
- Domain depends on no other layer; persistence returns domain types; application orchestrates
  domain + persistence + ports.
- New LLM provider = new `impl` of an `application::port` trait in `src/ai/integrations/`. Trait
  methods return `impl Future<...> + Send` (RPITIT), not `#[async_trait]`.
- All prompt wording lives in `context/prompts.rs`; builders in `chat_context.rs` /
  `image_context.rs` only assemble consts plus character/message data. Never inline prompt text in
  managers or adapters.

## Conventions

- Edition 2024. Errors are `thiserror` enums per module (`CharacterManagerError`,
  `ContextBuilderError`, `PersistenceError`, `StateError`) with `#[from]` conversions.
- UI-facing copy and types say **adventure**, never "campaign" (`docs/design-guide.md`).
- Domain builders are consuming-chained: `Character::new(..).with_appearance(..)` (`None` by
  default, `with_*` sets `Some`).
- iced: the Elm shape. `Page` is the only navigation state, every change arrives as a
  `Message`, and `update` returns `(Task<Message>, Event)` — never block the UI thread. Each page
  in `src/ui/pages/` owns its own `State`, `Message` and lifecycle: `boot(deps) -> (Self, Task)`,
  `update(msg) -> (Task, Event)`, `view(&self)` (plus `subscription` where it ticks/streams).
  `Event` is how a page asks the shell for something (navigate, open builder/chat);
  `src/ui/app.rs` is the only place that routes it. A new page is a `mod`, a `Page` variant, a
  `Message` variant, and its `boot` call in `App::boot`.

## Code style: the code is the comment

**Prefer code that needs none.** A comment is a failure of naming before it is a courtesy: if a
line needs a note to say what it does, rename the variable, extract the helper, or flatten the
conditional until the note is redundant. `///` doc comments are no exception — avoid them for the
same reason, they are noise. This applies to the agent as much as to the user.

A comment is earned only by a **why** the code cannot carry, and then it stays short: an external
constraint (SQLite semantics, llama.cpp flags, an applied migration, a provider's HTTP shape), a
workaround with what breaks without it, or an invariant a reader could break while editing. Never
restate the next line, narrate a body step by step, keep dead code "for reference", or leave a
`TODO` where an issue belongs. Delete the comment and read the code again — if the meaning
survived, it was noise.

The one standing exception is the `// given` / `// when` / `// then` shape required in tests (see
Testing).

## Gotchas

- **The two front-ends are two packages under `apps/`, and `windows_subsystem` is per crate.**
  `living-voices-gui` builds `living_voices` with `windows_subsystem = "windows"` on Windows
  release, so it must never print to stdout there — a failure before the window opens is shown in a
  Win32 message box and written to `living-voices.log`; `living-voices-cli` builds
  `living_voices_cli`, a console binary that owns the ratatui loop. Adding frontend code means
  choosing the package; `living_voices --cli` refuses and names the other binary. Both binaries
  boot through `src/startup.rs`. Because the workspace root is also the lib package,
  `cargo build` builds *only* the lib — use `cargo build --workspace` (that is what `just build`
  does), and `cargo build -p living-voices-gui` when only the shipped binary is needed.
- **An applied migration is immutable.** sqlx compares checksums and refuses to run when one changes;
  `startup::prepare_database` turns that into `StartupError::StaleDatabase`, which tells the user the
  database predates this build and to delete it. Editing a migration means every existing database
  must be removed — including `~/.living-voices/living_voices.db` and any tester's. Add a new
  migration instead once people are running builds you care about.

- **A GUI callback must never block.** `update` returns `Task<Message>`, so every manager call goes
  through `Task::perform` and every stream through `Task::run`; blocking the event thread freezes
  the window and stops the frame clock.
- **The GUI competes for the card.** `iced` links `wgpu` by default, which is exactly the VRAM
  ComfyUI and llama.cpp want (an 8 GiB card is the target). Check the feature list before adding
  renderer work — neither `Cargo.toml` disables default features today.
- **Managers must write twice.** Every mutation updates SQLite *and* `SharedState`, patching both
  `adventure.characters` and `player` when the id matches — see `update_character` /
  `update_image_prompt_shared_state` in `character_manager.rs`. Missing the `player` branch desyncs
  the UI silently.
- **Never hold a DB connection across an LLM `.await`.** `create_character_image_prompt` does
  `drop(conn)` before `handle_prompt` and re-acquires after; SQLite pooling deadlocks otherwise.
- **Persistence uses runtime queries** (`sqlx::query(..).bind(..)`), not the `query!` macros, so the
  build needs no live database and no `.sqlx` cache.
- **Paths depend on the build profile** (`src/config/mod.rs`): debug resolves everything from the
  repo root (`CARGO_MANIFEST_DIR`) and reads `config-local.toml`; release uses
  `$LIVING_VOICES_HOME` or `$HOME/.living-voices` and reads `config.toml`. `Config::new` writes the
  repo's `config.toml` template to the config path when missing, and `just setup` copies
  `config.toml` → `config-local.toml` for debug. `Settings::load_with_override` layers TOML files
  key-by-key so an override only carries the keys it changes. The first-run gate writes its answer
  back into the profile's config file (`[setup] prompted_gate`, `[models.narrator] enabled`,
  `[models.image] enabled`); `--setup` opens the setup page again.
- **Three appearance layers, each owned by one field.** `appearance` is the authored identity, already
  shaped as an image fragment (face, hair, build, marks, art direction); `Character::render()` and
  the image prompts fall back to it through `current_body_or_default()` while nothing in the story
  has changed the body. The layers that age during play are `appearance_current_body` (`None` while
  the story has not changed the body, so it can never go stale), `appearance_current_outfit`
  (authored by the player, rewritten by played scenes) and `appearance_current_pose` (per beat).
  Never put clothing in the body layer or body in outfit/pose —
  `ContextBuilder::compose_character_image_prompt` concatenates them, so duplicates fight and the
  model blends the contradiction. A pose shot carries **no** framing clause: the pose decides the
  frame.
- **The release ships the engines, the home holds the state.** `llama-server` and the ComfyUI
  bundle ride inside the AppImage at `usr/lib/living-voices` (`AppRun` exports
  `LIVING_VOICES_ENGINES`); `provision::bundled` prefers an installed copy under `base_dir()`
  first, falling back to `provision::engines_dir()`. Anything the app writes — the `llama/models`
  download, `llama/llama-server.log`, the extracted `comfyui/` tree — resolves from `base_dir()`
  (or `config::base_dir()`), never from the engine dir: inside an image the engine dir is a
  read-only squashfs mount.
- **Image backend**: the graphs live in `ai/integrations/image/workflow.rs` and `Workflow` builds
  them, so `comfy_image.rs` only posts what it is given. `Workflow::get_workflow_prompt` picks the
  text-to-image graph by `SupportedModel` (`FluxQ8`, `FluxQ4`, `Qwen`); every shot is standalone at
  1024×1024. `ComfyImage` holds the `ConfigHandle`, reads the live image settings per call,
  resolves each adapter name under `ImageModel::loras_dir()` (`comfyui/models/loras`), and drops a
  missing file with a warning so the graph can chain `LoraLoaderModelOnly` onto the unet. Node ids
  are found by `class_type`, never assumed. Prompt wording is applied by
  `ContextBuilder::compose_character_image_prompt` (framing clauses in `context/prompts.rs`); only
  the shot's dimensions belong to the graph.
- **There is no reference chain.** Every shot is text-to-image at a square 1024; no `ShotReference`,
  no img2img, no `LoadImage` staging. The identity anchor only matters when a character has no
  adapter.
- **Adapters live on the character**, not the adventure, as `Lora { name, scale, kind }` where
  `kind` is `Text` or `Image`; `name` is a file in the engine's adapter dir
  (`ImageModel::loras_dir()` → `comfyui/models/loras`, `TextModel::loras_dir()` → `llama/loras`),
  never an absolute path. The builder calls `CharacterManager::stage_lora_adapter` to copy a
  picked file in under a short random name (or accept one already in the dir); the character row
  stores the `loras` JSON. `Adventure::loras()` feeds the chat engine spawn with text kinds only,
  deduped by `name`; `ComfyImage` forwards image kinds and skips missing files. A character with an
  image adapter keeps `appearance` and outfit verbatim — the manager skips the body/outfit LLM
  rewrite — and its identity text is left out of the image prompt (portrait may still use
  `appearance_current_body`). `lore` is private character text for chat, never an image layer.
- **Shots are numbered, never overwritten**: character shots are
  `adventures/{adventure_slug}/characters/{character_slug}/{character_slug}_{portrait|full_body|pose}_{n}`,
  the first of a framing `_0`; adventure gallery uses
  `adventures/{adventure_slug}/presentation/presentation_{n}` and
  `adventures/{adventure_slug}/locations/{scene_slug}/{scene_slug}_{n}`. ComfyUI appends its own
  `_00001_` counter after that prefix, so parse the number `CharacterGallery` / `AdventureGallery`
  wrote — don't compare filenames as text.

## UI data flow

`AppState` holds only the **ongoing adventure**: `current_adventure`, `current_session_id`,
`current_act`, `current_state`, `current_facts`, `player`. Not a general-purpose cache — no
builder/authoring data. `load_adventure`, `update_adventure`, `upsert_act` and the managers keep it
current, so reading it costs no I/O.

- **The builder** opens an adventure once (`builder::State::open` → `get_adventure`,
  `get_authored_acts`, `get_authored_state`, `get_authored_facts`, `get_authored_messages`) into a
  local `Draft`; sections edit that draft and only hit a manager on save/publish through the page's
  internal `Effect` enum.
- **The hub** loads adventure summaries/shelf through `AdventureManager`, covers through
  `AdventureGallery`/`CharacterGallery`, and exports/imports through `SchemaExporter` /
  `SchemaImporter`.
- **The chat page** opens with `AdventureManager::start_adventure`, which resolves/creates the
  session, seeds the first act, calls `load_adventure`, switches `ConfigHandle`'s text role, and
  ensures the engines with `Adventure::loras()`.
- **The UI never mutates navigation state directly.** A page returns `Event`
  (`Show`/`OpenBuilder`/`OpenChat`); `ui::app::App::dispatch` sets `self.page` and calls the target
  page's `open`/`update`.
- A new character is created immediately by `CharacterManager::create_draft`, which persists
  `Character::draft(adventure_id)` and returns it so the page never reads it back. Its name is
  `Character::PLACEHOLDER_NAME` until the player types one, and the builder's cast summary does not
  count a placeholder as a filled cast (`is_placeholder`).

## Testing

- Integration-style under `tests/`, mirroring `src/`, all pulled in from `tests/mod.rs`
  (`mod backend; mod ai;`). Unit tests inside `src/` are rare.
- `tests/backend/application/helper.rs` holds the shared fixtures: `setup_db()` creates a real temp
  SQLite file (`living_voices_memory_test_<uuid>.db` in the crate root), runs migrations on a first
  pool, then returns `(pool, TempDb)` with a fresh pool for the test; `TempDb` deletes the file
  plus `-wal`/`-shm` on drop. It also holds `StubChat`, `StubImage` and the seed/start helpers.
  `tests/backend/persistence/helper.rs` holds the DB-level seed helpers (`seed_adventure`,
  `seed_act`, `seed_message`). Copy that pattern, don't invent one.
- Anything needing a live model is `#[ignore = "requires a running Ollama server"]` (or ComfyUI), so
  plain `cargo test` needs no servers. Those hit real `:11434/v1` / `:8188` and share DB files, hence
  `--test-threads=1`.
- Tests are commented `// given` / `// when` / `// then` blocks — keep that shape.
- Extend an existing test rather than adding one per field: a test should read as one clear story in
  the IDE tree, so prefer fewer, broader, readable tests over a new test for every new entry.

## Working preference: teach, don't hand over

**Default mode is teaching.** Unless the user explicitly asks for finished code ("just write it",
"give me the code", "do it for me", "stop guiding", "implement it"), do not dump complete
implementations: explain the approach, name the parts and how they connect, point at where the code
goes and what it must do, then let the user write it and review what they wrote. Boilerplate,
scaffolding, config and **tests** are fine to write outright — the learning value is in the feature
logic, not the glue.

### Teaching shape: pick the architecture, show the flow

They are already a developer. Abstract prose about "separating concerns" teaches nothing; a concrete
architecture they can implement teaches everything. Do not describe the idea — **choose the structure
and trace the flow through it**, using the real types and call paths:

1. **Name the architecture and why** (one or two sentences, with the constraint that forces it).
2. **The parts**, as they would appear in code: structs, traits, functions, signatures.
3. **The flow**, entry point to effect, naming which piece owns what.
4. **Where the code goes** (file, module, layer) and what each piece must guarantee.

The register expected:

- `SharedState`: not "share data between the UI and managers" but *"a single `Arc<RwLock<AppState>>`,
  because cloning the `Arc` gives every holder a handle to the same allocation: the UI holds a
  manager, the manager holds the shared state, and a mutation through any path is visible to all —
  the lock makes that sharing safe, the clone is cheap."*
- A manual llama.cpp build pipeline: not "write a build script" but *"a `Step` struct holding the
  command plus its failure policy, and `run_pipeline(steps: &[Step], on_event: impl Fn(Progress))`
  iterating the steps and calling back per update — the callback is the seam that lets the CLI print
  and the UI render without the pipeline knowing either exists."*

Rule of thumb: if the answer could be pasted into a README without losing anything, it is too
abstract. Give the skeleton they can type in, plus why each seam exists.

### Where the user is strong and where not

- **iced UI: new to it.** They came from Slint for better text handling, so explain the Elm shape
  rather than the widgets: `State` + `Message` + `update -> Task` + `view`, and that a view is a
  plain function returning `Element`, not a retained widget tree. When async is involved, show the
  `Task::perform` / `Task::run(stream)` seam — they expect a callback-and-progress pattern from the
  Slint days. Small page in isolation beats a full-layout dump; do not assume they can read a
  builder chain at a glance.
- **Rust: comfortable.** No need to explain ownership, `Result` or traits. But when a change touches
  performance, memory or concurrency, surface the tradeoff and why the shape is cheaper — stack vs
  heap, clone vs borrow, `Arc`/`RwLock` contention, a lock or pooled connection held across an
  `.await` (see gotchas), N+1 queries, needless `String`. Only when it fits the change.

Otherwise: default to teaching, stay concise, and when a request is ambiguous (e.g. "can you
improve my code" with no "just do it"), teach the shape of the fix instead of rewriting their files.
Reviewing what breaks beats replacing their code.
