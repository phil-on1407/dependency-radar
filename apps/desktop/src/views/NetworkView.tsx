import {useEffect,useRef,useState} from "react";
import {ArrowLeftIcon,Button,ChevronRightIcon,NetworkIcon,SearchInput,StatusBadge} from "@philon-radar/ui";
import type {NetworkFrame,NetworkPeer,NetworkProcess,NetworkSession} from "../network.js";
import "../styles/traffic.css";

function bytes(n:number|null){
  if(n===null)return "—";
  const power=Math.min(4,Math.floor(Math.log2(Math.max(1,n))/10));
  return Number((n/1024**power).toFixed(2))+" "+["B","KiB","MiB","GiB","TiB"][power];
}
function time(frame:NetworkFrame,at:number|null){
  if(at===null)return "—";
  return new Date((frame.sampledAt-frame.elapsed+at)*1000).toLocaleTimeString();
}
function address(peer:NetworkPeer){
  return (peer.ip.includes(":")?"["+peer.ip+"]":peer.ip)+":"+peer.port;
}
function volume(p:NetworkPeer){
  return (p.sent??0)+(p.received??0);
}

function hints(app:NetworkProcess,dismissed:string[]){
  const rules=[];
  const regular=app.peers.find(p=>p.interval!==null);
  if(regular)rules.push({label:"Regular activity",text:`Five upload bursts to ${address(regular)} about ${regular.interval} seconds apart, within 15% of the median interval. Scheduled sync can cause this pattern.`});
  if(app.highUpload)rules.push({label:"High upload volume",text:"At least 10 MiB sent in five minutes and at least ten times as much sent as received. Backups and file transfers can look like this."});
  const count=app.peers.filter(p=>p.new).length;
  if(count)rules.push({label:"New destination",text:`${count} ${count===1?"peer was":"peers were"} first observed after the session baseline. This says nothing about reputation.`});
  return rules.map(r=>({...r,key:app.id+":"+r.label})).filter(r=>!dismissed.includes(r.key));
}

function Activity({app,frame}:{app:NetworkProcess;frame:NetworkFrame}){
  const count=frame.seconds/10;
  const peak=Math.max(1,...app.chart.flatMap(pair=>pair??[]));
  const parts=["","",""];
  app.chart.forEach((pair,i)=>{
    const x=(count-app.chart.length+i)*10;
    const start=frame.view.from+i*10;
    if(!pair || frame.view.gaps.some(t=>t>=start && t<start+10)){
      parts[2]+=`M${x} 0h8v80h-8Z`;
    }
    if(pair)pair.forEach((n,k)=>{
      if(!n)return;
      const height=Math.max(2,Math.round(38*n/peak));
      parts[k]+=`M${x} ${k===0?39-height:41}h8v${height}h-8Z`;
    });
  });
  return <svg className="traffic-plot" viewBox={`0 0 ${count*10} 80`} preserveAspectRatio="none" aria-hidden="true">
    {app.chart.length<count && <rect width={(count-app.chart.length)*10} height="80" fill="var(--radar-border)" opacity=".22"/>}
    <path d={parts[2]} fill="var(--radar-warning)" opacity=".18"/>
    <path d={`M0 40H${count*10}`} stroke="var(--radar-interactive-border)" strokeWidth="1" vectorEffect="non-scaling-stroke"/>
    <path d={parts[0]} fill="var(--radar-primary)"/>
    <path d={parts[1]} fill="var(--radar-success)"/>
  </svg>;
}

