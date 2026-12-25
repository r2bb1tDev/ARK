#!/usr/bin/env node
import fs from 'node:fs';import {Core,startLoopback,verifyCoreIndex} from './core.mjs';
const [cmd,root,...args]=process.argv.slice(2),token=process.env.ARK_CORE_TOKEN||'';
function out(v){console.log(JSON.stringify(v,null,2))}
try{
 if(!cmd||!root)throw Error('Usage: init|pin|revoke|stage|review-preview|review-confirm|rotate-preview|rotate-confirm|sign-index|verify-index|list|serve ROOT ... (ARK_CORE_TOKEN env for role)');
 if(cmd==='init'){if(args.length)throw Error('init ROOT');const {tokens}=Core.initialize(root);out({warning:'Store these private tokens securely; do not share. Displayed once.',tokens})}
 else if(cmd==='verify-index'&&(args.length===2||args.length===3)){const bound=(p,max)=>{const st=fs.lstatSync(p);if(!st.isFile()||st.isSymbolicLink()||st.size<1||st.size>max)throw Error('Invalid bounded input');return fs.readFileSync(p)};out(verifyCoreIndex(bound(root,1048576),bound(args[0],8192),args[1],args[2]?JSON.parse(bound(args[2],8192)):null))}
 else{const core=new Core(root);
  if(cmd==='pin'&&args.length===2)out(core.pin(token,args[0],args[1]));
  else if(cmd==='revoke'&&args.length===1)out(core.revoke(token,args[0]));
  else if(cmd==='stage'&&args.length===3)out(core.stage(token,args[0],args[1],args[2]));
  else if(cmd==='review-preview'&&args.length===3)out(core.reviewPreview(token,args[0],args[1],args[2]));
  else if(cmd==='review-confirm'&&args.length===2&&args[1]==='--confirm'){const st=fs.statSync(args[0]);if(!st.isFile()||st.size>8192)throw Error('Review preview too large');out(core.reviewConfirm(token,JSON.parse(fs.readFileSync(args[0],'utf8')),true))}
  else if(cmd==='rotate-preview'&&args.length===1)out(core.roleRotationPreview(token,args[0]));
  else if(cmd==='rotate-confirm'&&args.length===2&&args[1]==='--confirm'){const st=fs.lstatSync(args[0]);if(!st.isFile()||st.isSymbolicLink()||st.size>8192)throw Error('Invalid rotation preview file');out(core.rotateRole(token,JSON.parse(fs.readFileSync(args[0],'utf8')),true))}
  else if(cmd==='sign-index'&&args.length===4&&args[3]==='--confirm')out(core.signCurrentIndex(token,args[0],args[1],args[2],true));
  else if(cmd==='export-index'&&args.length===1)out(core.exportIndex(token,args[0]));
  else if(cmd==='list'&&(!args.length||(args.length===1&&args[0]==='--all')))out(core.list(token,args[0]==='--all'));
  else if(cmd==='serve'&&args.length<=1){core.auth(token,['admin']);const s=await startLoopback(core,args.length?Number(args[0]):0);out({address:'127.0.0.1',port:s.address().port,read_only:true,public_network:false});process.on('SIGINT',()=>s.close(()=>process.exit(0)))}
  else throw Error('Unsupported or incomplete Core command')
 }
}catch(e){console.error(e.message);process.exitCode=1}