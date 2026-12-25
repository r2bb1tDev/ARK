use quick_xml::{NsReader,events::Event,name::ResolveResult};
use std::io::{Cursor,Read};
type Result<T>=std::result::Result<T,Box<dyn std::error::Error+Send+Sync>>;
pub const MAX_DOCX:usize=16*1024*1024;
const MAX_XML:usize=1024*1024;
const MAX_TEXT:usize=80000;
fn word(ns:ResolveResult<'_>)->bool{matches!(ns,ResolveResult::Bound(n) if n.as_ref()=="http://schemas.openxmlformats.org/wordprocessingml/2006/main"||n.as_ref()=="http://purl.oclc.org/ooxml/wordprocessingml/main")}
fn push(s:&mut String,text:&str)->Result<()> {if s.len().checked_add(text.len()).ok_or("Text length overflow")?>MAX_TEXT||text.chars().any(|c|c.is_control()&&!matches!(c,'\n'|'\r'|'\t')){return Err("DOCX extracted text exceeds bound or has invalid controls".into())}s.push_str(text);Ok(())}
fn xml_text(raw:&[u8])->Result<String>{
 let input=std::str::from_utf8(raw)?.trim_start_matches('\u{feff}');let mut r=NsReader::from_str(input);r.config_mut().check_end_names=true;
 let mut out=String::new();let mut depth=0usize;let mut body=None;let mut text=None;let mut skip=None;let mut root=false;let mut ended=false;
 loop{let(ns,e)=r.read_resolved_event()?;let is_word=word(ns);match e{
  Event::Start(s)=>{depth+=1;if depth>128{return Err("DOCX XML depth exceeds bound".into())}let l=s.local_name();let n=l.as_ref();
   if depth==1{if root||!is_word||n!="document"{return Err("Invalid WordprocessingML main document".into())}root=true}
   if is_word&&n=="body"&&depth==2{if body.is_some()||ended{return Err("Duplicate body".into())}body=Some(depth)}
   if body.is_some()&&is_word&&matches!(n,"del"|"moveFrom")&&skip.is_none(){skip=Some(depth)}
   if body.is_some()&&skip.is_none()&&is_word&&n=="t"{if text.is_some(){return Err("Nested text".into())}text=Some(depth)}
  }
  Event::Empty(s)=>{let l=s.local_name();if body.is_some()&&skip.is_none()&&is_word{match l.as_ref(){"tab"=>push(&mut out,"\t")?,"br"|"cr"=>push(&mut out,"\n")?,_=>{}}}}
  Event::Text(t)=>{if text.is_some()&&skip.is_none(){push(&mut out,&t.xml10_content())?}}
  Event::CData(t)=>{if text.is_some()&&skip.is_none(){push(&mut out,&t.xml10_content())?}}
  Event::GeneralRef(t)=>{if text.is_some()&&skip.is_none(){let c=if let Some(c)=t.resolve_char_ref()?{c}else{match t.as_ref(){"amp"=>'&',"lt"=>'<',"gt"=>'>',"apos"=>'\'',"quot"=>'"',_=>return Err("Unsupported entity in DOCX".into())}};let mut b=[0u8;4];push(&mut out,c.encode_utf8(&mut b))?}}
  Event::End(s)=>{let l=s.local_name();let n=l.as_ref();if text==Some(depth){text=None}if skip==Some(depth){skip=None}else if skip.is_none()&&body.is_some()&&is_word&&n=="p"{push(&mut out,"\n")?}if body==Some(depth){body=None;ended=true}if depth==0{return Err("Invalid XML depth".into())}depth-=1}
  Event::DocType(_)=>return Err("DTD is not allowed in DOCX".into()),
  Event::Eof=>break,_=>{}
 }}
 if !root||!ended||depth!=0||out.trim().is_empty(){return Err("DOCX contains no supported body text".into())}Ok(out.trim_end().to_owned())
}
pub fn extract(raw:&[u8])->Result<String>{
 if raw.is_empty()||raw.len()>MAX_DOCX{return Err("DOCX original exceeds bounded size".into())}
 let mut z=zip::ZipArchive::new(Cursor::new(raw))?;if z.len()>1024{return Err("DOCX entry count exceeds bound".into())}
 let mut seen=std::collections::HashSet::new();let mut main=None;
 for i in 0..z.len(){let f=z.by_index_raw(i)?;let name=f.name()?.into_owned();if !seen.insert(name.clone()){return Err("Duplicate DOCX archive entry".into())}if name.to_ascii_lowercase().contains("vbaproject")||name.to_ascii_lowercase().ends_with(".docm"){return Err("Macro-bearing documents are not supported".into())}if name=="word/document.xml"{main=Some(i)}}
 let mut f=z.by_index(main.ok_or("Missing word/document.xml")?)?;if f.size() as usize>MAX_XML{return Err("DOCX XML exceeds limit".into())}
 let mut xml=Vec::new();f.by_ref().take((MAX_XML+1) as u64).read_to_end(&mut xml)?;if xml.len()>MAX_XML||xml.len() as u64!=f.size(){return Err("DOCX body size mismatch".into())}xml_text(&xml)
}
#[cfg(test)]mod tests{use super::*;use std::io::Write;
 fn zip_doc(xml:&str,macro_part:bool)->Vec<u8>{let mut z=zip::ZipWriter::new(Cursor::new(Vec::new()));let o=zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);z.start_file("word/document.xml",o).unwrap();z.write_all(xml.as_bytes()).unwrap();if macro_part{z.start_file("word/vbaProject.bin",o).unwrap();z.write_all(b"synthetic").unwrap()}z.finish().unwrap().into_inner()}
 #[test]fn bounded_docx_body_only(){let xml=r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>ARK &amp; civil</w:t><w:tab/><w:t>unicode Ω</w:t></w:r><w:del><w:r><w:t>old</w:t></w:r></w:del></w:p><w:p><w:r><w:t>second</w:t></w:r></w:p></w:body></w:document>"#;assert_eq!(extract(&zip_doc(xml,false)).unwrap(),"ARK & civil\tunicode Ω\nsecond");assert!(extract(&zip_doc(xml,true)).is_err());assert!(extract(&zip_doc(&format!("<!DOCTYPE x>{xml}"),false)).is_err());assert!(extract(b"Not ZIP").is_err());assert!(extract(&zip_doc(&xml.replace("second",&"x".repeat(MAX_TEXT)),false)).is_err());}
}
