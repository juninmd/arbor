#!/usr/bin/env node
// Assinatura ed25519 do SHA256SUMS.txt (src/update/signature.rs). Só usa o módulo `crypto` do Node.
//   node scripts/update-sign.mjs keygen          gera o par; a privada sai em PEM, a pública em hex
//   node scripts/update-sign.mjs sign <arquivo>  lê a PEM em ARBOR_UPDATE_SIGNING_KEY e imprime a assinatura em hex
import { generateKeyPairSync, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';
import { readFileSync } from 'node:fs';

const hexOfPublic = (key) => key.export({ type: 'spki', format: 'der' }).subarray(-32).toString('hex');

export function signHex(pem, data) {
  return sign(null, data, createPrivateKey(pem)).toString('hex');
}

export function verifyHex(pubHex, data, sigHex) {
  const spki = Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), Buffer.from(pubHex, 'hex')]);
  return verify(null, data, createPublicKey({ key: spki, format: 'der', type: 'spki' }), Buffer.from(sigHex, 'hex'));
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [cmd, file] = process.argv.slice(2);
  if (cmd === 'keygen') {
    const { privateKey, publicKey } = generateKeyPairSync('ed25519');
    console.error('Guarde a chave PRIVADA como segredo ARBOR_UPDATE_SIGNING_KEY do repositório e nunca a commite.');
    console.error('Coloque a chave PÚBLICA em src/update/update-pubkey.hex.');
    console.log(privateKey.export({ type: 'pkcs8', format: 'pem' }));
    console.log(hexOfPublic(publicKey));
  } else if (cmd === 'sign' && file) {
    const pem = process.env.ARBOR_UPDATE_SIGNING_KEY;
    if (!pem) {
      console.error('ARBOR_UPDATE_SIGNING_KEY não definida');
      process.exit(2);
    }
    process.stdout.write(signHex(pem, readFileSync(file)) + '\n');
  } else {
    console.error('uso: update-sign.mjs keygen | sign <arquivo>');
    process.exit(1);
  }
}
