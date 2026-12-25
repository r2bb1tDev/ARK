const finite=(x,lo,hi)=>typeof x==='number'&&Number.isFinite(x)&&x>=lo&&x<=hi;
const need=(b,msg)=>{if(!b)throw Error(msg)};
const close=(a,b,tol=.15)=>Number.isFinite(a)&&Number.isFinite(b)&&Math.abs(a-b)<=tol;
export function compareTrial(s,c,o){
 need(s?.schema==='ARK-AIRR-P1-SIZING-1'&&s.scope==='CONCEPT_ONLY_NOT_MANUFACTURING_GEOMETRY'&&s.verifiedHardware===false&&s.physicalValidation==='NOT_ESTABLISHED','Invalid sizing receipt');
 need(['USER_REPORTED_MEASUREMENTS','HYPOTHETICAL_EXAMPLE'].includes(s.dimensionOrigin)&&s.profile&&finite(s.sourceDepthMm,1,1000)&&finite(s.profile.sourceWidth,1,1000),'No bounded sizing geometry');
 need(c?.schema==='ARK-AIRR-P1-SOURCE-CALIBRATION-1'&&c.scope==='USER_REPORTED_SCREEN_MEASUREMENT'&&c.physicalProjectionVerified===false&&finite(c.measuredRulerMm,5,200)&&finite(c.sourceWidthMm,5,250)&&finite(c.sourceHeightMm,5,250)&&c.rulerCssPixels===200&&close(c.sourceCssPxPerMm,200/c.measuredRulerMm,1e-8),'Invalid source calibration receipt');
 need(o?.schema==='ARK-HOLO-OPTICAL-OBSERVATION-1'&&o.scope==='OBSERVER_REPORTED_UNVERIFIED'&&o.verifiedPhysicalAerialImage===false&&o.volumetric===false&&o.observations?.prototype==='P1_AIRR','P1 observer report required; P0 reflection is not AIRR evidence');
 const checks=[{id:'reported_component_dimensions',ok:s.dimensionOrigin==='USER_REPORTED_MEASUREMENTS'},{id:'ideal_geometry',ok:s.status==='IDEAL_GEOMETRY_ONLY'},{id:'source_dimensions',ok:close(c.sourceWidthMm,s.profile.sourceWidth)&&close(c.sourceHeightMm,s.sourceDepthMm)},{id:'profile_attached',ok:!!o.idealProfile?.profile&&o.idealProfile.notMeasured===true}];
 const modelKeys=['sourceWidth','distance','aperture','retroX','retroTop','retroBottom','sourceTiltDeg'];
 checks.push({id:'ideal_profile_matches',ok:!!o.idealProfile&&modelKeys.every(k=>close(o.idealProfile.profile?.[k],s.profile[k]))&&close(o.idealProfile.conceptDepth?.sourceDepthMm,s.sourceDepthMm)&&close(o.idealProfile.conceptDepth?.opticalElementDepthMm,s.opticalDepthMm)});
 const b=o.observations;
 checks.push({id:'reported_visibility',ok:['clear','weak','none'].includes(b.visibility)},{id:'reported_position',ok:['front','under','side','other'].includes(b.observerPosition)},{id:'reported_ambient',ok:['dark','dim','room','bright'].includes(b.ambient)},{id:'reported_detail',ok:['clear','partial','none'].includes(b.detailVisibility)},{id:'reported_ghosting',ok:['none','present'].includes(b.ghostImage)});
 const statements={ambient:b.ambient??null,visibility:b.visibility??null,observerPosition:b.observerPosition??null,detailVisibility:b.detailVisibility??null,ghostImage:b.ghostImage??null,ambientLux:finite(b.ambientLux,0,1000000)?b.ambientLux:null,eyeDistanceMm:finite(b.eyeDistanceMm,1,10000)?b.eyeDistanceMm:null};
 const issues=checks.filter(q=>!q.ok).map(q=>q.id),status=s.dimensionOrigin==='HYPOTHETICAL_EXAMPLE'?'HYPOTHETICAL_ONLY':issues.length?'INCOMPLETE_OR_MISMATCH':'REPORTED_CONSISTENT_UNVERIFIED';
 return {schema:'ARK-AIRR-P1-TRIAL-COMPARISON-1',scope:'LOCAL_RECEIPT_CONSISTENCY_ONLY',status,checks,issues,reported:statements,physicalProjectionVerified:false,volumetricVerified:false,technicalSafetyCertified:false}
}
