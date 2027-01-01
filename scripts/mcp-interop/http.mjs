// The pinned Memory server chooses an unused loopback port. Its 2025
// transport is stateless. Stateful retirement is tested in core/tests.
import { startHttpServer } from './node_modules/@modelcontextprotocol/server-memory/dist/http.js';
import { resolve } from 'node:path';

const app = await startHttpServer(resolve('graph.jsonl'), { host: '127.0.0.1', port: 0 });
try {
  process.stdout.write(app.url + '\n');
  for await (const _ of process.stdin) break;
} finally {
  await app.close();
}
