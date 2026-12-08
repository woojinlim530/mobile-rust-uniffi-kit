import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { scaffoldProject } from '../scripts/init-mobile-crate.mjs';

test('init-mobile-crate renames crate, iOS Package.swift, and Android Gradle namespace cleanly', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'mobilerust-test-'));
  try {
    const out = join(dir, 'acme-core');
    const info = await scaffoldProject({
      name: 'acme_sync_core',
      pkg: 'com.acme.sync',
      outDir: out,
      rootDir: resolve('.'),
    });
    assert.equal(info.crateName, 'acme_sync_core');
    assert.equal(info.swiftPackage, 'AcmeSyncCoreKit');
    assert.equal(info.androidNamespace, 'com.acme.sync');

    const cargo = await readFile(join(out, 'crates', 'mobile_core', 'Cargo.toml'), 'utf8');
    assert.match(cargo, /name = "acme_sync_core"/);

    const gradle = await readFile(join(out, 'android', 'mobilecore-android', 'build.gradle.kts'), 'utf8');
    assert.match(gradle, /namespace = "com\.acme\.sync"/);

    const swift = await readFile(join(out, 'ios', 'Package.swift'), 'utf8');
    assert.match(swift, /name: "AcmeSyncCoreKit"/);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
