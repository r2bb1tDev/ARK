import fs from 'node:fs';import path from 'node:path';import {fileURLToPath} from 'node:url';import {createHash} from 'node:crypto';
import {parseStaticMesh} from '../../../ARK-Pocket-P1/src/pocket-core.mjs';
const dir=path.dirname(fileURLToPath(import.meta.url)),glb=fs.readFileSync(path.resolve(dir,'../../../frontend/assets/edu-001.glb')),sha=createHash('sha256').update(glb).digest('hex');
if(sha!=='9966b234cb846f7a06bca7516ea3f012dca5e8edc650c7126f36094c401dbedf')throw Error('Unexpected educational model');
const m=parseStaticMesh(glb);if(m.faces.length!==1156||m.groups.length!==12)throw Error('Unexpected geometry');
const faces=m.faces.map(f=>f.pts.map(q=>q.map((v,i)=>Math.round((v-m.center[i])/m.extent*1e4)/1e4)));
let html=fs.readFileSync(path.join(dir,'phone-template.html'),'utf8').replace(/\r\n?/g,'\n').replace('__MESH__',JSON.stringify(faces));
const s=html.match(/<script>([\s\S]*?)<\/script>/)[1],css=html.match(/<style>([\s\S]*?)<\/style>/)[1],hash=x=>'sha256-'+createHash('sha256').update(x).digest('base64');
html=html.replace('__SCRIPT_SHA__',hash(s)).replace('__STYLE_SHA__',hash(css));
fs.writeFileSync(path.join(dir,'ARK-HoloStation-Phone-Test.html'),html);
console.log(JSON.stringify({bytes:Buffer.byteLength(html),sha256:createHash('sha256').update(html).digest('hex'),sourceModel:sha,triangles:m.faces.length,groups:m.groups.length}))