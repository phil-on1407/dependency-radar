import { useEffect, useMemo, useState } from "react";
import type { Finding, ProtocolEnvelope, ScanReport } from "@philon-radar/contracts";
import { invoke } from "@tauri-apps/api/core";
import { fixFor, levels, severity, type Level } from "./evidence.js";

type Point = { label:string; count:number|null; partial:boolean };
const pointLabel = (d:Point) => d.count===null ? "Unverified" : String(d.count)+(d.partial?"+":"");
type Envelope = ProtocolEnvelope<ScanReport>;

function Trend({envelope}:{envelope:Envelope}) {
  const [data,setData]=useState<Point[]>([]);
  const [error,setError]=useState(false);
  const {projectKey}=envelope.payload.scan;
  useEffect(()=>{
    let active=true;
    const load = invoke<Point[]>("project_trend",{projectKey});
    void load.then(rows=>{if(active)setData(rows);}).catch(()=>{if(active)setError(true);});
    return ()=>{active=false;};
  },[projectKey,envelope.scanId]);
  const peak=Math.max(2,...data.map(d=>d.count??0));
  const max=peak<=4?peak:Math.ceil(peak/4)*4;
  const ticks=Array.from({length:Math.min(5,max+1)},(_,i)=>Math.round(max*(1-i/Math.min(4,max))));
  const x=(i:number)=>data.length===1 ? 304 : 38+i*532/(data.length-1);
  const y=(n:number)=>158-n/max*137;
  const path=data.map(({count,partial},i)=>count===null || partial ? "" : data[i-1]?.count==null || data[i-1]?.partial ? `M${x(i)},${y(count)}` : `H${x(i)}V${y(count)}`).join(" ");
  return <section className="v2-panel trend">
    <h2>Open findings over the last 30 days</h2>
    {data.some(d=>d.count!==null) ? <>
      <svg viewBox="0 0 608 190" role="img" aria-label={data.map(d=>d.label+" "+pointLabel(d)).join(", ")}>
        <defs><linearGradient id="chart-fill" x1="0" y1="0" x2="0" y2="1"><stop stopColor="var(--radar-primary)" stopOpacity=".34"/><stop offset="1" stopColor="var(--radar-primary)" stopOpacity=".05"/></linearGradient></defs>
        {ticks.map(t=><g key={t}><path d={`M38 ${y(t)}H570`} className="v2-gridline"/><text x="27" y={y(t)+4} textAnchor="end">{t}</text></g>)}
        {data.map(({label,count,partial},i)=>{
          const next=data[i+1];
          const show=i===data.length-1 || i%Math.ceil(data.length/6)===0;
          return <g key={i}>
            {show && <><path d={`M${x(i)} 21V158`} className="v2-gridline"/><text x={x(i)} y="181" textAnchor="middle">{label}</text></>}
            {!partial && count!==null && next && !next.partial && next.count!==null && <rect x={x(i)} y={y(count)} width={x(i+1)-x(i)} height={158-y(count)} fill="url(#chart-fill)"/>}
          </g>;
        })}
        <path d={path} fill="none" stroke="var(--radar-primary)" strokeWidth="2.6" strokeLinejoin="round"/>
        {data.map((d,i)=>d.count===null ? <text key={i} x={x(i)} y="100" textAnchor="middle">?</text> :
          <g key={i}>
            <circle cx={x(i)} cy={y(d.count)} r="5" fill={d.partial?"var(--radar-warning)":"var(--radar-primary)"} stroke="var(--radar-surface)" strokeWidth="1.5">
              <title>{d.label} · {pointLabel(d)}</title>
            </circle>
            {i===data.length-1 && <text x={x(i)} y={y(d.count)-10} textAnchor="middle">{pointLabel(d)}</text>}
          </g>)}
      </svg>
      {data.some(d=>d.partial && d.count!==null) && <small>+ Confirmed minimum from a partial scan</small>}
      {data.some(d=>d.count===null) && <small>? Unverified snapshot</small>}
    </> : <p className="v2-empty">{error ? "History unavailable." : "Checked snapshots will appear here after an advisory scan."}</p>}
  </section>;
}

type Props = {
  envelope:Envelope;
  onPick:(finding:Finding)=>void;
  onSeeAll:()=>void;
  onDependencies:()=>void;
  onGaps:()=>void;
};

