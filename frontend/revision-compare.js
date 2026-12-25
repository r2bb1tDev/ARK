'use strict';
const ArkRevisionCompare=(()=>{
const fields=['title','source','version','type','text'];
function compare(before,current){
 if(!before||!current||before.id!==current.id)throw Error('Different document IDs');
 const metadata=fields.slice(0,4).map(k=>({field:k,before:String(before[k]??''),after:String(current[k]??''),changed:before[k]!==current[k]}));
 const a=String(before.text??''),b=String(current.text??'');
 if(a.length>80000||b.length>80000)throw Error('Revision text bound exceeded');
 if(a===b)return{metadata,changed:a!==b,mode:'IDENTICAL_TEXT',rows:[{kind:'same',text:a}]};
 const x=a.split('\n'),y=b.split('\n');let lo=0;while(lo<x.length&&lo<y.length&&x[lo]===y[lo])lo++;let tail=0;while(tail<x.length-lo&&tail<y.length-lo&&x[x.length-1-tail]===y[y.length-1-tail])tail++;
 const aa=x.slice(lo,x.length-tail),bb=y.slice(lo,y.length-tail),rows=[];if(lo)rows.push({kind:'same',text:x.slice(0,lo).join('\n')});
 if(aa.length*bb.length<=62500&&aa.length<=250&&bb.length<=250){
  const n=bb.length+1,dp=new Uint16Array((aa.length+1)*n);
  for(let i=aa.length-1;i>=0;i--)for(let j=bb.length-1;j>=0;j--)dp[i*n+j]=aa[i]===bb[j]?1+dp[(i+1)*n+j+1]:Math.max(dp[(i+1)*n+j],dp[i*n+j+1]);
  let i=0,j=0;while(i<aa.length||j<bb.length){if(i<aa.length&&j<bb.length&&aa[i]===bb[j]){rows.push({kind:'same',text:aa[i++]});j++}else if(j===bb.length||(i<aa.length&&dp[(i+1)*n+j]>=dp[i*n+j+1]))rows.push({kind:'removed',text:aa[i++]});else rows.push({kind:'added',text:bb[j++]})}
 }else{if(aa.length)rows.push({kind:'removed',text:aa.join('\n')});if(bb.length)rows.push({kind:'added',text:bb.join('\n')})}
 if(tail)rows.push({kind:'same',text:x.slice(x.length-tail).join('\n')});
 return{metadata,changed:true,mode:aa.length*bb.length<=62500&&aa.length<=250&&bb.length<=250?'BOUNDED_LINE_DIFF':'COARSE_CHANGED_BLOCK',rows}
}
return{compare};
})();
if(typeof module!=='undefined')module.exports=ArkRevisionCompare;
