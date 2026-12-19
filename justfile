# -------------------- requirements -------------------- #
export VULKAN_SDK := if os() == "windows" { env_var_or_default("SCOOP", home_directory() / "scoop") / "apps/vulkan/current" } else { env_var_or_default("VULKAN_SDK", "") }
requirements_windows := "scoop install vulkan cmake nsis"
requirements_linux := "sudo pacman -S --needed vulkan-headers spirv-headers shaderc cmake base-devel gcc"

install-requirements:
    {{ if os() == "windows" { requirements_windows } else { requirements_linux } }}

setup: install-requirements
    rustup component add llvm-tools-preview
    cargo install cargo-llvm-cov
    cp config.toml config-local.toml

build:
    cargo build --workspace

lint:
    cargo fmt
    cargo clippy --fix

test:
    cargo test

# The ignored tests talk to Ollama on 11434, not to the engines this app spawns
test-models:
    ollama list | grep -q '^llama3.1:8b' || ollama pull llama3.1:8b
    ollama list | grep -q '^hf.co/bartowski/Llama-3.1-8B-Stheno-v3.4-GGUF:Q5_K_M' || ollama pull hf.co/bartowski/Llama-3.1-8B-Stheno-v3.4-GGUF:Q5_K_M
    ollama list | grep -q '^L3-8B-Stheno-v3.2-Q5_K_M' || ollama cp hf.co/bartowski/Llama-3.1-8B-Stheno-v3.4-GGUF:Q5_K_M L3-8B-Stheno-v3.2-Q5_K_M
    ollama list | grep -q '^hf.co/sennaLLMLearner/qwen2.5-7b-memory-distiller:Q4_K_M' || ollama pull hf.co/sennaLLMLearner/qwen2.5-7b-memory-distiller:Q4_K_M

test-ignored: test-models
    cargo test --test mod -- --ignored --test-threads=1

run-debug: build seed-gallery
    rm *.db* | true
    RUST_LOG=${RUST_LOG:-debug,winit=off,tracing=off,cosmic_text=warn} ./target/debug/living_voices

# -------------------- gallery fixtures -------------------- #
comfy_output := comfy_runtime / "output"
gallery_assets := "tests/assets/adventures"

