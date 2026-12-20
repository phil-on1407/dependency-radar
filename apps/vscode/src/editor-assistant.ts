import {EditorAiSecretAdapter,type ScanPayloadLike} from "./views.js";
import type {CliBridge} from "./cli-bridge.js";
import type {EditorHostApi,SecretStorageLike} from "./vscode-api.js";

const cloud=["openai","anthropic","deepseek","openrouter","gemini"];
const providers=[...cloud,"ollama","lm_studio"];
type Preview={destinationUrl:string;modelId:string;costNotice:string;redactedPayloadJson:string};
type Draft={summary:string;evidenceIds:string[];conditions:string[];uncertainties:string[];regressionChecks:string[];missingEvidenceNotes:string[]};

export async function configureEditorKey(host:EditorHostApi,storage:SecretStorageLike){
  const index=await host.choose?.("Editor key · fixed provider origin",cloud);
  const provider=index===undefined?undefined:cloud[index];
  if(!provider)return;
  const adapter=new EditorAiSecretAdapter(storage);
  const action=await host.choose?.(provider+" · VS Code SecretStorage",["Save or replace key","Delete key"]);
  const id="editor.v1."+provider;
  if(action===0){
    const key=await host.input?.("Enter "+provider+" API key for this editor only",true);
    if(!key?.trim() || !host.isWorkspaceTrusted)return;
    if(!await host.confirm?.("Save "+provider+" key?","This replaces the editor entry only. Desktop keys are separate.","Save key"))return;
    await adapter.saveKey(id,key);
    host.showInformationMessage("Editor key saved.");
  }else if(action===1 && await host.confirm?.("Delete "+provider+" editor key?","This affects only VS Code SecretStorage.","Delete key")){
    await adapter.deleteKey(id);
    host.showInformationMessage("Editor key deleted.");
  }
}

export async function explainFinding(host:EditorHostApi,storage:SecretStorageLike,bridge:CliBridge,report:ScanPayloadLike,complete:boolean,signal:AbortSignal,valid:()=>boolean){
  const choices=report.findings?.flatMap(f=>f.evidenceState==="affected" && f.id?
    f.affectedVersions?.map(version=>({findingId:f.id,version,label:f.canonicalPackage+"@"+version+" · "+f.advisoryId}))??[]:[])??[];
  if(!choices.length){host.showInformationMessage("No confirmed findings to explain.");return;}
  const selected=await host.choose?.("Select a finding and version",choices.map(c=>c.label));
  const item=selected===undefined?undefined:choices[selected];
  if(!item || !valid())return;
  const index=await host.choose?.("Choose a provider for this request",providers);
  const provider=index===undefined?undefined:providers[index];
  if(!provider || !valid())return;
  const model=(await host.input?.("Model ID for "+provider,false))?.trim();
  if(!model || !valid())return;
  const input={provider,model,report,complete,findingId:item.findingId,version:item.version};
  async function request<T>(body:unknown):Promise<T>{
    if(!valid())throw new Error("Selection changed.");
    const result=await bridge.runRaw(["editor-explain"],{stdin:JSON.stringify(body),signal,
      requiresTrust:true,workspaceTrusted:host.isWorkspaceTrusted,timeoutMs:90000});
    if(result.exitCode!==0)throw new Error("No validated result.");
    return JSON.parse(result.stdout) as T;
  }
  const reviewed=await request<Preview>(input);
  if(!valid() || !await host.confirm?.("Send this evidence to "+provider+"?",[
    reviewed.destinationUrl,reviewed.modelId,reviewed.costNotice,reviewed.redactedPayloadJson
  ].join("\n"),"Send once") || !valid())return;
  const secret=cloud.includes(provider)?await new EditorAiSecretAdapter(storage).readReviewedKey("editor.v1."+provider):undefined;
  if(!valid())return;
  if(cloud.includes(provider) && !secret){
    host.showInformationMessage("Run Manage Editor AI Key for this provider first.");return;
  }
  const draft=await request<Draft>({...input,reviewed,secret});
  return {summary:draft.summary,details:[...draft.evidenceIds,...draft.conditions,...draft.regressionChecks],
    unknowns:[...draft.uncertainties,...draft.missingEvidenceNotes]};
}
