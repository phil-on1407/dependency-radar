import { DependencyActions } from "./DependencyActions.js";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type Ref } from "react";
import type { ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { AlertTriangleIcon, CheckCircleIcon, PackageIcon, SearchInput, type DependencyTreeNode as Row } from "@philon-radar/ui";
import { fixFor, levels, severity, severityDetail } from "./evidence.js";

type Scan = ProtocolEnvelope<ScanReport>;
type Props = {
  envelope: Scan;
  nodes: readonly Row[];
  selected?: Row | undefined;
  query: string;
  onQuery: (value:string)=>void;
  searchRef: Ref<HTMLInputElement>;
  onPick: (node:Row)=>void;
  truncated:boolean;
};

function pathTo(node:Row, index:Map<string,Row>) {
  const path=[node];
  let current=node;
  while(current.parentPathId && path.length<128) {
    const parent=index.get(current.parentPathId);
    if(!parent)break;
    path.unshift(parent);
    current=parent;
  }
  return path;
}

function state(scan:Scan, row:Row) {
  if(row.status==="affected")return "Affected";
  if(row.status==="unverified")return "Unverified";
  if(!row.depth && !row.sourceLocator && scan.payload.occurrences.some(o=>o.id===row.occurrenceId&&!o.relativeLocator))return "Project";
  const occurrence=scan.payload.occurrences.find(o=>o.id===row.occurrenceId);
  const checked=occurrence?.sourceClassification==="public_registry" && scan.coverage.entries.some(e=>e.ecosystem===occurrence.ecosystem && e.packageName===row.canonicalName && e.version===row.version && e.status==="checked");
  if(!checked)return "Unchecked";
  const fixed=scan.payload.findings.some(f=>f.ecosystem===occurrence.ecosystem && f.canonicalPackage===row.canonicalName && fixFor(f)===row.version);
  return fixed?"Patched":"Checked";
}

export function DependencyNetwork({envelope,nodes,selected,query,onQuery,searchRef,onPick,truncated}:Props) {
  const [scope,setScope]=useState("All scopes");
  const [level,setLevel]=useState("All severities");
  const [affected,setAffected]=useState(false);
  const [zoom,setZoom]=useState<number>();
  const canvas=useRef<HTMLDivElement>(null);
  const [size,setSize]=useState({w:850,h:420});
  const [offset,setOffset]=useState({x:0,y:0});
  const index=useMemo(()=>new Map(nodes.map(n=>[n.pathId,n])),[nodes]);
  const data=useMemo(()=>{
    const included=new Map<string,Row>();
    const colors=new Map<string,string>();
    const q=query.trim().toLowerCase();
    let capped=truncated;
    const sorted=[...nodes].sort((a,b)=>Number(b.status==="affected")-Number(a.status==="affected")||a.depth-b.depth);
    for(const n of sorted){
      if(affected && n.status!=="affected")continue;
      if(scope!=="All scopes" && n.scope!==scope)continue;
      if(level!=="All severities" && !envelope.payload.findings.some(f=>f.affectedOccurrenceIds.includes(n.occurrenceId)&&severity(f)===level))continue;
      if(q && ![n.canonicalName,n.packageName,n.version,...n.advisoryIds].some(s=>s.toLowerCase().includes(q)))continue;
      const route=pathTo(n,index);
      if(included.size>=90){capped=true;break;}
      const status=state(envelope,n);
      for(const part of route){
        included.set(part.pathId,part);
        if(status==="Affected" || status==="Patched" && !colors.has(part.pathId)) colors.set(part.pathId,status);
      }
    }
    const cols=new Map<number,Row[]>();
    for(const n of nodes){
      if(!included.has(n.pathId))continue;
      const list=cols.get(n.depth)??[];
      list.push(n);cols.set(n.depth,list);
    }
    const rows=Math.max(1,...[...cols.values()].map(col=>col.length));
    const gap=rows<=3?138:64;
    const width=252*Math.max(1,cols.size)-12;
    const height=Math.max(220,rows*gap);
    const placed=[...cols.entries()].flatMap(([depth,col])=>col.map((n,i)=>({
      n,x:depth*252+22,y:(height-(col.length-1)*gap)/2+i*gap-24,status:state(envelope,n),
      color:colors.get(n.pathId)
    })));
    const positions=new Map(placed.map(p=>[p.n.pathId,p]));
    const edges=placed.flatMap(end=>{
      const start=positions.get(end.n.parentPathId??"");
      if(!start)return [];
      const x=start.x+196,y=start.y+24;
      return [{id:end.n.pathId,d:`M${x} ${y} C${x+32} ${y} ${end.x-32} ${end.y+24} ${end.x} ${end.y+24}`,color:end.color}];
    });
    return {placed,edges,width,height,capped};
  },[affected,scope,level,nodes,envelope,query,index,truncated]);
  useLayoutEffect(()=>{
    const el=canvas.current;
    if(!el || typeof ResizeObserver==="undefined")return;
    const measure=()=>setSize({w:el.clientWidth,h:el.clientHeight});
    measure();
    const observer=new ResizeObserver(measure);
    observer.observe(el);return ()=>observer.disconnect();
  },[selected]);
  useEffect(()=>{setZoom(undefined);canvas.current?.scrollTo?.(0,0);},[query,scope,level,affected]);
  const fit=Math.min(1.35,(size.w-4)/data.width,(size.h-58)/data.height);
  const scale=zoom??Math.max(.72,fit);
  const paths=selected?data.placed.map(p=>p.n).filter(n=>n.canonicalName===selected.canonicalName && !n.isCycle):[];

  const edgeLines=data.edges.map(e=><path key={e.id} d={e.d} data-route={e.color} className="net-edge" markerEnd="url(#arrow-tip)" />);
  return <div className="network">
    <div className="net-controls">
      <select className="radar-select" aria-label="Filter by scope" value={scope} onChange={e=>setScope(e.target.value)}>
        {["All scopes","Runtime","Dev / CI","Optional"].map(s=><option key={s}>{s}</option>)}
      </select>
      <select className="radar-select" aria-label="Filter by severity" value={level} onChange={e=>setLevel(e.target.value)}>
        {["All severities",...levels].map(s=><option key={s}>{s}</option>)}
      </select>
      <label><input type="checkbox" checked={affected} onChange={e=>setAffected(e.target.checked)}/>Affected paths only</label>
      <SearchInput aria-label="Find package" placeholder="Find package" inputRef={searchRef} value={query} onChange={e=>onQuery(e.target.value)}/>
    </div>
    <div className="net-stage">
      <div className="net-scroll" ref={canvas} onScroll={e=>setOffset({x:e.currentTarget.scrollLeft,y:e.currentTarget.scrollTop})}>
        <div className="net-sheet" style={{width:data.width*scale,height:data.height*scale}}>
          <div style={{position:"relative",width:data.width,height:data.height,transformOrigin:"0 0",transform:`scale(${scale})`}}>
            <svg className="net-links" width={data.width} height={data.height} aria-hidden="true">
              <defs><marker id="arrow-tip" viewBox="0 0 8 8" refX="8" refY="4" markerWidth="7" markerHeight="7" markerUnits="userSpaceOnUse" orient="auto"><path d="M0 0L8 4L0 8Z" fill="var(--connector)"/></marker></defs>
              {edgeLines}</svg>
            {data.placed.map(({n,x,y,status,color})=><button key={n.pathId} className="net-node"
              title={n.canonicalName+" · "+n.version+" · "+n.scope}
              aria-label={`${n.canonicalName} ${n.version} · ${status} · ${n.scope}`}
              data-state={status} data-route={n.depth?color:undefined} aria-pressed={selected?.pathId===n.pathId}
              style={{left:x,top:y}} onClick={()=>onPick(n)}>
              <PackageIcon size={20}/><span><strong>{n.packageName}</strong>
                {status!=="Project" && <small>{n.version==="unresolved" || (selected && n.depth===1 && n.canonicalName!==selected.canonicalName) ? n.scope : n.version}</small>}
              </span>
              {status==="Affected" ? <AlertTriangleIcon size={18}/> : status==="Patched" ? <CheckCircleIcon size={17}/> : null}
            </button>)}
          </div>
        </div>
      </div>
      {!data.placed.length && <p className="net-empty">No paths match these filters.</p>}
      {data.capped && <span className="net-cap">Partial graph · refine the search or open Tree</span>}
      <div className="net-legend">
        {["Project","Dependency","Affected","Patched"].map(label=><span key={label}><i data-state={label}/>{label}</span>)}
        <button aria-label="Zoom out" onClick={()=>setZoom(Math.max(.15,scale*.82))}>−</button>
        <output>{Math.round(scale*100)}%</output>
        <button aria-label="Zoom in" onClick={()=>setZoom(Math.min(3,scale*1.2))}>+</button>
        <button aria-label="Fit graph" onClick={()=>{setZoom(fit);canvas.current?.scrollTo?.(0,0);}}>⛶</button>
      </div>
      {data.placed.length>0 && <svg aria-label="Dependency minimap" className="net-map" viewBox={`0 0 ${data.width} ${data.height}`}
        onClick={e=>{const m=e.currentTarget.getScreenCTM(); if(!m)return;const p=new DOMPoint(e.clientX,e.clientY).matrixTransform(m.inverse());canvas.current?.scrollTo(p.x*scale-size.w/2,p.y*scale-size.h/2);}}>
        {edgeLines}
        {data.placed.map(p=><rect key={p.n.pathId} x={p.x} y={p.y} width="196" height="48" rx="8" data-state={p.color??p.status}/>)}
        <rect x={offset.x/scale} y={offset.y/scale} width={Math.min(data.width,size.w/scale)} height={Math.min(data.height,size.h/scale)} stroke="var(--radar-primary)" strokeWidth="5" fill="transparent"/>
      </svg>}
    </div>
    {selected && paths.length>0 && <section className="v2-panel route-panel"><h2>Dependency paths</h2>
      <table className="v2-table"><thead><tr><th>#</th><th>Path</th><th>Version</th><th>Status</th></tr></thead>
      <tbody>{paths.slice(0,64).map((n,i)=><tr key={n.pathId} data-selected={n.pathId===selected.pathId}>
        <td>{i+1}</td><td><button onClick={()=>onPick(n)}>{pathTo(n,index).map(p=>p.packageName).join(" → ")}</button></td>
        <td>{n.version}</td><td data-state={state(envelope,n)}>{state(envelope,n)}</td>
      </tr>)}</tbody></table>
      {paths.length>64 && <small>Showing 64 of {paths.length} paths</small>}
    </section>}
  </div>;
}

export function NetworkInspector({scan,node,nodes,selectedFindingId,onFinding,onUpgrade,onSettings,children}:{
  scan:Scan;node:Row;nodes:readonly Row[];selectedFindingId:string|null;onFinding:(id:string)=>void;onUpgrade:(id:string)=>void;onSettings:()=>void;children?:React.ReactNode;
}) {
  const occ=scan.payload.occurrences.find(o=>o.id===node.occurrenceId);
  const matches=scan.payload.findings.filter(f=>f.affectedOccurrenceIds.includes(node.occurrenceId));
  const finding=matches.find(f=>f.id===selectedFindingId)??matches[0];
  const adv=scan.payload.advisories.find(a=>a.id===finding?.advisoryId);
  const status=state(scan,node);
  const parent=nodes.find(n=>n.pathId===node.parentPathId);
  const fix=finding?fixFor(finding):undefined;
  return <div className="net-detail">
    <h2>{node.canonicalName}{node.version!=="unresolved" && "@"+node.version}</h2>
    <div className="net-state"><strong data-state={status}>{status}</strong></div>
    {matches.length>1 && <select className="radar-select" aria-label="Advisory for this version"
      value={finding?.id} onChange={event=>onFinding(event.target.value)}>
      {matches.map(f=><option key={f.id} value={f.id}>{f.aliases.find(a=>a.startsWith("CVE-"))??f.advisoryId} · {severity(f)}</option>)}
    </select>}
    <dl>
      {finding && <><dt>Severity</dt><dd>{severityDetail(finding)}</dd></>}
      {node.alias && <><dt>Alias</dt><dd>{node.alias}</dd></>}
      <dt>Parent</dt><dd>{parent?.canonicalName??"No recorded parent"}</dd>
      <dt>Scope</dt><dd>{node.scope}</dd>
      <dt>Workspace</dt><dd>{node.workspace}</dd>
      <dt>Installed</dt><dd>{occ?.observation?.installedVersion ?? occ?.observation?.note ?? "Not checked"}</dd>
      {fix && <><dt>Candidate</dt><dd>{fix}</dd></>}
      {node.sourceLocator && <><dt>Source</dt><dd>{node.sourceLocator}{node.sourceLineSpan && ":"+node.sourceLineSpan[0]}</dd></>}
    </dl>
    <DependencyActions key={scan.scanId+node.occurrenceId} scan={scan} occurrenceId={node.occurrenceId}/>
    <div className="net-guidance">
      <h3>Review evidence</h3>
      <strong>What to check</strong>
      <p>{adv?.summary??"Check the dependency path and advisory coverage. This scan cannot establish runtime exposure."}</p>
      <strong>Suggested action</strong>
      <p>{fix ? `Review ${parent?.canonicalName??node.canonicalName} against ${fix} and repeat the ${node.scope} checks after updating.` : "Verify the selected version and its source before changing dependencies."}</p>
      {finding && <button className="radar-btn radar-btn-primary" onClick={()=>onUpgrade(finding.id)}>Review fix</button>}
    </div>
    {occ?.relativeLocator && <details><summary>Package locator</summary><code>{occ.relativeLocator}</code></details>}
    {children}
    <button className="net-ai" onClick={onSettings}>✧ Optional AI settings <span>→</span></button>
  </div>;
}
