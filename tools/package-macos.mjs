// Assemble a local unsigned-distribution candidate with embedded frontend assets.
import {execFileSync} from "node:child_process";
import {createHash} from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import {output,binaries,arch,verifyPackage} from "./packaging.mjs";

if(process.platform!=="darwin") throw new Error("Run this local packager on macOS.");
const root=path.resolve(import.meta.dirname,"..");
const read=(file)=>JSON.parse(fs.readFileSync(path.join(root,file)));
const conf=read("apps/desktop/src-tauri/tauri.conf.json");
const {version,identifier,productName}=conf;
if([read("apps/vscode/package.json"),read("package.json")].some(pkg=>pkg.version!==version))throw new Error("Release versions differ.");
const app=path.join(output,productName+".app");
const contents=path.join(app,"Contents");
const bin="philon-radar-desktop";
for(const sub of ["MacOS","Resources"]) fs.mkdirSync(path.join(contents,sub),{recursive:true});
fs.copyFileSync(path.join(binaries,bin),path.join(contents,"MacOS",bin));
for(const [source,name] of [["LICENSE","LICENSE"],["NOTICE","NOTICE"],[path.relative(root,path.join(output,"THIRD-PARTY.md")),"THIRD-PARTY.md"],["apps/desktop/src-tauri/icons/icon.png","icon.png"],["apps/desktop/src-tauri/icons/icon.icns","icon.icns"]]){
 fs.copyFileSync(path.join(root,source),path.join(contents,"Resources",name));
}
verifyPackage(path.join(contents,"Resources"));
const plist=path.join(contents,"Info.plist");
const properties={CFBundleExecutable:bin,CFBundleName:productName,CFBundleDisplayName:productName,CFBundleIdentifier:identifier,CFBundlePackageType:"APPL",CFBundleShortVersionString:version,CFBundleVersion:conf.bundle.macOS.bundleVersion,CFBundleIconFile:"icon.icns",NSHighResolutionCapable:true};
fs.writeFileSync(plist,JSON.stringify(properties));
execFileSync("plutil",["-convert","xml1",plist]);
execFileSync("codesign",["--force","--sign","-",app]);
execFileSync("codesign",["--verify","--strict",app]);
const archive=path.join(output,"philon-radar-desktop-"+version+"-macos-"+arch+".zip");
execFileSync("ditto",["-c","-k","--norsrc","--keepParent",app,archive]);
const files=execFileSync("unzip",["-Z1",archive],{encoding:"utf8"}).trim().split("\n").filter(f=>!f.endsWith("/"));
const allowed=["Info.plist","MacOS/"+bin,"Resources/LICENSE","Resources/NOTICE","Resources/THIRD-PARTY.md","Resources/icon.png","Resources/icon.icns","_CodeSignature/CodeResources"].map(f=>productName+".app/Contents/"+f);
if(files.length!==allowed.length||files.some(f=>!allowed.includes(f))) throw new Error("Unexpected desktop bundle contents.");
const sha=createHash("sha256").update(fs.readFileSync(archive)).digest("hex");
fs.writeFileSync(archive+".sha256",sha+"  "+path.basename(archive)+"\n");
console.log(files,sha);