export function SecurityOverview({envelope,onPick,onSeeAll,onDependencies,onGaps}:Props){
  const {payload,coverage}=envelope;
  const [filter,setFilter]=useState<{workspace?:string;level:Level}>();
  const occurrences = useMemo(()=>new Map(payload.occurrences.map(o=>[o.id,o])),[payload]);
  const open=payload.findings.filter(f=>f.evidenceState==="affected");
  const checked=coverage.checkedCount>0 && coverage.complete;
  const details=open.map(f=>{
    const paths=f.affectedPaths;
    const workspaces=new Set(paths.map(p=>occurrences.get(p.occurrenceIds[0]??"")?.workspace??"."));
    if(!workspaces.size) for(const id of f.affectedOccurrenceIds)workspaces.add(occurrences.get(id)?.workspace??".");
    if(!workspaces.size)workspaces.add(".");
    return {f,level:severity(f),workspaces,fix:fixFor(payload,f),scope:[...new Set(paths.map(p=>p.effectiveScope==="dev"?"Dev / CI":p.effectiveScope))].join(", ")||"Unknown"};
  }).sort((a,b)=>levels.indexOf(a.level)-levels.indexOf(b.level)|| (b.f.severity.state==="known"?b.f.severity.score??-1:-1)-(a.f.severity.state==="known"?a.f.severity.score??-1:-1)||b.f.affectedPaths.length-a.f.affectedPaths.length);
  const names=[...new Set([...payload.occurrences.filter(o=>!o.relativeLocator).map(o=>o.workspace),...details.flatMap(d=>[...d.workspaces])])];
  const visible=details.filter(d=>!filter || (d.level===filter.level && (!filter.workspace||d.workspaces.has(filter.workspace))));
  const bands=levels.filter(level=>(level!=="Unknown"&&level!=="None")||details.some(d=>d.level==="Unknown"));
  const counts=bands.map(level=>details.filter(d=>d.level===level).length);
  let cursor=0;
  const stops=bands.map((band,i)=>{
    const count=counts[i]??0;
    const start=cursor;
    cursor+=count/Math.max(1,open.length)*100;
    return `var(--severity-${levels.indexOf(band)}) ${start}% ${cursor}%`;
  });
  const unchecked=coverage.unresolvedCount+coverage.failedCount+coverage.notRequestedCount+coverage.excludedCount+coverage.unsupportedCount;
  const number=(n:number)=>checked?n:n? n+"+" : "—";
  return <>
    <div className="v2-panel metrics">
      <button onClick={onDependencies}>Dependencies<strong>{payload.occurrences.filter(o=>o.relativeLocator).length}</strong></button>
      <button onClick={onSeeAll}>Open findings<strong style={{color:open.length?"var(--radar-critical)":undefined}}>{number(open.length)}</strong></button>
      <div>Fixes available<strong style={{color:"var(--radar-success)"}}>{number(details.filter(d=>d.fix).length)}</strong></div>
      <button onClick={onGaps}>Unchecked<strong>{unchecked}</strong></button>
    </div>
    <div className="v2-charts">
      <Trend envelope={envelope}/>
      <section className="v2-panel distribution">
        <h2>Findings by severity</h2>
        <div>
          <div className="v2-donut" style={{background:open.length ? `conic-gradient(${stops.join(",")})`:"var(--radar-border)"}}><strong>{number(open.length)}</strong></div>
          <div className="severity-key">{bands.map((level,i)=><button key={level} aria-pressed={filter?.level===level} disabled={!counts[i]} onClick={()=>setFilter(filter?.level===level?undefined:{level})}>
            <i style={{background:`var(--severity-${levels.indexOf(level)})`}}/>{level}<b>{number(counts[i]??0)}</b>
          </button>)}</div>
        </div>
      </section>
    </div>
    <section className="v2-panel">
      <h2>Risk by workspace</h2>
      <div className="v2-table-wrap"><table className="v2-table heatmap">
        <thead><tr><th>Workspace</th>{bands.map(l=><th key={l}>{l}</th>)}</tr></thead>
        <tbody>{names.map(name=><tr key={name}><td>{name==="."?payload.scan.projectName:name}</td>
          {bands.map(level=>{
            const count=details.filter(d=>d.level===level&&d.workspaces.has(name)).length;
            return <td key={level}><button aria-label={`${name}, ${level}, ${count} known findings`} disabled={!count} aria-pressed={filter?.workspace===name && filter.level===level}
              style={{background:count?`color-mix(in srgb,var(--severity-${levels.indexOf(level)}) ${Math.min(54,24+count*6)}%,transparent)`:undefined}}
              onClick={()=>setFilter(filter?.level===level && filter.workspace===name?undefined:{workspace:name,level})}>{number(count)}</button></td>;
          })}</tr>)}</tbody>
      </table></div>
    </section>
    <section className="v2-panel">
      <div className="v2-between"><h2>Fix first</h2>
        {filter && <button className="v2-link" onClick={()=>setFilter(undefined)}>{filter.workspace} {filter.level} ×</button>}
        <button className="v2-link" onClick={onSeeAll}>See all →</button>
      </div>
      {visible.length ? <div className="v2-table-wrap"><table className="v2-table priority">
        <thead><tr><th>Package</th><th>Severity</th><th>Scope</th><th>Action</th></tr></thead>
        <tbody>{visible.slice(0,6).map(({f,level,scope,fix})=><tr key={f.id} onClick={()=>onPick(f)}>
          <td>{f.canonicalPackage} {f.affectedVersions.join(", ")}
            <br/><small>{f.aliases.find(a=>a.startsWith("CVE-"))??f.advisoryId}</small>
          </td>
          <td><i style={{background:`var(--severity-${levels.indexOf(level)})`}}/>{level}</td>
          <td>{scope}</td><td><button className="v2-link" onClick={e=>{e.stopPropagation();onPick(f);}}>{fix ? "Review fix "+fix:"Review finding"} →</button></td>
        </tr>)}</tbody>
      </table></div> : <p className="v2-empty">{checked?"No matching open findings.":"No verified priority list for this scan."}</p>}
    </section>
  </>;
}
