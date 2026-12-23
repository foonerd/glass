'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const net = require('net');
const { watch, AFTER_MS } = require('../alive');

test('a link asks for a sign of life after five seconds of silence', () => {
  const asked = [];
  assert.equal(watch({ setKeepAlive(on, after) { asked.push([on, after]); } }), true);
  assert.deepEqual(asked, [[true, 5000]]);
  assert.equal(AFTER_MS, 5000);
});

test('a link that cannot ask is said so and left as it was', () => {
  assert.equal(watch({ setKeepAlive() { throw new Error('not a socket'); } }), false);
  assert.equal(watch({}), false);
});

test('a real link over TCP takes the ask, at the player\'s end as a remote\'s arrives', async () => {
  const taken = await new Promise((resolve, reject) => {
    const server = net.createServer((conn) => {
      const answer = watch(conn);
      conn.destroy();
      server.close(() => resolve(answer));
    });
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const client = net.connect(server.address().port, '127.0.0.1');
      client.on('error', () => { /* the server's end closes first */ });
      client.on('close', () => { /* done */ });
    });
  });
  assert.equal(taken, true);
});
