// Keep cross-compiled candidates separate from native artifacts and running apps.
import fs from "node:fs";
import path from "node:path";
import {execFileSync} from "node:child_process";

const root=path.resolve(import.meta.dirname,"..");
const host=execFileSync("rustc",["-vV"],{encoding:"utf8"}).match(/^host: (.+)$/m)[1].trim();
export const triple=process.env.RADAR_TARGET || host;
const platforms=new Map([
  ["aarch64-apple-darwin",["darwin","arm64"]],
  ["x86_64-apple-darwin",["darwin","x64"]],
  ["x86_64-unknown-linux-gnu",["linux","x64"]],
  ["x86_64-pc-windows-msvc",["win32","x64"]],
]);
if(!platforms.has(triple))throw Error("Unsupported packaging target: "+triple);
export const [platform,arch]=platforms.get(triple);
const smoke=process.env.RADAR_SMOKE==="1";
export const output=path.join(root,"dist-local",smoke?"smoke":"",process.env.RADAR_TARGET?triple:"");
export const binaries=path.join(root,"target",process.env.RADAR_TARGET?triple:"",smoke?"debug":"release");
export const windowsTar=process.platform==="win32"?path.join(process.env.SystemRoot,"System32","tar.exe"):undefined;

export function verifyPackage(folder,cliPath){
  if(!fs.readFileSync(path.join(output,"THIRD-PARTY.md"),"utf8").includes("for "+triple+"."))throw Error("Wrong target notices");
  for(const [name,source] of [["LICENSE",root],["NOTICE",root],["THIRD-PARTY.md",output]]){
    if(!fs.readFileSync(path.join(folder,name)).equals(fs.readFileSync(path.join(source,name))))throw Error("Packaged notice mismatch: "+name);
  }
  if(cliPath && !fs.readFileSync(cliPath).equals(fs.readFileSync(path.join(binaries,path.basename(cliPath)))))throw Error("Packaged CLI mismatch");
}
