// CI input is PUBLIC key only. Never logs key material or touches a private key.
import {appendFileSync} from 'node:fs';
import {publisherFingerprint} from './prepare-release-feed.mjs';
const key=(process.env.ARK_PUBLISHER_PUBLIC_KEY_INPUT||'').trim();
const expected=(process.env.ARK_EXPECTED_PUBLISHER_FINGERPRINT||'').trim().toLowerCase();
try {
  if(process.env.GITHUB_ACTIONS!=='true'||!process.env.GITHUB_ENV) throw Error('GitHub Actions only');
  if(!/^[a-f0-9]{64}$/.test(expected)||publisherFingerprint(key)!==expected) throw Error('Publisher fingerprint mismatch');
  if(!/^[A-Za-z0-9+/]+={0,2}$/.test(key)) throw Error('Invalid public key input');
  appendFileSync(process.env.GITHUB_ENV,`ARK_ENABLE_PUBLIC_UPDATES=yes\nARK_RELEASE_PUBLIC_KEY=${key}\nARK_EXPECTED_PUBLISHER_FINGERPRINT=${expected}\n`,'utf8');
  console.log('Validated owner public key fingerprint; no private key supplied.');
} catch(e){console.error('Release key configuration refused: '+e.message);process.exitCode=1;}
