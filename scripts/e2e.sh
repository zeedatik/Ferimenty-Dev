#!/usr/bin/env bash
# N8: HTTP y MCP con fakes. N9/N10: render con medios reales, incluidos logs de verificación.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
profile=fake
mode=all
bin=""
out=""
prompt=""
seconds=60
nodes=""
force_approve=false
scene_authoring=two_stage
render_engine=static_png
usage() {
  echo "Uso: $0 [--profile fake|media|voz|real] [--http | --ui | --mcp] [--bin RUTA] [--out DIRECTORIO]"
  echo "Perfil fake: [--scene-authoring single|two_stage] (autoría de escenas del proyecto de prueba)"
  echo "Todos los perfiles: [--render-engine static_png|animated_html] (motor de render; predeterminado static_png)"
  echo "--mcp usa Ollama como cliente del perfil real"
  echo "Para media/real: [--prompt TEXTO] [--seconds N] [--nodes N] [--force-approve]"
}
while [ "$#" -gt 0 ]; do
  case "$1" in
    --profile) profile="$2"; shift 2 ;;
    --http) mode=http; shift ;;
    --ui) mode=ui; shift ;;
    --mcp) mode=mcp; shift ;;
    --bin) bin="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --prompt) prompt="$2"; shift 2 ;;
    --seconds) seconds="$2"; shift 2 ;;
    --nodes) nodes="$2"; shift 2 ;;
    --force-approve) force_approve=true; shift ;;
    --scene-authoring) scene_authoring="$2"; shift 2 ;;
    --render-engine) render_engine="$2"; shift 2 ;;
    --help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
done
case "$profile" in fake | media | voz | real) ;; *) usage >&2; exit 2 ;; esac
case "$scene_authoring" in single | two_stage) ;; *) usage >&2; exit 2 ;; esac
case "$render_engine" in static_png | animated_html) ;; *) usage >&2; exit 2 ;; esac
if [ "$profile" != fake ] && { [ "$mode" = http ] || [ "$mode" = ui ]; }; then
  echo "--http y --ui usan el perfil fake" >&2
  exit 2
fi
if [ "$mode" = mcp ] && [ "$profile" != real ]; then
  echo "--mcp usa el perfil real" >&2
  exit 2
fi
if [ "$profile" = fake ] && { [ -n "$prompt$nodes" ] || [ "$seconds" != 60 ] || "$force_approve"; }; then
  echo "El smoke fake usa una historia fija compartida por HTTP y MCP" >&2
  exit 2
fi
if [ -z "$bin" ]; then
  cargo build --locked -p ferimenty
  bin="${CARGO_TARGET_DIR:-$root/target}/debug/ferimenty"
fi
[ -x "$bin" ] || { echo "Binario no encontrado: $bin" >&2; exit 2; }

if [ "$profile" != fake ]; then
  # Conserva el MP4, la medición y los diagnósticos, también cuando falla una comprobación.
  if [ -n "$out" ]; then
    mkdir -p "$out"
    out="$(mktemp -d "$out/ferimenty-$profile.XXXXXXXX")"
  else
    out="$(mktemp -d "${TMPDIR:-/tmp}/ferimenty-$profile.XXXXXXXX")"
  fi
  out="$(cd "$out" && pwd)"
  printf 'Artefactos de Ferimenty: %s\n' "$out"
  data_dir="$out/data"
  runtime_profile=media
  if [ "$profile" = voz ]; then runtime_profile=media-voz; fi
  check_args=()
  measure=()
  if [ "$profile" = real ]; then
    runtime_profile=dev-mac
    nodes="${nodes:-12}"
    check_args=(--real --min-scenes "$nodes")
    measure=(python3 scripts/measure-real.py --trace "$out/resource-samples.jsonl" --)
  else
    nodes="${nodes:-20}"
  fi
  prompt="${prompt:-Explica en español cómo los hábitos cotidianos hacen duradero el aprendizaje. Usa un ejemplo concreto y cierra con una acción sencilla.}"
  args=(--profile "$runtime_profile" --data-dir "$data_dir" --prompt "$prompt" --seconds "$seconds" --nodes "$nodes")
  if [ "$mode" != mcp ]; then args+=(--render-engine "${render_engine//_/-}"); fi
  if "$force_approve"; then args+=(--force-approve); fi
  if [ "$mode" = mcp ]; then
    command=(node scripts/mcp-smoke.mjs --ollama-tools --bin "$bin" "${args[@]}")
  else
    command=("$bin" run "${args[@]}")
  fi
  # `${arr[@]+...}`: bash 3.2 (macOS) falla con `set -u` ante un arreglo vacío.
  "${measure[@]+"${measure[@]}"}" "${command[@]}" 2>&1 | tee "$out/run.log"
  python3 scripts/verify-render.py "$data_dir" "${check_args[@]+"${check_args[@]}"}" | tee "$out/verification.json"
  exit
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/ferimenty-e2e.XXXXXXXX")"
server=""
stream=""
cleanup() {
  if [ -n "$stream" ]; then kill "$stream" 2>/dev/null || true; fi
  if [ -n "$server" ]; then
    kill "$server" 2>/dev/null || true
    wait "$server" 2>/dev/null || true
  fi
  rm -rf -- "$work"
}
trap cleanup EXIT
fail() { echo "$*" >&2; cat "$work/server.log" >&2; exit 1; }

