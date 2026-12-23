// A fake of the Claude API for the browser tests: answers `POST /v1/messages` with what the test queued before
// (`POST /__next`), and tells what it was asked (`GET /__requests`). Never talks to the real API.
// Usage: node e2e/claude-mock.mjs <port-file>; the chosen port is written to that file.
import { createServer } from 'node:http';
import { writeFileSync } from 'node:fs';

const queue = [];
const requests = [];
const readBody = (req) =>
  new Promise((done) => {
    let data = '';
    req.on('data', (c) => (data += c));
    req.on('end', () => done(data));
  });
const send = (res, status, body) => {
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(JSON.stringify(body));
};

const server = createServer(async (req, res) => {
  const body = await readBody(req);
  if (req.method === 'POST' && req.url === '/__next') {
    queue.push(JSON.parse(body));
    return send(res, 200, { queued: queue.length });
  }
  if (req.method === 'GET' && req.url === '/__requests') return send(res, 200, requests);
  if (req.method === 'POST' && req.url === '/v1/messages') {
    requests.push({ key: req.headers['x-api-key'], body: JSON.parse(body) });
    const next = queue.shift() ?? { status: 500 };
    if (next.delay) await new Promise((d) => setTimeout(d, next.delay));
    if (next.status && next.status !== 200) return send(res, next.status, { type: 'error', error: { type: 'api_error', message: 'internal details' } });
    return send(res, 200, {
      id: 'msg_test',
      type: 'message',
      role: 'assistant',
      model: JSON.parse(body).model,
      content: [{ type: 'text', text: next.text ?? '<result></result>' }],
      stop_reason: 'end_turn',
      usage: { input_tokens: 1, output_tokens: 1 },
    });
  }
  send(res, 404, {});
});
// Ends with the script that started it, also when that script is killed.
const parent = process.ppid;
setInterval(() => { if (process.ppid !== parent) process.exit(0); }, 500).unref();
server.listen(0, '127.0.0.1', () => writeFileSync(process.argv[2], String(server.address().port)));
