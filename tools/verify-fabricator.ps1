param([Parameter(Mandatory=$true)][string]$Directory)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root=(Resolve-Path -LiteralPath $Directory).Path
$stl=(Join-Path $root 'rail.stl');$three=(Join-Path $root 'rail.3mf');$receipt=Get-Content -LiteralPath (Join-Path $root 'receipt.json') -Raw | ConvertFrom-Json
function Require([bool]$ok,[string]$message){if(!$ok){throw $message}}
Require ($receipt.schema -eq 'ARK-FABRICATOR-RECEIPT-1' -and $receipt.unit -eq 'millimeter' -and $receipt.status -eq 'PASS_GEOMETRY_ONLY' -and $receipt.physical_validation -eq 'NOT_PERFORMED') 'Invalid receipt status'
Require ((Get-FileHash -LiteralPath $stl).Hash -eq $receipt.source_stl_sha256) 'Source SHA mismatch'
Require ((Get-FileHash -LiteralPath $three).Hash -eq $receipt.export_3mf_sha256) '3MF SHA mismatch'
Require ((Get-Item -LiteralPath $three).Length -lt 100000) 'Unexpected model size'
$archive=[IO.Compression.ZipFile]::OpenRead($three)
try{
 $names=@($archive.Entries|ForEach-Object {$_.FullName});Require ($names.Count -eq 3 -and @((Compare-Object @('[Content_Types].xml','_rels/.rels','3D/3dmodel.model') $names -CaseSensitive)).Count -eq 0) 'Unexpected ZIP parts'
 function ReadPart([string]$name){
  $e=$archive.GetEntry($name);Require ($null -ne $e -and $e.Length -gt 0 -and $e.Length -le 65536) 'Invalid part length'
  $stream=$e.Open();try{$settings=[System.Xml.XmlReaderSettings]::new();$settings.DtdProcessing=[System.Xml.DtdProcessing]::Prohibit;$settings.XmlResolver=$null;$settings.MaxCharactersInDocument=65536;$reader=[System.Xml.XmlReader]::Create($stream,$settings);try{$doc=[System.Xml.XmlDocument]::new();$doc.XmlResolver=$null;$doc.Load($reader);return ,$doc}finally{$reader.Dispose()}}finally{$stream.Dispose()}
 }
 $types=ReadPart '[Content_Types].xml';$ns=[Xml.XmlNamespaceManager]::new($types.NameTable);$ns.AddNamespace('t','http://schemas.openxmlformats.org/package/2006/content-types')
 Require ($null -ne $types.SelectSingleNode('/t:Types/t:Default[@Extension="model" and @ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"]',$ns)) 'Model content type invalid'
 Require ($null -ne $types.SelectSingleNode('/t:Types/t:Default[@Extension="rels" and @ContentType="application/vnd.openxmlformats-package.relationships+xml"]',$ns)) 'Relationships content type invalid'
 $rels=ReadPart '_rels/.rels';$ns=[Xml.XmlNamespaceManager]::new($rels.NameTable);$ns.AddNamespace('r','http://schemas.openxmlformats.org/package/2006/relationships')
 $rr=$rels.SelectNodes('/r:Relationships/r:Relationship',$ns);Require ($rr.Count -eq 1 -and $rr[0].Target -ceq '/3D/3dmodel.model' -and $rr[0].Type -ceq 'http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel' -and !$rr[0].HasAttribute('TargetMode')) 'External or invalid relationship'
 $model=ReadPart '3D/3dmodel.model';$ns=[Xml.XmlNamespaceManager]::new($model.NameTable);$ns.AddNamespace('m','http://schemas.microsoft.com/3dmanufacturing/core/2015/02')
 Require ($model.DocumentElement.GetAttribute('unit') -ceq 'millimeter') 'Missing millimeter unit'
 $obj=$model.SelectNodes('/m:model/m:resources/m:object',$ns);$item=$model.SelectNodes('/m:model/m:build/m:item',$ns)
 Require ($obj.Count -eq 1 -and $obj[0].type -ceq 'model' -and $item.Count -eq 1 -and $item[0].objectid -ceq $obj[0].id -and !$item[0].HasAttribute('transform')) 'Unexpected build item or transform'
 $desc=$model.SelectSingleNode('/m:model/m:metadata[@name="Description"]',$ns);Require ($null -ne $desc -and $desc.InnerText.Contains($receipt.source_stl_sha256)) 'Unlinked source STL'
 $nodes=$model.SelectNodes('/m:model/m:resources/m:object/m:mesh/m:vertices/m:vertex',$ns);$tri=$model.SelectNodes('/m:model/m:resources/m:object/m:mesh/m:triangles/m:triangle',$ns)
 Require ($nodes.Count -eq $receipt.vertices -and $tri.Count -eq $receipt.triangles -and $nodes.Count -gt 0 -and $nodes.Count -lt 1024) 'Mesh count mismatch'
 $raw=[IO.File]::ReadAllBytes($stl);Require ($raw.Length -eq (84+50*$tri.Count) -and [BitConverter]::ToUInt32($raw,80) -eq $tri.Count) 'STL count mismatch'
 $verts=[Collections.Generic.List[object]]::new();$min=@([double]::PositiveInfinity,[double]::PositiveInfinity,[double]::PositiveInfinity);$max=@([double]::NegativeInfinity,[double]::NegativeInfinity,[double]::NegativeInfinity)
 $culture=[Globalization.CultureInfo]::InvariantCulture
 foreach($node in $nodes){$v=[double[]]@([double]::Parse($node.x,$culture),[double]::Parse($node.y,$culture),[double]::Parse($node.z,$culture));for($j=0;$j -lt 3;$j++){Require (![double]::IsNaN($v[$j]) -and ![double]::IsInfinity($v[$j]) -and [double]([single]$v[$j]) -eq $v[$j]) 'Coordinate not exact source float';$min[$j]=[math]::Min($min[$j],$v[$j]);$max[$j]=[math]::Max($max[$j],$v[$j])};$verts.Add($v)}
 $edges=@{};$volume=0.0
 for($i=0;$i -lt $tri.Count;$i++){
  $face=@([int]$tri[$i].v1,[int]$tri[$i].v2,[int]$tri[$i].v3);Require (@($face|Select-Object -Unique).Count -eq 3) 'Degenerate face'
  for($j=0;$j -lt 3;$j++){
   Require ($face[$j] -ge 0 -and $face[$j] -lt $verts.Count) 'Bad vertex index'
   $v=$verts[$face[$j]];for($axis=0;$axis -lt 3;$axis++){ $expected=[double][BitConverter]::ToSingle($raw,(84+50*$i+12+12*$j+4*$axis));Require ($expected -eq $v[$axis]) "STL triangle mismatch $i/$j/$axis" }
   $a=$face[$j];$b=$face[($j+1)%3];$key=([math]::Min($a,$b)).ToString()+':'+([math]::Max($a,$b)).ToString();if(!$edges.ContainsKey($key)){$edges[$key]=@(0,0)};$edges[$key][0]++;$edges[$key][1]+=if($a -lt $b){1}else{-1}
  }
  $a=$verts[$face[0]];$b=$verts[$face[1]];$c=$verts[$face[2]];$volume+=($a[0]*($b[1]*$c[2]-$b[2]*$c[1])+$a[1]*($b[2]*$c[0]-$b[0]*$c[2])+$a[2]*($b[0]*$c[1]-$b[1]*$c[0]))/6
 }
 foreach($edge in $edges.Values){Require ($edge[0] -eq 2 -and $edge[1] -eq 0) 'Mesh not closed and oriented'}
 Require ($volume -gt 0) 'Mesh not positive oriented'
 for($j=0;$j -lt 3;$j++){Require ($min[$j] -eq 0 -and ($max[$j]-$min[$j]) -eq [double]$receipt.exact_mesh_bounds_mm[$j]) 'Dimension bounds differ'}
 [ordered]@{status='PASS';parser='Independent .NET ZIP/XML';unit='millimeter';triangles=$tri.Count;vertices=$nodes.Count;bounds_mm=$max;source_stl_sha256=$receipt.source_stl_sha256;model_sha256=$receipt.export_3mf_sha256;closed_edges=$edges.Count;volume_mm3=$volume;physical_validation='NOT_PERFORMED'} | ConvertTo-Json -Compress
}finally{$archive.Dispose()}
