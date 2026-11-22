// Validador JSON Schema minimo para los esquemas del OpenAPI (con $ref locales).
export function validar(valor, schema, root, ruta = '$', errores = []) {
  if (!schema) return errores;
  if (schema.$ref) {
    const dest = schema.$ref.replace(/^#\//, '').split('/').reduce((o, k) => o?.[k], root);
    if (!dest) { errores.push(`${ruta}: $ref no resuelto ${schema.$ref}`); return errores; }
    return validar(valor, dest, root, ruta, errores);
  }
  const tipos = [].concat(schema.type ?? []);
  const tipoDe = (v) => (v === null ? 'null' : Array.isArray(v) ? 'array' : Number.isInteger(v) ? 'integer' : typeof v);
  if (tipos.length) {
    const t = tipoDe(valor);
    const ok = tipos.includes(t) || (t === 'integer' && tipos.includes('number'));
    if (!ok) { errores.push(`${ruta}: tipo ${t}, se esperaba ${tipos.join('|')}`); return errores; }
  }
  if (schema.const !== undefined && valor !== schema.const) errores.push(`${ruta}: debe ser ${schema.const}`);
  if (schema.enum && !schema.enum.includes(valor)) errores.push(`${ruta}: ${JSON.stringify(valor)} fuera de enum ${JSON.stringify(schema.enum)}`);
  if (typeof valor === 'string') {
    if (schema.pattern && !new RegExp(schema.pattern).test(valor)) errores.push(`${ruta}: no cumple pattern ${schema.pattern}`);
    if (schema.minLength !== undefined && valor.length < schema.minLength) errores.push(`${ruta}: minLength ${schema.minLength}`);
    if (schema.maxLength !== undefined && valor.length > schema.maxLength) errores.push(`${ruta}: maxLength ${schema.maxLength}`);
    if (schema.format === 'email' && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(valor)) errores.push(`${ruta}: email`);
    if (schema.format === 'date-time' && Number.isNaN(Date.parse(valor))) errores.push(`${ruta}: date-time`);
    if (schema.format === 'date' && !/^\d{4}-\d{2}-\d{2}$/.test(valor)) errores.push(`${ruta}: date`);
    if (schema.format === 'uri' && !/^https?:\/\//.test(valor)) errores.push(`${ruta}: uri`);
  }
  if (typeof valor === 'number') {
    if (schema.minimum !== undefined && valor < schema.minimum) errores.push(`${ruta}: minimum ${schema.minimum}`);
    if (schema.maximum !== undefined && valor > schema.maximum) errores.push(`${ruta}: maximum ${schema.maximum}`);
  }
  if (Array.isArray(valor)) {
    if (schema.minItems !== undefined && valor.length < schema.minItems) errores.push(`${ruta}: minItems ${schema.minItems}`);
    valor.forEach((v, k) => validar(v, schema.items, root, `${ruta}[${k}]`, errores));
  }
  if (valor && typeof valor === 'object' && !Array.isArray(valor)) {
    for (const r of schema.required || []) if (!(r in valor)) errores.push(`${ruta}: falta requerido '${r}'`);
    const props = schema.properties || {};
    for (const [k, v] of Object.entries(valor)) {
      if (props[k]) validar(v, props[k], root, `${ruta}.${k}`, errores);
      else if (schema.additionalProperties === false) errores.push(`${ruta}: propiedad no permitida '${k}'`);
    }
  }
  return errores;
}
