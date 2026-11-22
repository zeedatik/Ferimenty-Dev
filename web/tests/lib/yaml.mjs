// Parser YAML minimo (suficiente para docs/contratos/cloud-api.openapi.yaml): mapas y listas por sangria,
// escalares entre comillas dobles (escapes JSON), simples, numeros, booleanos, null, {} y [].
function scalar(s) {
  s = s.trim();
  if (s === '' || s === 'null' || s === '~') return null;
  if (s === '{}') return {};
  if (s === '[]') return [];
  if (s === 'true') return true;
  if (s === 'false') return false;
  if (/^-?\d+$/.test(s)) return Number(s);
  if (/^-?\d+\.\d+$/.test(s)) return Number(s);
  if (s[0] === '"') { try { return JSON.parse(s); } catch { throw new Error('Cadena YAML no soportada: ' + s.slice(0, 60)); } }
  if (s[0] === "'" && s.endsWith("'")) return s.slice(1, -1).replace(/''/g, "'");
  if (s[0] === '[' || s[0] === '{') { try { return JSON.parse(s); } catch { throw new Error('Flow YAML no soportado: ' + s.slice(0, 60)); } }
  return s;
}
const KEY = /^("(?:[^"\\]|\\.)*"|[A-Za-z0-9_$.\/-]+):(?:\s+(.*)|$)/;
function splitKey(t) {
  const m = KEY.exec(t);
  if (!m) throw new Error('Linea YAML no reconocida: ' + t.slice(0, 80));
  return { key: m[1][0] === '"' ? JSON.parse(m[1]) : m[1], rest: (m[2] ?? '').trim() };
}
export function parseYaml(text) {
  const lines = text.split('\n').map((l) => ({ indent: l.length - l.trimStart().length, text: l.trim() })).filter((l) => l.text && !l.text.startsWith('#'));
  let i = 0;
  const block = (ind) => (lines[i].text.startsWith('- ') || lines[i].text === '-' ? seq(ind) : map(ind));
  function map(ind) {
    const o = {};
    while (i < lines.length && lines[i].indent === ind && !lines[i].text.startsWith('- ')) {
      const { key, rest } = splitKey(lines[i].text); i++;
      if (rest !== '') o[key] = scalar(rest);
      else if (i < lines.length && (lines[i].indent > ind || (lines[i].indent === ind && lines[i].text.startsWith('- ')))) o[key] = block(lines[i].indent);
      else o[key] = null;
    }
    return o;
  }
  function seq(ind) {
    const a = [];
    while (i < lines.length && lines[i].indent === ind && lines[i].text.startsWith('- ')) {
      const rest = lines[i].text.slice(2);
      if (KEY.test(rest)) { lines[i] = { indent: ind + 2, text: rest }; a.push(map(ind + 2)); }
      else { a.push(scalar(rest)); i++; }
    }
    return a;
  }
  const doc = block(lines[0].indent);
  if (i < lines.length) throw new Error('YAML sin consumir desde la linea ' + i + ': ' + lines[i].text.slice(0, 60));
  return doc;
}
