import {createHash} from "node:crypto";
import {readFileSync, readdirSync, writeFileSync, mkdirSync, copyFileSync, lstatSync} from "node:fs";
import {join} from "node:path";
import {parseArgs} from "node:util";

const {values:{source,out,verify}}=parseArgs({options:{source:{type:"string"},out:{type:"string"},verify:{type:"string"}}});
if(!source || !out)throw Error("Supply --source and --out");
const version=JSON.parse(readFileSync("package.json","utf8")).version;
const prefix="philon-radar-"+version+"-";
const desktop="philon-radar-desktop-"+version+"-";
const sha=file=>createHash("sha256").update(readFileSync(file)).digest("hex");
const entries=new Map();
const targets=[
  ["aarch64-apple-darwin","macos-arm64","darwin-arm64",["dmg","zip"]],
  ["x86_64-apple-darwin","macos-x64","darwin-x64",["dmg","zip"]],
  ["x86_64-pc-windows-msvc","windows-x64","win32-x64",["exe","msi"]],
  ["x86_64-unknown-linux-gnu","linux-x64","linux-x64",["deb","AppImage"]],
];
for(const [triple,host,editor,formats] of targets){
  const folder=join(source,"unsigned-"+triple);
  const files=readdirSync(folder,{recursive:true}).filter(f=>!lstatSync(join(folder,f)).isDirectory());
  function add(name,relative=name){
    if(!relative || entries.has(name))throw Error("Missing or duplicate "+name);
    const file=join(folder,relative);
    const info=lstatSync(file);
    if(!info.isFile() || !info.size || !lstatSync(file+".sha256").isFile())throw Error("Invalid package "+relative);
    const digest=sha(file);
    if(readFileSync(file+".sha256","utf8").trim().split(/\s+/)[0]!==digest)throw Error("Checksum mismatch for "+name);
    entries.set(name,{file,digest});
  }
  add(prefix+host+(host==="windows-x64"?".zip":".tar.gz"));
  add(prefix+editor+".vsix");
  for(const fmt of formats){
    const name=desktop+host+"."+fmt;
    if(host.startsWith("macos-"))add(name);
    else{
      const matches=files.filter(f=>f.startsWith("installers/") && f.endsWith("."+fmt) && f.includes("_"+version+"_"));
      if(matches.length!==1)throw Error("Expected one "+name);
      add(name,matches[0]);
    }
  }
}
const docs=["README.md","docs/releases/v1.2.2.md"].map(p=>readFileSync(p,"utf8"));
const names=[...entries.keys()].sort();
for(const name of [...names,"SHA256SUMS"]){
  if(!docs.every(doc=>doc.includes("https://github.com/phil-on1407/dependency-radar/releases/download/v1.2.2/"+name+")")))throw Error("Missing download link for "+name);
}
if(verify){
  const uploaded=JSON.parse(readFileSync(verify,"utf8"));
  if(uploaded.length!==names.length+1)throw Error("Incomplete release");
  for(const name of [...names,"SHA256SUMS"]){
    const found=uploaded.find(a=>a.name===name);
    const file=join(out,name);
    if(!found || found.state!=="uploaded" || found.size!==lstatSync(file).size || found.digest!=="sha256:"+sha(file))throw Error("Remote digest mismatch for "+name);
  }
  console.log("Verified all GitHub release assets.");
}else{
  mkdirSync(out);
  for(const [name,{file}] of entries)copyFileSync(file,join(out,name));
  writeFileSync(join(out,"SHA256SUMS"),names.map(n=>entries.get(n).digest+"  "+n+"\n").join(""));
  console.log("Prepared and verified",names.length,"packages.");
}
