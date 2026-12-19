// Portable project workflow. No dependencies, network, process execution or global state.
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const p = s=>path.join(root,s);
const exists = s=>fs.existsSync(p(s));
const read = s=>fs.readFileSync(p(s),'utf8').replace(/\r\n/g,'\n');
const json = s=>JSON.parse(read(s));
const fail = msg=>{throw new Error(msg)};
const requireThat = (b,msg)=>{if(!b) fail(msg)};
const print = console.log;
const progress = id=>'context/progress/'+id+'.json';
const template = id=>({id,status:'active',summary:'',changed:[],checks:[],gaps:[],next:'',blocker:''});
function save(file,body){
  const a=p(file),b=a+'.tmp-'+process.pid;
  fs.writeFileSync(b,JSON.stringify(body,null,2)+'\n',{flag:'wx'});
  fs.renameSync(b,a);
}
function skills(sync){
  let base='.agents/skills/', alt='.claude/skills/';
  let names=fs.readdirSync(p(base)).filter(n=>n.startsWith('radar-'));
  requireThat(names.includes('radar-resume'),'Missing canonical skills');
  for(const name of names){
    const f=name+'/SKILL.md',s=read(base+f);
    requireThat(/^[a-z0-9-]+$/.test(name)&&s.startsWith('---\nname: '+name+'\ndescription: "')&&s.includes('\n---\n\n# '),'Bad skill header '+name);
    if(!exists(alt+f)||s!==read(alt+f)){
      requireThat(sync,'Skill mirror differs: '+name+'. Review changes before using sync-skills --write.');
      fs.mkdirSync(path.dirname(p(alt+f)),{recursive:true});
      fs.writeFileSync(p(alt+f),s,'utf8');
      print('Updated generated copy: '+name);
    }
  }
  for(const n of fs.readdirSync(p(alt))) if(n.startsWith('radar-'))requireThat(names.includes(n),'Orphaned skill copy, review manually: '+n);
  return names;
}
const text = x=>typeof x==='string'&&x.trim().length>0;
function valid(a,id,done=false){
  requireThat(a.id===id&&['active','blocked','done'].includes(a.status),'Invalid receipt state '+id);
  for(const k of ['changed','checks','gaps'])requireThat(Array.isArray(a[k])&&a[k].every(text),'Expected nonempty strings in '+k+' for '+id);
  for(const k of ['summary','next','blocker'])requireThat(typeof a[k]==='string','Missing text field '+k+' for '+id);
  if(a.status==='blocked')requireThat(text(a.blocker)&&text(a.next),'Record blocker and next recovery action');
  if(done||a.status==='done')requireThat(a.status!=='blocked'&&!text(a.blocker)&&text(a.summary)&&text(a.next)&&a.changed.length&&a.checks.length,'Cannot finish '+id+' without a summary, changed paths, actual checks, next action and cleared blockers');
}
function inspect(sync=false){
  for(const f of ['AGENTS.md','GEMINI.md','CLAUDE.md','context/DECISIONS.md','docs/design/UI.md','docs/design/tokens.json','context/progress'])requireThat(exists(f),'Missing '+f);
  const names=skills(sync),tasks=json('context/plan.json');
  requireThat(Array.isArray(tasks)&&tasks.length>0,'Empty plan');
  const known=new Set(tasks.map(x=>x.id+'.json'));
  for(const n of fs.readdirSync(p('context/progress')))if(n.endsWith('.json'))requireThat(known.has(n),'Unknown receipt '+n);
  let current=null,last=null,active=null;
  tasks.forEach((t,i)=>{
    requireThat(t.id===String(i+1).padStart(2,'0')&&t.file.startsWith('prompts/'+t.id+'-')&&!t.file.includes('..'),'Unexpected step order or file '+t.id);
    const body=read(t.file);
    requireThat(body.startsWith('# '+t.id+' · '+t.title)&&t.skills.every(n=>names.includes(n)&&body.includes(n+'/SKILL.md'))&&t.checks.every(c=>body.includes(c)),'Prompt, checks or skills drift at '+t.id);
    const file=progress(t.id);
    if(exists(file)){
      requireThat(!current,'Out-of-sequence receipt '+t.id);
      const receipt=json(file);valid(receipt,t.id);
      if(receipt.status==='done')last=receipt;
      else{current=t;active=receipt}
    }else if(!current)current=t;
  });
  return {current,last,active,tasks,names};
}
function next(state){
  const {current:t,active:a,last}=state;
  if(last)print('Last completed: '+last.id+' — '+last.summary+'\nHandoff: '+last.next+'\nGaps: '+(last.gaps.join(' / ')||'none recorded'));
  if(!t){print('All planned steps recorded. Review docs/RELEASE-MATRIX.md before any release.');return}
  print((a?a.status.toUpperCase():'NEXT')+' '+t.id+' — '+t.title+'\nOpen '+t.file+'\nSkills: '+t.skills.join(', '));
  if(a)print('Resume from '+progress(t.id)+'\n'+JSON.stringify(a,null,2));
  print('Read AGENTS.md and context/DECISIONS.md. Reconcile actual changes before editing.');
}
try{
 const [cmd='next',id]=process.argv.slice(2);
 if(cmd==='sync-skills')requireThat(id==='--write','Review mirror changes first. To regenerate Claude copies, use sync-skills --write.');
 const s=inspect(cmd==='sync-skills'),t=s.current;
 if(cmd==='check'||cmd==='sync-skills')print('OK: '+s.tasks.length+' prompts, '+s.names.length+' canonical skills with matching mirrors, '+(s.last?.id||0)+' completed. This checks records only, not application correctness.');
 else if(cmd==='next')next(s);
 else if(cmd==='begin'||cmd==='finish'){
   requireThat(t&&id===t.id,'Expected step '+(t?.id||'none')+'. Run next.');
   if(cmd==='begin'){
     if(!s.active)save(progress(id),template(id));
     next(inspect());
   }else{
     requireThat(s.active,'Begin the step and record evidence first.');
     valid(s.active,id,true);save(progress(id),{...s.active,status:'done'});next(inspect());
   }
 }else fail('Use next, check, begin NN, finish NN, or sync-skills --write.');
}catch(e){console.error('Flow error: '+e.message);process.exitCode=1}
