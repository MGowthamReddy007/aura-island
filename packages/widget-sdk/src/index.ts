export type WidgetPermission =
  | `network:${string}`
  | "metrics:read"
  | "notify";

export interface WidgetManifest {
  id: string;
  name: string;
  version: string;
  entry: string;
  size: {
    w: number;
    h: number;
  };
  permissions: WidgetPermission[];
}

export interface WidgetSDK {
  theme: "dark";
  size: { w: number; h: number };
  notify: (title: string, body: string) => Promise<void>;
  getMetricsSnapshot?: () => Promise<{ cpu: number; ram: number }>;
}
