import fs from 'node:fs';import path from 'node:path';import {fileURLToPath} from 'node:url';import {createHash} from 'node:crypto';
const dir=path.dirname(fileURLToPath(import.meta.url)),f=n=>fs.readFileSync(path.join(dir,n),'utf8').replace(/\r\n?/g,'\n'),hash=x=>'sha256-'+createHash('sha256').update(x).digest('base64');
let html=f('airr-template.html').replace('__MATH__',f('airr-math.mjs').replace(/^export /gm,''));
const js=html.match(/<script>([\s\S]*?)<\/script>/)[1],css=html.match(/<style>([\s\S]*?)<\/style>/)[1];html=html.replace('__SCRIPT_SHA__',hash(js)).replace('__STYLE_SHA__',hash(css));
fs.writeFileSync(path.join(dir,'ARK-AIRR-Optics-Lab.html'),html);console.log(JSON.stringify({bytes:Buffer.byteLength(html),sha256:createHash('sha256').update(html).digest('hex')}));