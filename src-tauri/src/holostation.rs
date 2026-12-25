//! Civil HoloStation P0 tabletop optical stand. Digital geometry only; no physical load/optics certification.
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::{collections::HashMap,io::Write,path::Path};
const KIT:&[u8]=include_bytes!("../../frontend/assets/holostation-kit.zip");
const KIT_SHA:&str="76ee9b6a85cb554def6beea63742cc8c423a6f9d822ff22bece64f7ff985b646";
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct Profile{
 pub screen_width_mm:f64,pub screen_depth_mm:f64,pub screen_body_height_mm:f64,
 pub plate_width_mm:f64,pub plate_length_mm:f64,pub plate_thickness_mm:f64,
 pub rail_width_mm:f64,pub side_clearance_mm:f64,pub screen_clearance_mm:f64,
 pub front_foot_mm:f64,pub rear_foot_mm:f64,pub front_stop_mm:f64,
 #[serde(rename="printerBedXmm")] pub printer_bed_x_mm:f64,#[serde(rename="printerBedYmm")] pub printer_bed_y_mm:f64,pub printer_height_mm:f64
}
#[derive(Debug,Serialize)]
pub struct Plan{pub status:&'static str,pub angle_deg:u32,pub print_copies:u32,pub rail_print_bounds_mm:[f64;3],pub inside_gap_mm:f64,pub projected_plate_depth_mm:f64,pub plate_estimated_kg:f64,pub triangles:usize,pub stl_sha256:String,pub physical_tests:&'static str}
type Pt=[f64;3];type Face=[usize;3];
fn bound(n:f64,lo:f64,hi:f64,label:&str)->Result<f64,String>{if !n.is_finite()||n<lo||n>hi{Err(format!("{label}: {lo}..{hi} mm"))}else{Ok(n)}}
fn sha(b:&[u8])->String{format!("{:x}",Sha256::digest(b))}
fn cross(a:[f64;2],b:[f64;2],c:[f64;2])->f64{(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])}
fn cap(q:&[[f64;2]])->Result<Vec<Face>,String>{let mut ids:Vec<usize>=(0..q.len()).collect();let mut out=vec![];
 while ids.len()>3{let n=ids.len();let mut found=false;for i in 0..n{let (a,b,c)=(ids[(i+n-1)%n],ids[i],ids[(i+1)%n]);if cross(q[a],q[b],q[c])<=1e-8{continue}
 if ids.iter().any(|&j|j!=a&&j!=b&&j!=c&&cross(q[a],q[b],q[j])>=-1e-8&&cross(q[b],q[c],q[j])>=-1e-8&&cross(q[c],q[a],q[j])>=-1e-8){continue}
 out.push([a,b,c]);ids.remove(i);found=true;break}if !found{return Err("Triangulation failed".into())}}
 out.push([ids[0],ids[1],ids[2]]);Ok(out)}
