# Plan: probar un LoRA de texto de la comunidad en una aventura mínima

## Goal

Poder descargar un LoRA de texto de la comunidad, verlo **aplicado** de verdad por el
motor de chat de living-voices, y medirlo con una aventura corta de texto y un
personaje hecho a propósito.

## Contexto actual / supuestos

- **Qué es un LoRA de texto aquí.** El adapter vive en el personaje
  (`Character.loras`, `LoraKind::Text`), es un fichero **GGUF** que se copia a
  `llama/loras/` al guardar el personaje (`CharacterManager::stage_lora_adapter`,
  `src/backend/application/managers/character_manager.rs:201`), y
  `Adventure::loras()` (`src/backend/domain/adventure.rs:185`) junta los adapters de
  texto del reparto, deduplicados por nombre.
- **Qué motor sirve cada aventura.** `AdventureManager::start_adventure` decide el rol
  con `adventure.solo_companion()` (`src/backend/application/managers/adventure_manager.rs:275`):
  - 1 acompañante (no jugador, no placeholder) -> `TextRole::Persona` ->
    **Llama-3-Lumimaid-8B-v0.1** (familia **Llama-3-8B**), motor en `CHAT_PORT` 11435.
  - 0 o 2+ acompañantes -> `TextRole::Cast` ->
    **Llama-3.1-8B-Stheno-v3.4** (familia **Llama-3.1-8B**).
  Los modelos fijos están en `src/provision/llama/layout.rs:5` y `:15`. El motor se
  arranca (y reinicia si cambia la lista de adapters) dentro de `start_adventure`,
  vía `engines.ensure(&config, &adventure.loras())`.
- **El adapter se carga pero NO se aplica (bloqueante real).**
  `lora_args` en `src/provision/llama/llama_server.rs:152` pasa `--lora <ruta>` y
  además `--lora-init-without-apply`. La ayuda del binario incluido lo confirma:
  `--lora-init-without-apply  load LoRA adapters without applying them (apply later
  via POST /lora-adapters)` (`./llama/llama-server --help`). En todo `src/` no hay
  ninguna llamada a `/lora-adapters` (grep = 0 resultados), así que los adapters se
  quedan con escala 0 y **no cambian la salida**. El `Lora.scale` guardado no se usa
  en ningún sitio del camino de texto. Sin arreglar esto no se puede juzgar ningún LoRA.
- **La escala por defecto es 1.0** (`Lora::DEFAULT_SCALE`, `src/backend/domain/lora.rs:21`);
  la UI del builder sólo elige la ruta y conserva la escala previa.
- **Dónde encontrar LoRAs de texto de la comunidad (y dónde no):**
  - **Hugging Face** (`huggingface.co`) es el catálogo real de adapters de texto
    (PEFT `adapter_config.json` + `adapter_model.safetensors`, y algunos ya en GGUF).
    Se busca por el **modelo base** del adapter:
    `https://huggingface.co/models?search=lora&filter=base_model:meta-llama/Llama-3.1-8B-Instruct`
    (o `.../Llama-3-8B` para el motor Persona).
  - **Civitai** no sirve aquí: lo que aloja son LoRAs de modelos de imagen
    (SD/Flux/Pony). Mismo motor de imagen, no el de chat.
  - Los repos `*-GGUF` de la comunidad suelen ser modelos **completos fusionados**,
    no adapters: un adapter GGUF de un LoRA rank-normal de 8B pesa decenas de MB
    (ej.: `Gravelrat/NSFW-RP-RolePlay-LoRA-ArliAI-Llama-3.1-8B-F16-GGUF` ->
    `...-f16.gguf` 84 MB). Si el `.gguf` pesa 3–6 GB, es un modelo entero: no es
    un LoRA.
  - Hay conversiones ya hechas de adapters PEFT a GGUF en HF (prefijos `ggml-org/`,
    `ggml-org/LoRA-llama-3.1-8B-MultiReflection-F16-GGUF`, etc.), pero conviene
    comprobar el tamaño y el `base_model` antes de fiarse.
  - La conversión PEFT -> GGUF se hace con el script que **ya está en el repo**:
    `provision/llama/convert_lora_to_gguf.py` (+ `provision/llama/gguf-py`).
