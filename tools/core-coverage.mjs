// Measure executable library lines with the LLVM tools from the active Rust toolchain.
import {execFileSync} from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";

const root=path.resolve(import.meta.dirname,"..");
const src=path.join(root,"crates/core/src");
const run=(tool,args,env=process.env)=>{try{return execFileSync(tool,args,{
  cwd:root,env,encoding:"utf8",maxBuffer:64*1024*1024,stdio:["ignore","pipe","inherit"],
});}catch(error){
  const messages=String(error.stdout??"").split("\n").filter(l=>!l.startsWith('{"reason":')).slice(-30);
  throw Error([tool+" exited with status "+error.status,...messages].join("\n"));
}};
const host=run("rustc",["-vV"]).match(/^host: (.+)$/m)[1].trim();
const bin=path.join(run("rustc",["--print","sysroot"]).trim(),"lib/rustlib",host,"bin");
const tool=name=>path.join(bin,name+(process.platform==="win32"?".exe":""));
if(!fs.existsSync(tool("llvm-cov")))throw Error("Install rustup component llvm-tools-preview.");
const work=fs.mkdtempSync(path.join(os.tmpdir(),"radar-cov-"));
try{
  const env={...process.env,CARGO_TARGET_DIR:path.join(root,"target/core-coverage"),
    CARGO_INCREMENTAL:"0",RUSTFLAGS:"-C instrument-coverage",LLVM_PROFILE_FILE:path.join(work,"%m-%p.profraw")};
  const results=run("cargo",["test","--locked","-p","philon-radar-core","--tests","--message-format=json-render-diagnostics"],env);
  const objects=results.split("\n").filter(s=>s.startsWith('{"reason":"compiler-artifact"')).map(s=>JSON.parse(s))
    .filter(m=>m.profile.test && m.executable && !m.target.kind.includes("bin")).map(m=>m.executable);
  if(!objects.length)throw Error("No instrumented core tests.");
  const data=path.join(work,"core.profdata");
  const profiles=fs.readdirSync(work).filter(n=>n.endsWith(".profraw")).map(n=>path.join(work,n));
  run(tool("llvm-profdata"),["merge","--sparse","-o",data,...profiles]);
  const text=run(tool("llvm-cov"),["export","--format=lcov","--instr-profile="+data,objects[0],...objects.slice(1).map(file=>"--object="+file),src]);
  let total=0,hit=0;
  for(const block of text.split("end_of_record")){
    const file=block.match(/^SF:(.+)$/m)?.[1]?.trim();
    if(!file || !file.startsWith(src+path.sep) || file.startsWith(path.join(src,"bin")+path.sep))continue;
    // Exclude inline unit test modules. Fail if production code follows a test module.
    const lines=fs.readFileSync(file,"utf8").split(/\r?\n/);
    const end=lines.findIndex((s,i)=>s==="#[cfg(test)]" && lines[i+1]?.startsWith("mod tests {"));
    if(end>=0 && lines.slice(end).filter(s=>s==="}").length!==1)throw Error("Review test boundaries in "+file);
    const counts=Array.from(block.matchAll(/^DA:(\d+),(\d+)/gm)).filter(m=>end<0||Number(m[1])<=end);
    const covered=counts.filter(m=>Number(m[2])>0).length;
    total+=counts.length;hit+=covered;
    console.log(path.relative(src,file),covered+"/"+counts.length);
  }
  if(!total)throw Error("No executable core lines measured.");
  console.log("Core library line coverage",hit+"/"+total,(100*hit/total).toFixed(2)+"%");
  if(hit/total<0.85)process.exitCode=1;
}finally{fs.rmSync(work,{recursive:true,force:true});}