fn normal(a:Pt,b:Pt,c:Pt)->Result<Pt,String>{let u=[b[0]-a[0],b[1]-a[1],b[2]-a[2]];let v=[c[0]-a[0],c[1]-a[1],c[2]-a[2]];let k=[u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]];let len=(k[0]*k[0]+k[1]*k[1]+k[2]*k[2]).sqrt();if len<1e-8{return Err("Degenerate triangle".into())}Ok(k.map(|n|n/len))}
pub fn rail(p:&Profile)->Result<(Plan,Vec<u8>),String>{
 let sw=bound(p.screen_width_mm,70.,320.,"screen width")?;let sd=bound(p.screen_depth_mm,50.,170.,"screen depth")?;let sh=bound(p.screen_body_height_mm,4.,35.,"screen body")?;
 let pw=bound(p.plate_width_mm,120.,400.,"acrylic width")?;let pl=bound(p.plate_length_mm,80.,240.,"acrylic length")?;let pt=bound(p.plate_thickness_mm,2.,5.,"acrylic thickness")?;
 let rw=bound(p.rail_width_mm,22.,45.,"rail width")?;let clear=bound(p.side_clearance_mm,6.,20.,"side clearance")?;let gap=bound(p.screen_clearance_mm,5.,15.,"screen clearance")?;
 let front=bound(p.front_foot_mm,14.,25.,"front foot")?;let rear=bound(p.rear_foot_mm,14.,25.,"rear foot")?;let lip=bound(p.front_stop_mm,7.,12.,"front stop")?;
 let bx=bound(p.printer_bed_x_mm,120.,600.,"bed X")?;let by=bound(p.printer_bed_y_mm,120.,600.,"bed Y")?;let bz=bound(p.printer_height_mm,45.,600.,"build height")?;
 let run=pl/2f64.sqrt();let elev=sh+gap;let h=elev+run;let l=front+run+rear;let mass=pw*pl*pt*1.2e-6;
 if pw-2.*rw<sw+2.*clear{return Err("Plate too narrow: supports must remain outside display with clearance".into())}
 if run<sd+4.{return Err("Projected plate depth too short for measured screen".into())}
 if ((l+6.>bx||h+6.>by)&&(h+6.>bx||l+6.>by))||rw+6.>bz{return Err("Rail does not fit printer flat; use a smaller module or suitable larger printer".into())}
 if mass>0.6{return Err("P0 limits light acrylic to an estimated 0.6 kg; use a rated separate frame for large panels".into())}
 let mut poly=vec![[0.,0.]];
 if run>=90.{let ia=front+20.;let ib=front+run-30.;poly.extend([[ia,0.],[ia,elev],[ib,h-50.],[ib,0.]])}
 poly.extend([[l,0.],[l,h],[front+run,h],[front,elev],[front,elev+lip],[0.,elev+lip]]);
 let area=poly.iter().enumerate().map(|(i,a)|{let b=poly[(i+1)%poly.len()];a[0]*b[1]-a[1]*b[0]}).sum::<f64>()/2.;if area<=0.{return Err("Invalid cross section".into())}
 let n=poly.len();let cap=cap(&poly)?;let mut v=vec![];for x in [0.,rw]{for [y,z] in &poly{v.push([*y,*z,x])}} // rotated flat on side: (y,z,x), positive orientation
 let mut faces=vec![];for [a,b,c] in cap{faces.push([c,b,a]);faces.push([a+n,b+n,c+n]);}for i in 0..n{let j=(i+1)%n;faces.push([i,j,j+n]);faces.push([i,j+n,i+n]);}
 let mut edges:HashMap<(usize,usize),(usize,i32)>=HashMap::new();let mut vol=0.;
 for &[a,b,c] in &faces{normal(v[a],v[b],v[c])?;let [x,y,z]=v[a];let [u,w,t]=v[b];let [e,g,h]=v[c];vol+=(x*(w*h-t*g)+y*(t*e-u*h)+z*(u*g-w*e))/6.;
 for (i,j) in [(a,b),(b,c),(c,a)]{let e=edges.entry((i.min(j),i.max(j))).or_insert((0,0));e.0+=1;e.1+=if i<j{1}else{-1};}}
 if edges.values().any(|e|*e!=(2,0))||vol<=0.||(vol-area*rw).abs()>1e-5*vol{return Err("Mesh closure, orientation or volume failed".into())}
 let mut stl=vec![0u8;80];let header=b"ARK HoloStation P0 rail mm - print twice";stl[..header.len()].copy_from_slice(header);stl.extend((faces.len() as u32).to_le_bytes());
 for &[a,b,c] in &faces{for x in normal(v[a],v[b],v[c])?.into_iter().chain(v[a]).chain(v[b]).chain(v[c]){stl.extend((x as f32).to_le_bytes());}stl.extend(0u16.to_le_bytes());}
 let plan=Plan{status:"PASS_GEOMETRY_ONLY",angle_deg:45,print_copies:2,rail_print_bounds_mm:[l,h,rw],inside_gap_mm:pw-2.*rw,projected_plate_depth_mm:run,plate_estimated_kg:mass,triangles:faces.len(),stl_sha256:sha(&stl),physical_tests:"NOT PERFORMED"};Ok((plan,stl))
}
// Deterministic 3MF of the exact native, bounded civilian HoloStation rail.
// No arbitrary mesh input, machine commands, physical-validation claim or auto print.
pub fn rail_3mf(p:&Profile,expected_sha:&str)->Result<(serde_json::Value,Vec<u8>),String>{
 use std::fmt::Write as FmtWrite;
 let (plan,stl)=rail(p)?;if plan.stl_sha256!=expected_sha{return Err("Geometry changed; calculate again".into())}
 if stl.len()!=84+plan.triangles*50||plan.triangles>1024{return Err("Unexpected native rail geometry".into())}
 let mut vertices:Vec<[f32;3]>=Vec::new();let mut unique=HashMap::<[u32;3],usize>::new();let mut faces=Vec::<Face>::new();
 for record in stl[84..].chunks_exact(50){
  let mut face=[0usize;3];for (i,idx) in face.iter_mut().enumerate(){
   let mut point=[0f32;3];for (j,f) in point.iter_mut().enumerate(){let off=12+i*12+j*4;*f=f32::from_le_bytes(record[off..off+4].try_into().unwrap());if !f.is_finite()||*f<0.{return Err("Invalid native vertex".into())}if *f==0.{*f=0.;}}
   let key=point.map(f32::to_bits);*idx=*unique.entry(key).or_insert_with(||{let n=vertices.len();vertices.push(point);n});
  }
  if face[0]==face[1]||face[1]==face[2]||face[0]==face[2]{return Err("Degenerate indexed face".into())}
  faces.push(face);
 }
 let mut edges=HashMap::<(usize,usize),(usize,i32)>::new();for &[a,b,c] in &faces{for (i,j) in [(a,b),(b,c),(c,a)]{let e=edges.entry((i.min(j),i.max(j))).or_insert((0,0));e.0+=1;e.1+=if i<j{1}else{-1};}}
 if edges.values().any(|e|*e!=(2,0)){return Err("Indexed mesh is not closed and oriented".into())}
 let mut bounds=[0f64;3];for v in &vertices{for i in 0..3{bounds[i]=bounds[i].max(f64::from(v[i]));}}
 for (a,b) in bounds.iter().zip(plan.rail_print_bounds_mm){if (*a-b).abs()>0.00005{return Err("STL and dimensional plan differ".into())}}
 let mut model=String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><metadata name=\"Title\">ARK HoloStation P0 rail</metadata>");
 write!(model,"<metadata name=\"Description\">Geometry only; print two separate copies after independent physical review. Source native STL SHA-256: {}. Not load or optics certified.</metadata><resources><object id=\"1\" type=\"model\" name=\"HoloStation P0 rail\"><mesh><vertices>",plan.stl_sha256).map_err(|e|e.to_string())?;
 // f64 decimal formatting of exact f32 values, so both 64- and 32-bit readers recover source coordinates.
 for [x,y,z] in &vertices{write!(model,"<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>",f64::from(*x),f64::from(*y),f64::from(*z)).map_err(|e|e.to_string())?;}
 model.push_str("</vertices><triangles>");for &[a,b,c] in &faces{write!(model,"<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>").map_err(|e|e.to_string())?;}
 model.push_str("</triangles></mesh></object></resources><build><item objectid=\"1\"/></build></model>");
 const TYPES:&str=r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#;
 const RELS:&str=r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#;
 let mut writer=zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));let options=zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).last_modified_time(zip::DateTime::default());
 for (name,data) in [("[Content_Types].xml",TYPES.as_bytes()),("_rels/.rels",RELS.as_bytes()),("3D/3dmodel.model",model.as_bytes())]{writer.start_file(name,options).map_err(|e|e.to_string())?;writer.write_all(data).map_err(|e|e.to_string())?;}
 let output=writer.finish().map_err(|e|e.to_string())?.into_inner();
 Ok((serde_json::json!({"schema":"ARK-FABRICATOR-RECEIPT-1","revision":"HOLOSTATION-P0-1","status":"PASS_GEOMETRY_ONLY","model_kind":"CIVIL_LIGHT_ACRYLIC_RAIL","unit":"millimeter","source_stl_sha256":plan.stl_sha256,"export_3mf_sha256":sha(&output),"exact_mesh_bounds_mm":bounds,"vertices":vertices.len(),"triangles":faces.len(),"print_copies":2,"physical_validation":"NOT_PERFORMED","profile":p}),output))
}
pub fn fabricator_demo(dir:&Path)->Result<serde_json::Value,String>{
 let p:Profile=serde_json::from_value(serde_json::json!({"screenWidthMm":230,"screenDepthMm":150,"screenBodyHeightMm":12,"plateWidthMm":310,"plateLengthMm":220,"plateThicknessMm":3,"railWidthMm":30,"sideClearanceMm":10,"screenClearanceMm":7,"frontFootMm":18,"rearFootMm":18,"frontStopMm":9,"printerBedXmm":220,"printerBedYmm":220,"printerHeightMm":220})).map_err(|e|e.to_string())?;
 let (plan,stl)=rail(&p)?;let (receipt,b)=rail_3mf(&p,&plan.stl_sha256)?;
 std::fs::create_dir(dir).map_err(|e|e.to_string())?;
 save_exact(&dir.join("rail.stl"),&stl)?;save_exact(&dir.join("rail.3mf"),&b)?;save_exact(&dir.join("receipt.json"),&serde_json::to_vec_pretty(&receipt).map_err(|e|e.to_string())?)?;Ok(receipt)
}

