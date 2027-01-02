import { describe, it } from "node:test";
import * as assert from "node:assert/strict";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { CliBridge, cliFilename } from "./cli-bridge.js";
import { activateWithHost } from "./extension.js";
import {
  CREATOR_NAME,
  CREATOR_URL,
  EditorAiSecretAdapter,
  SUPPORT_URL,
  FindingsTreeProvider,
  buildDiagnosticsByFile,
  isSafeRelativeSourcePath,
  renderInspectorHtml,
} from "./views.js";
import type { DiagnosticCollectionLike, DiagnosticLike, EditorHostApi, ExtensionContextLike, WebviewPanelLike } from "./vscode-api.js";

function findLocalCliBinary(): string {
  const root = resolve(process.cwd(), "../..");
  const debug = join(root, "target", "debug", cliFilename());
  return existsSync(debug) ? debug : join(root, "target", "release", cliFilename());
}

function makeMockHost(trusted: boolean, workspaceRoot: string | undefined) {
  const commands = new Map<string, (...args: unknown[]) => unknown>();
  const diagnostics = new Map<string, readonly DiagnosticLike[]>();
  const panels: WebviewPanelLike[] = [];
  const messages: string[] = [];

  const diagCollection: DiagnosticCollectionLike = {
    set(file, list) {
      diagnostics.set(file, list);
    },
    delete(file) {
      diagnostics.delete(file);
    },
    clear() {
      diagnostics.clear();
    },
    dispose() {
      diagnostics.clear();
    },
  };

  const host: EditorHostApi = {
    isWorkspaceTrusted: trusted,
    workspaceRoot,
    registerCommand(cmd, handler) {
      commands.set(cmd, handler);
      return { dispose() { commands.delete(cmd); } };
    },
    registerTreeDataProvider() {
      return { dispose() {} };
    },
    createDiagnosticCollection() {
      return diagCollection;
    },
    createWebviewPanel(_type, title) {
      const panel: WebviewPanelLike = { title, html: "", dispose() {} };
      panels.push(panel);
      return panel;
    },
    showInformationMessage(m) { messages.push(m); },
    showWarningMessage(m) { messages.push(m); },
    showErrorMessage(m) { messages.push(m); },
    async openExternalUrl() { return true; },
  };

  const store = new Map<string, string>();
  const context: ExtensionContextLike = {
    extensionPath: "/fake-ext",
    secrets: {
      async get(k) { return store.get(k); },
      async store(k, v) { store.set(k, v); },
      async delete(k) { store.delete(k); },
    },
    subscriptions: [],
  };

  return { host, context, commands, diagnostics, panels, messages };
}

