// Build local notices from the resolved dependency metadata. No registry requests.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import {triple as platform,output} from "./packaging.mjs";

const root = path.resolve(import.meta.dirname, "..");
const metadata = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--offline", "--format-version","1","--filter-platform",platform], {cwd:root,maxBuffer:16*1024*1024}));
const entries = metadata.packages.filter(p=>p.source).map(p=>({name:p.name,version:p.version,license:p.license,dir:path.dirname(p.manifest_path)}));
for(const dep of ["react","react-dom","@tauri-apps/api","react-dom/node_modules/scheduler"]){
  const dir = dep.includes("node_modules/") ? path.resolve(fs.realpathSync(path.join(root,"apps/desktop/node_modules/react-dom")),"../scheduler") : path.join(root,"apps/desktop/node_modules",dep);
  const {name,version,license}=JSON.parse(fs.readFileSync(path.join(dir,"package.json")));
  entries.push({name,version,license,dir});
}
const out=["# Third-party inventory", "", "Local build and runtime dependencies for "+platform+". Includes build-time tools. Review before redistribution.", ""];
const notices = new Map();
const supplements = JSON.parse(fs.readFileSync(path.join(root,"tools/notices/index.json"), "utf8"));
for(const p of entries.sort((a,b)=>a.name.localeCompare(b.name))){
 const label=p.name+" "+p.version;
 const files=fs.readdirSync(p.dir,{withFileTypes:true}).filter(f=>f.isFile()&&/^(?:mit-|apache-)?(license|licence|notice|copying)([.-]|$)/i.test(f.name));
 const extra = supplements[label];
 const texts = files.map(f=>fs.readFileSync(path.join(p.dir,f.name),"utf8").trim());
 if (extra) {
   texts.push(fs.readFileSync(path.join(root,"tools/notices",extra.file),"utf8").trim());
 }
 if (label==="libappindicator-sys 0.10.0") {
   const parent=entries.find(item=>item.name==="libappindicator");
   const revision=dir=>JSON.parse(fs.readFileSync(path.join(dir,".cargo_vcs_info.json"),"utf8")).git.sha1;
   if(parent && revision(parent.dir)===revision(p.dir))texts.push(fs.readFileSync(path.join(parent.dir,"LICENSE-MIT"),"utf8").trim());
 }
 if (p.name==="tree-sitter") texts.push(fs.readFileSync(path.join(p.dir,"src/unicode/LICENSE"),"utf8").trim());
 const attribution = extra ? " · "+extra.authors.join(", ")+" · "+extra.source : "";
 out.push("- "+label+" — "+(p.license||"See package license")+attribution+(texts.length?"":" (manual notice review required)"));
 for(const body of texts){
   if(!notices.has(body))notices.set(body,[]);
   notices.get(body).push(label);
 }
}
for(const [body,pkgs] of notices)out.push("", "## "+pkgs.join(", "), "",body);

const missing=out.filter(line=>line.endsWith("(manual notice review required)"));
if(missing.length)throw Error("Review missing license texts before packaging:\n"+missing.join("\n"));
fs.mkdirSync(output,{recursive:true});
fs.writeFileSync(path.join(output,"THIRD-PARTY.md"),out.join("\n")+"\n");
console.log(entries.length+" dependencies, "+notices.size+" distinct notice texts");