pub fn kit()->Result<&'static [u8],String>{if sha(KIT)!=KIT_SHA{return Err("Embedded kit integrity mismatch".into())}Ok(KIT)}
pub fn kit_info()->Result<serde_json::Value,String>{let b=kit()?;Ok(serde_json::json!({"bytes":b.len(),"sha256":KIT_SHA,"status":"PASS_DIGITAL_KIT_ONLY"}))}
pub fn save_exact(target:&Path,bytes:&[u8])->Result<(),String>{if target.exists(){return Err("Destination exists; no overwrite".into())}let parent=target.parent().ok_or("Invalid parent")?;let mut tmp=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;tmp.write_all(bytes).map_err(|e|e.to_string())?;tmp.as_file().sync_all().map_err(|e|e.to_string())?;tmp.persist_noclobber(target).map_err(|e|e.to_string())?;Ok(())}

#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutSpec{pub count:u8,pub radius:f64,pub step:f64,pub clearance:f64}
#[derive(Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
struct StationProject{format:String,profile:Profile,layout:LayoutSpec,rail_sha256:String}
const PROJECT_MAX:usize=16384;
fn layout_conflicts(p:&Profile,plan:&Plan,s:&LayoutSpec)->Result<usize,String>{
 if !(1..=9).contains(&s.count)||!s.radius.is_finite()||!(350. ..=4000.).contains(&s.radius)||!s.step.is_finite()||!(12. ..=75.).contains(&s.step)||!s.clearance.is_finite()||!(0. ..=100.).contains(&s.clearance)||(s.count as f64-1.)*s.step>180.{return Err("Invalid station layout bounds".into())}
 let width=(p.plate_width_mm+s.clearance)/2.;let depth=(plan.rail_print_bounds_mm[0]+s.clearance)/2.;
 let modules:Vec<_>=(0..s.count).map(|i|{let a=(i as f64-(s.count as f64-1.)/2.)*s.step.to_radians();let (sin,cos)=a.sin_cos();([s.radius*sin,s.radius*cos],[cos,-sin],[sin,cos])}).collect();
 let dot=|a:[f64;2],b:[f64;2]|a[0]*b[0]+a[1]*b[1];let mut conflicts=0;
 for i in 0..modules.len(){for j in i+1..modules.len(){let (ac,au,av)=modules[i];let (bc,bu,bv)=modules[j];let d=[bc[0]-ac[0],bc[1]-ac[1]];
 let separated=[au,av,bu,bv].into_iter().any(|axis|dot(d,axis).abs()>=width*(dot(au,axis).abs()+dot(bu,axis).abs())+depth*(dot(av,axis).abs()+dot(bv,axis).abs()));if !separated{conflicts+=1}}}
 Ok(conflicts)
}
pub fn encode_project(profile:Profile,layout:LayoutSpec,expected_sha:&str)->Result<Vec<u8>,String>{
 let (plan,_)=rail(&profile)?;layout_conflicts(&profile,&plan,&layout)?;if plan.stl_sha256!=expected_sha{return Err("Geometry changed; calculate again".into())}
 let p=StationProject{format:"ARK-HOLOSTATION-P0-1".into(),profile,layout,rail_sha256:plan.stl_sha256};
 serde_json::to_vec_pretty(&p).map_err(|e|e.to_string())
}
pub fn preview_project(bytes:&[u8])->Result<serde_json::Value,String>{
 if bytes.len()>PROJECT_MAX{return Err("Station project exceeds 16 KiB".into())}
 let p:StationProject=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
 if p.format!="ARK-HOLOSTATION-P0-1"{return Err("Unsupported station project format".into())}
 let (plan,stl)=rail(&p.profile)?;let conflicts=layout_conflicts(&p.profile,&plan,&p.layout)?;
 if p.rail_sha256!=plan.stl_sha256{return Err("Rail hash mismatch; refusing project".into())}
 let mut output=serde_json::to_value(plan).map_err(|e|e.to_string())?;output["preview_stl"]=serde_json::json!(stl);
 Ok(serde_json::json!({"profile":p.profile,"layout":p.layout,"layout_conflicts":conflicts,"plan":output,"file_sha256":sha(bytes),"physical_tests":"NOT PERFORMED"}))
}
pub fn read_project(path:&Path)->Result<serde_json::Value,String>{
 use std::io::Read;
 let mut bytes=Vec::new();std::fs::File::open(path).map_err(|e|e.to_string())?.take((PROJECT_MAX+1) as u64).read_to_end(&mut bytes).map_err(|e|e.to_string())?;preview_project(&bytes)
}

