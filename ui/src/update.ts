import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { isTauriRuntime } from "./api";

export type UpdateCheckResult =
  | { status: "unsupported"; message: string }
  | { status: "up-to-date" }
  | { status: "available"; update: Update }
  | { status: "error"; message: string };

export interface UpdateDownloadProgress {
  downloaded: number;
  total?: number;
  finished: boolean;
}

export type UpdateUiState =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "up-to-date" }
  | { phase: "available"; version: string; date?: string; body?: string }
  | { phase: "downloading"; version: string; progress: UpdateDownloadProgress }
  | { phase: "installing"; version: string }
  | { phase: "unsupported"; message: string }
  | { phase: "error"; message: string };

const FALLBACK_VERSION = "0.1.0";

/** Returns the real Tauri app version when running on desktop, or fallback in web preview. */
export async function getAppVersion(): Promise<string> {
  if (!isTauriRuntime()) return FALLBACK_VERSION;
  try {
    return await getVersion();
  } catch {
    return FALLBACK_VERSION;
  }
}

/** Formats raw error text into a short user-facing Vietnamese message. */
function formatUpdateError(error: unknown): string {
  const raw = error instanceof Error ? error.message : String(error);
  const cleaned = raw.replace(/^Error:\s*/i, "").trim();
  return cleaned || "Không thể kết nối máy chủ cập nhật.";
}

/** Checks the configured OTA endpoint for a newer QSheet release. */
export async function checkForUpdate(): Promise<UpdateCheckResult> {
  if (!isTauriRuntime()) {
    return {
      status: "unsupported",
      message: "Cập nhật OTA chỉ khả dụng trên ứng dụng Desktop (Tauri).",
    };
  }
  try {
    const update = await check();
    if (!update) return { status: "up-to-date" };
    return { status: "available", update };
  } catch (error) {
    return { status: "error", message: formatUpdateError(error) };
  }
}

/** Downloads and installs an already-checked Update, reporting byte progress. */
export async function installUpdate(
  update: Update,
  onProgress?: (progress: UpdateDownloadProgress) => void
): Promise<void> {
  let downloaded = 0;
  let total: number | undefined;

  await update.downloadAndInstall((event) => {
    if (event.event === "Started") {
      total = event.data.contentLength;
      onProgress?.({ downloaded: 0, total, finished: false });
    } else if (event.event === "Progress") {
      downloaded += event.data.chunkLength;
      onProgress?.({ downloaded, total, finished: false });
    } else if (event.event === "Finished") {
      onProgress?.({ downloaded, total, finished: true });
    }
  });
}