function Consent({monitor}:{monitor:NetworkSession}){
  const [review,setReview]=useState(false);
  return <section className="traffic-intro v2-panel">
    <NetworkIcon size={38}/>
    <h2>See which apps use your network</h2>
    <p>Follow traffic from processes owned by your macOS account. You can monitor this device without opening a project.</p>
    <dl>
      <dt>Visible</dt><dd>Process names, PIDs, IP addresses, ports, TCP or UDP, timestamps and byte counts.</dd>
      <dt>Private</dt><dd>The monitor reads counters only. It never reads packet contents, resolves names or uploads data.</dd>
      <dt>Session only</dt><dd>Up to 15 minutes in memory. Stop and clear removes the session. Closing this window stops monitoring.</dd>
    </dl>
    {monitor.error && <p role="alert">{monitor.error}</p>}
    {monitor.available===undefined?<p role="status">Checking availability…</p>:
      !monitor.available?<p role="status">Network monitoring requires macOS with the system nettop tool. Other views remain available.</p>:
      !review?<Button variant="primary" id="traffic-start" onClick={()=>setReview(true)}>Start monitoring</Button>:
      <div className="traffic-consent" role="group" aria-label="Session permission">
        <strong>Allow network monitoring on this Mac?</strong>
        <p>Dependency Radar will read local socket counters about once per second, even on other tabs. IP addresses may reveal private services. No connections are blocked.</p>
        <div className="project-actions">
          <Button variant="primary" onClick={()=>void monitor.start()}>Allow this session</Button>
          <Button autoFocus onClick={()=>{setReview(false);requestAnimationFrame(()=>document.getElementById("traffic-start")?.focus());}}>Cancel</Button>
        </div>
      </div>}
  </section>;
}

function ProcessDetail({app,frame,monitor,onBack}:{
  app:NetworkProcess;frame:NetworkFrame;monitor:NetworkSession;onBack:()=>void;
}){
  const items=hints(app,monitor.dismissed);
  return <>
    <div className="traffic-row">
      <Button autoFocus onClick={onBack}><ArrowLeftIcon/>All apps</Button>
      <h2>{app.name}</h2><small>PID {app.pid}</small>
    </div>
    <section className="v2-panel traffic-detail" aria-label="Process activity">
      <div className="traffic-row">
        <strong className="traffic-tx">↑ {bytes(app.sent)} sent</strong>
        <strong className="traffic-rx">↓ {bytes(app.received)} received</strong>
      </div>
      <Activity app={app} frame={frame}/>
      <div className="v2-between"><small>{time(frame,frame.elapsed-frame.seconds)}</small><small>10-second intervals</small><small>{time(frame,frame.elapsed)}</small></div>
      <dl className="traffic-times">
        <div><dt>First seen</dt><dd>{time(frame,app.first)}</dd></div>
        <div><dt>Last sent</dt><dd>{time(frame,app.sentAt)}</dd></div>
        <div><dt>Last received</dt><dd>{time(frame,app.receivedAt)}</dd></div>
        <div><dt>Last seen</dt><dd>{time(frame,app.last)}</dd></div>
      </dl>
      <details><summary>Activity table</summary>
        <table className="v2-table"><thead><tr><th>Interval start</th><th>Sent</th><th>Received</th></tr></thead>
          <tbody>{app.chart.map((pair,i)=><tr key={i}><td>{time(frame,frame.view.from+i*10)}</td>
            <td>{bytes(pair?.[0]??null)}</td><td>{bytes(pair?.[1]??null)}</td></tr>)}</tbody>
        </table>
      </details>
    </section>
    {items.length>0 && <section className="traffic-hints" aria-label="Review hints">
      {items.map(hint=><div className="v2-between" key={hint.key}>
        <div><strong>{hint.label}</strong><p>{hint.text}</p></div>
        <Button variant="ghost" aria-label={"Dismiss "+hint.label} onClick={()=>monitor.dismiss(hint.key)}>Dismiss</Button>
      </div>)}
    </section>}
    <section className="traffic-peers">
      <h2>Observed peers ({app.peers.length})</h2>
      <p>Short connections and unconnected UDP may lack a peer. Peer totals can differ from process totals. A VPN or proxy can be the visible destination.</p>
      {app.peers.length?<div className="v2-table-wrap">
        <table className="v2-table" aria-label="Observed peers"><thead><tr><th>IP address</th><th>Transport</th><th>Sent</th><th>Received</th><th>First seen</th><th>Last seen</th></tr></thead>
          <tbody>{[...app.peers].sort((a,b)=>volume(b)-volume(a)).map(p=><tr key={p.protocol+address(p)}>
            <td><bdi>{p.ip}</bdi><small>{p.scope}{p.new?" · First seen this session":""}</small></td>
            <td>{p.protocol} · {p.port}</td><td>{bytes(p.sent)}</td><td>{bytes(p.received)}</td>
            <td>{time(frame,p.first)}</td><td>{time(frame,p.last)}</td>
          </tr>)}</tbody>
        </table>
      </div>:<p>No peer address was available for this process.</p>}
      <small>Connection metadata cannot identify the request path, response status or content.</small>
    </section>
  </>;
}