- **Compatibilidad de base:** el LoRA debe ser de la misma arquitectura que el motor
  que lo va a servir. Un LoRA entrenado sobre Llama-3.1-8B-Instruct carga en Stheno
  (Llama-3.1-8B), y uno sobre Llama-3-8B en Lumimaid (Llama-3-8B); transferirse bien
  es otra cosa (ver Riesgos). Un LoRA de Qwen/Mistral/Gemma no carga.
- `.hermes/` no está en `.gitignore`: no commitear esta carpeta.

## Arquitectura / enfoque propuesto

Aplicar el adapter en el arranque del motor usando el flag ya soportado
`--lora-scaled ruta:escala` y quitar `--lora-init-without-apply`: el motor ya se
arranca por aventura (y se reinicia cuando cambia la lista de LoRAs), así que la
escala efectiva es por apertura de aventura sin añadir el POST a `/lora-adapters` ni
estado extra. Después, la prueba se hace con un LoRA GGUF compatible en
`llama/loras/`, una aventura de una escena con el número de acompañantes que
seleccione el motor cuya base coincide con el LoRA, y una comparación A/B con el
mismo prompt.

## Tasks

### Task 1 — Arreglar la aplicación del LoRA de texto (TDD)

**Fichero:** `src/provision/llama/llama_server.rs` (función `lora_args`, líneas
152-167, y test `spawn_loads_each_adapter_without_applying_it`, líneas 435-482).

1. Sustituye el test actual por este (mismo nombre de módulo `test`, usa los helpers
   `scratch`, `recording_server`, `wait_for_argv`, `spawn_for_test`, `assert_pair` que
   ya existen):

```rust
    #[cfg(unix)]
    #[test]
    fn spawn_applies_each_adapter_at_its_saved_scale() {
        // given a binary that reports what it was called with
        let base = scratch("loras-scaled");
        let binary = base.join("llama-server");
        let argv = base.join("argv.txt");
        let port = util::get_available_port(CHAT_PORT, PORT_SEARCH_LIMIT).expect("free port");
        recording_server(&binary, &argv);

        let model = base.join("model.gguf");
        std::fs::write(&model, b"GGUF").expect("write");
        let loras = [
            Lora::text("tide-voice.gguf", 0.8),
            Lora::text("second-voice.gguf", 0.4),
        ];

        // when
        let mut server = spawn_for_test(
            &binary,
            &model,
            "test-model",
            port,
            &EngineProfile::chat(),
            &loras,
        )
        .expect("spawn");
        let recorded = wait_for_argv(&argv);
        let loras_dir = llama_dir().join("loras");

        // then every adapter is handed to llama-server already scaled, and nothing defers it
        assert_pair(
            &recorded,
            "--lora-scaled",
            &format!(
                "{}:0.8,{}:0.4",
                loras_dir.join("tide-voice.gguf").display(),
                loras_dir.join("second-voice.gguf").display()
            ),
        );
        assert!(
            !recorded
                .iter()
                .any(|arg| arg == "--lora-init-without-apply"),
            "{recorded:?}"
        );

        // when
        server.stop();

        std::fs::remove_dir_all(&base).ok();
    }
```

2. Ejecuta el test y compruébalo en rojo:

```bash
cd /home/foxu/Proyectos/living-voices
cargo test spawn_applies_each_adapter_at_its_saved_scale
```

Salida esperada: `FAILED` con un panic del tipo
`missing --lora-scaled in [...]` (o `test result: FAILED. 1 failed`).

3. Implementa `lora_args`:

```rust
fn lora_args(loras: &[Lora]) -> Vec<String> {
    let dir = llama_dir().join("loras");
    let scaled: Vec<String> = loras
        .iter()
        .map(|lora| {
            let path = dir.join(&lora.name);
            format!("{}:{}", path.display(), lora.scale)
        })
        .collect();

    if scaled.is_empty() {
        return Vec::new();
    }

    vec!["--lora-scaled".to_string(), scaled.join(",")]
}
```

4. Verifica en verde y la suite completa:

```bash
cargo test spawn_applies_each_adapter_at_its_saved_scale
just test
just lint
```

Salida esperada: el test filtrado `1 passed`; `just test` todo verde (es
offline-safe); `just lint` no deja diffs en `cargo fmt`.

5. Commit:

```bash
git add src/provision/llama/llama_server.rs
git commit -m "fix: apply text lora adapters at their saved scale"
```

### Task 2 — Descargar un LoRA de texto compatible (sin tocar código)

Elige primero con qué motor lo vas a probar: **Persona** = familia Llama-3-8B
(1 acompañante en la aventura) o **Cast** = familia Llama-3.1-8B (2+ acompañantes).

