# Living Voices

A local-first roleplay chat app built in **Rust**, with a terminal UI (ratatui) and a desktop UI (iced). Create
characters and a world, then talk with them — with a Narrator that steers events in the background.

## What it does

- **Roleplay chat** — solo or group conversations with AI characters, each with a persistent persona (voice, goals, what
  they'll reveal) and memory.
- **Narrator** — a third actor that watches the conversation and interrupts with events when the story needs a push ("a
  guard rounds the corner…").
- **Scene images** — a local image model occasionally renders the current situation, giving a visual heartbeat to the
  story.
- **Time & world** — a story clock and location changes.

## Preview

### Desktop version

#### Main Hub
![Preview Desktop Version](docs/preview/desktop-main-hub-preview.png)

#### Chat
![Preview Desktop Version](docs/preview/desktop-chat-preview.png)

### Terminal incomplete version

![Preview Terminal Version](docs/preview/terminal-chat-preview.png)

> **NOTE:** The desktop UI is being rebuilt on iced; preview soon

## Architecture

Everything runs locally. The app is a Rust binary with two front-ends over a
shared core, and SQLite for persistence.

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
│ (sqlx)      │   │ (Ollama) +  │
│ adventures, │   │ image model │
│ characters, │   └─────────────┘
│ messages,   │
│ memory      │
└─────────────┘
```

Each model has one job:

| Job          | Model             | Responsibility                                                                                                                  |
|--------------|-------------------|---------------------------------------------------------------------------------------------------------------------------------|
| **Chat**     | main LLM          | Generates character responses from a character's persona/memory plus the recent conversation.                                   |
| **Narrator** | main LLM          | Watches the flow and decides *when* to interrupt with an event.                                                                 |
| **Memory**   | small LLM         | Extracts facts into an append-only memory store and compresses older context so the chat LLM only sees clean, prepared context. |
| **Image**    | local image model | Generates character portraits / scene snapshots.                                                                                |

## Getting started

### Prerequisites

- Rust (stable)
- `just` command line for running tasks
- `python 3.12` to setup comfy for image/audio/video generation (newer versions might break some audio models)

### Install test coverage dependencies

```bash
just dev-requirements
```

### Provision the text engine (llama.cpp)

```bash
just provision       # build the engine into ./llama/llama-server and download the GGUF into ./llama/models
```

### Provision ComfyUI (image / video / audio engine)

```bash
provision-comfy   # pinned ComfyUI v0.44.1 + its own CPython + locked deps into a tarball, release ready
```

### Execute the App

First it will prompt a setup page on the iced desktop app for the initial setup, choose to enable media-engine
(`comfyui`)
only if more then 8GB of VRAM.

```bash
just run-debug
```

1. Create a character (name and short description → persona), or load one from a world.
2. Start a conversation — solo, or a group scene.
3. Talk using standard TTRPG message formatting:

| Write                       | Means                                | Who sees it         |
|-----------------------------|--------------------------------------|---------------------|
| `"spoken words"`            | speech                               | everyone present    |
| `*physical action*`         | action (third person, present tense) | everyone present    |
| `((private thought))`       | thought                              | no one              |
| `(whisper to <name>) "..."` | whisper                              | only that character |

## Advanced Steps

### Load Comfy UI - standalone

```shell
just comfy-up
# or
COMFY_EXTRA=--lowvram just comfy-up
```

### Load image models

```shell
just image-models-all
```

### Load video models

```shell
just video-model-all
```

### Load Audio models

```shell
just audio-model-all
```

## Non-goals

No long-form novel editing, no RPG rules engine, no cloud dependency. The chat is the final goal, and it runs on your
machine only.
Maybe later, mobile support, but no plans.

## AI usage in this project

No vibecoding, any bug this project has, it's entirely my fault. AI is used deliberately for:

- Getting unstuck on specific implementations (still learning Rust)
- Troubleshooting (tons of UI wiring and state management on both GUIs)
- Writing/Improving tests
- UI layouts (I like iced and Ratatui, but damn I fell like a trainee once again when coding on them)
- Boilerplate (specially AI integrations)

## Status

Early stage with some [`docs`](docs/) available.