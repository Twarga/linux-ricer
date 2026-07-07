// noVNC ships as untyped ES modules. Minimal declaration for the RFB
// client surface we use. Package root maps to core/rfb.js.
declare module "@novnc/novnc" {
  export default class RFB extends EventTarget {
    constructor(
      target: HTMLElement,
      url: string,
      options?: {
        credentials?: { password?: string };
        shared?: boolean;
        repeaterID?: string;
        wsProtocols?: string[];
      }
    );
    scaleViewport: boolean;
    resizeSession: boolean;
    background: string;
    viewOnly: boolean;
    disconnect(): void;
    focus(): void;
    blur(): void;
  }
}
