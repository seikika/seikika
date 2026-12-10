#!/usr/bin/env node
import { mkdir, open, readFile, rmdir, unlink } from 'node:fs/promises';
import { join } from 'node:path';

const usage = 'Usage: seikika-connector-init DIR\nCreate connector.mjs and seikika.yaml in a new directory.';
const args = process.argv.slice(2);

async function init(directory) {
  // The exclusive directory creation also serializes concurrent initializers.
  await mkdir(directory);
  const created = [];
  try {
    for (const name of ['connector.mjs', 'seikika.yaml']) {
      const contents = await readFile(new URL('./starter/' + name, import.meta.url));
      const path = join(directory, name);
      const file = await open(path, 'wx');
      created.push(path);
      try {
        await file.writeFile(contents);
      } finally {
        await file.close();
      }
    }
  } catch (error) {
    for (const path of created) await unlink(path);
    await rmdir(directory);
    throw error;
  }
  console.log('Created connector.mjs and seikika.yaml. From the new directory, run:\n' +
    '  seikika connector test --name example --portal . -- node connector.mjs\n' +
    '  seikika connector drive --kinds example-item -- node connector.mjs');
}

if (args.length === 1 && ['--help', '-h'].includes(args[0])) {
  console.log(usage);
} else if (args.length !== 1 || !args[0] || args[0].startsWith('-')) {
  console.error(usage);
  process.exitCode = 2;
} else {
  try {
    await init(args[0]);
  } catch (error) {
    console.error(error.code === 'EEXIST' ? 'Destination already exists. Choose a new directory.' : error.message);
    process.exitCode = 1;
  }
}
