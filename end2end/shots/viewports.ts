/**
 * Viewports of the screenshot tool.
 *
 * The default pair is the one the factory pipeline asks every UI pull
 * request for (ADR-073): a desktop review view and a phone view. The
 * short phone height is an opt-in tag for inventory rows whose surface
 * carries a height contract at a short viewport (the shared modal,
 * uwuwu#2435); it never joins the default pair.
 */
export const VIEWPORTS = {
  desktop: { tag: "desktop", width: 1280, height: 800 },
  mobile: { tag: "mobile", width: 390, height: 844 },
  "mobile-short": { tag: "mobile-short", width: 390, height: 400 },
} as const;

export type ViewportTag = keyof typeof VIEWPORTS;

export const DEFAULT_VIEWPORTS: ViewportTag[] = ["desktop", "mobile"];
