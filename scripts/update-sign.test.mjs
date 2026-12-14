import test from 'node:test';
import assert from 'node:assert/strict';
import { generateKeyPairSync, createPublicKey } from 'node:crypto';
import { signHex, verifyHex } from './update-sign.mjs';

const { privateKey, publicKey } = generateKeyPairSync('ed25519');
const pem = privateKey.export({ type: 'pkcs8', format: 'pem' });
const pub = publicKey.export({ type: 'spki', format: 'der' }).subarray(-32).toString('hex');

test('assina e a chave pública crua de 32 bytes confere', () => {
  const data = Buffer.from('abc  arbor-1.0.0-linux-x86_64\n');
  const sig = signHex(pem, data);
  assert.equal(sig.length, 128);
  assert.ok(verifyHex(pub, data, sig));
});

test('soma adulterada não confere com a assinatura original', () => {
  const sig = signHex(pem, Buffer.from('original\n'));
  assert.equal(verifyHex(pub, Buffer.from('trocada\n'), sig), false);
});