#[cfg(test)] mod tests{
 use super::*;
 fn sample()->Profile{serde_json::from_value(serde_json::json!({"screenWidthMm":230,"screenDepthMm":150,"screenBodyHeightMm":12,"plateWidthMm":310,"plateLengthMm":220,"plateThicknessMm":3,"railWidthMm":30,"sideClearanceMm":10,"screenClearanceMm":7,"frontFootMm":18,"rearFootMm":18,"frontStopMm":9,"printerBedXmm":220,"printerBedYmm":220,"printerHeightMm":220})).unwrap()}
 #[test] fn exact_geometry_and_kit(){let p=sample();let (plan,b)=rail(&p).unwrap();assert_eq!(plan.triangles,40);assert_eq!(b.len(),84+50*40);assert!(plan.rail_print_bounds_mm[0]<220.);assert_eq!(rail(&p).unwrap().1,b);assert_eq!(kit().unwrap().len(),24043);let d=tempfile::tempdir().unwrap();let target=d.path().join("rail.stl");save_exact(&target,&b).unwrap();assert_eq!(std::fs::read(&target).unwrap(),b);assert!(save_exact(&target,b"wrong").is_err());}
 #[test] fn station_project_roundtrip_and_bounds(){let p=sample();let (plan,_)=rail(&p).unwrap();let layout=LayoutSpec{count:3,radius:800.,step:36.,clearance:15.};let b=encode_project(p.clone(),layout.clone(),&plan.stl_sha256).unwrap();let r=preview_project(&b).unwrap();assert_eq!(r["plan"]["stl_sha256"],plan.stl_sha256);assert_eq!(r["layout_conflicts"],0);let mut invalid=layout.clone();invalid.count=10;assert!(encode_project(p.clone(),invalid,&plan.stl_sha256).is_err());let mut bad:serde_json::Value=serde_json::from_slice(&b).unwrap();bad["rail_sha256"]=serde_json::json!("wrong");assert!(preview_project(&serde_json::to_vec(&bad).unwrap()).is_err());assert!(preview_project(&vec![0;PROJECT_MAX+1]).is_err());let mut crowded=layout;crowded.radius=350.;crowded.step=12.;assert!(layout_conflicts(&p,&plan,&crowded).unwrap()>0);}
 #[test] fn exact_3mf_export_and_stale_refusal(){
  let p=sample();let(plan,_)=rail(&p).unwrap();let(r,b)=rail_3mf(&p,&plan.stl_sha256).unwrap();
  assert_eq!(r["unit"],"millimeter");assert_eq!(r["triangles"],plan.triangles);assert_eq!(r["source_stl_sha256"],plan.stl_sha256);assert_eq!(rail_3mf(&p,&plan.stl_sha256).unwrap().1,b);assert!(rail_3mf(&p,&"0".repeat(64)).is_err());
  let mut z=zip::ZipArchive::new(std::io::Cursor::new(&b)).unwrap();assert_eq!(z.len(),3);let mut m=String::new();use std::io::Read;z.by_name("3D/3dmodel.model").unwrap().read_to_string(&mut m).unwrap();assert!(m.contains("unit=\"millimeter\"")&&m.contains(&plan.stl_sha256));
  let mut smaller=p.clone();smaller.screen_width_mm=145.;smaller.screen_depth_mm=80.;smaller.plate_width_mm=225.;smaller.plate_length_mm=125.;let (plan2,_)=rail(&smaller).unwrap();let(r2,b2)=rail_3mf(&smaller,&plan2.stl_sha256).unwrap();
  assert_eq!(r2["triangles"],24);assert_ne!(b2,b);assert!(rail_3mf(&smaller,&plan.stl_sha256).is_err());
  let mut invalid=p;invalid.plate_width_mm=150.;assert!(rail_3mf(&invalid,&plan.stl_sha256).is_err());
 }
 #[test] fn unsuitable_profiles_refused(){let mut p=sample();p.plate_width_mm=150.;assert!(rail(&p).is_err());let mut p=sample();p.printer_bed_x_mm=120.;p.printer_bed_y_mm=120.;assert!(rail(&p).is_err());let mut p=sample();p.screen_width_mm=f64::NAN;assert!(rail(&p).is_err());}
}
