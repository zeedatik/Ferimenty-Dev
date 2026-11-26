// Segmentador con Qwen3-4B instruct real y el prompt real de segmentador.md: cuántos nodos devuelve.
import { readFileSync } from "node:fs";
const system = readFileSync(process.argv[2], "utf8");
const script = `¿Quién dejó encendida la linterna del faro vacío esta noche? Marta tocó el cristal todavía caliente y sintió miedo, porque alguien había entrado en el faro mientras ella dormía junto al muelle. Marta lo supo en cuanto subió la escalera, porque ella era la única guardiana de la isla y nadie más tenía llave. Tomás, el pescador, le había advertido que no subiera sola, pero Marta nunca pedía ayuda. Esa noche Marta encendió el faro con Tomás a su lado, y ningún barco de la isla se perdió en la tormenta.`;
const words = script.split(/\s+/).length;
const userFor = (n) => `SIMBOLOS DE PERSONAJE DISPONIBLES: cuerpo, defensa, ladron, policia\nduracion_objetivo: 30\nmodo_densidad: exacto\nnodos_objetivo: ${n} (EXACTAMENTE ${n} nodos; ni más ni menos)\npalabras_por_nodo: ${Math.round(words / n)}\n\nGUION:\n${script}`;
async function raw(user) {
  const r = await fetch("http://127.0.0.1:11434/api/chat", { method: "POST", body: JSON.stringify({
    model: "qwen3:4b-instruct-2507-q4_K_M", stream: false, keep_alive: "30s",
    options: { num_ctx: 8192, num_predict: 6144, temperature: 0.3 },
    messages: [{ role: "system", content: system }, { role: "user", content: user }] }) });
  return (await r.json()).message.content.trim().replace(/^```(?:json)?/, "").replace(/```$/, "");
}
// Como Ctx::ask: hasta 3 intentos si el JSON no es válido (serde estricto), con el error como retroalimentación.
async function ask(user) {
  let prompt = user, invalid = 0;
  for (let i = 0; i < 3; i++) {
    const c = await raw(prompt);
    try { const v = JSON.parse(c.slice(c.indexOf("{"), c.lastIndexOf("}") + 1)); return { words: v.nodos.map((n) => n.texto_narracion.split(/\s+/).length), invalid }; }
    catch (e) { invalid++; prompt = `${user}\n\nTU RESPUESTA ANTERIOR FUE INVÁLIDA: ${e.message}\nCorrígela y responde de nuevo respetando exactamente el formato pedido.`; }
  }
  return { words: null, invalid };
}
const casos = [["cantidad 5", 5], ["cantidad 10", 10], ["ritmo 3 s (30/3 = 10)", 10]];
for (const [name, n] of casos) {
  const a = await ask(userFor(n));
  let b = null;
  if (a.words && a.words.length !== n) {
    const d = n - a.words.length;
    const fb = d > 0 ? `te ${d === 1 ? "falta" : "faltan"} ${d} ${d === 1 ? "beat" : "beats"}: devolviste ${a.words.length} y se piden EXACTAMENTE ${n}. Divide los beats con la narración más larga en el límite de una oración, sin cambiar el texto.`
      : `te ${d === -1 ? "sobra" : "sobran"} ${-d} ${d === -1 ? "beat" : "beats"}: devolviste ${a.words.length} y se piden EXACTAMENTE ${n}. Une los beats adyacentes más cortos, sin cambiar el texto.`;
    b = await ask(`${userFor(n)}\n\nTU RESPUESTA ANTERIOR NO CUMPLIÓ LA CANTIDAD: ${fb}\nResponde de nuevo con el JSON completo.`);
  }
  const ok = a.words?.length === n || b?.words?.length === n;
  console.log(JSON.stringify({ caso: name, pedido: n, json_invalidos_primera_tanda: a.invalid, primera: a.words ? a.words.length : "sin JSON válido tras 3 intentos (respaldo por reglas)", palabras_primera: a.words, reintento_cantidad: b ? (b.words ? b.words.length : "sin JSON") : null, ajuste_necesario: !ok }));
}
