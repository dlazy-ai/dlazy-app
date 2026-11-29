import { readFileSync } from 'node:fs';

const [tag] = process.argv.slice(2);
const read = (file) => readFileSync(new URL(file, import.meta.url), 'utf8');
const packageVersion = JSON.parse(read('../package.json')).version;
const tauriVersion = JSON.parse(read('../src-tauri/tauri.conf.json')).version;
const cargoVersion = read('../src-tauri/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)?.[1];
const lockedVersion = read('../src-tauri/Cargo.lock').match(/^name = "dlazy-desktop"\r?\nversion = "([^"]+)"/m)?.[1];

if (!/^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(tag ?? '') ||
    ![packageVersion, tauriVersion, cargoVersion, lockedVersion].every((version) => tag === 'v' + version)) {
  console.error('Expected a vX.Y.Z tag matching package.json, tauri.conf.json, Cargo.toml and Cargo.lock.');
  process.exit(1);
}
