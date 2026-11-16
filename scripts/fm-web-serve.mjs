// A static server for dist-fm (the Flyer Map 7 web app): node scripts/fm-web-serve.mjs [port]   (default 8170)
import { fileURLToPath } from 'node:url';
import { serve } from './rs-web-serve.mjs';

const port = Number(process.argv[2] ?? 8170);
await serve(fileURLToPath(new URL('../dist-fm/', import.meta.url)), port);
console.log(`dist-fm on http://localhost:${port}/`);
