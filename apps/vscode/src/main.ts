import * as vscode from "vscode";
import { activateWithHost } from "./extension.js";
import type { EditorHostApi, TreeItemLike } from "./vscode-api.js";

export function activate(context: vscode.ExtensionContext) {
  const { workspace, window } = vscode;
  const changed = new vscode.EventEmitter<void>();
  let selected: vscode.WorkspaceFolder | undefined;
  const localFolders = () => vscode.env.remoteName ? [] : workspace.workspaceFolders?.filter((f) => f.uri.scheme === "file") ?? [];
  const host: EditorHostApi = {
    get isWorkspaceTrusted() { return workspace.isTrusted; },
    get workspaceRoot() { return selected?.uri.fsPath; },
    registerCommand(name, handler) {
      return vscode.commands.registerCommand(name, async (...args: unknown[]) => {
        if (name === "philonRadar.scanWorkspace" || name==="philonRadar.scanOnline" || name==="philonRadar.scanOffline") {
          const folders = localFolders();
          const folder = folders.length > 1
            ? (await window.showQuickPick(folders.map((folder) => ({
                label: folder.name, description: folder.uri.fsPath, folder,
              })), { placeHolder: "Select a local folder to scan" }))?.folder
            : folders[0];
          if (folders.length > 1 && !folder) return;
          selected = folder;
          // Only the native picker selects a real scan root or working directory.
          args = [];
        }
        if (name === "philonRadar.compareScans") args = [];
        try {
          await handler(...args);
        } finally {
          changed.fire();
        }
      });
    },
    registerTreeDataProvider(view, provider) {
      return window.registerTreeDataProvider<TreeItemLike>(view, {
        onDidChangeTreeData: changed.event,
        getChildren: (item) => provider.getChildren(item),
        getTreeItem(item) {
          const states = vscode.TreeItemCollapsibleState;
          const result = new vscode.TreeItem(item.label,
            item.collapsibleState === "none" ? states.None :
              item.collapsibleState === "expanded" ? states.Expanded : states.Collapsed);
          result.id = item.id;
          if (item.description) result.description = item.description;
          if (item.contextValue) result.contextValue = item.contextValue;
          if (item.tooltip) result.tooltip = item.tooltip;
          if (item.contextValue === "dependency") {
            result.command = {
              command: "philonRadar.whyInstalled", title: "Inspect dependency",
              arguments: [item.label, item.description, item.id],
            };
          }
          return result;
        },
      });
    },
    createDiagnosticCollection(name) {
      const collection = vscode.languages.createDiagnosticCollection(name);
      const levels = vscode.DiagnosticSeverity;
      return {
        set(file, items) {
          collection.set(vscode.Uri.file(file), items.map((item) => {
            const diagnostic = new vscode.Diagnostic(
              new vscode.Range(item.startLine, 0, item.endLine, 0), item.message,
              item.severity === "error" ? levels.Error : item.severity === "warning" ? levels.Warning : levels.Information,
            );
            diagnostic.source = item.source;
            if (item.code) diagnostic.code = item.code;
            return diagnostic;
          }));
        },
        delete: (file) => collection.delete(vscode.Uri.file(file)),
        clear: () => collection.clear(),
        dispose: () => collection.dispose(),
      };
    },
    createWebviewPanel(view, title) {
      const panel = window.createWebviewPanel(view, title, vscode.ViewColumn.Beside, {
        enableScripts: false, localResourceRoots: [],
      });
      return {
        title,
        get html() { return panel.webview.html; },
        set html(content) { panel.webview.html = content; },
        dispose: () => panel.dispose(),
      };
    },
    async choose(title,items){
      return (await window.showQuickPick(items.map((label,index)=>({label,index})),{title}))?.index;
    },
    async input(title,masked){
      return window.showInputBox({title,password:masked,ignoreFocusOut:false});
    },
    async confirm(title,detail,action){
      return await window.showWarningMessage(title,{modal:true,detail},action)===action;
    },
    async chooseOfflineIndex(){
      const [file]=await window.showOpenDialog({
        title:"Select a reviewed OSV SQLite index outside your workspace",
        canSelectFiles:true,canSelectFolders:false,canSelectMany:false,openLabel:"Scan offline",
      }) ?? [];
      if(!file)return;
      if(file.scheme!=="file" || file.authority || workspace.getWorkspaceFolder(file)){
        window.showWarningMessage("Choose a local OSV index outside all workspace folders.");
        return;
      }
      return file.fsPath;
    },
    async reviewKeys(keys){
      const chosen=await window.showQuickPick(keys.map(key=>({label:key,key})),{
        canPickMany:true,title:"OSV online · Select public versions for this scan only",
        placeHolder:"Only selected versions and returned advisory IDs go to https://api.osv.dev",
      });
      if(!chosen?.length)return;
      const action=await window.showWarningMessage("Send "+chosen.length+" selected public versions to https://api.osv.dev?",
        {modal:true,detail:"Returned advisory IDs will be sent to the same origin for details. This approval expires after the scan."},"Check once");
      return action==="Check once"?chosen.map(item=>item.key):undefined;
    },
    showInformationMessage: (message) => window.showInformationMessage(message),
    showWarningMessage: (message) => window.showWarningMessage(message),
    showErrorMessage: (message) => window.showErrorMessage(message),
    openExternalUrl: async (url) => vscode.env.openExternal(vscode.Uri.parse(url)),
  };

  context.subscriptions.push(changed, workspace.onDidChangeWorkspaceFolders(() => {
    selected = undefined;
    void vscode.commands.executeCommand("philonRadar.cancelScan");
    void vscode.commands.executeCommand("philonRadar.clearDiagnostics");
  }));
  return activateWithHost({
    extensionPath: context.extensionPath,
    subscriptions: context.subscriptions,
    secrets: {
      get: async (key) => context.secrets.get(key),
      store: async (key, value) => context.secrets.store(key, value),
      delete: async (key) => context.secrets.delete(key),
    },
  }, host);
}
