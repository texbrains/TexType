// Pinned downloads for the package and the installer: a file fetched once into target/downloads, kept only when its
// size and SHA-256 are the pinned ones, and files taken out of it (a zip: a NuGet package, the NSIS release), each
// checked again when pinned. Downloads go through the system's curl, which honours HTTPS_PROXY; a zip is read with
// Node's zlib, so the result does not depend on the machine's unzip tools.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { closeSync, createReadStream, existsSync, mkdirSync, openSync, readSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { inflateRawSync } from 'node:zlib';

const root = join(fileURLToPath(new URL('.', import.meta.url)), '..');
const downloads = join(root, 'target', 'downloads');

async function sha256File(path) {
  const hash = createHash('sha256');
  await new Promise((done, fail) => createReadStream(path).on('data', (chunk) => hash.update(chunk)).on('end', done).on('error', fail));
  return hash.digest('hex');
}

async function matches(path, size, sha256) {
  return existsSync(path) && statSync(path).size === size && (await sha256File(path)) === sha256;
}

function curl() {
  const system = process.env.SystemRoot && join(process.env.SystemRoot, 'System32', 'curl.exe');
  return system && existsSync(system) ? system : 'curl';
}

/** A pinned file ({ url, name, size, sha256 }) in target/downloads, downloaded when missing or wrong; its path. */
export async function pinned({ url, name, size, sha256 }) {
  const path = join(downloads, name);
  if (await matches(path, size, sha256)) return path;
  mkdirSync(downloads, { recursive: true });
  const part = `${path}.part`;
  rmSync(part, { force: true });
  const proxy = process.env.HTTPS_PROXY || process.env.https_proxy || process.env.ALL_PROXY || process.env.all_proxy;
  const args = ['--fail', '--location', '--silent', '--show-error', '--retry', '3', '--connect-timeout', '30', '--output', part];
  if (proxy) args.push('--proxy', proxy);
  console.log(`downloading ${url}${proxy ? ` (proxy ${proxy})` : ''}`);
  const run = spawnSync(curl(), [...args, url], { stdio: 'inherit' });
  if (run.error) throw new Error(`curl could not start: ${run.error.message}`);
  if (run.status !== 0) throw new Error(`download failed (curl exit ${run.status}): ${url}`);
  const got = statSync(part).size;
  const hash = await sha256File(part);
  if (got !== size || hash !== sha256) {
    rmSync(part, { force: true });
    throw new Error(`${name}: got ${got} bytes, SHA-256 ${hash}; pinned ${size} bytes, ${sha256}`);
  }
  renameSync(part, path);
  return path;
}

function readAt(fd, position, length) {
  const buffer = Buffer.alloc(length);
  for (let done = 0; done < length; ) {
    const count = readSync(fd, buffer, done, length - done, position + done);
    if (count === 0) throw new Error('unexpected end of the zip file');
    done += count;
  }
  return buffer;
}

// The zip's central directory: name -> entry (no zip64; the files here are far below 4 GB).
function entries(fd, fileSize) {
  const tailLength = Math.min(fileSize, 22 + 0xffff);
  const tail = readAt(fd, fileSize - tailLength, tailLength);
  let end = -1;
  for (let i = tail.length - 22; i >= 0 && end < 0; i -= 1) if (tail.readUInt32LE(i) === 0x06054b50) end = i;
  if (end < 0) throw new Error('not a zip file');
  const count = tail.readUInt16LE(end + 10);
  const offset = tail.readUInt32LE(end + 16);
  if (offset === 0xffffffff || count === 0xffff) throw new Error('zip64 is not supported');
  const directory = readAt(fd, offset, tail.readUInt32LE(end + 12));
  const found = new Map();
  for (let i = 0, at = 0; i < count; i += 1) {
    if (directory.readUInt32LE(at) !== 0x02014b50) throw new Error('damaged zip directory');
    const nameLength = directory.readUInt16LE(at + 28);
    const name = directory.subarray(at + 46, at + 46 + nameLength).toString('utf8');
    found.set(name, {
      method: directory.readUInt16LE(at + 10),
      compressedSize: directory.readUInt32LE(at + 20),
      size: directory.readUInt32LE(at + 24),
      localOffset: directory.readUInt32LE(at + 42),
    });
    at += 46 + nameLength + directory.readUInt16LE(at + 30) + directory.readUInt16LE(at + 32);
  }
  return found;
}

function extract(fd, entry) {
  const local = readAt(fd, entry.localOffset, 30);
  if (local.readUInt32LE(0) !== 0x04034b50) throw new Error('damaged zip entry');
  const data = readAt(fd, entry.localOffset + 30 + local.readUInt16LE(26) + local.readUInt16LE(28), entry.compressedSize);
  if (entry.method === 0) return data;
  if (entry.method === 8) return inflateRawSync(data);
  throw new Error(`zip compression method ${entry.method} is not supported`);
}

function write(path, data) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(`${path}.tmp`, data);
  renameSync(`${path}.tmp`, path);
}

/** Pinned files ({ entry, name, size, sha256 }) taken out of the zip at `zip` into `out`. */
export function extractPinned(zip, files, out) {
  const fd = openSync(zip, 'r');
  try {
    const all = entries(fd, statSync(zip).size);
    for (const file of files) {
      const entry = all.get(file.entry);
      if (!entry) throw new Error(`${zip} has no ${file.entry}`);
      const data = extract(fd, entry);
      const hash = createHash('sha256').update(data).digest('hex');
      if (data.length !== file.size || hash !== file.sha256) {
        throw new Error(`${file.entry}: got ${data.length} bytes, SHA-256 ${hash}; pinned ${file.size} bytes, ${file.sha256}`);
      }
      write(join(out, file.name), data);
    }
  } finally {
    closeSync(fd);
  }
}

/** Every file under `prefix` in the zip at `zip`, into `out` (the prefix taken off). */
export function extractTree(zip, prefix, out) {
  const fd = openSync(zip, 'r');
  try {
    for (const [name, entry] of entries(fd, statSync(zip).size)) {
      if (!name.startsWith(prefix) || name.endsWith('/')) continue;
      write(join(out, name.slice(prefix.length)), extract(fd, entry));
    }
  } finally {
    closeSync(fd);
  }
}
