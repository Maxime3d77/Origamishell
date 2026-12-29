import test from 'node:test';
import assert from 'node:assert/strict';
import { openTerminal } from '../src/terminal-open.js';

const fingerprint = 'SHA256:' + 'A'.repeat(43);
const unknown = 'SSH_HOST_UNKNOWN:' + fingerprint;
const request = { id: 'tab', mode: 'ssh', host: { address: 'test.invalid', port: 22 }, allow_interactive: true };

function fixture(errors, overrides = {}) {
  const calls = [], events = [], prompts = [];
  class Channel {
    constructor(callback) { this.onmessage = callback; }
  }
  const options = {
    Channel, manualCredential: null, isCurrent: () => true,
    onOutput: event => events.push(event),
    confirm: text => { prompts.push(text); return true; },
    async invoke(command, args) {
      assert.equal(command, 'session_open');
      calls.push(args);
      const error = errors.shift();
      if (error) {
        args.output.onmessage = undefined;
        throw error;
      }
      args.output.onmessage?.({ type: 'auth_challenge' });
      args.output.onmessage?.({ type: 'data', base64: 'JA==' });
    },
    ...overrides,
  };
  return { calls, events, prompts, options };
}

test('first SSH approval gets a fresh channel for challenges and terminal data', async () => {
  const { calls, events, prompts, options } = fixture([unknown]);
  assert.equal(await openTerminal(request, options), true);
  assert.equal(calls.length, 2);
  assert.notEqual(calls[0].output, calls[1].output);
  assert.equal(calls[0].request.trusted_fingerprint, undefined);
  assert.deepEqual(calls[1].request, { ...request, trusted_fingerprint: fingerprint });
  assert.equal(prompts.length, 1);
  assert.ok(prompts[0].includes(fingerprint));
  assert.deepEqual(events.map(e => e.type), ['auth_challenge', 'data']);
});

test('known SSH host opens once without a prompt', async () => {
  const { calls, events, prompts, options } = fixture([]);
  await openTerminal(request, options);
  assert.equal(calls.length, 1);
  assert.equal(prompts.length, 0);
  assert.equal(events.length, 2);
});

test('refusal, changed key, automatic reconnect and closed tab cannot approve a new host', async () => {
  const refused = fixture([unknown], { confirm: () => false });
  await assert.rejects(openTerminal(request, refused.options), /non approuvée/);
  assert.equal(refused.calls.length, 1);
  for (const [error, interactive] of [['SSH_HOST_CHANGED', true], [unknown, false]]) {
    const { calls, options, prompts } = fixture([error]);
    await assert.rejects(openTerminal({ ...request, allow_interactive: interactive }, options), e => e === error);
    assert.equal(calls.length, 1);
    assert.equal(prompts.length, 0);
  }
  let active = true;
  const closed = fixture([unknown], { isCurrent: () => active, confirm: () => { active = false; return true; } });
  assert.equal(await openTerminal(request, closed.options), false);
  assert.equal(closed.calls.length, 1);
});

test('a second error propagates without another approval or retry', async () => {
  const { calls, options, prompts } = fixture([unknown, unknown]);
  await assert.rejects(openTerminal(request, options), e => e === unknown);
  assert.equal(calls.length, 2);
  assert.equal(prompts.length, 1);
});
