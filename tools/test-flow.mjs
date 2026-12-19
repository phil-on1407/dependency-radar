// Tests only the project kit and its example data. No changes to real receipts.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import assert from 'node:assert/strict';
const home=path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'radar workflow test '));
const out=n=>path.join(tmp,n);
const put=(f,obj)=>fs.writeFileSync(out(f),JSON.stringify(obj,null,2));
const get=f=>JSON.parse(fs.readFileSync(out(f),'utf8'));
const call=(args,ok=true)=>{
 const r=spawnSync(process.execPath,[out('tools/flow.mjs'),...args.split(' ')],{cwd:tmp,encoding:'utf8'});
 assert.equal(r.status===0,ok,args+' '+r.stdout+' '+r.stderr);return r.stdout+r.stderr;
};
try{
 for(const f of ['AGENTS.md','GEMINI.md','CLAUDE.md','context/DECISIONS.md','context/plan.json','docs/design/UI.md','docs/design/tokens.json','tools/flow.mjs','prompts','.agents/skills','.claude/skills','examples/scan-cases']){
  fs.mkdirSync(path.dirname(out(f)),{recursive:true});
  fs.cpSync(path.join(home,f),out(f),{recursive:true});
 }
 fs.mkdirSync(out('context/progress'),{recursive:true});
 assert.match(call('check'),/OK/);assert.match(call('next'),/NEXT 01/);
 call('begin 02',false);call('finish 01',false);call('begin 01');
 call('finish 01',false);
 const file='context/progress/01.json';
 const a=get(file);
 a.changed=['test/sample'];a.summary='Synthetic checkpoint';a.next='Resume with the second assertion';
 put(file,a);call('begin 01');assert.deepEqual(get(file),a);
 assert.match(call('next'),/Resume with the second assertion/);
 a.status='blocked';a.blocker='Sample gate';a.checks=['Synthetic check only'];put(file,a);
 call('finish 01',false);call('begin 02',false);assert.match(call('next'),/BLOCKED 01/);
 a.blocker='';a.status='active';put(file,a);
 assert.match(call('finish 01'),/NEXT 02/);call('begin 02');
 assert.match(call('next'),/Synthetic checkpoint/);
 console.log('PASS order, resume, evidence gate, blocked state and transfer');
 const m='.claude/skills/radar-resume/SKILL.md';
 fs.appendFileSync(out(m),'\nchanged');call('check',false);call('sync-skills',false);call('sync-skills --write');
 assert.equal(fs.readFileSync(out(m),'utf8'),fs.readFileSync(out('.agents/skills/radar-resume/SKILL.md'),'utf8'));
 const fake=k=>({...a,id:k,status:'done'});
 put('context/progress/04.json',fake('04'));call('check',false);fs.unlinkSync(out('context/progress/04.json'));
 const tasks=get('context/plan.json');
 for(const t of tasks.slice(1,-1))put('context/progress/'+t.id+'.json',fake(t.id));
 const id=tasks.at(-1).id;
 call('begin '+id);put('context/progress/'+id+'.json',{...a,id});
 assert.match(call('finish '+id),/All planned steps/);call('check');
 console.log('PASS mirror drift, repair, gap rejection and final task');
 const base='examples/scan-cases/',answers=get(base+'expected.json'),adv=get(base+'advisory.json');
 for(const k of ['A','B','C','D']){
  const lock=get(base+k+'/package-lock.json').packages;
  const feed=get(base+k+'/source.json').responses;
  const found=[],unknown=[];
  const root=lock[''];
  for(const name of Object.keys({...root.dependencies,...root.devDependencies})){
   const version=lock['node_modules/'+name+'/node_modules/lodash'].version;
   const response=feed['npm/lodash@'+version];
   if(response.status!=='ok')unknown.push(name);else if(response.ids.includes(adv.id))found.push(name);
  }
  assert.deepEqual(found,answers[k].affectedRoutes);assert.deepEqual(unknown,answers[k].unknownRoutes);
  assert.equal(unknown.length?null:Number(found.length>0),answers[k].issues);
 }
 assert.deepEqual(get(base+'C/package-lock.json'),get(base+'D/package-lock.json'));
 console.log('PASS sample data consistency A/B/C/D. This is not a scanner test.');
}finally{fs.rmSync(tmp,{recursive:true,force:true})}