describe("VS Code / Cursor views, diagnostics, HTML isolation, and commands (Step 38)", () => {
  it("runs scan, compare B->D (Unverified), credits, cancel, clear diagnostics, and rejects untrusted scan", async () => {
    const repoRoot = resolve(process.cwd(), "../..");
    const bridge = new CliBridge(findLocalCliBinary());
    const { host, context, commands, diagnostics, panels, messages } = makeMockHost(false, repoRoot);

    const ext = activateWithHost(context, host, bridge);
    try {
      // Untrusted workspace blocks real project scan.
      await commands.get("philonRadar.scanWorkspace")?.();
      assert.ok(messages.some((m) => /not trusted/i.test(m)));

      // Sample B runs offline and populates findings tree.
      await commands.get("philonRadar.scanWorkspace")?.("B", repoRoot);
      const children = ext.treeProvider.getChildren();
      assert.ok(children.length >= 2);
      assert.ok(children[0]?.label.includes("Sample"));

      // A real editor command must never substitute fixture snapshots.
      await commands.get("philonRadar.compareScans")?.();
      assert.ok(messages.some(m => m.includes("saved repository scans")));
      assert.equal(panels.length, 0);

      // Compare B -> D reports Unverified honestly.
      await commands.get("philonRadar.compareScans")?.("B", "D", repoRoot);
      const cmpPanel = panels.at(-1);
      assert.ok(cmpPanel?.html.includes("unverified"));
      assert.ok(cmpPanel?.html.includes("incomplete"));

      // Credits contains exact creator and Ko-fi links.
      commands.get("philonRadar.openCredits")?.();
      const creditsPanel = panels.at(-1);
      assert.ok(creditsPanel?.html.includes(CREATOR_NAME));
      assert.ok(creditsPanel?.html.includes(CREATOR_URL));
      assert.ok(creditsPanel?.html.includes(SUPPORT_URL));

      // Clear diagnostics and cancel cleanly.
      commands.get("philonRadar.clearDiagnostics")?.();
      assert.equal(diagnostics.size, 0);
      commands.get("philonRadar.cancelScan")?.();
    } finally {
      ext.dispose();
      bridge.dispose();
    }
  });

  it("groups pylock packages under their source file using the local CLI", async () => {
    const root = resolve(process.cwd(), "../../fixtures/python/pylock");
    const bridge = new CliBridge(findLocalCliBinary());
    const { host, context, commands } = makeMockHost(true, root);
    const ext = activateWithHost(context, host, bridge);
    try {
      await commands.get("philonRadar.scanWorkspace")?.();
      const nodes = ext.treeProvider.getChildren();
      const lock = nodes.find((n) => n.label === "pylock.toml");
      assert.deepEqual(lock?.children?.map((n) => n.label).sort(), ["app-lib@2.0", "mini-util@1.2.3"]);
      assert.ok(nodes.some((n) => n.label.includes("Advisory data has not been checked")));
    } finally {
      ext.dispose();
      bridge.dispose();
    }
  });

  it("reads pnpm inventory through the CLI and locates incomplete workspace links", async () => {
    const root = resolve(process.cwd(), "../../fixtures/pnpm");
    const bridge = new CliBridge(findLocalCliBinary());
    const { host, context, commands } = makeMockHost(true, root);
    const ext = activateWithHost(context, host, bridge);
    try {
      await commands.get("philonRadar.scanWorkspace")?.();
      const nodes = ext.treeProvider.getChildren();
      const lock = nodes.find((n) => n.label === "pnpm-lock.yaml");
      assert.ok(lock);
      assert.equal(lock.children?.filter((n) => n.label === "@demo/widget@2.0.0").length, 2);
      assert.ok(nodes.some((n) => n.label.includes("Advisory data has not been checked")));
    } finally {
      ext.dispose();
      bridge.dispose();
    }
    const partial = {
      schemaVersion: "1.0.0", status: "incomplete",
      coverage: { complete: false, denominator: 1, checkedCount: 0 },
      payload: { findings: [] },
      issues: [
        { code: "pnpm_missing_workspace", level: "error", message: "Missing importer.", location: { file: "pnpm-lock.yaml", line: 15 } },
        { code: "pnpm_invalid_importer", level: "error", message: "Unsafe path.", location: { file: "../pnpm-lock.yaml" } },
      ],
    };
    const tree = new FindingsTreeProvider();
    tree.setEnvelope(partial);
    assert.ok(tree.getChildren().some((n) => n.label === "Missing importer."));
    const diagnostics = buildDiagnosticsByFile(root, partial);
    assert.equal(diagnostics.size, 1);
    assert.equal(diagnostics.get(join(root, "pnpm-lock.yaml"))?.[0]?.startLine, 14);
  });

  it("escapes hostile strings in webview HTML, blocks path traversal diagnostics, and isolates SecretStorage", async () => {
    const html = renderInspectorHtml(
      {
        title: "<script>alert(1)</script>",
        subtitle: "<img src=x onerror=evil()>",
        statusLabel: "unverified",
        coverageNote: "Partial coverage",
        details: ["pkg & \"quote\""],
        unknowns: [],
      },
      "fixednonce123",
    );
    assert.ok(html.includes("default-src 'none'; style-src 'nonce-fixednonce123';"));
    assert.ok(!html.includes("<script>alert(1)</script>"));
    assert.ok(html.includes("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert.ok(!html.includes("<img src=x"));

    const root = "/tmp/workspace-safe";
    assert.equal(isSafeRelativeSourcePath(root, "package-lock.json"), true);
    assert.equal(isSafeRelativeSourcePath(root, "../escape/evil.json"), false);
    assert.equal(isSafeRelativeSourcePath(root, "/etc/passwd"), false);

    const byFile = buildDiagnosticsByFile(root, {
      schemaVersion: "1.0.0",
      status: "completed",
      coverage: { complete: false, denominator: 1, checkedCount: 0 },
      payload: {
        findings: [
          {
            canonicalName: "safe-pkg",
            advisoryId: "GHSA-1111",
            version: "1.0.0",
            evidenceState: "unverified",
            sourceLocation: { relativePath: "package-lock.json", startLine: 5, endLine: 6 },
          },
          {
            canonicalName: "escape-pkg",
            advisoryId: "GHSA-2222",
            version: "1.0.0",
            evidenceState: "unverified",
            sourceLocation: { relativePath: "../../etc/passwd", startLine: 1, endLine: 1 },
          },
        ],
      },
    });
    assert.equal(byFile.size, 1);

    const { context } = makeMockHost(true, root);
    const aiSecrets = new EditorAiSecretAdapter(context.secrets);
    assert.equal(await aiSecrets.hasKey("openai"), false);
    await aiSecrets.saveKey("openai", "sk-CANARY-EDITOR");
    assert.equal(await aiSecrets.hasKey("openai"), true);
    await aiSecrets.deleteKey("openai");
    assert.equal(await aiSecrets.hasKey("openai"), false);
  });
});

it("displays real protocol field names and versions for shared advisories", () => {
  const tree = new FindingsTreeProvider();
  tree.setEnvelope({
    schemaVersion: "1.0.0", status: "completed",
    coverage: {complete:true, denominator:1, checkedCount:1},
    payload:{ findings:[{canonicalPackage:"@demo/widget",affectedVersions:["1.0.0","2.0.0"],advisoryId:"TEST-1"}] },
  });
  assert.ok(tree.getChildren().some(row=>row.label==="@demo/widget@1.0.0, 2.0.0"));
});

it("shows npm copies, their direct parents and a real two-scan inventory comparison",async()=>{
  const root=resolve(process.cwd(),"../../fixtures/npm/v2-no-double-count");
  const bridge=new CliBridge(findLocalCliBinary());
  const {host,context,commands,panels}=makeMockHost(true,root);
  const ext=activateWithHost(context,host,bridge);
  try{
    await commands.get("philonRadar.scanWorkspace")?.();
    const pkg=ext.treeProvider.getChildren().flatMap(n=>n.children??[]).find(n=>n.label.startsWith("mini-util@"));
    assert.ok(pkg);
    await commands.get("philonRadar.whyInstalled")?.(pkg.label,pkg.description,pkg.id);
    assert.ok(panels.at(-1)?.html.includes("Requested by"));
    await commands.get("philonRadar.scanWorkspace")?.();
    await commands.get("philonRadar.compareScans")?.();
    assert.ok(panels.at(-1)?.html.includes("0 changed files"));
    assert.ok(panels.at(-1)?.html.includes("Unverified"));
    commands.get("philonRadar.clearDiagnostics")?.();
    await commands.get("philonRadar.compareScans")?.();
    assert.equal(panels.length,2);
  }finally{ext.dispose();bridge.dispose();}
});

it("only opens an offline picker after trust and never accepts command arguments as an index",async()=>{
  const bridge=new CliBridge(findLocalCliBinary());
  let picks=0,requests=0;
  bridge.runRaw=async()=>{requests++;throw new Error("Unexpected scan");};
  for(const trusted of [false,true]){
    const {host,commands,context}=makeMockHost(trusted,process.cwd());
    host.chooseOfflineIndex=async()=>{picks++;return undefined;};
    const ext=activateWithHost(context,host,bridge);
    try{
      const scan=commands.get("philonRadar.scanOffline");
      assert.ok(scan);
      await scan("workspace-controlled.sqlite3");
      assert.equal(picks,trusted?1:0);
      assert.equal(requests,0);
    }finally{ext.dispose();}
  }
  bridge.dispose();
});

it("scans with the selected external SQLite index and shows partial coverage without network fallback",async()=>{
  const dir=mkdtempSync(join(tmpdir(),"radar offline "));
  const root=resolve(process.cwd(),"../../fixtures/npm/v2-no-double-count");
  const bridge=new CliBridge(findLocalCliBinary());
  const {host,context,commands}=makeMockHost(true,root);
  const db=join(dir,"local index.sqlite3"),file=join(dir,"feed.json");
  host.chooseOfflineIndex=async()=>db;
  const ext=activateWithHost(context,host,bridge);
  const run=bridge.runRaw.bind(bridge);
  let scans=0;
  bridge.runRaw=async(args,opts)=>{
    scans++;
    assert.deepEqual(args,["scan","--path",root,"--mode","offline-index","--index",db,"--format","json"]);
    assert.equal(opts?.stdin,undefined);
    return run(args,opts);
  };
  try{
    const scan=commands.get("philonRadar.scanOffline");
    assert.ok(scan);
    for(const days of [0,8]){
      const generated=new Date(Date.now()-days*86400000).toISOString();
      writeFileSync(file,JSON.stringify({source:"OSV",ecosystem:"npm",generated,complete:true,license:"Synthetic",
        records:[{id:"GHSA-0000-0000-0001",modified:generated,affected:[{package:{ecosystem:"npm",name:"mini-util"},versions:["1.2.3"]}]}]}));
      const args=["--db",db,"--input",file];
      const preview=await run(["index","preview",...args]);
      const digest=JSON.parse(preview.stdout)[0].sha256;
      assert.equal((await run(["index","import",...args,"--sha256",digest])).exitCode,0);
      await scan("ignored");
      const nodes=ext.treeProvider.getChildren();
      assert.match(nodes[0]?.label??"",days?/Offline.*Partial coverage.*0\/1/:/Offline.*Coverage complete.*1\/1/);
      assert.ok(nodes.some(n=>n.label.includes("Offline OSV · npm") && n.description===(days?"stale":"fresh")));
      assert.equal(nodes.some(n=>n.contextValue==="finding"),!days);
    }
    assert.equal(scans,2);
  }finally{ext.dispose();bridge.dispose();rmSync(dir,{recursive:true,force:true});}
});

it("gets exact one-time OSV consent in a trusted folder and never authorizes by default",async()=>{
  const root=resolve(process.cwd(),"../../fixtures/npm/v2-no-double-count");
  const bridge=new CliBridge(findLocalCliBinary());
  const {host,context,commands}=makeMockHost(true,root);
  const ext=activateWithHost(context,host,bridge);
  let online=0;
  const run=bridge.runRaw.bind(bridge);
  bridge.runRaw=async(args,opts)=>{
    if(!args.includes("online"))return run(args,opts);
    online++;
    assert.ok(args.includes("-"));
    assert.deepEqual(JSON.parse(opts?.stdin??"{}").approvedKeys,["npm/mini-util@1.2.3"]);
    assert.equal(opts?.workspaceTrusted,true);
    return {exitCode:3,stderr:"",stdout:JSON.stringify({schemaVersion:"1.0.0",scanId:"s",status:"incomplete",
      coverage:{complete:false,checkedCount:0,denominator:1},payload:{scan:{mode:"authorized_online",isSample:false}}})};
  };
  try{
    host.reviewKeys=async()=>undefined;
    await commands.get("philonRadar.scanOnline")?.();
    assert.equal(online,0);
    host.reviewKeys=async keys=>keys;
    await commands.get("philonRadar.scanOnline")?.();
    assert.equal(online,1);
    assert.ok(ext.treeProvider.getChildren().some(i=>i.label.includes("Partial coverage")));
    const result=await run(["scan","--path",root,"--mode","online","--consent-file","-"],{stdin:'{"revoked":true,"approvedKeys":[]}'});
    assert.equal(result.exitCode,3);
  }finally{ext.dispose();}
});

it("keeps editor credentials separate, waits for preview approval and uses only the private pipe",async()=>{
  const {configureEditorKey,explainFinding}=await import("./editor-assistant.js");
  const {host,context}=makeMockHost(true,"root");
  let approved=false,reads=0,sends=0;
  const raw="test-only-editor-marker";
  const storage=context.secrets;
  const get=storage.get;
  storage.get=async key=>{reads++;return get(key);};
  host.choose=async()=>0;
  host.input=async(_,masked)=>masked?raw:"test-model";
  host.confirm=async(_,detail,action)=>{
    assert.ok(!detail.includes(raw));
    return action==="Save key" || approved;
  };
  await configureEditorKey(host,storage);
  const bridge=new CliBridge("unused");
  bridge.runRaw=async(args,opts)=>{
    assert.deepEqual(args,["editor-explain"]);
    const request=JSON.parse(opts?.stdin??"{}");
    if(!request.reviewed){
      assert.equal(request.secret,undefined);
      return {exitCode:0,stderr:"",stdout:JSON.stringify({destinationUrl:"https://api.openai.com/v1/responses",modelId:"test-model",redactedPayloadJson:"{}"})};
    }
    assert.equal(request.secret,raw);
    sends++;
    return {exitCode:0,stderr:"",stdout:JSON.stringify({summary:"Check evidence",conditions:[],evidenceIds:[],regressionChecks:[],uncertainties:[],missingEvidenceNotes:[]})};
  };
  const explain=()=>explainFinding(host,storage,bridge,{findings:[{id:"f",canonicalPackage:"lib",affectedVersions:["1.0.0"],evidenceState:"affected"}]},false,new AbortController().signal,()=>true);
  await explain();
  assert.equal(reads,0);assert.equal(sends,0);
  approved=true;
  assert.equal((await explain())?.summary,"Check evidence");
  assert.equal(reads,1);assert.equal(sends,1);
});
