import {Channel,invoke} from "@tauri-apps/api/core";
import {useEffect,useRef,useState} from "react";

type Totals={
  first:number;last:number;sentAt:number|null;receivedAt:number|null;
  sent:number|null;received:number|null;
};
export type NetworkPeer=Totals & {
  ip:string;port:number;protocol:"TCP"|"UDP";scope:string;new:boolean;interval:number|null;
};
export type NetworkProcess=Totals & {
  id:string;pid:number;name:string;peers:NetworkPeer[];highUpload:boolean;
  chart:([number,number]|null)[];
};
export type NetworkFrame={
  session:string;sequence:number;elapsed:number;sampledAt:number;seconds:number;
  paused:boolean;warming:boolean;error:null;
  view:{apps:NetworkProcess[];skipped:number;gaps:number[];from:number};
};
type Update=NetworkFrame|{session:string;sequence:number;error:string;view:null};
type Control={type:"pause"|"resume"|"stop"}|{type:"window";seconds:number}|{type:"ack";sequence:number};
const control=(session:string,action:Control)=>invoke("network_control",{session,action});

// Keep this session separate from project selection, filters, snapshots and requests.
export function useNetworkSession(visible:boolean){
  const [available,setAvailable]=useState<boolean>();
  const [session,setSession]=useState("");
  const [error,setError]=useState("");
  const [frame,setFrame]=useState<NetworkFrame>();
  const latest=useRef<NetworkFrame|undefined>(undefined);
  const [paused,setPaused]=useState(false);
  const [pending,setPending]=useState<Control>();
  const [dismissed,setDismissed]=useState<string[]>([]);
  const current=useRef("");
  const timer=useRef<number | undefined>(undefined);
  const shown=useRef(visible);

  useEffect(()=>{
    shown.current=visible;
    setFrame(visible?latest.current:undefined);
  },[visible]);
  useEffect(()=>{
    if(!visible || session)return;
    let active=true;
    void invoke<boolean>("network_available").then(ok=>{if(active)setAvailable(ok);})
      .catch(()=>{if(active)setAvailable(false);});
    return ()=>{active=false;};
  },[visible,session]);

  useEffect(()=>()=>{
    window.clearTimeout(timer.current);
    const id=current.current;
    current.current="";
    latest.current=undefined;
    if(id)void control(id,{type:"stop"}).catch(()=>{});
  },[]);

  function stop(reason=""){
    const id=current.current;
    current.current="";
    latest.current=undefined;
    window.clearTimeout(timer.current);
    setSession("");
    setFrame(undefined);
    setPaused(false);
    setPending(undefined);
    setDismissed([]);
    setError(reason);
    if(id)void control(id,{type:"stop"}).catch(()=>{
      if(!current.current && !reason)setError("Stop could not be confirmed. Close the window to end monitoring.");
    });
  }
  function send(action:Control){
    const id=current.current;
    if(!id)return;
    if(action.type!=="ack")setPending(action);
    void control(id,action).catch(()=>{
      if(current.current===id)stop("The network session was interrupted. Start again to retry.");
    });
  }
  async function start(){
    if(current.current || !available)return;
    const id=crypto.randomUUID();
    current.current=id;
    setSession(id);
    setError("");
    let sequence=0;
    function watch(){
      window.clearTimeout(timer.current);
      timer.current=window.setTimeout(()=>{
        if(current.current===id)stop("Network updates stopped. The session was cleared.");
      },12000);
    }
    watch();
    try{
      const events=new Channel<Update>(event=>{
        if(current.current!==id || event.session!==id || event.sequence<=sequence)return;
        sequence=event.sequence;
        if(!event.view){stop(event.error);return;}
        watch();
        send({type:"ack",sequence});
        // Avoid rerendering large dependency graphs in the background.
        latest.current=event;
        if(shown.current)setFrame(event);
        setPaused(event.paused);
        setPending(action=>{
          if(action?.type==="window" && event.seconds===action.seconds)return;
          if(action?.type==="pause" && event.paused)return;
          if(action?.type==="resume" && !event.paused)return;
          return action;
        });
      });
      await invoke("network_start",{session:id,approved:true,events});
      if(current.current!==id)void control(id,{type:"stop"}).catch(()=>{});
    }catch(e){
      if(current.current===id)stop(typeof e==="string"?e:"Unable to start monitoring. Check macOS access and retry.");
    }
  }
  return {available,session,frame,paused,error,pending,dismissed,start,send,
    dismiss:(id:string)=>setDismissed(old=>[...old,id]),stop:()=>stop()};
}
export type NetworkSession=ReturnType<typeof useNetworkSession>;
