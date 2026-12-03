import assert from 'node:assert/strict';
import { generateKeyPairSync } from 'node:crypto';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { signRelease, verifyPackage, verifyRelease } from './release-manifest.mjs';

test('publicación firmada y verificación de plataformas, contenido, fecha y versión', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'ferimenty-release-'));
  try {
    const mac = join(dir, 'Ferimenty-0.2.0-macos-arm64.zip');
    const win = join(dir, 'Ferimenty-0.2.0-windows-x64.exe');
    await Promise.all([writeFile(mac, 'example-mac'), writeFile(win, 'example-win')]);
    const { privateKey, publicKey } = generateKeyPairSync('ed25519');
    const privatePem = privateKey.export({ format: 'pem', type: 'pkcs8' });
    const publicPem = publicKey.export({ format: 'pem', type: 'spki' });
    const now = Date.parse('2026-11-28T00:00:00.000Z');
    const manifest = await signRelease({
      latest: '0.2.0', minimum: '0.1.0', expires: '2026-12-01T00:00:00.000Z',
      packages: [['macos-arm64', mac], ['windows-x64', win]], privatePem,
    }, now);
    const options = { publicPem, installed: '0.1.0', now };
    const release = verifyRelease(manifest, options);
    assert.equal(release.archivos.length, 2);
    assert.ok(await verifyPackage(mac, release.archivos[0]));
    assert.ok(await verifyPackage(win, release.archivos[1]));
    await writeFile(mac, 'altered-mac');
    assert.equal(await verifyPackage(mac, release.archivos[0]), false);
    const altered = { ...manifest, carga: 'A' + manifest.carga.slice(1) };
    assert.throws(() => verifyRelease(altered, options), /firma inválida/);
    assert.throws(() => verifyRelease(manifest, { ...options, accepted: '0.3.0' }), /versión anterior/);
    assert.throws(() => verifyRelease(manifest, { ...options, now: Date.parse(release.fecha_expira) }), /vigencia/);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
