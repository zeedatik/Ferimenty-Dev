import { execFileSync } from 'node:child_process';
import { generateKeyPairSync } from 'node:crypto';
import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { signRelease } from '../../cloud/release-manifest.mjs';

const dir = await mkdtemp(join(tmpdir(), 'ferimenty-mac-update-'));
try {
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  const privatePem = privateKey.export({ type: 'pkcs8', format: 'pem' });
  const rawKey = Buffer.from(publicKey.export({ format: 'jwk' }).x, 'base64url').toString('base64');
  async function fixture(variant, version) {
    const app = join(dir, variant, 'Ferimenty.app');
    await mkdir(join(app, 'Contents/MacOS'), { recursive: true });
    await writeFile(join(app, 'Contents/MacOS/Ferimenty'), '#!/bin/sh\nprintf %s ' + variant + ' > "$1"\n', { mode: 0o755 });
    await writeFile(join(app, 'Contents/Info.plist'), `<?xml version="1.0" encoding="UTF-8"?>
      <plist version="1.0"><dict>
        <key>CFBundleIdentifier</key><string>com.zeedatik.ferimenty</string>
        <key>CFBundleExecutable</key><string>Ferimenty</string>
        <key>CFBundlePackageType</key><string>APPL</string>
        <key>LSBackgroundOnly</key><true/>
        <key>CFBundleShortVersionString</key><string>${version}</string>
        <key>FerimentyUpdatesOrigin</key><string>https://updates.example.test</string>
        <key>FerimentyUpdatesKey</key><string>${rawKey}</string>
      </dict></plist>`);
    return app;
  }
  const installed = await fixture('old', '0.1.0');
  const distribution = await fixture('new', '0.2.0');
  const archive = join(dir, 'Ferimenty-0.2.0-macos-arm64.zip');
  execFileSync('/usr/bin/ditto', ['-c', '-k', '--keepParent', distribution, archive]);
  const payload = await signRelease({
    latest: '0.2.0', minimum: '0.1.0', expires: new Date(Date.now() + 86_400_000).toISOString(),
    packages: [['macos-arm64', archive]], privatePem,
  });
  const manifest = join(dir, 'actualizacion.json');
  await writeFile(manifest, JSON.stringify(payload));
  const bin = join(dir, 'swift-smoke');
  execFileSync('xcrun', ['swiftc', '-swift-version', '5', '-parse-as-library',
    'deploy/macos/Update.swift', 'deploy/macos/tests/UpdateSmoke.swift', '-o', bin], { stdio: 'inherit' });
  execFileSync(bin, [installed, manifest, archive], { stdio: 'inherit' });
} finally {
  await rm(dir, { recursive: true, force: true });
}
