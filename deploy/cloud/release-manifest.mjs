// Firma el manifiesto de RE-16 en la máquina de publicación. El servidor solo recibe la salida.
import { createHash, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { readFile, stat, writeFile } from 'node:fs/promises';
import { basename, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const PLATFORM = new Set(['macos-arm64', 'windows-x64', 'windows-arm64']);
const DAY = 86_400_000;
const SIGNED_KEYS = ['version', 'min_supported', 'fecha_expira', 'archivos'];

function version(value) {
  if (typeof value !== 'string' || !VERSION.test(value) || value.length > 32) throw new Error('versión inválida');
  return value.split('.').map(BigInt);
}

function isOlder(first, second) {
  const left = version(first);
  const right = version(second);
  const i = left.findIndex((part, index) => part !== right[index]);
  return i >= 0 && left[i] < right[i];
}

function key(pem, privateKey) {
  const k = privateKey ? createPrivateKey(pem) : createPublicKey(pem);
  if (k.asymmetricKeyType !== 'ed25519') throw new Error('la clave debe ser Ed25519');
  return k;
}

function validate(manifest, now) {
  const { version: latest, min_supported: min, fecha_expira: deadline, archivos } = manifest;
  const expires = Date.parse(deadline);
  if (isOlder(latest, min) || expires <= now || expires > now + 30 * DAY
      || !Number.isFinite(expires) || new Date(expires).toISOString() !== deadline) {
    throw new Error('versión mínima o vigencia inválida');
  }
  if (!Array.isArray(archivos) || archivos.length === 0 || archivos.length > PLATFORM.size) {
    throw new Error('indica entre uno y tres paquetes');
  }
  const platforms = new Set();
  const paths = new Set();
  for (const a of archivos) {
    const allowedPath = `/versiones/${latest}/`;
    if (!PLATFORM.has(a.plataforma) || platforms.has(a.plataforma) || paths.has(a.url)
        || typeof a.url !== 'string' || !a.url.startsWith(allowedPath)
        || !/^Ferimenty-[\w.-]+\.(zip|exe|msi)$/.test(a.url.slice(allowedPath.length))
        || (a.plataforma === 'macos-arm64' && !a.url.endsWith('.zip'))
        || !/^[\da-f]{64}$/.test(a.sha256) || !Number.isSafeInteger(a['tamaño']) || a['tamaño'] <= 0) {
      throw new Error('paquete inválido');
    }
    platforms.add(a.plataforma);
    paths.add(a.url);
  }
}

async function fingerprint(path) {
  const hash = createHash('sha256');
  let size = 0;
  for await (const chunk of createReadStream(path)) {
    hash.update(chunk);
    size += chunk.byteLength;
  }
  return { sha256: hash.digest('hex'), tamaño: size };
}

export async function signRelease({ latest, minimum, expires, packages, privatePem }, now = Date.now()) {
  version(latest);
  const archivos = [];
  for (const [plataforma, path] of packages) {
    if (!(await stat(path)).isFile()) throw new Error('se esperaba un archivo de versión');
    archivos.push({ plataforma, url: `/versiones/${latest}/${basename(path)}`, ...await fingerprint(path) });
  }
  const manifest = { version: latest, min_supported: minimum, fecha_expira: expires, archivos };
  validate(manifest, now);
  const payload = Buffer.from(JSON.stringify(manifest));
  return { carga: payload.toString('base64url'), firma: sign(null, payload, key(privatePem, true)).toString('base64url') };
}

// Verificador de referencia para pruebas de publicación. El cliente debe anclar su propia clave.
export function verifyRelease({ carga, firma }, { publicPem, installed, accepted = installed, now = Date.now() }) {
  if (typeof carga !== 'string' || typeof firma !== 'string' || carga.length > 16_384 || firma.length !== 86) {
    throw new Error('sobre inválido');
  }
  const payload = Buffer.from(carga, 'base64url');
  if (!verify(null, payload, key(publicPem, false), Buffer.from(firma, 'base64url'))) throw new Error('firma inválida');
  const manifest = JSON.parse(payload.toString('utf8'));
  if (Object.keys(manifest).length !== SIGNED_KEYS.length || SIGNED_KEYS.some((k) => !Object.hasOwn(manifest, k))) {
    throw new Error('manifiesto inválido');
  }
  validate(manifest, now);
  if (isOlder(manifest.version, accepted) || isOlder(manifest.version, installed)) throw new Error('versión anterior');
  if (isOlder(installed, manifest.min_supported)) throw new Error('la versión instalada requiere una actualización manual');
  return manifest;
}

export async function verifyPackage(path, entry) {
  const file = await fingerprint(path);
  return file.tamaño === entry.tamaño && file.sha256 === entry.sha256;
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const [latest, minimum, expires, keyPath, out, ...args] = process.argv.slice(2);
  if (!keyPath || !out || args.length === 0 || args.length % 2) {
    throw new Error('uso: node deploy/cloud/release-manifest.mjs VERSION MIN_SUPPORTED EXPIRA_ISO CLAVE_PEM SALIDA [PLATAFORMA ARCHIVO]...');
  }
  const packages = [];
  for (let i = 0; i < args.length; i += 2) packages.push([args[i], args[i + 1]]);
  const envelope = await signRelease({ latest, minimum, expires, packages, privatePem: await readFile(keyPath) });
  await writeFile(out, JSON.stringify(envelope) + '\n', { flag: 'wx' });
}
