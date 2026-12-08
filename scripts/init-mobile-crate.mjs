#!/usr/bin/env node
/**
 * Zero-dependency CLI scaffolder to fork/rename the MobileRust UniFFI Kit
 * for a custom app crate name and reverse-DNS bundle/package identifier.
 *
 * Example:
 *   node scripts/init-mobile-crate.mjs --name acme_vault_core --pkg dev.acme.vault --out ./out/acme-core
 */
import { cp, mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i++) {
    const k = argv[i];
    if (k.startsWith('--')) {
      const key = k.slice(2);
      const val = argv[i + 1] && !argv[i + 1].startsWith('--') ? argv[++i] : 'true';
      args[key] = val;
    }
  }
  return args;
}

export async function scaffoldProject({ name, pkg, outDir, rootDir }) {
  if (!/^[a-z][a-z0-9_]{1,40}$/.test(name)) {
    throw new Error(`Invalid Rust crate name "${name}". Use lowercase snake_case, e.g. my_app_core.`);
  }
  if (!/^[a-z][a-z0-9]*(\.[a-z][a-z0-9]*){1,5}$/.test(pkg)) {
    throw new Error(`Invalid package id "${pkg}". Use reverse DNS, e.g. com.acme.app.`);
  }

  const pascal = name
    .split('_')
    .map((p) => p[0].toUpperCase() + p.slice(1))
    .join('');

  await mkdir(outDir, { recursive: true });
  for (const rel of ['Cargo.toml', 'crates', 'ios', 'android', 'scripts']) {
    const src = join(rootDir, rel);
    const dst = join(outDir, rel);
    await cp(src, dst, {
      recursive: true,
      filter: (p) => !p.includes('target') && !p.includes('jniLibs') && !p.includes('Generated'),
    });
  }

  const filesToPatch = [
    join(outDir, 'crates', 'mobile_core', 'Cargo.toml'),
    join(outDir, 'ios', 'Package.swift'),
    join(outDir, 'android', 'mobilecore-android', 'build.gradle.kts'),
    join(outDir, 'android', 'mobilecore-android', 'src', 'main', 'kotlin', 'dev', 'mobilerust', 'core', 'MobileCoreBridge.kt'),
    join(outDir, 'scripts', 'build_ios.sh'),
    join(outDir, 'scripts', 'build_android.sh'),
    join(outDir, 'scripts', 'build_android.ps1'),
  ];

  for (const f of filesToPatch) {
    let txt = await readFile(f, 'utf8');
    txt = txt
      .replaceAll('mobile_core', name)
      .replaceAll('dev.mobilerust.core', pkg)
      .replaceAll('MobileCore', pascal);
    await writeFile(f, txt, 'utf8');
  }

  return { crateName: name, swiftPackage: `${pascal}Kit`, androidNamespace: pkg, outDir };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const args = parseArgs(process.argv.slice(2));
  const rootDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
  if (!args.name || !args.pkg || !args.out) {
    console.error('Usage: node scripts/init-mobile-crate.mjs --name <snake_case> --pkg <com.domain.app> --out <dir>');
    process.exit(1);
  }
  const res = await scaffoldProject({
    name: args.name,
    pkg: args.pkg,
    outDir: resolve(args.out),
    rootDir,
  });
  console.log(JSON.stringify(res, null, 2));
}
