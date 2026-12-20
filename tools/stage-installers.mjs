// Copy only finished Tauri installers, never the intermediate bundle tree.
import {createHash} from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const [source,destination,formats]=process.argv.slice(2);
const suffixes={dmg:".dmg",deb:".deb",appimage:".AppImage",nsis:".exe",msi:".msi"};
if(!source||!destination||!formats)throw Error("Expected bundle directory, output directory and formats");
const staged=[];
for(const format of formats.split(",")){
  const suffix=suffixes[format];
  if(typeof suffix!=="string")throw Error("Unsupported installer format");
  const dir=path.join(source,format);
  const files=fs.readdirSync(dir,{withFileTypes:true}).filter(e=>e.isFile() && e.name.endsWith(suffix));
  if(!files.length)throw Error("Missing installer for "+format);
  for(const file of files){
    if(!fs.statSync(path.join(dir,file.name)).size)throw Error("Empty installer for "+format);
    staged.push([dir,file.name]);
  }
}
fs.mkdirSync(destination,{recursive:true});
if(fs.readdirSync(destination).length)throw Error("Choose an empty staging directory");
for(const [dir,name] of staged){
  const src=path.join(dir,name), out=path.join(destination,name);
  fs.copyFileSync(src,out,fs.constants.COPYFILE_EXCL);
  const sum=file=>createHash("sha256").update(fs.readFileSync(file)).digest("hex");
  const digest=sum(src);
  if(sum(out)!==digest)throw Error("Installer copy mismatch");
  fs.writeFileSync(out+".sha256",digest+"  "+name+"\n");
  console.log(digest,name);
}