1. Busca candidatos en Hugging Face por modelo base:

```bash
# Para el motor Cast (Stheno, Llama-3.1-8B)
curl -s "https://huggingface.co/api/models?search=lora&filter=base_model:meta-llama/Llama-3.1-8B-Instruct&limit=50&sort=downloads&direction=-1" \
  | python3 -c "import sys,json; [print(m['id'], m.get('downloads')) for m in json.load(sys.stdin)]"

# Para el motor Persona (Lumimaid, Llama-3-8B)
curl -s "https://huggingface.co/api/models?search=lora&filter=base_model:meta-llama/Meta-Llama-3-8B&limit=50&sort=downloads&direction=-1" \
  | python3 -c "import sys,json; [print(m['id'], m.get('downloads')) for m in json.load(sys.stdin)]"
```

2. Inspecciona los ficheros del candidato antes de descargar:

```bash
curl -s "https://huggingface.co/api/models/<user>/<repo>?blobs=true" \
  | python3 -c "import sys,json; [print(s['rfilename'], s.get('size')) for s in json.load(sys.stdin)['siblings']]"
```

Debe tener `adapter_config.json` + `adapter_model.safetensors` (PEFT) **o** un único
`.gguf` de decenas de MB (adapter ya convertido). Si el `.gguf` pesa GB, es un modelo
completo fusionado: descártalo.

3. Descarga (sustituye `<...>`):

```bash
mkdir -p ~/lora-src/<name> && cd ~/lora-src/<name>
# PEFT: dos ficheros
curl -L -o adapter_config.json     "https://huggingface.co/<user>/<repo>/resolve/main/adapter_config.json"
curl -L -o adapter_model.safetensors "https://huggingface.co/<user>/<repo>/resolve/main/adapter_model.safetensors"
# GGUF ya convertido (opción alternativa): un fichero
curl -L -o <name>.gguf "https://huggingface.co/<user>/<repo>/resolve/main/<file>.gguf"
```

4. Si es PEFT, conviértelo a GGUF con el script del repo dentro de un venv propio
   (requiere red: torch CPU y huggingface_hub; el `config.json` del base lo descarga
   del hub salvo que pases `--base <carpeta local con config.json>`) y cópialo a
   `llama/loras/`:

```bash
cd /home/foxu/Proyectos/living-voices/provision/llama
python3 -m venv .venv-lora
.venv-lora/bin/pip install -r requirements/requirements-convert_lora_to_gguf.txt
.venv-lora/bin/python convert_lora_to_gguf.py ~/lora-src/<name> \
  --base-model-id meta-llama/Llama-3.1-8B-Instruct \
  --outfile /home/foxu/Proyectos/living-voices/llama/loras/<name>.gguf \
  --outtype f16
ls -lh /home/foxu/Proyectos/living-voices/llama/loras/<name>.gguf
```

Verificación: existe el `.gguf` en `llama/loras/` y pesa decenas de MB (ej. ~40–300 MB
según rank). Si es GGUF ya hecho, basta copiarlo:
`cp ~/lora-src/<name>/<name>.gguf /home/foxu/Proyectos/living-voices/llama/loras/`.
No borres `provision/llama/.venv-lora` dentro del repo sin revisar si ya está ignorado
(`provision/` está en `.gitignore`, así que queda fuera de git).

### Task 3 — Crear la aventura mínima y el personaje de prueba

Decide el motor según la base del LoRA descargado:

| Base del LoRA (tag `base_model`)              | Motor que lo sirve  | Composición de la aventura        |
|-----------------------------------------------|---------------------|-----------------------------------|
| `meta-llama/Llama-3-8B` / `Meta-Llama-3-8B`  | Persona (Lumimaid)  | 1 acompañante, jugador opcional   |
| `meta-llama/Llama-3.1-8B(-Instruct)`          | Cast (Stheno)       | 2+ acompañantes, ninguno placeholder |

1. Crea una aventura nueva corta (una sola escena/acto) desde la UI.
2. Crea el reparto exacto de la tabla (para Cast: dos personajes no jugadores con
   nombre real; para Persona: un solo personaje no jugador). Caracteres con
   apariencia y outfit mínimos (`appearance` no vacío); el LoRA de texto no toca la
   capa visual, y `models.image.enabled = false` así que no se genera imagen.