"$bin" serve --profile "$profile" --data-dir "$work/data" --bind 127.0.0.1:0 \
  --front-dir "$root/front" >"$work/server.log" 2>&1 &
server=$!
base=""
for _ in $(seq 1 100); do
  base="$(sed -n 's/^Ferimenty disponible en //p' "$work/server.log" | head -n 1)"
  if [ -n "$base" ] && curl --cacert "$work/data/ferimenty-local.crt" -fsS "$base/api/salud" > /dev/null; then break; fi
  kill -0 "$server" 2>/dev/null || fail "El servidor no arrancó"
  sleep 0.1
done
[ -n "$base" ] || fail "El servidor no anunció su puerto"

body='{"nombre":"Historia de prueba E2E","prompt_inicial":"Una exploradora encuentra una brújula que señala recuerdos perdidos.","duracion_objetivo_seg":60}'
json_field() { node -e 'const data = JSON.parse(require("node:fs").readFileSync(0, "utf8")); process.stdout.write(String(data[process.argv[1]] ?? ""))' "$1"; }
id="$(curl --cacert "$work/data/ferimenty-local.crt" -fsS -H 'Content-Type: application/json' -d "$body" "$base/api/proyectos" | json_field id)"
[ -n "$id" ] || fail "No se creó el proyecto"
project="$base/api/proyectos/$id"
if [ -n "$scene_authoring" ]; then
  curl --cacert "$work/data/ferimenty-local.crt" -fsS "$project" | node -e '
    const p = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
    p.ajustes.scene_authoring = process.argv[1];
    p.ajustes.render_engine = process.argv[2];
    process.stdout.write(JSON.stringify({ ajustes: p.ajustes }));' "$scene_authoring" "$render_engine" > "$work/patch.json"
  curl --cacert "$work/data/ferimenty-local.crt" -fsS -X PATCH -H 'Content-Type: application/json' -d @"$work/patch.json" "$project" > /dev/null
fi
job="$(curl --cacert "$work/data/ferimenty-local.crt" -fsS -H 'Content-Type: application/json' -d '{"force_approve":true}' "$project/correr-automatico" | json_field job_id)"
[ -n "$job" ] || fail "El servidor no devolvió el trabajo"

assemble_completed() {
  awk '/^data: / && /"type":"stage_completed"/ && /"stage":"assemble"/ { found = 1 } END { exit !found }' "$work/events"
}
# Sigue el SSE en directo con curl y corta la conexión al recibir el evento terminal.
curl --cacert "$work/data/ferimenty-local.crt" -fsSN --max-time 120 "$project/eventos" > "$work/events" &
stream=$!
for _ in $(seq 1 1200); do
  if assemble_completed; then break; fi
  kill -0 "$stream" 2>/dev/null || break
  sleep 0.1
done
kill "$stream" 2>/dev/null || true
wait "$stream" 2>/dev/null || true
stream=""
assemble_completed || fail "SSE no notificó el ensamblado"
for _ in $(seq 1 50); do
  status="$(curl --cacert "$work/data/ferimenty-local.crt" -fsS "$base/api/trabajos/$job" | json_field status)"
  [ "$status" != failed ] || fail "Falló el ensamblado"
  [ "$status" != succeeded ] || break
  sleep 0.1
done
[ "$status" = succeeded ] || fail "El trabajo no terminó"

curl --cacert "$work/data/ferimenty-local.crt" -fsS "$project" > "$work/project.json"
curl --cacert "$work/data/ferimenty-local.crt" -fsS "$project/renders" > "$work/renders.json"
render="$(node -e 'const r = require(process.argv[1]); if (r.length !== 1 || !r[0].url.endsWith(".mp4")) process.exit(1); process.stdout.write(r[0].url)' "$work/renders.json")"
code="$(curl --cacert "$work/data/ferimenty-local.crt" -fsS -r 0-15 -w '%{http_code}' -D "$work/range-headers" -o "$work/range" "$base$render")"
[ "$code" = 206 ] && [ "$(wc -c < "$work/range")" -eq 16 ] \
  && grep -iq '^content-range: bytes 0-15/' "$work/range-headers" || fail "El MP4 no se entregó por rango"