# Mirror the fixtures into the engine's output dir without wiping it: shots the app
# generated are numbered apart from the fixtures, so copying over them keeps the art
# and only the retired lore/ banner has to go.
seed-gallery:
    @if test -d {{ comfy_output }} && test -d {{ gallery_assets }}; then \
        mkdir -p {{ comfy_output }}/adventures && \
        rm -rf {{ comfy_output }}/adventures/* && \
        cp -r {{ gallery_assets }}/. {{ comfy_output }}/adventures/; \
    fi

run-release:
    cargo build --release --workspace
    ./target/release/living_voices

run-cli:
    cargo run -p living-voices-cli

create-migration name:
    sqlx migrate add -r {{ name }}

# -------------------- database -------------------- #
db := env("DB", "living_voices.db")

db:
    sqlite3 {{ db }}

db-tables:
    sqlite3 {{ db }} ".tables"

db-reset:
    rm -f {{ db }} {{ db }}-wal {{ db }}-shm
    @echo "removed {{ db }}"

# -------------------- coverage -------------------- #
cov_ignore := '(src/ui/|src/cli/|app\.rs)'

coverage:
    cargo llvm-cov --summary-only --ignore-filename-regex '{{ cov_ignore }}'

coverage-html:
    cargo llvm-cov --html --open --ignore-filename-regex '{{ cov_ignore }}'

coverage-all:
    cargo llvm-cov --ignore-filename-regex '{{ cov_ignore }}' -- --include-ignored

# -------------------- provisioning -------------------- #
# Build caches live under ./provision; installed engine components under ./engines
provision_dir := "provision"

llama_runtime := "engines/text/llama-v0.9.0"
llama_runtime_bin := llama_runtime / "llama-server"
model_dir := llama_runtime / "models"
model_roleplay_url := env("MODEL_ROLEPLAY_URL", "https://huggingface.co/bartowski/L3-8B-Stheno-v3.2-GGUF/resolve/main/L3-8B-Stheno-v3.2-Q5_K_M.gguf")
model_roleplay_name := "L3-8B-Stheno-v3.2-Q5_K_M.gguf"
model_memory_url := env("MODEL_MEMORY_URL", "https://huggingface.co/sennaLLMLearner/qwen2.5-7b-memory-distiller/resolve/main/qwen2.5-7b-memory-distiller.Q4_K_M.gguf")
model_memory_name := "qwen2.5-7b-memory-distiller.Q4_K_M.gguf"

comfy_torch_index := env("COMFY_TORCH_INDEX", "https://download.pytorch.org/whl/cu130")
comfy_python_minor := env("COMFY_PYTHON_MINOR", "3.12")

comfy_runtime := if os() == "windows" { "engines/media/comfyui-v0.44.1-windows" } else { "engines/media/comfyui-v0.44.1-linux" }
comfy_main := comfy_runtime / "main.py"
comfy_ws := comfy_runtime
comfy_python := if os() == "windows" { comfy_runtime / "python" / "python.exe" } else { comfy_runtime / "python" / "bin" / "python3" }
comfy_venv := comfy_runtime / "venv"
comfy_venv_bin := if os() == "windows" { comfy_venv / "Scripts" } else { comfy_venv / "bin" }
comfy_venv_pip := if os() == "windows" { comfy_venv_bin / "pip.exe" } else { comfy_venv_bin / "pip" }
comfy_venv_uv := if os() == "windows" { comfy_venv_bin / "uv.exe" } else { comfy_venv_bin / "uv" }
comfy_bin := if os() == "windows" { comfy_venv_bin / "comfy.exe" } else { comfy_venv_bin / "comfy" }
comfy_venv_python := justfile_directory() / comfy_venv_bin / if os() == "windows" { "python.exe" } else { "python" }
comfy_lock := if os() == "windows" { "comfy-requirements-windows.lock" } else { "comfy-requirements-linux.lock" }
comfy_bundle_name := if os() == "windows" { "comfyui-v0.44.1-windows.tar.zst" } else { "comfyui-v0.44.1-linux.tar.zst" }
comfy_bundle := provision_dir / comfy_bundle_name
comfy_lock_pins := provision_dir / "comfy-pins.txt"
comfy_runtime_lock := comfy_runtime / comfy_lock
comfy_log_file := "comfy_ui.log"
comfy_log := comfy_runtime / comfy_log_file
comfy_host := "127.0.0.1"
comfy_port := "8188"
comfy_url := "http://" + comfy_host + ":" + comfy_port

# What the tree already has and what is still missing
provision-status:
    @echo "runtime dir: $(pwd)"
    @test -x {{ llama_runtime_bin }} && echo "  llama-server: ok" || echo "  llama-server: missing -> just provision-llama-install"
    @test -f {{ model_dir }}/{{ model_roleplay_name }} && echo "  roleplay model: ok" || echo "  roleplay model: missing -> just provision-llama-model"
    @test -f {{ model_dir }}/{{ model_memory_name }} && echo "  memory model: ok" || echo "  memory model: missing -> just provision-llama-model"
    @test -f {{ comfy_main }} && echo "  ComfyUI:      ok" || echo "  ComfyUI:      missing -> just provision-comfy"
    @test -x {{ comfy_python }} && echo "  comfy python: ok ($({{ comfy_python }} --version))" || echo "  comfy python: missing -> just provision-comfy"
    @test -x "{{ comfy_venv_python }}" && echo "  comfy venv:   ok" || echo "  comfy venv:   missing -> just provision-comfy"
    @if [ -x "{{ comfy_venv_python }}" ] && ! grep -qE 'engines[\\/]media' {{ comfy_venv }}/pyvenv.cfg 2>/dev/null; then echo "  comfy venv:   built from the host python -> just provision-clean && just provision-comfy"; fi
    @test -f {{ comfy_runtime_lock }} && echo "  comfy lock:   ok ($(grep -c 'hash=' {{ comfy_runtime_lock }}) hashes)" || echo "  comfy lock:   missing -> just provision-comfy"
    @test -n "$(ls -A {{ comfy_ws }}/models/unet 2>/dev/null | grep -v '^put_')" && echo "  comfy models: ok" || echo "  comfy models: missing -> just image-models-all (or video-/audio-)"

provision-clean:
    rm -rf {{ provision_dir }} engines installed.json llama comfyui
    @echo "removed engines, installed.json and legacy engine dirs"

# -------------------- llama.cpp (text engine) -------------------- #

# steps live in the xtask crate: `cargo xtask llama [fetch|extract|build|install]`
provision-llama:
    cargo xtask llama install

provision-llama-model:
    mkdir -p {{ model_dir }}
    test -f {{ model_dir }}/{{ model_roleplay_name }} || curl -fL --continue-at - -o {{ model_dir }}/{{ model_roleplay_name }} {{ model_roleplay_url }}
    test -f {{ model_dir }}/{{ model_memory_name }} || curl -fL --continue-at - -o {{ model_dir }}/{{ model_memory_name }} {{ model_memory_url }}
    @echo "models: {{ model_roleplay_name }}, {{ model_memory_name }}"

# -------------------- comfyui (image/video/audio engine) -------------------- #
provision-comfy-install:
    cargo xtask comfy install

provision-comfy: provision-comfy-install
    cargo xtask comfy bundle

provision-comfy-lock:
    mkdir -p {{ provision_dir }}
    {{ comfy_venv_pip }} freeze --exclude-editable > {{ comfy_lock_pins }}
    {{ comfy_venv_uv }} pip compile \
        --generate-hashes \
        --no-header \
        --no-build \
        --python-version {{ comfy_python_minor }} \
        --index-strategy unsafe-best-match \
        --extra-index-url {{ comfy_torch_index }} \
        {{ comfy_lock_pins }} \
        --output-file {{ comfy_lock }}
    rm -f {{ comfy_lock_pins }}
    @echo "lock: {{ comfy_lock }} ($(grep -c '^[a-zA-Z0-9]' {{ comfy_lock }}) pins, $(grep -c 'hash=' {{ comfy_lock }}) hashes)"

comfy-wait:
    until curl -sf {{ comfy_url }}/system_stats > /dev/null 2>&1; do sleep 1; done
    @echo "ComfyUI is up at {{ comfy_url }}"

comfy-down:
    -pkill -f "main.py --listen {{ comfy_host }} --port {{ comfy_port }}"
    @echo "ComfyUI stopped"

comfy-start:
    test -f {{ comfy_main }} && test -x "{{ comfy_venv_python }}" || (echo "engine not provisioned -> just provision-comfy" && exit 1)
    cd {{ comfy_runtime }} && setsid "{{ comfy_venv_python }}" main.py --listen {{ comfy_host }} --port {{ comfy_port }} --disable-auto-launch --output-directory {{ justfile_directory() }}/comfyui/output {{ env_var_or_default("COMFY_EXTRA", "") }} > {{ comfy_log_file }} 2>&1 < /dev/null &
    @echo "ComfyUI starting on {{ comfy_url }} (log: {{ comfy_log }})"

provision: provision-llama provision-comfy
    @echo "provisioning complete under {{ provision_dir }} and {{ comfy_runtime }}"

# -------------------- release -------------------- #
# the native package for this host; the steps live in `cargo xtask release`
release:
    cargo xtask release

release-clean:
    rm -rf dist


release-engines-to-github tag="engines-latest" variant="default" native="ON" backend="vulkan":
    LLAMA_BACKEND={{ backend }} LLAMA_NATIVE={{ native }} cargo xtask llama install
    cargo xtask comfy bundle
    rm -rf dist/engine-assets
    mkdir -p dist/engine-assets
    cp {{ comfy_bundle }} {{ comfy_bundle }}.sha256 dist/engine-assets/
    {{ if os() == "windows" { "cp llama/llama-server.exe dist/engine-assets/llama-server-windows-x86_64-" + backend + ".exe" } else { "cp llama/llama-server dist/engine-assets/llama-server-linux-x86_64-" + variant + "-" + backend } }}
    @ls -lh dist/engine-assets
    @test -f dist/engine-assets/llama-server-linux-x86_64-{{ variant }}-{{ backend }} || echo "warning: missing Linux llama-server; build it on Linux before tagging"
    @test -f dist/engine-assets/llama-server-windows-x86_64-{{ backend }}.exe || echo "warning: missing Windows llama-server; build it on Windows before tagging"
    gh release upload {{ tag }} dist/engine-assets/* --clobber

# -------------------- testing -------------------- #
chat-test:
    time curl -s http://localhost:11435/v1/chat/completions \
        -H 'Content-Type: application/json' \
        --data-binary @./tests/ai/samples/text/chat-example.json | jq -r .choices[0].message.content

comfy-test workflow="tests/ai/samples/images/image-example-flux-q4.json":
    curl -s -X POST {{ comfy_url }}/prompt \
        -H 'Content-Type: application/json' \
        -d "$(jq -c '{prompt: .}' {{ workflow }})"
    @echo "Output will be generated at {{ comfy_ws }}/output"
