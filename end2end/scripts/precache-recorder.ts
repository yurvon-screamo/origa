/**
 * The CDP request recorder: every CDN request of the page with its
 * protocol and wire bytes, plus optional network throttling.
 */
import type { CDPSession, Page } from "@playwright/test";

import {
  classify,
  isCdnRequest,
  type RequestRecord,
} from "./precache-request-stats";

/** Every CDN request of the page, through CDP (protocol and wire bytes). */
export class CdpRecorder {
  readonly records: RequestRecord[] = [];
  private readonly pending = new Map<string, number>();
  private session: CDPSession | null = null;

  constructor(private readonly page: Page) {}

  async start(): Promise<void> {
    this.session = await this.page.context().newCDPSession(this.page);
    await this.session.send("Network.enable");
    this.session.on("Network.requestWillBeSent", (event) => {
      if (!isCdnRequest(event.request.url)) return;
      this.pending.set(
        event.requestId,
        this.records.push({
          url: event.request.url,
          cls: classify(event.request.url),
          startedAt: Date.now(),
          finishedAt: null,
          bytes: 0,
          protocol: "",
        }) - 1,
      );
    });
    this.session.on("Network.responseReceived", (event) => {
      const index = this.pending.get(event.requestId);
      if (index !== undefined) {
        this.records[index].protocol = event.response.protocol ?? "";
      }
    });
    const finish = (event: {
      requestId: string;
      encodedDataLength?: number;
    }) => {
      const index = this.pending.get(event.requestId);
      if (index === undefined) return;
      this.records[index].finishedAt = Date.now();
      this.records[index].bytes = event.encodedDataLength ?? 0;
      this.pending.delete(event.requestId);
    };
    this.session.on("Network.loadingFinished", finish);
    this.session.on("Network.loadingFailed", finish);
  }

  async throttle(): Promise<void> {
    await this.session?.send("Network.emulateNetworkConditions", {
      offline: false,
      latency: 400,
      downloadThroughput: (1.6 * 1024 * 1024) / 8,
      uploadThroughput: (750 * 1024) / 8,
    });
  }
}
