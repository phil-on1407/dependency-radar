export interface BrandIdentity {
  readonly displayName: string;
  readonly namespace: string;
  readonly appIdentifier: string;
  readonly creator: string;
  readonly creatorUrl: string;
  readonly supportUrl: string;
  readonly license: string;
}

export interface AppInfo {
  readonly brand: BrandIdentity;
  readonly version: string;
  readonly protocolMajor: number;
  readonly protocolSchemaVersion: string;
  readonly localOnlyDefault: boolean;
}

export const DEFAULT_BRAND: BrandIdentity = {
  displayName: "Dependency Radar",
  namespace: "philon-radar",
  appIdentifier: "net.philon.radar",
  creator: "Phil On",
  creatorUrl: "https://philon.net",
  supportUrl: "https://ko-fi.com/philon1988",
  license: "Apache-2.0",
};