3. En el campo **TEXT ADAPTER** del personaje escribe la ruta del `.gguf`
   (`/home/foxu/Proyectos/living-voices/llama/loras/<name>.gguf` o sólo `<name>.gguf`
   si ya está en `llama/loras/`) y guarda. Comprueba que quedó copiado:

```bash
ls -lh /home/foxu/Proyectos/living-voices/llama/loras/
```

4. Abre la aventura (Start) para que `start_adventure` arranque el motor con el
   adapter. Verifica que el servidor reporta la escala aplicada (puerto del motor de
   chat, 11435):

```bash
curl -s http://127.0.0.1:11435/lora-adapters
```

Esperado (con el fix de la Task 1): un JSON con `"scale": 1` (o el valor guardado)
para el adapter; sin el fix saldría `"scale": 0`. Si cambias el adapter o la escala,
vuelve a iniciar la aventura para provocar el respawn del motor.

### Task 4 — Prueba A/B del LoRA

1. Con el adapter activo, envía 3–5 turnos con un prompt fijo y repetible que
   delate el entrenamiento (frase de ejemplo de la model card del LoRA, o una
   pregunta del dominio si es un LoRA temático). Anota la salida.
2. Vacía el campo TEXT ADAPTER del personaje y guarda; reinicia la aventura (parar y
   volver a iniciar). Repite el mismo prompt fijo con la misma temperatura.
3. Compara: estilo/expresiones/vocabulario del LoRA frente a la línea base. Verifica
   también que el formato de respuesta esperado por la app no se rompe (si el LoRA
   rompe el formato, es un LoRA no apto).
4. Registra en una nota tus conclusiones (por ejemplo `docs/` no, mejor un fichero
   local fuera del repo, o la sesión de chat).

## Tests / validación

- **Código:** test unitario `spawn_applies_each_adapter_at_its_saved_scale` en
  `src/provision/llama/llama_server.rs` (rojo antes, verde después), más
  `just test` completo y `just lint`.
- **Runtime (manual, documentado arriba):** `curl -s http://127.0.0.1:11435/lora-adapters`
  devuelve la escala guardada (no 0) tras iniciar la aventura; `llama/llama-server.log`
  registra la carga del adapter.
- **A/B de la aventura:** misma aventura, mismo prompt, con y sin adapter.

## Riesgos, tradeoffs y preguntas abiertas

- **Base finetune ≠ base exacta.** Stheno y Lumimaid son finetunes de Llama-3.1-8B y
  Llama-3-8B; un LoRA entrenado sobre la base "oficial" (o Instruct) carga porque la
  arquitectura coincide, pero puede degradar la prosa o pelearse con el finetune.
  Si con escala 1.0 empeora, prueba 0.6–0.8 (hoy no hay UI para la escala: habría que
  tocar el builder o el JSON de la DB; no está en alcance de este plan).
- **Escala por arranque, no por escena.** El Roadmap (`docs/Roadmap.md:50`) menciona
  enrutar adapters por escena con `/lora-adapters`. Con `--lora-scaled` al arrancar,
  cambiar de adapter implica reiniciar el motor (lo hace `start_adventure`), que es
  suficiente para probar. Si luego se quiere routing por escena, migrar a
  `--lora-init-without-apply` + `POST /lora-adapters` (que además resetea la caché de
  prompt) es un cambio acotado en `LlamaServer::wait_until_ready` / `llama_server.rs`.
- **Rutas con comas:** `--lora-scaled` es una lista separada por comas; una ruta con
  coma rompería el parseo. No es el caso en este repo.
- **Conversión pesa:** `requirements-convert_lora_to_gguf.txt` instala torch CPU
  (~cientos de MB). Preferir GGUF ya hecho cuando exista; si no, el venv se puede
  reutilizar entre LoRAs.
- **`llama/loras/` está en `.gitignore` (`/llama/`):** los adapters no se versionan,
  cada máquina los descarga/convertir por su cuenta. El export/import de aventuras sí
  empaqueta adapters de texto (`schema_exporter.rs:198`).
- **Pregunta abierta:** ¿queremos un test `#[ignore]` que arranque `llama-server` real
  con un LoRA de prueba y compruebe `/lora-adapters`? Útil para no volver a colar el
  bug, pero necesita binario y fichero reales (como los tests de ComfyUI).
- **Pregunta abierta:** ¿la UI debe exponer la escala del adapter de texto? Hoy sólo
  se conserva la guardada.
