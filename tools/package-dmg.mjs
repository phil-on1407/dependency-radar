// Make a local, read-only macOS image from the verified app without touching /Applications.
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";

if (process.platform !== "darwin") throw new Error("Run the DMG packager on macOS.");
const root=path.resolve(import.meta.dirname,"..");
const output=path.join(root,"dist-local");
const app=path.join(output,"Dependency Radar.app");
const {version}=JSON.parse(fs.readFileSync(path.join(root,"package.json"),"utf8"));
const name="philon-radar-desktop-"+version+"-macos-"+process.arch+".dmg";
const tmp=fs.mkdtempSync(path.join(os.tmpdir(),"radar-image-"));
try {
  const stage=path.join(tmp,"stage");
  const image=path.join(tmp,name);
  fs.mkdirSync(stage);
  execFileSync("ditto",[app,path.join(stage,path.basename(app))]);
  execFileSync("codesign",["--verify","--strict",path.join(stage,path.basename(app))]);
  fs.symlinkSync("/Applications",path.join(stage,"Applications"));
  execFileSync("hdiutil",["create","-volname","Dependency Radar","-srcfolder",stage,"-format","UDZO",image]);
  execFileSync("hdiutil",["verify",image]);
  const sha=createHash("sha256").update(fs.readFileSync(image)).digest("hex");
  fs.copyFileSync(image,path.join(output,name));
  fs.writeFileSync(path.join(output,name+".sha256"),sha+"  "+name+"\n");
  console.log("Verified image",name,sha);
} finally {
  fs.rmSync(tmp,{recursive:true,force:true});
}