# Identificadores y fechas varían. El resumen conserva los campos comparables entre transportes.
curl --cacert "$work/data/ferimenty-local.crt" -fsS "$project/escenas/b01/brief" > "$work/brief.json"
curl --cacert "$work/data/ferimenty-local.crt" -fsS "$project/guion/memoria" > "$work/memoria.json"
# Contrato v8: «Volver a extraer» es un job de la etapa guion que no cambia el texto.
refresh="$(curl --cacert "$work/data/ferimenty-local.crt" -fsS -H 'Content-Type: application/json' -d '{}' "$project/guion/memoria" | json_field job_id)"
[ -n "$refresh" ] || fail "La extracción manual de memoria no devolvió un trabajo"
for _ in $(seq 1 100); do
  status="$(curl --cacert "$work/data/ferimenty-local.crt" -fsS "$base/api/trabajos/$refresh" | json_field status)"
  [ "$status" != failed ] || fail "Falló la extracción manual de memoria"
  [ "$status" != succeeded ] || break
  sleep 0.1
done
[ "$status" = succeeded ] || fail "La extracción manual de memoria no terminó"
curl --cacert "$work/data/ferimenty-local.crt" -fsS "$project/guion/memoria" > "$work/memoria2.json"
node - "$work/project.json" "$work/renders.json" "$work/brief.json" "$scene_authoring" "$work/memoria.json" "$work/memoria2.json" "$render_engine" <<'JS'
const project = require(process.argv[2]);
const renders = require(process.argv[3]);
const view = require(process.argv[4]);
const mode = process.argv[5];
const memoria = require(process.argv[6]);
const memoria2 = require(process.argv[7]);
const assert = require("node:assert/strict");
assert.equal(project.ajustes.esfuerzo, "low");
assert.equal(project.ajustes.modo_guion, "fast");
assert.equal(project.ajustes.max_iteraciones_guion, 2);
assert.equal(memoria.memoria.memory_schema, 2);
assert.equal(memoria.obsoleta, false);
assert.ok(memoria.memoria.protagonist.name);
assert.equal(memoria.memoria.meta.depth, "basica");
assert.deepEqual(memoria2.memoria.protagonist.name, memoria.memoria.protagonist.name);
const approvedText = project.guion.versiones.find((v) => v.version === project.guion.version_aprobada).texto;
assert.ok(approvedText.includes(memoria.memoria.protagonist.name), "la memoria nombra al protagonista del texto");
assert.equal(project.estado, "ENSAMBLADO");
assert.ok(project.beats.length > 0);
assert.ok(project.beats.every((beat) => beat.audio && beat.escena?.png));
assert.equal(project.ajustes.scene_authoring, mode);
assert.equal(project.ajustes.render_engine, process.argv[8]);
assert.equal(view.scene_authoring, mode);
assert.equal(view.brief.beat.id, "b01");
assert.equal(view.brief.hash.length, 64);
assert.ok(view.brief.catalog.templates.length >= 10);
if (mode === "two_stage") {
  assert.ok(project.beats.every((beat) => beat.escena.direction?.title && beat.escena.direction.brief_hash));
  assert.equal(view.direction.brief_hash, view.brief.hash);
  assert.equal(view.direction_stale, false);
}
console.log("HTTP", JSON.stringify({
  estado: project.estado,
  titulo: project.nombre,
  prompt: project.prompt_inicial,
  duracion_objetivo_seg: project.duracion_objetivo_seg,
  beats: project.beats.length,
  renders: renders.length,
}));
JS

if [ "$mode" = ui ]; then
  node front/tests/contract.mjs
  BASE="$base" FERIMENTY_UI_PROJECT="$id" OUT="${out:-$root/front/tests/out}" node front/tests/shots.mjs
elif [ "$mode" = all ]; then
  node scripts/mcp-smoke.mjs --profile "$profile" --bin "$bin" --scene-authoring "$scene_authoring" > "$work/mcp.json"
  node - "$work/project.json" "$work/renders.json" "$work/mcp.json" <<'JS'
const project = require(process.argv[2]);
const [render] = require(process.argv[3]);
const mcp = require(process.argv[4]);
const assert = require("node:assert/strict");
const script = project.guion.versiones.find((version) => version.version === project.guion.version_aprobada);
assert.ok(script?.texto);
assert.equal(mcp.state, project.estado);
assert.equal(mcp.beat_count, project.beats.length);
assert.equal(mcp.script, script.texto);
assert.equal(mcp.video_bytes, render.bytes);
console.log(`MCP ${mcp.protocol}: ${mcp.tool_count} herramientas. HTTP y MCP coinciden en guion, estado, nodos y tamaño del MP4.`);
JS
fi
# Contrato v9: edición por escena (prompt, narración, voz, rehacer, revertir) y reensamblado parcial.
NODE_EXTRA_CA_CERTS="$work/data/ferimenty-local.crt" node scripts/e2e-escenas.mjs "$base" "$id"
NODE_EXTRA_CA_CERTS="$work/data/ferimenty-local.crt" node crates/ferimenty-adapter-http/tests/routes.mjs "$base" "$id"