function ActivityView({monitor,frame}:{monitor:NetworkSession;frame:NetworkFrame}){
  const [query,setQuery]=useState("");
  const [sort,setSort]=useState<"sent"|"received"|"last">("sent");
  const [selected,setSelected]=useState("");
  const previous=useRef("");
  const scroll=useRef(0);
  const panel=useRef<HTMLDivElement>(null);
  const search=useRef<HTMLInputElement>(null);
  useEffect(()=>{
    const main=panel.current?.closest("main");
    if(selected && main)main.scrollTop=0;
    else if(previous.current){
      const row=document.getElementById("process-"+previous.current);
      (row??search.current)?.focus({preventScroll:true});
      if(main)main.scrollTop=scroll.current;
      row?.scrollIntoView?.({block:"nearest"});
    }
    previous.current=selected;
    const key=(e:KeyboardEvent)=>{
      if(e.key==="Escape" && selected)setSelected("");
      if(!selected && (e.metaKey || e.ctrlKey) && ["f","k"].includes(e.key.toLowerCase())){
        e.preventDefault();search.current?.focus();
      }
    };
    window.addEventListener("keydown",key);
    return ()=>window.removeEventListener("keydown",key);
  },[selected]);
  const {apps,skipped,gaps}=frame.view;
  const current=apps.find(a=>a.id===selected);
  const term=query.trim().toLowerCase();
  const display=apps.filter(a=>!term || a.name.toLowerCase().includes(term) || String(a.pid).includes(term)
    || a.peers.some(p=>address(p).toLowerCase().includes(term)))
    .sort((a,b)=>(b[sort]??-1)-(a[sort]??-1)||a.name.localeCompare(b.name));
  const active=display.filter(a=>a.sent || a.received).length;
  const measured=display.some(a=>a.sent!==null || a.received!==null);
  const span=frame.elapsed-frame.view.from;
  return <div className="traffic-body" ref={panel}>
    <div className="v2-between">
      <small>Window {Math.floor(span/60)}m {span%60}s · One-second sampling · Short connections may be missed</small>
      <select aria-label="Time window" className="radar-select" value={monitor.pending?.type==="window"?monitor.pending.seconds:frame.seconds}
        disabled={!!monitor.pending} onChange={e=>monitor.send({type:"window",seconds:Number(e.target.value)})}>
        <option value="60">Last minute</option><option value="300">Last 5 minutes</option><option value="900">Last 15 minutes</option>
      </select>
    </div>
    {frame.warming && <p role="status">Establishing a baseline. Earlier traffic is excluded.</p>}
    {frame.paused && <p role="status">Sampling paused. Older activity expires after 15 minutes. Resume starts a new baseline.</p>}
    {!!(skipped||gaps.length) && <p className="traffic-warning">Partial coverage · {skipped} skipped rows or resets this session · {gaps.length} sampling gaps in view. Totals are lower bounds.</p>}
    {current?<ProcessDetail app={current} frame={frame} monitor={monitor} onBack={()=>setSelected("")}/>:
      selected?<div className="v2-between"><p>This process is outside the selected window.</p><Button onClick={()=>setSelected("")}>All apps</Button></div>:<>
        <div className="v2-between">
          <h2>{measured?`${active} ${active===1?"process":"processes"} with traffic`:"Processes"} <span>· {display.filter(a=>hints(a,monitor.dismissed).length).length} to review</span></h2>
          <div className="traffic-row">
            <SearchInput inputRef={search} aria-label="Find app or peer" placeholder="App, PID or IP" value={query} onChange={e=>setQuery(e.target.value)}/>
            <select className="radar-select" aria-label="Sort processes" value={sort} onChange={e=>setSort(e.target.value as typeof sort)}>
              <option value="sent">Most sent</option><option value="received">Most received</option><option value="last">Last seen</option>
            </select>
          </div>
        </div>
        <div className="traffic-legend"><span className="traffic-tx">↑ Sent</span><span className="traffic-rx">↓ Received</span>
          <small>10-second intervals · Scale per process · Shading marks gaps</small></div>
        <div className="traffic-list">
          <div className="traffic-grid traffic-columns"><span>Process</span><span>Activity</span><span>Sent</span><span>Received</span><span>Top observed peer</span></div>
          {display.map(a=>{
            const peer=a.peers.reduce<NetworkPeer|undefined>((best,p)=>!best||volume(p)>volume(best)?p:best,undefined);
            const review=hints(a,monitor.dismissed)[0];
            return <button className="traffic-grid traffic-process" id={"process-"+a.id} key={a.id}
              onClick={()=>{scroll.current=panel.current?.closest("main")?.scrollTop??0;setSelected(a.id);}}>
              <span className="traffic-name"><span className="traffic-icon" aria-hidden="true">{a.name[0]?.toUpperCase()}</span>
                <span><strong><bdi>{a.name}</bdi></strong><small className={review?"traffic-warning":""}>{review?.label??"PID "+a.pid}</small></span></span>
              <Activity app={a} frame={frame}/>
              <span className="traffic-tx">↑ {bytes(a.sent)}</span><span className="traffic-rx">↓ {bytes(a.received)}</span>
              <span className="traffic-peer">{peer?<><bdi>{peer.ip}</bdi><small>{peer.protocol} · {peer.port}{a.peers.length>1?" · +"+(a.peers.length-1)+" more":""}</small></>:"Unknown"}</span>
              <ChevronRightIcon/>
            </button>;
          })}
          {!display.length && <p className="v2-empty">{term?"No matching processes":"No visible sockets for your account in this window. Coverage may be limited."}</p>}
        </div>
        <small>— means no comparable counters. Processes and helpers are listed separately. Review hints describe activity and cannot establish intent.</small>
      </>}
  </div>;
}

export function NetworkView({monitor}:{monitor:NetworkSession}){
  const {session,frame,pending}=monitor;
  const panel=useRef<HTMLElement>(null);
  useEffect(()=>{
    const main=panel.current?.closest("main");
    if(main)main.scrollTop=0;
  },[session]);
  return <section aria-label="Network monitor" className="traffic" ref={panel}>
    <div className="v2-between traffic-head">
      <div className="traffic-row"><h1>Network</h1>
        <StatusBadge tone={frame?.paused?"warning":frame?"success":"unknown"}>{!session?"Off":!frame?"Starting…":frame.paused?"Paused":"Monitoring"}</StatusBadge>
      </div>
      {session && <div className="traffic-row">
        {frame && <Button disabled={!!pending} onClick={()=>monitor.send({type:frame.paused?"resume":"pause"})}>
          {pending?.type==="pause"?"Pausing…":pending?.type==="resume"?"Resuming…":frame.paused?"Resume":"Pause"}</Button>}
        <Button onClick={monitor.stop}>Stop and clear</Button>
      </div>}
    </div>
    {!session?<Consent monitor={monitor}/>:frame?<ActivityView monitor={monitor} frame={frame}/>:<p role="status">Opening local network counters…</p>}
  </section>;
}
