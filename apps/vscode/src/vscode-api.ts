export interface DisposableLike {
  dispose(): void;
}

export interface DiagnosticLike {
  message: string;
  severity: "warning" | "error" | "information";
  startLine: number;
  endLine: number;
  source: string;
  code?: string;
}

export interface DiagnosticCollectionLike extends DisposableLike {
  set(filePath: string, diagnostics: readonly DiagnosticLike[]): void;
  delete(filePath: string): void;
  clear(): void;
}

export interface SecretStorageLike {
  get(key: string): Promise<string | undefined>;
  store(key: string, value: string): Promise<void>;
  delete(key: string): Promise<void>;
}

export interface WebviewPanelLike extends DisposableLike {
  title: string;
  html: string;
}

export interface ExtensionContextLike {
  extensionPath: string;
  secrets: SecretStorageLike;
  subscriptions: DisposableLike[];
}

export interface EditorHostApi {
  readonly isWorkspaceTrusted: boolean;
  readonly workspaceRoot: string | undefined;
  registerCommand(command: string, handler: (...args: unknown[]) => unknown): DisposableLike;
  registerTreeDataProvider(viewId: string, provider: TreeDataProviderLike<TreeItemLike>): DisposableLike;
  createDiagnosticCollection(name: string): DiagnosticCollectionLike;
  createWebviewPanel(viewType: string, title: string): WebviewPanelLike;
  choose?(title:string,items:string[]):Promise<number|undefined>;
  input?(title:string,masked:boolean):Promise<string|undefined>;
  confirm?(title:string,detail:string,action:string):Promise<boolean>;
  reviewKeys?(keys:string[]):Promise<string[]|undefined>;
  chooseOfflineIndex?():Promise<string|undefined>;
  showInformationMessage(message: string): void;
  showWarningMessage(message: string): void;
  showErrorMessage(message: string): void;
  openExternalUrl(httpsUrl: string): Promise<boolean>;
}

export interface TreeItemLike {
  id: string;
  label: string;
  description?: string;
  tooltip?: string;
  collapsibleState: "none" | "collapsed" | "expanded";
  contextValue?: string;
  children?: TreeItemLike[];
}

export interface TreeDataProviderLike<T> {
  getChildren(element?: T): T[];
  getTreeItem(element: T): T;
}
