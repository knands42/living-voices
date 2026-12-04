<p align="center">
  <img src="assets/living-voices.png" alt="Living Voices icon" width="140" height="140">
</p>

<h1 align="center">Living Voices</h1>

<p align="center">
  <strong>Local-first roleplay chat.</strong><br>
  Characters with a voice and a memory, a Narrator that moves the world, all running on your machine.
</p>

<p align="center">
  Rust · ratatui (TUI) · iced (desktop) · SQLite · llama.cpp / Ollama · ComfyUI
</p>

---

## What it does

- **Roleplay chat** — solo or group conversations with AI characters, each with a persistent persona
  (voice, goals, what they will reveal) and memory.
- **Narrator** — a third actor that watches the conversation and interrupts with events when the
  story needs a push ("a guard rounds the corner…").
- **Scene images (under development)** — a local image model renders character portraits and the
  current situation, giving the story a visual heartbeat.
- **Time and world** — a story clock, locations, facts and scene state that survive between turns.
- **Offline by design** — no cloud providers. Models run locally; the database is a single SQLite
  file.

## Status

> **Early stage.** Image generation is still under development: the ComfyUI pipeline, prompt
> composition and shot workflows are changing, so expect rough edges around portraits and scenes.

| Area                       | State                        |
| -------------------------- | ---------------------------- |
| Chat, narrator, memory     | Working                      |
| Desktop UI (iced)          | Active front-end             |
| Terminal UI (ratatui)      | Incomplete, usable           |
| Image generation (ComfyUI) | **Under development**        |
| Packaging (`just release`) | AppImage plus engine payload |

The codebase is documented in [`docs/`](docs/): [`Flow.md`](docs/Flow.md) maps the wiring,
[`design-guide.md`](docs/design-guide.md) holds the UI and terminology rules, and
[`Roadmap.md`](docs/Roadmap.md) tracks what comes next.

## Preview

<p align="center">
  <img src="docs/preview/desktop-main-hub-preview.png" alt="Main hub" height="320">
  <img src="docs/preview/desktop-chat-preview.png" alt="Chat" height="320">
</p>

<p align="center"><em>Desktop (iced): the hub and a chat in progress</em></p>

<p align="center">
  <img src="docs/preview/terminal-chat-preview.png" alt="Terminal chat" height="320">
</p>

<p align="center"><em>Terminal front-end (ratatui) — incomplete</em></p>

## Download the app

Go to the [releases page]: https://github.com/knands42/living-voices/releases and get the latest version of the app.

## Architecture

Everything runs locally. The app is a Rust binary with two front-ends over a shared core, plus
SQLite for persistence.

```
┌───────────────────────────────┐
│  UI                           │
│  ratatui (TUI) · iced (GUI)   │
└───────────────┬───────────────┘
                │ state + messages
┌───────────────┴───────────────┐
│  Core (Rust)                  │
│  managers & domain            │
│  adventure_manager · adventure│
│  character_manager · character│
│  memory_manager ·    narrator │
└──────┬─────────────────┬──────┘
       │                 │
┌──────┴──────┐   ┌──────┴──────┐
│  SQLite     │   │ Local LLMs  │
│ (sqlx)      │   │ llama.cpp / │
│ adventures, │   │ Ollama +    │
│ characters, │   │ image model │
│ messages,   │   └─────────────┘
│ memory      │
└─────────────┘
```

Each model has one job:

| Job          | Model             | Responsibility                                                                                                                  |
|--------------|-------------------|---------------------------------------------------------------------------------------------------------------------------------|
| **Chat**     | main LLM          | Generates character responses from a character's persona/memory plus the recent conversation.                                   |
| **Narrator** | main LLM          | Watches the flow and decides *when* to interrupt with an event.                                                                 |
| **Memory**   | small LLM         | Extracts facts into an append-only memory store and compresses older context so the chat LLM only sees clean, prepared context. |
| **Image**    | local image model | Generates character portraits and scene snapshots.                                                                              |


## Getting started (development guide)

### Prerequisites

Manually install the binaries below:
- Rust (stable)
  - on linux: `sudo pacman -S rustup && rustup default stable`
  - on windows: `rustup default stable-x86_64-pc-windows-msvc`
- `just` cli
- `scoop` (windows only)

Then install the rest with:
```bash
just setup
```

### Build and test

```bash
just build
just test
```

### Provision the engines

```bash
just provision              # llama-server + the ComfyUI bundle
just provision-llama-model  # roleplay and memory GGUFs
just provision-status       # what is present and what is still missing
```

Image, video and audio models download when the app's setup page runs for the first time.
`just provision-clean` removes `./provision`, `./llama` and `./comfyui` if you want a clean slate.

On Windows only `just provision-llama` is supported: ComfyUI provisioning unpacks a POSIX CPython
(`comfyui/python/bin/python3`), so run ComfyUI yourself and point `config.toml` at it.

### Run

```bash
just run-debug
```

First launch opens the setup page. Leave the media engine off unless you have the VRAM for it; the
story works without generated art.

1. Create a character, or start from a seeded world.
2. Open a conversation — solo or a group scene.
3. Write a turn using the syntax below.

| Write                       | Means                                | Who sees it      |
|-----------------------------|--------------------------------------|------------------|
| `"spoken words"`            | speech                               | everyone present |
| `*physical action*`         | action (third person, present tense) | everyone present |
| `((private thought))`       | thought                              | no one           |
| `(whisper to <name>) "..."` | whisper                              | only that char   |

## Packaging

```bash
just release        # AppImage + engine payload under dist/
just release-clean  # delete dist/
```

`just release` builds the release binary, stages the AppImage, `llama/llama-server` and the ComfyUI
bundle, then writes a versioned tarball with an install script. At runtime everything writable lives
under `~/.living-voices` (override with `LIVING_VOICES_HOME`): models, database, config and outputs.
The AppImage itself stays read-only.

## Advanced

```bash
just comfy-start    # run ComfyUI standalone
just comfy-wait     # wait until it answers
just comfy-down     # stop it
just chat-test      # one chat round-trip against the running text engine
just db             # sqlite3 shell
just db-tables
just db-reset
```

Model-backed tests are kept out of the default suite: `just test-models` pulls the Ollama models,
`just test-ignored` runs the ignored tests single-threaded.

## Non-goals

No long-form novel editing, no RPG rules engine, no cloud dependency. The chat is the goal, and it
runs on your machine only. Mobile might come later, but there are no plans.

## AI usage in this project

No vibecoding: any bug this project has is my fault. AI is used deliberately for:

- Getting unstuck on specific implementations (still learning Rust)
- Troubleshooting the UI wiring and state management on both front-ends
- Writing and improving tests
- UI layouts (iced and ratatui are fun, but make me feel like a trainee again)
- Boilerplate, especially the AI integrations
